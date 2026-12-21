//! Sun & Moon base set (SUM, 2017) card scripts — historical card pilot.
//!
//! This shard implements the 104 SUM functional cards whose effects need
//! hand-written behaviour (abilities, complex attacks, Trainers, Special
//! Energies). Vanilla Pokémon remain pure data and never enter this module.
//!
//! All state mutations go through core `PendingStep` / `ModifierKind` /
//! `ScriptHooks` primitives; dispatch is by integer `CardDefId` only.

#![allow(dead_code)]

use ct_core::cards::{CardDef, card_def};
use ct_core::effect::{
    apply_weakness_resistance, get_slot, get_slot_mut, has_outgoing_attack_bonus, heal_slot,
    matches_card_filter, query_ability_locked as core_query_ability_locked, query_max_hp, query_provided_energy_ext,
    query_retreat_cost as core_query_retreat_cost, resolve_put_damage_hooks,
};
use ct_core::pending::{
    AttachedCardDest, CardFilter, DiscardDest, OptionPurpose, PendingStep, SearchDest, SlotFilter,
    SlotPurpose,
};
use ct_core::state::{Expiry, GameState, ModifierKind, PokemonSlot, TimedModifier};
use ct_core::types::{
    CardDefId, CardFlags, CardKind, EnergyType, MAX_BENCH, MAX_SLOTS, PlayerId, SlotRef,
    SpecialConditions as SC, Stage, opponent,
};

use crate::generated_cards::{CARD_JAMMING_TOWER, NUM_STANDARD_CARDS};
use crate::primitives;

// ---- CardDefId constants for the Sun & Moon base set (SUM) ----
const CATERPIE_SUM: CardDefId = 3229;
const DARTRIX_SUM: CardDefId = 3230;
const TAUROS_GX_SUM: CardDefId = 3231;
const EEVEE_SUM: CardDefId = 3232;
const SPINDA_SUM: CardDefId = 3233;
const LILLIPUP_SUM: CardDefId = 3234;
const HERDIER_SUM: CardDefId = 3235;
const STOUTLAND_SUM: CardDefId = 3236;
const PIKIPEK_SUM: CardDefId = 3237;
const TRUMBEAK_SUM: CardDefId = 3238;
const TOUCANNON_SUM: CardDefId = 3239;
const YUNGOOS_SUM: CardDefId = 3240;
const DECIDUEYE_SUM: CardDefId = 3241;
const GUMSHOOS_GX_SUM: CardDefId = 3242;
const STUFFUL_SUM: CardDefId = 3243;
const BEWEAR_SUM: CardDefId = 3244;
const ORANGURU_SUM: CardDefId = 3245;
const BIG_MALASADA_SUM: CardDefId = 3246;
const DECIDUEYE_GX_SUM: CardDefId = 3247;
const HAU_SUM: CardDefId = 3248;
const ILIMA_SUM: CardDefId = 3249;
const LILLIE_SUM: CardDefId = 3250;
const POISON_BARB_SUM: CardDefId = 3251;
const PROFESSOR_KUKUI_SUM: CardDefId = 3252;
const GRUBBIN_SUM: CardDefId = 3253;
const ROTOM_DEX_SUM: CardDefId = 3254;
const TEAM_SKULL_GRUNT_SUM: CardDefId = 3255;
const TIMER_BALL_SUM: CardDefId = 3256;
const DOUBLE_COLORLESS_ENERGY_SUM: CardDefId = 3257;
const RAINBOW_ENERGY_SUM: CardDefId = 3258;
const LURANTIS_GX_SUM: CardDefId = 3259;
const LAPRAS_GX_SUM: CardDefId = 3260;
const FOMANTIS_SUM: CardDefId = 3261;
const ESPEON_GX_SUM: CardDefId = 3262;
const LUNALA_GX_SUM: CardDefId = 3263;
const UMBREON_GX_SUM: CardDefId = 3264;
const SOLGALEO_GX_SUM: CardDefId = 3265;
const MORELULL_SUM: CardDefId = 3266;
const SHIINOTIC_SUM: CardDefId = 3267;
const BASIC_FAIRY_ENERGY_SUM: CardDefId = 3268;
const BOUNSWEET_SUM: CardDefId = 3269;
const STEENEE_SUM: CardDefId = 3270;
const METAPOD_SUM: CardDefId = 3271;
const TSAREENA_SUM: CardDefId = 3272;
const GROWLITHE_SUM: CardDefId = 3273;
const ARCANINE_SUM: CardDefId = 3274;
const TORKOAL_SUM: CardDefId = 3275;
const LITTEN_SUM: CardDefId = 3276;
const TORRACAT_SUM: CardDefId = 3277;
const INCINEROAR_SUM: CardDefId = 3278;
const INCINEROAR_GX_SUM: CardDefId = 3279;
const PSYDUCK_SUM: CardDefId = 3280;
const GOLDUCK_SUM: CardDefId = 3281;
const BUTTERFREE_SUM: CardDefId = 3282;
const POLIWAG_SUM: CardDefId = 3283;
const POLIWHIRL_SUM: CardDefId = 3284;
const POLIWRATH_SUM: CardDefId = 3285;
const SHELLDER_SUM: CardDefId = 3286;
const CLOYSTER_SUM: CardDefId = 3287;
const CORSOLA_SUM: CardDefId = 3288;
const WINGULL_SUM: CardDefId = 3289;
const PELIPPER_SUM: CardDefId = 3290;
const POPPLIO_SUM: CardDefId = 3291;
const PARAS_SUM: CardDefId = 3292;
const BRIONNE_SUM: CardDefId = 3293;
const PRIMARINA_SUM: CardDefId = 3294;
const PRIMARINA_GX_SUM: CardDefId = 3295;
const CRABOMINABLE_SUM: CardDefId = 3296;
const WISHIWASHI_SUM: CardDefId = 3297;
const DEWPIDER_SUM: CardDefId = 3298;
const ARAQUANID_SUM: CardDefId = 3299;
const PYUKUMUKU_SUM: CardDefId = 3300;
const BRUXISH_SUM: CardDefId = 3301;
const CHINCHOU_SUM: CardDefId = 3302;
const PARASECT_SUM: CardDefId = 3303;
const LANTURN_SUM: CardDefId = 3304;
const CHARJABUG_SUM: CardDefId = 3305;
const VIKAVOLT_SUM: CardDefId = 3306;
const TOGEDEMARU_SUM: CardDefId = 3307;
const ZUBAT_SUM: CardDefId = 3308;
const GOLBAT_SUM: CardDefId = 3309;
const CROBAT_SUM: CardDefId = 3310;
const ALOLAN_GRIMER_SUM: CardDefId = 3311;
const ALOLAN_MUK_SUM: CardDefId = 3312;
const DROWZEE_SUM: CardDefId = 3313;
const PINSIR_SUM: CardDefId = 3314;
const HYPNO_SUM: CardDefId = 3315;
const MAREANIE_SUM: CardDefId = 3316;
const TOXAPEX_SUM: CardDefId = 3317;
const COSMOG_SUM: CardDefId = 3318;
const COSMOEM_SUM: CardDefId = 3319;
const MAKUHITA_SUM: CardDefId = 3320;
const HARIYAMA_SUM: CardDefId = 3321;
const ROGGENROLA_SUM: CardDefId = 3322;
const SURSKIT_SUM: CardDefId = 3323;
const BOLDORE_SUM: CardDefId = 3324;
const GIGALITH_SUM: CardDefId = 3325;
const CRABRAWLER_SUM: CardDefId = 3326;
const PASSIMIAN_SUM: CardDefId = 3327;
const SANDYGAST_SUM: CardDefId = 3328;
const PALOSSAND_SUM: CardDefId = 3329;
const ALOLAN_RATTATA_SUM: CardDefId = 3330;
const ALOLAN_RATICATE_SUM: CardDefId = 3331;
const ALOLAN_MEOWTH_SUM: CardDefId = 3332;
const ALOLAN_PERSIAN_SUM: CardDefId = 3333;
const MASQUERAIN_SUM: CardDefId = 3334;
const CARVANHA_SUM: CardDefId = 3335;
const SHARPEDO_SUM: CardDefId = 3336;
const SANDILE_SUM: CardDefId = 3337;
const KROKOROK_SUM: CardDefId = 3338;
const KROOKODILE_SUM: CardDefId = 3339;
const ALOLAN_DIGLETT_SUM: CardDefId = 3340;
const ALOLAN_DUGTRIO_SUM: CardDefId = 3341;
const SKARMORY_SUM: CardDefId = 3342;
const ROWLET_SUM: CardDefId = 3343;
const SNUBBULL_SUM: CardDefId = 3344;
const GRANBULL_SUM: CardDefId = 3345;
const CUTIEFLY_SUM: CardDefId = 3346;
const RIBOMBEE_SUM: CardDefId = 3347;
const DRATINI_SUM: CardDefId = 3348;
const DRAGONAIR_SUM: CardDefId = 3349;
const DRAGONITE_SUM: CardDefId = 3350;
const SPEAROW_SUM: CardDefId = 3351;
const FEAROW_SUM: CardDefId = 3352;
const KANGASKHAN_SUM: CardDefId = 3353;

/// Every SUM card that requires a script (`script != 0`).
const SCRIPTED_SUM: [CardDefId; 104] = [
    3230, 3231, 3232, 3233, 3234, 3235, 3236, 3239, 3241, 3242, 3244, 3245, 3246, 3247, 3248, 3249,
    3250, 3251, 3252, 3254, 3255, 3256, 3257, 3258, 3259, 3260, 3261, 3262, 3263, 3264, 3265, 3266,
    3267, 3269, 3270, 3271, 3272, 3273, 3274, 3275, 3278, 3279, 3280, 3281, 3282, 3283, 3285, 3287,
    3288, 3289, 3290, 3293, 3294, 3295, 3296, 3297, 3298, 3299, 3300, 3301, 3302, 3303, 3304, 3305,
    3306, 3307, 3308, 3309, 3310, 3311, 3312, 3313, 3314, 3315, 3316, 3317, 3321, 3322, 3324, 3325,
    3327, 3328, 3329, 3331, 3333, 3334, 3335, 3336, 3337, 3338, 3339, 3340, 3341, 3342, 3344, 3345,
    3346, 3347, 3348, 3349, 3350, 3351, 3352, 3353,
];

const ACTIVE_ABILITIES_SUM: [CardDefId; 9] = [
    GUMSHOOS_GX_SUM,
    ORANGURU_SUM,
    DECIDUEYE_GX_SUM,
    LUNALA_GX_SUM,
    SOLGALEO_GX_SUM,
    SHIINOTIC_SUM,
    VIKAVOLT_SUM,
    WISHIWASHI_SUM,
    RIBOMBEE_SUM,
];

const EVOLVE_ABILITIES_SUM: [CardDefId; 2] = [HERDIER_SUM, TSAREENA_SUM];

pub const fn patch(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    let mut i = 0;
    while i < SCRIPTED_SUM.len() {
        let id = SCRIPTED_SUM[i];
        cards[id as usize].script = id;
        i += 1;
    }
    let mut i = 0;
    while i < ACTIVE_ABILITIES_SUM.len() {
        let id = ACTIVE_ABILITIES_SUM[i];
        cards[id as usize].flags = cards[id as usize].flags.union(CardFlags::HAS_ACTIVE_ABILITY);
        i += 1;
    }
    let mut i = 0;
    while i < EVOLVE_ABILITIES_SUM.len() {
        let id = EVOLVE_ABILITIES_SUM[i];
        cards[id as usize].flags = cards[id as usize]
            .flags
            .union(CardFlags::HAS_ON_EVOLVE_ABILITY);
        i += 1;
    }
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

#[inline]
fn top_def(state: &GameState, owner: PlayerId, slot: SlotRef) -> Option<&'static CardDef> {
    get_slot(state, owner, slot)
        .top_card()
        .map(|c| card_def(state.cards[c as usize].def_id))
}

#[inline]
fn opp_active_def(state: &GameState, player: PlayerId) -> Option<&'static CardDef> {
    top_def(state, opponent(player), SlotRef::Active)
}

#[inline]
fn has_def_in_play(state: &GameState, owner: PlayerId, id: CardDefId) -> bool {
    (0..MAX_SLOTS).any(|s| {
        top_def(state, owner, SlotRef::from_index(s).unwrap())
            .map(|d| d.id == id)
            .unwrap_or(false)
    })
}

fn has_def_in_play_either(state: &GameState, id: CardDefId) -> bool {
    has_def_in_play(state, 0, id) || has_def_in_play(state, 1, id)
}

#[inline]
fn add_damage(state: &mut GameState, owner: PlayerId, slot: SlotRef, dmg: u16) {
    let s = get_slot_mut(state, owner, slot);
    s.damage = s.damage.saturating_add(dmg);
}

#[inline]
fn bench_first_occupied(state: &GameState, owner: PlayerId) -> Option<u8> {
    let bench = &state.players[owner as usize].bench;
    (0..MAX_BENCH).find(|&i| !bench[i].is_empty()).map(|i| i as u8)
}

#[inline]
fn hand_matches(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    state.players[player as usize]
        .hand
        .as_slice()
        .iter()
        .any(|&c| matches_card_filter(state.cards[c as usize].def_id, filter))
}

#[inline]
fn discard_matches(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    state.players[player as usize]
        .discard
        .as_slice()
        .iter()
        .any(|&c| matches_card_filter(state.cards[c as usize].def_id, filter))
}

#[inline]
fn deck_matches(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    state.players[player as usize]
        .deck
        .as_slice()
        .iter()
        .any(|&c| matches_card_filter(state.cards[c as usize].def_id, filter))
}

/// Energy units provided for `et` (includes Special Energy wildcards).
fn provided_type_count(state: &GameState, owner: PlayerId, slot: SlotRef, et: EnergyType) -> u16 {
    let (counts, any) = query_provided_energy_ext(state, get_slot(state, owner, slot));
    counts[et.idx()] as u16 + any as u16
}

fn total_provided_type(state: &GameState, owner: PlayerId, et: EnergyType) -> u16 {
    let mut n = 0u16;
    for s in 0..MAX_SLOTS {
        n = n.saturating_add(provided_type_count(
            state,
            owner,
            SlotRef::from_index(s).unwrap(),
            et,
        ));
    }
    n
}

fn energy_len(state: &GameState, owner: PlayerId, slot: SlotRef) -> u16 {
    get_slot(state, owner, slot).energies.len() as u16
}

fn count_energy_cards_of_type(state: &GameState, owner: PlayerId, slot: SlotRef, et: EnergyType) -> u16 {
    get_slot(state, owner, slot)
        .energies
        .as_slice()
        .iter()
        .filter(|&&e| card_def(state.cards[e as usize].def_id).energy_type == et)
        .count() as u16
}

fn has_attached_energy_of_type(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
    et: EnergyType,
) -> bool {
    count_energy_cards_of_type(state, owner, slot, et) > 0
}

fn any_slot_damaged(state: &GameState, player: PlayerId, skip: Option<SlotRef>) -> bool {
    (0..MAX_SLOTS).any(|s| {
        let sref = SlotRef::from_index(s).unwrap();
        Some(sref) != skip
            && !get_slot(state, player, sref).is_empty()
            && get_slot(state, player, sref).damage > 0
    })
}

fn discard_random_from_hand(state: &mut GameState, owner: PlayerId, n: u8) -> u8 {
    let mut taken = 0u8;
    while taken < n {
        let len = state.players[owner as usize].hand.len();
        if len == 0 {
            break;
        }
        let idx = state.rng.gen_range(len);
        if let Some(c) = state.players[owner as usize].hand.remove_at(idx) {
            state.players[owner as usize].discard.push(c);
            taken += 1;
        } else {
            break;
        }
    }
    taken
}

fn return_slot_to_hand(state: &mut GameState, owner: PlayerId, slot: SlotRef) {
    let mut s = *get_slot(state, owner, slot);
    get_slot_mut(state, owner, slot).reset_empty();
    let hand = &mut state.players[owner as usize].hand;
    while let Some(c) = s.tools.pop() {
        if !hand.push(c) {
            state.players[owner as usize].discard.push(c);
        }
    }
    while let Some(c) = s.energies.pop() {
        if !hand.push(c) {
            state.players[owner as usize].discard.push(c);
        }
    }
    while let Some(c) = s.pokemon_stack.pop() {
        if !hand.push(c) {
            state.players[owner as usize].discard.push(c);
        }
    }
}

fn discard_all_energy_from(state: &mut GameState, owner: PlayerId, slot: SlotRef) {
    while let Some(e) = get_slot_mut(state, owner, slot).energies.pop() {
        state.players[owner as usize].discard.push(e);
    }
}

fn discard_all_tools_from(state: &mut GameState, owner: PlayerId, slot: SlotRef) -> u8 {
    let mut n = 0u8;
    while let Some(t) = get_slot_mut(state, owner, slot).tools.pop() {
        state.players[owner as usize].discard.push(t);
        n += 1;
    }
    n
}

fn discard_all_special_energy_from_all(state: &mut GameState) {
    for p in 0..2u8 {
        for s in 0..MAX_SLOTS {
            let sref = SlotRef::from_index(s).unwrap();
            let mut i = 0usize;
            while i < get_slot(state, p, sref).energies.len() {
                let e = get_slot(state, p, sref).energies.get(i).unwrap();
                let def = card_def(state.cards[e as usize].def_id);
                if !def.flags.contains(CardFlags::IS_BASIC_ENERGY) {
                    let removed = get_slot_mut(state, p, sref)
                        .energies
                        .remove_at(i)
                        .unwrap();
                    state.players[p as usize].discard.push(removed);
                } else {
                    i += 1;
                }
            }
        }
    }
}

fn tools_blocked(state: &GameState) -> bool {
    matches!(
        state.stadium,
        Some((_, st)) if state.cards[st as usize].def_id == CARD_JAMMING_TOWER
    )
}

fn slot_has_tool(state: &GameState, owner: PlayerId, slot: SlotRef, tool: CardDefId) -> bool {
    get_slot(state, owner, slot)
        .tools
        .as_slice()
        .iter()
        .any(|&t| state.cards[t as usize].def_id == tool)
}

fn push_slot_modifier(
    state: &mut GameState,
    owner: PlayerId,
    slot: SlotRef,
    kind: ModifierKind,
    expiry: Expiry,
    source_card: CardDefId,
) {
    get_slot_mut(state, owner, slot).modifiers.push(TimedModifier {
        kind,
        expiry,
        source_card,
    });
}

fn protect_self_next(state: &mut GameState, attacker: PlayerId, source: CardDefId) {
    push_slot_modifier(
        state,
        attacker,
        SlotRef::Active,
        ModifierKind::PreventAttackDamageNextTurn,
        Expiry::UntilLeaveActiveOrEvolve {
            player: opponent(attacker),
            turns_remaining: 1,
        },
        source,
    );
}

fn reduce_incoming_next(
    state: &mut GameState,
    owner: PlayerId,
    slot: SlotRef,
    amount: u16,
    source: CardDefId,
) {
    push_slot_modifier(
        state,
        owner,
        slot,
        ModifierKind::DamageReductionNextTurn(amount),
        Expiry::UntilLeaveActiveOrEvolve {
            player: opponent(owner),
            turns_remaining: 1,
        },
        source,
    );
}

fn cannot_retreat_defender_next(state: &mut GameState, attacker: PlayerId, source: CardDefId) {
    let defender = opponent(attacker);
    push_slot_modifier(
        state,
        defender,
        SlotRef::Active,
        ModifierKind::CannotRetreat,
        Expiry::UntilLeaveActiveOrEvolve {
            player: defender,
            turns_remaining: 1,
        },
        source,
    );
}

fn cannot_attack_self_next(state: &mut GameState, attacker: PlayerId, source: CardDefId) {
    push_slot_modifier(
        state,
        attacker,
        SlotRef::Active,
        ModifierKind::CannotAttack,
        Expiry::UntilLeaveActiveOrEvolve {
            player: attacker,
            turns_remaining: 2,
        },
        source,
    );
}

fn reduce_defender_output_next(state: &mut GameState, attacker: PlayerId, amount: u16, source: CardDefId) {
    let defender = opponent(attacker);
    push_slot_modifier(
        state,
        defender,
        SlotRef::Active,
        ModifierKind::AttackDamageBonus(-(amount as i16)),
        Expiry::UntilLeaveActiveOrEvolve {
            player: defender,
            turns_remaining: 1,
        },
        source,
    );
}

fn bonus_next_turn(state: &mut GameState, attacker: PlayerId, amount: i16, source: CardDefId) {
    push_slot_modifier(
        state,
        attacker,
        SlotRef::Active,
        ModifierKind::AttackDamageBonus(amount),
        Expiry::UntilLeaveActiveOrEvolve {
            player: attacker,
            turns_remaining: 2,
        },
        source,
    );
}

/// Attack damage before shields (includes outgoing bonuses + Weakness/Resistance).
#[inline]
fn raw_damage(state: &GameState, attacker: PlayerId, base: u16) -> u16 {
    let bonus = has_outgoing_attack_bonus(state, attacker);
    let raw = ((base as i32) + (bonus as i32)).max(0) as u16;
    apply_weakness_resistance(state, attacker, opponent(attacker), raw)
}

/// Attack damage that ignores shields/effects on the Defending Pokémon but still
/// applies Weakness / Resistance (Bruxish Psychic Fangs).
#[inline]
fn deal_no_shields(state: &mut GameState, attacker: PlayerId, base: u16) {
    let d = raw_damage(state, attacker, base);
    if d > 0 {
        let defender = opponent(attacker);
        if !state.players[defender as usize].active.is_empty() {
            add_damage(state, defender, SlotRef::Active, d);
        }
    }
}

/// Attack damage that ignores Resistance but applies Weakness (Boldore Rock Hurl,
/// Gigalith Rock Tumble).
fn deal_ignore_resistance(state: &mut GameState, attacker: PlayerId, base: u16) {
    let defender = opponent(attacker);
    let mut d = raw_damage(state, attacker, base);
    if let (Some(a), Some(t)) = (
        top_def(state, attacker, SlotRef::Active),
        top_def(state, defender, SlotRef::Active),
    ) {
        if let Some((res_type, res_val)) = t.resistance {
            if res_type == a.energy_type {
                d = d.saturating_add(res_val);
            }
        }
    }
    if d > 0 && !state.players[defender as usize].active.is_empty() {
        add_damage(state, defender, SlotRef::Active, d);
    }
}

fn damage_opp_bench_all(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    let defender = opponent(attacker);
    let mut staged = [0u16; MAX_BENCH];
    for b in 0..MAX_BENCH {
        let sref = SlotRef::Bench(b as u8);
        if !get_slot(state, defender, sref).is_empty() {
            if let Some(d) = resolve_put_damage_hooks(state, attacker, defender, sref, dmg, true) {
                staged[b] = d;
            }
        }
    }
    for b in 0..MAX_BENCH {
        if staged[b] > 0 {
            state.players[defender as usize].bench[b].damage = state.players[defender as usize]
                .bench[b]
                .damage
                .saturating_add(staged[b]);
        }
    }
}

fn push_discard_any_energy(
    state: &mut GameState,
    chooser: PlayerId,
    target_player: PlayerId,
    slot: SlotRef,
) -> bool {
    if get_slot(state, target_player, slot).energies.is_empty() {
        return false;
    }
    state.pending.push(PendingStep::ChooseAttachedCard {
        chooser,
        target_player,
        slot,
        include_tools: false,
        include_basic_energy: true,
        include_special_energy: true,
        energy_type: None,
        allow_done: false,
        dest: AttachedCardDest::Discard,
    });
    true
}

fn push_discard_energy_of_type(
    state: &mut GameState,
    chooser: PlayerId,
    target_player: PlayerId,
    slot: SlotRef,
    et: EnergyType,
) -> bool {
    if !has_attached_energy_of_type(state, target_player, slot, et) {
        return false;
    }
    state.pending.push(PendingStep::ChooseAttachedCard {
        chooser,
        target_player,
        slot,
        include_tools: false,
        include_basic_energy: true,
        include_special_energy: true,
        energy_type: Some(et),
        allow_done: false,
        dest: AttachedCardDest::Discard,
    });
    true
}

fn push_attach_from_discard(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    dest_slot: SlotRef,
    remaining: u8,
) -> bool {
    if !discard_matches(state, player, filter) {
        return false;
    }
    state.pending.push(PendingStep::SearchDiscard {
        player,
        filter,
        remaining,
        dest: DiscardDest::AttachToFixedSlot { slot: dest_slot },
        allow_done: false,
        shuffle_after: false,
    });
    true
}

fn push_search_deck(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    remaining: u8,
    dest: SearchDest,
    allow_fail: bool,
    shuffle_after: bool,
) {
    state.pending.push(PendingStep::SearchDeck {
        player,
        filter,
        remaining,
        dest,
        allow_fail_to_find: allow_fail,
        shuffle_after,
    });
}

fn push_search_discard(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    remaining: u8,
    dest: DiscardDest,
    allow_done: bool,
    shuffle_after: bool,
) {
    state.pending.push(PendingStep::SearchDiscard {
        player,
        filter,
        remaining,
        dest,
        allow_done,
        shuffle_after,
    });
}

// ---------------------------------------------------------------------------
// Trainers (Items / Supporters / Tool)
// ---------------------------------------------------------------------------

pub fn can_play(state: &GameState, player: PlayerId, def_id: CardDefId) -> Option<bool> {
    let pl = &state.players[player as usize];
    let opp = &state.players[opponent(player) as usize];
    match def_id {
        BIG_MALASADA_SUM => Some(
            !pl.active.is_empty()
                && (pl.active.damage > 0 || !pl.active.conditions.is_empty()),
        ),
        HAU_SUM | TIMER_BALL_SUM => Some(!pl.deck.is_empty()),
        ILIMA_SUM => Some(!pl.deck.is_empty()),
        LILLIE_SUM => {
            let target = if state.turn <= 2 { 8 } else { 6 };
            Some(!pl.deck.is_empty() && pl.hand.len().saturating_sub(1) < target)
        }
        PROFESSOR_KUKUI_SUM => Some(!pl.deck.is_empty()),
        ROTOM_DEX_SUM => Some(pl.prizes_left() > 0 && !pl.deck.is_empty()),
        TEAM_SKULL_GRUNT_SUM => Some(!opp.hand.is_empty()),
        _ => None,
    }
}

pub fn play(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    let opp = opponent(player);
    match def_id {
        BIG_MALASADA_SUM => {
            heal_slot(state, player, SlotRef::Active, 20);
            let all = SC::POISONED
                | SC::BURNED
                | SC::ASLEEP
                | SC::PARALYZED
                | SC::CONFUSED;
            let mask = state.players[player as usize].active.conditions.0 & all;
            if mask != 0 {
                state.pending.push(PendingStep::ChooseOption {
                    player,
                    purpose: OptionPurpose::RemoveSpecialCondition { mask },
                    count: mask.count_ones() as u8,
                });
            }
            true
        }
        HAU_SUM => {
            primitives::draw_cards(state, player, 3);
            true
        }
        ILIMA_SUM => {
            let self_heads = state.rng.flip_coin();
            let opp_heads = state.rng.flip_coin();
            let self_count = if self_heads { 6 } else { 3 };
            let opp_count = if opp_heads { 6 } else { 3 };
            state.pending.push(PendingStep::ShuffleHandAndDraw {
                player: opp,
                count: opp_count,
            });
            state.pending.push(PendingStep::ShuffleHandAndDraw {
                player,
                count: self_count,
            });
            true
        }
        LILLIE_SUM => {
            let target = if state.turn <= 2 { 8 } else { 6 };
            primitives::draw_up_to(state, player, target);
            true
        }
        PROFESSOR_KUKUI_SUM => {
            primitives::draw_cards(state, player, 2);
            state.players[player as usize]
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::AttackDamageBonus(20),
                    expiry: Expiry::EndOfTurn {
                        player,
                        turns_remaining: 1,
                    },
                    source_card: PROFESSOR_KUKUI_SUM,
                });
            true
        }
        ROTOM_DEX_SUM => {
            let count = state.players[player as usize].prizes_left() as u8;
            {
                let pl = &mut state.players[player as usize];
                for i in 0..6 {
                    if let Some(c) = pl.prizes[i].card.take() {
                        pl.prizes[i].face_up = false;
                        pl.deck.push(c);
                    }
                }
                pl.own_prizes_seen = [None; 6];
                pl.knowledge.has_searched_deck = false;
                pl.knowledge.known_prize_pool_len = 0;
            }
            state.shuffle_player_deck(player);
            {
                let pl = &mut state.players[player as usize];
                for i in 0..count as usize {
                    if let Some(c) = pl.deck.pop() {
                        pl.prizes[i].card = Some(c);
                        pl.prizes[i].face_up = false;
                    }
                }
            }
            true
        }
        TEAM_SKULL_GRUNT_SUM => {
            state.players[player as usize].revealed_opp_hand_turn = state.turn;
            state.pending.push(PendingStep::ChooseOpponentHandCard {
                player,
                filter: CardFilter::Energy,
                remaining: 2,
                dest: ct_core::pending::OpponentHandDest::Discard,
                allow_done: false,
            });
            true
        }
        TIMER_BALL_SUM => {
            let mut heads = 0u8;
            if state.rng.flip_coin() {
                heads += 1;
            }
            if state.rng.flip_coin() {
                heads += 1;
            }
            if heads > 0 {
                push_search_deck(
                    state,
                    player,
                    CardFilter::EvolutionPokemon,
                    heads,
                    SearchDest::Hand,
                    true,
                    true,
                );
            } else {
                state
                    .pending
                    .push(PendingStep::ShuffleDeck { player });
            }
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Abilities
// ---------------------------------------------------------------------------

pub fn can_use_ability(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let pl = &state.players[player as usize];
    let opp = &state.players[opponent(player) as usize];
    let p_slot = get_slot(state, player, slot);
    let turn = state.turn;
    match def_id {
        GUMSHOOS_GX_SUM => p_slot.ability_used_turn != turn && !opp.hand.is_empty(),
        ORANGURU_SUM => {
            p_slot.ability_used_turn != turn && pl.hand.len() < 3 && !pl.deck.is_empty()
        }
        DECIDUEYE_GX_SUM => {
            p_slot.ability_used_turn != turn && opp.has_any_pokemon_in_play()
        }
        LUNALA_GX_SUM => {
            let occupied = (0..MAX_SLOTS)
                .filter(|&s| !get_slot(state, player, SlotRef::from_index(s).unwrap()).is_empty())
                .count();
            let has_psychic = (0..MAX_SLOTS).any(|s| {
                count_energy_cards_of_type(
                    state,
                    player,
                    SlotRef::from_index(s).unwrap(),
                    EnergyType::Psychic,
                ) > 0
            });
            occupied >= 2 && has_psychic
        }
        SOLGALEO_GX_SUM => p_slot.ability_used_turn != turn && pl.bench_count() > 0,
        SHIINOTIC_SUM => {
            p_slot.ability_used_turn != turn
                && deck_matches(state, player, CardFilter::PokemonOfType(EnergyType::Grass))
        }
        VIKAVOLT_SUM => {
            p_slot.ability_used_turn != turn
                && !pl.deck.is_empty()
                && (deck_matches(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Grass),
                ) || deck_matches(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                ))
        }
        WISHIWASHI_SUM => {
            p_slot.ability_used_turn != turn
                && state.turn > 2
                && p_slot.played_turn != turn
        }
        RIBOMBEE_SUM => p_slot.ability_used_turn != turn && any_slot_damaged(state, player, None),
        _ => false,
    }
}

pub fn use_ability(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    if !can_use_ability(state, player, slot, def_id) {
        return false;
    }
    let turn = state.turn;
    let opp = opponent(player);
    match def_id {
        GUMSHOOS_GX_SUM => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            state.players[player as usize].revealed_opp_hand_turn = turn;
            true
        }
        ORANGURU_SUM => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::draw_up_to(state, player, 3);
            true
        }
        DECIDUEYE_GX_SUM => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::place_damage_counters(state, player, opp, 2, false);
            true
        }
        LUNALA_GX_SUM => {
            // "As often as you like": no once-per-turn flag is consumed.
            primitives::move_energy_choice(
                state,
                player,
                None,
                None,
                1,
                false,
                Some(EnergyType::Psychic),
            );
            true
        }
        SOLGALEO_GX_SUM => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::switch_self(state, player);
            true
        }
        SHIINOTIC_SUM => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            push_search_deck(
                state,
                player,
                CardFilter::PokemonOfType(EnergyType::Grass),
                1,
                SearchDest::Hand,
                true,
                true,
            );
            true
        }
        VIKAVOLT_SUM => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // LIFO: Grass search resolves first (no shuffle), Lightning last
            // (shuffles after the whole two-card search).
            push_search_deck(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                1,
                SearchDest::AttachToOwnPokemon {
                    slot_filter: SlotFilter::Any,
                },
                true,
                true,
            );
            push_search_deck(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Grass),
                1,
                SearchDest::AttachToOwnPokemon {
                    slot_filter: SlotFilter::Any,
                },
                true,
                false,
            );
            true
        }
        WISHIWASHI_SUM => {
            let mut taken = *get_slot(state, player, slot);
            get_slot_mut(state, player, slot).reset_empty();
            while let Some(t) = taken.tools.pop() {
                state.players[player as usize].discard.push(t);
            }
            while let Some(e) = taken.energies.pop() {
                state.players[player as usize].discard.push(e);
            }
            while let Some(c) = taken.pokemon_stack.pop() {
                if !state.players[player as usize].hand.push(c) {
                    state.players[player as usize].discard.push(c);
                }
            }
            if slot == SlotRef::Active {
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        RIBOMBEE_SUM => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::heal_choice(state, player, SlotFilter::HasDamage, 20);
            true
        }
        _ => false,
    }
}

pub fn on_evolve(
    state: &mut GameState,
    player: PlayerId,
    _slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let opp = opponent(player);
    match def_id {
        HERDIER_SUM => {
            if discard_matches(state, player, CardFilter::Item) {
                push_search_discard(
                    state,
                    player,
                    CardFilter::Item,
                    1,
                    DiscardDest::Hand,
                    true,
                    false,
                );
            }
            true
        }
        TSAREENA_SUM => {
            state.players[player as usize].revealed_opp_hand_turn = state.turn;
            if !state.players[opp as usize].hand.is_empty() {
                state.pending.push(PendingStep::ChooseOpponentHandCard {
                    player,
                    filter: CardFilter::Any,
                    remaining: 1,
                    dest: ct_core::pending::OpponentHandDest::Discard,
                    allow_done: false,
                });
            }
            true
        }
        _ => false,
    }
}

pub fn on_bench(
    _state: &mut GameState,
    _player: PlayerId,
    _slot: SlotRef,
    _def_id: CardDefId,
) -> bool {
    false
}

pub fn on_energy_attached(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) {
    if def_id == RAINBOW_ENERGY_SUM {
        add_damage(state, player, slot, 10);
        state.pending.push(PendingStep::RunCheckState);
        return;
    }
    let edef = card_def(def_id);
    if !edef.flags.contains(CardFlags::IS_BASIC_ENERGY) {
        return;
    }
    if top_def(state, player, slot).map(|d| d.id) != Some(EEVEE_SUM) {
        return;
    }
    if core_query_ability_locked(state, player, slot) {
        return;
    }
    let name_id = card_def(EEVEE_SUM).name_id;
    let filter = CardFilter::EvolvesFromOfType(name_id, edef.energy_type);
    if deck_matches(state, player, filter) {
        push_search_deck(
            state,
            player,
            filter,
            1,
            SearchDest::EvolveOnto { slot },
            true,
            true,
        );
    }
}

// ---------------------------------------------------------------------------
// Passive abilities & reactive hooks
// ---------------------------------------------------------------------------

pub fn query_ability_locked(state: &GameState, owner: PlayerId, slot: SlotRef) -> bool {
    let Some(target) = top_def(state, owner, slot) else {
        return false;
    };
    if target.stage != Stage::Basic {
        return false;
    }
    // Alolan Muk Power of Alchemy: Basic Pokémon have no Abilities.
    for p in 0..2u8 {
        for s in 0..MAX_SLOTS {
            let sref = SlotRef::from_index(s).unwrap();
            let is_muk = top_def(state, p, sref)
                .map(|d| d.id == ALOLAN_MUK_SUM)
                .unwrap_or(false);
            if is_muk && !core_query_ability_locked(state, p, sref) {
                return true;
            }
        }
    }
    false
}

pub fn query_retreat_cost(state: &GameState, player: PlayerId, cost: u8) -> u8 {
    let opp = opponent(player);
    let mut extra = false;
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let is_dugtrio = top_def(state, opp, sref)
            .map(|d| d.id == ALOLAN_DUGTRIO_SUM)
            .unwrap_or(false);
        if is_dugtrio && !core_query_ability_locked(state, opp, sref) {
            extra = true;
        }
    }
    if extra {
        cost.saturating_add(1)
    } else {
        cost
    }
}

pub fn query_incoming_damage(
    state: &GameState,
    attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    damage: u16,
) -> Option<u16> {
    let Some(target) = top_def(state, target_owner, target_slot) else {
        return Some(damage);
    };
    if target_owner == attacker || core_query_ability_locked(state, target_owner, target_slot) {
        return Some(damage);
    }
    match target.id {
        ARAQUANID_SUM => {
            let attacker_is_fire = top_def(state, attacker, SlotRef::Active)
                .map(|d| d.energy_type == EnergyType::Fire)
                .unwrap_or(false);
            if attacker_is_fire {
                return None;
            }
        }
        PALOSSAND_SUM => {
            return Some(damage.saturating_sub(20));
        }
        _ => {}
    }
    Some(damage)
}

pub fn on_incoming_damage_final(
    state: &mut GameState,
    _attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    damage: u16,
) -> u16 {
    if damage == 0 {
        return damage;
    }
    let protected = get_slot(state, target_owner, target_slot)
        .modifiers
        .as_slice()
        .iter()
        .any(|m| m.kind == ModifierKind::CoinFlipPreventDamageNextTurn);
    if protected && state.rng.flip_coin() {
        0
    } else {
        damage
    }
}

pub fn on_after_damage(
    state: &mut GameState,
    attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    final_dmg: u16,
) {
    if final_dmg == 0 || target_slot != SlotRef::Active || attacker == target_owner {
        return;
    }
    let Some(target) = top_def(state, target_owner, target_slot) else {
        return;
    };
    let attacker_has_active = !state.players[attacker as usize].active.is_empty();
    match target.id {
        PYUKUMUKU_SUM => {
            if !core_query_ability_locked(state, target_owner, target_slot) {
                let hp = query_max_hp(state, target_owner, target_slot);
                let dmg = get_slot(state, target_owner, target_slot).damage;
                if dmg >= hp && attacker_has_active {
                    add_damage(state, attacker, SlotRef::Active, 60);
                }
            }
        }
        SHARPEDO_SUM => {
            if !core_query_ability_locked(state, target_owner, target_slot) && attacker_has_active {
                add_damage(state, attacker, SlotRef::Active, 30);
            }
        }
        _ => {}
    }
    // Poison Barb: if the holder is Active and damaged, Poison the attacker.
    if !tools_blocked(state)
        && slot_has_tool(state, target_owner, target_slot, POISON_BARB_SUM)
        && attacker_has_active
    {
        state.players[attacker as usize]
            .active
            .conditions
            .apply(SC::POISONED);
    }
}

pub fn query_special_energy(
    _state: &GameState,
    _slot: &PokemonSlot,
    def_id: CardDefId,
    counts: &mut [u8; EnergyType::COUNT],
    any_count: &mut u8,
) -> bool {
    match def_id {
        DOUBLE_COLORLESS_ENERGY_SUM => {
            let c = counts[EnergyType::Colorless.idx()];
            counts[EnergyType::Colorless.idx()] = c.saturating_add(2);
            true
        }
        RAINBOW_ENERGY_SUM => {
            // Provides Colorless and every type, but only 1 Energy at a time.
            *any_count = any_count.saturating_add(1);
            true
        }
        _ => false,
    }
}

pub fn on_switch(state: &mut GameState, player: PlayerId, from: SlotRef, to: SlotRef) {
    if from != SlotRef::Active {
        return;
    }
    if state.players[player as usize].retreated_turn != state.turn {
        return;
    }
    let _ = to;
    let opp = opponent(player);
    let mut toxapex = false;
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let is_toxapex = top_def(state, opp, sref)
            .map(|d| d.id == TOXAPEX_SUM)
            .unwrap_or(false);
        if is_toxapex && !core_query_ability_locked(state, opp, sref) {
            toxapex = true;
        }
    }
    if toxapex && !state.players[player as usize].active.is_empty() {
        state.players[player as usize]
            .active
            .conditions
            .apply(SC::POISONED);
    }
}

// ---------------------------------------------------------------------------
// Attacks
// ---------------------------------------------------------------------------

pub fn execute_attack(
    state: &mut GameState,
    attacker: PlayerId,
    def_id: CardDefId,
    attack_idx: usize,
) -> bool {
    let defender = opponent(attacker);
    match (def_id, attack_idx) {
        (DARTRIX_SUM, 0) => {
            primitives::snipe_any_target(state, attacker, 20);
            true
        }
        (TAUROS_GX_SUM, 2) => {
            let counters = (get_slot(state, attacker, SlotRef::Active).damage / 10) as u16;
            state.deal_active_damage(attacker, counters.saturating_mul(30));
            true
        }
        (EEVEE_SUM, 0) => {
            if state.rng.flip_coin() {
                primitives::draw_cards(state, attacker, 1);
            }
            true
        }
        (SPINDA_SUM, 0) => {
            state.deal_active_damage(attacker, 30);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::CONFUSED);
            true
        }
        (LILLIPUP_SUM, 0) => {
            bonus_next_turn(state, attacker, 20, def_id);
            true
        }
        (STOUTLAND_SUM, 0) => {
            state.deal_active_damage(attacker, 50);
            reduce_defender_output_next(state, attacker, 50, def_id);
            true
        }
        (TOUCANNON_SUM, 0) => {
            let boosted = get_slot(state, attacker, SlotRef::Active)
                .modifiers
                .as_slice()
                .iter()
                .any(|m| {
                    matches!(
                        m.kind,
                        ModifierKind::AttackBaseDamageOverride {
                            attack_idx: 0,
                            amount: 120
                        }
                    )
                });
            state.deal_active_damage(attacker, if boosted { 120 } else { 60 });
            push_slot_modifier(
                state,
                attacker,
                SlotRef::Active,
                ModifierKind::AttackBaseDamageOverride {
                    attack_idx: 0,
                    amount: 120,
                },
                Expiry::EndOfTurn {
                    player: attacker,
                    turns_remaining: 2,
                },
                TOUCANNON_SUM,
            );
            true
        }
        (TOUCANNON_SUM, 1) => {
            state.deal_active_damage(attacker, 100);
            if state.rng.flip_coin() {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SC::BURNED);
            }
            true
        }
        (DECIDUEYE_SUM, 1) => {
            state.deal_active_damage(attacker, 120);
            add_damage(state, attacker, SlotRef::Active, 20);
            true
        }
        (GUMSHOOS_GX_SUM, 1) => {
            let n = get_slot(state, defender, SlotRef::Active).energies.len() as u16;
            state.deal_active_damage(attacker, 10u16.saturating_add(50u16.saturating_mul(n)));
            true
        }
        (BEWEAR_SUM, 0) => {
            state.deal_active_damage(attacker, 40);
            cannot_retreat_defender_next(state, attacker, def_id);
            true
        }
        (BEWEAR_SUM, 1) => {
            state.pending.push(PendingStep::ChooseOption {
                player: attacker,
                purpose: OptionPurpose::OptionalExtraDamage {
                    base: 80,
                    bonus: 40,
                    recoil: 20,
                },
                count: 2,
            });
            true
        }
        (ORANGURU_SUM, 0) => {
            let n = get_slot(state, defender, SlotRef::Active).energies.len() as u16;
            state.deal_active_damage(attacker, 60u16.saturating_add(20u16.saturating_mul(n)));
            true
        }
        (DECIDUEYE_GX_SUM, 1) => {
            if !state.players[attacker as usize].discard.is_empty() {
                push_search_discard(
                    state,
                    attacker,
                    CardFilter::Any,
                    3,
                    DiscardDest::Hand,
                    false,
                    false,
                );
            }
            true
        }
        (LURANTIS_GX_SUM, 0) => {
            state.deal_active_damage(attacker, 40);
            if discard_matches(state, attacker, CardFilter::BasicEnergy) {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    SlotFilter::Any,
                    2,
                    0,
                    0,
                    false,
                );
            }
            true
        }
        (LURANTIS_GX_SUM, 2) => {
            let n = provided_type_count(state, attacker, SlotRef::Active, EnergyType::Grass);
            state.deal_active_damage(attacker, 50u16.saturating_mul(n));
            true
        }
        (LAPRAS_GX_SUM, 1) => {
            state.deal_active_damage(attacker, 160);
            cannot_attack_self_next(state, attacker, def_id);
            true
        }
        (LAPRAS_GX_SUM, 2) => {
            state.deal_active_damage(attacker, 100);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::PARALYZED);
            true
        }
        (FOMANTIS_SUM, 0) => {
            primitives::search_deck_and_attach(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Grass),
                SlotFilter::Any,
                1,
                true,
            );
            true
        }
        (ESPEON_GX_SUM, 0) => {
            state.deal_active_damage(attacker, 30);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::CONFUSED);
            true
        }
        (ESPEON_GX_SUM, 1) => {
            let n = get_slot(state, defender, SlotRef::Active).energies.len() as u16;
            state.deal_active_damage(attacker, 60u16.saturating_add(30u16.saturating_mul(n)));
            true
        }
        (ESPEON_GX_SUM, 2) => {
            primitives::place_damage_counters(state, attacker, defender, 10, false);
            true
        }
        (LUNALA_GX_SUM, 0) => {
            state.deal_active_damage(attacker, 120);
            push_slot_modifier(
                state,
                defender,
                SlotRef::Active,
                ModifierKind::CannotBeHealed,
                Expiry::UntilLeaveActiveOrEvolve {
                    player: defender,
                    turns_remaining: 1,
                },
                def_id,
            );
            true
        }
        (LUNALA_GX_SUM, 1) => {
            let has_target = (0..MAX_SLOTS).any(|s| {
                top_def(state, defender, SlotRef::from_index(s).unwrap())
                    .map(|d| d.stage == Stage::Basic && !d.flags.contains(CardFlags::IS_GX))
                    .unwrap_or(false)
            });
            if has_target {
                state.pending.push(PendingStep::MultiTargetDamage {
                    attacker,
                    target_player: defender,
                    remaining: 1,
                    damage: 10_000,
                    bench_only: false,
                    target_filter: Some(CardFilter::BasicPokemonNotGx),
                    require_damage: false,
                    ignore_effects: true,
                    chosen_mask: 0,
                });
            }
            true
        }
        (UMBREON_GX_SUM, 0) => {
            state.deal_active_damage(attacker, 30);
            if state.players[attacker as usize].bench_count() > 0 {
                state.pending.push(PendingStep::ChooseOption {
                    player: attacker,
                    purpose: OptionPurpose::OptionalSwitchSelf,
                    count: 2,
                });
            }
            true
        }
        (UMBREON_GX_SUM, 1) => {
            state.deal_active_damage(attacker, 90);
            if state.players[defender as usize].bench_count() > 0 {
                primitives::snipe_bench_target(state, attacker, 30);
            }
            true
        }
        (UMBREON_GX_SUM, 2) => {
            let has_energy = (0..MAX_SLOTS).any(|s| {
                !get_slot(state, defender, SlotRef::from_index(s).unwrap())
                    .energies
                    .is_empty()
            });
            if has_energy {
                for _ in 0..2 {
                    state.pending.push(PendingStep::ChooseOpponentDiscardTarget {
                        chooser: attacker,
                        target_player: defender,
                        include_tools: false,
                        include_basic_energy: true,
                        include_special_energy: true,
                        include_stadium: false,
                    });
                }
            }
            true
        }
        (SOLGALEO_GX_SUM, 0) => {
            state.deal_active_damage(attacker, 230);
            discard_all_energy_from(state, attacker, SlotRef::Active);
            true
        }
        (SOLGALEO_GX_SUM, 1) => {
            push_search_deck(
                state,
                attacker,
                CardFilter::Energy,
                5,
                SearchDest::AttachToOwnPokemon {
                    slot_filter: SlotFilter::Any,
                },
                true,
                true,
            );
            true
        }
        (MORELULL_SUM, 0) => {
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::ASLEEP);
            true
        }
        (SHIINOTIC_SUM, 0) => {
            state.deal_active_damage(attacker, 30);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::ASLEEP);
            true
        }
        (BOUNSWEET_SUM, 0) | (STEENEE_SUM, 0) => {
            primitives::heal_choice(state, attacker, SlotFilter::HasDamage, 30);
            true
        }
        (METAPOD_SUM, 0) => {
            if state.rng.flip_coin() {
                protect_self_next(state, attacker, def_id);
            }
            true
        }
        (TSAREENA_SUM, 0) => {
            state.deal_active_damage(attacker, 80);
            heal_slot(state, attacker, SlotRef::Active, 20);
            state.players[attacker as usize].active.conditions.clear();
            true
        }
        (GROWLITHE_SUM, 0) => {
            state.deal_active_damage(attacker, 60);
            add_damage(state, attacker, SlotRef::Active, 20);
            true
        }
        (ARCANINE_SUM, 0) => {
            state.deal_active_damage(attacker, 60);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::BURNED);
            true
        }
        (ARCANINE_SUM, 1) => {
            state.deal_active_damage(attacker, 190);
            let n = count_energy_cards_of_type(state, attacker, SlotRef::Active, EnergyType::Fire).min(3);
            for _ in 0..n {
                push_discard_energy_of_type(
                    state,
                    attacker,
                    attacker,
                    SlotRef::Active,
                    EnergyType::Fire,
                );
            }
            true
        }
        (TORKOAL_SUM, 0) => {
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::BURNED);
            true
        }
        (TORKOAL_SUM, 1) => {
            state.deal_active_damage(attacker, 50);
            if state.rng.flip_coin() {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SC::PARALYZED);
            }
            true
        }
        (INCINEROAR_SUM, 0) => {
            state.deal_active_damage(attacker, 30);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::BURNED);
            true
        }
        (INCINEROAR_GX_SUM, 0) => {
            let n = state.players[attacker as usize]
                .bench
                .iter()
                .filter(|s| {
                    s.top_card()
                        .map(|c| {
                            let d = card_def(state.cards[c as usize].def_id);
                            d.kind == CardKind::Pokemon && d.energy_type == EnergyType::Fire
                        })
                        .unwrap_or(false)
                })
                .count() as u16;
            state.deal_active_damage(attacker, 10u16.saturating_add(20u16.saturating_mul(n)));
            true
        }
        (INCINEROAR_GX_SUM, 1) => {
            let mut heads = 0u16;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            state.deal_active_damage(attacker, 80u16.saturating_add(50u16.saturating_mul(heads)));
            true
        }
        (INCINEROAR_GX_SUM, 2) => {
            state.deal_active_damage(attacker, 200);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::BURNED);
            true
        }
        (PSYDUCK_SUM, 0) => {
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::CONFUSED);
            state.players[attacker as usize]
                .active
                .conditions
                .apply(SC::CONFUSED);
            true
        }
        (GOLDUCK_SUM, 1) => {
            let filter = CardFilter::BasicEnergyOfType(EnergyType::Water);
            if hand_matches(state, attacker, filter) {
                state.pending.push(PendingStep::DiscardHandForDamage {
                    player: attacker,
                    filter,
                    remaining: 2,
                    allow_done: true,
                    base: 0,
                    per_count: 60,
                    draw_per: 0,
                    discarded: 0,
                });
            }
            true
        }
        (BUTTERFREE_SUM, 0) => {
            state.deal_active_damage(attacker, 30);
            if state.rng.flip_coin() {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SC::PARALYZED);
            }
            true
        }
        (BUTTERFREE_SUM, 1) => {
            state.deal_active_damage(attacker, 80);
            if state.players[defender as usize].bench_count() > 0 {
                state.pending.push(PendingStep::GustSwitch {
                    chooser: defender,
                    target_player: defender,
                });
            }
            true
        }
        (POLIWAG_SUM, 1) => {
            let n = provided_type_count(state, attacker, SlotRef::Active, EnergyType::Water);
            state.deal_active_damage(attacker, 30u16.saturating_add(10u16.saturating_mul(n)));
            true
        }
        (POLIWRATH_SUM, 0) => {
            state.deal_active_damage(attacker, 30);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::CONFUSED);
            true
        }
        (POLIWRATH_SUM, 1) => {
            let has_cond = !state.players[defender as usize].active.conditions.is_empty();
            state.deal_active_damage(attacker, if has_cond { 160 } else { 80 });
            state.players[defender as usize].active.conditions.clear();
            true
        }
        (CLOYSTER_SUM, 0) => {
            let heads = state.rng.flip_coin();
            state.deal_active_damage(attacker, if heads { 60 } else { 30 });
            if !heads {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SC::PARALYZED);
            }
            true
        }
        (CLOYSTER_SUM, 1) => {
            state.deal_active_damage(attacker, 80);
            reduce_incoming_next(state, attacker, SlotRef::Active, 20, def_id);
            true
        }
        (CORSOLA_SUM, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (WINGULL_SUM, 0) => {
            heal_slot(state, attacker, SlotRef::Active, 30);
            push_slot_modifier(
                state,
                attacker,
                SlotRef::Active,
                ModifierKind::CannotRetreat,
                Expiry::UntilLeaveActiveOrEvolve {
                    player: attacker,
                    turns_remaining: 2,
                },
                def_id,
            );
            true
        }
        (PELIPPER_SUM, 0) => {
            if state.players[attacker as usize].bench_count() > 0 {
                state.pending.push(PendingStep::ChooseOwnSlot {
                    player: attacker,
                    filter: SlotFilter::BenchOnly,
                    purpose: SlotPurpose::ReturnToHand {
                        discard_attachments: false,
                    },
                });
            }
            true
        }
        (PELIPPER_SUM, 1) => {
            if !state.rng.flip_coin() {
                return true;
            }
            state.deal_active_damage(attacker, 60);
            protect_self_next(state, attacker, def_id);
            true
        }
        (BRIONNE_SUM, 1) => {
            state.deal_active_damage(attacker, 50);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::CONFUSED);
            true
        }
        (PRIMARINA_SUM, 0) => {
            state.deal_active_damage(attacker, 30);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::CONFUSED);
            true
        }
        (PRIMARINA_GX_SUM, 0) => {
            let n = total_provided_type(state, attacker, EnergyType::Water);
            state.deal_active_damage(attacker, 10u16.saturating_add(20u16.saturating_mul(n)));
            true
        }
        (PRIMARINA_GX_SUM, 1) => {
            state.deal_active_damage(attacker, 120);
            push_discard_any_energy(state, attacker, defender, SlotRef::Active);
            true
        }
        (PRIMARINA_GX_SUM, 2) => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if !get_slot(state, attacker, sref).is_empty() {
                    heal_slot(state, attacker, sref, u16::MAX);
                }
            }
            true
        }
        (CRABOMINABLE_SUM, 0) => {
            state.deal_active_damage(attacker, 80);
            damage_opp_bench_all(state, attacker, 10);
            true
        }
        (DEWPIDER_SUM, 0) => {
            state.deal_active_damage(attacker, 10);
            if state.rng.flip_coin() {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SC::PARALYZED);
            }
            true
        }
        (BRUXISH_SUM, 0) => {
            push_search_deck(
                state,
                attacker,
                CardFilter::BasicEnergy,
                3,
                SearchDest::Hand,
                true,
                true,
            );
            true
        }
        (BRUXISH_SUM, 1) => {
            deal_no_shields(state, attacker, 90);
            true
        }
        (CHINCHOU_SUM, 0) => {
            state.pending.push(PendingStep::LookAtOwnPrize { player: attacker });
            true
        }
        (PARASECT_SUM, 0) => {
            let mut heads = 0u8;
            for _ in 0..3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            let bonus = match heads {
                1 => 20,
                2 => 60,
                3 => 120,
                _ => 0,
            };
            state.deal_active_damage(attacker, 10 + bonus);
            true
        }
        (LANTURN_SUM, 0) => {
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::CONFUSED);
            true
        }
        (LANTURN_SUM, 1) => {
            let has_water =
                provided_type_count(state, attacker, SlotRef::Active, EnergyType::Water) > 0;
            state.deal_active_damage(attacker, if has_water { 120 } else { 60 });
            true
        }
        (CHARJABUG_SUM, 0) => {
            state.deal_active_damage(attacker, 20);
            if state.rng.flip_coin() {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SC::PARALYZED);
            }
            true
        }
        (TOGEDEMARU_SUM, 0) => {
            if state.rng.flip_coin() {
                protect_self_next(state, attacker, def_id);
            }
            true
        }
        (TOGEDEMARU_SUM, 1) => {
            let mut discarded = 0u16;
            let mut i = 0usize;
            while i < get_slot(state, attacker, SlotRef::Active).energies.len() {
                let e = get_slot(state, attacker, SlotRef::Active)
                    .energies
                    .get(i)
                    .unwrap();
                if card_def(state.cards[e as usize].def_id).energy_type == EnergyType::Lightning {
                    let removed = get_slot_mut(state, attacker, SlotRef::Active)
                        .energies
                        .remove_at(i)
                        .unwrap();
                    state.players[attacker as usize].discard.push(removed);
                    discarded += 1;
                } else {
                    i += 1;
                }
            }
            state.deal_active_damage(attacker, discarded.saturating_mul(30));
            true
        }
        (ZUBAT_SUM, 0) => {
            let len = state.players[defender as usize].hand.len();
            if len > 0 {
                let idx = state.rng.gen_range(len);
                if let Some(card) = state.players[defender as usize].hand.remove_at(idx) {
                    state.players[defender as usize].deck.push(card);
                    state.shuffle_player_deck(defender);
                }
            }
            true
        }
        (GOLBAT_SUM, 0) => {
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::POISONED);
            true
        }
        (GOLBAT_SUM, 1) => {
            let mut heads = 0u16;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            state.deal_active_damage(attacker, 10u16.saturating_add(20u16.saturating_mul(heads)));
            true
        }
        (CROBAT_SUM, 0) => {
            let active = &mut state.players[defender as usize].active;
            active.conditions.apply(SC::POISONED);
            active.poison_damage = 30;
            true
        }
        (CROBAT_SUM, 1) => {
            let moved = state.players[attacker as usize]
                .active
                .moved_to_active_turn
                == state.turn;
            state.deal_active_damage(attacker, if moved { 120 } else { 60 });
            true
        }
        (ALOLAN_GRIMER_SUM, 0) => {
            if state.rng.flip_coin() {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SC::POISONED);
            }
            true
        }
        (ALOLAN_MUK_SUM, 0) => {
            state.deal_active_damage(attacker, 90);
            if state.rng.flip_coin() {
                push_discard_any_energy(state, attacker, defender, SlotRef::Active);
            }
            true
        }
        (DROWZEE_SUM, 0) => {
            let n = get_slot(state, defender, SlotRef::Active).energies.len() as u16;
            state.deal_active_damage(attacker, 10u16.saturating_mul(n));
            true
        }
        (PINSIR_SUM, 0) => {
            if state.rng.flip_coin() && !state.players[defender as usize].active.is_empty() {
                return_slot_to_hand(state, defender, SlotRef::Active);
            }
            true
        }
        (HYPNO_SUM, 0) => {
            let counters = (get_slot(state, defender, SlotRef::Active).damage / 10) as u16;
            state.deal_active_damage(attacker, 20u16.saturating_add(10u16.saturating_mul(counters)));
            true
        }
        (HYPNO_SUM, 1) => {
            state.deal_active_damage(attacker, 70);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::ASLEEP);
            true
        }
        (MAREANIE_SUM, 0) => {
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::POISONED);
            true
        }
        (TOXAPEX_SUM, 0) => {
            let poisoned = state.players[defender as usize]
                .active
                .conditions
                .has(SC::POISONED);
            state.deal_active_damage(attacker, if poisoned { 100 } else { 50 });
            true
        }
        (HARIYAMA_SUM, 0) => {
            state.deal_active_damage(attacker, 60);
            if state.players[defender as usize].bench_count() > 0 {
                state.pending.push(PendingStep::GustSwitch {
                    chooser: defender,
                    target_player: defender,
                });
            }
            true
        }
        (ROGGENROLA_SUM, 0) => {
            let has_res = opp_active_def(state, attacker)
                .map(|d| matches!(d.resistance, Some((EnergyType::Fighting, _))))
                .unwrap_or(false);
            state.deal_active_damage(attacker, if has_res { 70 } else { 20 });
            true
        }
        (BOLDORE_SUM, 1) => {
            deal_ignore_resistance(state, attacker, 50);
            true
        }
        (GIGALITH_SUM, 0) => {
            let mut n = 0u16;
            for s in 0..MAX_SLOTS {
                n = n.saturating_add(count_energy_cards_of_type(
                    state,
                    attacker,
                    SlotRef::from_index(s).unwrap(),
                    EnergyType::Fighting,
                ));
            }
            if n > 0 {
                primitives::discard_energy_for_damage(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                    None,
                    n.min(60) as u8,
                    true,
                    0,
                    50,
                );
            }
            true
        }
        (GIGALITH_SUM, 1) => {
            deal_ignore_resistance(state, attacker, 120);
            true
        }
        (PASSIMIAN_SUM, 0) => {
            if state.players[defender as usize].bench_count() > 0 {
                primitives::snipe_bench_target(state, attacker, 30);
            }
            true
        }
        (PASSIMIAN_SUM, 1) => {
            let name_id = card_def(PASSIMIAN_SUM).name_id;
            let n = state.players[attacker as usize]
                .bench
                .iter()
                .filter(|s| {
                    s.top_card()
                        .map(|c| card_def(state.cards[c as usize].def_id).name_id == name_id)
                        .unwrap_or(false)
                })
                .count() as u16;
            state.deal_active_damage(attacker, 10u16.saturating_add(30u16.saturating_mul(n)));
            true
        }
        (SANDYGAST_SUM, 0) => {
            push_attach_from_discard(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                SlotRef::Active,
                1,
            );
            true
        }
        (SANDYGAST_SUM, 1) => {
            state.deal_active_damage(attacker, 30);
            cannot_retreat_defender_next(state, attacker, def_id);
            true
        }
        (PALOSSAND_SUM, 0) => {
            let before = get_slot(state, defender, SlotRef::Active).damage;
            state.deal_active_damage(attacker, 50);
            let after = get_slot(state, defender, SlotRef::Active).damage;
            let dealt = after.saturating_sub(before);
            if dealt > 0 {
                heal_slot(state, attacker, SlotRef::Active, dealt);
            }
            true
        }
        (ALOLAN_RATICATE_SUM, 0) => {
            let n = state.players[attacker as usize].bench_count() as u8;
            if n > 0 {
                push_search_deck(
                    state,
                    attacker,
                    CardFilter::Any,
                    n,
                    SearchDest::Hand,
                    true,
                    true,
                );
            } else {
                state
                    .pending
                    .push(PendingStep::ShuffleDeck { player: attacker });
            }
            true
        }
        (ALOLAN_RATICATE_SUM, 1) => {
            let mut heads = 0u16;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            state.deal_active_damage(attacker, 60u16.saturating_add(30u16.saturating_mul(heads)));
            true
        }
        (ALOLAN_PERSIAN_SUM, 0) => {
            if state.players[defender as usize].bench_count() > 0 {
                primitives::gust_switch_opponent(state, attacker);
            }
            true
        }
        (ALOLAN_PERSIAN_SUM, 1) => {
            let damaged = get_slot(state, defender, SlotRef::Active).damage > 0;
            state.deal_active_damage(attacker, if damaged { 60 } else { 30 });
            true
        }
        (MASQUERAIN_SUM, 0) => {
            state.deal_active_damage(attacker, 30);
            if state.players[defender as usize].bench_count() > 0
                && !get_slot(state, defender, SlotRef::Active)
                    .energies
                    .is_empty()
            {
                primitives::move_opponent_energy_choice(
                    state,
                    attacker,
                    defender,
                    Some(SlotRef::Active),
                    None,
                    1,
                    false,
                );
            }
            true
        }
        (CARVANHA_SUM, 0) => {
            discard_all_tools_from(state, defender, SlotRef::Active);
            true
        }
        (SHARPEDO_SUM, 0) => {
            let n = core_query_retreat_cost(state, defender) as u16;
            state.deal_active_damage(attacker, 60u16.saturating_add(20u16.saturating_mul(n)));
            true
        }
        (SANDILE_SUM, 1) => {
            state.deal_active_damage(attacker, 30);
            if state.rng.flip_coin() {
                push_discard_any_energy(state, attacker, defender, SlotRef::Active);
            }
            true
        }
        (KROKOROK_SUM, 0) => {
            state.deal_active_damage(attacker, 20);
            discard_random_from_hand(state, defender, 1);
            true
        }
        (KROOKODILE_SUM, 0) => {
            let n = state.players[defender as usize].hand.len() as u16;
            state.deal_active_damage(attacker, 20u16.saturating_add(20u16.saturating_mul(n)));
            true
        }
        (KROOKODILE_SUM, 1) => {
            discard_all_tools_from(state, defender, SlotRef::Active);
            state.deal_active_damage(attacker, 120);
            true
        }
        (ALOLAN_DIGLETT_SUM, 0) => {
            let count = state.players[attacker as usize].deck.len().min(3) as u8;
            if count > 0 {
                state.step_ctx.top_deck_selected.clear();
                state.pending.push(PendingStep::ReorderTopDeck {
                    player: attacker,
                    owner: attacker,
                    count,
                });
            }
            true
        }
        (ALOLAN_DUGTRIO_SUM, 0) => {
            primitives::snipe_any_target(state, attacker, 50);
            true
        }
        (SKARMORY_SUM, 0) => {
            discard_all_special_energy_from_all(state);
            true
        }
        (SNUBBULL_SUM, 0) => {
            state.deal_active_damage(attacker, 20);
            if !state.rng.flip_coin() {
                add_damage(state, attacker, SlotRef::Active, 10);
            }
            true
        }
        (GRANBULL_SUM, 0) => {
            state.deal_active_damage(attacker, 30);
            cannot_retreat_defender_next(state, attacker, def_id);
            true
        }
        (GRANBULL_SUM, 1) => {
            let damaged = get_slot(state, attacker, SlotRef::Active).damage > 0;
            state.deal_active_damage(attacker, if damaged { 130 } else { 50 });
            true
        }
        (CUTIEFLY_SUM, 0) => {
            state.deal_active_damage(attacker, 10);
            push_slot_modifier(
                state,
                attacker,
                SlotRef::Active,
                ModifierKind::CoinFlipPreventDamageNextTurn,
                Expiry::UntilLeaveActiveOrEvolve {
                    player: defender,
                    turns_remaining: 1,
                },
                def_id,
            );
            true
        }
        (DRATINI_SUM, 0) => {
            let base = state.players[attacker as usize].deck.len();
            let _ = base;
            let dratini = card_def(DRATINI_SUM).name_id;
            let dragonair = card_def(DRAGONAIR_SUM).name_id;
            let dragonite = card_def(DRAGONITE_SUM).name_id;
            push_search_deck(
                state,
                attacker,
                CardFilter::NameId(dragonite),
                1,
                SearchDest::Hand,
                true,
                true,
            );
            push_search_deck(
                state,
                attacker,
                CardFilter::NameId(dragonair),
                1,
                SearchDest::Hand,
                true,
                false,
            );
            push_search_deck(
                state,
                attacker,
                CardFilter::NameId(dratini),
                1,
                SearchDest::Hand,
                true,
                false,
            );
            true
        }
        (DRAGONAIR_SUM, 0) => {
            state.players[attacker as usize]
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::UnlimitedEnergyAttachments,
                    expiry: Expiry::EndOfTurn {
                        player: attacker,
                        turns_remaining: 2,
                    },
                    source_card: def_id,
                });
            true
        }
        (DRAGONITE_SUM, 0) => {
            state.deal_active_damage(attacker, 130);
            push_discard_energy_of_type(
                state,
                attacker,
                attacker,
                SlotRef::Active,
                EnergyType::Grass,
            );
            push_discard_energy_of_type(
                state,
                attacker,
                attacker,
                SlotRef::Active,
                EnergyType::Lightning,
            );
            true
        }
        (SPEAROW_SUM, 0) => {
            let is_grass = opp_active_def(state, attacker)
                .map(|d| d.energy_type == EnergyType::Grass)
                .unwrap_or(false);
            state.deal_active_damage(attacker, if is_grass { 40 } else { 10 });
            true
        }
        (FEAROW_SUM, 0) => {
            primitives::shuffle_hand_and_draw(state, defender, 3);
            true
        }
        (FEAROW_SUM, 1) => {
            state.deal_active_damage(attacker, 60);
            push_slot_modifier(
                state,
                attacker,
                SlotRef::Active,
                ModifierKind::AttackLockedNextTurn { attack_idx: 1 },
                Expiry::UntilLeaveActiveOrEvolve {
                    player: attacker,
                    turns_remaining: 2,
                },
                def_id,
            );
            true
        }
        (KANGASKHAN_SUM, 0) => {
            let is_evo = opp_active_def(state, attacker)
                .map(|d| d.stage != Stage::Basic)
                .unwrap_or(false);
            state.deal_active_damage(attacker, if is_evo { 60 } else { 30 });
            true
        }
        _ => false,
    }
}
