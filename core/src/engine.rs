use crate::action::{Action, MAX_ENERGY_SELECT, MAX_MULLIGAN_DRAW_SELECT, N_ACTIONS};
use crate::cards::{AttackDef, AttackExtra, CARD_PROBE_DISCARD_DRAW, card_def, script_hooks};
use crate::effect::{
    apply_weakness_resistance, can_pay_attack_cost, can_play_trainer,
    first_occupied_bench, get_slot, get_slot_mut, has_outgoing_attack_bonus, heal_slot,
    is_slot_cannot_attack, is_slot_cannot_retreat, matches_card_filter, matches_slot_filter,
    query_ability_locked,
    query_bench_limit, query_max_hp, query_provided_energy_ext,
    query_retreat_cost, resolve_put_damage_hooks,
};
use crate::knowledge::{EventKind, EventLog, EventVisibility, GameEvent};
use crate::pending::{
    AttachedCardDest, CardFilter, DiscardDest, OpponentHandDest, OptionPurpose, PendingStack,
    PendingStep, SearchDest, SlotFilter, SlotPurpose, StepCtx,
};
use crate::rng::Rng;
use crate::state::{
    CardInst, Expiry, GameOutcome, GamePhase, GameState, ModifierKind, PlayerState, PokemonSlot,
    TimedModifier,
};
use crate::types::{
    CardDefId, CardFlags, CardInstId, CardKind, DECK_SIZE, EnergyType, MAX_BENCH, MAX_SLOTS, PRIZE_COUNT,
    PlayerId, SlotRef, SpecialConditions as SC, Stage, TOTAL_CARDS, TrainerKind, opponent,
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
            event_log: EventLog::new(),
            last_attacker: None,
            pending_prize_bonus: 0,
            extra_attack_pending: false,
        };

        game.run_opening_draw_and_mulligans();
        game
    }

    /// Create a deterministic match with pre-ordered decks (skipping shuffle & coin flip).
    /// Used by the differential testing harness to synchronize exact deck order with `twinleafgg`.
    pub fn new_with_fixed_order(
        deck0: [CardDefId; DECK_SIZE],
        deck1: [CardDefId; DECK_SIZE],
        first_player: PlayerId,
        seed: u64,
    ) -> Self {
        let rng = Rng::from_seed(seed);
        let mut cards = [CardInst::default(); TOTAL_CARDS];
        let mut players = [PlayerState::new(), PlayerState::new()];

        // Push in reverse so index 0 of deck slice is top of deck (popped first)
        for i in (0..DECK_SIZE).rev() {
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
            event_log: EventLog::new(),
            last_attacker: None,
            pending_prize_bonus: 0,
            extra_attack_pending: false,
        };

        // Draw 7 opening cards and 6 prizes without shuffling
        for p in 0..2u8 {
            for _ in 0..7 {
                if let Some(c) = game.players[p as usize].deck.pop() {
                    game.players[p as usize].hand.push(c);
                }
            }
            for slot in 0..PRIZE_COUNT {
                if let Some(c) = game.players[p as usize].deck.pop() {
                    game.players[p as usize].prizes[slot].card = Some(c);
                    game.players[p as usize].prizes[slot].face_up = false;
                }
            }
        }
        game.pending.push(PendingStep::SetupChooseBench { player: 1 });
        game.pending.push(PendingStep::SetupChooseBench { player: 0 });
        game.pending.push(PendingStep::SetupChooseActive { player: 1 });
        game.pending.push(PendingStep::SetupChooseActive { player: 0 });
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
                self.rng
                    .shuffle(self.players[p as usize].deck.as_mut_slice());
                for _ in 0..7 {
                    if let Some(c) = self.players[p as usize].deck.pop() {
                        self.players[p as usize].hand.push(c);
                    }
                }
                if self.has_basic_in_hand(p)
                    || self.players[p as usize].mulligans >= MAX_MULLIGAN_LOOPS
                {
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

        self.pending
            .push(PendingStep::SetupChooseBench { player: 1 });
        self.pending
            .push(PendingStep::SetupChooseBench { player: 0 });
        self.pending
            .push(PendingStep::SetupChooseActive { player: 1 });
        self.pending
            .push(PendingStep::SetupChooseActive { player: 0 });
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
                    if len == 0 {
                        mask[Action::EndOrDone.encode()] = true;
                    } else {
                        for i in 0..len {
                            mask[Action::SelectHand(i as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::DiscardHandFiltered {
                    player,
                    filter,
                    remaining,
                    allow_done,
                } => {
                    let pl = &self.players[player as usize];
                    let mut any = false;
                    if remaining > 0 {
                        for (i, &c) in pl.hand.as_slice().iter().enumerate() {
                            if matches_card_filter(self.cards[c as usize].def_id, filter) {
                                mask[Action::SelectHand(i as u8).encode()] = true;
                                any = true;
                            }
                        }
                    }
                    if allow_done || !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::DiscardHandForDamage {
                    player,
                    filter,
                    remaining,
                    allow_done,
                    ..
                } => {
                    let pl = &self.players[player as usize];
                    let mut any = false;
                    if remaining > 0 {
                        for (i, &c) in pl.hand.as_slice().iter().enumerate() {
                            if matches_card_filter(self.cards[c as usize].def_id, filter) {
                                mask[Action::SelectHand(i as u8).encode()] = true;
                                any = true;
                            }
                        }
                    }
                    if allow_done || !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::AttachHandEnergy {
                    player,
                    filter,
                    remaining,
                    slot_filter,
                    allow_done,
                    ..
                } => {
                    let mut any = false;
                    if self.step_ctx.in_flight.is_some() {
                        for s in 0..MAX_SLOTS {
                            let sref = SlotRef::from_index(s).unwrap();
                            if !get_slot(self, player, sref).is_empty()
                                && matches_slot_filter(self, player, sref, slot_filter)
                            {
                                mask[Action::SelectSlot(s as u8).encode()] = true;
                                any = true;
                            }
                        }
                    } else if remaining > 0 {
                        let pl = &self.players[player as usize];
                        for (i, &c) in pl.hand.as_slice().iter().enumerate() {
                            if matches_card_filter(self.cards[c as usize].def_id, filter) {
                                mask[Action::SelectHand(i as u8).encode()] = true;
                                any = true;
                            }
                        }
                    }
                    if allow_done || !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::DiscardEnergyForDamage {
                    player,
                    filter,
                    source,
                    remaining,
                    allow_done,
                    ..
                } => {
                    let mut any = false;
                    if remaining > 0 {
                        match source {
                            Some(src) => {
                                let energies = get_slot(self, player, src).energies.as_slice();
                                for i in 0..energies.len().min(MAX_ENERGY_SELECT) {
                                    if matches_card_filter(
                                        self.cards[energies[i] as usize].def_id,
                                        filter,
                                    ) {
                                        mask[Action::SelectActiveEnergy(i as u8).encode()] = true;
                                        any = true;
                                    }
                                }
                            }
                            None => {
                                for s in 0..MAX_SLOTS {
                                    let sref = SlotRef::from_index(s).unwrap();
                                    let has = get_slot(self, player, sref)
                                        .energies
                                        .as_slice()
                                        .iter()
                                        .any(|&e| {
                                            matches_card_filter(
                                                self.cards[e as usize].def_id,
                                                filter,
                                            )
                                        });
                                    if has {
                                        mask[Action::SelectSlot(s as u8).encode()] = true;
                                        any = true;
                                    }
                                }
                            }
                        }
                    }
                    if allow_done || !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::SearchDeck {
                    player,
                    filter,
                    dest,
                    allow_fail_to_find,
                    ..
                } => {
                    let pl = &self.players[player as usize];
                    let can_dest = match dest {
                        SearchDest::Hand
                        | SearchDest::TopDeck
                        | SearchDest::Discard
                        | SearchDest::HandDistinctEnergy => true,
                        SearchDest::Bench => pl.first_empty_bench().is_some(),
                        SearchDest::AttachToOwnPokemon { slot_filter } => (0..MAX_SLOTS).any(|s| {
                            matches_slot_filter(
                                self,
                                player,
                                SlotRef::from_index(s).unwrap(),
                                slot_filter,
                            )
                        }),
                        SearchDest::EvolveOnto { slot } => {
                            get_slot(self, player, slot).top_card().is_some()
                        }
                        SearchDest::AttachToSlot { slot }
                        | SearchDest::AttachToSlotPoisonSelf { slot } => {
                            get_slot(self, player, slot).top_card().is_some()
                        }
                    };
                    let mut any_match = false;
                    if can_dest {
                        for (i, &c) in pl.deck.as_slice().iter().enumerate() {
                            if !matches_card_filter(self.cards[c as usize].def_id, filter) {
                                continue;
                            }
                            if matches!(dest, SearchDest::HandDistinctEnergy) {
                                let et = card_def(self.cards[c as usize].def_id).energy_type;
                                if self.step_ctx.top_deck_selected.as_slice().iter().any(|&s| {
                                    card_def(self.cards[s as usize].def_id).energy_type == et
                                }) {
                                    continue;
                                }
                            }
                            if let SearchDest::EvolveOnto { slot } = dest {
                                let Some(top) = get_slot(self, player, slot).top_card() else {
                                    continue;
                                };
                                let target_name = card_def(self.cards[top as usize].def_id).name_id;
                                if card_def(self.cards[c as usize].def_id).evolves_from
                                    != Some(target_name)
                                {
                                    continue;
                                }
                            }
                            mask[Action::SelectDeck(i as u8).encode()] = true;
                            any_match = true;
                        }
                    }
                    if allow_fail_to_find || !any_match {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::SearchDiscard {
                    player,
                    filter,
                    dest,
                    allow_done,
                    ..
                } => {
                    let pl = &self.players[player as usize];
                    let can_dest = match dest {
                        DiscardDest::Hand | DiscardDest::ShuffleIntoDeck => true,
                        DiscardDest::AttachToOwnPokemon { slot_filter, .. } => {
                            (0..MAX_SLOTS).any(|s| {
                                matches_slot_filter(
                                    self,
                                    player,
                                    SlotRef::from_index(s).unwrap(),
                                    slot_filter,
                                )
                            })
                        }
                        DiscardDest::AttachToFixedSlot { slot } => {
                            get_slot(self, player, slot).top_card().is_some()
                        }
                    };
                    let mut any_match = false;
                    if can_dest {
                        for (i, &c) in pl.discard.as_slice().iter().enumerate() {
                            if matches_card_filter(self.cards[c as usize].def_id, filter) {
                                mask[Action::SelectDiscard(i as u8).encode()] = true;
                                any_match = true;
                            }
                        }
                    }
                    if allow_done || !any_match {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::LookTopDeckPick { player, count } => {
                    let len = self.players[player as usize].deck.len();
                    if len == 0 {
                        mask[Action::EndOrDone.encode()] = true;
                    } else {
                        let start = len.saturating_sub(count as usize);
                        for i in start..len {
                            mask[Action::SelectDeck(i as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::SearchTopDeck {
                    player,
                    look_count,
                    filter,
                    dest,
                    ..
                } => {
                    mask[Action::EndOrDone.encode()] = true;
                    let pl = &self.players[player as usize];
                    let can_dest = match dest {
                        SearchDest::Hand
                        | SearchDest::TopDeck
                        | SearchDest::Discard
                        | SearchDest::HandDistinctEnergy => true,
                        SearchDest::Bench => pl.first_empty_bench().is_some(),
                        SearchDest::AttachToOwnPokemon { slot_filter } => (0..MAX_SLOTS).any(|s| {
                            matches_slot_filter(
                                self,
                                player,
                                SlotRef::from_index(s).unwrap(),
                                slot_filter,
                            )
                        }),
                        SearchDest::EvolveOnto { .. } => false,
                        SearchDest::AttachToSlot { slot }
                        | SearchDest::AttachToSlotPoisonSelf { slot } => {
                            get_slot(self, player, slot).top_card().is_some()
                        }
                    };
                    if can_dest && !pl.deck.is_empty() {
                        let len = pl.deck.len();
                        let start = len.saturating_sub(look_count as usize);
                        for i in start..len {
                            let c = pl.deck.get(i).unwrap();
                            if matches_card_filter(self.cards[c as usize].def_id, filter) {
                                mask[Action::SelectDeck(i as u8).encode()] = true;
                            }
                        }
                    }
                }
                PendingStep::OpponentTopToBench {
                    owner,
                    look_count,
                    remaining,
                    filter,
                    ..
                } => {
                    mask[Action::EndOrDone.encode()] = true;
                    let pl = &self.players[owner as usize];
                    if remaining > 0 && pl.first_empty_bench().is_some() && !pl.deck.is_empty()
                    {
                        let len = pl.deck.len();
                        let start = len.saturating_sub(look_count as usize);
                        for i in start..len {
                            let c = pl.deck.get(i).unwrap();
                            if matches_card_filter(self.cards[c as usize].def_id, filter) {
                                mask[Action::SelectDeck(i as u8).encode()] = true;
                            }
                        }
                    }
                }
                PendingStep::ShuffleBenchToDeck {
                    target_player,
                    remaining,
                    allow_done,
                    chosen,
                    ..
                } => {
                    let pl = &self.players[target_player as usize];
                    let mut any_bench = false;
                    if remaining > 0 {
                        for b in 0..MAX_BENCH {
                            if !pl.bench[b].is_empty() {
                                mask[Action::SelectBench(b as u8).encode()] = true;
                                any_bench = true;
                            }
                        }
                    }
                    if remaining == 0 || !any_bench || (allow_done && chosen > 0) {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::GustSwitchFiltered {
                    target_player,
                    slot_filter,
                    ..
                } => {
                    let mut any = false;
                    for b in 0..MAX_BENCH {
                        let sref = SlotRef::Bench(b as u8);
                        if matches_slot_filter(self, target_player, sref, slot_filter) {
                            mask[Action::SelectBench(b as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::GustSwitch { target_player, .. } => {
                    let pl = &self.players[target_player as usize];
                    let mut any = false;
                    for b in 0..MAX_BENCH {
                        if !pl.bench[b].is_empty() {
                            mask[Action::SelectBench(b as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::ChooseOwnSlot { player, filter, purpose } => {
                    let mut any = false;
                    for s in 0..MAX_SLOTS {
                        let sref = SlotRef::from_index(s).unwrap();
                        let return_blocked = matches!(purpose, SlotPurpose::ReturnToHand { .. })
                            && script_hooks()
                                .map(|h| {
                                    (h.query_cannot_return_pokemon_to_hand)(self, player, sref)
                                })
                                .unwrap_or(false);
                        if matches_slot_filter(self, player, sref, filter) && !return_blocked {
                            mask[Action::SelectSlot(s as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::RareCandyChooseStage2 {
                    player,
                    target_slot,
                } => {
                    let mut any = false;
                    if let Some(top_id) = get_slot(self, player, target_slot).top_card() {
                        let basic_def = self.cards[top_id as usize].def_id;
                        if let Some(hooks) = script_hooks() {
                            for (h, &c) in
                                self.players[player as usize].hand.as_slice().iter().enumerate()
                            {
                                let h_def = self.cards[c as usize].def_id;
                                if (hooks.can_rare_candy_evolve)(self, basic_def, h_def) {
                                    mask[Action::SelectHand(h as u8).encode()] = true;
                                    any = true;
                                }
                            }
                        }
                    }
                    if !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::PlaceDamageCounters {
                    target_player,
                    bench_only,
                    ..
                } => {
                    let start = if bench_only { 1 } else { 0 };
                    let mut any = false;
                    for s in start..MAX_SLOTS {
                        let sref = SlotRef::from_index(s).unwrap();
                        if get_slot(self, target_player, sref).is_empty() {
                            continue;
                        }
                        let blocked = script_hooks()
                            .map(|h| {
                                (h.query_prevent_counter_placement)(self, target_player, sref)
                            })
                            .unwrap_or(false);
                        if !blocked {
                            mask[Action::SelectSlot(s as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::MoveDamageTarget { player, .. } => {
                    mask[Action::EndOrDone.encode()] = true;
                    let opp = opponent(player);
                    if let Some(src) = self.step_ctx.aux_slot {
                        if get_slot(self, player, src).damage >= 10 {
                            for s in 0..MAX_SLOTS {
                                let sref = SlotRef::from_index(s).unwrap();
                                if !get_slot(self, opp, sref).is_empty() {
                                    mask[Action::SelectSlot(s as u8).encode()] = true;
                                }
                            }
                        }
                    }
                }
                PendingStep::DiscardBasicEnergyFromPlay { player, .. } => {
                    mask[Action::EndOrDone.encode()] = true;
                    for s in 0..MAX_SLOTS {
                        let sref = SlotRef::from_index(s).unwrap();
                        if matches_slot_filter(self, player, sref, SlotFilter::HasBasicEnergy) {
                            mask[Action::SelectSlot(s as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::SnipeChooseTarget {
                    target_player,
                    bench_only,
                    target_filter,
                    ..
                } => {
                    let mut any = false;
                    let start = if bench_only { 1 } else { 0 };
                    for s in start..MAX_SLOTS {
                        let sref = SlotRef::from_index(s).unwrap();
                        let slot = get_slot(self, target_player, sref);
                        let matches = target_filter.map_or(true, |f| {
                            slot.top_card().map_or(false, |c| {
                                matches_card_filter(self.cards[c as usize].def_id, f)
                            })
                        });
                        if !slot.is_empty() && matches {
                            mask[Action::SelectSlot(s as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::PutCountersUntilRemainingHp { target_player, .. } => {
                    let mut any = false;
                    for s in 0..MAX_SLOTS {
                        let sref = SlotRef::from_index(s).unwrap();
                        if !get_slot(self, target_player, sref).is_empty() {
                            mask[Action::SelectSlot(s as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::KnockOutExactCounters {
                    target_player,
                    required_damage,
                    ..
                } => {
                    let mut any = false;
                    for s in 0..MAX_SLOTS {
                        let sref = SlotRef::from_index(s).unwrap();
                        let slot = get_slot(self, target_player, sref);
                        if !slot.is_empty() && slot.damage == required_damage {
                            mask[Action::SelectSlot(s as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::MultiTargetDamage {
                    target_player,
                    remaining,
                    bench_only,
                    target_filter,
                    require_damage,
                    chosen_mask,
                    ..
                } => {
                    let mut any = false;
                    if remaining > 0 {
                        let start = if bench_only { 1 } else { 0 };
                        for s in start..MAX_SLOTS {
                            if chosen_mask & (1u16 << s) != 0 {
                                continue;
                            }
                            let sref = SlotRef::from_index(s).unwrap();
                            let slot = get_slot(self, target_player, sref);
                            if slot.is_empty() {
                                continue;
                            }
                            if require_damage && slot.damage == 0 {
                                continue;
                            }
                            let matches = target_filter.map_or(true, |f| {
                                slot.top_card().map_or(false, |c| {
                                    matches_card_filter(self.cards[c as usize].def_id, f)
                                })
                            });
                            if matches {
                                mask[Action::SelectSlot(s as u8).encode()] = true;
                                any = true;
                            }
                        }
                    }
                    if chosen_mask != 0 || !any || remaining == 0 {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::ChooseAttachedEnergyToHand {
                    target_player,
                    slot,
                    remaining,
                    allow_done,
                    chosen,
                    ..
                } => {
                    let mut any = false;
                    if remaining > 0 {
                        let len = get_slot(self, target_player, slot)
                            .energies
                            .len()
                            .min(crate::action::MAX_ENERGY_SELECT);
                        for i in 0..len {
                            mask[Action::SelectActiveEnergy(i as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if allow_done || chosen > 0 || !any || remaining == 0 {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::DiscardRetreatEnergy { player, .. } => {
                    let len = self.players[player as usize]
                        .active
                        .energies
                        .len()
                        .min(crate::action::MAX_ENERGY_SELECT);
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
                PendingStep::ChooseOpponentHandCard {
                    player,
                    filter,
                    dest,
                    allow_done,
                    ..
                } => {
                    let opp = opponent(player);
                    let can_dest = match dest {
                        OpponentHandDest::Bench => {
                            self.players[opp as usize].first_empty_bench().is_some()
                        }
                        _ => true,
                    };
                    let mut any = false;
                    if can_dest {
                        for (i, &c) in self.players[opp as usize].hand.as_slice().iter().enumerate()
                        {
                            if matches_card_filter(self.cards[c as usize].def_id, filter) {
                                mask[Action::SelectHand(i as u8).encode()] = true;
                                any = true;
                            }
                        }
                    }
                    if allow_done || !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::ReorderTopDeck { owner, count, .. } => {
                    let remaining =
                        count.saturating_sub(self.step_ctx.top_deck_selected.len() as u8) as usize;
                    let len = self.players[owner as usize].deck.len();
                    let start = len.saturating_sub(remaining);
                    for i in start..len {
                        mask[Action::SelectDeck(i as u8).encode()] = true;
                    }
                }
                PendingStep::ChooseOption { count, .. } => {
                    for n in 0..count {
                        mask[Action::SelectNumber(n).encode()] = true;
                    }
                }
                PendingStep::HandToDeck {
                    player, remaining, ..
                } => {
                    mask[Action::EndOrDone.encode()] = true;
                    if remaining > 0 {
                        let pl = &self.players[player as usize];
                        for (i, &c) in pl.hand.as_slice().iter().enumerate() {
                            if card_def(self.cards[c as usize].def_id).kind == CardKind::Pokemon {
                                mask[Action::SelectHand(i as u8).encode()] = true;
                            }
                        }
                    }
                }
                PendingStep::HandToBottom {
                    player, remaining, ..
                } => {
                    let pl = &self.players[player as usize];
                    if remaining > 0 && !pl.hand.is_empty() {
                        for i in 0..pl.hand.len() {
                            mask[Action::SelectHand(i as u8).encode()] = true;
                        }
                    } else {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::ShuffleHandToDeck {
                    player, remaining, ..
                } => {
                    let pl = &self.players[player as usize];
                    if remaining > 0 && !pl.hand.is_empty() {
                        for i in 0..pl.hand.len() {
                            mask[Action::SelectHand(i as u8).encode()] = true;
                        }
                    } else {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::RevealHandPokemonForDamage { player, .. } => {
                    mask[Action::EndOrDone.encode()] = true;
                    let pl = &self.players[player as usize];
                    for (i, &c) in pl.hand.as_slice().iter().enumerate() {
                        if card_def(self.cards[c as usize].def_id).kind == CardKind::Pokemon {
                            mask[Action::SelectHand(i as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::TymeChoosePokemon { player } => {
                    let pl = &self.players[player as usize];
                    let mut any = false;
                    for (i, &c) in pl.hand.as_slice().iter().enumerate() {
                        if card_def(self.cards[c as usize].def_id).kind == CardKind::Pokemon {
                            mask[Action::SelectHand(i as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::DiscardFromTop {
                    player, look_count, ..
                } => {
                    mask[Action::EndOrDone.encode()] = true;
                    let len = self.players[player as usize].deck.len();
                    let start = len.saturating_sub(look_count as usize);
                    for i in start..len {
                        mask[Action::SelectDeck(i as u8).encode()] = true;
                    }
                }
                PendingStep::TopCardToBottom { .. } => {
                    mask[Action::EndOrDone.encode()] = true;
                    mask[Action::SelectNumber(1).encode()] = true;
                }
                PendingStep::ShuffleOwnerDeck { .. } => {
                    mask[Action::EndOrDone.encode()] = true;
                    mask[Action::SelectNumber(1).encode()] = true;
                }
                PendingStep::MoveCountersToActive {
                    player,
                    source_owner,
                    ..
                } => {
                    mask[Action::EndOrDone.encode()] = true;
                    let _ = player;
                    for i in 1..MAX_SLOTS {
                        let sref = SlotRef::from_index(i).unwrap();
                        if get_slot(self, source_owner, sref).damage >= 10 {
                            mask[Action::SelectSlot(i as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::ChooseRevealedAttack { .. } => {
                    mask[Action::EndOrDone.encode()] = true;
                    for (pos, &c) in self.step_ctx.top_deck_selected.as_slice().iter().enumerate() {
                        let def = card_def(self.cards[c as usize].def_id);
                        if def.kind == CardKind::Pokemon && !def.attacks.is_empty() && pos < 10 {
                            mask[Action::SelectNumber(pos as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::ChooseRevealedAttackIndex { player, source_def } => {
                    mask[Action::EndOrDone.encode()] = true;
                    for a in 0..card_def(source_def).attacks.len().min(4) {
                        let _ = player;
                        mask[Action::SelectNumber(a as u8).encode()] = true;
                    }
                }
                PendingStep::LookAtOpponentPrize { player } => {
                    let opp = opponent(player);
                    for i in 0..PRIZE_COUNT {
                        if self.players[opp as usize].prizes[i].card.is_some() {
                            mask[Action::SelectNumber(i as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::LookAtOwnPrize { player } => {
                    for i in 0..PRIZE_COUNT {
                        if self.players[player as usize].prizes[i].card.is_some() {
                            mask[Action::SelectNumber(i as u8).encode()] = true;
                        }
                    }
                }
                PendingStep::MoveEnergyAny {
                    player,
                    source,
                    fixed_source,
                } => match fixed_source {
                    Some(fixed) => {
                        if get_slot(self, player, fixed).energies.is_empty() {
                            mask[Action::EndOrDone.encode()] = true;
                        } else {
                            let mut any = false;
                            for i in 0..MAX_SLOTS {
                                let sref = SlotRef::from_index(i).unwrap();
                                if sref != fixed && !get_slot(self, player, sref).is_empty() {
                                    mask[Action::SelectSlot(i as u8).encode()] = true;
                                    any = true;
                                }
                            }
                            if !any {
                                mask[Action::EndOrDone.encode()] = true;
                            }
                        }
                    }
                    None => {
                        mask[Action::EndOrDone.encode()] = true;
                        for i in 0..MAX_SLOTS {
                            let sref = SlotRef::from_index(i).unwrap();
                            match source {
                                None => {
                                    if !get_slot(self, player, sref).energies.is_empty() {
                                        mask[Action::SelectSlot(i as u8).encode()] = true;
                                    }
                                }
                                Some(src) if sref != src => {
                                    if !get_slot(self, player, sref).is_empty() {
                                        mask[Action::SelectSlot(i as u8).encode()] = true;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                },
                PendingStep::MoveEnergyChoice {
                    player,
                    source,
                    destination,
                    remaining,
                    allow_done,
                    include_basic_energy,
                    include_special_energy,
                    energy_type,
                } => {
                    let mut any = false;
                    if remaining > 0 {
                        match (source, destination) {
                            (None, _) => {
                                for i in 0..MAX_SLOTS {
                                    let sref = SlotRef::from_index(i).unwrap();
                                    let slot = get_slot(self, player, sref);
                                    let has_energy = slot.energies.as_slice().iter().any(|&e| {
                                        let def = card_def(self.cards[e as usize].def_id);
                                        let basic = def
                                            .flags
                                            .contains(CardFlags::IS_BASIC_ENERGY);
                                        energy_type.map_or(true, |et| def.energy_type == et)
                                            && ((basic && include_basic_energy)
                                                || (!basic && include_special_energy))
                                    });
                                    if has_energy {
                                        mask[Action::SelectSlot(i as u8).encode()] = true;
                                        any = true;
                                    }
                                }
                            }
                            (Some(src), None) => {
                                for i in 0..MAX_SLOTS {
                                    let sref = SlotRef::from_index(i).unwrap();
                                    if sref != src && !get_slot(self, player, sref).is_empty() {
                                        mask[Action::SelectSlot(i as u8).encode()] = true;
                                        any = true;
                                    }
                                }
                            }
                            (Some(src), Some(_)) => {
                                let energies = get_slot(self, player, src).energies.as_slice();
                                for i in 0..energies.len().min(MAX_ENERGY_SELECT) {
                                    let def =
                                        card_def(self.cards[energies[i] as usize].def_id);
                                    let basic =
                                        def.flags.contains(CardFlags::IS_BASIC_ENERGY);
                                    if energy_type.map_or(true, |et| def.energy_type == et)
                                        && ((basic && include_basic_energy)
                                            || (!basic && include_special_energy))
                                    {
                                        mask[Action::SelectActiveEnergy(i as u8).encode()] = true;
                                        any = true;
                                    }
                                }
                            }
                        }
                    }
                    if allow_done || !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::MoveOpponentEnergyChoice {
                    target_player,
                    source,
                    destination,
                    remaining,
                    allow_done,
                    ..
                } => {
                    let mut any = false;
                    if remaining > 0 {
                        match (source, destination) {
                            (None, _) => {
                                for i in 0..MAX_SLOTS {
                                    let sref = SlotRef::from_index(i).unwrap();
                                    if !get_slot(self, target_player, sref).energies.is_empty() {
                                        mask[Action::SelectSlot(i as u8).encode()] = true;
                                        any = true;
                                    }
                                }
                            }
                            (Some(src), None) => {
                                for i in 0..MAX_SLOTS {
                                    let sref = SlotRef::from_index(i).unwrap();
                                    if sref != src && !get_slot(self, target_player, sref).is_empty()
                                    {
                                        mask[Action::SelectSlot(i as u8).encode()] = true;
                                        any = true;
                                    }
                                }
                            }
                            (Some(src), Some(_)) => {
                                let energies =
                                    get_slot(self, target_player, src).energies.as_slice();
                                for i in 0..energies.len().min(MAX_ENERGY_SELECT) {
                                    mask[Action::SelectActiveEnergy(i as u8).encode()] = true;
                                    any = true;
                                }
                            }
                        }
                    }
                    if allow_done || !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::MoveDamageAny {
                    target_player,
                    source,
                    ..
                } => {
                    mask[Action::EndOrDone.encode()] = true;
                    for i in 0..MAX_SLOTS {
                        let sref = SlotRef::from_index(i).unwrap();
                        match source {
                            None => {
                                if get_slot(self, target_player, sref).damage >= 10 {
                                    mask[Action::SelectSlot(i as u8).encode()] = true;
                                }
                            }
                            Some(src) if sref != src => {
                                if !get_slot(self, target_player, sref).is_empty() {
                                    mask[Action::SelectSlot(i as u8).encode()] = true;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                PendingStep::ChooseOpponentDiscardTarget {
                    target_player,
                    include_tools,
                    include_basic_energy,
                    include_special_energy,
                    include_stadium,
                    ..
                } => {
                    let mut any = false;
                    for i in 0..MAX_SLOTS {
                        let sref = SlotRef::from_index(i).unwrap();
                        let slot = get_slot(self, target_player, sref);
                        if slot.is_empty() {
                            continue;
                        }
                        let has_tool = include_tools && !slot.tools.is_empty();
                        let has_energy = slot.energies.as_slice().iter().any(|&e| {
                            let basic = card_def(self.cards[e as usize].def_id)
                                .flags
                                .contains(CardFlags::IS_BASIC_ENERGY);
                            if basic {
                                include_basic_energy
                            } else {
                                include_special_energy
                            }
                        });
                        if has_tool || has_energy {
                            mask[Action::SelectSlot(i as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if include_stadium && self.stadium.is_some() {
                        mask[Action::SelectNumber(0).encode()] = true;
                        any = true;
                    }
                    if !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::ChooseAttachedCard {
                    target_player,
                    slot,
                    include_tools,
                    include_basic_energy,
                    include_special_energy,
                    energy_type,
                    allow_done,
                    ..
                } => {
                    let slot = get_slot(self, target_player, slot);
                    let mut any = false;
                    if include_tools {
                        let tools = slot.tools.as_slice();
                        for i in 0..tools.len().min(MAX_MULLIGAN_DRAW_SELECT) {
                            mask[Action::SelectNumber(i as u8).encode()] = true;
                            any = true;
                        }
                    }
                    let energies = slot.energies.as_slice();
                    for i in 0..energies.len().min(MAX_ENERGY_SELECT) {
                        let basic = card_def(self.cards[energies[i] as usize].def_id)
                            .flags
                            .contains(CardFlags::IS_BASIC_ENERGY);
                        let type_ok = energy_type.map_or(true, |et| {
                            card_def(self.cards[energies[i] as usize].def_id).energy_type == et
                        });
                        if type_ok
                            && ((basic && include_basic_energy)
                                || (!basic && include_special_energy))
                        {
                            mask[Action::SelectActiveEnergy(i as u8).encode()] = true;
                            any = true;
                        }
                    }
                    if allow_done || !any {
                        mask[Action::EndOrDone.encode()] = true;
                    }
                }
                PendingStep::EvolveFromDeckChoose {
                    player,
                    remaining,
                    include_active,
                } => {
                    mask[Action::EndOrDone.encode()] = true;
                    let deck = &self.players[player as usize].deck;
                    let start = if include_active { 0 } else { 1 };
                    for i in start..MAX_SLOTS {
                        let sref = SlotRef::from_index(i).unwrap();
                        let Some(top) = get_slot(self, player, sref).top_card() else {
                            continue;
                        };
                        let name_id = card_def(self.cards[top as usize].def_id).name_id;
                        let evo = deck.as_slice().iter().any(|&c| {
                            card_def(self.cards[c as usize].def_id).evolves_from == Some(name_id)
                        });
                        if evo {
                            mask[Action::SelectSlot(i as u8).encode()] = true;
                        }
                    }
                    let _ = remaining;
                }
                PendingStep::ChooseAttack { source_def, .. }
                | PendingStep::ChooseAttackLock { source_def, .. } => {
                    let n = card_def(source_def).attacks.len();
                    if n == 0 {
                        mask[Action::EndOrDone.encode()] = true;
                    } else {
                        for i in 0..n {
                            mask[Action::SelectNumber(i as u8).encode()] = true;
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
                | PendingStep::DrawUpTo { .. }
                | PendingStep::ShuffleDeck { .. }
                | PendingStep::ShuffleHandAndDraw { .. }
                | PendingStep::BottomHandAndDraw { .. }
                | PendingStep::DiscardHandAndDraw { .. }
                | PendingStep::DealAccumulatedDamage { .. }
                | PendingStep::RunCheckState
                | PendingStep::FinishEndTurn
                | PendingStep::ExecuteCopiedAttack { .. } => {}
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

        // 2. Hand cards: Play Basic to bench, play Trainer, attach Tool, attach Energy, or Evolve
        let can_attach_energy = pl.energy_attached_turn != self.turn
            || pl
                .modifiers
                .as_slice()
                .iter()
                .any(|m| m.kind == ModifierKind::UnlimitedEnergyAttachments);
        let can_bench_basic = pl.first_empty_bench().is_some();

        for (h_idx, &inst_id) in pl.hand.as_slice().iter().enumerate() {
            let def = card_def(self.cards[inst_id as usize].def_id);
            match def.kind {
                CardKind::Pokemon => {
                    if def.stage == Stage::Basic {
                        if can_bench_basic {
                            mask[Action::SelectHand(h_idx as u8).encode()] = true;
                        }
                    } else {
                        // Normal rule (turn > 2 and not played this turn) OR a
                        // script-granted permission (Forest of Vitality, Boosted
                        // Evolution, Karrablast/Shelmet, ...).
                        for s_idx in 0..MAX_SLOTS {
                            let sref = SlotRef::from_index(s_idx).unwrap();
                            let slot = get_slot(self, p, sref);
                            let normal = self.turn > 2 && self.can_evolve_slot(slot, def.id);
                            let scripted = script_hooks()
                                .map(|h| (h.query_can_evolve)(self, p, sref, def.id))
                                .unwrap_or(false);
                            if normal || scripted {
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
                    if def.trainer_kind == Some(TrainerKind::Tool) {
                        for s_idx in 0..MAX_SLOTS {
                            let sref = SlotRef::from_index(s_idx).unwrap();
                            let slot = get_slot(self, p, sref);
                            if !slot.is_empty() && slot.tools.is_empty() {
                                mask[Action::PlayHandOnSlot {
                                    hand_idx: h_idx as u8,
                                    slot_idx: s_idx as u8,
                                }
                                .encode()] = true;
                            }
                        }
                    } else if can_play_trainer(self, p, def.id) {
                        mask[Action::SelectHand(h_idx as u8).encode()] = true;
                    }
                }
            }
        }

        // 3. Activatable Abilities on own Pokémon in play
        if let Some(hooks) = script_hooks() {
            for s_idx in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s_idx).unwrap();
                let slot = get_slot(self, p, sref);
                if let Some(top_id) = slot.top_card() {
                    let def = card_def(self.cards[top_id as usize].def_id);
                    if def.flags.contains(CardFlags::HAS_ACTIVE_ABILITY)
                        && !query_ability_locked(self, p, sref)
                        && (hooks.can_use_ability)(self, p, sref, def.id)
                    {
                        mask[Action::UseAbility(s_idx as u8).encode()] = true;
                    }
                }
            }
            // 4. Activatable Stadium once-per-turn effect
            if let Some((_, stad_inst)) = self.stadium {
                let s_def = card_def(self.cards[stad_inst as usize].def_id);
                if pl.stadium_used_turn != self.turn
                    && (hooks.can_use_stadium)(self, p, s_def.id)
                {
                    mask[Action::UseStadium.encode()] = true;
                }
            }
        }

        // 5. Retreat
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

        // 6. Attacks
        let first_turn_blocked = self.turn == 1 && p == self.first_player;
        if !first_turn_blocked
            && !pl.active.is_empty()
            && !pl.active.conditions.has(SC::ASLEEP)
            && !pl.active.conditions.has(SC::PARALYZED)
            && !is_slot_cannot_attack(self, p)
        {
            if let Some(top_id) = pl.active.top_card() {
                let def = card_def(self.cards[top_id as usize].def_id);
                let (provided, any_e) = query_provided_energy_ext(self, &pl.active);
                for (a_idx, atk) in def.attacks.iter().enumerate().take(3) {
                    if atk.is_gx && pl.gx_used {
                        continue;
                    }
                    if let Some(hooks) = script_hooks() {
                        if !(hooks.query_can_use_attack)(self, p, SlotRef::Active, def.id, a_idx) {
                            continue;
                        }
                    }
                    let modifier = script_hooks()
                        .map(|hooks| (hooks.query_attack_cost)(self, p, def.id, a_idx))
                        .unwrap_or(crate::cards::AttackCostModifier::None);
                    if can_pay_attack_cost(&provided, atk.cost, modifier, any_e) {
                        mask[Action::Attack(a_idx as u8).encode()] = true;
                    }
                }
                // Relicanth: previous-evolution attacks are also usable.
                if let Some(hooks) = script_hooks() {
                    if (hooks.query_use_previous_attacks)(self, p, SlotRef::Active) {
                        let stack = &pl.active.pokemon_stack;
                        let mut idx = def.attacks.len().min(3);
                        for k in 0..stack.len().saturating_sub(1) {
                            if idx >= 3 {
                                break;
                            }
                            let src = card_def(self.cards[stack.get(k).unwrap() as usize].def_id);
                            for atk in src.attacks.iter() {
                                if idx >= 3 {
                                    break;
                                }
                                if can_pay_attack_cost(
                                    &provided,
                                    atk.cost,
                                    crate::cards::AttackCostModifier::None,
                                    any_e,
                                ) {
                                    mask[Action::Attack(idx as u8).encode()] = true;
                                }
                                idx += 1;
                            }
                        }
                    }
                }
                // Slot 3: TM Tool attack (fast-path: only check if Active has a Tool attached)
                if !pl.active.tools.is_empty() {
                    if let Some(hooks) = script_hooks() {
                        if let Some(tm_cost) = (hooks.query_tm_attack_cost)(self, p) {
                            if can_pay_attack_cost(
                                &provided,
                                tm_cost,
                                crate::cards::AttackCostModifier::None,
                                any_e,
                            ) {
                                mask[Action::Attack(3).encode()] = true;
                            }
                        }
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
        let top_def = card_def(self.cards[top_id as usize].def_id);
        card_def(evo_def_id).evolves_from == Some(top_def.name_id)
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

        let actor = self.acting_player().unwrap_or(self.active_player);
        let vis = match action {
            Action::SelectDeck(_) | Action::SelectPrize(_) => EventVisibility::PlayerOnly(actor),
            Action::SelectHand(_)
                if matches!(
                    self.pending.top(),
                    Some(
                        PendingStep::SetupChooseActive { .. }
                            | PendingStep::SetupChooseBench { .. }
                    )
                ) =>
            {
                EventVisibility::PlayerOnly(actor)
            }
            _ => EventVisibility::Public,
        };
        let ev_kind = match action {
            Action::Attack(_) => EventKind::AttackUsed,
            _ => EventKind::ActionTaken,
        };
        self.emit_event(actor, ev_kind, 0, action.encode() as u16, 0xFF, vis);

        if let Some(top) = self.pending.top() {
            self.apply_pending_action(top, action)?;
        } else {
            self.apply_turn_action(action)?;
        }

        self.drain_automatic_steps();

        // If the next interactive step is SearchDeck, that player legally inspects their deck now.
        if let Some(PendingStep::SearchDeck { player, .. }) = self.pending.top() {
            self.record_deck_searched(player);
        }

        if self.phase == GamePhase::Finished {
            let win_code = match self.winner {
                Some(GameOutcome::Winner(p)) => p as u16,
                Some(GameOutcome::Draw) => 2,
                Some(GameOutcome::SuddenDeathNeeded) => 3,
                None => 0xFFFF,
            };
            self.emit_event(
                actor,
                EventKind::GameFinished,
                0,
                win_code,
                0xFF,
                EventVisibility::Public,
            );
        }
        Ok(())
    }

    #[inline]
    pub(crate) fn emit_event(
        &mut self,
        actor: PlayerId,
        kind: EventKind,
        card_def: CardDefId,
        value: u16,
        slot: u8,
        visibility: EventVisibility,
    ) {
        self.event_log.push(GameEvent {
            seq: 0,
            turn: self.turn,
            actor,
            kind,
            card_def,
            value,
            slot,
            visibility,
        });
    }

    /// Record that `player` has legally inspected their deck, locking their remaining face-down prize multiset.
    pub fn record_deck_searched(&mut self, player: PlayerId) {
        let mut defs = [0u16; PRIZE_COUNT];
        let mut n = 0usize;
        for slot in &self.players[player as usize].prizes {
            if let Some(cid) = slot.card {
                if !slot.face_up {
                    defs[n] = self.cards[cid as usize].def_id;
                    n += 1;
                }
            }
        }
        self.players[player as usize]
            .knowledge
            .lock_prize_pool(&defs[..n]);
    }

    /// Shuffle `player`'s deck, clearing known top/bottom deck order and logging the shuffle.
    pub fn shuffle_player_deck(&mut self, player: PlayerId) {
        self.rng
            .shuffle(self.players[player as usize].deck.as_mut_slice());
        self.players[player as usize].knowledge.on_deck_shuffled();
        self.emit_event(
            player,
            EventKind::DeckShuffled,
            0,
            self.players[player as usize].deck.len() as u16,
            0xFF,
            EventVisibility::Public,
        );
    }

    /// Finish Perrin's "put Pokemon from hand into the deck, then search that many".
    fn finish_hand_to_deck(&mut self, player: PlayerId, max: u8, remaining: u8) {
        let picked = max.saturating_sub(remaining);
        self.pending.pop();
        self.shuffle_player_deck(player);
        if picked > 0 {
            self.pending.push(PendingStep::SearchDeck {
                player,
                filter: CardFilter::AnyPokemon,
                remaining: picked,
                dest: SearchDest::Hand,
                allow_fail_to_find: true,
                shuffle_after: true,
            });
        }
    }

    /// Pop the top card of `player`'s deck while updating `PlayerKnowledge`.
    #[inline]
    pub(crate) fn pop_deck_card(&mut self, player: PlayerId) -> Option<CardInstId> {
        let pl = &mut self.players[player as usize];
        let card = pl.deck.pop()?;
        let rem = pl.deck.len();
        pl.knowledge.on_deck_pop(rem);
        Some(card)
    }

    fn apply_pending_action(
        &mut self,
        step: PendingStep,
        action: Action,
    ) -> Result<(), &'static str> {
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
            (PendingStep::DiscardHand { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (PendingStep::DiscardHandFiltered { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::DiscardHandForDamage {
                    player,
                    base,
                    per_count,
                    draw_per,
                    discarded,
                    ..
                },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                self.finish_discard_hand_for_damage(
                    player, base, per_count, draw_per, discarded,
                );
                Ok(())
            }
            (
                PendingStep::ChooseOpponentHandCard {
                    player,
                    remaining,
                    dest,
                    ..
                },
                Action::SelectHand(h),
            ) => {
                let opp = opponent(player);
                let card = self.players[opp as usize]
                    .hand
                    .remove_at(h as usize)
                    .ok_or("bad hand idx")?;
                match dest {
                    OpponentHandDest::Discard => {
                        self.players[opp as usize].discard.push(card);
                    }
                    OpponentHandDest::ShuffleIntoDeck => {
                        self.players[opp as usize].deck.push(card);
                        self.shuffle_player_deck(opp);
                    }
                    OpponentHandDest::Bench => {
                        let b = self.players[opp as usize]
                            .first_empty_bench()
                            .ok_or("bench full")?;
                        let slot = &mut self.players[opp as usize].bench[b];
                        slot.pokemon_stack.push(card);
                        slot.played_turn = self.turn;
                        let def = self.cards[card as usize].def_id;
                        self.notify_bench_placed(opp, SlotRef::Bench(b as u8), def);
                    }
                    OpponentHandDest::BottomDeck => {
                        self.push_to_deck_bottom(opp, &[card]);
                    }
                    OpponentHandDest::UseSupporterEffect => {
                        let sid = self.cards[card as usize].def_id;
                        self.players[opp as usize].hand.push(card);
                        self.pending.pop();
                        if let Some(hooks) = script_hooks() {
                            self.step_ctx.reset();
                            self.step_ctx.source_card = Some(sid);
                            (hooks.play_trainer)(self, player, sid);
                        }
                        return Ok(());
                    }
                }
                if remaining <= 1 {
                    self.pending.pop();
                } else if let Some(PendingStep::ChooseOpponentHandCard { remaining: r, .. }) =
                    self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (PendingStep::ChooseOpponentHandCard { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::ReorderTopDeck {
                    player,
                    owner,
                    count,
                },
                Action::SelectDeck(d_idx),
            ) => {
                let card = self.players[owner as usize]
                    .deck
                    .remove_at(d_idx as usize)
                    .ok_or("bad deck idx")?;
                self.step_ctx.top_deck_selected.push(card);
                if self.step_ctx.top_deck_selected.len() == count as usize {
                    self.pending.pop();
                    let n = self.step_ctx.top_deck_selected.len();
                    let mut picked = [0u8; 16];
                    picked[..n].copy_from_slice(self.step_ctx.top_deck_selected.as_slice());
                    // The picked cards are in the transit stack; put the first
                    // pick back last so it ends up on top.
                    for k in (0..n).rev() {
                        self.players[owner as usize].deck.push(picked[k]);
                    }
                    self.step_ctx.top_deck_selected.clear();
                }
                Ok(())
            }
            (
                PendingStep::ChooseOption { player, purpose, .. },
                Action::SelectNumber(n),
            ) => {
                self.pending.pop();
                match purpose {
                    OptionPurpose::BrockScouting => {
                        let (filter, remaining) = if n == 0 {
                            (CardFilter::BasicPokemon, 2)
                        } else {
                            (CardFilter::EvolutionPokemon, 1)
                        };
                        self.pending.push(PendingStep::SearchDeck {
                            player,
                            filter,
                            remaining,
                            dest: SearchDest::Hand,
                            allow_fail_to_find: true,
                            shuffle_after: true,
                        });
                    }
                    OptionPurpose::DeductionKit => {
                        let len = self.players[player as usize].deck.len();
                        let n_cards = len.min(3);
                        if n == 0 {
                            if n_cards > 0 {
                                self.pending.push(PendingStep::ReorderTopDeck {
                                    player,
                                    owner: player,
                                    count: n_cards as u8,
                                });
                            }
                        } else {
                            let mut buf = [0u8; 3];
                            for slot in buf.iter_mut().take(n_cards) {
                                if let Some(c) = self.players[player as usize].deck.pop() {
                                    *slot = c;
                                }
                            }
                            self.rng.shuffle(&mut buf[..n_cards]);
                            self.push_to_deck_bottom(player, &buf[..n_cards]);
                        }
                    }
                    OptionPurpose::CrobatEchoingMadness => {
                        let opp = opponent(player);
                        let kind = if n == 0 {
                            ModifierKind::CannotPlayItems
                        } else {
                            ModifierKind::CannotPlaySupporters
                        };
                        self.players[opp as usize].modifiers.push(TimedModifier {
                            kind,
                            expiry: Expiry::EndOfTurn {
                                player: opp,
                                turns_remaining: 1,
                            },
                            source_card: 0,
                        });
                    }
                    OptionPurpose::AbsolFutureSight => {
                        let owner = if n == 0 { player } else { opponent(player) };
                        let count = self.players[owner as usize].deck.len().min(3) as u8;
                        if count > 0 {
                            self.pending.push(PendingStep::ReorderTopDeck {
                                player,
                                owner,
                                count,
                            });
                        }
                    }
                    OptionPurpose::WalkingWakeUndulatingSlice => {
                        let counters = n.min(9) as u16;
                        if counters > 0 {
                            let cur = get_slot(self, player, SlotRef::Active).damage;
                            get_slot_mut(self, player, SlotRef::Active).damage =
                                cur.saturating_add(counters * 10);
                            self.deal_active_damage(player, counters * 20);
                        }
                    }
                    OptionPurpose::Kieran => {
                        if n == 0 {
                            let has_bench = (0..MAX_BENCH).any(|b| {
                                !self.players[player as usize].bench[b].is_empty()
                            });
                            if has_bench {
                                self.pending.push(PendingStep::ChooseOwnSlot {
                                    player,
                                    filter: SlotFilter::BenchOnly,
                                    purpose: SlotPurpose::SwitchSelf,
                                });
                            }
                        } else {
                            self.players[player as usize].modifiers.push(TimedModifier {
                                kind: ModifierKind::AttackDamageBonusVsEx(30),
                                expiry: Expiry::EndOfTurn {
                                    player,
                                    turns_remaining: 1,
                                },
                                source_card: 0,
                            });
                        }
                    }
                    OptionPurpose::TymeGuessGroup { hp } => {
                        self.pending.push(PendingStep::ChooseOption {
                            player,
                            purpose: OptionPurpose::TymeGuess {
                                hp,
                                base: n as u16 * 100,
                            },
                            count: 10,
                        });
                    }
                    OptionPurpose::TymeGuess { hp, base } => {
                        let guess = base + (n as u16 + 1) * 10;
                        let drawer = if guess == hp { player } else { opponent(player) };
                        self.pending.push(PendingStep::DrawCards {
                            player: drawer,
                            count: 4,
                        });
                    }
                    OptionPurpose::OptionalSwitchSelf => {
                        if n == 0 && self.players[player as usize].bench_count() > 0 {
                            self.pending.push(PendingStep::GustSwitch {
                                chooser: player,
                                target_player: player,
                            });
                        }
                    }
                    OptionPurpose::OptionalExtraDamage {
                        base,
                        bonus,
                        recoil,
                    } => {
                        if n == 0 {
                            self.deal_active_damage(player, base.saturating_add(bonus));
                            if recoil > 0 {
                                self.players[player as usize].active.damage =
                                    self.players[player as usize]
                                        .active
                                        .damage
                                        .saturating_add(recoil);
                            }
                        } else {
                            self.deal_active_damage(player, base);
                        }
                    }
                    OptionPurpose::RemoveSpecialCondition { mask } => {
                        const BITS: [u8; 5] = [
                            SC::POISONED,
                            SC::BURNED,
                            SC::ASLEEP,
                            SC::PARALYZED,
                            SC::CONFUSED,
                        ];
                        let mut seen = 0u8;
                        for cond in BITS {
                            if mask & cond != 0 {
                                if seen == n {
                                    self.players[player as usize]
                                        .active
                                        .conditions
                                        .remove(cond);
                                    break;
                                }
                                seen = seen.saturating_add(1);
                            }
                        }
                    }
                }
                Ok(())
            }
            (
                PendingStep::HandToDeck {
                    player,
                    max,
                    remaining,
                },
                Action::SelectHand(h),
            ) => {
                let Some(card) = self.players[player as usize].hand.remove_at(h as usize) else {
                    return Err("bad hand idx");
                };
                // The revealed card goes into the deck right away; the deck is
                // shuffled when the selection finishes.
                self.players[player as usize].deck.push(card);
                let left = remaining.saturating_sub(1);
                if left == 0 {
                    self.finish_hand_to_deck(player, max, left);
                } else if let Some(PendingStep::HandToDeck { remaining, .. }) =
                    self.pending.top_mut()
                {
                    *remaining = left;
                }
                Ok(())
            }
            (
                PendingStep::HandToDeck {
                    player,
                    max,
                    remaining,
                },
                Action::EndOrDone,
            ) => {
                self.finish_hand_to_deck(player, max, remaining);
                Ok(())
            }
            (
                PendingStep::HandToBottom {
                    player,
                    draw_after,
                    ..
                },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                if draw_after > 0 {
                    self.pending.push(PendingStep::DrawCards {
                        player,
                        count: draw_after,
                    });
                }
                Ok(())
            }
            (
                PendingStep::HandToBottom {
                    player,
                    remaining,
                    draw_after,
                },
                Action::SelectHand(h),
            ) => {
                let Some(card) = self.players[player as usize].hand.remove_at(h as usize) else {
                    return Err("bad hand idx");
                };
                self.push_to_deck_bottom(player, &[card]);
                let left = remaining.saturating_sub(1);
                let hand_empty = self.players[player as usize].hand.is_empty();
                if left == 0 || hand_empty {
                    self.pending.pop();
                    if draw_after > 0 {
                        self.pending.push(PendingStep::DrawCards {
                            player,
                            count: draw_after,
                        });
                    }
                } else if let Some(PendingStep::HandToBottom { remaining, .. }) =
                    self.pending.top_mut()
                {
                    *remaining = left;
                }
                Ok(())
            }
            (
                PendingStep::ShuffleHandToDeck { player, .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                self.shuffle_player_deck(player);
                Ok(())
            }
            (
                PendingStep::ShuffleHandToDeck {
                    player,
                    remaining,
                },
                Action::SelectHand(h),
            ) => {
                let Some(card) = self.players[player as usize].hand.remove_at(h as usize) else {
                    return Err("bad hand idx");
                };
                self.players[player as usize].deck.push(card);
                let left = remaining.saturating_sub(1);
                let hand_empty = self.players[player as usize].hand.is_empty();
                if left == 0 || hand_empty {
                    self.pending.pop();
                    self.shuffle_player_deck(player);
                } else if let Some(PendingStep::ShuffleHandToDeck { remaining, .. }) =
                    self.pending.top_mut()
                {
                    *remaining = left;
                }
                Ok(())
            }
            (
                PendingStep::RevealHandPokemonForDamage {
                    player,
                    seen_types,
                    per_type_damage,
                },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                let total = seen_types.count_ones() as u16 * per_type_damage;
                if total > 0 {
                    self.deal_active_damage(player, total);
                }
                Ok(())
            }
            (
                PendingStep::RevealHandPokemonForDamage { player, .. },
                Action::SelectHand(h),
            ) => {
                let Some(card) = self.players[player as usize].hand.get(h as usize) else {
                    return Err("bad hand idx");
                };
                let def = card_def(self.cards[card as usize].def_id);
                if def.kind != CardKind::Pokemon {
                    return Err("only Pokemon can be revealed");
                }
                let bit = 1u16 << (def.energy_type as u8);
                if let Some(PendingStep::RevealHandPokemonForDamage { seen_types, .. }) =
                    self.pending.top_mut()
                {
                    *seen_types |= bit;
                }
                Ok(())
            }
            (
                PendingStep::TymeChoosePokemon { .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::TymeChoosePokemon { player },
                Action::SelectHand(h),
            ) => {
                let Some(card) = self.players[player as usize].hand.get(h as usize) else {
                    return Err("bad hand idx");
                };
                let def = card_def(self.cards[card as usize].def_id);
                if def.kind != CardKind::Pokemon {
                    return Err("only Pokemon can be chosen");
                }
                let hp = def.hp;
                self.pending.pop();
                self.pending.push(PendingStep::ChooseOption {
                    player: opponent(player),
                    purpose: OptionPurpose::TymeGuessGroup { hp },
                    count: 5,
                });
                Ok(())
            }
            (
                PendingStep::DiscardFromTop {
                    player,
                    look_count,
                },
                Action::SelectDeck(d),
            ) => {
                let card = self.players[player as usize]
                    .deck
                    .remove_at(d as usize)
                    .ok_or("bad deck idx")?;
                self.players[player as usize].discard.push(card);
                let left = look_count.saturating_sub(1);
                if left == 0 {
                    self.pending.pop();
                } else if let Some(PendingStep::DiscardFromTop { look_count, .. }) =
                    self.pending.top_mut()
                {
                    *look_count = left;
                }
                Ok(())
            }
            (PendingStep::DiscardFromTop { player, look_count }, Action::EndOrDone) => {
                self.pending.pop();
                let count = look_count.min(self.players[player as usize].deck.len() as u8);
                if count > 0 {
                    self.pending.push(PendingStep::ReorderTopDeck {
                        player,
                        owner: player,
                        count,
                    });
                }
                Ok(())
            }
            (PendingStep::TopCardToBottom { player, .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (PendingStep::ShuffleOwnerDeck { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (PendingStep::ShuffleOwnerDeck { owner, .. }, Action::SelectNumber(1)) => {
                self.pending.pop();
                self.shuffle_player_deck(owner);
                Ok(())
            }
            (PendingStep::ChooseAttack { player, source_def }, Action::SelectNumber(n)) => {
                self.pending.pop();
                let len = card_def(source_def).attacks.len();
                if (n as usize) < len {
                    self.execute_copied_attack(player, source_def, n as usize);
                }
                Ok(())
            }
            (PendingStep::ChooseAttack { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (PendingStep::ChooseAttackLock { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (PendingStep::ChooseRevealedAttack { .. }, Action::EndOrDone) => {
                self.pending.pop();
                self.return_revealed_to_deck();
                Ok(())
            }
            (PendingStep::ChooseRevealedAttackIndex { .. }, Action::EndOrDone) => {
                self.pending.pop();
                self.return_revealed_to_deck();
                Ok(())
            }
            (PendingStep::ChooseRevealedAttack { player }, Action::SelectNumber(pos)) => {
                let Some(card) = self.step_ctx.top_deck_selected.get(pos as usize) else {
                    return Ok(());
                };
                let source = self.cards[card as usize].def_id;
                self.pending.pop();
                self.pending.push(PendingStep::ChooseRevealedAttackIndex {
                    player,
                    source_def: source,
                });
                Ok(())
            }
            (
                PendingStep::ChooseRevealedAttackIndex { player, source_def },
                Action::SelectNumber(n),
            ) => {
                if (n as usize) >= card_def(source_def).attacks.len() {
                    return Ok(());
                }
                self.return_revealed_to_deck();
                self.pending.pop();
                self.execute_copied_attack(player, source_def, n as usize);
                Ok(())
            }
            (PendingStep::LookAtOpponentPrize { player }, Action::SelectNumber(n)) => {
                self.pending.pop();
                let pl = &mut self.players[player as usize];
                pl.revealed_opp_prize = n;
                pl.revealed_opp_prize_turn = self.turn;
                Ok(())
            }
            (PendingStep::LookAtOwnPrize { player }, Action::SelectNumber(n)) => {
                self.pending.pop();
                let idx = n as usize;
                if idx < PRIZE_COUNT {
                    if let Some(cid) = self.players[player as usize].prizes[idx].card {
                        let def_id = self.cards[cid as usize].def_id;
                        self.players[player as usize].own_prizes_seen[idx] = Some(def_id);
                    }
                }
                Ok(())
            }
            (PendingStep::MoveEnergyAny { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (PendingStep::MoveDamageAny { .. }, Action::EndOrDone) => {
                self.pending.pop();
                self.pending.push(PendingStep::RunCheckState);
                Ok(())
            }
            (
                PendingStep::MoveDamageAny {
                    target_player,
                    source: None,
                    ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                if get_slot(self, target_player, sref).damage >= 10 {
                    if let Some(PendingStep::MoveDamageAny { source, .. }) =
                        self.pending.top_mut()
                    {
                        *source = Some(sref);
                    }
                }
                Ok(())
            }
            (
                PendingStep::MoveDamageAny {
                    target_player,
                    source: Some(src),
                    ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let dst = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                if dst == src || get_slot(self, target_player, src).damage < 10 {
                    return Ok(());
                }
                get_slot_mut(self, target_player, src).damage -= 10;
                let slot = get_slot_mut(self, target_player, dst);
                slot.damage = slot.damage.saturating_add(10);
                let still_has_counters = get_slot(self, target_player, src).damage >= 10;
                if let Some(PendingStep::MoveDamageAny { source, .. }) = self.pending.top_mut() {
                    *source = if still_has_counters { Some(src) } else { None };
                }
                Ok(())
            }
            (
                PendingStep::ChooseOpponentDiscardTarget { .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::ChooseOpponentDiscardTarget {
                    include_stadium,
                    ..
                },
                Action::SelectNumber(0),
            ) => {
                self.pending.pop();
                if include_stadium {
                    if let Some((owner, stadium)) = self.stadium.take() {
                        self.players[owner as usize].discard.push(stadium);
                    }
                    self.pending.push(PendingStep::RunCheckState);
                }
                Ok(())
            }
            (
                PendingStep::ChooseOpponentDiscardTarget {
                    chooser,
                    target_player,
                    include_tools,
                    include_basic_energy,
                    include_special_energy,
                    ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                self.pending.pop();
                self.pending.push(PendingStep::ChooseAttachedCard {
                    chooser,
                    target_player,
                    slot: sref,
                    include_tools,
                    include_basic_energy,
                    include_special_energy,
                    energy_type: None,
                    allow_done: false,
                    dest: AttachedCardDest::Discard,
                });
                Ok(())
            }
            (
                PendingStep::ChooseAttachedCard { .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::ChooseAttachedCard {
                    target_player,
                    slot,
                    dest,
                    ..
                },
                Action::SelectNumber(n),
            ) => {
                let tool = get_slot_mut(self, target_player, slot)
                    .tools
                    .remove_at(n as usize)
                    .ok_or("bad tool idx")?;
                self.move_attached_card_to(target_player, tool, dest);
                self.pending.pop();
                self.pending.push(PendingStep::RunCheckState);
                Ok(())
            }
            (
                PendingStep::ChooseAttachedCard {
                    target_player,
                    slot,
                    include_basic_energy,
                    include_special_energy,
                    energy_type,
                    dest,
                    ..
                },
                Action::SelectActiveEnergy(e_idx),
            ) => {
                let card = get_slot(self, target_player, slot)
                    .energies
                    .get(e_idx as usize)
                    .ok_or("bad energy idx")?;
                let basic = card_def(self.cards[card as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY);
                let type_ok = energy_type.map_or(true, |et| {
                    card_def(self.cards[card as usize].def_id).energy_type == et
                });
                if !type_ok
                    || !((basic && include_basic_energy)
                        || (!basic && include_special_energy))
                {
                    return Err("energy does not match attached-card filter");
                }
                let card = get_slot_mut(self, target_player, slot)
                    .energies
                    .remove_at(e_idx as usize)
                    .ok_or("bad energy idx")?;
                self.move_attached_card_to(target_player, card, dest);
                self.pending.pop();
                self.pending.push(PendingStep::RunCheckState);
                Ok(())
            }
            (PendingStep::MoveEnergyAny { source: None, .. }, Action::SelectSlot(s_idx)) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                if let Some(PendingStep::MoveEnergyAny { source, .. }) = self.pending.top_mut() {
                    *source = Some(sref);
                }
                Ok(())
            }
            (
                PendingStep::MoveEnergyAny {
                    player,
                    source: Some(src),
                    fixed_source,
                },
                Action::SelectSlot(d_idx),
            ) => {
                let dst = SlotRef::from_index(d_idx as usize).ok_or("bad slot")?;
                if let Some(energy) = get_slot_mut(self, player, src).energies.pop() {
                    get_slot_mut(self, player, dst).energies.push(energy);
                }
                if fixed_source.is_some() {
                    if get_slot(self, player, src).energies.is_empty() {
                        self.pending.pop();
                    }
                } else if let Some(PendingStep::MoveEnergyAny { source, .. }) =
                    self.pending.top_mut()
                {
                    *source = None;
                }
                Ok(())
            }
            (PendingStep::MoveEnergyChoice { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::MoveEnergyChoice {
                    source: None, ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                if let Some(PendingStep::MoveEnergyChoice { source, .. }) =
                    self.pending.top_mut()
                {
                    *source = Some(sref);
                }
                Ok(())
            }
            (
                PendingStep::MoveEnergyChoice {
                    source: Some(_),
                    destination: None,
                    ..
                },
                Action::SelectSlot(d_idx),
            ) => {
                let dest = SlotRef::from_index(d_idx as usize).ok_or("bad slot")?;
                if let Some(PendingStep::MoveEnergyChoice { destination, .. }) =
                    self.pending.top_mut()
                {
                    *destination = Some(dest);
                }
                Ok(())
            }
            (
                PendingStep::MoveEnergyChoice {
                    player,
                    source: Some(src),
                    destination: Some(dst),
                    remaining,
                    include_basic_energy,
                    include_special_energy,
                    energy_type,
                    ..
                },
                Action::SelectActiveEnergy(e_idx),
            ) => {
                let card = get_slot(self, player, src)
                    .energies
                    .get(e_idx as usize)
                    .ok_or("bad energy idx")?;
                let def = card_def(self.cards[card as usize].def_id);
                let basic = def.flags.contains(CardFlags::IS_BASIC_ENERGY);
                if !energy_type.map_or(true, |et| def.energy_type == et)
                    || !((basic && include_basic_energy)
                        || (!basic && include_special_energy))
                {
                    return Err("energy does not match move filter");
                }
                let card = get_slot_mut(self, player, src)
                    .energies
                    .remove_at(e_idx as usize)
                    .ok_or("bad energy idx")?;
                get_slot_mut(self, player, dst).energies.push(card);
                let next_remaining = remaining.saturating_sub(1);
                let more = next_remaining > 0
                    && get_slot(self, player, src)
                        .energies
                        .as_slice()
                        .iter()
                        .any(|&e| {
                            let def = card_def(self.cards[e as usize].def_id);
                            let basic = def.flags.contains(CardFlags::IS_BASIC_ENERGY);
                            energy_type.map_or(true, |et| def.energy_type == et)
                                && ((basic && include_basic_energy)
                                    || (!basic && include_special_energy))
                        });
                if next_remaining == 0 || !more {
                    self.pending.pop();
                } else if let Some(PendingStep::MoveEnergyChoice { remaining, .. }) =
                    self.pending.top_mut()
                {
                    *remaining = next_remaining;
                }
                Ok(())
            }
            (PendingStep::MoveOpponentEnergyChoice { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::MoveOpponentEnergyChoice {
                    source: None, ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                if let Some(PendingStep::MoveOpponentEnergyChoice { source, .. }) =
                    self.pending.top_mut()
                {
                    *source = Some(sref);
                }
                Ok(())
            }
            (
                PendingStep::MoveOpponentEnergyChoice {
                    source: Some(_),
                    destination: None,
                    ..
                },
                Action::SelectSlot(d_idx),
            ) => {
                let dest = SlotRef::from_index(d_idx as usize).ok_or("bad slot")?;
                if let Some(PendingStep::MoveOpponentEnergyChoice { destination, .. }) =
                    self.pending.top_mut()
                {
                    *destination = Some(dest);
                }
                Ok(())
            }
            (
                PendingStep::MoveOpponentEnergyChoice {
                    target_player,
                    source: Some(src),
                    destination: Some(dst),
                    remaining,
                    ..
                },
                Action::SelectActiveEnergy(e_idx),
            ) => {
                let card = get_slot(self, target_player, src)
                    .energies
                    .get(e_idx as usize)
                    .ok_or("bad energy idx")?;
                let card = get_slot_mut(self, target_player, src)
                    .energies
                    .remove_at(e_idx as usize)
                    .ok_or("bad energy idx")?;
                get_slot_mut(self, target_player, dst).energies.push(card);
                let next_remaining = remaining.saturating_sub(1);
                let more = next_remaining > 0
                    && !get_slot(self, target_player, src).energies.is_empty();
                if next_remaining == 0 || !more {
                    self.pending.pop();
                } else if let Some(PendingStep::MoveOpponentEnergyChoice { remaining, .. }) =
                    self.pending.top_mut()
                {
                    *remaining = next_remaining;
                }
                Ok(())
            }
            (PendingStep::EvolveFromDeckChoose { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::EvolveFromDeckChoose {
                    player,
                    remaining,
                    include_active,
                },
                Action::SelectSlot(s_idx),
            ) => {
                self.pending.pop();
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                let Some(top) = get_slot(self, player, sref).top_card() else {
                    return Ok(());
                };
                let name_id = card_def(self.cards[top as usize].def_id).name_id;
                if remaining > 1 {
                    self.pending.push(PendingStep::EvolveFromDeckChoose {
                        player,
                        remaining: remaining - 1,
                        include_active,
                    });
                }
                self.pending.push(PendingStep::SearchDeck {
                    player,
                    filter: CardFilter::EvolvesFrom(name_id),
                    remaining: 1,
                    dest: SearchDest::EvolveOnto { slot: sref },
                    allow_fail_to_find: true,
                    shuffle_after: true,
                });
                Ok(())
            }
            (
                PendingStep::ChooseAttackLock {
                    player,
                    source_def,
                },
                Action::SelectNumber(n),
            ) => {
                self.pending.pop();
                let len = card_def(source_def).attacks.len();
                if (n as usize) < len {
                    let defender = opponent(player);
                    get_slot_mut(self, defender, SlotRef::Active)
                        .modifiers
                        .push(TimedModifier {
                            kind: ModifierKind::AttackLockedNextTurn { attack_idx: n },
                            expiry: Expiry::UntilLeaveActiveOrEvolve {
                                player: defender,
                                turns_remaining: 1,
                            },
                            source_card: source_def,
                        });
                }
                Ok(())
            }
            (PendingStep::MoveCountersToActive { .. }, Action::EndOrDone) => {
                self.pending.pop();
                self.pending.push(PendingStep::RunCheckState);
                Ok(())
            }
            (
                PendingStep::MoveCountersToActive {
                    player,
                    source_owner,
                    move_all,
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                let opp = opponent(player);
                let mut moved = 0u16;
                {
                    let src = get_slot_mut(self, source_owner, sref);
                    if src.damage >= 10 {
                        moved = if move_all { src.damage } else { 10 };
                        src.damage -= moved;
                    }
                }
                if moved > 0 {
                    let dst = get_slot_mut(self, opp, SlotRef::Active);
                    dst.damage = dst.damage.saturating_add(moved);
                    if move_all {
                        self.pending.pop();
                        self.pending.push(PendingStep::RunCheckState);
                    }
                }
                Ok(())
            }
            (PendingStep::TopCardToBottom { owner, .. }, Action::SelectNumber(1)) => {
                self.pending.pop();
                let top = self.players[owner as usize].deck.pop().unwrap();
                let n = self.players[owner as usize].deck.len();
                let mut rest = [0u8; 60];
                for i in 0..n {
                    rest[i] = self.players[owner as usize].deck.remove_at(0).unwrap();
                }
                self.players[owner as usize].deck.push(top);
                for &c in &rest[..n] {
                    self.players[owner as usize].deck.push(c);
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
                if remaining <= 1 || self.players[player as usize].hand.is_empty() {
                    self.pending.pop();
                } else if let Some(PendingStep::DiscardHand { remaining: r, .. }) =
                    self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (
                PendingStep::DiscardHandFiltered {
                    player,
                    filter,
                    remaining,
                    ..
                },
                Action::SelectHand(h),
            ) => {
                let hand = self.players[player as usize].hand.as_slice();
                let card = *hand.get(h as usize).ok_or("bad hand idx")?;
                if !matches_card_filter(self.cards[card as usize].def_id, filter) {
                    return Err("card does not match discard filter");
                }
                let card = self.players[player as usize]
                    .hand
                    .remove_at(h as usize)
                    .unwrap();
                self.players[player as usize].discard.push(card);
                self.step_ctx.push_selected(card);
                let still_matching = self.players[player as usize]
                    .hand
                    .as_slice()
                    .iter()
                    .any(|&c| matches_card_filter(self.cards[c as usize].def_id, filter));
                if remaining <= 1 || !still_matching {
                    self.pending.pop();
                } else if let Some(PendingStep::DiscardHandFiltered { remaining: r, .. }) =
                    self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (
                PendingStep::DiscardHandForDamage {
                    player,
                    filter,
                    remaining,
                    base,
                    per_count,
                    draw_per,
                    discarded,
                    ..
                },
                Action::SelectHand(h),
            ) => {
                let hand = self.players[player as usize].hand.as_slice();
                let card = *hand.get(h as usize).ok_or("bad hand idx")?;
                if !matches_card_filter(self.cards[card as usize].def_id, filter) {
                    return Err("card does not match discard filter");
                }
                let card = self.players[player as usize]
                    .hand
                    .remove_at(h as usize)
                    .ok_or("bad hand idx")?;
                self.players[player as usize].discard.push(card);
                let discarded = discarded.saturating_add(1);
                let still_matching = self.players[player as usize]
                    .hand
                    .as_slice()
                    .iter()
                    .any(|&c| matches_card_filter(self.cards[c as usize].def_id, filter));
                if remaining <= 1 || !still_matching {
                    self.pending.pop();
                    self.finish_discard_hand_for_damage(
                        player, base, per_count, draw_per, discarded,
                    );
                } else if let Some(PendingStep::DiscardHandForDamage {
                    remaining: r,
                    discarded: d,
                    ..
                }) = self.pending.top_mut()
                {
                    *r -= 1;
                    *d = discarded;
                }
                Ok(())
            }
            (
                PendingStep::AttachHandEnergy {
                    player, ..
                },
                Action::EndOrDone,
            ) => {
                if let Some(card) = self.step_ctx.in_flight.take() {
                    let pl = &mut self.players[player as usize];
                    if !pl.hand.push(card) {
                        pl.discard.push(card);
                    }
                }
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::AttachHandEnergy {
                    player,
                    filter,
                    ..
                },
                Action::SelectHand(h),
            ) => {
                if self.step_ctx.in_flight.is_some() {
                    return Err("cannot choose another hand card before attaching");
                }
                let hand = self.players[player as usize].hand.as_slice();
                let card = *hand.get(h as usize).ok_or("bad hand idx")?;
                if !matches_card_filter(self.cards[card as usize].def_id, filter) {
                    return Err("card does not match attach filter");
                }
                let card = self.players[player as usize]
                    .hand
                    .remove_at(h as usize)
                    .ok_or("bad hand idx")?;
                self.step_ctx.in_flight = Some(card);
                Ok(())
            }
            (
                PendingStep::AttachHandEnergy {
                    player,
                    filter,
                    remaining,
                    slot_filter,
                    count_into_last_count,
                    ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                if get_slot(self, player, sref).is_empty()
                    || !matches_slot_filter(self, player, sref, slot_filter)
                {
                    return Err("slot does not match attach filter");
                }
                let card = self
                    .step_ctx
                    .in_flight
                    .take()
                    .ok_or("missing in-flight energy")?;
                get_slot_mut(self, player, sref).energies.push(card);
                if count_into_last_count {
                    self.step_ctx.last_count = self.step_ctx.last_count.saturating_add(1);
                }
                let next_remaining = remaining.saturating_sub(1);
                let more = next_remaining > 0
                    && self.players[player as usize]
                        .hand
                        .as_slice()
                        .iter()
                        .any(|&c| matches_card_filter(self.cards[c as usize].def_id, filter));
                if next_remaining == 0 || !more {
                    self.pending.pop();
                } else if let Some(PendingStep::AttachHandEnergy {
                    remaining,
                    ..
                }) = self.pending.top_mut()
                {
                    *remaining = next_remaining;
                }
                Ok(())
            }
            (
                PendingStep::DiscardEnergyForDamage {
                    player,
                    base,
                    per_count,
                    discarded,
                    then_paralyze_at,
                    then_snipe_damage,
                    ..
                },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                self.finish_discard_energy_for_damage(
                    player,
                    base,
                    per_count,
                    discarded,
                    then_paralyze_at,
                    then_snipe_damage,
                );
                Ok(())
            }
            (
                PendingStep::DiscardEnergyForDamage {
                    player,
                    filter,
                    source: None,
                    ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                let has = get_slot(self, player, sref)
                    .energies
                    .as_slice()
                    .iter()
                    .any(|&e| matches_card_filter(self.cards[e as usize].def_id, filter));
                if !has {
                    return Err("no matching energy on slot");
                }
                if let Some(PendingStep::DiscardEnergyForDamage { source, .. }) =
                    self.pending.top_mut()
                {
                    *source = Some(sref);
                }
                Ok(())
            }
            (
                PendingStep::DiscardEnergyForDamage {
                    player,
                    filter,
                    fixed_source,
                    source: Some(src),
                    remaining,
                    base,
                    per_count,
                    discarded,
                    then_paralyze_at,
                    then_snipe_damage,
                    ..
                },
                Action::SelectActiveEnergy(e_idx),
            ) => {
                let card = get_slot(self, player, src)
                    .energies
                    .get(e_idx as usize)
                    .ok_or("bad energy idx")?;
                if !matches_card_filter(self.cards[card as usize].def_id, filter) {
                    return Err("energy does not match discard filter");
                }
                let card = get_slot_mut(self, player, src)
                    .energies
                    .remove_at(e_idx as usize)
                    .ok_or("bad energy idx")?;
                self.players[player as usize].discard.push(card);
                let discarded = discarded.saturating_add(1);
                let next_remaining = remaining.saturating_sub(1);
                let more = next_remaining > 0
                    && if fixed_source.is_some() {
                        get_slot(self, player, src)
                            .energies
                            .as_slice()
                            .iter()
                            .any(|&e| {
                                matches_card_filter(self.cards[e as usize].def_id, filter)
                            })
                    } else {
                        (0..MAX_SLOTS).any(|i| {
                            let sref = SlotRef::from_index(i).unwrap();
                            get_slot(self, player, sref)
                                .energies
                                .as_slice()
                                .iter()
                                .any(|&e| {
                                    matches_card_filter(self.cards[e as usize].def_id, filter)
                                })
                        })
                    };
                if next_remaining == 0 || !more {
                    self.pending.pop();
                    self.finish_discard_energy_for_damage(
                        player,
                        base,
                        per_count,
                        discarded,
                        then_paralyze_at,
                        then_snipe_damage,
                    );
                } else if let Some(PendingStep::DiscardEnergyForDamage {
                    remaining,
                    source,
                    discarded: d,
                    ..
                }) = self.pending.top_mut()
                {
                    *remaining = next_remaining;
                    *d = discarded;
                    if fixed_source.is_none() {
                        *source = None;
                    }
                }
                Ok(())
            }
            (
                PendingStep::SearchDeck {
                    player,
                    shuffle_after,
                    dest,
                    ..
                },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                if matches!(dest, SearchDest::HandDistinctEnergy) {
                    let n = self.step_ctx.top_deck_selected.as_slice().len();
                    let mut picked = [0u8; 16];
                    picked[..n].copy_from_slice(self.step_ctx.top_deck_selected.as_slice());
                    for &c in &picked[..n] {
                        self.players[player as usize].hand.push(c);
                    }
                    self.step_ctx.top_deck_selected.clear();
                }
                if matches!(dest, SearchDest::TopDeck) {
                    // Fail-to-find after selecting some top-deck targets: put
                    // every already-selected card back before shuffling.
                    let mut picked = [0u8; 16];
                    let n = self.step_ctx.top_deck_selected.as_slice().len();
                    picked[..n].copy_from_slice(self.step_ctx.top_deck_selected.as_slice());
                    for &c in &picked[..n] {
                        self.players[player as usize].deck.push(c);
                    }
                    self.step_ctx.top_deck_selected.clear();
                }
                if shuffle_after {
                    self.shuffle_player_deck(player);
                }
                Ok(())
            }
            (
                PendingStep::SearchDeck {
                    player,
                    remaining,
                    dest,
                    shuffle_after,
                    ..
                },
                Action::SelectDeck(d_idx),
            ) => {
                let card = self.players[player as usize]
                    .deck
                    .remove_at(d_idx as usize)
                    .ok_or("bad deck idx")?;
                self.players[player as usize]
                    .knowledge
                    .on_deck_remove_card(card);
                let mut done = remaining <= 1;
                match dest {
                    SearchDest::Hand => {
                        self.players[player as usize].hand.push(card);
                    }
                    SearchDest::Bench => {
                        let b_idx = self.players[player as usize]
                            .first_empty_bench()
                            .ok_or("bench full")?;
                        let slot = &mut self.players[player as usize].bench[b_idx];
                        slot.pokemon_stack.push(card);
                        slot.played_turn = self.turn;
                        self.notify_bench_placed(player, SlotRef::Bench(b_idx as u8), self.cards[card as usize].def_id);
                        if self.players[player as usize].first_empty_bench().is_none() {
                            done = true;
                        }
                    }
                    SearchDest::TopDeck => {
                        self.step_ctx.top_deck_selected.push(card);
                    }
                    SearchDest::HandDistinctEnergy => {
                        self.step_ctx.top_deck_selected.push(card);
                        if done || self.step_ctx.top_deck_selected.len() >= EnergyType::COUNT {
                            self.pending.pop();
                            let n = self.step_ctx.top_deck_selected.as_slice().len();
                            let mut picked = [0u8; 16];
                            picked[..n].copy_from_slice(self.step_ctx.top_deck_selected.as_slice());
                            for &c in &picked[..n] {
                                self.players[player as usize].hand.push(c);
                            }
                            self.step_ctx.top_deck_selected.clear();
                            return Ok(());
                        }
                    }
                    SearchDest::AttachToOwnPokemon { slot_filter } => {
                        if done {
                            self.pending.pop();
                            if shuffle_after {
                                self.pending.push(PendingStep::ShuffleDeck { player });
                            }
                        } else if let Some(PendingStep::SearchDeck { remaining: r, .. }) =
                            self.pending.top_mut()
                        {
                            *r -= 1;
                        }
                        self.step_ctx.in_flight = Some(card);
                        self.pending.push(PendingStep::ChooseOwnSlot {
                            player,
                            filter: slot_filter,
                            purpose: SlotPurpose::AttachFromStepCtx {
                                damage_counters_after: 0,
                            },
                        });
                        return Ok(());
                    }
                    SearchDest::Discard => {
                        self.players[player as usize].discard.push(card);
                    }
                    SearchDest::EvolveOnto { slot } => {
                        let evo_def_id = self.cards[card as usize].def_id;
                        let cur_turn = self.turn;
                        let was_confused = get_slot(self, player, slot)
                            .conditions
                            .has(SC::CONFUSED);
                        let keep_confused = was_confused
                            && matches!(
                                self.stadium,
                                Some((_, st)) if self.cards[st as usize].def_id == 2585
                            );
                        {
                            let s = get_slot_mut(self, player, slot);
                            s.pokemon_stack.push(card);
                            s.played_turn = cur_turn;
                            s.clear_on_leave_active_or_evolve();
                        }
                        if keep_confused {
                            get_slot_mut(self, player, slot)
                                .conditions
                                .apply(SC::CONFUSED);
                        }
                        self.pending.push(PendingStep::RunCheckState);
                        self.trigger_on_evolve(player, slot, evo_def_id);
                    }
                    SearchDest::AttachToSlot { slot } => {
                        get_slot_mut(self, player, slot).energies.push(card);
                    }
                    SearchDest::AttachToSlotPoisonSelf { slot } => {
                        get_slot_mut(self, player, slot).energies.push(card);
                        let active = &mut self.players[player as usize].active;
                        if !active.is_empty() {
                            active.conditions.apply(SC::POISONED);
                        }
                    }
                }
                if done {
                    self.pending.pop();
                    if matches!(dest, SearchDest::TopDeck) {
                        // Search -> shuffle -> put the chosen cards on top in
                        // selection order (last selected ends up on top).
                        self.shuffle_player_deck(player);
                        let mut picked = [0u8; 16];
                        let n = self.step_ctx.top_deck_selected.as_slice().len();
                        picked[..n].copy_from_slice(self.step_ctx.top_deck_selected.as_slice());
                        for &c in &picked[..n] {
                            self.players[player as usize].deck.push(c);
                        }
                        self.step_ctx.top_deck_selected.clear();
                    } else if shuffle_after {
                        self.shuffle_player_deck(player);
                    }
                } else if let Some(PendingStep::SearchDeck { remaining: r, .. }) =
                    self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (
                PendingStep::SearchDiscard {
                    player,
                    shuffle_after,
                    ..
                },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                if shuffle_after {
                    self.shuffle_player_deck(player);
                }
                Ok(())
            }
            (
                PendingStep::SearchDiscard {
                    player,
                    remaining,
                    dest,
                    shuffle_after,
                    ..
                },
                Action::SelectDiscard(d_idx),
            ) => {
                let card = self.players[player as usize]
                    .discard
                    .remove_at(d_idx as usize)
                    .ok_or("bad discard idx")?;
                let done = remaining <= 1;
                match dest {
                    DiscardDest::Hand => {
                        self.players[player as usize].hand.push(card);
                    }
                    DiscardDest::ShuffleIntoDeck => {
                        self.players[player as usize].deck.push(card);
                    }
                    DiscardDest::AttachToOwnPokemon {
                        slot_filter,
                        damage_counters_after,
                    } => {
                        if done {
                            self.pending.pop();
                            if shuffle_after {
                                self.pending.push(PendingStep::ShuffleDeck { player });
                            }
                        } else if let Some(PendingStep::SearchDiscard { remaining: r, .. }) =
                            self.pending.top_mut()
                        {
                            *r -= 1;
                        }
                        self.step_ctx.in_flight = Some(card);
                        self.pending.push(PendingStep::ChooseOwnSlot {
                            player,
                            filter: slot_filter,
                            purpose: SlotPurpose::AttachFromStepCtx {
                                damage_counters_after,
                            },
                        });
                        return Ok(());
                    }
                    DiscardDest::AttachToFixedSlot { slot } => {
                        get_slot_mut(self, player, slot).energies.push(card);
                    }
                }
                if done {
                    self.pending.pop();
                    if shuffle_after {
                        self.shuffle_player_deck(player);
                    }
                } else if let Some(PendingStep::SearchDiscard { remaining: r, .. }) =
                    self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (PendingStep::LookTopDeckPick { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (PendingStep::LookTopDeckPick { player, count }, Action::SelectDeck(d_idx)) => {
                self.pending.pop();
                let len = self.players[player as usize].deck.len();
                let start = len.saturating_sub(count as usize);
                let picked = self.players[player as usize]
                    .deck
                    .remove_at(d_idx as usize)
                    .ok_or("bad deck idx")?;
                self.players[player as usize].hand.push(picked);
                // Move remaining looked-at cards to bottom of deck (index 0)
                let new_len = self.players[player as usize].deck.len();
                let rem_count = new_len.saturating_sub(start);
                if rem_count > 0 {
                    let mut bottom_cards = [0u8; 8];
                    let mut k = 0usize;
                    for _ in 0..rem_count.min(8) {
                        if let Some(c) = self.players[player as usize].deck.pop() {
                            bottom_cards[k] = c;
                            k += 1;
                        }
                    }
                    self.push_to_deck_bottom(player, &bottom_cards[..k]);
                }
                Ok(())
            }
            (
                PendingStep::SearchTopDeck {
                    player,
                    look_count,
                    shuffle_remainder,
                    discard_remainder,
                    then_filter,
                    dest,
                    ..
                },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                if matches!(dest, SearchDest::HandDistinctEnergy) {
                    let n = self.step_ctx.top_deck_selected.as_slice().len();
                    let mut picked = [0u8; 16];
                    picked[..n].copy_from_slice(self.step_ctx.top_deck_selected.as_slice());
                    for &c in &picked[..n] {
                        self.players[player as usize].hand.push(c);
                    }
                    self.step_ctx.top_deck_selected.clear();
                }
                if matches!(dest, SearchDest::TopDeck) {
                    let mut picked = [0u8; 16];
                    let n = self.step_ctx.top_deck_selected.as_slice().len();
                    picked[..n].copy_from_slice(self.step_ctx.top_deck_selected.as_slice());
                    for &c in &picked[..n] {
                        self.players[player as usize].deck.push(c);
                    }
                    self.step_ctx.top_deck_selected.clear();
                }
                if let Some(next_filter) = then_filter {
                    // Keep looking at the same window with a different filter.
                    self.pending.push(PendingStep::SearchTopDeck {
                        player,
                        look_count,
                        filter: next_filter,
                        remaining: 1,
                        dest: SearchDest::Hand,
                        shuffle_remainder: true,
                        discard_remainder: false,
                        then_filter: None,
                    });
                } else if shuffle_remainder {
                    self.shuffle_player_deck(player);
                } else if discard_remainder {
                    for _ in 0..(look_count as usize).min(10) {
                        if let Some(c) = self.players[player as usize].deck.pop() {
                            self.players[player as usize].discard.push(c);
                        }
                    }
                } else if look_count > 0 {
                    let mut bottom_cards = [0u8; 10];
                    let mut k = 0usize;
                    for _ in 0..(look_count as usize).min(10) {
                        if let Some(c) = self.players[player as usize].deck.pop() {
                            bottom_cards[k] = c;
                            k += 1;
                        }
                    }
                    self.push_to_deck_bottom(player, &bottom_cards[..k]);
                }
                Ok(())
            }
            (
                PendingStep::SearchTopDeck {
                    player,
                    look_count,
                    remaining,
                    dest,
                    shuffle_remainder,
                    discard_remainder,
                    then_filter,
                    ..
                },
                Action::SelectDeck(d_idx),
            ) => {
                let card = self.players[player as usize]
                    .deck
                    .remove_at(d_idx as usize)
                    .ok_or("bad deck idx")?;
                let next_look = look_count.saturating_sub(1);
                let mut done = remaining <= 1 || next_look == 0;
                match dest {
                    SearchDest::Hand => {
                        self.players[player as usize].hand.push(card);
                    }
                    SearchDest::Bench => {
                        let b_idx = self.players[player as usize]
                            .first_empty_bench()
                            .ok_or("bench full")?;
                        let slot = &mut self.players[player as usize].bench[b_idx];
                        slot.pokemon_stack.push(card);
                        slot.played_turn = self.turn;
                        self.notify_bench_placed(player, SlotRef::Bench(b_idx as u8), self.cards[card as usize].def_id);
                        if self.players[player as usize].first_empty_bench().is_none() {
                            done = true;
                        }
                    }
                    SearchDest::TopDeck => {
                        self.step_ctx.top_deck_selected.push(card);
                    }
                    SearchDest::HandDistinctEnergy => {
                        self.step_ctx.top_deck_selected.push(card);
                        if done || self.step_ctx.top_deck_selected.len() >= EnergyType::COUNT {
                            self.pending.pop();
                            let n = self.step_ctx.top_deck_selected.as_slice().len();
                            let mut picked = [0u8; 16];
                            picked[..n].copy_from_slice(self.step_ctx.top_deck_selected.as_slice());
                            for &c in &picked[..n] {
                                self.players[player as usize].hand.push(c);
                            }
                            self.step_ctx.top_deck_selected.clear();
                            return Ok(());
                        }
                    }
                    SearchDest::EvolveOnto { .. } => {}
                    SearchDest::AttachToSlot { slot } => {
                        get_slot_mut(self, player, slot).energies.push(card);
                    }
                    SearchDest::AttachToSlotPoisonSelf { slot } => {
                        get_slot_mut(self, player, slot).energies.push(card);
                        let active = &mut self.players[player as usize].active;
                        if !active.is_empty() {
                            active.conditions.apply(SC::POISONED);
                        }
                    }
                    SearchDest::Discard => {
                        self.players[player as usize].discard.push(card);
                    }
                    SearchDest::AttachToOwnPokemon { slot_filter } => {
                        if done {
                            self.pending.pop();
                            if shuffle_remainder {
                                self.pending.push(PendingStep::ShuffleDeck { player });
                            }
                        } else if let Some(PendingStep::SearchTopDeck {
                            look_count: lc,
                            remaining: r,
                            ..
                        }) = self.pending.top_mut()
                        {
                            *lc = next_look;
                            *r -= 1;
                        }
                        self.step_ctx.in_flight = Some(card);
                        self.pending.push(PendingStep::ChooseOwnSlot {
                            player,
                            filter: slot_filter,
                            purpose: SlotPurpose::AttachFromStepCtx {
                                damage_counters_after: 0,
                            },
                        });
                        return Ok(());
                    }
                }
                if done {
                    self.pending.pop();
                    if matches!(dest, SearchDest::TopDeck) {
                        self.shuffle_player_deck(player);
                        let mut picked = [0u8; 16];
                        let n = self.step_ctx.top_deck_selected.as_slice().len();
                        picked[..n].copy_from_slice(self.step_ctx.top_deck_selected.as_slice());
                        for &c in &picked[..n] {
                            self.players[player as usize].deck.push(c);
                        }
                        self.step_ctx.top_deck_selected.clear();
                    } else if let Some(next_filter) = then_filter {
                        // Keep looking at the same window with a different filter.
                        self.pending.push(PendingStep::SearchTopDeck {
                            player,
                            look_count: next_look,
                            filter: next_filter,
                            remaining: 1,
                            dest: SearchDest::Hand,
                            shuffle_remainder: true,
                            discard_remainder: false,
                            then_filter: None,
                        });
                    } else if shuffle_remainder {
                        self.shuffle_player_deck(player);
                    } else if discard_remainder {
                        for _ in 0..(next_look as usize).min(10) {
                            if let Some(c) = self.players[player as usize].deck.pop() {
                                self.players[player as usize].discard.push(c);
                            }
                        }
                    } else if next_look > 0 {
                        let mut bottom_cards = [0u8; 10];
                        let mut k = 0usize;
                        for _ in 0..(next_look as usize).min(10) {
                            if let Some(c) = self.players[player as usize].deck.pop() {
                                bottom_cards[k] = c;
                                k += 1;
                            }
                        }
                        self.push_to_deck_bottom(player, &bottom_cards[..k]);
                    }
                } else if let Some(PendingStep::SearchTopDeck {
                    look_count: lc,
                    remaining: r,
                    ..
                }) = self.pending.top_mut()
                {
                    *lc = next_look;
                    *r -= 1;
                }
                Ok(())
            }
            (
                PendingStep::OpponentTopToBench { owner, .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                self.shuffle_player_deck(owner);
                Ok(())
            }
            (
                PendingStep::OpponentTopToBench {
                    owner,
                    look_count,
                    remaining,
                    filter,
                    ..
                },
                Action::SelectDeck(d_idx),
            ) => {
                let len = self.players[owner as usize].deck.len();
                let start = len.saturating_sub(look_count as usize);
                if (d_idx as usize) < start || (d_idx as usize) >= len {
                    return Err("bad deck idx");
                }
                let card = self.players[owner as usize]
                    .deck
                    .get(d_idx as usize)
                    .ok_or("bad deck idx")?;
                if !matches_card_filter(self.cards[card as usize].def_id, filter) {
                    return Err("card does not match filter");
                }
                let Some(b_idx) = self.players[owner as usize].first_empty_bench() else {
                    return Err("bench full");
                };
                let card = self.players[owner as usize]
                    .deck
                    .remove_at(d_idx as usize)
                    .ok_or("bad deck idx")?;
                {
                    let slot = &mut self.players[owner as usize].bench[b_idx];
                    slot.pokemon_stack.push(card);
                    slot.played_turn = self.turn;
                }
                self.notify_bench_placed(
                    owner,
                    SlotRef::Bench(b_idx as u8),
                    self.cards[card as usize].def_id,
                );
                let next_look = look_count.saturating_sub(1);
                let next_remaining = remaining.saturating_sub(1);
                let done = next_remaining == 0
                    || next_look == 0
                    || self.players[owner as usize].first_empty_bench().is_none();
                if done {
                    self.pending.pop();
                    self.shuffle_player_deck(owner);
                } else if let Some(PendingStep::OpponentTopToBench {
                    look_count,
                    remaining,
                    ..
                }) = self.pending.top_mut()
                {
                    *look_count = next_look;
                    *remaining = next_remaining;
                }
                Ok(())
            }
            (
                PendingStep::ShuffleBenchToDeck { target_player, .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                self.shuffle_player_deck(target_player);
                Ok(())
            }
            (
                PendingStep::ShuffleBenchToDeck {
                    target_player,
                    remaining,
                    chosen,
                    ..
                },
                Action::SelectBench(b_idx),
            ) => {
                let sref = SlotRef::Bench(b_idx);
                if get_slot(self, target_player, sref).is_empty() {
                    return Err("empty bench slot");
                }
                let mut taken = *get_slot(self, target_player, sref);
                get_slot_mut(self, target_player, sref).reset_empty();
                {
                    let pl = &mut self.players[target_player as usize];
                    while let Some(c) = taken.tools.pop() {
                        pl.deck.push(c);
                    }
                    while let Some(c) = taken.energies.pop() {
                        pl.deck.push(c);
                    }
                    while let Some(c) = taken.pokemon_stack.pop() {
                        pl.deck.push(c);
                    }
                }
                let next_remaining = remaining.saturating_sub(1);
                let next_chosen = chosen.saturating_add(1);
                let any_bench = (0..MAX_BENCH)
                    .any(|i| !self.players[target_player as usize].bench[i].is_empty());
                if next_remaining == 0 || !any_bench {
                    self.pending.pop();
                    self.shuffle_player_deck(target_player);
                } else if let Some(PendingStep::ShuffleBenchToDeck {
                    remaining,
                    chosen,
                    ..
                }) = self.pending.top_mut()
                {
                    *remaining = next_remaining;
                    *chosen = next_chosen;
                }
                Ok(())
            }
            (PendingStep::GustSwitch { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::GustSwitchFiltered { .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::GustSwitchFiltered {
                    target_player,
                    slot_filter,
                    confuse,
                    ..
                },
                Action::SelectBench(b_idx),
            ) => {
                let sref = SlotRef::Bench(b_idx);
                if !matches_slot_filter(self, target_player, sref, slot_filter) {
                    return Err("bench slot does not match filter");
                }
                self.pending.pop();
                {
                    let pl = &mut self.players[target_player as usize];
                    let mut old_active = pl.active;
                    old_active.clear_on_leave_active_or_evolve();
                    let new_active = pl.bench[b_idx as usize];
                    pl.active = new_active;
                    pl.bench[b_idx as usize] = old_active;
                    if confuse && !pl.active.is_empty() {
                        pl.active.conditions.apply(SC::CONFUSED);
                    }
                }
                if let Some(hooks) = script_hooks() {
                    (hooks.on_switch)(
                        self,
                        target_player,
                        sref,
                        SlotRef::Active,
                    );
                }
                self.pending.push(PendingStep::RunCheckState);
                Ok(())
            }
            (PendingStep::GustSwitch { target_player, .. }, Action::SelectBench(b_idx)) => {
                self.pending.pop();
                let pl = &mut self.players[target_player as usize];
                let mut old_active = pl.active;
                old_active.clear_on_leave_active_or_evolve();
                let new_active = pl.bench[b_idx as usize];
                pl.active = new_active;
                pl.bench[b_idx as usize] = old_active;
                if let Some(hooks) = script_hooks() {
                    (hooks.on_switch)(
                        self,
                        target_player,
                        SlotRef::Bench(b_idx as u8),
                        SlotRef::Active,
                    );
                }
                self.pending.push(PendingStep::RunCheckState);
                Ok(())
            }
            (PendingStep::ChooseOwnSlot { player, .. }, Action::EndOrDone) => {
                self.pending.pop();
                if let Some(c) = self.step_ctx.in_flight.take() {
                    self.players[player as usize].discard.push(c);
                }
                Ok(())
            }
            (
                PendingStep::ChooseOwnSlot {
                    player, purpose, ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                self.pending.pop();
                match purpose {
                    SlotPurpose::AttachFromStepCtx {
                        damage_counters_after,
                    } => {
                        if let Some(card) = self.step_ctx.in_flight.take() {
                            let slot = get_slot_mut(self, player, sref);
                            slot.energies.push(card);
                            if damage_counters_after > 0 {
                                slot.damage = slot
                                    .damage
                                    .saturating_add((damage_counters_after as u16) * 10);
                                self.pending.push(PendingStep::RunCheckState);
                            }
                        }
                    }
                    SlotPurpose::RareCandySelectBasic => {
                        self.pending.push(PendingStep::RareCandyChooseStage2 {
                            player,
                            target_slot: sref,
                        });
                    }
                    SlotPurpose::MoveDamageSource => {
                        self.step_ctx.aux_slot = Some(sref);
                        let rem = self.step_ctx.last_count.max(1);
                        self.pending.push(PendingStep::MoveDamageTarget {
                            player,
                            remaining: rem,
                        });
                    }
                    SlotPurpose::Heal { amount } => {
                        heal_slot(self, player, sref, amount);
                    }
                    SlotPurpose::HealThenDiscardEnergy { amount } => {
                        if heal_slot(self, player, sref, amount) > 0
                            && !get_slot(self, player, sref).energies.is_empty()
                        {
                            self.pending.push(PendingStep::ChooseAttachedCard {
                                chooser: player,
                                target_player: player,
                                slot: sref,
                                include_tools: false,
                                include_basic_energy: true,
                                include_special_energy: true,
                                energy_type: None,
                                allow_done: false,
                                dest: AttachedCardDest::Discard,
                            });
                        }
                    }
                    SlotPurpose::ReturnToHand {
                        discard_attachments,
                    } => {
                        let blocked = script_hooks()
                            .map(|h| {
                                (h.query_cannot_return_pokemon_to_hand)(self, player, sref)
                            })
                            .unwrap_or(false);
                        if !blocked {
                            let mut taken = *get_slot(self, player, sref);
                            get_slot_mut(self, player, sref).reset_empty();
                            let pl = &mut self.players[player as usize];
                            while let Some(c) = taken.tools.pop() {
                                if discard_attachments {
                                    pl.discard.push(c);
                                } else if !pl.hand.push(c) {
                                    pl.discard.push(c);
                                }
                            }
                            while let Some(c) = taken.energies.pop() {
                                if discard_attachments {
                                    pl.discard.push(c);
                                } else if !pl.hand.push(c) {
                                    pl.discard.push(c);
                                }
                            }
                            while let Some(c) = taken.pokemon_stack.pop() {
                                if !pl.hand.push(c) {
                                    pl.discard.push(c);
                                }
                            }
                            if sref == SlotRef::Active {
                                self.pending.push(PendingStep::RunCheckState);
                            }
                        }
                    }
                    SlotPurpose::SwitchSelfThenMoveEnergy { move_all } => {
                        if let SlotRef::Bench(b) = sref {
                            let pl = &mut self.players[player as usize];
                            let mut old = pl.active;
                            old.clear_on_leave_active_or_evolve();
                            let new_active = pl.bench[b as usize];
                            pl.active = new_active;
                            pl.bench[b as usize] = old;
                            if let Some(hooks) = script_hooks() {
                                (hooks.on_switch)(
                                    self,
                                    player,
                                    SlotRef::Bench(b),
                                    SlotRef::Active,
                                );
                            }
                            self.pending.push(PendingStep::RunCheckState);
                            let energy_count =
                                get_slot(self, player, SlotRef::Bench(b)).energies.len() as u8;
                            if energy_count > 0 {
                                let remaining = if move_all { energy_count } else { 1 };
                                self.pending.push(PendingStep::MoveEnergyChoice {
                                    player,
                                    source: Some(SlotRef::Bench(b)),
                                    destination: Some(SlotRef::Active),
                                    remaining,
                                    allow_done: move_all,
                                    include_basic_energy: true,
                                    include_special_energy: true,
                                    energy_type: None,
                                });
                            }
                        }
                    }
                    SlotPurpose::SwitchSelfThenEvolve => {
                        if let SlotRef::Bench(b) = sref {
                            {
                                let pl = &mut self.players[player as usize];
                                let mut old = pl.active;
                                old.clear_on_leave_active_or_evolve();
                                let new_active = pl.bench[b as usize];
                                pl.active = new_active;
                                pl.bench[b as usize] = old;
                            }
                            if let Some(hooks) = script_hooks() {
                                (hooks.on_switch)(
                                    self,
                                    player,
                                    SlotRef::Bench(b),
                                    SlotRef::Active,
                                );
                            }
                            self.pending.push(PendingStep::RunCheckState);
                            if let Some(top) =
                                get_slot(self, player, SlotRef::Bench(b)).top_card()
                            {
                                let name_id = card_def(self.cards[top as usize].def_id).name_id;
                                self.pending.push(PendingStep::SearchDeck {
                                    player,
                                    filter: CardFilter::EvolvesFrom(name_id),
                                    remaining: 1,
                                    dest: SearchDest::EvolveOnto {
                                        slot: SlotRef::Bench(b),
                                    },
                                    allow_fail_to_find: true,
                                    shuffle_after: true,
                                });
                            }
                        }
                    }
                    SlotPurpose::SwitchSelf => {
                        if let SlotRef::Bench(b) = sref {
                            {
                                let pl = &mut self.players[player as usize];
                                let mut old = pl.active;
                                old.clear_on_leave_active_or_evolve();
                                let new_active = pl.bench[b as usize];
                                pl.active = new_active;
                                pl.bench[b as usize] = old;
                            }
                            if let Some(hooks) = script_hooks() {
                                (hooks.on_switch)(
                                    self,
                                    player,
                                    SlotRef::Bench(b),
                                    SlotRef::Active,
                                );
                            }
                            self.pending.push(PendingStep::RunCheckState);
                        }
                    }
                    SlotPurpose::DamageOwnBench { amount } => {
                        let slot = get_slot_mut(self, player, sref);
                        if !slot.is_empty() {
                            slot.damage = slot.damage.saturating_add(amount);
                        }
                    }
                    SlotPurpose::AttachDiscardEnergyToSlot {
                        filter,
                        remaining,
                    } => {
                        let has = self.players[player as usize]
                            .discard
                            .as_slice()
                            .iter()
                            .any(|&c| {
                                matches_card_filter(self.cards[c as usize].def_id, filter)
                            });
                        if has {
                            self.pending.push(PendingStep::SearchDiscard {
                                player,
                                filter,
                                remaining,
                                dest: DiscardDest::AttachToFixedSlot { slot: sref },
                                allow_done: true,
                                shuffle_after: false,
                            });
                        }
                    }
                }
                Ok(())
            }
            (PendingStep::RareCandyChooseStage2 { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::RareCandyChooseStage2 {
                    player,
                    target_slot,
                },
                Action::SelectHand(h_idx),
            ) => {
                self.pending.pop();
                let card = self.players[player as usize]
                    .hand
                    .remove_at(h_idx as usize)
                    .ok_or("bad hand idx")?;
                let evo_def_id = self.cards[card as usize].def_id;
                let cur_turn = self.turn;
                let keep_confused = get_slot(self, player, target_slot)
                    .conditions
                    .has(SC::CONFUSED)
                    && matches!(
                        self.stadium,
                        Some((_, st)) if self.cards[st as usize].def_id == 2585
                    );
                {
                    let slot = get_slot_mut(self, player, target_slot);
                    slot.pokemon_stack.push(card);
                    slot.played_turn = cur_turn;
                    slot.clear_on_leave_active_or_evolve();
                }
                if keep_confused {
                    get_slot_mut(self, player, target_slot)
                        .conditions
                        .apply(SC::CONFUSED);
                }
                self.pending.push(PendingStep::RunCheckState);
                self.trigger_on_evolve(player, target_slot, evo_def_id);
                Ok(())
            }
            (PendingStep::PlaceDamageCounters { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::PlaceDamageCounters {
                    target_player,
                    remaining,
                    ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                let slot = get_slot_mut(self, target_player, sref);
                slot.damage = slot.damage.saturating_add(10);
                if remaining <= 1 {
                    self.pending.pop();
                } else if let Some(PendingStep::PlaceDamageCounters { remaining: r, .. }) =
                    self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (PendingStep::MoveDamageTarget { .. }, Action::EndOrDone) => {
                self.pending.pop();
                self.step_ctx.aux_slot = None;
                self.pending.push(PendingStep::RunCheckState);
                Ok(())
            }
            (PendingStep::MoveDamageTarget { player, remaining }, Action::SelectSlot(s_idx)) => {
                let opp = opponent(player);
                let dst = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                let src = self.step_ctx.aux_slot.ok_or("missing aux_slot")?;
                let src_slot = get_slot_mut(self, player, src);
                src_slot.damage = src_slot.damage.saturating_sub(10);
                let src_rem_dmg = src_slot.damage;
                let dst_slot = get_slot_mut(self, opp, dst);
                dst_slot.damage = dst_slot.damage.saturating_add(10);
                if remaining <= 1 || src_rem_dmg < 10 {
                    self.pending.pop();
                    self.step_ctx.aux_slot = None;
                    self.pending.push(PendingStep::RunCheckState);
                } else if let Some(PendingStep::MoveDamageTarget { remaining: r, .. }) =
                    self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (PendingStep::DiscardBasicEnergyFromPlay { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::DiscardBasicEnergyFromPlay { player, remaining },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                let mut found_idx = None;
                {
                    let slot = get_slot(self, player, sref);
                    for (i, &e) in slot.energies.as_slice().iter().enumerate() {
                        if card_def(self.cards[e as usize].def_id)
                            .flags
                            .contains(CardFlags::IS_BASIC_ENERGY)
                        {
                            found_idx = Some(i);
                            break;
                        }
                    }
                }
                let e_idx = found_idx.ok_or("no basic energy on slot")?;
                let card = get_slot_mut(self, player, sref)
                    .energies
                    .remove_at(e_idx)
                    .unwrap();
                self.players[player as usize].discard.push(card);
                self.step_ctx.last_count = self.step_ctx.last_count.saturating_add(1);
                if remaining <= 1 {
                    self.pending.pop();
                } else if let Some(PendingStep::DiscardBasicEnergyFromPlay {
                    remaining: r, ..
                }) = self.pending.top_mut()
                {
                    *r -= 1;
                }
                Ok(())
            }
            (PendingStep::SnipeChooseTarget { .. }, Action::EndOrDone) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::SnipeChooseTarget {
                    attacker,
                    target_player,
                    damage,
                    bench_only,
                    per_damage_counter,
                    target_filter,
                },
                Action::SelectSlot(s_idx),
            ) => {
                self.pending.pop();
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                if bench_only && sref == SlotRef::Active {
                    return Err("snipe target must be on the Bench");
                }
                if let Some(f) = target_filter {
                    let ok = get_slot(self, target_player, sref)
                        .top_card()
                        .map_or(false, |c| {
                            matches_card_filter(self.cards[c as usize].def_id, f)
                        });
                    if !ok {
                        return Err("snipe target does not match filter");
                    }
                }
                let damage = damage.saturating_add(
                    (get_slot(self, target_player, sref).damage / 10)
                        .saturating_mul(per_damage_counter),
                );
                if let Some(final_dmg) =
                    resolve_put_damage_hooks(self, attacker, target_player, sref, damage, true)
                {
                    let slot = get_slot_mut(self, target_player, sref);
                    slot.damage = slot.damage.saturating_add(final_dmg);
                }
                Ok(())
            }
            (
                PendingStep::PutCountersUntilRemainingHp { .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::PutCountersUntilRemainingHp {
                    target_player,
                    remaining_hp,
                    ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                if get_slot(self, target_player, sref).is_empty() {
                    return Err("empty target slot");
                }
                let hp = query_max_hp(self, target_player, sref);
                let want = hp.saturating_sub(remaining_hp);
                let cur = get_slot(self, target_player, sref).damage;
                if want > cur {
                    get_slot_mut(self, target_player, sref).damage = want;
                }
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::KnockOutExactCounters { .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::KnockOutExactCounters {
                    target_player,
                    required_damage,
                    ..
                },
                Action::SelectSlot(s_idx),
            ) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                let slot = get_slot(self, target_player, sref);
                if slot.is_empty() || slot.damage != required_damage {
                    return Err("target does not have the required damage counters");
                }
                let new_damage = slot.damage.saturating_add(999);
                get_slot_mut(self, target_player, sref).damage = new_damage;
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::MultiTargetDamage { .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::MultiTargetDamage {
                    attacker,
                    target_player,
                    remaining,
                    damage,
                    bench_only,
                    target_filter,
                    require_damage,
                    ignore_effects,
                    chosen_mask,
                },
                Action::SelectSlot(s_idx),
            ) => {
                let s = s_idx as usize;
                let sref = SlotRef::from_index(s).ok_or("bad slot")?;
                if bench_only && sref == SlotRef::Active {
                    return Err("target must be on the Bench");
                }
                if chosen_mask & (1u16 << s) != 0 {
                    return Err("target already chosen");
                }
                let slot = get_slot(self, target_player, sref);
                if slot.is_empty() {
                    return Err("empty target slot");
                }
                if require_damage && slot.damage == 0 {
                    return Err("target has no damage counters");
                }
                if let Some(f) = target_filter {
                    let ok = slot.top_card().map_or(false, |c| {
                        matches_card_filter(self.cards[c as usize].def_id, f)
                    });
                    if !ok {
                        return Err("target does not match filter");
                    }
                }
                if ignore_effects {
                    let cur = get_slot(self, target_player, sref).damage;
                    get_slot_mut(self, target_player, sref).damage =
                        cur.saturating_add(damage);
                } else if let Some(final_dmg) =
                    resolve_put_damage_hooks(self, attacker, target_player, sref, damage, true)
                {
                    let cur = get_slot(self, target_player, sref).damage;
                    get_slot_mut(self, target_player, sref).damage =
                        cur.saturating_add(final_dmg);
                }
                let next_remaining = remaining.saturating_sub(1);
                let next_mask = chosen_mask | (1u16 << s);
                let mut any_more = false;
                if next_remaining > 0 {
                    let start = if bench_only { 1 } else { 0 };
                    for i in start..MAX_SLOTS {
                        if next_mask & (1u16 << i) != 0 {
                            continue;
                        }
                        let sl = get_slot(
                            self,
                            target_player,
                            SlotRef::from_index(i).unwrap(),
                        );
                        if sl.is_empty() {
                            continue;
                        }
                        if require_damage && sl.damage == 0 {
                            continue;
                        }
                        let matches = target_filter.map_or(true, |f| {
                            sl.top_card().map_or(false, |c| {
                                matches_card_filter(self.cards[c as usize].def_id, f)
                            })
                        });
                        if matches {
                            any_more = true;
                            break;
                        }
                    }
                }
                if next_remaining == 0 || !any_more {
                    self.pending.pop();
                } else if let Some(PendingStep::MultiTargetDamage {
                    remaining,
                    chosen_mask,
                    ..
                }) = self.pending.top_mut()
                {
                    *remaining = next_remaining;
                    *chosen_mask = next_mask;
                }
                Ok(())
            }
            (
                PendingStep::ChooseAttachedEnergyToHand { .. },
                Action::EndOrDone,
            ) => {
                self.pending.pop();
                Ok(())
            }
            (
                PendingStep::ChooseAttachedEnergyToHand {
                    target_player,
                    slot,
                    remaining,
                    ..
                },
                Action::SelectActiveEnergy(e_idx),
            ) => {
                let card = get_slot_mut(self, target_player, slot)
                    .energies
                    .remove_at(e_idx as usize)
                    .ok_or("bad energy idx")?;
                {
                    let pl = &mut self.players[target_player as usize];
                    if !pl.hand.push(card) {
                        pl.discard.push(card);
                    }
                }
                let next_remaining = remaining.saturating_sub(1);
                let more = next_remaining > 0
                    && !get_slot(self, target_player, slot).energies.is_empty();
                if next_remaining == 0 || !more {
                    self.pending.pop();
                } else if let Some(PendingStep::ChooseAttachedEnergyToHand {
                    remaining,
                    ..
                }) = self.pending.top_mut()
                {
                    *remaining = next_remaining;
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
                let was_face_up = self.players[player as usize].prizes[p_idx as usize].face_up;
                let card = self.players[player as usize].prizes[p_idx as usize]
                    .card
                    .take()
                    .ok_or("empty prize slot")?;
                let def_id = self.cards[card as usize].def_id;
                self.players[player as usize].prizes[p_idx as usize].face_up = false;
                self.players[player as usize].hand.push(card);
                if !was_face_up {
                    self.players[player as usize]
                        .knowledge
                        .on_prize_taken(def_id);
                }
                self.emit_event(
                    player,
                    EventKind::PrizeTaken,
                    if was_face_up { def_id } else { 0 },
                    self.players[player as usize].prizes_left() as u16,
                    p_idx,
                    if was_face_up {
                        EventVisibility::Public
                    } else {
                        EventVisibility::PlayerOnly(player)
                    },
                );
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
                self.players[player as usize].active.reset_empty();
                let promoted = self.players[player as usize].bench[b_idx as usize];
                self.players[player as usize].bench[b_idx as usize].reset_empty();
                self.players[player as usize].active = promoted;
                self.players[player as usize].active.moved_to_active_turn = self.turn;
                Ok(())
            }
            _ => Err("action does not match pending step"),
        }
    }

    fn start_turn_one(&mut self) {
        self.turn = 1;
        self.active_player = self.first_player;
        self.players[self.first_player as usize].once_per_turn_flags = 0;
        if let Some(c) = self.pop_deck_card(self.first_player) {
            self.players[self.first_player as usize].hand.push(c);
            self.phase = GamePhase::PlayerTurn;
            self.emit_event(
                self.first_player,
                EventKind::TurnStarted,
                0,
                self.turn,
                0xFF,
                EventVisibility::Public,
            );
        } else {
            self.phase = GamePhase::Finished;
            self.winner = Some(GameOutcome::Winner(opponent(self.first_player)));
            self.pending.clear();
        }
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
                        let def_id = self.cards[card as usize].def_id;
                        let slot = &mut self.players[p as usize].bench[b_idx];
                        slot.pokemon_stack.push(card);
                        slot.played_turn = self.turn;
                        self.trigger_on_bench(p, SlotRef::Bench(b_idx as u8), def_id);
                        self.notify_bench_placed(p, SlotRef::Bench(b_idx as u8), def_id);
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
                let def_id = self.cards[card as usize].def_id;
                let def = card_def(def_id);
                match def.kind {
                    CardKind::Energy => {
                        self.players[p as usize].energy_attached_turn = self.turn;
                        get_slot_mut(self, p, sref).energies.push(card);
                        // Fire for Basic and Special Energy alike: cards such as
                        // Calamitous Snowy Mountain and Magearna react to any
                        // Energy attached from hand.
                        if let Some(hooks) = script_hooks() {
                            (hooks.on_energy_attached)(self, p, sref, def_id);
                            let ends = get_slot(self, p, sref)
                                .modifiers
                                .as_slice()
                                .iter()
                                .any(|m| {
                                    m.kind == ModifierKind::EnergyAttachEndsTurnNextTurn
                                });
                            if ends {
                                self.pending.push(PendingStep::FinishEndTurn);
                            }
                        }
                        Ok(())
                    }
                    CardKind::Pokemon => {
                        let cur_turn = self.turn;
                        let keep_confused = get_slot(self, p, sref)
                            .conditions
                            .has(SC::CONFUSED)
                            && matches!(
                                self.stadium,
                                Some((_, st)) if self.cards[st as usize].def_id == 2585
                            );
                        {
                            let slot = get_slot_mut(self, p, sref);
                            slot.pokemon_stack.push(card);
                            slot.played_turn = cur_turn;
                            slot.clear_on_leave_active_or_evolve();
                        }
                        if keep_confused {
                            get_slot_mut(self, p, sref)
                                .conditions
                                .apply(SC::CONFUSED);
                        }
                        self.pending.push(PendingStep::RunCheckState);
                        self.trigger_on_evolve(p, sref, def_id);
                        Ok(())
                    }
                    CardKind::Trainer if def.trainer_kind == Some(TrainerKind::Tool) => {
                        get_slot_mut(self, p, sref).tools.push(card);
                        self.pending.push(PendingStep::RunCheckState);
                        Ok(())
                    }
                    CardKind::Trainer => Err("trainer not played via PlayHandOnSlot"),
                }
            }
            Action::UseAbility(s_idx) => {
                let sref = SlotRef::from_index(s_idx as usize).ok_or("bad slot")?;
                let top_id = get_slot(self, p, sref).top_card().ok_or("empty slot")?;
                let def_id = self.cards[top_id as usize].def_id;
                if let Some(hooks) = script_hooks() {
                    (hooks.use_ability)(self, p, sref, def_id);
                }
                Ok(())
            }
            Action::UseStadium => {
                let (_, stad_inst) = self.stadium.ok_or("no stadium")?;
                let def_id = self.cards[stad_inst as usize].def_id;
                self.players[p as usize].stadium_used_turn = self.turn;
                if let Some(hooks) = script_hooks() {
                    (hooks.use_stadium)(self, p, def_id);
                }
                Ok(())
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
                if let Some(top_id) = self.players[p as usize].active.top_card() {
                    let def_id = self.cards[top_id as usize].def_id;
                    if let Some(atk) = card_def(def_id).attacks.get(a_idx as usize) {
                        if atk.is_gx {
                            self.players[p as usize].gx_used = true;
                        }
                    }
                }
                self.execute_attack(p, a_idx as usize);
                Ok(())
            }
            _ => Err("unexpected action during PlayerTurn"),
        }
    }

    fn trigger_on_evolve(&mut self, player: PlayerId, slot: SlotRef, def_id: CardDefId) {
        let def = card_def(def_id);
        if def.flags.contains(CardFlags::HAS_ON_EVOLVE_ABILITY)
            && !query_ability_locked(self, player, slot)
        {
            if let Some(hooks) = script_hooks() {
                (hooks.on_evolve)(self, player, slot, def_id);
            }
        }
    }

    fn notify_bench_placed(&mut self, player: PlayerId, slot: SlotRef, def_id: CardDefId) {
        if let Some(hooks) = script_hooks() {
            (hooks.on_bench_placed)(self, player, slot, def_id);
        }
    }

    fn trigger_on_bench(&mut self, player: PlayerId, slot: SlotRef, def_id: CardDefId) {
        let def = card_def(def_id);
        if def.flags.contains(CardFlags::HAS_ON_BENCH_ABILITY)
            && !query_ability_locked(self, player, slot)
        {
            if let Some(hooks) = script_hooks() {
                (hooks.on_bench)(self, player, slot, def_id);
            }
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
                if def.flags.contains(CardFlags::IS_FOSSIL_DOLL) {
                    let b_idx = self.players[player as usize]
                        .first_empty_bench()
                        .ok_or("bench full")?;
                    let slot = &mut self.players[player as usize].bench[b_idx];
                    slot.pokemon_stack.push(card);
                    slot.played_turn = self.turn;
                    return Ok(());
                }
                self.players[player as usize].discard.push(card);
                if def_id == CARD_PROBE_DISCARD_DRAW {
                    self.step_ctx.reset();
                    self.step_ctx.source_card = Some(def_id);
                    self.pending.push(PendingStep::RunCheckState);
                    self.pending
                        .push(PendingStep::DrawCards { player, count: 2 });
                    self.pending.push(PendingStep::DiscardHand {
                        player,
                        remaining: 2,
                    });
                } else if def.script != 0 {
                    if let Some(hooks) = script_hooks() {
                        self.step_ctx.reset();
                        self.step_ctx.source_card = Some(def_id);
                        self.pending.push(PendingStep::RunCheckState);
                        (hooks.play_trainer)(self, player, def_id);
                    }
                }
                Ok(())
            }
            Some(TrainerKind::Stadium) => {
                self.players[player as usize].stadium_played_turn = self.turn;
                if let Some((old_owner, old_stad)) = self.stadium.take() {
                    self.players[old_owner as usize].discard.push(old_stad);
                }
                self.stadium = Some((player, card));
                self.pending.push(PendingStep::RunCheckState);
                Ok(())
            }
            Some(TrainerKind::Supporter) => {
                self.players[player as usize].supporter_played_turn = self.turn;
                self.players[player as usize].playing_trainer = Some(card);
                self.pending.push(PendingStep::RunCheckState);
                if def.script != 0 {
                    if let Some(hooks) = script_hooks() {
                        self.step_ctx.reset();
                        self.step_ctx.source_card = Some(def_id);
                        (hooks.play_trainer)(self, player, def_id);
                    }
                }
                Ok(())
            }
            _ => Err("unsupported trainer kind"),
        }
    }

    fn complete_retreat_swap(&mut self, player: PlayerId, bench_idx: u8) {
        {
            let pl = &mut self.players[player as usize];
            let mut old_active = pl.active;
            old_active.clear_on_leave_active_or_evolve();
            let new_active = pl.bench[bench_idx as usize];
            pl.active = new_active;
            pl.bench[bench_idx as usize] = old_active;
        }
        self.players[player as usize].active.moved_to_active_turn = self.turn;
        if let Some(hooks) = script_hooks() {
            (hooks.on_switch)(
                self,
                player,
                SlotRef::Active,
                SlotRef::Bench(bench_idx),
            );
        }
        self.pending.push(PendingStep::RunCheckState);
    }

    /// Public helper for custom attack scripts: route Active-vs-Active base damage through
    /// Layer 1 (bonus + Weakness/Resistance) -> Layer 2 (PutDamage shields).
    pub fn deal_active_damage(&mut self, attacker: PlayerId, base_damage: u16) {
        let defender = opponent(attacker);
        let bonus = has_outgoing_attack_bonus(self, attacker);
        let raw_dmg = if base_damage > 0 {
            ((base_damage as i32) + (bonus as i32)).max(0) as u16
        } else {
            0
        };
        let wr_dmg = apply_weakness_resistance(self, attacker, defender, raw_dmg);
        if wr_dmg > 0 {
            if let Some(mut final_dmg) =
                resolve_put_damage_hooks(self, attacker, defender, SlotRef::Active, wr_dmg, true)
            {
                if let Some(hooks) = script_hooks() {
                    final_dmg = (hooks.on_incoming_damage_final)(
                        self,
                        attacker,
                        defender,
                        SlotRef::Active,
                        final_dmg,
                    );
                }
                self.players[defender as usize].active.damage =
                    self.players[defender as usize].active.damage.saturating_add(final_dmg);
                if final_dmg > 0 {
                    if let Some(hooks) = script_hooks() {
                        (hooks.on_after_damage)(self, attacker, defender, SlotRef::Active, final_dmg);
                    }
                }
            }
        }
    }

    fn execute_attack(&mut self, attacker: PlayerId, attack_idx: usize) {
        self.execute_attack_inner(attacker, attack_idx);
        // Festival Lead: Dipplin / Seaking may attack twice when Festival
        // Grounds is in play and the first attack Knocked Out the opponent.
        if let Some(top) = get_slot(self, attacker, SlotRef::Active).top_card() {
            let def_id = self.cards[top as usize].def_id;
            let festival = matches!(
                self.stadium,
                Some((_, st)) if self.cards[st as usize].def_id == 1305
            );
            if festival && (def_id == 1174 || def_id == 1727) {
                let opp = opponent(attacker);
                if let Some(c) = get_slot(self, opp, SlotRef::Active).top_card() {
                    let hp = query_max_hp(self, opp, SlotRef::Active);
                    if get_slot(self, opp, SlotRef::Active).damage >= hp {
                        self.extra_attack_pending = true;
                    }
                    let _ = c;
                }
            }
        }
        // Record the attack for "used X during your last turn" cards.
        if get_slot(self, attacker, SlotRef::Active).top_card().is_some() {
            let turn = self.turn;
            let s = get_slot_mut(self, attacker, SlotRef::Active);
            s.last_attack = attack_idx as u8;
            s.last_attack_turn = turn;
        }
    }

    fn execute_attack_inner(&mut self, attacker: PlayerId, attack_idx: usize) {
        self.phase = GamePhase::Attack;
        self.last_attacker = Some(attacker);
        let defender = opponent(attacker);

        // Always end turn after attack resolves (push FinishEndTurn then RunCheckState on top).
        self.pending.push(PendingStep::FinishEndTurn);
        self.pending.push(PendingStep::RunCheckState);

        // Confusion check: tails places 3 damage counters (30) on self and ends attack.
        if self.players[attacker as usize]
            .active
            .conditions
            .has(SC::CONFUSED)
        {
            if !self.rng.flip_coin() {
                self.players[attacker as usize].active.damage = self.players[attacker as usize]
                    .active
                    .damage
                    .saturating_add(30);
                return;
            }
        }

        // Slot 3: TM Tool attack
        if attack_idx == 3 {
            if let Some(hooks) = script_hooks() {
                (hooks.execute_tm_attack)(self, attacker);
            }
            return;
        }

        let Some(top_id) = self.players[attacker as usize].active.top_card() else {
            return;
        };
        let def_id = self.cards[top_id as usize].def_id;
        let def = card_def(def_id);

        if attack_idx >= def.attacks.len() {
            if let Some((src_def, src_idx)) =
                self.previous_attack_source(attacker, SlotRef::Active, attack_idx)
            {
                self.execute_copied_attack(attacker, src_def, src_idx);
            }
            return;
        }

        if def.script != 0 {
            if let Some(hooks) = script_hooks() {
                if (hooks.execute_attack)(self, attacker, def_id, attack_idx) {
                    return;
                }
            }
        }

        let atk = def.attacks[attack_idx];
        self.resolve_attack_data(attacker, def_id, atk, attack_idx);
    }

    fn return_revealed_to_deck(&mut self) {
        let mut cards = [0u8; 16];
        let n = self.step_ctx.top_deck_selected.as_slice().len();
        cards[..n].copy_from_slice(self.step_ctx.top_deck_selected.as_slice());
        self.step_ctx.top_deck_selected.clear();
        if n == 0 {
            return;
        }
        let owner = self.cards[cards[0] as usize].owner;
        for &c in &cards[..n] {
            self.players[owner as usize].deck.push(c);
        }
        self.shuffle_player_deck(owner);
    }

    fn execute_copied_attack(
        &mut self,
        attacker: PlayerId,
        source_def: CardDefId,
        attack_idx: usize,
    ) {
        let def = card_def(source_def);
        if let Some(atk) = def.attacks.get(attack_idx) {
            if atk.is_gx {
                if self.players[attacker as usize].gx_used {
                    return;
                }
                self.players[attacker as usize].gx_used = true;
            }
        }
        if def.script != 0 {
            if let Some(hooks) = script_hooks() {
                if (hooks.execute_attack)(self, attacker, source_def, attack_idx) {
                    return;
                }
            }
        }
        self.resolve_attack_data(attacker, source_def, def.attacks[attack_idx], attack_idx);
    }

    fn previous_attack_source(
        &self,
        player: PlayerId,
        slot: SlotRef,
        attack_idx: usize,
    ) -> Option<(CardDefId, usize)> {
        let stack = &get_slot(self, player, slot).pokemon_stack;
        let top = stack.top()?;
        let own = card_def(self.cards[top as usize].def_id).attacks.len().min(3);
        let mut idx = own;
        for k in 0..stack.len().saturating_sub(1) {
            if idx >= 3 {
                break;
            }
            let src = card_def(self.cards[stack.get(k).unwrap() as usize].def_id);
            for a in 0..src.attacks.len() {
                if idx >= 3 {
                    break;
                }
                if idx == attack_idx {
                    return Some((src.id, a));
                }
                idx += 1;
            }
        }
        None
    }

    fn attack_flip_coin(&mut self, attacker: PlayerId) -> bool {
        let first = self.rng.flip_coin();
        let badge = get_slot(self, attacker, SlotRef::Active)
            .tools
            .as_slice()
            .iter()
            .any(|&t| self.cards[t as usize].def_id == 2956)
            && get_slot(self, attacker, SlotRef::Active)
                .top_card()
                .map(|c| card_def(self.cards[c as usize].def_id).energy_type == EnergyType::Colorless)
                .unwrap_or(false);
        if badge {
            self.rng.flip_coin()
        } else {
            first
        }
    }

    fn resolve_attack_data(
        &mut self,
        attacker: PlayerId,
        def_id: CardDefId,
        atk: AttackDef,
        attack_idx: usize,
    ) {
        let defender = opponent(attacker);

        // Compute dynamic base damage for pure-data AttackExtra damage modifiers
        let mut base_dmg = atk.damage;
        for m in get_slot(self, attacker, SlotRef::Active).modifiers.as_slice() {
            if let ModifierKind::AttackBaseDamageOverride {
                attack_idx: i,
                amount,
            } = m.kind
            {
                if i as usize == attack_idx {
                    base_dmg = amount;
                }
            }
        }
        let mut skip_attack = false;
        match atk.extra {
            AttackExtra::CoinFlipBonusDamage(bonus) => {
                if self.attack_flip_coin(attacker) {
                    base_dmg = base_dmg.saturating_add(bonus);
                }
            }
            AttackExtra::CoinFlipOrNothing => {
                if !self.attack_flip_coin(attacker) {
                    skip_attack = true;
                }
            }
            AttackExtra::MultiCoinDamage { flips, per_heads } => {
                let mut heads = 0u16;
                for _ in 0..flips {
                    if self.attack_flip_coin(attacker) {
                        heads += 1;
                    }
                }
                base_dmg = heads.saturating_mul(per_heads);
            }
            AttackExtra::FlipUntilTailsDamage(per_heads) => {
                let mut heads = 0u16;
                while heads < 20 && self.attack_flip_coin(attacker) {
                    heads += 1;
                }
                base_dmg = heads.saturating_mul(per_heads);
            }
            AttackExtra::BonusPerSelfEnergy(per) => {
                let n = self.players[attacker as usize].active.energies.len() as u16;
                base_dmg = base_dmg.saturating_add(n.saturating_mul(per));
            }
            AttackExtra::BonusPerBothEnergy(per) => {
                let n = (self.players[attacker as usize].active.energies.len()
                    + self.players[defender as usize].active.energies.len()) as u16;
                base_dmg = base_dmg.saturating_add(n.saturating_mul(per));
            }
            AttackExtra::BonusPerOwnBench(per) => {
                let n = self.players[attacker as usize].bench_count() as u16;
                base_dmg = base_dmg.saturating_add(n.saturating_mul(per));
            }
            AttackExtra::BonusPerOppBench(per) => {
                let n = self.players[defender as usize].bench_count() as u16;
                base_dmg = base_dmg.saturating_add(n.saturating_mul(per));
            }
            AttackExtra::BonusPerSelfDamageCounter(per) => {
                let n = self.players[attacker as usize].active.damage / 10;
                base_dmg = base_dmg.saturating_add(n.saturating_mul(per));
            }
            AttackExtra::BonusPerOppDamageCounter(per) => {
                let n = self.players[defender as usize].active.damage / 10;
                base_dmg = base_dmg.saturating_add(n.saturating_mul(per));
            }
            AttackExtra::BonusPerOppPrizeTaken(per) => {
                let taken = (PRIZE_COUNT as u16)
                    .saturating_sub(self.players[defender as usize].prizes_left() as u16);
                base_dmg = base_dmg.saturating_add(taken.saturating_mul(per));
            }
            _ => {}
        }

        if skip_attack {
            return;
        }
        self.deal_active_damage(attacker, base_dmg);

        // Post-damage AttackExtra effects
        let prevent_effects = script_hooks()
            .map(|h| (h.query_prevent_attack_effects)(self, defender, SlotRef::Active))
            .unwrap_or(false);
        match atk.extra {
            AttackExtra::None
            | AttackExtra::CoinFlipBonusDamage(_)
            | AttackExtra::CoinFlipOrNothing
            | AttackExtra::MultiCoinDamage { .. }
            | AttackExtra::FlipUntilTailsDamage(_)
            | AttackExtra::BonusPerSelfEnergy(_)
            | AttackExtra::BonusPerBothEnergy(_)
            | AttackExtra::BonusPerOwnBench(_)
            | AttackExtra::BonusPerOppBench(_)
            | AttackExtra::BonusPerSelfDamageCounter(_)
            | AttackExtra::BonusPerOppDamageCounter(_)
            | AttackExtra::BonusPerOppPrizeTaken(_) => {}
            AttackExtra::ApplyCondition(cond) => {
                if !prevent_effects {
                    self.players[defender as usize]
                        .active
                        .conditions
                        .apply(cond);
                }
            }
            AttackExtra::CoinFlipCondition(cond) => {
                if !prevent_effects && self.attack_flip_coin(attacker) {
                    self.players[defender as usize]
                        .active
                        .conditions
                        .apply(cond);
                }
            }
            AttackExtra::SelfRecoil(amt) => {
                self.players[attacker as usize].active.damage = self.players[attacker as usize]
                    .active
                    .damage
                    .saturating_add(amt);
            }
            AttackExtra::HealSelf(amt) => {
                self.players[attacker as usize].active.damage = self.players[attacker as usize]
                    .active
                    .damage
                    .saturating_sub(amt);
            }
            AttackExtra::DrawCards(cnt) => {
                self.pending.push(PendingStep::DrawCards {
                    player: attacker,
                    count: cnt,
                });
            }
            AttackExtra::DiscardSelfEnergy(cnt) => {
                let available = self.players[attacker as usize]
                    .active
                    .energies
                    .len()
                    .min(cnt as usize);
                for _ in 0..available {
                    self.pending.push(PendingStep::ChooseAttachedCard {
                        chooser: attacker,
                        target_player: attacker,
                        slot: SlotRef::Active,
                        include_tools: false,
                        include_basic_energy: true,
                        include_special_energy: true,
                        energy_type: None,
                        allow_done: false,
                        dest: AttachedCardDest::Discard,
                    });
                }
            }
            AttackExtra::SnipeBenchDamage(dmg) => {
                if first_occupied_bench(self, defender).is_some() {
                    self.pending.push(PendingStep::SnipeChooseTarget {
                        attacker,
                        target_player: defender,
                        damage: dmg,
                        bench_only: true,
                        per_damage_counter: 0,
                        target_filter: None,
                    });
                }
            }
            AttackExtra::SnipeBenchCounters(counters) => {
                if let Some(b_idx) = first_occupied_bench(self, defender) {
                    let sref = SlotRef::Bench(b_idx as u8);
                    let blocked = script_hooks()
                        .map(|h| (h.query_prevent_counter_placement)(self, defender, sref))
                        .unwrap_or(false);
                    if !blocked {
                        self.players[defender as usize].bench[b_idx as usize].damage =
                            self.players[defender as usize].bench[b_idx as usize]
                                .damage
                                .saturating_add(counters.saturating_mul(10));
                    }
                }
            }
            AttackExtra::SelfDamageReductionNextTurn(amount) => {
                self.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::DamageReductionNextTurn(amount),
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            AttackExtra::CannotRetreatNextTurn if prevent_effects => {}
            AttackExtra::CannotRetreatNextTurn => {
                self.players[defender as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::CannotRetreat,
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            AttackExtra::CannotAttackNextTurn => {
                self.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::CannotAttack,
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: attacker,
                            turns_remaining: 2,
                        },
                        source_card: def_id,
                    });
            }
            AttackExtra::MillOpponentDeck(cnt) => {
                let blocked = script_hooks()
                    .map(|h| (h.query_prevent_deck_discard)(self, defender))
                    .unwrap_or(false);
                if !blocked {
                    for _ in 0..cnt {
                        if let Some(c) = self.players[defender as usize].deck.pop() {
                            self.players[defender as usize].discard.push(c);
                        }
                    }
                }
            }
            AttackExtra::SwitchSelfAfterAttack => {
                if self.players[attacker as usize].bench_count() > 0 {
                    self.pending.push(PendingStep::GustSwitch {
                        chooser: attacker,
                        target_player: attacker,
                    });
                }
            }
        }
    }

    /// Insert `cards` at the bottom (index 0) of `player`'s deck, preserving stack order.
    fn move_attached_card_to(
        &mut self,
        owner: PlayerId,
        card: CardInstId,
        dest: AttachedCardDest,
    ) {
        match dest {
            AttachedCardDest::Discard => {
                self.players[owner as usize].discard.push(card);
            }
            AttachedCardDest::Hand => {
                if !self.players[owner as usize].hand.push(card) {
                    self.players[owner as usize].discard.push(card);
                }
            }
            AttachedCardDest::TopDeck => {
                self.players[owner as usize].deck.push(card);
            }
        }
    }

    fn finish_discard_hand_for_damage(
        &mut self,
        player: PlayerId,
        base: u16,
        per_count: u16,
        draw_per: u8,
        discarded: u8,
    ) {
        let total = base.saturating_add(per_count.saturating_mul(discarded as u16));
        if total > 0 {
            self.deal_active_damage(player, total);
        }
        if draw_per > 0 && discarded > 0 {
            self.pending.push(PendingStep::DrawCards {
                player,
                count: draw_per.saturating_mul(discarded),
            });
        }
    }

    fn finish_discard_energy_for_damage(
        &mut self,
        player: PlayerId,
        base: u16,
        per_count: u16,
        discarded: u8,
        then_paralyze_at: u8,
        then_snipe_damage: u16,
    ) {
        let total = base.saturating_add(per_count.saturating_mul(discarded as u16));
        if total > 0 {
            self.deal_active_damage(player, total);
        }
        if then_paralyze_at > 0 && discarded >= then_paralyze_at {
            let active = &mut self.players[opponent(player) as usize].active;
            if !active.is_empty() {
                active.conditions.apply(SC::PARALYZED);
            }
        }
        if then_snipe_damage > 0 {
            let target_player = opponent(player);
            let has_bench = (1..MAX_SLOTS).any(|s| {
                !get_slot(self, target_player, SlotRef::from_index(s).unwrap()).is_empty()
            });
            if has_bench {
                self.pending.push(PendingStep::SnipeChooseTarget {
                    attacker: player,
                    target_player,
                    damage: then_snipe_damage,
                    bench_only: true,
                    per_damage_counter: 0,
                    target_filter: None,
                });
            }
        }
    }

    pub fn push_to_deck_bottom(&mut self, player: PlayerId, cards: &[CardInstId]) {
        self.push_to_deck_bottom_ext(player, cards, false);
    }

    pub fn push_to_deck_bottom_ext(
        &mut self,
        player: PlayerId,
        cards: &[CardInstId],
        unordered: bool,
    ) {
        if cards.is_empty() {
            return;
        }
        let pl = &mut self.players[player as usize];
        let deck = &mut pl.deck;
        let mut tmp = [0u8; DECK_SIZE];
        let mut n = 0usize;
        for &c in cards {
            tmp[n] = c;
            n += 1;
        }
        for &c in deck.as_slice() {
            tmp[n] = c;
            n += 1;
        }
        deck.clear();
        for &c in &tmp[..n] {
            deck.push(c);
        }
        pl.knowledge.on_deck_push_bottom(cards, unordered);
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
                        if let Some(c) = self.pop_deck_card(player) {
                            self.players[player as usize].hand.push(c);
                        }
                    }
                }
                PendingStep::DrawUpTo {
                    player,
                    target_hand_size,
                } => {
                    while self.players[player as usize].hand.len() < target_hand_size as usize {
                        if let Some(c) = self.pop_deck_card(player) {
                            self.players[player as usize].hand.push(c);
                        } else {
                            break;
                        }
                    }
                }
                PendingStep::ShuffleDeck { player } => {
                    self.shuffle_player_deck(player);
                }
                PendingStep::ShuffleHandAndDraw { player, count } => {
                    while let Some(c) = self.players[player as usize].hand.pop() {
                        self.players[player as usize].deck.push(c);
                    }
                    self.shuffle_player_deck(player);
                    for _ in 0..count {
                        if let Some(c) = self.pop_deck_card(player) {
                            self.players[player as usize].hand.push(c);
                        }
                    }
                }
                PendingStep::BottomHandAndDraw { player, count } => {
                    let mut buf = [0u8; DECK_SIZE];
                    let mut k = 0usize;
                    while let Some(c) = self.players[player as usize].hand.pop() {
                        buf[k] = c;
                        k += 1;
                    }
                    if k > 1 {
                        self.rng.shuffle(&mut buf[..k]);
                    }
                    self.push_to_deck_bottom_ext(player, &buf[..k], k > 1);
                    let draw_n = if count == 0xFF {
                        self.players[player as usize].prizes_left() as u8
                    } else {
                        count
                    };
                    for _ in 0..draw_n {
                        if let Some(c) = self.pop_deck_card(player) {
                            self.players[player as usize].hand.push(c);
                        }
                    }
                }
                PendingStep::DiscardHandAndDraw { player, count } => {
                    while let Some(c) = self.players[player as usize].hand.pop() {
                        self.players[player as usize].discard.push(c);
                    }
                    for _ in 0..count {
                        if let Some(c) = self.pop_deck_card(player) {
                            self.players[player as usize].hand.push(c);
                        }
                    }
                }
                PendingStep::DealAccumulatedDamage {
                    attacker,
                    base,
                    per_count,
                } => {
                    let total = base.saturating_add(
                        per_count.saturating_mul(self.step_ctx.last_count as u16),
                    );
                    self.deal_active_damage(attacker, total);
                }
                PendingStep::ExecuteCopiedAttack {
                    attacker,
                    source_def,
                    attack_idx,
                } => {
                    self.execute_copied_attack(attacker, source_def, attack_idx as usize);
                }
                PendingStep::RunCheckState => {
                    self.run_check_state();
                }
                PendingStep::FinishEndTurn => {
                    if self.extra_attack_pending {
                        self.extra_attack_pending = false;
                        self.phase = GamePhase::PlayerTurn;
                    } else {
                        self.run_between_turns_and_advance();
                    }
                }
                _ => unreachable!(),
            }
        }
    }

    fn run_check_state(&mut self) {
        // Clear Special Conditions that an Ability makes this Pokémon immune to.
        if let Some(hooks) = script_hooks() {
            for owner in 0..2u8 {
                for i in 0..MAX_SLOTS {
                    let Some(sref) = SlotRef::from_index(i) else {
                        continue;
                    };
                    if get_slot(self, owner, sref).is_empty() {
                        continue;
                    }
                    let conds = [
                        SC::POISONED,
                        SC::BURNED,
                        SC::ASLEEP,
                        SC::PARALYZED,
                        SC::CONFUSED,
                    ];
                    for cond in conds {
                        if get_slot(self, owner, sref).conditions.has(cond)
                            && (hooks.query_condition_immune)(self, owner, sref, cond)
                        {
                            get_slot_mut(self, owner, sref).conditions.remove(cond);
                        }
                    }
                }
            }
        }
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
                    let base_prize = card_def(self.cards[top_id as usize].def_id).prize_value as i16;
                    // Before-KO triggers may queue a one-shot Prize bonus (Togekiss).
                    if let Some(hooks) = script_hooks() {
                        (hooks.on_before_ko)(self, owner, sref);
                    }
                    let mut delta = if let Some(hooks) = script_hooks() {
                        (hooks.query_ko_prize_delta)(self, owner, sref) as i16
                    } else {
                        0
                    };
                    delta += self.pending_prize_bonus as i16;
                    self.pending_prize_bonus = 0;
                    let prize_val = (base_prize + delta).max(0) as u8;
                    prizes_to_take[opponent(owner) as usize] =
                        prizes_to_take[opponent(owner) as usize].saturating_add(prize_val);
                    // Track KO turn for Fezandipiti ex / Unfair Stamp
                    self.players[owner as usize].last_ko_turn = self.turn;
                    self.discard_pokemon_slot(owner, sref);
                }
            }
        }

        // 2. Sync dynamic bench limits & check forced shrink
        for p in 0..2u8 {
            let new_limit = query_bench_limit(self, p);
            self.players[p as usize].bench_limit = new_limit;
            if self.players[p as usize].bench_count() > new_limit as usize {
                self.pending.push(PendingStep::RunCheckState);
                self.pending.push(PendingStep::DiscardBenchToLimit {
                    player: p,
                    target_limit: new_limit,
                });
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

        // Check immediate win conditions
        if self.check_and_apply_winner() {
            return;
        }

        // 4. Queue interactive Prize picks and Active promotions
        let mut need_pause = false;
        let opp = opponent(self.active_player);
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
        for p in 0..2 {
            if let Some(sup) = self.players[p].playing_trainer.take() {
                self.players[p].discard.push(sup);
            }
        }
        true
    }

    /// Resolve "at the end of your next turn" delayed effects on `player`'s board.
    pub fn resolve_delayed_end_of_turn(&mut self, player: PlayerId) {
        for i in 0..MAX_SLOTS {
            let Some(sref) = SlotRef::from_index(i) else {
                continue;
            };
            let slot = get_slot(self, player, sref);
            if slot.is_empty() {
                continue;
            }
            let mut ko = false;
            let mut counters = 0u16;
            for m in slot.modifiers.as_slice() {
                match m.kind {
                    ModifierKind::DelayedKoNextTurn => ko = true,
                    ModifierKind::DelayedCountersNextTurn(n) => {
                        counters = counters.saturating_add(n as u16 * 10)
                    }
                    _ => {}
                }
            }
            if !ko && counters == 0 {
                continue;
            }
            let max_hp = query_max_hp(self, player, sref);
            let s = get_slot_mut(self, player, sref);
            s.damage = if ko {
                max_hp
            } else {
                s.damage.saturating_add(counters)
            };
            s.modifiers.retain(|m| {
                !matches!(
                    m.kind,
                    ModifierKind::DelayedKoNextTurn | ModifierKind::DelayedCountersNextTurn(_)
                )
            });
        }
    }

    fn run_between_turns_and_advance(&mut self) {
        let ending_player = self.active_player;

        if self.phase != GamePhase::BetweenTurns {
            self.phase = GamePhase::BetweenTurns;

            // "At the end of your turn" effects (Leftovers etc.) run before the
            // end-of-turn cleanup and the Supporter is discarded.
            if let Some(hooks) = script_hooks() {
                (hooks.on_end_turn)(self, ending_player);
            }

            self.players[ending_player as usize]
                .active
                .conditions
                .remove(SC::PARALYZED);
            if let Some(sup) = self.players[ending_player as usize].playing_trainer.take() {
                self.players[ending_player as usize].discard.push(sup);
            }
            // Discard Technical Machine Tools at end of turn (fast-path: only scan slots with tools)
            for s_idx in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s_idx).unwrap();
                if !get_slot(self, ending_player, sref).tools.is_empty() {
                    let mut i = 0;
                    while i < get_slot(self, ending_player, sref).tools.len() {
                        let t_id = get_slot(self, ending_player, sref).tools.get(i).unwrap();
                        if card_def(self.cards[t_id as usize].def_id)
                            .flags
                            .contains(CardFlags::IS_TM_TOOL)
                        {
                            let removed = get_slot_mut(self, ending_player, sref)
                                .tools
                                .remove_at(i)
                                .unwrap();
                            self.players[ending_player as usize].discard.push(removed);
                        } else {
                            i += 1;
                        }
                    }
                }
            }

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

            self.resolve_delayed_end_of_turn(ending_player);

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
                        self.players[p as usize]
                            .active
                            .conditions
                            .remove(SC::BURNED);
                    }
                }
                if self.players[p as usize]
                    .active
                    .conditions
                    .has(SC::ASLEEP)
                {
                    if self.rng.flip_coin() {
                        self.players[p as usize]
                            .active
                            .conditions
                            .remove(SC::ASLEEP);
                    }
                }
            }

            if let Some(hooks) = script_hooks() {
                (hooks.on_checkup)(self);
            }

            self.pending.push(PendingStep::FinishEndTurn);
            self.pending.push(PendingStep::RunCheckState);
            return;
        }

        let next_player = opponent(ending_player);
        self.active_player = next_player;
        self.turn = self.turn.saturating_add(1);
        self.last_attacker = None;
        self.extra_attack_pending = false;
        self.players[next_player as usize].once_per_turn_flags = 0;

        if let Some(c) = self.pop_deck_card(next_player) {
            self.players[next_player as usize].hand.push(c);
            self.phase = GamePhase::PlayerTurn;
            self.emit_event(
                next_player,
                EventKind::TurnStarted,
                0,
                self.turn,
                0xFF,
                EventVisibility::Public,
            );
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
