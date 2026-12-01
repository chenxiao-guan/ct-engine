use serde::{Deserialize, Serialize};

use crate::action::{Action, N_ACTIONS};
use crate::cards::{all_card_defs, card_def};
use crate::effect::get_slot;
use crate::pending::PendingStep;
use crate::rng::Rng;
use crate::state::{GameOutcome, GamePhase, GameState};
use crate::types::{
    CardDefId, CardKind, DECK_SIZE, MAX_SLOTS, PRIZE_COUNT, PlayerId, SlotRef, Stage, opponent,
};

/// Single-step lookahead delta summary returned by `GameState::probe_actions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionProbe {
    pub action_idx: usize,
    pub action_kind: u8,
    pub damage_dealt_opp: i32,
    pub damage_taken_self: i32,
    pub ko_opp: u8,
    pub ko_self: u8,
    pub prizes_taken_self: i8,
    pub prizes_taken_opp: i8,
    pub hand_delta_self: i8,
    pub hand_delta_opp: i8,
    pub energy_delta_self: i8,
    pub energy_delta_opp: i8,
    pub bench_delta_self: i8,
    pub bench_delta_opp: i8,
    pub turn_ended: bool,
    pub game_over: bool,
    /// -1 = ongoing, 0 = P0, 1 = P1, 2 = Draw, 3 = SuddenDeathNeeded
    pub winner: i8,
    /// -1 = game over, 0 = P0, 1 = P1
    pub next_acting_player: i8,
}

#[inline]
fn action_kind_code(act: Action) -> u8 {
    match act {
        Action::EndOrDone => 0,
        Action::Attack(_) => 1,
        Action::RetreatToBench(_) => 2,
        Action::SelectBench(_) => 3,
        Action::SelectPrize(_) => 4,
        Action::SelectActiveEnergy(_) => 5,
        Action::SelectNumber(_) => 6,
        Action::SelectHand(_) => 7,
        Action::PlayHandOnSlot { .. } => 8,
        Action::UseAbility(_) => 9,
        Action::UseStadium => 10,
        Action::SelectSlot(_) => 11,
        Action::SelectDeck(_) => 12,
        Action::SelectDiscard(_) => 13,
    }
}

#[inline]
fn total_board_damage(state: &GameState, p: PlayerId) -> i32 {
    let mut sum = 0i32;
    for s in 0..MAX_SLOTS {
        let slot = get_slot(state, p, SlotRef::from_index(s).unwrap());
        if !slot.is_empty() {
            sum += slot.damage as i32;
        }
    }
    sum
}

#[inline]
fn total_board_energy(state: &GameState, p: PlayerId) -> i32 {
    let mut sum = 0i32;
    for s in 0..MAX_SLOTS {
        let slot = get_slot(state, p, SlotRef::from_index(s).unwrap());
        if !slot.is_empty() {
            sum += slot.energies.len() as i32;
        }
    }
    sum
}

#[inline]
fn total_board_pokemon(state: &GameState, p: PlayerId) -> i32 {
    let mut cnt = 0i32;
    for s in 0..MAX_SLOTS {
        if !get_slot(state, p, SlotRef::from_index(s).unwrap()).is_empty() {
            cnt += 1;
        }
    }
    cnt
}

fn sample_from_prior(rng: &mut Rng, prior: &[(CardDefId, f32)], max_def_id: usize) -> Option<CardDefId> {
    let mut total = 0.0f64;
    for &(id, w) in prior {
        if (id as usize) < max_def_id && w > 0.0 && w.is_finite() {
            total += w as f64;
        }
    }
    if total <= 0.0 {
        return None;
    }
    let r = (rng.next_u64() as f64 / (u64::MAX as f64 + 1.0)) * total;
    let mut acc = 0.0f64;
    let mut last_valid = None;
    for &(id, w) in prior {
        if (id as usize) < max_def_id && w > 0.0 && w.is_finite() {
            last_valid = Some(id);
            acc += w as f64;
            if r < acc {
                return Some(id);
            }
        }
    }
    last_valid
}

impl GameState {
    /// Legal hidden-information resampling (determinization) from `viewer`'s perspective.
    ///
    /// - Preserves ALL facts legally known to `viewer` (both boards, discards, lost zones, stadium,
    ///   face-up prizes, `viewer`'s hand, `viewer`'s known deck top/bottom, and `viewer`'s locked
    ///   prize pool if `has_searched_deck`).
    /// - Reseeds RNG with `new_seed` so parallel-universe search NEVER leaks future RNG.
    /// - Resamples opponent's hidden zones (`hand`, `deck`, face-down `prizes`), optionally drawing
    ///   replacement `CardDefId`s from `opp_deck_prior` while strictly preserving 120-card conservation.
    pub fn determinize(
        &self,
        viewer: PlayerId,
        opp_deck_prior: Option<&[(CardDefId, f32)]>,
        new_seed: u64,
    ) -> GameState {
        let mut s = self.clone();
        s.reseed(new_seed);
        let mut drng = Rng::from_seed(new_seed ^ 0xA5A5_5A5A_1234_5678);

        let opp = opponent(viewer);

        // --- 1. Resample viewer's own unrevealed zones ---
        let deck_len = s.players[viewer as usize].deck.len();
        let viewing_full_deck = matches!(
            s.pending.top(),
            Some(PendingStep::SearchDeck { player, .. }) if player == viewer
        );
        let viewing_top_k = match s.pending.top() {
            Some(PendingStep::LookTopDeckPick { player, count }) if player == viewer => {
                count as usize
            }
            Some(PendingStep::SearchTopDeck {
                player, look_count, ..
            }) if player == viewer => look_count as usize,
            _ => 0,
        };

        let known_top = s.players[viewer as usize]
            .knowledge
            .known_deck_top
            .len()
            .max(viewing_top_k)
            .min(deck_len);
        let known_bot = s.players[viewer as usize]
            .knowledge
            .known_deck_bottom
            .len()
            .min(deck_len.saturating_sub(known_top));
        let bot_unordered = s.players[viewer as usize].knowledge.known_bottom_unordered;

        // Collect viewer's face-down prize slots
        let mut my_fd_prize_slots = [0usize; PRIZE_COUNT];
        let mut my_fd_prize_n = 0usize;
        for i in 0..PRIZE_COUNT {
            let slot = s.players[viewer as usize].prizes[i];
            if slot.card.is_some() && !slot.face_up {
                my_fd_prize_slots[my_fd_prize_n] = i;
                my_fd_prize_n += 1;
            }
        }

        if s.players[viewer as usize].knowledge.has_searched_deck || viewing_full_deck {
            // Viewer legally knows which cards are in face-down prizes vs deck:
            // shuffle face-down prizes among themselves only.
            if my_fd_prize_n > 1 {
                let mut pcards = [0u8; PRIZE_COUNT];
                for k in 0..my_fd_prize_n {
                    pcards[k] = s.players[viewer as usize].prizes[my_fd_prize_slots[k]]
                        .card
                        .unwrap();
                }
                drng.shuffle(&mut pcards[..my_fd_prize_n]);
                for k in 0..my_fd_prize_n {
                    s.players[viewer as usize].prizes[my_fd_prize_slots[k]].card = Some(pcards[k]);
                }
            }
            // Shuffle only the unrevealed middle of viewer's deck (unless viewing full deck)
            if !viewing_full_deck {
                let mid_start = known_bot;
                let mid_end = deck_len.saturating_sub(known_top);
                if mid_end > mid_start + 1 {
                    drng.shuffle(
                        &mut s.players[viewer as usize].deck.as_mut_slice()[mid_start..mid_end],
                    );
                }
                if bot_unordered && known_bot > 1 {
                    drng.shuffle(
                        &mut s.players[viewer as usize].deck.as_mut_slice()[0..known_bot],
                    );
                }
            }
        } else {
            // Viewer has NOT searched deck: face-down prizes and unrevealed middle of deck are indistinguishable!
            let mid_start = known_bot;
            let mid_end = deck_len.saturating_sub(known_top);
            let mut pool = [0u8; DECK_SIZE];
            let mut pool_n = 0usize;

            for k in 0..my_fd_prize_n {
                pool[pool_n] = s.players[viewer as usize].prizes[my_fd_prize_slots[k]]
                    .card
                    .unwrap();
                pool_n += 1;
            }
            for pos in mid_start..mid_end {
                pool[pool_n] = s.players[viewer as usize].deck.as_slice()[pos];
                pool_n += 1;
            }
            if pool_n > 1 {
                drng.shuffle(&mut pool[..pool_n]);
            }
            let mut cursor = 0usize;
            for k in 0..my_fd_prize_n {
                s.players[viewer as usize].prizes[my_fd_prize_slots[k]].card = Some(pool[cursor]);
                cursor += 1;
            }
            let deck_slice = s.players[viewer as usize].deck.as_mut_slice();
            for pos in mid_start..mid_end {
                deck_slice[pos] = pool[cursor];
                cursor += 1;
            }
            if bot_unordered && known_bot > 1 {
                drng.shuffle(&mut deck_slice[0..known_bot]);
            }
        }

        // --- 2. Resample opponent's hidden zones (hand + deck + face-down prizes) ---
        let opp_hand_len = s.players[opp as usize].hand.len();
        let opp_deck_len = s.players[opp as usize].deck.len();
        let mut opp_fd_prize_slots = [0usize; PRIZE_COUNT];
        let mut opp_fd_prize_n = 0usize;

        let mut opp_pool = [0u8; DECK_SIZE];
        let mut opp_pool_n = 0usize;

        for &c in s.players[opp as usize].hand.as_slice() {
            opp_pool[opp_pool_n] = c;
            opp_pool_n += 1;
        }
        for &c in s.players[opp as usize].deck.as_slice() {
            opp_pool[opp_pool_n] = c;
            opp_pool_n += 1;
        }
        for i in 0..PRIZE_COUNT {
            let slot = s.players[opp as usize].prizes[i];
            if let Some(c) = slot.card {
                if !slot.face_up {
                    opp_fd_prize_slots[opp_fd_prize_n] = i;
                    opp_fd_prize_n += 1;
                    opp_pool[opp_pool_n] = c;
                    opp_pool_n += 1;
                }
            }
        }

        // Optional prior-weighted resampling of opponent's hidden card identities
        if let Some(prior) = opp_deck_prior {
            let max_def_id = all_card_defs().len();
            if !prior.is_empty() && max_def_id > 0 {
                for &cid in &opp_pool[..opp_pool_n] {
                    if let Some(sampled_def) = sample_from_prior(&mut drng, prior, max_def_id) {
                        s.cards[cid as usize].def_id = sampled_def;
                    }
                }
            }
        }

        if opp_pool_n > 1 {
            drng.shuffle(&mut opp_pool[..opp_pool_n]);
        }

        // If opponent still needs to choose a starting Active Basic during Setup,
        // ensure at least one Basic Pokémon lands in opponent's hand (if one exists in pool).
        if matches!(
            s.pending.top(),
            Some(PendingStep::SetupChooseActive { player }) if player == opp
        ) && opp_hand_len > 0
        {
            let has_basic_in_hand = opp_pool[..opp_hand_len].iter().any(|&c| {
                let d = card_def(s.cards[c as usize].def_id);
                d.kind == CardKind::Pokemon && d.stage == Stage::Basic
            });
            if !has_basic_in_hand {
                if let Some(pos) = opp_pool[opp_hand_len..opp_pool_n].iter().position(|&c| {
                    let d = card_def(s.cards[c as usize].def_id);
                    d.kind == CardKind::Pokemon && d.stage == Stage::Basic
                }) {
                    opp_pool.swap(0, opp_hand_len + pos);
                }
            }
        }

        // Re-deal opponent's hidden zones preserving exact sizes and 120-card conservation
        s.players[opp as usize].hand.clear();
        s.players[opp as usize].deck.clear();
        let mut cursor = 0usize;
        for _ in 0..opp_hand_len {
            s.players[opp as usize].hand.push(opp_pool[cursor]);
            cursor += 1;
        }
        for k in 0..opp_fd_prize_n {
            s.players[opp as usize].prizes[opp_fd_prize_slots[k]].card = Some(opp_pool[cursor]);
            cursor += 1;
        }
        for _ in 0..opp_deck_len {
            s.players[opp as usize].deck.push(opp_pool[cursor]);
            cursor += 1;
        }
        debug_assert_eq!(cursor, opp_pool_n);
        s.players[opp as usize].knowledge.on_deck_shuffled();

        s
    }

    /// Fast batch single-step lookahead over all legal actions (based on sub-µs `clone()`).
    /// Reseeds each probe clone independently so probing never leaks future RNG.
    pub fn probe_actions(&self, probe_seed: u64) -> Vec<ActionProbe> {
        if self.phase == GamePhase::Finished {
            return Vec::new();
        }
        let mask = self.legal_mask();
        let mut indices = Vec::with_capacity(32);
        for (idx, &ok) in mask.iter().enumerate() {
            if ok {
                indices.push(idx);
            }
        }
        self.probe_specific_actions(&indices, probe_seed)
    }

    /// Fast single-step lookahead over a caller-specified slice of legal action indices.
    pub fn probe_specific_actions(&self, action_indices: &[usize], probe_seed: u64) -> Vec<ActionProbe> {
        if self.phase == GamePhase::Finished {
            return Vec::new();
        }
        let actor = match self.acting_player() {
            Some(p) => p,
            None => return Vec::new(),
        };
        let opp = opponent(actor);

        let before_dmg_opp = total_board_damage(self, opp);
        let before_dmg_self = total_board_damage(self, actor);
        let before_prizes_self = self.players[actor as usize].prizes_left() as i8;
        let before_prizes_opp = self.players[opp as usize].prizes_left() as i8;
        let before_hand_self = self.players[actor as usize].hand.len() as i8;
        let before_hand_opp = self.players[opp as usize].hand.len() as i8;
        let before_energy_self = total_board_energy(self, actor);
        let before_energy_opp = total_board_energy(self, opp);
        let before_bench_self = self.players[actor as usize].bench_count() as i8;
        let before_bench_opp = self.players[opp as usize].bench_count() as i8;
        let before_poke_opp = total_board_pokemon(self, opp);
        let before_poke_self = total_board_pokemon(self, actor);
        let before_turn = self.turn;

        let mut results = Vec::with_capacity(action_indices.len());
        for &action_idx in action_indices {
            if action_idx >= N_ACTIONS {
                continue;
            }
            let Some(act) = Action::decode(action_idx) else {
                continue;
            };
            let mut copy = self.clone();
            copy.reseed(
                probe_seed
                    .wrapping_add(action_idx as u64)
                    .wrapping_mul(0x9E37_79B9_7F4A_7C15),
            );
            if copy.step(act).is_err() {
                continue;
            }

            let after_dmg_opp = total_board_damage(&copy, opp);
            let after_dmg_self = total_board_damage(&copy, actor);
            let after_prizes_self = copy.players[actor as usize].prizes_left() as i8;
            let after_prizes_opp = copy.players[opp as usize].prizes_left() as i8;
            let after_hand_self = copy.players[actor as usize].hand.len() as i8;
            let after_hand_opp = copy.players[opp as usize].hand.len() as i8;
            let after_energy_self = total_board_energy(&copy, actor);
            let after_energy_opp = total_board_energy(&copy, opp);
            let after_bench_self = copy.players[actor as usize].bench_count() as i8;
            let after_bench_opp = copy.players[opp as usize].bench_count() as i8;
            let after_poke_opp = total_board_pokemon(&copy, opp);
            let after_poke_self = total_board_pokemon(&copy, actor);

            let ko_opp = (before_poke_opp - after_poke_opp).max(0) as u8;
            let ko_self = (before_poke_self - after_poke_self).max(0) as u8;

            let winner = match copy.winner {
                None => -1,
                Some(GameOutcome::Winner(p)) => p as i8,
                Some(GameOutcome::Draw) => 2,
                Some(GameOutcome::SuddenDeathNeeded) => 3,
            };
            let next_acting_player = copy.acting_player().map(|p| p as i8).unwrap_or(-1);

            results.push(ActionProbe {
                action_idx,
                action_kind: action_kind_code(act),
                damage_dealt_opp: after_dmg_opp - before_dmg_opp,
                damage_taken_self: after_dmg_self - before_dmg_self,
                ko_opp,
                ko_self,
                prizes_taken_self: before_prizes_self - after_prizes_self,
                prizes_taken_opp: before_prizes_opp - after_prizes_opp,
                hand_delta_self: after_hand_self - before_hand_self,
                hand_delta_opp: after_hand_opp - before_hand_opp,
                energy_delta_self: (after_energy_self - before_energy_self) as i8,
                energy_delta_opp: (after_energy_opp - before_energy_opp) as i8,
                bench_delta_self: after_bench_self - before_bench_self,
                bench_delta_opp: after_bench_opp - before_bench_opp,
                turn_ended: copy.turn != before_turn,
                game_over: copy.phase == GamePhase::Finished,
                winner,
                next_acting_player,
            });
        }
        results
    }
}
