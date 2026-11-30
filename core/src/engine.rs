use crate::action::{Action, MAX_ATTACKS, MAX_MULLIGAN_DRAW_SELECT, N_ACTIONS};
use crate::cards::{AttackExtra, CARD_PROBE_DISCARD_DRAW, card_def};
use crate::effect::{
    apply_weakness_resistance, can_pay_energy_cost, can_play_trainer, first_occupied_bench,
    get_slot, get_slot_mut, has_outgoing_attack_bonus, is_slot_cannot_attack,
    is_slot_cannot_retreat, query_bench_limit, query_max_hp, query_provided_energy,
    query_retreat_cost, resolve_put_damage_hooks,
};
use crate::pending::{PendingStack, PendingStep, StepCtx};
use crate::rng::Rng;
use crate::state::{
    CardInst, Expiry, GameOutcome, GamePhase, GameState, ModifierKind, PlayerState, PokemonSlot,
    TimedModifier,
};
use crate::types::{
    CardDefId, CardInstId, CardKind, DECK_SIZE, MAX_BENCH, MAX_SLOTS, PRIZE_COUNT, PlayerId,
    SlotRef, SpecialConditions as SC, Stage, TOTAL_CARDS, TrainerKind, opponent,
};

const MAX_MULLIGAN_LOOPS: u8 = 50;
const MAX_AUTO_STEPS: usize = 64;

impl GameState {
    /// Create a new deterministic 60-card PTCG match from two decklists and a seed.
    pub fn new(deck0: [CardDefId; DECK_SIZE], deck1: [CardDefId; DECK_SIZE], seed: u64) -> Self {
        let mut rng = Rng::from_seed(seed);
        let mut cards = [CardInst::default(); TOTAL_CARDS];
        let mut players = [PlayerState::new(), PlayerState::new()];

        for i in 0..DECK_SIZE {
            cards[i] = CardInst {
                def_id: deck0[i],
                owner: 0,
            };
            players[0].deck.push(i as CardInstId);

            cards[DECK_SIZE + i] = CardInst {
                def_id: deck1[i],
                owner: 1,
            };
            players[1].deck.push((DECK_SIZE + i) as CardInstId);
        }

        let first_player = if rng.flip_coin() { 0 } else { 1 };

        let mut game = Self {
            cards,
            players,
            stadium: None,
            phase: GamePhase::Setup,
            turn: 0,
            active_player: first_player,
            first_player,
            winner: None,
            rng,
            pending: PendingStack::new(),
            step_ctx: StepCtx::default(),
            ability_lock_counter: 0,
        };

        game.run_opening_draw_and_mulligans();
        game
    }

    /// Reseed the RNG (essential when cloning for MCTS/lookahead to prevent future leakage!).
    pub fn reseed(&mut self, new_seed: u64) {
        self.rng = Rng::from_seed(new_seed);
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }

    pub fn is_over(&self) -> bool {
        self.phase == GamePhase::Finished
    }

    /// Which player must supply the next `Action` (or `None` if game is over).
    pub fn acting_player(&self) -> Option<PlayerId> {
        if self.phase == GamePhase::Finished {
            return None;
        }
        if let Some(top) = self.pending.top() {
            top.acting_player()
        } else {
            Some(self.active_player)
        }
    }

    fn has_basic_in_hand(&self, p: PlayerId) -> bool {
        self.players[p as usize].hand.as_slice().iter().any(|&id| {
            let def = card_def(self.cards[id as usize].def_id);
            def.kind == CardKind::Pokemon && def.stage == Stage::Basic
        })
    }

    fn run_opening_draw_and_mulligans(&mut self) {
        for p in 0..2u8 {
            loop {
                self.rng.shuffle(self.players[p as usize].deck.as_mut_slice());
                for _ in 0..7 {
                    if let Some(c) = self.players[p as usize].deck.pop() {
                        self.players[p as usize].hand.push(c);
                    }
                }
                if self.has_basic_in_hand(p) || self.players[p as usize].mulligans >= MAX_MULLIGAN_LOOPS {
                    break;
                }
                self.players[p as usize].mulligans += 1;
                while let Some(c) = self.players[p as usize].hand.pop() {
                    self.players[p as usize].deck.push(c);
                }
            }
        }

        // Deal 6 prizes immediately after opening hands are locked (standard PTCG setup).
        for p in 0..2u8 {
            for slot in 0..PRIZE_COUNT {
                if let Some(c) = self.players[p as usize].deck.pop() {
                    self.players[p as usize].prizes[slot].card = Some(c);
                    self.players[p as usize].prizes[slot].face_up = false;
                }
            }
        }

        // Push Setup steps in reverse order onto the LIFO stack:
        // 1. P0 chooses Active, P1 chooses Active
        // 2. P0 chooses Bench, P1 chooses Bench
        // 3. Optional Mulligan Draw for the player with fewer mulligans
        let m0 = self.players[0].mulligans;
        let m1 = self.players[1].mulligans;
        if m0 > m1 {
            let diff = (m0 - m1).min((MAX_MULLIGAN_DRAW_SELECT - 1) as u8);
            let max_draw = diff.min(self.players[1].deck.len() as u8);
            if max_draw > 0 {
                self.pending.push(PendingStep::SetupMulliganDraw {
                    player: 1,
                    max_draw,
                });
            }
        } else if m1 > m0 {
            let diff = (m1 - m0).min((MAX_MULLIGAN_DRAW_SELECT - 1) as u8);
            let max_draw = diff.min(self.players[0].deck.len() as u8);
            if max_draw > 0 {
                self.pending.push(PendingStep::SetupMulliganDraw {
                    player: 0,
                    max_draw,
                });
            }
        }

        self.pending.push(PendingStep::SetupChooseBench { player: 1 });
        self.pending.push(PendingStep::SetupChooseBench { player: 0 });
        self.pending.push(PendingStep::SetupChooseActive { player: 1 });
        self.pending.push(PendingStep::SetupChooseActive { player: 0 });
    }

    /// Exact legal action mask over all `N_ACTIONS` discrete actions (read-only `&self`).
    pub fn legal_mask(&self) -> [bool; N_ACTIONS] {
        let mut mask = [false; N_ACTIONS];
        if self.phase == GamePhase::Finished {
            return mask;
        }

        if let Some(top) = self.pending.top() {
            match top {
                PendingStep::SetupChooseActive { player } => {
                    let hand = &self.players[player as usize].hand;
                    for (i, &id) in hand.as_slice().iter().enumerate() {
                        let def = card_def(self.cards[id as usize].def_id);
                        if def.kind == CardKind::Pokemon && def.stage == Stage::Basic {
                            mask[Action::SelectHand(i as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::SetupChooseBench { player } => {
                    mask[Action::EndOrDone.encode()] = true;
                    let pl = &self.players[player as usize];
                    if pl.first_empty_bench().is_some() {
                        for (i, &id) in pl.hand.as_slice().iter().enumerate() {
                            let def = card_def(self.cards[id as usize].def_id);
                            if def.kind == CardKind::Pokemon && def.stage == Stage::Basic {
                                mask[Action::SelectHand(i as u8).encode()] = true;
                            }
                        }
                    }
                }
                PendingStep::SetupMulliganDraw { max_draw, .. } => {
                    let cap = (max_draw as usize).min(MAX_MULLIGAN_DRAW_SELECT - 1);
                    for n in 0..=cap {
                        mask[Action::SelectNumber(n as u8).encode()] = true;
                    }
                }
                PendingStep::DiscardHand { player, .. } => {
                    let len = self.players[player as usize].hand.len();
                    for i in 0..len {
                        mask[Action::SelectHand(i as u8).encode()] = true;
                    }
                }
                PendingStep::DiscardRetreatEnergy { player, .. } => {
                    let len = self.players[player as usize].active.energies.len();
                    for i in 0..len {
                        mask[Action::SelectActiveEnergy(i as u8).encode()] = true;
                    }
                }
                PendingStep::DiscardBenchToLimit { player, .. } => {
                    let pl = &self.players[player as usize];
                    for b in 0..MAX_BENCH {
                        if !pl.bench[b].is_empty() {
                            mask[Action::SelectBench(b as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::ChoosePrizes { player, .. } => {
                    let pl = &self.players[player as usize];
                    for p in 0..PRIZE_COUNT {
                        if pl.prizes[p].card.is_some() {
                            mask[Action::SelectPrize(p as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::PromoteActive { player } => {
                    let pl = &self.players[player as usize];
                    for b in 0..MAX_BENCH {
                        if !pl.bench[b].is_empty() {
                            mask[Action::SelectBench(b as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::DrawCards { .. }
                | PendingStep::RunCheckState
                | PendingStep::FinishEndTurn => {}
            }
            return mask;
        }

        // Main PlayerTurn phase
        if self.phase != GamePhase::PlayerTurn {
            return mask;
        }
        let p = self.active_player;
        let pl = &self.players[p as usize];

        // 1. Always legal to end turn during PlayerTurn
        mask[Action::EndOrDone.encode()] = true;

        // 2. Hand cards: Play Basic to bench, play Trainer, attach Energy, or Evolve
        let can_attach_energy = pl.energy_attached_turn != self.turn;
        let can_bench_basic = pl.first_empty_bench().is_some();

        for (h_idx, &inst_id) in pl.hand.as_slice().iter().enumerate() {
            let def = card_def(self.cards[inst_id as usize].def_id);
            match def.kind {
                CardKind::Pokemon => {
                    if def.stage == Stage::Basic {
                        if can_bench_basic {
                            mask[Action::SelectHand(h_idx as u8).encode()] = true;
                        }
                    } else if self.turn > 1 {
                        // Evolution: check Active (slot 0) and Bench (slots 1..=8)
                        for s_idx in 0..MAX_SLOTS {
                            let sref = SlotRef::from_index(s_idx).unwrap();
                            let slot = get_slot(self, p, sref);
                            if self.can_evolve_slot(slot, def.id) {
                                mask[Action::PlayHandOnSlot {
                                    hand_idx: h_idx as u8,
                                    slot_idx: s_idx as u8,
                                }
                                .encode()] = true;
                            }
                        }
                    }
                }
                CardKind::Energy => {
                    if can_attach_energy {
                        for s_idx in 0..MAX_SLOTS {
                            let sref = SlotRef::from_index(s_idx).unwrap();
                            if !get_slot(self, p, sref).is_empty() {
                                mask[Action::PlayHandOnSlot {
                                    hand_idx: h_idx as u8,
                                    slot_idx: s_idx as u8,
                                }
                                .encode()] = true;
                            }
                        }
                    }
                }
                CardKind::Trainer => {
                    if can_play_trainer(self, p, def.id) {
                        mask[Action::SelectHand(h_idx as u8).encode()] = true;
                    }
                }
            }
        }

        // 3. Retreat
        if pl.retreated_turn != self.turn
            && !pl.active.is_empty()
            && !pl.active.conditions.has(SC::ASLEEP)
            && !pl.active.conditions.has(SC::PARALYZED)
            && !is_slot_cannot_retreat(self, p)
        {
            let retreat_cost = query_retreat_cost(self, p);
            if pl.active.energies.len() >= retreat_cost as usize {
                for b in 0..MAX_BENCH {
                    if !pl.bench[b].is_empty() {
                        mask[Action::RetreatToBench(b as u8).encode()] = true;
                    }
                }
            }
        }

        // 4. Attacks
        let first_turn_blocked = self.turn == 1 && p == self.first_player;
        if !first_turn_blocked
            && !pl.active.is_empty()
            && !pl.active.conditions.has(SC::ASLEEP)
            && !pl.active.conditions.has(SC::PARALYZED)
            && !is_slot_cannot_attack(self, p)
        {
            if let Some(top_id) = pl.active.top_card() {
                let def = card_def(self.cards[top_id as usize].def_id);
                let provided = query_provided_energy(self, &pl.active);
                for (a_idx, atk) in def.attacks.iter().enumerate().take(MAX_ATTACKS) {
                    if can_pay_energy_cost(&provided, atk.cost) {
                        mask[Action::Attack(a_idx as u8).encode()] = true;
                    }
                }
            }
        }

        mask
    }

    fn can_evolve_slot(&self, slot: &PokemonSlot, evo_def_id: CardDefId) -> bool {
        if slot.is_empty() || slot.played_turn >= self.turn {
            return false;
        }
        let Some(top_id) = slot.top_card() else {
            return false;
        };
        let top_def_id = self.cards[top_id as usize].def_id;
        card_def(evo_def_id).evolves_from == Some(top_def_id)
    }

    pub fn step_index(&mut self, action_idx: usize) -> Result<(), &'static str> {
        let act = Action::decode(action_idx).ok_or("invalid action index")?;
        self.step(act)
    }

    /// Execute one atomic action, then advance all automatic steps until next player decision or GameOver.
    pub fn step(&mut self, action: Action) -> Result<(), &'static str> {
        if self.phase == GamePhase::Finished {
            return Err("game is already finished");
        }
        let mask = self.legal_mask();
        if !mask[action.encode()] {
            return Err("illegal action");
        }

        if let Some(top) = self.pending.top() {
            self.apply_pending_action(top, action)?;
        } else {
            self.apply_turn_action(action)?;
        }

        self.drain_automatic_steps();
        Ok(())
    }

    fn apply_pending_action(&mut self, step: PendingStep, action: Action) -> Result<(), &'static str> {
        match (step, action) {
            (PendingStep::SetupChooseActive { player }, Action::SelectHand(h)) => {
                self.pending.pop();
                let card = self.players[player as usize]
                    .hand
                    .remove_at(h as usize)
                    .ok_or("bad hand idx")?;
                let active = &mut self.players[player as usize].active;
                active.pokemon_stack.push(card);
                active.played_turn = 0;
                Ok(())
            }
            (PendingStep::SetupChooseBench { .. }, Action::EndOrDone) => {
                self.pending.pop();
                if self.pending.is_empty() {
                    self.start_turn_one();
                }
                Ok(())
            }
            (PendingStep::SetupChooseBench { player }, Action::SelectHand(h)) => {
                let slot_idx = self.players[player as usize]
                    .first_empty_bench()
                    .ok_or("bench full")?;
                let card = self.players[player as usize]
                    .hand
                    .remove_at(h as usize)
                    .ok_or("bad hand idx")?;
                let slot = &mut self.players[player as usize].bench[slot_idx];
                slot.pokemon_stack.push(card);
                slot.played_turn = 0;
                // Stay in SetupChooseBench unless no more basics or bench is full
                if self.players[player as usize].first_empty_bench().is_none()
                    || !self.has_basic_in_hand(player)
                {
                    self.pending.pop();
                    if self.pending.is_empty() {
                        self.start_turn_one();
                    }
                }
                Ok(())
            }
            (PendingStep::SetupMulliganDraw { player, .. }, Action::SelectNumber(n)) => {
                self.pending.pop();
                for _ in 0..n {
                    if let Some(c) = self.players[player as usize].deck.pop() {
                        self.players[player as usize].hand.push(c);
                    }
                }
                if self.pending.is_empty() {
                    self.start_turn_one();
                }
                Ok(())
            }
            (PendingStep::DiscardHand { player, remaining }, Action::SelectHand(h)) => {
                let card = self.players[player as usize]
                    .hand
                    .remove_at(h as usize)
                    .ok_or("bad hand idx")?;
                self.players[player as usize].discard.push(card);
                self.step_ctx.push_selected(card);
                if remaining <= 1 {
                    self.pending.pop();
                } else if let Some(PendingStep::DiscardHand { remaining: r, .. }) =
                    self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (
                PendingStep::DiscardRetreatEnergy {
                    player,
                    bench_idx,
                    remaining,
                },
                Action::SelectActiveEnergy(e_idx),
            ) => {
                let card = self.players[player as usize]
                    .active
                    .energies
                    .remove_at(e_idx as usize)
                    .ok_or("bad energy idx")?;
                self.players[player as usize].discard.push(card);
                if remaining <= 1 {
                    self.pending.pop();
                    self.complete_retreat_swap(player, bench_idx);
                } else if let Some(PendingStep::DiscardRetreatEnergy { remaining: r, .. }) =
                    self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (
                PendingStep::DiscardBenchToLimit {
                    player,
                    target_limit,
                },
                Action::SelectBench(b_idx),
            ) => {
                self.discard_pokemon_slot(player, SlotRef::Bench(b_idx));
                if self.players[player as usize].bench_count() <= target_limit as usize {
                    self.pending.pop();
                }
                Ok(())
            }
            (PendingStep::ChoosePrizes { player, remaining }, Action::SelectPrize(p_idx)) => {
                let card = self.players[player as usize].prizes[p_idx as usize]
                    .card
                    .take()
                    .ok_or("empty prize slot")?;
                self.players[player as usize].prizes[p_idx as usize].face_up = false;
                self.players[player as usize].hand.push(card);
                if remaining <= 1 || self.players[player as usize].prizes_left() == 0 {
                    self.pending.pop();
                } else if let Some(PendingStep::ChoosePrizes { remaining: r, .. }) =
                    self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (PendingStep::PromoteActive { player }, Action::SelectBench(b_idx)) => {
                self.pending.pop();
                self.players[player as usize]
                    .active
                    .reset_empty();
                let promoted = self.players[player as usize].bench[b_idx as usize];
                self.players[player as usize].bench[b_idx as usize].reset_empty();
                self.players[player as usize].active = promoted;
                Ok(())
            }
            _ => Err("action does not match pending step"),
        }
    }

    fn start_turn_one(&mut self) {
        self.phase = GamePhase::PlayerTurn;
        self.turn = 1;
        self.active_player = self.first_player;
        // First player skips draw on Turn 1.
    }

    fn apply_turn_action(&mut self, action: Action) -> Result<(), &'static str> {
        let p = self.active_player;
        match action {
            Action::EndOrDone => {
                self.pending.push(PendingStep::FinishEndTurn);
                Ok(())
            }
            Action::SelectHand(h_idx) => {
                let inst_id = self.players[p as usize]
                    .hand
                    .get(h_idx as usize)
                    .ok_or("bad hand idx")?;
                let def = card_def(self.cards[inst_id as usize].def_id);
                match def.kind {
                    CardKind::Pokemon => {
                        let b_idx = self.players[p as usize]
                            .first_empty_bench()
                            .ok_or("bench full")?;
                        let card = self.players[p as usize]
                            .hand
                            .remove_at(h_idx as usize)
                            .unwrap();
                        let slot = &mut self.players[p as usize].bench[b_idx];
                        slot.pokemon_stack.push(card);
                        slot.played_turn = self.turn;
                        Ok(())
                    }
                    CardKind::Trainer => self.play_trainer_from_hand(p, h_idx as usize, def.id),
                    CardKind::Energy => Err("energy requires target slot"),
                }
            }
            Action::PlayHandOnSlot { hand_idx, slot_idx } => {
                let sref = SlotRef::from_index(slot_idx as usize).ok_or("bad slot")?;
                let card = self.players[p as usize]
                    .hand
                    .remove_at(hand_idx as usize)
                    .ok_or("bad hand idx")?;
                let def = card_def(self.cards[card as usize].def_id);
                match def.kind {
                    CardKind::Energy => {
                        self.players[p as usize].energy_attached_turn = self.turn;
                        get_slot_mut(self, p, sref).energies.push(card);
                        Ok(())
                    }
                    CardKind::Pokemon => {
                        let cur_turn = self.turn;
                        let slot = get_slot_mut(self, p, sref);
                        slot.pokemon_stack.push(card);
                        slot.played_turn = cur_turn;
                        slot.clear_on_leave_active_or_evolve();
                        self.pending.push(PendingStep::RunCheckState);
                        Ok(())
                    }
                    CardKind::Trainer => Err("trainer not played via PlayHandOnSlot"),
                }
            }
            Action::RetreatToBench(b_idx) => {
                let cost = query_retreat_cost(self, p);
                self.players[p as usize].retreated_turn = self.turn;
                if cost == 0 {
                    self.complete_retreat_swap(p, b_idx);
                } else {
                    self.pending.push(PendingStep::DiscardRetreatEnergy {
                        player: p,
                        bench_idx: b_idx,
                        remaining: cost,
                    });
                }
                Ok(())
            }
            Action::Attack(a_idx) => {
                self.execute_attack(p, a_idx as usize);
                Ok(())
            }
            _ => Err("unexpected action during PlayerTurn"),
        }
    }

    fn play_trainer_from_hand(
        &mut self,
        player: PlayerId,
        hand_idx: usize,
        def_id: CardDefId,
    ) -> Result<(), &'static str> {
        let card = self.players[player as usize]
            .hand
            .remove_at(hand_idx)
            .ok_or("bad hand idx")?;
        let def = card_def(def_id);
        match def.trainer_kind {
            Some(TrainerKind::Item) => {
                self.players[player as usize].discard.push(card);
                if def_id == CARD_PROBE_DISCARD_DRAW {
                    self.step_ctx.reset();
                    self.step_ctx.source_card = Some(def_id);
                    // LIFO: push DrawCards(2) first, then DiscardHand(2) on top!
                    self.pending.push(PendingStep::RunCheckState);
                    self.pending.push(PendingStep::DrawCards { player, count: 2 });
                    self.pending.push(PendingStep::DiscardHand {
                        player,
                        remaining: 2,
                    });
                }
                Ok(())
            }
            Some(TrainerKind::Stadium) => {
                self.players[player as usize].stadium_played_turn = self.turn;
                if let Some((old_owner, old_stad)) = self.stadium.take() {
                    self.players[old_owner as usize].discard.push(old_stad);
                }
                self.stadium = Some((player, card));
                // Trigger SBA check_state immediately (e.g. HP aura lost -> KO, bench 8->5 shrink!)
                self.pending.push(PendingStep::RunCheckState);
                Ok(())
            }
            Some(TrainerKind::Supporter) => {
                self.players[player as usize].supporter_played_turn = self.turn;
                self.players[player as usize].playing_trainer = Some(card);
                self.pending.push(PendingStep::RunCheckState);
                Ok(())
            }
            _ => Err("unsupported trainer kind"),
        }
    }

    fn complete_retreat_swap(&mut self, player: PlayerId, bench_idx: u8) {
        let pl = &mut self.players[player as usize];
        let mut old_active = pl.active;
        old_active.clear_on_leave_active_or_evolve();
        let new_active = pl.bench[bench_idx as usize];
        pl.active = new_active;
        pl.bench[bench_idx as usize] = old_active;
        self.pending.push(PendingStep::RunCheckState);
    }

    fn execute_attack(&mut self, attacker: PlayerId, attack_idx: usize) {
        self.phase = GamePhase::Attack;
        let defender = opponent(attacker);

        // Always end turn after attack resolves (push FinishEndTurn then RunCheckState on top).
        self.pending.push(PendingStep::FinishEndTurn);
        self.pending.push(PendingStep::RunCheckState);

        // Confusion check: tails places 3 damage counters (30) on self and ends attack.
        if self.players[attacker as usize].active.conditions.has(SC::CONFUSED) {
            if !self.rng.flip_coin() {
                self.players[attacker as usize].active.damage =
                    self.players[attacker as usize].active.damage.saturating_add(30);
                return;
            }
        }

        let Some(top_id) = self.players[attacker as usize].active.top_card() else {
            return;
        };
        let def_id = self.cards[top_id as usize].def_id;
        let atk = card_def(def_id).attacks[attack_idx];

        // Layer 1: DealDamage (base + outgoing bonus -> Weakness/Resistance -> Layer 2 PutDamage)
        let bonus = has_outgoing_attack_bonus(self, attacker);
        let raw_dmg = if atk.damage > 0 {
            ((atk.damage as i32) + (bonus as i32)).max(0) as u16
        } else {
            0
        };
        let wr_dmg = apply_weakness_resistance(self, attacker, defender, raw_dmg);
        if wr_dmg > 0 {
            if let Some(final_dmg) =
                resolve_put_damage_hooks(self, attacker, defender, SlotRef::Active, wr_dmg, true)
            {
                self.players[defender as usize].active.damage =
                    self.players[defender as usize].active.damage.saturating_add(final_dmg);
            }
        }

        // Extra attack effects
        match atk.extra {
            AttackExtra::None => {}
            AttackExtra::ApplyCondition(cond) => {
                self.players[defender as usize].active.conditions.apply(cond);
            }
            AttackExtra::CoinFlipCondition(cond) => {
                if self.rng.flip_coin() {
                    self.players[defender as usize].active.conditions.apply(cond);
                }
            }
            AttackExtra::SnipeBenchDamage(dmg) => {
                // Layer 2: PutDamage on Bench (blocked by Tera bench shield!)
                if let Some(b_idx) = first_occupied_bench(self, defender) {
                    if let Some(final_dmg) = resolve_put_damage_hooks(
                        self,
                        attacker,
                        defender,
                        SlotRef::Bench(b_idx),
                        dmg,
                        true,
                    ) {
                        self.players[defender as usize].bench[b_idx as usize].damage =
                            self.players[defender as usize].bench[b_idx as usize]
                                .damage
                                .saturating_add(final_dmg);
                    }
                }
            }
            AttackExtra::SnipeBenchCounters(counters) => {
                // Layer 3: PutCounters (bypasses Weakness/Resistance & Tera bench shield!)
                if let Some(b_idx) = first_occupied_bench(self, defender) {
                    self.players[defender as usize].bench[b_idx as usize].damage =
                        self.players[defender as usize].bench[b_idx as usize]
                            .damage
                            .saturating_add(counters.saturating_mul(10));
                }
            }
            AttackExtra::SelfDamageReductionNextTurn(amount) => {
                self.players[attacker as usize].active.modifiers.push(TimedModifier {
                    kind: ModifierKind::DamageReductionNextTurn(amount),
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            }
        }
    }

    fn drain_automatic_steps(&mut self) {
        for _ in 0..MAX_AUTO_STEPS {
            if self.phase == GamePhase::Finished {
                self.pending.clear();
                return;
            }
            let Some(top) = self.pending.top() else {
                return;
            };
            if !top.is_automatic() {
                return;
            }
            self.pending.pop();
            match top {
                PendingStep::DrawCards { player, count } => {
                    for _ in 0..count {
                        if let Some(c) = self.players[player as usize].deck.pop() {
                            self.players[player as usize].hand.push(c);
                        }
                    }
                }
                PendingStep::RunCheckState => {
                    self.run_check_state();
                }
                PendingStep::FinishEndTurn => {
                    self.run_between_turns_and_advance();
                }
                _ => unreachable!(),
            }
        }
    }

    /// State-Based Actions (SBA) loop:
    /// 1. KOs (damage >= query_max_hp) -> discard & tally prizes
    /// 2. Bench limit shrink (e.g. 8 -> 5)
    /// 3. Prizes (auto-win if remaining <= taken or opponent has no Pokémon in play)
    /// 4. Promote Active
    /// 5. Final win-condition count check
    fn run_check_state(&mut self) {
        let mut prizes_to_take = [0u8; 2];

        // 1. Check KOs on both players (Active + all Bench slots)
        for owner in 0..2u8 {
            for s_idx in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s_idx).unwrap();
                let slot = get_slot(self, owner, sref);
                if slot.is_empty() {
                    continue;
                }
                let max_hp = query_max_hp(self, owner, sref);
                if slot.damage >= max_hp {
                    let top_id = slot.top_card().unwrap();
                    let prize_val = card_def(self.cards[top_id as usize].def_id).prize_value;
                    prizes_to_take[opponent(owner) as usize] =
                        prizes_to_take[opponent(owner) as usize].saturating_add(prize_val);
                    self.discard_pokemon_slot(owner, sref);
                }
            }
        }

        // 2. Sync dynamic bench limits & check forced shrink
        for p in 0..2u8 {
            let new_limit = query_bench_limit(self, p);
            self.players[p as usize].bench_limit = new_limit;
            if self.players[p as usize].bench_count() > new_limit as usize {
                // Re-run SBA after player finishes discarding excess bench Pokémon
                self.pending.push(PendingStep::RunCheckState);
                self.pending.push(PendingStep::DiscardBenchToLimit {
                    player: p,
                    target_limit: new_limit,
                });
                // Preserve any prizes tallied in this pass? Wait: if KOs happened simultaneously,
                // handle prizes before pausing or push prizes underneath!
                for taker in [opponent(self.active_player), self.active_player] {
                    let cnt = prizes_to_take[taker as usize];
                    if cnt > 0 {
                        let left = self.players[taker as usize].prizes_left() as u8;
                        let actual = cnt.min(left);
                        if actual > 0 {
                            self.pending.push(PendingStep::ChoosePrizes {
                                player: taker,
                                remaining: actual,
                            });
                        }
                    }
                }
                return;
            }
        }

        // 3. Auto-take final prizes when a player's awarded prizes >= remaining prizes
        for taker in 0..2u8 {
            let cnt = prizes_to_take[taker as usize];
            if cnt == 0 {
                continue;
            }
            let left = self.players[taker as usize].prizes_left() as u8;
            let opp_wiped = !self.players[opponent(taker) as usize].has_any_pokemon_in_play();
            if cnt >= left || opp_wiped {
                self.auto_take_prizes(taker, cnt.min(left));
                prizes_to_take[taker as usize] = 0;
            }
        }

        // Check immediate win conditions (0 prizes left OR opponent has 0 Pokémon in play)
        if self.check_and_apply_winner() {
            return;
        }

        // 4. Queue interactive Prize picks and Active promotions
        let mut need_pause = false;
        let opp = opponent(self.active_player);

        // Remember LIFO: push RunCheckState underneath so SBA verifies stability afterwards,
        // then PromoteActive (runs AFTER prizes), then ChoosePrizes (runs FIRST).
        let mut queued_any = false;
        for p in [self.active_player, opp] {
            if self.players[p as usize].active.is_empty()
                && self.players[p as usize].bench_count() > 0
            {
                if !queued_any {
                    self.pending.push(PendingStep::RunCheckState);
                    queued_any = true;
                }
                self.pending.push(PendingStep::PromoteActive { player: p });
                need_pause = true;
            }
        }
        for taker in [self.active_player, opp] {
            let cnt = prizes_to_take[taker as usize];
            if cnt > 0 {
                let left = self.players[taker as usize].prizes_left() as u8;
                let actual = cnt.min(left);
                if actual > 0 {
                    if !queued_any {
                        self.pending.push(PendingStep::RunCheckState);
                        queued_any = true;
                    }
                    self.pending.push(PendingStep::ChoosePrizes {
                        player: taker,
                        remaining: actual,
                    });
                    need_pause = true;
                }
            }
        }

        if need_pause {
            return;
        }

        // Final win check if board is stable
        self.check_and_apply_winner();
    }

    fn auto_take_prizes(&mut self, player: PlayerId, mut count: u8) {
        let pl = &mut self.players[player as usize];
        for slot in 0..PRIZE_COUNT {
            if count == 0 {
                break;
            }
            if let Some(c) = pl.prizes[slot].card.take() {
                pl.prizes[slot].face_up = false;
                pl.hand.push(c);
                count -= 1;
            }
        }
    }

    /// Official PTCG simultaneous win-condition count check.
    fn check_and_apply_winner(&mut self) -> bool {
        let mut pts = [0u8; 2];
        for p in 0..2u8 {
            if self.players[p as usize].prizes_left() == 0 {
                pts[p as usize] += 1;
            }
            if !self.players[opponent(p) as usize].has_any_pokemon_in_play() {
                pts[p as usize] += 1;
            }
        }

        if pts[0] == 0 && pts[1] == 0 {
            return false;
        }

        let outcome = if pts[0] > pts[1] {
            GameOutcome::Winner(0)
        } else if pts[1] > pts[0] {
            GameOutcome::Winner(1)
        } else {
            GameOutcome::SuddenDeathNeeded
        };

        self.phase = GamePhase::Finished;
        self.winner = Some(outcome);
        self.pending.clear();
        true
    }

    fn run_between_turns_and_advance(&mut self) {
        let ending_player = self.active_player;

        // If we are entering BetweenTurns from PlayerTurn/Attack, execute checkup first.
        if self.phase != GamePhase::BetweenTurns {
            self.phase = GamePhase::BetweenTurns;

            // End-of-turn cleanup for ending player
            self.players[ending_player as usize]
                .active
                .conditions
                .remove(SC::PARALYZED);
            if let Some(sup) = self.players[ending_player as usize].playing_trainer.take() {
                self.players[ending_player as usize].discard.push(sup);
            }

            // Tick timed modifiers expiring at ending_player's end of turn
            for p in 0..2u8 {
                self.players[p as usize]
                    .modifiers
                    .tick_end_of_turn(ending_player);
                self.players[p as usize]
                    .active
                    .modifiers
                    .tick_end_of_turn(ending_player);
                for b in 0..MAX_BENCH {
                    self.players[p as usize].bench[b]
                        .modifiers
                        .tick_end_of_turn(ending_player);
                }
            }

            // Pokémon Checkup (Poison -> Burn -> Asleep) for both Active Pokémon
            for p in [ending_player, opponent(ending_player)] {
                let active = &mut self.players[p as usize].active;
                if active.is_empty() {
                    continue;
                }
                if active.conditions.has(SC::POISONED) {
                    active.damage = active.damage.saturating_add(active.poison_damage);
                }
                if active.conditions.has(SC::BURNED) {
                    active.damage = active.damage.saturating_add(active.burn_damage);
                    if self.rng.flip_coin() {
                        self.players[p as usize].active.conditions.remove(SC::BURNED);
                    }
                }
                if self.players[p as usize].active.conditions.has(SC::ASLEEP) {
                    if self.rng.flip_coin() {
                        self.players[p as usize].active.conditions.remove(SC::ASLEEP);
                    }
                }
            }

            // Re-queue FinishEndTurn underneath RunCheckState so any Checkup KOs resolve first!
            self.pending.push(PendingStep::FinishEndTurn);
            self.pending.push(PendingStep::RunCheckState);
            return;
        }

        // BetweenTurns KOs & promotions have settled; start next player's turn!
        let next_player = opponent(ending_player);
        self.active_player = next_player;
        self.turn = self.turn.saturating_add(1);

        // Start-of-turn draw (empty deck = immediate Deck-out loss!)
        if let Some(c) = self.players[next_player as usize].deck.pop() {
            self.players[next_player as usize].hand.push(c);
            self.phase = GamePhase::PlayerTurn;
        } else {
            self.phase = GamePhase::Finished;
            self.winner = Some(GameOutcome::Winner(ending_player));
            self.pending.clear();
        }
    }

    pub fn discard_pokemon_slot(&mut self, owner: PlayerId, slot: SlotRef) {
        let mut s = *get_slot(self, owner, slot);
        get_slot_mut(self, owner, slot).reset_empty();

        let discard = &mut self.players[owner as usize].discard;
        while let Some(c) = s.tools.pop() {
            discard.push(c);
        }
        while let Some(c) = s.energies.pop() {
            discard.push(c);
        }
        while let Some(c) = s.pokemon_stack.pop() {
            discard.push(c);
        }
    }
}
