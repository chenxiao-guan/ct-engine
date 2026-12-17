//! Pure-data PTCG effect primitives built on `ct_core::pending::PendingStep`.
//!
//! Zero closures, zero heap allocations, 100% Clone & Serialize.
//! Inspired by `twinleafgg/ptcg-server/src/game/store/prefabs/`.

use ct_core::pending::{
    AttachedCardDest, CardFilter, DiscardDest, PendingStep, SearchDest, SlotFilter, SlotPurpose,
};
use ct_core::cards::{card_def};
use ct_core::effect::{get_slot, matches_card_filter, matches_slot_filter};
use ct_core::state::{Expiry, GameState, ModifierKind, TimedModifier};
use ct_core::types::{CardDefId, EnergyType, MAX_SLOTS, PlayerId, SlotRef, opponent};

/// Push `ChooseAttachedCard` when `slot` has any attached card, even if the
/// filter leaves no legal choice. Matching the reference engine (and the
/// physical rules), the player still gets to attempt the effect and fail.
/// Returns `true` when a prompt was pushed.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn choose_attached_card(
    state: &mut GameState,
    chooser: PlayerId,
    target_player: PlayerId,
    slot: SlotRef,
    include_tools: bool,
    include_basic_energy: bool,
    include_special_energy: bool,
    energy_type: Option<EnergyType>,
    allow_done: bool,
    dest: AttachedCardDest,
) -> bool {
    let s = get_slot(state, target_player, slot);
    let any = !s.tools.is_empty() || !s.energies.is_empty();
    if any {
        state.pending.push(PendingStep::ChooseAttachedCard {
            chooser,
            target_player,
            slot,
            include_tools,
            include_basic_energy,
            include_special_energy,
            energy_type,
            allow_done,
            dest,
        });
    }
    any
}

/// Search the player's deck for a card that evolves from the Pokemon in `slot`
/// and evolve it. This is the interactive form of Ascension-style attacks.
#[inline]
pub fn search_deck_evolve(state: &mut GameState, player: PlayerId, slot: SlotRef) -> bool {
    let Some(top) = get_slot(state, player, slot).top_card() else {
        return false;
    };
    let name_id = card_def(state.cards[top as usize].def_id).name_id;
    if state.players[player as usize].deck.is_empty() {
        return false;
    }
    state.pending.push(PendingStep::SearchDeck {
        player,
        filter: CardFilter::EvolvesFrom(name_id),
        remaining: 1,
        dest: SearchDest::EvolveOnto { slot },
        allow_fail_to_find: true,
        shuffle_after: true,
    });
    true
}

/// Push `MoveEnergyChoice` for an Energy-moving attack/effect. If the source
/// has no attached Energy at all, no prompt is pushed.
#[inline]
pub fn move_energy_choice(
    state: &mut GameState,
    player: PlayerId,
    source: Option<SlotRef>,
    destination: Option<SlotRef>,
    remaining: u8,
    allow_done: bool,
    energy_type: Option<EnergyType>,
) -> bool {
    let has_energy = match source {
        Some(slot) => !get_slot(state, player, slot).energies.is_empty(),
        None => (0..MAX_SLOTS).any(|i| {
            let sref = SlotRef::from_index(i).unwrap();
            !get_slot(state, player, sref).energies.is_empty()
        }),
    };
    if !has_energy {
        return false;
    }
    state.pending.push(PendingStep::MoveEnergyChoice {
        player,
        source,
        destination,
        remaining,
        allow_done,
        include_basic_energy: true,
        include_special_energy: true,
        energy_type,
    });
    true
}

/// Push `MoveOpponentEnergyChoice` to move Energy on `target_player`'s side.
/// If the source (or any target slot when `source == None`) has no Energy, no
/// prompt is pushed.
#[inline]
pub fn move_opponent_energy_choice(
    state: &mut GameState,
    chooser: PlayerId,
    target_player: PlayerId,
    source: Option<SlotRef>,
    destination: Option<SlotRef>,
    remaining: u8,
    allow_done: bool,
) -> bool {
    let has_energy = match source {
        Some(slot) => !get_slot(state, target_player, slot).energies.is_empty(),
        None => (0..MAX_SLOTS).any(|i| {
            let sref = SlotRef::from_index(i).unwrap();
            !get_slot(state, target_player, sref).energies.is_empty()
        }),
    };
    if !has_energy {
        return false;
    }
    state.pending.push(PendingStep::MoveOpponentEnergyChoice {
        chooser,
        target_player,
        source,
        destination,
        remaining,
        allow_done,
    });
    true
}

/// Push `AttachHandEnergy` when there is at least one matching card in hand and
/// one matching own slot. Returns `true` when the prompt was pushed.
#[inline]
pub fn attach_hand_energy(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    remaining: u8,
    slot_filter: SlotFilter,
    allow_done: bool,
) -> bool {
    let has_card = state.players[player as usize]
        .hand
        .as_slice()
        .iter()
        .any(|&c| matches_card_filter(state.cards[c as usize].def_id, filter));
    let has_slot = (0..MAX_SLOTS).any(|i| {
        let sref = SlotRef::from_index(i).unwrap();
        !get_slot(state, player, sref).is_empty()
            && matches_slot_filter(state, player, sref, slot_filter)
    });
    if !has_card || !has_slot {
        return false;
    }
    state.pending.push(PendingStep::AttachHandEnergy {
        player,
        filter,
        remaining,
        slot_filter,
        allow_done,
        count_into_last_count: false,
    });
    true
}

/// Push `DiscardEnergyForDamage` when at least one matching attached Energy is
/// present on the allowed own Pokémon (`fixed_source == None` means any own
/// Pokémon). Returns `true` when the prompt was pushed.
#[inline]
pub fn discard_energy_for_damage(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    fixed_source: Option<SlotRef>,
    remaining: u8,
    allow_done: bool,
    base: u16,
    per_count: u16,
) -> bool {
    push_discard_energy_for_effect(
        state,
        player,
        filter,
        fixed_source,
        remaining,
        allow_done,
        base,
        per_count,
        0,
        0,
    )
}

/// Push `DiscardEnergyForDamage` with an optional follow-up: Paralyze the
/// opponent's Active after discarding at least `then_paralyze_at` Energy, and/or
/// snipe an opponent Bench target for `then_snipe_damage`.
#[inline]
pub fn discard_energy_for_effect(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    fixed_source: Option<SlotRef>,
    remaining: u8,
    allow_done: bool,
    then_paralyze_at: u8,
    then_snipe_damage: u16,
) -> bool {
    push_discard_energy_for_effect(
        state,
        player,
        filter,
        fixed_source,
        remaining,
        allow_done,
        0,
        0,
        then_paralyze_at,
        then_snipe_damage,
    )
}

#[inline]
fn push_discard_energy_for_effect(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    fixed_source: Option<SlotRef>,
    remaining: u8,
    allow_done: bool,
    base: u16,
    per_count: u16,
    then_paralyze_at: u8,
    then_snipe_damage: u16,
) -> bool {
    let has = match fixed_source {
        Some(src) => get_slot(state, player, src)
            .energies
            .as_slice()
            .iter()
            .any(|&e| matches_card_filter(state.cards[e as usize].def_id, filter)),
        None => (0..MAX_SLOTS).any(|i| {
            let sref = SlotRef::from_index(i).unwrap();
            get_slot(state, player, sref)
                .energies
                .as_slice()
                .iter()
                .any(|&e| matches_card_filter(state.cards[e as usize].def_id, filter))
        }),
    };
    if !has {
        return false;
    }
    state.pending.push(PendingStep::DiscardEnergyForDamage {
        player,
        filter,
        fixed_source,
        source: fixed_source,
        remaining,
        allow_done,
        base,
        per_count,
        discarded: 0,
        then_paralyze_at,
        then_snipe_damage,
    });
    true
}

/// Push a `ChooseOwnSlot` heal prompt if at least one slot matches `filter`.
/// Returns `true` when the prompt was pushed, so callers can keep their
/// "did this effect do anything" branching correct.
#[inline]
pub fn heal_choice(
    state: &mut GameState,
    player: PlayerId,
    filter: SlotFilter,
    amount: u16,
) -> bool {
    let any = (0..MAX_SLOTS).any(|s| {
        matches_slot_filter(state, player, SlotRef::from_index(s).unwrap(), filter)
    });
    if any {
        state.pending.push(PendingStep::ChooseOwnSlot {
            player,
            filter,
            purpose: SlotPurpose::Heal { amount },
        });
    }
    any
}

/// Primitive 1: Search `player`'s deck for up to `count` cards matching `filter`, put in hand, shuffle.
#[inline]
pub fn search_deck_to_hand(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    count: u8,
    allow_fail_to_find: bool,
) {
    state.pending.push(PendingStep::SearchDeck {
        player,
        filter,
        remaining: count,
        dest: SearchDest::Hand,
        allow_fail_to_find,
        shuffle_after: true,
    });
}

/// Primitive 2: Search `player`'s deck for up to `count` Basic Pokémon matching `filter`, put onto Bench, shuffle.
#[inline]
pub fn search_deck_to_bench(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    count: u8,
    allow_fail_to_find: bool,
) {
    state.pending.push(PendingStep::SearchDeck {
        player,
        filter,
        remaining: count,
        dest: SearchDest::Bench,
        allow_fail_to_find,
        shuffle_after: true,
    });
}

/// Primitive 3: Search `player`'s deck for up to `count` Energy cards matching `filter` and attach to own Pokémon.
#[inline]
pub fn search_deck_and_attach(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    slot_filter: SlotFilter,
    count: u8,
    allow_fail_to_find: bool,
) {
    state.pending.push(PendingStep::SearchDeck {
        player,
        filter,
        remaining: count,
        dest: SearchDest::AttachToOwnPokemon { slot_filter },
        allow_fail_to_find,
        shuffle_after: true,
    });
}

/// Search the deck for up to `count` cards matching `filter` and attach them
/// directly to a fixed `slot` (for "attach it to this Pokémon" effects).
#[inline]
pub fn search_deck_and_attach_slot(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    slot: SlotRef,
    count: u8,
    allow_fail_to_find: bool,
) {
    state.pending.push(PendingStep::SearchDeck {
        player,
        filter,
        remaining: count,
        dest: SearchDest::AttachToSlot { slot },
        allow_fail_to_find,
        shuffle_after: true,
    });
}

/// Primitive 4: Discard `discard_count` cards from hand, then search deck for `search_count` cards (Ultra Ball / Earthen Vessel).
#[inline]
pub fn discard_hand_then_search_deck(
    state: &mut GameState,
    player: PlayerId,
    discard_count: u8,
    filter: CardFilter,
    search_count: u8,
    allow_fail_to_find: bool,
) {
    // LIFO: SearchDeck runs AFTER DiscardHand completes
    state.pending.push(PendingStep::SearchDeck {
        player,
        filter,
        remaining: search_count,
        dest: SearchDest::Hand,
        allow_fail_to_find,
        shuffle_after: true,
    });
    state.pending.push(PendingStep::DiscardHand {
        player,
        remaining: discard_count,
    });
}

/// Primitive 5: Shuffle `player`'s hand into deck and draw `count`.
#[inline]
pub fn shuffle_hand_and_draw(state: &mut GameState, player: PlayerId, count: u8) {
    state
        .pending
        .push(PendingStep::ShuffleHandAndDraw { player, count });
}

/// Primitive 6: Both players shuffle hands into deck and draw `count` (Judge).
#[inline]
pub fn both_shuffle_hand_and_draw(state: &mut GameState, player: PlayerId, count: u8) {
    let opp = opponent(player);
    state
        .pending
        .push(PendingStep::ShuffleHandAndDraw { player: opp, count });
    state
        .pending
        .push(PendingStep::ShuffleHandAndDraw { player, count });
}

/// Primitive 7: Both players shuffle hands, put on bottom of deck, and draw equal to remaining prizes (Iono).
#[inline]
pub fn both_bottom_hand_and_draw_prizes(state: &mut GameState, player: PlayerId) {
    let opp = opponent(player);
    state.pending.push(PendingStep::BottomHandAndDraw {
        player: opp,
        count: 0xFF,
    });
    state.pending.push(PendingStep::BottomHandAndDraw {
        player,
        count: 0xFF,
    });
}

/// Primitive 8: Discard `player`'s entire hand and draw `count` (Professor's Research, Squawk and Seize).
#[inline]
pub fn discard_hand_and_draw(state: &mut GameState, player: PlayerId, count: u8) {
    state
        .pending
        .push(PendingStep::DiscardHandAndDraw { player, count });
}

/// Primitive 9: Draw `count` cards (Fezandipiti ex Flip the Script).
#[inline]
pub fn draw_cards(state: &mut GameState, player: PlayerId, count: u8) {
    state.pending.push(PendingStep::DrawCards { player, count });
}

/// Primitive 10: Draw until `player` has `target_hand_size` cards in hand (Mew ex Restart, Cleffa Grasping Draw).
#[inline]
pub fn draw_up_to(state: &mut GameState, player: PlayerId, target_hand_size: u8) {
    state.pending.push(PendingStep::DrawUpTo {
        player,
        target_hand_size,
    });
}

/// Primitive 11: Gust — `chooser` switches opponent's Active with one of opponent's Benched Pokémon (Boss's Orders, Counter Catcher).
#[inline]
pub fn gust_switch_opponent(state: &mut GameState, chooser: PlayerId) {
    state.pending.push(PendingStep::GustSwitch {
        chooser,
        target_player: opponent(chooser),
    });
}

/// Primitive 12: Switch `player`'s own Active with one of `player`'s Benched Pokémon (Switch).
#[inline]
pub fn switch_self(state: &mut GameState, player: PlayerId) {
    state.pending.push(PendingStep::GustSwitch {
        chooser: player,
        target_player: player,
    });
}

/// Primitive 13: Accelerate Energy from discard onto own Pokémon (Gardevoir ex Psychic Embrace, Professor Sada's Vitality).
#[inline]
pub fn accelerate_energy_from_discard(
    state: &mut GameState,
    player: PlayerId,
    energy_filter: CardFilter,
    slot_filter: SlotFilter,
    count: u8,
    damage_counters_after: u8,
    draw_after: u8,
    allow_done: bool,
) {
    if draw_after > 0 {
        state.pending.push(PendingStep::DrawCards {
            player,
            count: draw_after,
        });
    }
    state.pending.push(PendingStep::SearchDiscard {
        player,
        filter: energy_filter,
        remaining: count,
        dest: DiscardDest::AttachToOwnPokemon {
            slot_filter,
            damage_counters_after,
        },
        allow_done,
        shuffle_after: false,
    });
}

/// Primitive 14: Recover up to `count` cards matching `filter` from discard into hand (Night Stretcher, Energy Retrieval).
#[inline]
pub fn recover_from_discard_to_hand(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    count: u8,
    allow_done: bool,
) {
    state.pending.push(PendingStep::SearchDiscard {
        player,
        filter,
        remaining: count,
        dest: DiscardDest::Hand,
        allow_done,
        shuffle_after: false,
    });
}

/// Primitive 15: Shuffle up to `count` cards matching `filter` from discard back into deck (Super Rod).
#[inline]
pub fn shuffle_from_discard_to_deck(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    count: u8,
) {
    state.pending.push(PendingStep::SearchDiscard {
        player,
        filter,
        remaining: count,
        dest: DiscardDest::ShuffleIntoDeck,
        allow_done: true,
        shuffle_after: true,
    });
}

/// Primitive 16: Place `count` damage counters (10 dmg each, Layer 3 PutCounters) onto `target_player`.
#[inline]
pub fn place_damage_counters(
    state: &mut GameState,
    chooser: PlayerId,
    target_player: PlayerId,
    count: u8,
    bench_only: bool,
) {
    state.pending.push(PendingStep::RunCheckState);
    state.pending.push(PendingStep::PlaceDamageCounters {
        chooser,
        target_player,
        remaining: count,
        bench_only,
    });
}

/// Primitive 17: Move up to `max_count` damage counters from 1 of `player`'s Pokémon to opponent's Pokémon (Munkidori Adrena-Brain).
#[inline]
pub fn move_damage_counters(state: &mut GameState, player: PlayerId, max_count: u8) {
    state.step_ctx.reset();
    state.step_ctx.last_count = max_count;
    state.pending.push(PendingStep::ChooseOwnSlot {
        player,
        filter: SlotFilter::HasDamage,
        purpose: SlotPurpose::MoveDamageSource,
    });
}

/// Primitive 18: Look at top `count` cards of `player`'s deck, put 1 into hand, rest on bottom (Drakloak Recon Directive).
#[inline]
pub fn look_top_deck_and_pick(state: &mut GameState, player: PlayerId, count: u8) {
    state
        .pending
        .push(PendingStep::LookTopDeckPick { player, count });
}

/// Primitive 19: Rare Candy — choose eligible Basic Pokémon, then choose matching Stage 2 from hand.
#[inline]
pub fn rare_candy_evolve(state: &mut GameState, player: PlayerId) {
    state.pending.push(PendingStep::ChooseOwnSlot {
        player,
        filter: SlotFilter::BasicEligibleForRareCandy,
        purpose: SlotPurpose::RareCandySelectBasic,
    });
}

/// Primitive 20: Apply Item Lock to opponent until end of opponent's next turn (Budew Itchy Pollen).
#[inline]
pub fn apply_item_lock_next_turn(
    state: &mut GameState,
    attacker: PlayerId,
    source_card: CardDefId,
) {
    let defender = opponent(attacker);
    state.players[defender as usize]
        .modifiers
        .push(TimedModifier {
            kind: ModifierKind::CannotPlayItems,
            expiry: Expiry::EndOfTurn {
                player: defender,
                turns_remaining: 1,
            },
            source_card,
        });
}

/// Primitive 21: Discard up to `max_count` Basic Energies from own Pokémon in play, then deal `per_energy_dmg * count` (Raging Bolt ex).
#[inline]
pub fn discard_basic_energy_for_damage(
    state: &mut GameState,
    attacker: PlayerId,
    max_count: u8,
    per_energy_dmg: u16,
) {
    state.step_ctx.reset();
    state.pending.push(PendingStep::DealAccumulatedDamage {
        attacker,
        base: 0,
        per_count: per_energy_dmg,
    });
    state.pending.push(PendingStep::DiscardBasicEnergyFromPlay {
        player: attacker,
        remaining: max_count,
    });
}

/// Primitive 22: Snipe any opponent Pokémon (Active or Bench) for `damage` via Layer 2 PutDamage (Scream Tail).
#[inline]
pub fn snipe_any_target(state: &mut GameState, attacker: PlayerId, damage: u16) {
    state.pending.push(PendingStep::SnipeChooseTarget {
        attacker,
        target_player: opponent(attacker),
        damage,
        bench_only: false,
        per_damage_counter: 0,
        target_filter: None,
    });
}

/// Interactive bench-only snipe (for "also does X damage to 1 of your
/// opponent's Benched Pokémon").
#[inline]
pub fn snipe_bench_target(state: &mut GameState, attacker: PlayerId, damage: u16) {
    state.pending.push(PendingStep::SnipeChooseTarget {
        attacker,
        target_player: opponent(attacker),
        damage,
        bench_only: true,
        per_damage_counter: 0,
        target_filter: None,
    });
}

/// Interactive bench-only snipe whose damage is `per_counter` for each damage
/// counter already on the chosen Benched Pokémon.
#[inline]
pub fn snipe_bench_per_counter(state: &mut GameState, attacker: PlayerId, per_counter: u16) {
    state.pending.push(PendingStep::SnipeChooseTarget {
        attacker,
        target_player: opponent(attacker),
        damage: 0,
        bench_only: true,
        per_damage_counter: per_counter,
        target_filter: None,
    });
}

/// Interactive bench-only snipe restricted to targets matching `filter`.
#[inline]
pub fn snipe_bench_filtered(
    state: &mut GameState,
    attacker: PlayerId,
    damage: u16,
    filter: CardFilter,
) {
    state.pending.push(PendingStep::SnipeChooseTarget {
        attacker,
        target_player: opponent(attacker),
        damage,
        bench_only: true,
        per_damage_counter: 0,
        target_filter: Some(filter),
    });
}

/// Reveal the top `look_count` cards of the opponent's deck and let the chooser
/// put matching Basic Pokémon onto the opponent's Bench (Sableye / Accompanying
/// Flute). Returns `true` when the prompt was pushed.
#[inline]
pub fn opponent_top_to_bench(
    state: &mut GameState,
    chooser: PlayerId,
    look_count: u8,
    filter: CardFilter,
) -> bool {
    let owner = opponent(chooser);
    if state.players[owner as usize].deck.is_empty() {
        return false;
    }
    state.pending.push(PendingStep::OpponentTopToBench {
        chooser,
        owner,
        look_count,
        remaining: look_count,
        filter,
    });
    true
}
