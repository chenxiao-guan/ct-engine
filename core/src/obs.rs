use serde::{Deserialize, Serialize};

use crate::cards::{all_card_defs, card_def};
use crate::effect::{get_slot, query_max_hp, query_retreat_cost};
use crate::knowledge::GameEvent;
use crate::pending::PendingStep;
use crate::state::{GameOutcome, GamePhase, GameState, PokemonSlot};
use crate::types::{
    CardDefId, CardFlags, CardKind, MAX_BENCH, MAX_SLOTS, PRIZE_COUNT, PlayerId, SlotRef,
    SpecialConditions as SC, Stage, TrainerKind, opponent,
};

/// Fixed length of the flat `f32` legal-perspective observation vector.
pub const OBS_DIM: usize = 326;
/// Fixed length of the flat `i32` card-definition ID tensor (`-1` = empty/padding).
pub const OBS_IDS_DIM: usize = 107;
/// Fixed length of the flat `f32` omniscient (oracle critic) observation vector.
pub const OMNISCIENT_DIM: usize = OBS_DIM + 64;

/// Static attack metadata exported for AI feature engineering & `cabt` parity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttackMeta {
    pub card_id: CardDefId,
    pub attack_idx: u8,
    pub name: String,
    pub cost: Vec<u8>,
    pub damage: u16,
    pub extra: String,
}

/// Static card metadata exported for AI feature engineering & `cabt` parity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardMeta {
    pub id: CardDefId,
    pub name_id: u16,
    pub name: String,
    pub kind: u8,
    pub trainer_kind: Option<u8>,
    pub stage: u8,
    pub evolves_from: Option<u16>,
    pub energy_type: u8,
    pub hp: u16,
    pub weakness: Option<u8>,
    pub resistance: Option<(u8, u16)>,
    pub retreat_cost: u8,
    pub prize_value: u8,
    pub flags: u64,
    pub attacks: Vec<AttackMeta>,
}

/// Export metadata for every card currently registered in the active card database.
pub fn all_card_metadata() -> Vec<CardMeta> {
    all_card_defs()
        .iter()
        .map(|d| CardMeta {
            id: d.id,
            name_id: d.name_id,
            name: d.name.to_string(),
            kind: d.kind as u8,
            trainer_kind: d.trainer_kind.map(|t| t as u8),
            stage: d.stage as u8,
            evolves_from: d.evolves_from,
            energy_type: d.energy_type as u8,
            hp: d.hp,
            weakness: d.weakness.map(|w| w as u8),
            resistance: d.resistance.map(|(t, v)| (t as u8, v)),
            retreat_cost: d.retreat_cost,
            prize_value: d.prize_value,
            flags: d.flags.0,
            attacks: d
                .attacks
                .iter()
                .enumerate()
                .map(|(idx, a)| AttackMeta {
                    card_id: d.id,
                    attack_idx: idx as u8,
                    name: a.name.to_string(),
                    cost: a.cost.iter().map(|e| *e as u8).collect(),
                    damage: a.damage,
                    extra: format!("{:?}", a.extra),
                })
                .collect(),
        })
        .collect()
}

/// Export a flat list of all attacks across the active card database.
pub fn all_attack_metadata() -> Vec<AttackMeta> {
    let mut out = Vec::new();
    for d in all_card_defs() {
        for (idx, a) in d.attacks.iter().enumerate() {
            out.push(AttackMeta {
                card_id: d.id,
                attack_idx: idx as u8,
                name: a.name.to_string(),
                cost: a.cost.iter().map(|e| *e as u8).collect(),
                damage: a.damage,
                extra: format!("{:?}", a.extra),
            });
        }
    }
    out
}

/// Publicly visible view of a single board Pokémon slot (Active or Bench).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotView {
    pub occupied: bool,
    pub top_card_def: CardDefId,
    pub pokemon_stack_defs: Vec<CardDefId>,
    pub energy_defs: Vec<CardDefId>,
    pub tool_defs: Vec<CardDefId>,
    pub damage: u16,
    pub max_hp: u16,
    pub conditions: u8,
    pub played_turn: u16,
    pub ability_used_this_turn: bool,
    pub retreat_cost: u8,
}

impl SlotView {
    fn from_state(state: &GameState, owner: PlayerId, sref: SlotRef) -> Self {
        let slot = get_slot(state, owner, sref);
        if slot.is_empty() {
            return Self {
                occupied: false,
                top_card_def: 0,
                pokemon_stack_defs: Vec::new(),
                energy_defs: Vec::new(),
                tool_defs: Vec::new(),
                damage: 0,
                max_hp: 0,
                conditions: 0,
                played_turn: 0,
                ability_used_this_turn: false,
                retreat_cost: 0,
            };
        }
        let top_def = state.cards[slot.top_card().unwrap() as usize].def_id;
        let max_hp = query_max_hp(state, owner, sref);
        let retreat_cost = match sref {
            SlotRef::Active => query_retreat_cost(state, owner),
            SlotRef::Bench(_) => card_def(top_def).retreat_cost,
        };
        Self {
            occupied: true,
            top_card_def: top_def,
            pokemon_stack_defs: slot
                .pokemon_stack
                .as_slice()
                .iter()
                .map(|&c| state.cards[c as usize].def_id)
                .collect(),
            energy_defs: slot
                .energies
                .as_slice()
                .iter()
                .map(|&c| state.cards[c as usize].def_id)
                .collect(),
            tool_defs: slot
                .tools
                .as_slice()
                .iter()
                .map(|&c| state.cards[c as usize].def_id)
                .collect(),
            damage: slot.damage,
            max_hp,
            conditions: slot.conditions.0,
            played_turn: slot.played_turn,
            ability_used_this_turn: slot.ability_used_turn == state.turn && state.turn > 0,
            retreat_cost,
        }
    }
}

fn prizes_unrevealed(p: &[Option<CardDefId>; PRIZE_COUNT]) -> bool {
    p.iter().all(|slot| slot.is_none())
}

/// Strictly fog-of-war isolated observation from `viewer`'s legal perspective.
/// Modifying opponent's hidden hand, opponent's face-down prizes, or any unrevealed deck order
/// is guaranteed to leave `ObserverView` byte-for-byte identical.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObserverView {
    pub viewer: PlayerId,
    pub turn: u16,
    pub phase: GamePhase,
    pub active_player: PlayerId,
    pub first_player: PlayerId,
    pub acting_player: Option<PlayerId>,
    pub winner: Option<GameOutcome>,
    pub pending_kind: u8,
    pub pending_is_mine: bool,
    pub stadium_def: Option<CardDefId>,
    pub stadium_owner: Option<PlayerId>,

    // Viewer's zones
    pub my_hand: Vec<CardDefId>,
    pub my_deck_count: u8,
    pub my_discard: Vec<CardDefId>,
    pub my_lost_zone: Vec<CardDefId>,
    pub my_prizes_left: u8,
    pub my_face_up_prizes: [Option<CardDefId>; PRIZE_COUNT],
    /// Own face-down Prizes the viewer has legally looked at.
    #[serde(default, skip_serializing_if = "prizes_unrevealed")]
    pub my_revealed_prizes: [Option<CardDefId>; PRIZE_COUNT],
    pub my_active: SlotView,
    pub my_bench: Vec<SlotView>,
    pub my_bench_limit: u8,
    pub my_energy_attached_this_turn: bool,
    pub my_supporter_played_this_turn: bool,
    pub my_retreated_this_turn: bool,
    pub my_stadium_played_this_turn: bool,

    // Built-in legal card counter (Player Knowledge / Prize Tracker)
    pub my_has_searched_deck: bool,
    pub my_known_prize_pool: Vec<CardDefId>,
    pub my_known_deck_top: Vec<CardDefId>,
    pub my_known_deck_bottom: Vec<CardDefId>,
    pub my_known_bottom_unordered: bool,
    /// Populated only during an active deck-inspection PendingStep owned by `viewer`.
    pub my_search_visible_deck: Option<Vec<CardDefId>>,

    // Opponent's strictly public zones
    pub opp_hand_count: u8,
    /// Opponent's hand contents when legally revealed this turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opp_revealed_hand: Vec<CardDefId>,
    /// Opponent Prize cards revealed to this player this turn.
    #[serde(default, skip_serializing_if = "prizes_unrevealed")]
    pub opp_revealed_prizes: [Option<CardDefId>; PRIZE_COUNT],
    pub opp_deck_count: u8,
    pub opp_discard: Vec<CardDefId>,
    pub opp_lost_zone: Vec<CardDefId>,
    pub opp_prizes_left: u8,
    pub opp_face_up_prizes: [Option<CardDefId>; PRIZE_COUNT],
    pub opp_active: SlotView,
    pub opp_bench: Vec<SlotView>,
    pub opp_bench_limit: u8,
    pub opp_energy_attached_this_turn: bool,
    pub opp_supporter_played_this_turn: bool,
    pub opp_retreated_this_turn: bool,
    pub opp_stadium_played_this_turn: bool,

    // Fog-filtered event log & legal actions (non-empty only when `acting_player == Some(viewer)`)
    pub events: Vec<GameEvent>,
    pub legal_actions: Vec<usize>,
}

/// Full ground-truth omniscient view for Oracle Critics, Belief Networks, and replay analysis.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OmniscientView {
    pub observer: ObserverView,
    pub opp_hand: Vec<CardDefId>,
    pub my_deck: Vec<CardDefId>,
    pub opp_deck: Vec<CardDefId>,
    pub my_prizes: [Option<CardDefId>; PRIZE_COUNT],
    pub opp_prizes: [Option<CardDefId>; PRIZE_COUNT],
    pub all_events: Vec<GameEvent>,
}

#[inline]
pub fn pending_step_code(step: Option<PendingStep>) -> u8 {
    match step {
        None => 0,
        Some(PendingStep::SetupChooseActive { .. }) => 1,
        Some(PendingStep::SetupChooseBench { .. }) => 2,
        Some(PendingStep::SetupMulliganDraw { .. }) => 3,
        Some(PendingStep::DiscardHand { .. }) => 4,
        Some(PendingStep::DiscardHandFiltered { .. }) => 45,
        Some(PendingStep::DrawCards { .. }) => 5,
        Some(PendingStep::DrawUpTo { .. }) => 6,
        Some(PendingStep::ShuffleDeck { .. }) => 7,
        Some(PendingStep::ShuffleHandAndDraw { .. }) => 8,
        Some(PendingStep::BottomHandAndDraw { .. }) => 9,
        Some(PendingStep::DiscardHandAndDraw { .. }) => 10,
        Some(PendingStep::SearchDeck { .. }) => 11,
        Some(PendingStep::SearchDiscard { .. }) => 12,
        Some(PendingStep::LookTopDeckPick { .. }) => 13,
        Some(PendingStep::SearchTopDeck { .. }) => 14,
        Some(PendingStep::GustSwitch { .. }) => 15,
        Some(PendingStep::ChooseOwnSlot { .. }) => 16,
        Some(PendingStep::RareCandyChooseStage2 { .. }) => 17,
        Some(PendingStep::PlaceDamageCounters { .. }) => 18,
        Some(PendingStep::MoveDamageTarget { .. }) => 19,
        Some(PendingStep::DiscardBasicEnergyFromPlay { .. }) => 20,
        Some(PendingStep::DealAccumulatedDamage { .. }) => 21,
        Some(PendingStep::SnipeChooseTarget { .. }) => 22,
        Some(PendingStep::DiscardRetreatEnergy { .. }) => 23,
        Some(PendingStep::DiscardBenchToLimit { .. }) => 24,
        Some(PendingStep::ChoosePrizes { .. }) => 25,
        Some(PendingStep::PromoteActive { .. }) => 26,
        Some(PendingStep::ChooseOpponentHandCard { .. }) => 29,
        Some(PendingStep::ReorderTopDeck { .. }) => 30,
        Some(PendingStep::ChooseOption { .. }) => 42,
        Some(PendingStep::HandToDeck { .. }) => 43,
        Some(PendingStep::DiscardFromTop { .. }) => 44,
        Some(PendingStep::TopCardToBottom { .. }) => 31,
        Some(PendingStep::ShuffleOwnerDeck { .. }) => 32,
        Some(PendingStep::ChooseAttack { .. }) => 33,
        Some(PendingStep::MoveCountersToActive { .. }) => 34,
        Some(PendingStep::ChooseAttackLock { .. }) => 35,
        Some(PendingStep::EvolveFromDeckChoose { .. }) => 36,
        Some(PendingStep::MoveEnergyAny { .. }) => 37,
        Some(PendingStep::MoveEnergyChoice { .. }) => 49,
        Some(PendingStep::DiscardHandForDamage { .. }) => 50,
        Some(PendingStep::MoveOpponentEnergyChoice { .. }) => 51,
        Some(PendingStep::AttachHandEnergy { .. }) => 52,
        Some(PendingStep::DiscardEnergyForDamage { .. }) => 53,
        Some(PendingStep::HandToBottom { .. }) => 54,
        Some(PendingStep::OpponentTopToBench { .. }) => 55,
        Some(PendingStep::ShuffleHandToDeck { .. }) => 56,
        Some(PendingStep::RevealHandPokemonForDamage { .. }) => 57,
        Some(PendingStep::PutCountersUntilRemainingHp { .. }) => 58,
        Some(PendingStep::KnockOutExactCounters { .. }) => 59,
        Some(PendingStep::ShuffleBenchToDeck { .. }) => 60,
        Some(PendingStep::MultiTargetDamage { .. }) => 61,
        Some(PendingStep::GustSwitchFiltered { .. }) => 62,
        Some(PendingStep::ChooseAttachedEnergyToHand { .. }) => 63,
        Some(PendingStep::TymeChoosePokemon { .. }) => 64,
        Some(PendingStep::MoveDamageAny { .. }) => 46,
        Some(PendingStep::ChooseOpponentDiscardTarget { .. }) => 47,
        Some(PendingStep::ChooseAttachedCard { .. }) => 48,
        Some(PendingStep::LookAtOpponentPrize { .. }) => 38,
        Some(PendingStep::LookAtOwnPrize { .. }) => 65,
        Some(PendingStep::ChooseRevealedAttack { .. }) => 39,
        Some(PendingStep::ChooseRevealedAttackIndex { .. }) => 41,
        Some(PendingStep::ExecuteCopiedAttack { .. }) => 40,
        Some(PendingStep::RunCheckState) => 27,
        Some(PendingStep::FinishEndTurn) => 28,
    }
}

impl GameState {
    /// Export the strictly fog-of-war isolated structured observation for `viewer`.
    pub fn observe_view(&self, viewer: PlayerId) -> ObserverView {
        let opp = opponent(viewer);
        let me = &self.players[viewer as usize];
        let op = &self.players[opp as usize];
        let acting = self.acting_player();

        let mut my_face_up_prizes = [None; PRIZE_COUNT];
        let mut my_revealed_prizes = [None; PRIZE_COUNT];
        for i in 0..PRIZE_COUNT {
            if let Some(c) = me.prizes[i].card {
                if me.prizes[i].face_up {
                    my_face_up_prizes[i] = Some(self.cards[c as usize].def_id);
                }
                let def_id = self.cards[c as usize].def_id;
                if me.own_prizes_seen[i] == Some(def_id) {
                    my_revealed_prizes[i] = Some(def_id);
                }
            }
        }
        let mut opp_face_up_prizes = [None; PRIZE_COUNT];
        for i in 0..PRIZE_COUNT {
            if let Some(c) = op.prizes[i].card {
                if op.prizes[i].face_up {
                    opp_face_up_prizes[i] = Some(self.cards[c as usize].def_id);
                }
            }
        }

        let mut my_known_deck_top: Vec<CardDefId> = me
            .knowledge
            .known_deck_top
            .as_slice()
            .iter()
            .rev()
            .map(|&c| self.cards[c as usize].def_id)
            .collect();
        let _ = &mut my_known_deck_top;

        let mut my_known_deck_bottom: Vec<CardDefId> = me
            .knowledge
            .known_deck_bottom
            .as_slice()
            .iter()
            .map(|&c| self.cards[c as usize].def_id)
            .collect();
        if me.knowledge.known_bottom_unordered {
            my_known_deck_bottom.sort_unstable();
        }

        let my_search_visible_deck = match self.pending.top() {
            Some(PendingStep::SearchDeck { player, .. }) if player == viewer => Some(
                me.deck
                    .as_slice()
                    .iter()
                    .map(|&c| self.cards[c as usize].def_id)
                    .collect(),
            ),
            Some(PendingStep::LookTopDeckPick { player, count }) if player == viewer => {
                let len = me.deck.len();
                let start = len.saturating_sub(count as usize);
                Some(
                    me.deck.as_slice()[start..len]
                        .iter()
                        .map(|&c| self.cards[c as usize].def_id)
                        .collect(),
                )
            }
            Some(PendingStep::SearchTopDeck {
                player, look_count, ..
            }) if player == viewer => {
                let len = me.deck.len();
                let start = len.saturating_sub(look_count as usize);
                Some(
                    me.deck.as_slice()[start..len]
                        .iter()
                        .map(|&c| self.cards[c as usize].def_id)
                        .collect(),
                )
            }
            _ => None,
        };

        let legal_actions = if acting == Some(viewer) {
            let mask = self.legal_mask();
            mask.iter()
                .enumerate()
                .filter_map(|(idx, &ok)| if ok { Some(idx) } else { None })
                .collect()
        } else {
            Vec::new()
        };

        let my_bench = (0..MAX_BENCH)
            .map(|b| SlotView::from_state(self, viewer, SlotRef::Bench(b as u8)))
            .collect();
        let opp_bench = (0..MAX_BENCH)
            .map(|b| SlotView::from_state(self, opp, SlotRef::Bench(b as u8)))
            .collect();

        ObserverView {
            viewer,
            turn: self.turn,
            phase: self.phase,
            active_player: self.active_player,
            first_player: self.first_player,
            acting_player: acting,
            winner: self.winner,
            pending_kind: pending_step_code(self.pending.top()),
            pending_is_mine: acting == Some(viewer) && !self.pending.is_empty(),
            stadium_def: self
                .stadium
                .map(|(_, c)| self.cards[c as usize].def_id),
            stadium_owner: self.stadium.map(|(p, _)| p),
            my_hand: me
                .hand
                .as_slice()
                .iter()
                .map(|&c| self.cards[c as usize].def_id)
                .collect(),
            my_deck_count: me.deck.len() as u8,
            my_discard: me
                .discard
                .as_slice()
                .iter()
                .map(|&c| self.cards[c as usize].def_id)
                .collect(),
            my_lost_zone: me
                .lost_zone
                .as_slice()
                .iter()
                .map(|&c| self.cards[c as usize].def_id)
                .collect(),
            my_prizes_left: me.prizes_left() as u8,
            my_face_up_prizes,
            my_revealed_prizes,
            my_active: SlotView::from_state(self, viewer, SlotRef::Active),
            my_bench,
            my_bench_limit: me.bench_limit,
            my_energy_attached_this_turn: me.energy_attached_turn == self.turn && self.turn > 0,
            my_supporter_played_this_turn: me.supporter_played_turn == self.turn && self.turn > 0,
            my_retreated_this_turn: me.retreated_turn == self.turn && self.turn > 0,
            my_stadium_played_this_turn: me.stadium_played_turn == self.turn && self.turn > 0,
            my_has_searched_deck: me.knowledge.has_searched_deck,
            my_known_prize_pool: me.knowledge.known_prize_pool_slice().to_vec(),
            my_known_deck_top,
            my_known_deck_bottom,
            my_known_bottom_unordered: me.knowledge.known_bottom_unordered,
            my_search_visible_deck,
            opp_hand_count: op.hand.len() as u8,
            opp_revealed_prizes: {
                let mut out = [None; PRIZE_COUNT];
                if me.revealed_opp_prize_turn == self.turn {
                    let idx = me.revealed_opp_prize as usize;
                    if idx < PRIZE_COUNT {
                        out[idx] = op.prizes[idx]
                            .card
                            .map(|c| self.cards[c as usize].def_id);
                    }
                }
                out
            },
            opp_revealed_hand: if me.revealed_opp_hand_turn == self.turn {
                op.hand
                    .as_slice()
                    .iter()
                    .map(|&c| self.cards[c as usize].def_id)
                    .collect()
            } else {
                Vec::new()
            },
            opp_deck_count: op.deck.len() as u8,
            opp_discard: op
                .discard
                .as_slice()
                .iter()
                .map(|&c| self.cards[c as usize].def_id)
                .collect(),
            opp_lost_zone: op
                .lost_zone
                .as_slice()
                .iter()
                .map(|&c| self.cards[c as usize].def_id)
                .collect(),
            opp_prizes_left: op.prizes_left() as u8,
            opp_face_up_prizes,
            opp_active: SlotView::from_state(self, opp, SlotRef::Active),
            opp_bench,
            opp_bench_limit: op.bench_limit,
            opp_energy_attached_this_turn: op.energy_attached_turn == self.turn && self.turn > 0,
            opp_supporter_played_this_turn: op.supporter_played_turn == self.turn && self.turn > 0,
            opp_retreated_this_turn: op.retreated_turn == self.turn && self.turn > 0,
            opp_stadium_played_this_turn: op.stadium_played_turn == self.turn && self.turn > 0,
            events: self.event_log.visible_events(viewer),
            legal_actions,
        }
    }

    /// Export the full ground-truth omniscient view from `perspective` for Oracle Critics / Belief Networks.
    pub fn omniscient_view(&self, perspective: PlayerId) -> OmniscientView {
        let opp = opponent(perspective);
        let me = &self.players[perspective as usize];
        let op = &self.players[opp as usize];

        let mut my_prizes = [None; PRIZE_COUNT];
        let mut opp_prizes = [None; PRIZE_COUNT];
        for i in 0..PRIZE_COUNT {
            my_prizes[i] = me.prizes[i].card.map(|c| self.cards[c as usize].def_id);
            opp_prizes[i] = op.prizes[i].card.map(|c| self.cards[c as usize].def_id);
        }

        OmniscientView {
            observer: self.observe_view(perspective),
            opp_hand: op
                .hand
                .as_slice()
                .iter()
                .map(|&c| self.cards[c as usize].def_id)
                .collect(),
            my_deck: me
                .deck
                .as_slice()
                .iter()
                .map(|&c| self.cards[c as usize].def_id)
                .collect(),
            opp_deck: op
                .deck
                .as_slice()
                .iter()
                .map(|&c| self.cards[c as usize].def_id)
                .collect(),
            my_prizes,
            opp_prizes,
            all_events: self.event_log.all_events(),
        }
    }

    /// Zero-allocation, strictly fog-of-war isolated flat `f32` observation encoder.
    /// Writes exactly `OBS_DIM` floats into `out[..OBS_DIM]`.
    pub fn encode_obs(&self, viewer: PlayerId, out: &mut [f32]) {
        debug_assert!(out.len() >= OBS_DIM);
        let opp = opponent(viewer);
        let me = &self.players[viewer as usize];
        let op = &self.players[opp as usize];
        let acting = self.acting_player();

        for x in &mut out[..OBS_DIM] {
            *x = 0.0;
        }

        // 0..16: global features
        let mut idx = 0usize;
        out[idx] = (self.turn as f32 / 50.0).min(2.0);
        idx += 1;
        let phase_idx = match self.phase {
            GamePhase::Setup => 0,
            GamePhase::PlayerTurn => 1,
            GamePhase::Attack => 2,
            GamePhase::BetweenTurns => 3,
            GamePhase::Finished => 4,
        };
        out[idx + phase_idx] = 1.0;
        idx += 5;
        out[idx] = if self.active_player == viewer { 1.0 } else { 0.0 };
        idx += 1;
        out[idx] = if self.first_player == viewer { 1.0 } else { 0.0 };
        idx += 1;
        out[idx] = if acting == Some(viewer) { 1.0 } else { 0.0 };
        idx += 1;
        out[idx] = pending_step_code(self.pending.top()) as f32 / 30.0;
        idx += 1;
        out[idx] = if self.stadium.is_some() { 1.0 } else { 0.0 };
        idx += 1;
        out[idx] = match self.stadium {
            Some((p, _)) if p == viewer => 1.0,
            _ => 0.0,
        };
        idx += 1;
        out[idx] = me.bench_limit as f32 / MAX_BENCH as f32;
        idx += 1;
        out[idx] = op.bench_limit as f32 / MAX_BENCH as f32;
        idx += 1;
        out[idx] = if me.knowledge.has_searched_deck { 1.0 } else { 0.0 };
        idx += 1;
        out[idx] = if self.ability_lock_counter > 0 { 1.0 } else { 0.0 };
        idx += 1;

        // 16..28: my player scalars (12)
        out[idx] = me.deck.len() as f32 / 60.0;
        out[idx + 1] = me.hand.len() as f32 / 20.0;
        out[idx + 2] = me.discard.len() as f32 / 60.0;
        out[idx + 3] = me.lost_zone.len() as f32 / 60.0;
        out[idx + 4] = me.prizes_left() as f32 / PRIZE_COUNT as f32;
        out[idx + 5] = me.bench_count() as f32 / MAX_BENCH as f32;
        out[idx + 6] = if me.energy_attached_turn == self.turn && self.turn > 0 { 1.0 } else { 0.0 };
        out[idx + 7] = if me.supporter_played_turn == self.turn && self.turn > 0 { 1.0 } else { 0.0 };
        out[idx + 8] = if me.retreated_turn == self.turn && self.turn > 0 { 1.0 } else { 0.0 };
        out[idx + 9] = if me.stadium_played_turn == self.turn && self.turn > 0 { 1.0 } else { 0.0 };
        out[idx + 10] = me.knowledge.known_prize_pool_len as f32 / PRIZE_COUNT as f32;
        out[idx + 11] = me.knowledge.known_deck_bottom.len() as f32 / 16.0;
        idx += 12;

        // 28..38: opp player scalars (10)
        out[idx] = op.deck.len() as f32 / 60.0;
        out[idx + 1] = op.hand.len() as f32 / 20.0;
        out[idx + 2] = op.discard.len() as f32 / 60.0;
        out[idx + 3] = op.lost_zone.len() as f32 / 60.0;
        out[idx + 4] = op.prizes_left() as f32 / PRIZE_COUNT as f32;
        out[idx + 5] = op.bench_count() as f32 / MAX_BENCH as f32;
        out[idx + 6] = if op.energy_attached_turn == self.turn && self.turn > 0 { 1.0 } else { 0.0 };
        out[idx + 7] = if op.supporter_played_turn == self.turn && self.turn > 0 { 1.0 } else { 0.0 };
        out[idx + 8] = if op.retreated_turn == self.turn && self.turn > 0 { 1.0 } else { 0.0 };
        out[idx + 9] = if op.stadium_played_turn == self.turn && self.turn > 0 { 1.0 } else { 0.0 };
        idx += 10;

        // 38..326: board slots (2 * 9 * 16 = 288)
        for p in [viewer, opp] {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let slot = get_slot(self, p, sref);
                self.encode_slot(p, sref, slot, &mut out[idx..idx + 16]);
                idx += 16;
            }
        }
        debug_assert_eq!(idx, OBS_DIM);
    }

    #[inline]
    fn encode_slot(&self, owner: PlayerId, sref: SlotRef, slot: &PokemonSlot, out: &mut [f32]) {
        if slot.is_empty() {
            return;
        }
        let top_def_id = self.cards[slot.top_card().unwrap() as usize].def_id;
        let def = card_def(top_def_id);
        let max_hp = query_max_hp(self, owner, sref) as f32;
        let dmg = slot.damage as f32;
        out[0] = 1.0;
        out[1] = max_hp / 400.0;
        out[2] = dmg / 400.0;
        out[3] = (max_hp - dmg).max(0.0) / 400.0;
        out[4] = slot.energies.len() as f32 / 10.0;
        out[5] = slot.tools.len() as f32 / 4.0;
        out[6] = def.stage as u8 as f32 / 2.0;
        out[7] = if def.flags.contains(CardFlags::IS_EX) { 1.0 } else { 0.0 };
        out[8] = if def.flags.contains(CardFlags::IS_TERA) { 1.0 } else { 0.0 };
        out[9] = if slot.conditions.has(SC::POISONED) { 1.0 } else { 0.0 };
        out[10] = if slot.conditions.has(SC::BURNED) { 1.0 } else { 0.0 };
        out[11] = if slot.conditions.has(SC::ASLEEP) { 1.0 } else { 0.0 };
        out[12] = if slot.conditions.has(SC::PARALYZED) { 1.0 } else { 0.0 };
        out[13] = if slot.conditions.has(SC::CONFUSED) { 1.0 } else { 0.0 };
        out[14] = if slot.ability_used_turn == self.turn && self.turn > 0 { 1.0 } else { 0.0 };
        out[15] = def.retreat_cost as f32 / 5.0;
    }

    /// Zero-allocation, strictly fog-of-war isolated card-ID tensor encoder for embedding lookups.
    /// Writes exactly `OBS_IDS_DIM` `i32`s (`-1` = empty/padding).
    pub fn encode_obs_ids(&self, viewer: PlayerId, out: &mut [i32]) {
        debug_assert!(out.len() >= OBS_IDS_DIM);
        for x in &mut out[..OBS_IDS_DIM] {
            *x = -1;
        }
        let opp = opponent(viewer);
        let me = &self.players[viewer as usize];
        let op = &self.players[opp as usize];

        let mut idx = 0usize;
        // 0: stadium
        if let Some((_, c)) = self.stadium {
            out[idx] = self.cards[c as usize].def_id as i32;
        }
        idx += 1;

        // 1..19: my board top pokemon (9) + tools (9)
        for s in 0..MAX_SLOTS {
            let slot = get_slot(self, viewer, SlotRef::from_index(s).unwrap());
            if let Some(c) = slot.top_card() {
                out[idx + s] = self.cards[c as usize].def_id as i32;
            }
            if let Some(t) = slot.tools.top() {
                out[idx + MAX_SLOTS + s] = self.cards[t as usize].def_id as i32;
            }
        }
        idx += 2 * MAX_SLOTS;

        // 19..37: opp board top pokemon (9) + tools (9)
        for s in 0..MAX_SLOTS {
            let slot = get_slot(self, opp, SlotRef::from_index(s).unwrap());
            if let Some(c) = slot.top_card() {
                out[idx + s] = self.cards[c as usize].def_id as i32;
            }
            if let Some(t) = slot.tools.top() {
                out[idx + MAX_SLOTS + s] = self.cards[t as usize].def_id as i32;
            }
        }
        idx += 2 * MAX_SLOTS;

        // 37..57: my hand (up to 20)
        for (i, &c) in me.hand.as_slice().iter().take(20).enumerate() {
            out[idx + i] = self.cards[c as usize].def_id as i32;
        }
        idx += 20;

        // 57..73: my discard most-recent 16
        let my_disc = me.discard.as_slice();
        let my_disc_start = my_disc.len().saturating_sub(16);
        for (i, &c) in my_disc[my_disc_start..].iter().enumerate() {
            out[idx + i] = self.cards[c as usize].def_id as i32;
        }
        idx += 16;

        // 73..89: opp discard most-recent 16
        let opp_disc = op.discard.as_slice();
        let opp_disc_start = opp_disc.len().saturating_sub(16);
        for (i, &c) in opp_disc[opp_disc_start..].iter().enumerate() {
            out[idx + i] = self.cards[c as usize].def_id as i32;
        }
        idx += 16;

        // 89..95: my known prize pool (6, already sorted)
        for (i, &def_id) in me.knowledge.known_prize_pool_slice().iter().enumerate() {
            out[idx + i] = def_id as i32;
        }
        idx += PRIZE_COUNT;

        // 95..99: my known deck top (up to 4, top-first)
        for (i, &c) in me.knowledge.known_deck_top.as_slice().iter().rev().take(4).enumerate() {
            out[idx + i] = self.cards[c as usize].def_id as i32;
        }
        idx += 4;

        // 99..107: my known deck bottom (up to 8; sorted if unordered)
        let mut bot = [0u16; 16];
        let bot_slice = me.knowledge.known_deck_bottom.as_slice();
        let bot_n = bot_slice.len().min(16);
        for i in 0..bot_n {
            bot[i] = self.cards[bot_slice[i] as usize].def_id;
        }
        if me.knowledge.known_bottom_unordered {
            bot[..bot_n].sort_unstable();
        }
        for i in 0..bot_n.min(8) {
            out[idx + i] = bot[i] as i32;
        }
        idx += 8;
        debug_assert_eq!(idx, OBS_IDS_DIM);
    }

    /// Zero-allocation omniscient `f32` encoder for Asymmetric Actor-Critic / Oracle Critic.
    /// Writes `OMNISCIENT_DIM` floats (`OBS_DIM` base + 64 oracle hidden-zone summary features).
    pub fn encode_omniscient(&self, perspective: PlayerId, out: &mut [f32]) {
        debug_assert!(out.len() >= OMNISCIENT_DIM);
        self.encode_obs(perspective, &mut out[..OBS_DIM]);

        let opp = opponent(perspective);
        let me = &self.players[perspective as usize];
        let op = &self.players[opp as usize];

        let mut idx = OBS_DIM;
        self.encode_zone_summary(op.hand.as_slice(), 20.0, &mut out[idx..idx + 16]);
        idx += 16;
        self.encode_zone_summary(me.deck.as_slice(), 60.0, &mut out[idx..idx + 16]);
        idx += 16;
        self.encode_zone_summary(op.deck.as_slice(), 60.0, &mut out[idx..idx + 16]);
        idx += 16;

        let mut my_p = [0u8; PRIZE_COUNT];
        let mut my_pn = 0usize;
        for slot in &me.prizes {
            if let Some(c) = slot.card {
                my_p[my_pn] = c;
                my_pn += 1;
            }
        }
        self.encode_prize_summary(&my_p[..my_pn], &mut out[idx..idx + 8]);
        idx += 8;

        let mut opp_p = [0u8; PRIZE_COUNT];
        let mut opp_pn = 0usize;
        for slot in &op.prizes {
            if let Some(c) = slot.card {
                opp_p[opp_pn] = c;
                opp_pn += 1;
            }
        }
        self.encode_prize_summary(&opp_p[..opp_pn], &mut out[idx..idx + 8]);
        idx += 8;
        debug_assert_eq!(idx, OMNISCIENT_DIM);
    }

    fn encode_zone_summary(&self, cards: &[u8], denom: f32, out: &mut [f32]) {
        for x in out.iter_mut() {
            *x = 0.0;
        }
        let mut pokemon = 0u32;
        let mut basic = 0u32;
        let mut evo = 0u32;
        let mut ex = 0u32;
        let mut item = 0u32;
        let mut supporter = 0u32;
        let mut stadium = 0u32;
        let mut tool = 0u32;
        let mut energy = 0u32;
        let mut basic_energy = 0u32;
        let mut hp_sum = 0u32;
        let mut hp_max = 0u16;

        for &c in cards {
            let def = card_def(self.cards[c as usize].def_id);
            match def.kind {
                CardKind::Pokemon => {
                    pokemon += 1;
                    if def.stage == Stage::Basic {
                        basic += 1;
                    } else {
                        evo += 1;
                    }
                    if def.flags.contains(CardFlags::IS_EX) {
                        ex += 1;
                    }
                    hp_sum += def.hp as u32;
                    if def.hp > hp_max {
                        hp_max = def.hp;
                    }
                }
                CardKind::Trainer => match def.trainer_kind {
                    Some(TrainerKind::Item) => item += 1,
                    Some(TrainerKind::Supporter) => supporter += 1,
                    Some(TrainerKind::Stadium) => stadium += 1,
                    Some(TrainerKind::Tool) => tool += 1,
                    None => {}
                },
                CardKind::Energy => {
                    energy += 1;
                    if def.flags.contains(CardFlags::IS_BASIC_ENERGY) {
                        basic_energy += 1;
                    }
                }
            }
        }

        out[0] = pokemon as f32 / denom;
        out[1] = basic as f32 / denom;
        out[2] = evo as f32 / denom;
        out[3] = ex as f32 / denom;
        out[4] = item as f32 / denom;
        out[5] = supporter as f32 / denom;
        out[6] = stadium as f32 / denom;
        out[7] = tool as f32 / denom;
        out[8] = energy as f32 / denom;
        out[9] = basic_energy as f32 / denom;
        out[10] = if pokemon > 0 {
            (hp_sum as f32 / pokemon as f32) / 400.0
        } else {
            0.0
        };
        out[11] = hp_max as f32 / 400.0;
        out[12] = if supporter > 0 { 1.0 } else { 0.0 };
        out[13] = if energy > 0 { 1.0 } else { 0.0 };
        out[14] = if basic > 0 { 1.0 } else { 0.0 };
        out[15] = cards.len() as f32 / denom;
    }

    fn encode_prize_summary(&self, cards: &[u8], out: &mut [f32]) {
        for x in out.iter_mut() {
            *x = 0.0;
        }
        let mut pokemon = 0u32;
        let mut ex = 0u32;
        let mut trainer = 0u32;
        let mut supporter = 0u32;
        let mut energy = 0u32;
        let mut basic_energy = 0u32;
        let mut ace_spec = 0u32;
        for &c in cards {
            let def = card_def(self.cards[c as usize].def_id);
            match def.kind {
                CardKind::Pokemon => {
                    pokemon += 1;
                    if def.flags.contains(CardFlags::IS_EX) {
                        ex += 1;
                    }
                }
                CardKind::Trainer => {
                    trainer += 1;
                    if def.trainer_kind == Some(TrainerKind::Supporter) {
                        supporter += 1;
                    }
                }
                CardKind::Energy => {
                    energy += 1;
                    if def.flags.contains(CardFlags::IS_BASIC_ENERGY) {
                        basic_energy += 1;
                    }
                }
            }
            if def.flags.contains(CardFlags::IS_ACE_SPEC) {
                ace_spec += 1;
            }
        }
        let d = PRIZE_COUNT as f32;
        out[0] = pokemon as f32 / d;
        out[1] = ex as f32 / d;
        out[2] = trainer as f32 / d;
        out[3] = supporter as f32 / d;
        out[4] = energy as f32 / d;
        out[5] = basic_energy as f32 / d;
        out[6] = ace_spec as f32 / d;
        out[7] = cards.len() as f32 / d;
    }
}
