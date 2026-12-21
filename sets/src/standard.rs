//! Standard format card database and zero-allocation script dispatch.

use ct_core::cards::{CardDef, ScriptHooks, card_def, register_card_db};
use ct_core::effect::{get_slot, get_slot_mut, matches_card_filter, matches_slot_filter, query_max_hp};
use ct_core::pending::{CardFilter, SlotFilter};
use ct_core::state::GameState;
use ct_core::types::{
    CardDefId, CardFlags, EnergyType, EventMask, MAX_BENCH, MAX_SLOTS, PlayerId, SlotRef, Stage, ZoneMask,
    opponent,
};

use crate::generated_cards::*;
use crate::primitives;

// Once-per-turn player-wide ability flags (bits in `PlayerState.once_per_turn_flags`)
const FLAG_QUICK_SEARCH: u16 = 1 << 0;
const FLAG_FLIP_THE_SCRIPT: u16 = 1 << 1;
const FLAG_RESTART: u16 = 1 << 2;
const FLAG_SQUAWK_AND_SEIZE: u16 = 1 << 3;

const fn build_standard_cards() -> [CardDef; NUM_STANDARD_CARDS] {
    let mut cards = build_raw_standard_cards();
    crate::scripts::patch_all_scripts(&mut cards);

    // Mark scripted Trainers (including 5 flagship ACE SPECs)
    let trainer_scripts: [CardDefId; 28] = [
        CARD_BUDDY_BUDDY_POFFIN,
        CARD_NEST_BALL,
        CARD_ULTRA_BALL,
        CARD_RARE_CANDY,
        CARD_SUPER_ROD,
        CARD_NIGHT_STRETCHER,
        CARD_EARTHEN_VESSEL,
        CARD_ENERGY_RETRIEVAL,
        CARD_SWITCH,
        CARD_COUNTER_CATCHER,
        CARD_IONO,
        CARD_PROFESSORS_RESEARCH,
        CARD_BOSS_ORDERS,
        CARD_ARVEN,
        CARD_JUDGE,
        CARD_PROFESSOR_SADAS_VITALITY,
        CARD_BRAVERY_CHARM,
        CARD_DEFIANCE_BAND,
        CARD_RESCUE_BOARD,
        CARD_AREA_ZERO_UNDERDEPTHS,
        CARD_ARTAZON,
        CARD_JAMMING_TOWER,
        CARD_MESAGOZA,
        CARD_PRIME_CATCHER,
        CARD_UNFAIR_STAMP,
        CARD_SECRET_BOX,
        CARD_HEROS_CAPE,
        CARD_SPARKLING_CRYSTAL,
    ];
    let mut i = 0;
    while i < trainer_scripts.len() {
        let id = trainer_scripts[i];
        cards[id as usize].script = id;
        i += 1;
    }

    // Ensure IS_ACE_SPEC flag on all 5 scripted ACE SPECs
    let ace_specs: [CardDefId; 5] = [
        CARD_PRIME_CATCHER,
        CARD_UNFAIR_STAMP,
        CARD_SECRET_BOX,
        CARD_HEROS_CAPE,
        CARD_SPARKLING_CRYSTAL,
    ];
    let mut a = 0;
    while a < ace_specs.len() {
        let id = ace_specs[a];
        cards[id as usize].flags = cards[id as usize].flags.union(CardFlags::IS_ACE_SPEC);
        a += 1;
    }

    // Stadium event masks
    cards[CARD_AREA_ZERO_UNDERDEPTHS as usize].listens = EventMask::CHECK_BENCH_LIMIT;
    cards[CARD_AREA_ZERO_UNDERDEPTHS as usize].zones = ZoneMask::STADIUM;

    // Mark scripted Pokémon, flags, and abilities
    // Charizard ex (OBF 125)
    cards[CARD_CHARIZARD_EX_OBF as usize].script = CARD_CHARIZARD_EX_OBF;
    cards[CARD_CHARIZARD_EX_OBF as usize].flags = cards[CARD_CHARIZARD_EX_OBF as usize]
        .flags
        .union(CardFlags::HAS_ON_EVOLVE_ABILITY)
        .union(CardFlags::IS_TERA);

    // Pidgeot ex (OBF 164)
    cards[CARD_PIDGEOT_EX_OBF as usize].script = CARD_PIDGEOT_EX_OBF;
    cards[CARD_PIDGEOT_EX_OBF as usize].flags = cards[CARD_PIDGEOT_EX_OBF as usize]
        .flags
        .union(CardFlags::HAS_ACTIVE_ABILITY);

    // Dusclops / Dusknoir (SFA 19, 20)
    cards[CARD_DUSCLOPS_SFA as usize].script = CARD_DUSCLOPS_SFA;
    cards[CARD_DUSCLOPS_SFA as usize].flags = cards[CARD_DUSCLOPS_SFA as usize]
        .flags
        .union(CardFlags::HAS_ACTIVE_ABILITY);
    cards[CARD_DUSKNOIR_SFA as usize].script = CARD_DUSKNOIR_SFA;
    cards[CARD_DUSKNOIR_SFA as usize].flags = cards[CARD_DUSKNOIR_SFA as usize]
        .flags
        .union(CardFlags::HAS_ACTIVE_ABILITY);

    // Drakloak (TWM 129) & Dragapult ex (TWM 130)
    cards[CARD_DRAKLOAK_TWM as usize].script = CARD_DRAKLOAK_TWM;
    cards[CARD_DRAKLOAK_TWM as usize].flags = cards[CARD_DRAKLOAK_TWM as usize]
        .flags
        .union(CardFlags::HAS_ACTIVE_ABILITY);
    cards[CARD_DRAGAPULT_EX_TWM as usize].script = CARD_DRAGAPULT_EX_TWM;
    cards[CARD_DRAGAPULT_EX_TWM as usize].flags = cards[CARD_DRAGAPULT_EX_TWM as usize]
        .flags
        .union(CardFlags::IS_TERA);

    // Hawlucha (SVI 118)
    cards[CARD_HAWLUCHA_SVI as usize].script = CARD_HAWLUCHA_SVI;
    cards[CARD_HAWLUCHA_SVI as usize].flags = cards[CARD_HAWLUCHA_SVI as usize]
        .flags
        .union(CardFlags::HAS_ON_BENCH_ABILITY);

    // Budew (PRE 4)
    cards[CARD_BUDEW_PRE as usize].script = CARD_BUDEW_PRE;

    // Fezandipiti ex (SFA 38)
    cards[CARD_FEZANDIPITI_EX_SFA as usize].script = CARD_FEZANDIPITI_EX_SFA;
    cards[CARD_FEZANDIPITI_EX_SFA as usize].flags = cards[CARD_FEZANDIPITI_EX_SFA as usize]
        .flags
        .union(CardFlags::HAS_ACTIVE_ABILITY);

    // Mew ex (MEW 151)
    cards[CARD_MEW_EX_MEW as usize].script = CARD_MEW_EX_MEW;
    cards[CARD_MEW_EX_MEW as usize].flags = cards[CARD_MEW_EX_MEW as usize]
        .flags
        .union(CardFlags::HAS_ACTIVE_ABILITY);

    // Cleffa (OBF 80)
    cards[CARD_CLEFFA_OBF as usize].script = CARD_CLEFFA_OBF;

    // Klefki (SVI 96) — Ability Lock
    cards[CARD_KLEFKI_SVI as usize].script = CARD_KLEFKI_SVI;
    cards[CARD_KLEFKI_SVI as usize].flags = cards[CARD_KLEFKI_SVI as usize]
        .flags
        .union(CardFlags::IS_ABILITY_LOCKER);

    // Iron Thorns ex (TWM 77) — Future + Ability Lock
    cards[CARD_IRON_THORNS_EX_TWM as usize].script = CARD_IRON_THORNS_EX_TWM;
    cards[CARD_IRON_THORNS_EX_TWM as usize].flags = cards[CARD_IRON_THORNS_EX_TWM as usize]
        .flags
        .union(CardFlags::IS_FUTURE)
        .union(CardFlags::IS_ABILITY_LOCKER);

    // Raging Bolt ex (TEF 123) — Ancient
    cards[CARD_RAGING_BOLT_EX_TEF as usize].script = CARD_RAGING_BOLT_EX_TEF;
    cards[CARD_RAGING_BOLT_EX_TEF as usize].flags = cards[CARD_RAGING_BOLT_EX_TEF as usize]
        .flags
        .union(CardFlags::IS_ANCIENT);

    // Charmander (OBF 26) — Heat Tackle 30 + 10 self-recoil
    cards[CARD_CHARMANDER_OBF as usize].script = CARD_CHARMANDER_OBF;

    // Slither Wing (PAR 107) — Ancient + Stomp Off / Burning Turbulence
    cards[CARD_SLITHER_WING_PAR as usize].script = CARD_SLITHER_WING_PAR;
    cards[CARD_SLITHER_WING_PAR as usize].flags = cards[CARD_SLITHER_WING_PAR as usize]
        .flags
        .union(CardFlags::IS_ANCIENT);

    // Teal Mask Ogerpon ex (TWM 25) — Tera + Active Ability
    cards[CARD_TEAL_MASK_OGERPON_EX_TWM as usize].script = CARD_TEAL_MASK_OGERPON_EX_TWM;
    cards[CARD_TEAL_MASK_OGERPON_EX_TWM as usize].flags =
        cards[CARD_TEAL_MASK_OGERPON_EX_TWM as usize]
            .flags
            .union(CardFlags::IS_TERA)
            .union(CardFlags::HAS_ACTIVE_ABILITY);

    // Squawkabilly ex (PAL 169)
    cards[CARD_SQUAWKABILLY_EX_PAL as usize].script = CARD_SQUAWKABILLY_EX_PAL;
    cards[CARD_SQUAWKABILLY_EX_PAL as usize].flags = cards[CARD_SQUAWKABILLY_EX_PAL as usize]
        .flags
        .union(CardFlags::HAS_ACTIVE_ABILITY);

    // Gardevoir ex (SVI 86)
    cards[CARD_GARDEVOIR_EX_SVI as usize].script = CARD_GARDEVOIR_EX_SVI;
    cards[CARD_GARDEVOIR_EX_SVI as usize].flags = cards[CARD_GARDEVOIR_EX_SVI as usize]
        .flags
        .union(CardFlags::HAS_ACTIVE_ABILITY);

    // Drifloon (SVI 89)
    cards[CARD_DRIFLOON_SVI as usize].script = CARD_DRIFLOON_SVI;

    // Scream Tail (PAR 86) — Ancient
    cards[CARD_SCREAM_TAIL_PAR as usize].script = CARD_SCREAM_TAIL_PAR;
    cards[CARD_SCREAM_TAIL_PAR as usize].flags = cards[CARD_SCREAM_TAIL_PAR as usize]
        .flags
        .union(CardFlags::IS_ANCIENT);

    // Munkidori (TWM 95)
    cards[CARD_MUNKIDORI_TWM as usize].script = CARD_MUNKIDORI_TWM;
    cards[CARD_MUNKIDORI_TWM as usize].flags = cards[CARD_MUNKIDORI_TWM as usize]
        .flags
        .union(CardFlags::HAS_ACTIVE_ABILITY);

    cards
}

pub static STANDARD_CARDS: [CardDef; NUM_STANDARD_CARDS] = build_standard_cards();

pub static STANDARD_HOOKS: ScriptHooks = ScriptHooks {
    can_play_trainer,
    play_trainer,
    can_use_ability,
    use_ability,
    on_evolve,
    on_bench,
    can_use_stadium,
    use_stadium,
    execute_attack,
    query_max_hp: hook_query_max_hp,
    query_bench_limit: hook_query_bench_limit,
    query_retreat_cost: hook_query_retreat_cost,
    query_attack_cost: crate::scripts::query_attack_cost,
    query_cannot_play_items: crate::scripts::query_cannot_play_items,
    query_can_evolve: crate::scripts::query_can_evolve,
    query_can_use_attack: crate::scripts::query_can_use_attack,
    query_condition_immune: crate::scripts::query_condition_immune,
    on_bench_placed: crate::scripts::on_bench_placed,
    on_switch: crate::scripts::on_switch,
    query_weakness: crate::scripts::query_weakness,
    query_prevent_counter_placement: crate::scripts::query_prevent_counter_placement,
    query_cannot_play_ace_spec: crate::scripts::query_cannot_play_ace_spec,
    on_incoming_damage_final: crate::scripts::on_incoming_damage_final,
    query_attack_extra_type: crate::scripts::query_attack_extra_type,
    query_cannot_return_pokemon_to_hand: crate::scripts::query_cannot_return_pokemon_to_hand,
    query_prevent_attack_effects: crate::scripts::query_prevent_attack_effects,
    query_use_previous_attacks: crate::scripts::query_use_previous_attacks,
    query_prevent_deck_discard: crate::scripts::query_prevent_deck_discard,
    query_outgoing_damage_bonus: hook_query_outgoing_damage_bonus,
    query_incoming_damage: crate::scripts::query_incoming_damage,
    on_after_damage: crate::scripts::on_after_damage,
    query_special_energy: crate::scripts::query_special_energy,
    on_energy_attached: crate::scripts::on_energy_attached,
    query_ko_prize_delta: crate::scripts::special_mechanics::query_ko_prize_delta,
    on_before_ko: crate::scripts::special_mechanics::on_before_ko,
    query_tm_attack_cost: crate::scripts::special_mechanics::query_tm_attack_cost,
    execute_tm_attack: crate::scripts::special_mechanics::execute_tm_attack,
    query_ability_locked: hook_query_ability_locked,
    query_heal_amount: crate::scripts::query_heal_amount,
    on_end_turn: crate::scripts::on_end_turn,
    on_checkup: crate::scripts::on_checkup,
    can_rare_candy_evolve: hook_can_rare_candy_evolve,
};

/// Register the Standard card database and script hooks with `ct-core`.
pub fn init_standard() {
    register_card_db(&STANDARD_CARDS, Some(STANDARD_HOOKS));
}

/// Record a script-hook activation when the `coverage` feature is enabled.
///
/// Only cards with a real script (`card_def(def_id).script != 0`) are counted;
/// the wrappers are also entered for script-less cards on some paths. With the
/// feature off this inlines to nothing, so default builds pay no cost.
#[inline]
fn note_script_activation(kind: crate::coverage::HookKind, def_id: CardDefId) {
    #[cfg(feature = "coverage")]
    {
        if card_def(def_id).script != 0 {
            crate::coverage::record(kind, def_id);
        }
    }
    #[cfg(not(feature = "coverage"))]
    {
        let _ = (kind, def_id);
    }
}

#[inline]
fn tools_blocked_by_stadium(state: &GameState) -> bool {
    if let Some((_, stad_inst)) = state.stadium {
        return state.cards[stad_inst as usize].def_id == CARD_JAMMING_TOWER;
    }
    false
}

#[inline]
fn slot_has_tool(state: &GameState, owner: PlayerId, slot: SlotRef, tool_def: CardDefId) -> bool {
    if tools_blocked_by_stadium(state) {
        return false;
    }
    get_slot(state, owner, slot)
        .tools
        .as_slice()
        .iter()
        .any(|&t| state.cards[t as usize].def_id == tool_def)
}

#[inline]
fn player_has_discard_match(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    state.players[player as usize]
        .discard
        .as_slice()
        .iter()
        .any(|&c| matches_card_filter(state.cards[c as usize].def_id, filter))
}

#[inline]
fn player_has_slot_match(state: &GameState, player: PlayerId, filter: SlotFilter) -> bool {
    (0..MAX_SLOTS).any(|s| {
        matches_slot_filter(state, player, SlotRef::from_index(s).unwrap(), filter)
    })
}

#[inline]
fn player_has_tera_in_play(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_SLOTS).any(|s| {
        let slot = get_slot(state, player, SlotRef::from_index(s).unwrap());
        if let Some(top) = slot.top_card() {
            card_def(state.cards[top as usize].def_id)
                .flags
                .contains(CardFlags::IS_TERA)
        } else {
            false
        }
    })
}

fn hook_can_rare_candy_evolve(_state: &GameState, basic_def: CardDefId, stage2_def: CardDefId) -> bool {
    let b_name = card_def(basic_def).name_id;
    let s2 = card_def(stage2_def);
    if s2.stage != Stage::Stage2 {
        return false;
    }
    // Zero-string matching via static name_id evolution lines for meta Stage 2s
    let b_char = card_def(CARD_CHARMANDER_OBF).name_id;
    let b_pidg = card_def(CARD_PIDGEY_OBF).name_id;
    let b_dusk = card_def(CARD_DUSKULL_SFA).name_id;
    let b_dree = card_def(CARD_DREEPY_TWM).name_id;
    let b_ralt = card_def(CARD_RALTS_SVI).name_id;

    if b_name == b_char && stage2_def == CARD_CHARIZARD_EX_OBF {
        return true;
    }
    if b_name == b_pidg && stage2_def == CARD_PIDGEOT_EX_OBF {
        return true;
    }
    if b_name == b_dusk && stage2_def == CARD_DUSKNOIR_SFA {
        return true;
    }
    if b_name == b_dree && stage2_def == CARD_DRAGAPULT_EX_TWM {
        return true;
    }
    if b_name == b_ralt && stage2_def == CARD_GARDEVOIR_EX_SVI {
        return true;
    }
    false
}

fn can_play_trainer(state: &GameState, player: PlayerId, def_id: CardDefId) -> bool {
    let pl = &state.players[player as usize];
    let opp = &state.players[opponent(player) as usize];

    match def_id {
        CARD_BUDDY_BUDDY_POFFIN | CARD_NEST_BALL => {
            pl.first_empty_bench().is_some() && !pl.deck.is_empty()
        }
        CARD_ULTRA_BALL => pl.hand.len() >= 3 && !pl.deck.is_empty(),
        CARD_RARE_CANDY => {
            state.turn > 2
                && player_has_slot_match(state, player, SlotFilter::BasicEligibleForRareCandy)
        }
        CARD_SUPER_ROD | CARD_NIGHT_STRETCHER => {
            player_has_discard_match(state, player, CardFilter::PokemonOrBasicEnergy)
        }
        CARD_EARTHEN_VESSEL => pl.hand.len() >= 2 && !pl.deck.is_empty(),
        CARD_ENERGY_RETRIEVAL => {
            player_has_discard_match(state, player, CardFilter::BasicEnergy)
        }
        CARD_SWITCH => pl.bench_count() > 0,
        CARD_COUNTER_CATCHER => {
            pl.prizes_left() > opp.prizes_left() && opp.bench_count() > 0
        }
        CARD_PRIME_CATCHER => opp.bench_count() > 0,
        CARD_UNFAIR_STAMP => pl.last_ko_turn > 0 && pl.last_ko_turn + 1 == state.turn,
        CARD_SECRET_BOX => pl.hand.len() >= 4 && !pl.deck.is_empty(),
        CARD_IONO | CARD_JUDGE => {
            !pl.hand.is_empty() || !pl.deck.is_empty() || !opp.hand.is_empty() || !opp.deck.is_empty()
        }
        CARD_PROFESSORS_RESEARCH => !pl.deck.is_empty() || pl.hand.len() > 1,
        CARD_BOSS_ORDERS => opp.bench_count() > 0,
        CARD_ARVEN => !pl.deck.is_empty(),
        CARD_PROFESSOR_SADAS_VITALITY => {
            player_has_slot_match(state, player, SlotFilter::HasFlag(CardFlags::IS_ANCIENT))
                && player_has_discard_match(state, player, CardFilter::BasicEnergy)
        }
        _ => crate::scripts::can_play_trainer(state, player, def_id).unwrap_or(true),
    }
}

fn play_trainer(state: &mut GameState, player: PlayerId, def_id: CardDefId) {
    note_script_activation(crate::coverage::HookKind::Trainer, def_id);
    match def_id {
        CARD_BUDDY_BUDDY_POFFIN => {
            primitives::search_deck_to_bench(
                state,
                player,
                CardFilter::BasicPokemonMaxHp(70),
                2,
                true,
            );
        }
        CARD_NEST_BALL => {
            primitives::search_deck_to_bench(state, player, CardFilter::BasicPokemon, 1, true);
        }
        CARD_ULTRA_BALL => {
            primitives::discard_hand_then_search_deck(
                state,
                player,
                2,
                CardFilter::AnyPokemon,
                1,
                true,
            );
        }
        CARD_RARE_CANDY => {
            primitives::rare_candy_evolve(state, player);
        }
        CARD_SUPER_ROD => {
            primitives::shuffle_from_discard_to_deck(
                state,
                player,
                CardFilter::PokemonOrBasicEnergy,
                3,
            );
        }
        CARD_NIGHT_STRETCHER => {
            primitives::recover_from_discard_to_hand(
                state,
                player,
                CardFilter::PokemonOrBasicEnergy,
                1,
                false,
            );
        }
        CARD_EARTHEN_VESSEL => {
            primitives::discard_hand_then_search_deck(
                state,
                player,
                1,
                CardFilter::BasicEnergy,
                2,
                true,
            );
        }
        CARD_ENERGY_RETRIEVAL => {
            primitives::recover_from_discard_to_hand(
                state,
                player,
                CardFilter::BasicEnergy,
                2,
                true,
            );
        }
        CARD_SWITCH => {
            primitives::switch_self(state, player);
        }
        CARD_COUNTER_CATCHER | CARD_BOSS_ORDERS => {
            primitives::gust_switch_opponent(state, player);
        }
        CARD_PRIME_CATCHER => {
            // LIFO: switch self AFTER gusting opponent (if player has a Benched Pokémon)
            if state.players[player as usize].bench_count() > 0 {
                primitives::switch_self(state, player);
            }
            primitives::gust_switch_opponent(state, player);
        }
        CARD_UNFAIR_STAMP => {
            let opp = opponent(player);
            primitives::shuffle_hand_and_draw(state, opp, 2);
            primitives::shuffle_hand_and_draw(state, player, 5);
        }
        CARD_SECRET_BOX => {
            // LIFO: Discard 3 from hand -> Search Item -> Tool -> Supporter -> Stadium
            primitives::search_deck_to_hand(state, player, CardFilter::Stadium, 1, true);
            primitives::search_deck_to_hand(state, player, CardFilter::Supporter, 1, true);
            primitives::search_deck_to_hand(state, player, CardFilter::Tool, 1, true);
            primitives::search_deck_to_hand(state, player, CardFilter::Item, 1, true);
            state
                .pending
                .push(ct_core::pending::PendingStep::DiscardHand {
                    player,
                    remaining: 3,
                });
        }
        CARD_IONO => {
            primitives::both_bottom_hand_and_draw_prizes(state, player);
        }
        CARD_JUDGE => {
            primitives::both_shuffle_hand_and_draw(state, player, 4);
        }
        CARD_PROFESSORS_RESEARCH => {
            primitives::discard_hand_and_draw(state, player, 7);
        }
        CARD_ARVEN => {
            // LIFO: Tool search runs after Item search
            primitives::search_deck_to_hand(state, player, CardFilter::Tool, 1, true);
            primitives::search_deck_to_hand(state, player, CardFilter::Item, 1, true);
        }
        CARD_PROFESSOR_SADAS_VITALITY => {
            primitives::accelerate_energy_from_discard(
                state,
                player,
                CardFilter::BasicEnergy,
                SlotFilter::HasFlag(CardFlags::IS_ANCIENT),
                2,
                0,
                3,
                true,
            );
        }
        _ => {
            crate::scripts::play_trainer(state, player, def_id);
        }
    }
}

fn can_use_ability(state: &GameState, player: PlayerId, slot: SlotRef, def_id: CardDefId) -> bool {
    let pl = &state.players[player as usize];
    let p_slot = get_slot(state, player, slot);

    match def_id {
        CARD_PIDGEOT_EX_OBF => {
            (pl.once_per_turn_flags & FLAG_QUICK_SEARCH) == 0 && !pl.deck.is_empty()
        }
        CARD_DUSCLOPS_SFA | CARD_DUSKNOIR_SFA => {
            // Avoid self-wiping if it's the only Pokémon in play? Legal in PTCG, SBA handles win/loss.
            true
        }
        CARD_DRAKLOAK_TWM => p_slot.ability_used_turn != state.turn && !pl.deck.is_empty(),
        CARD_FEZANDIPITI_EX_SFA => {
            (pl.once_per_turn_flags & FLAG_FLIP_THE_SCRIPT) == 0
                && pl.last_ko_turn > 0
                && pl.last_ko_turn + 1 == state.turn
                && !pl.deck.is_empty()
        }
        CARD_MEW_EX_MEW => {
            (pl.once_per_turn_flags & FLAG_RESTART) == 0
                && pl.hand.len() < 3
                && !pl.deck.is_empty()
        }
        CARD_TEAL_MASK_OGERPON_EX_TWM => {
            p_slot.ability_used_turn != state.turn
                && pl.hand.as_slice().iter().any(|&c| {
                    matches_card_filter(
                        state.cards[c as usize].def_id,
                        CardFilter::BasicEnergyOfType(EnergyType::Grass),
                    )
                })
        }
        CARD_SQUAWKABILLY_EX_PAL => {
            state.turn <= 2 && (pl.once_per_turn_flags & FLAG_SQUAWK_AND_SEIZE) == 0
        }
        CARD_GARDEVOIR_EX_SVI => {
            if !player_has_discard_match(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Psychic),
            ) {
                return false;
            }
            // Official rule: can only attach to a Psychic Pokémon that won't be KO'd by 20 damage
            (0..MAX_SLOTS).any(|s| {
                let sref = SlotRef::from_index(s).unwrap();
                if matches_slot_filter(state, player, sref, SlotFilter::IsType(EnergyType::Psychic))
                {
                    let sl = get_slot(state, player, sref);
                    sl.damage + 20 < query_max_hp(state, player, sref)
                } else {
                    false
                }
            })
        }
        CARD_MUNKIDORI_TWM => {
            if p_slot.ability_used_turn == state.turn {
                return false;
            }
            let has_dark = p_slot.energies.as_slice().iter().any(|&e| {
                card_def(state.cards[e as usize].def_id).energy_type == EnergyType::Darkness
            });
            has_dark && player_has_slot_match(state, player, SlotFilter::HasDamage)
        }
        _ => crate::scripts::can_use_ability(state, player, slot, def_id),
    }
}

fn use_ability(state: &mut GameState, player: PlayerId, slot: SlotRef, def_id: CardDefId) {
    note_script_activation(crate::coverage::HookKind::Ability, def_id);
    let cur_turn = state.turn;
    match def_id {
        CARD_PIDGEOT_EX_OBF => {
            state.players[player as usize].once_per_turn_flags |= FLAG_QUICK_SEARCH;
            primitives::search_deck_to_hand(state, player, CardFilter::Any, 1, true);
        }
        CARD_DUSCLOPS_SFA => {
            let max_hp = query_max_hp(state, player, slot);
            get_slot_mut(state, player, slot).damage = max_hp;
            primitives::place_damage_counters(state, player, opponent(player), 5, false);
        }
        CARD_DUSKNOIR_SFA => {
            let max_hp = query_max_hp(state, player, slot);
            get_slot_mut(state, player, slot).damage = max_hp;
            primitives::place_damage_counters(state, player, opponent(player), 13, false);
        }
        CARD_DRAKLOAK_TWM => {
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::look_top_deck_and_pick(state, player, 2);
        }
        CARD_FEZANDIPITI_EX_SFA => {
            state.players[player as usize].once_per_turn_flags |= FLAG_FLIP_THE_SCRIPT;
            primitives::draw_cards(state, player, 3);
        }
        CARD_MEW_EX_MEW => {
            state.players[player as usize].once_per_turn_flags |= FLAG_RESTART;
            primitives::draw_up_to(state, player, 3);
        }
        CARD_TEAL_MASK_OGERPON_EX_TWM => {
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            // Attach first Basic Grass Energy from hand to this Ogerpon, then draw 1
            let mut grass_idx = None;
            for (i, &c) in state.players[player as usize]
                .hand
                .as_slice()
                .iter()
                .enumerate()
            {
                if matches_card_filter(
                    state.cards[c as usize].def_id,
                    CardFilter::BasicEnergyOfType(EnergyType::Grass),
                ) {
                    grass_idx = Some(i);
                    break;
                }
            }
            if let Some(h_idx) = grass_idx {
                let card = state.players[player as usize].hand.remove_at(h_idx).unwrap();
                get_slot_mut(state, player, slot).energies.push(card);
                primitives::draw_cards(state, player, 1);
            }
        }
        CARD_SQUAWKABILLY_EX_PAL => {
            state.players[player as usize].once_per_turn_flags |= FLAG_SQUAWK_AND_SEIZE;
            primitives::discard_hand_and_draw(state, player, 6);
        }
        CARD_GARDEVOIR_EX_SVI => {
            primitives::accelerate_energy_from_discard(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Psychic),
                SlotFilter::IsType(EnergyType::Psychic),
                1,
                2,
                0,
                false,
            );
        }
        CARD_MUNKIDORI_TWM => {
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::move_damage_counters(state, player, 3);
        }
        _ => {
            crate::scripts::use_ability(state, player, slot, def_id);
        }
    }
}

fn on_evolve(state: &mut GameState, player: PlayerId, slot: SlotRef, def_id: CardDefId) {
    note_script_activation(crate::coverage::HookKind::Evolve, def_id);
    if def_id == CARD_CHARIZARD_EX_OBF && !state.players[player as usize].deck.is_empty() {
        primitives::search_deck_and_attach(
            state,
            player,
            CardFilter::BasicEnergyOfType(EnergyType::Fire),
            SlotFilter::Any,
            3,
            true,
        );
        return;
    }
    crate::scripts::on_evolve(state, player, slot, def_id);
}

fn on_bench(state: &mut GameState, player: PlayerId, slot: SlotRef, def_id: CardDefId) {
    note_script_activation(crate::coverage::HookKind::Bench, def_id);
    if def_id == CARD_HAWLUCHA_SVI && state.players[opponent(player) as usize].bench_count() > 0 {
        primitives::place_damage_counters(state, player, opponent(player), 2, true);
        return;
    }
    crate::scripts::on_bench(state, player, slot, def_id);
}

fn can_use_stadium(state: &GameState, player: PlayerId, def_id: CardDefId) -> bool {
    let pl = &state.players[player as usize];
    match def_id {
        CARD_ARTAZON => pl.first_empty_bench().is_some() && !pl.deck.is_empty(),
        _ => crate::scripts::can_use_stadium(state, player, def_id),
    }
}

fn use_stadium(state: &mut GameState, player: PlayerId, def_id: CardDefId) {
    note_script_activation(crate::coverage::HookKind::Stadium, def_id);
    if def_id == CARD_ARTAZON {
        primitives::search_deck_to_bench(state, player, CardFilter::BasicNonRuleBox, 1, true);
        return;
    }
    crate::scripts::use_stadium(state, player, def_id);
}

fn execute_attack(
    state: &mut GameState,
    attacker: PlayerId,
    def_id: CardDefId,
    attack_idx: usize,
) -> bool {
    note_script_activation(crate::coverage::HookKind::Attack, def_id);
    let defender = opponent(attacker);
    match (def_id, attack_idx) {
        (CARD_CHARMANDER_OBF, 0) => {
            // Heat Tackle: 30 damage + 10 damage to itself
            state.deal_active_damage(attacker, 30);
            state.players[attacker as usize].active.damage = state.players[attacker as usize]
                .active
                .damage
                .saturating_add(10);
            true
        }
        (CARD_SLITHER_WING_PAR, 0) => {
            // Stomp Off: discard the top card of opponent's deck
            if let Some(c) = state.players[defender as usize].deck.pop() {
                state.players[defender as usize].discard.push(c);
            }
            true
        }
        (CARD_SLITHER_WING_PAR, 1) => {
            // Burning Turbulence: 120 dmg + 90 self-recoil + Burn defender
            state.deal_active_damage(attacker, 120);
            state.players[attacker as usize].active.damage = state.players[attacker as usize]
                .active
                .damage
                .saturating_add(90);
            state.players[defender as usize]
                .active
                .conditions
                .apply(ct_core::types::SpecialConditions::BURNED);
            true
        }
        (CARD_CHARIZARD_EX_OBF, 0) => {
            // Burning Darkness: 180 + 30 per Prize opponent has taken
            let opp_taken = (6usize).saturating_sub(state.players[defender as usize].prizes_left());
            let dmg = 180u16.saturating_add((opp_taken as u16) * 30);
            state.deal_active_damage(attacker, dmg);
            true
        }
        (CARD_DRAGAPULT_EX_TWM, 1) => {
            // Phantom Dive: 200 Active + 6 damage counters on opponent's Bench
            state.deal_active_damage(attacker, 200);
            if state.players[defender as usize].bench_count() > 0 {
                primitives::place_damage_counters(state, attacker, defender, 6, true);
            }
            true
        }
        (CARD_BUDEW_PRE, 0) => {
            // Itchy Pollen: 10 + Item Lock next turn
            state.deal_active_damage(attacker, 10);
            primitives::apply_item_lock_next_turn(state, attacker, def_id);
            true
        }
        (CARD_CLEFFA_OBF, 0) => {
            // Grasping Draw: draw until 7 cards in hand
            primitives::draw_up_to(state, attacker, 7);
            true
        }
        (CARD_RAGING_BOLT_EX_TEF, 0) => {
            // Burst Roar: discard hand and draw 6
            primitives::discard_hand_and_draw(state, attacker, 6);
            true
        }
        (CARD_RAGING_BOLT_EX_TEF, 1) => {
            // Bellowing Thunder: discard any number of Basic Energy from your Pokémon, 70x
            primitives::discard_basic_energy_for_damage(state, attacker, 6, 70);
            true
        }
        (CARD_TEAL_MASK_OGERPON_EX_TWM, 0) => {
            // Myriad Leaf Shower: 30 + 30 for each Energy attached to both Active Pokémon
            let total_e = state.players[attacker as usize].active.energies.len()
                + state.players[defender as usize].active.energies.len();
            let dmg = 30u16.saturating_add((total_e as u16) * 30);
            state.deal_active_damage(attacker, dmg);
            true
        }
        (CARD_DRIFLOON_SVI, 1) => {
            // Balloon Blast: 30x damage counters on this Pokémon
            let counters = state.players[attacker as usize].active.damage / 10;
            state.deal_active_damage(attacker, counters.saturating_mul(30));
            true
        }
        (CARD_SCREAM_TAIL_PAR, 1) => {
            // Roaring Scream: 20x damage counters on self to 1 of opponent's Pokémon (PutDamage)
            let counters = state.players[attacker as usize].active.damage / 10;
            let dmg = counters.saturating_mul(20);
            if dmg > 0 {
                primitives::snipe_any_target(state, attacker, dmg);
            }
            true
        }
        _ => crate::scripts::execute_attack(state, attacker, def_id, attack_idx),
    }
}

fn hook_query_max_hp(state: &GameState, owner: PlayerId, slot: SlotRef, mut hp: u16) -> u16 {
    if let Some(top_id) = get_slot(state, owner, slot).top_card() {
        let def = card_def(state.cards[top_id as usize].def_id);
        if def.stage == Stage::Basic && slot_has_tool(state, owner, slot, CARD_BRAVERY_CHARM) {
            hp = hp.saturating_add(50);
        }
        if slot_has_tool(state, owner, slot, CARD_HEROS_CAPE) {
            hp = hp.saturating_add(100);
        }
    }
    crate::scripts::query_max_hp(state, owner, slot, hp)
}

fn hook_query_bench_limit(state: &GameState, player: PlayerId, mut limit: u8) -> u8 {
    if let Some((_, stad_inst)) = state.stadium {
        if state.cards[stad_inst as usize].def_id == CARD_AREA_ZERO_UNDERDEPTHS
            && player_has_tera_in_play(state, player)
        {
            limit = 8;
        }
    }
    limit
}

fn hook_query_retreat_cost(state: &GameState, player: PlayerId, mut cost: u8) -> u8 {
    if slot_has_tool(state, player, SlotRef::Active, CARD_RESCUE_BOARD) {
        let active = &state.players[player as usize].active;
        let max_hp = query_max_hp(state, player, SlotRef::Active);
        if max_hp.saturating_sub(active.damage) <= 30 {
            return 0;
        }
        cost = cost.saturating_sub(1);
    }
    crate::scripts::query_retreat_cost(state, player, cost)
}

fn hook_query_outgoing_damage_bonus(state: &GameState, attacker: PlayerId, mut bonus: i16) -> i16 {
    let opp = opponent(attacker);
    if slot_has_tool(state, attacker, SlotRef::Active, CARD_DEFIANCE_BAND)
        && state.players[attacker as usize].prizes_left()
            > state.players[opp as usize].prizes_left()
    {
        bonus = bonus.saturating_add(30);
    }
    crate::scripts::query_outgoing_damage_bonus(state, attacker, bonus)
}

fn hook_query_ability_locked(state: &GameState, owner: PlayerId, slot: SlotRef) -> bool {
    let Some(target_top) = get_slot(state, owner, slot).top_card() else {
        return false;
    };
    let target_def = card_def(state.cards[target_top as usize].def_id);

    // Team Rocket's Watchtower: Colorless Pokémon in play have no Abilities.
    if let Some((_, stad_inst)) = state.stadium {
        let stad_def_id = state.cards[stad_inst as usize].def_id;
        if stad_def_id == crate::scripts::tools_stadiums::CARD_ROCKETS_WATCHTOWER
            && target_def.energy_type == EnergyType::Colorless
        {
            return true;
        }
        // Legendary Pyroduct: Evolution Pokémon in play have no Abilities.
        if stad_def_id == crate::scripts::mega_trainers::CARD_LEGENDARY_PYRODUCT
            && target_def.stage != Stage::Basic
        {
            return true;
        }
    }

    // Gastrodon: while it is on either player's Bench, Benched Stage 2
    // Pokémon (both sides) have no Abilities.
    if matches!(slot, SlotRef::Bench(_)) && target_def.stage == Stage::Stage2 {
        for p in 0..2u8 {
            for b in 0..MAX_BENCH {
                let sref = SlotRef::Bench(b as u8);
                if get_slot(state, p, sref)
                    .top_card()
                    .map(|c| state.cards[c as usize].def_id == 1632)
                    .unwrap_or(false)
                {
                    return true;
                }
            }
        }
    }

    for p in 0..2u8 {
        if let Some(act_top) = state.players[p as usize].active.top_card() {
            let act_def = card_def(state.cards[act_top as usize].def_id);
            if !act_def.flags.contains(CardFlags::IS_ABILITY_LOCKER) {
                continue;
            }
            // Klefki: Basic Pokémon in play (except Klefki) have no Abilities
            if act_def.id == CARD_KLEFKI_SVI
                && target_def.stage == Stage::Basic
                && target_def.id != CARD_KLEFKI_SVI
            {
                return true;
            }
            // Iron Thorns ex: Pokémon with a Rule Box (except Future) have no Abilities
            if act_def.id == CARD_IRON_THORNS_EX_TWM
                && target_def.flags.contains(CardFlags::IS_RULE_BOX)
                && !target_def.flags.contains(CardFlags::IS_FUTURE)
            {
                return true;
            }
        }
    }
    crate::scripts::sun_moon::query_ability_locked(state, owner, slot)
}
