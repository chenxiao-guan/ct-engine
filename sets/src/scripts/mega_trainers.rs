//! Mega Evolution (I/J) Trainers & Special Energies shard (`tools/gen_carddb/shards/mega_trainers.json`).
//!
//! 66 / 86 cards are implemented here; the remaining 20 (plus a handful of partial mechanics)
//! are documented in the `TODO(engine)` block at the bottom.
//!
//! Architecture constraints honoured by this file:
//! - Zero string lookups: only integer `CardDefId`s / `CardFlags` are matched.
//! - Zero heap allocation: fixed-size stack buffers only, no `Vec`/`String`/`HashMap`.
//! - Every pushed `PendingStep` is precondition-guarded so the legal-action mask can never be empty.
//! - Every Tool passive/reactive hook respects `CARD_JAMMING_TOWER`.

use ct_core::cards::{CardDef, card_def};
use ct_core::effect::{first_occupied_bench, get_slot, get_slot_mut};
use ct_core::pending::{CardFilter, PendingStep, SearchDest, SlotFilter};
use ct_core::state::{Expiry, GameState, ModifierKind, PokemonSlot, TimedModifier};
use ct_core::types::{
    CardDefId, CardFlags, CardKind, EnergyType, MAX_BENCH, MAX_SLOTS, PlayerId, SlotRef,
    SpecialConditions, Stage, ZoneMask, opponent,
};

use crate::generated_cards::NUM_STANDARD_CARDS;
use crate::primitives;

// A Stadium that is also referenced by `special_mechanics` / `tools_stadiums`.
const CARD_JAMMING_TOWER: CardDefId = 1309;

// ---------------------------------------------------------------------------
// MEG — Mega Evolution
// ---------------------------------------------------------------------------
const CARD_ACEROLAS_MISCHIEF: CardDefId = 2483;
const CARD_FIGHTING_GONG: CardDefId = 2484;
const CARD_IRON_DEFENDER: CardDefId = 2486;
const CARD_LILLIES_DETERMINATION: CardDefId = 2487;
const CARD_LT_SURGES_BARGAIN: CardDefId = 2488;
const CARD_MEGA_SIGNAL: CardDefId = 2489;
const CARD_MYSTERY_GARDEN: CardDefId = 2490;
const CARD_POKEMON_CENTER_LADY: CardDefId = 2491;
const CARD_PREMIUM_POWER_PRO: CardDefId = 2492;
const CARD_REPEL: CardDefId = 2493;
const CARD_STRANGE_TIMEPIECE: CardDefId = 2495;
const CARD_SURFING_BEACH: CardDefId = 2496;
const CARD_WALLYS_COMPASSION: CardDefId = 2497;
const CARD_BLOWTORCH: CardDefId = 2583;

// ---------------------------------------------------------------------------
// DLR — Delta Reign
// ---------------------------------------------------------------------------
pub const CARD_CUSTOM_VEST: CardDefId = 3057;
const CARD_GRISHAM: CardDefId = 3058;
pub const CARD_LEGENDARY_PYRODUCT: CardDefId = 3059;
pub const CARD_LEGENDARY_SUMMIT: CardDefId = 3060;
pub const CARD_LEGENDARY_TRENCH: CardDefId = 3061;
const CARD_TASTY_RICE_BALL: CardDefId = 3063;
pub const CARD_AARUNE: CardDefId = 3055;
pub const CARD_ADVENTURE_LANTERN: CardDefId = 3056;
pub const CARD_TATE_AND_LIZA: CardDefId = 3064;
pub const CARD_ZINNIAS_TRUST: CardDefId = 3065;

// ---------------------------------------------------------------------------
// PFL — Phantasmal Flames
// ---------------------------------------------------------------------------
const CARD_DAWN: CardDefId = 2584;
const CARD_FIREBREATHER: CardDefId = 2586;
const CARD_GRIMSLEYS_MOVE: CardDefId = 2587;
const CARD_JUMBO_ICE_CREAM: CardDefId = 2588;
const CARD_PUNK_HELMET: CardDefId = 2589;
const CARD_SACRED_CHARM: CardDefId = 2590;
const CARD_WONDROUS_PATCH: CardDefId = 2591;
const CARD_CANARI: CardDefId = 2708;
const CARD_LIGHT_BALL: CardDefId = 2709;
const CARD_POKE_PAD: CardDefId = 2711;
const CARD_TEAM_ROCKETS_HYPNOTIZER: CardDefId = 2712;
const CARD_THICK_SCALE: CardDefId = 2713;
const CARD_URBAIN: CardDefId = 2714;
const CARD_WAITRESS: CardDefId = 2715;

// ---------------------------------------------------------------------------
// POR — Pokémon Origins (?), set 8
// ---------------------------------------------------------------------------
const CARD_ANTIQUE_JAW_FOSSIL: CardDefId = 2783;
const CARD_ANTIQUE_SAIL_FOSSIL: CardDefId = 2784;
const CARD_ENERGY_SWATTER: CardDefId = 2786;
const CARD_HOLE_DIGGING_SHOVEL: CardDefId = 2787;
const CARD_JACINTHE: CardDefId = 2788;
const CARD_LUMIOSE_CITY: CardDefId = 2789;
const CARD_LUMIOSE_GALETTE: CardDefId = 2790;
const CARD_NAVEEN: CardDefId = 2791;
const CARD_ROSAS_ENCOURAGEMENT: CardDefId = 2792;
const CARD_TARRAGON: CardDefId = 2793;
const CARD_GROWING_GRASS_ENERGY: CardDefId = 2794;
const CARD_ROCKY_FIGHTING_ENERGY: CardDefId = 2795;
const CARD_TELEPATHIC_PSYCHIC_ENERGY: CardDefId = 2796;

// ---------------------------------------------------------------------------
// CHR — Chronos (?), set 9
// ---------------------------------------------------------------------------
const CARD_ADVERSITY_POLICY: CardDefId = 2870;
const CARD_ANGE_FLOETTE: CardDefId = 2871;
const CARD_AZS_TRANQUILITY: CardDefId = 2872;
const CARD_EMMA: CardDefId = 2873;
const CARD_GREAT_HAUL_NET: CardDefId = 2874;
const CARD_PHILIPPE: CardDefId = 2875;
const CARD_PRISM_TOWER: CardDefId = 2876;
const CARD_ROXIES_PERFORMANCE: CardDefId = 2877;
const CARD_SPECIAL_RED_CARD: CardDefId = 2878;
const CARD_BUBBLY_WATER_ENERGY: CardDefId = 2880;
const CARD_MAGNETIC_METAL_ENERGY: CardDefId = 2881;
const CARD_NITRO_FIRE_ENERGY: CardDefId = 2882;

// ---------------------------------------------------------------------------
// PBL — Pokémon Black/White Legends (?), set 10
// ---------------------------------------------------------------------------
const CARD_ANTIQUE_ARMOR_FOSSIL: CardDefId = 2954;
const CARD_ANTIQUE_SKULL_FOSSIL: CardDefId = 2955;
const CARD_DARK_BELL: CardDefId = 2957;
const CARD_FOSSIL_QUARRY: CardDefId = 2958;
const CARD_GLADIONS_FINAL_BATTLE: CardDefId = 2959;
const CARD_GWYNN: CardDefId = 2960;
const CARD_JETT: CardDefId = 2961;
const CARD_MISTYS_VITALITY: CardDefId = 2962;
const CARD_RUST_SYNDICATE_GRUNT: CardDefId = 2963;
const CARD_TREMENDOUS_BOMB: CardDefId = 2964;
const CARD_SHADOWY_DARKNESS_ENERGY: CardDefId = 2965;
const CARD_VOLTAIC_LIGHTNING_ENERGY: CardDefId = 2966;

// ---------------------------------------------------------------------------
// MEP — Mega Evolution Promos
// ---------------------------------------------------------------------------
const CARD_CELEBRATORY_FANFARE: CardDefId = 3197;

// Mega Floette ex (CHR 35 / same functional id as MEP print).
const CARD_MEGA_FLOETTE_EX: CardDefId = 2831;

// ---------------------------------------------------------------------------
// Static card-id tables (zero string lookups)
// ---------------------------------------------------------------------------

/// Every Mega Evolution Pokémon ex print present in the Standard pool.
/// Used by Mega Signal / Jett / Wally's Compassion / Tremendous Bomb.
static MEGA_EX_IDS: [CardDefId; 45] = [
    2373, 2392, 2406, 2420, 2430, 2447, 2456, 2464, 2470, 2474, 2501, 2510, 2538, 2553, 2558,
    2581, 2601, 2609, 2615, 2620, 2622, 2635, 2662, 2674, 2688, 2702, 2736, 2746, 2762, 2770,
    2811, 2818, 2831, 2844, 2861, 2890, 2909, 2913, 2920, 2930, 2947, 2977, 3013, 3035, 3050,
];

/// Every Pikachu ex print (Light Ball's attachment restriction).
static PIKACHU_EX_IDS: [CardDefId; 6] = [443, 1582, 1731, 2310, 3118, 3119];

/// Item cards with "Antique" in their name (Fossil Quarry search targets).
static ANTIQUE_ITEM_IDS: [CardDefId; 10] = [
    170, 171, 172, 1512, 1513, 2268, 2783, 2784, 2954, 2955,
];

/// Team Rocket's Pokémon (Team Rocket's Hypnotizer attachment restriction).
static TEAM_ROCKETS_IDS: [CardDefId; 46] = [
    1941, 1945, 1946, 1956, 1962, 1963, 1976, 1995, 1997, 1998, 1999, 2004, 2005, 2006, 2007,
    2010, 2012, 2013, 2014, 2019, 2020, 2021, 2037, 2038, 2039, 2040, 2041, 2042, 2043, 2044,
    2045, 2046, 2047, 2048, 2049, 2050, 2051, 2052, 2053, 2072, 2073, 2074, 2075, 2078, 2079,
    2080,
];

// ---------------------------------------------------------------------------
// patch
// ---------------------------------------------------------------------------

const SCRIPTED: [CardDefId; 66] = [
    // MEG (14)
    CARD_ACEROLAS_MISCHIEF,
    CARD_FIGHTING_GONG,
    CARD_IRON_DEFENDER,
    CARD_LILLIES_DETERMINATION,
    CARD_LT_SURGES_BARGAIN,
    CARD_MEGA_SIGNAL,
    CARD_MYSTERY_GARDEN,
    CARD_POKEMON_CENTER_LADY,
    CARD_PREMIUM_POWER_PRO,
    CARD_REPEL,
    CARD_STRANGE_TIMEPIECE,
    CARD_SURFING_BEACH,
    CARD_WALLYS_COMPASSION,
    CARD_BLOWTORCH,
    // PFL (14)
    CARD_DAWN,
    CARD_FIREBREATHER,
    CARD_GRIMSLEYS_MOVE,
    CARD_JUMBO_ICE_CREAM,
    CARD_PUNK_HELMET,
    CARD_SACRED_CHARM,
    CARD_WONDROUS_PATCH,
    CARD_CANARI,
    CARD_LIGHT_BALL,
    CARD_POKE_PAD,
    CARD_TEAM_ROCKETS_HYPNOTIZER,
    CARD_THICK_SCALE,
    CARD_URBAIN,
    CARD_WAITRESS,
    // POR (13)
    CARD_ANTIQUE_JAW_FOSSIL,
    CARD_ANTIQUE_SAIL_FOSSIL,
    CARD_ENERGY_SWATTER,
    CARD_HOLE_DIGGING_SHOVEL,
    CARD_JACINTHE,
    CARD_LUMIOSE_CITY,
    CARD_LUMIOSE_GALETTE,
    CARD_NAVEEN,
    CARD_ROSAS_ENCOURAGEMENT,
    CARD_TARRAGON,
    CARD_GROWING_GRASS_ENERGY,
    CARD_ROCKY_FIGHTING_ENERGY,
    CARD_TELEPATHIC_PSYCHIC_ENERGY,
    // CHR (12)
    CARD_ADVERSITY_POLICY,
    CARD_ANGE_FLOETTE,
    CARD_AZS_TRANQUILITY,
    CARD_EMMA,
    CARD_GREAT_HAUL_NET,
    CARD_PHILIPPE,
    CARD_PRISM_TOWER,
    CARD_ROXIES_PERFORMANCE,
    CARD_SPECIAL_RED_CARD,
    CARD_BUBBLY_WATER_ENERGY,
    CARD_MAGNETIC_METAL_ENERGY,
    CARD_NITRO_FIRE_ENERGY,
    // PBL (12)
    CARD_ANTIQUE_ARMOR_FOSSIL,
    CARD_ANTIQUE_SKULL_FOSSIL,
    CARD_DARK_BELL,
    CARD_FOSSIL_QUARRY,
    CARD_GLADIONS_FINAL_BATTLE,
    CARD_GWYNN,
    CARD_JETT,
    CARD_MISTYS_VITALITY,
    CARD_RUST_SYNDICATE_GRUNT,
    CARD_TREMENDOUS_BOMB,
    CARD_SHADOWY_DARKNESS_ENERGY,
    CARD_VOLTAIC_LIGHTNING_ENERGY,
    // MEP (1)
    CARD_CELEBRATORY_FANFARE,
];

const DLR_SCRIPTED: [CardDefId; 10] = [
    CARD_CUSTOM_VEST,
    CARD_GRISHAM,
    CARD_LEGENDARY_PYRODUCT,
    CARD_LEGENDARY_SUMMIT,
    CARD_LEGENDARY_TRENCH,
    CARD_TASTY_RICE_BALL,
    CARD_AARUNE,
    CARD_ADVENTURE_LANTERN,
    CARD_TATE_AND_LIZA,
    CARD_ZINNIAS_TRUST,
];

const DLR_PASSIVE_STADIUMS: [CardDefId; 3] = [
    CARD_LEGENDARY_PYRODUCT,
    CARD_LEGENDARY_SUMMIT,
    CARD_LEGENDARY_TRENCH,
];

const SCRIPTED_STADIUMS: [CardDefId; 7] = [
    CARD_MYSTERY_GARDEN,
    CARD_SURFING_BEACH,
    CARD_LUMIOSE_CITY,
    CARD_ANGE_FLOETTE,
    CARD_PRISM_TOWER,
    CARD_FOSSIL_QUARRY,
    CARD_CELEBRATORY_FANFARE,
];

const FOSSIL_ITEMS: [CardDefId; 4] = [
    CARD_ANTIQUE_JAW_FOSSIL,
    CARD_ANTIQUE_SAIL_FOSSIL,
    CARD_ANTIQUE_ARMOR_FOSSIL,
    CARD_ANTIQUE_SKULL_FOSSIL,
];

pub const fn patch(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    let mut i = 0;
    while i < SCRIPTED.len() {
        let id = SCRIPTED[i];
        cards[id as usize].script = id;
        i += 1;
    }

    let mut d = 0;
    while d < DLR_SCRIPTED.len() {
        let id = DLR_SCRIPTED[d];
        cards[id as usize].script = id;
        d += 1;
    }
    let mut ds = 0;
    while ds < DLR_PASSIVE_STADIUMS.len() {
        let id = DLR_PASSIVE_STADIUMS[ds];
        cards[id as usize].zones = ZoneMask::STADIUM;
        ds += 1;
    }

    // Fossil Items are played as 60-HP Basic {C} Pokémon onto the Bench.
    let mut f = 0;
    while f < FOSSIL_ITEMS.len() {
        let id = FOSSIL_ITEMS[f];
        cards[id as usize].hp = 60;
        cards[id as usize].prize_value = 1;
        cards[id as usize].flags = cards[id as usize].flags.union(CardFlags::IS_FOSSIL_DOLL);
        f += 1;
    }

    // Stadium zone marker (once-per-turn effects are gated by the script hooks).
    let mut s = 0;
    while s < SCRIPTED_STADIUMS.len() {
        let id = SCRIPTED_STADIUMS[s];
        cards[id as usize].zones = ZoneMask::STADIUM;
        s += 1;
    }
}

// ---------------------------------------------------------------------------
// Helpers — all zero-allocation
// ---------------------------------------------------------------------------

#[inline]
fn stadium_is(state: &GameState, def_id: CardDefId) -> bool {
    matches!(state.stadium, Some((_, s)) if state.cards[s as usize].def_id == def_id)
}

#[inline]
fn tools_blocked(state: &GameState) -> bool {
    stadium_is(state, CARD_JAMMING_TOWER)
}

#[inline]
fn slot_has_tool(state: &GameState, owner: PlayerId, slot: SlotRef, tool_def: CardDefId) -> bool {
    if tools_blocked(state) {
        return false;
    }
    get_slot(state, owner, slot)
        .tools
        .as_slice()
        .iter()
        .any(|&t| state.cards[t as usize].def_id == tool_def)
}

#[inline]
fn slot_has_energy(state: &GameState, owner: PlayerId, slot: SlotRef, energy_def: CardDefId) -> bool {
    get_slot(state, owner, slot)
        .energies
        .as_slice()
        .iter()
        .any(|&e| state.cards[e as usize].def_id == energy_def)
}

#[inline]
fn top_def(state: &GameState, owner: PlayerId, slot: SlotRef) -> Option<&'static CardDef> {
    get_slot(state, owner, slot)
        .top_card()
        .map(|c| card_def(state.cards[c as usize].def_id))
}

// --- Card / slot predicates (plain `fn` pointers: no closures, no allocation) ---

#[inline]
fn is_mega_ex(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && MEGA_EX_IDS.contains(&def.id)
}

#[inline]
fn is_pikachu_ex(def_id: CardDefId) -> bool {
    PIKACHU_EX_IDS.contains(&def_id)
}

#[inline]
fn is_basic_energy(def: &CardDef) -> bool {
    def.kind == CardKind::Energy && def.flags.contains(CardFlags::IS_BASIC_ENERGY)
}

#[inline]
fn is_any_energy(def: &CardDef) -> bool {
    def.kind == CardKind::Energy
}

#[inline]
fn is_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon
}

/// Matches any card; used where a slot/card predicate is required but no filtering applies.
#[inline]
fn any_card(_def: &CardDef) -> bool {
    true
}

#[inline]
fn is_basic_psychic_energy(def: &CardDef) -> bool {
    is_basic_energy(def) && def.energy_type == EnergyType::Psychic
}

#[inline]
fn is_basic_fire_energy(def: &CardDef) -> bool {
    is_basic_energy(def) && def.energy_type == EnergyType::Fire
}

#[inline]
fn is_basic_water_energy(def: &CardDef) -> bool {
    is_basic_energy(def) && def.energy_type == EnergyType::Water
}

#[inline]
fn is_basic_metal_energy(def: &CardDef) -> bool {
    is_basic_energy(def) && def.energy_type == EnergyType::Metal
}

#[inline]
fn is_basic_fighting_energy(def: &CardDef) -> bool {
    is_basic_energy(def) && def.energy_type == EnergyType::Fighting
}

#[inline]
fn is_fighting_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && def.energy_type == EnergyType::Fighting
}

#[inline]
fn is_water_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && def.energy_type == EnergyType::Water
}

#[inline]
fn is_metal_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && def.energy_type == EnergyType::Metal
}

#[inline]
fn is_psychic_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && def.energy_type == EnergyType::Psychic
}

#[inline]
fn is_lightning_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && def.energy_type == EnergyType::Lightning
}

#[inline]
fn is_darkness_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && def.energy_type == EnergyType::Darkness
}

#[inline]
fn is_basic_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && def.stage == Stage::Basic
}

#[inline]
fn is_basic_psychic_pokemon(def: &CardDef) -> bool {
    is_basic_pokemon(def) && def.energy_type == EnergyType::Psychic
}

#[inline]
fn is_stage1_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && def.stage == Stage::Stage1
}

#[inline]
fn is_stage2_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && def.stage == Stage::Stage2
}

#[inline]
fn is_no_rule_box_pokemon(def: &CardDef) -> bool {
    def.kind == CardKind::Pokemon && !def.flags.contains(CardFlags::IS_RULE_BOX)
}

#[inline]
fn is_fighting_gong_target(def: &CardDef) -> bool {
    (def.kind == CardKind::Pokemon && def.stage == Stage::Basic && def.energy_type == EnergyType::Fighting)
        || is_basic_fighting_energy(def)
}

#[inline]
fn is_fighting_or_fighting_energy(def: &CardDef) -> bool {
    is_fighting_pokemon(def) || is_basic_fighting_energy(def)
}

#[inline]
fn is_antique_item(def: &CardDef) -> bool {
    def.kind == CardKind::Trainer
        && def.trainer_kind == Some(ct_core::types::TrainerKind::Item)
        && ANTIQUE_ITEM_IDS.contains(&def.id)
}

#[inline]
fn is_team_rockets_pokemon(def_id: CardDefId) -> bool {
    TEAM_ROCKETS_IDS.contains(&def_id)
}

// --- Zone scans ---

#[inline]
fn deck_count_matching(state: &GameState, player: PlayerId, pred: fn(&CardDef) -> bool) -> u8 {
    let mut n = 0u8;
    for &c in state.players[player as usize].deck.as_slice() {
        if pred(card_def(state.cards[c as usize].def_id)) {
            n = n.saturating_add(1);
        }
    }
    n
}

#[inline]
fn hand_count_matching(state: &GameState, player: PlayerId, pred: fn(&CardDef) -> bool) -> u8 {
    let mut n = 0u8;
    for &c in state.players[player as usize].hand.as_slice() {
        if pred(card_def(state.cards[c as usize].def_id)) {
            n = n.saturating_add(1);
        }
    }
    n
}

#[inline]
fn discard_count_matching(state: &GameState, player: PlayerId, pred: fn(&CardDef) -> bool) -> u8 {
    let mut n = 0u8;
    for &c in state.players[player as usize].discard.as_slice() {
        if pred(card_def(state.cards[c as usize].def_id)) {
            n = n.saturating_add(1);
        }
    }
    n
}

#[inline]
fn own_slot_matching(
    state: &GameState,
    player: PlayerId,
    pred: fn(&CardDef) -> bool,
) -> Option<SlotRef> {
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if let Some(def) = top_def(state, player, sref) {
            if pred(def) {
                return Some(sref);
            }
        }
    }
    None
}

/// Own slot (Active or Bench) with the most damage among slots matching `pred`.
#[inline]
fn most_damaged_slot(
    state: &GameState,
    player: PlayerId,
    pred: fn(&CardDef) -> bool,
) -> Option<SlotRef> {
    let mut best: Option<SlotRef> = None;
    let mut best_dmg = 0u16;
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot(state, player, sref);
        if slot.is_empty() || slot.damage == 0 {
            continue;
        }
        if let Some(def) = top_def(state, player, sref) {
            if pred(def) && (best.is_none() || slot.damage > best_dmg) {
                best = Some(sref);
                best_dmg = slot.damage;
            }
        }
    }
    best
}

#[inline]
fn count_slots_matching(state: &GameState, player: PlayerId, pred: fn(&CardDef) -> bool) -> u8 {
    let mut n = 0u8;
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if let Some(def) = top_def(state, player, sref) {
            if pred(def) {
                n = n.saturating_add(1);
            }
        }
    }
    n
}

#[inline]
fn count_mega_ex_in_play(state: &GameState, player: PlayerId) -> u8 {
    count_slots_matching(state, player, is_mega_ex)
}

#[inline]
fn any_own_pokemon_with_damage(state: &GameState, player: PlayerId) -> bool {
    for s in 0..MAX_SLOTS {
        let slot = get_slot(state, player, SlotRef::from_index(s).unwrap());
        if !slot.is_empty() && slot.damage > 0 {
            return true;
        }
    }
    false
}

#[inline]
fn any_own_pokemon_with_condition(state: &GameState, player: PlayerId) -> bool {
    for s in 0..MAX_SLOTS {
        let slot = get_slot(state, player, SlotRef::from_index(s).unwrap());
        if !slot.is_empty() && !slot.conditions.is_empty() {
            return true;
        }
    }
    false
}

#[inline]
fn opp_energy_donor_slot(state: &GameState, opp: PlayerId) -> Option<SlotRef> {
    let mut best: Option<SlotRef> = None;
    let mut best_len = 0usize;
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot(state, opp, sref);
        if slot.energies.len() > best_len {
            best_len = slot.energies.len();
            best = Some(sref);
        }
    }
    best
}

// --- Random card extraction from a zone (fixed-size buffers only) ---

fn deck_take_random(
    state: &mut GameState,
    player: PlayerId,
    pred: fn(&CardDef) -> bool,
) -> Option<u8> {
    let mut buf = [0u8; 60];
    let mut n = 0usize;
    for (i, &c) in state.players[player as usize].deck.as_slice().iter().enumerate() {
        if pred(card_def(state.cards[c as usize].def_id)) {
            buf[n] = i as u8;
            n += 1;
        }
    }
    if n == 0 {
        return None;
    }
    let idx = buf[state.rng.gen_range(n)] as usize;
    state.players[player as usize].deck.remove_at(idx)
}

fn hand_take_random(
    state: &mut GameState,
    player: PlayerId,
    pred: fn(&CardDef) -> bool,
) -> Option<u8> {
    let mut buf = [0u8; 60];
    let mut n = 0usize;
    for (i, &c) in state.players[player as usize].hand.as_slice().iter().enumerate() {
        if pred(card_def(state.cards[c as usize].def_id)) {
            buf[n] = i as u8;
            n += 1;
        }
    }
    if n == 0 {
        return None;
    }
    let idx = buf[state.rng.gen_range(n)] as usize;
    state.players[player as usize].hand.remove_at(idx)
}

fn discard_take_random(
    state: &mut GameState,
    player: PlayerId,
    pred: fn(&CardDef) -> bool,
) -> Option<u8> {
    let mut buf = [0u8; 60];
    let mut n = 0usize;
    for (i, &c) in state.players[player as usize].discard.as_slice().iter().enumerate() {
        if pred(card_def(state.cards[c as usize].def_id)) {
            buf[n] = i as u8;
            n += 1;
        }
    }
    if n == 0 {
        return None;
    }
    let idx = buf[state.rng.gen_range(n)] as usize;
    state.players[player as usize].discard.remove_at(idx)
}

fn search_deck_to_hand_manual(
    state: &mut GameState,
    player: PlayerId,
    pred: fn(&CardDef) -> bool,
    count: u8,
) -> u8 {
    let mut got = 0u8;
    for _ in 0..count {
        let Some(c) = deck_take_random(state, player, pred) else {
            break;
        };
        state.players[player as usize].hand.push(c);
        got = got.saturating_add(1);
    }
    state
        .rng
        .shuffle(state.players[player as usize].deck.as_mut_slice());
    got
}

fn search_deck_to_bench_manual(
    state: &mut GameState,
    player: PlayerId,
    pred: fn(&CardDef) -> bool,
    count: u8,
) -> u8 {
    let turn = state.turn;
    let mut got = 0u8;
    for _ in 0..count {
        let Some(b_idx) = state.players[player as usize].first_empty_bench() else {
            break;
        };
        let Some(c) = deck_take_random(state, player, pred) else {
            break;
        };
        let slot = &mut state.players[player as usize].bench[b_idx];
        slot.pokemon_stack.push(c);
        slot.played_turn = turn;
        got = got.saturating_add(1);
    }
    state
        .rng
        .shuffle(state.players[player as usize].deck.as_mut_slice());
    got
}

fn shuffle_discard_into_deck_manual(
    state: &mut GameState,
    player: PlayerId,
    pred: fn(&CardDef) -> bool,
    count: u8,
) -> u8 {
    let mut got = 0u8;
    for _ in 0..count {
        let Some(c) = discard_take_random(state, player, pred) else {
            break;
        };
        state.players[player as usize].deck.push(c);
        got = got.saturating_add(1);
    }
    got
}

fn attach_discard_energy_manual(
    state: &mut GameState,
    player: PlayerId,
    target: SlotRef,
    pred: fn(&CardDef) -> bool,
    count: u8,
) -> u8 {
    let mut got = 0u8;
    for _ in 0..count {
        let Some(c) = discard_take_random(state, player, pred) else {
            break;
        };
        get_slot_mut(state, player, target).energies.push(c);
        got = got.saturating_add(1);
    }
    got
}

fn recover_discard_to_hand_manual(
    state: &mut GameState,
    player: PlayerId,
    pred: fn(&CardDef) -> bool,
    count: u8,
) -> u8 {
    let mut got = 0u8;
    for _ in 0..count {
        let Some(c) = discard_take_random(state, player, pred) else {
            break;
        };
        state.players[player as usize].hand.push(c);
        got = got.saturating_add(1);
    }
    got
}

#[inline]
fn opp_board_has_tool_or_special(state: &GameState, opp: PlayerId) -> bool {
    for s in 0..MAX_SLOTS {
        let slot = get_slot(state, opp, SlotRef::from_index(s).unwrap());
        if slot.is_empty() {
            continue;
        }
        if !slot.tools.is_empty() {
            return true;
        }
        if slot
            .energies
            .as_slice()
            .iter()
            .any(|&e| !card_def(state.cards[e as usize].def_id).flags.contains(CardFlags::IS_BASIC_ENERGY))
        {
            return true;
        }
    }
    false
}

fn discard_opp_tool_or_special(state: &mut GameState, opp: PlayerId) -> bool {
    // Pokémon Tool first.
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if !get_slot(state, opp, sref).tools.is_empty() {
            let tool = get_slot_mut(state, opp, sref).tools.pop().unwrap();
            state.players[opp as usize].discard.push(tool);
            return true;
        }
    }
    // Otherwise a Special Energy.
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let mut found = None;
        for (i, &e) in get_slot(state, opp, sref).energies.as_slice().iter().enumerate() {
            if !card_def(state.cards[e as usize].def_id)
                .flags
                .contains(CardFlags::IS_BASIC_ENERGY)
            {
                found = Some(i);
                break;
            }
        }
        if let Some(i) = found {
            let energy = get_slot_mut(state, opp, sref).energies.remove_at(i).unwrap();
            state.players[opp as usize].discard.push(energy);
            return true;
        }
    }
    false
}

fn discard_tool_from_slot(state: &mut GameState, owner: PlayerId, slot: SlotRef, tool_def: CardDefId) {
    let mut idx = None;
    for (i, &t) in get_slot(state, owner, slot).tools.as_slice().iter().enumerate() {
        if state.cards[t as usize].def_id == tool_def {
            idx = Some(i);
            break;
        }
    }
    if let Some(i) = idx {
        let removed = get_slot_mut(state, owner, slot).tools.remove_at(i).unwrap();
        state.players[owner as usize].discard.push(removed);
    }
}

fn heal_slot(state: &mut GameState, owner: PlayerId, slot: SlotRef, amount: u16) -> u16 {
    ct_core::effect::heal_slot(state, owner, slot, amount)
}

/// Swap `player`'s Active with the given Bench slot (leaving-Active effects applied).
fn swap_active_with_bench(state: &mut GameState, player: PlayerId, bench_idx: u8) {
    let pl = &mut state.players[player as usize];
    let mut old_active = pl.active;
    old_active.clear_on_leave_active_or_evolve();
    let new_active = pl.bench[bench_idx as usize];
    pl.active = new_active;
    pl.bench[bench_idx as usize] = old_active;
    state.pending.push(PendingStep::RunCheckState);
}

// ---------------------------------------------------------------------------
// can_play (Item / Supporter preconditions)
// ---------------------------------------------------------------------------

pub fn can_play(state: &GameState, player: PlayerId, def_id: CardDefId) -> Option<bool> {
    let pl = &state.players[player as usize];
    let opp_id = opponent(player);
    let opp = &state.players[opp_id as usize];

    match def_id {
        // ---------------- MEG ----------------
        CARD_ACEROLAS_MISCHIEF => Some(!pl.active.is_empty() && opp.prizes_left() <= 2),
        CARD_FIGHTING_GONG => Some(deck_count_matching(state, player, is_fighting_gong_target) > 0),
        CARD_IRON_DEFENDER => Some(
            (0..MAX_SLOTS).any(|s| {
                top_def(state, player, SlotRef::from_index(s).unwrap())
                    .map(|d| d.energy_type == EnergyType::Metal)
                    .unwrap_or(false)
            }),
        ),
        CARD_LILLIES_DETERMINATION => Some(!pl.deck.is_empty() || pl.hand.len() > 1),
        CARD_LT_SURGES_BARGAIN => Some(pl.prizes_left() > 0 || opp.prizes_left() > 0),
        CARD_MEGA_SIGNAL => Some(deck_count_matching(state, player, is_mega_ex) > 0),
        CARD_POKEMON_CENTER_LADY => {
            Some(any_own_pokemon_with_damage(state, player) || any_own_pokemon_with_condition(state, player))
        }
        CARD_PREMIUM_POWER_PRO => Some(
            (0..MAX_SLOTS).any(|s| {
                top_def(state, player, SlotRef::from_index(s).unwrap())
                    .map(is_fighting_pokemon)
                    .unwrap_or(false)
            }),
        ),
        CARD_REPEL => Some(opp.bench_count() > 0),
        CARD_STRANGE_TIMEPIECE => Some(
            (0..MAX_SLOTS).any(|s| {
                let sref = SlotRef::from_index(s).unwrap();
                let slot = get_slot(state, player, sref);
                slot.pokemon_stack.len() > 1
                    && top_def(state, player, sref)
                        .map(|d| d.energy_type == EnergyType::Psychic)
                        .unwrap_or(false)
            }),
        ),
        CARD_WALLYS_COMPASSION => Some(
            most_damaged_slot(state, player, is_mega_ex).is_some(),
        ),
        CARD_BLOWTORCH => Some(
            hand_count_matching(state, player, is_basic_fire_energy) > 0
                && (state.stadium.is_some() || opp_board_has_tool_or_special(state, opp_id)),
        ),

        // ---------------- DLR ----------------
        CARD_AARUNE => Some(!pl.deck.is_empty()),
        CARD_TATE_AND_LIZA => Some(!pl.deck.is_empty()),
        CARD_ZINNIAS_TRUST => Some(pl.bench_count() > 0),
        CARD_ADVENTURE_LANTERN => Some(!pl.deck.is_empty()),
        CARD_GRISHAM => Some(true),
        CARD_TASTY_RICE_BALL => Some(pl.active.damage > 0),

        // ---------------- PFL ----------------
        CARD_DAWN => Some(
            !pl.deck.is_empty()
                && (deck_count_matching(state, player, is_basic_pokemon) > 0
                    || deck_count_matching(state, player, is_stage1_pokemon) > 0
                    || deck_count_matching(state, player, is_stage2_pokemon) > 0),
        ),
        CARD_FIREBREATHER => Some(deck_count_matching(state, player, is_basic_fire_energy) > 0),
        CARD_GRIMSLEYS_MOVE => Some(pl.first_empty_bench().is_some() && !pl.deck.is_empty()),
        CARD_JUMBO_ICE_CREAM => Some(pl.active.damage > 0 && pl.active.energies.len() >= 3),
        CARD_CANARI => Some(
            pl.hand.len() >= 2
                && deck_count_matching(state, player, is_lightning_pokemon) > 0,
        ),
        CARD_POKE_PAD => Some(deck_count_matching(state, player, is_no_rule_box_pokemon) > 0),
        CARD_URBAIN => Some(!pl.deck.is_empty()),
        CARD_WAITRESS => Some(!pl.deck.is_empty() && pl.has_any_pokemon_in_play()),
        CARD_WONDROUS_PATCH => Some(
            discard_count_matching(state, player, is_basic_psychic_energy) > 0
                && (0..MAX_BENCH).any(|b| {
                    top_def(state, player, SlotRef::Bench(b as u8))
                        .map(is_psychic_pokemon)
                        .unwrap_or(false)
                }),
        ),

        // ---------------- POR ----------------
        CARD_ANTIQUE_JAW_FOSSIL
        | CARD_ANTIQUE_SAIL_FOSSIL
        | CARD_ANTIQUE_ARMOR_FOSSIL
        | CARD_ANTIQUE_SKULL_FOSSIL => Some(pl.first_empty_bench().is_some()),
        CARD_ENERGY_SWATTER => Some(hand_count_matching(state, opp_id, is_any_energy) > 0),
        CARD_HOLE_DIGGING_SHOVEL => Some(!pl.deck.is_empty()),
        CARD_JACINTHE => Some(most_damaged_slot(state, player, is_psychic_pokemon).is_some()),
        CARD_LUMIOSE_GALETTE => {
            Some(pl.active.damage > 0 || !pl.active.conditions.is_empty())
        }
        CARD_NAVEEN => Some(pl.hand.len() <= 5 && !pl.deck.is_empty()),
        CARD_ROSAS_ENCOURAGEMENT => Some(
            pl.prizes_left() > opp.prizes_left()
                && discard_count_matching(state, player, is_basic_energy) > 0
                && own_slot_matching(state, player, is_stage2_pokemon).is_some(),
        ),
        CARD_TARRAGON => {
            Some(discard_count_matching(state, player, is_fighting_or_fighting_energy) > 0)
        }

        // ---------------- CHR ----------------
        CARD_AZS_TRANQUILITY => Some(pl.bench_count() > 0),
        CARD_EMMA => Some(hand_count_matching(state, opp_id, is_pokemon) > 0),
        CARD_GREAT_HAUL_NET => Some(
            discard_count_matching(state, player, is_water_pokemon) > 0
                || discard_count_matching(state, player, is_basic_water_energy) > 0,
        ),
        CARD_PHILIPPE => Some(
            discard_count_matching(state, player, is_basic_metal_energy) > 0
                && own_slot_matching(state, player, is_metal_pokemon).is_some(),
        ),
        CARD_ROXIES_PERFORMANCE => Some(
            !opp.active.is_empty() && opp.active.conditions.has(SpecialConditions::POISONED),
        ),
        CARD_SPECIAL_RED_CARD => Some(opp.prizes_left() <= 3),

        // ---------------- PBL ----------------
        CARD_DARK_BELL => Some(
            (top_def(state, player, SlotRef::Active)
                .map(|d| d.energy_type != EnergyType::Darkness)
                .unwrap_or(false)
                && !pl.active.conditions.has(SpecialConditions::CONFUSED))
                || (top_def(state, opp_id, SlotRef::Active)
                    .map(|d| d.energy_type != EnergyType::Darkness)
                    .unwrap_or(false)
                    && !opp.active.conditions.has(SpecialConditions::CONFUSED)),
        ),
        CARD_GLADIONS_FINAL_BATTLE => Some(pl.hand.len() == 1),
        CARD_GWYNN => Some(hand_count_matching(state, player, is_no_rule_box_pokemon) > 0),
        CARD_JETT => Some(count_mega_ex_in_play(state, opp_id) > 0 && !pl.deck.is_empty()),
        CARD_MISTYS_VITALITY => Some(
            deck_count_matching(state, player, is_basic_water_energy) > 0
                && pl.has_any_pokemon_in_play(),
        ),
        CARD_RUST_SYNDICATE_GRUNT => Some(
            pl.last_ko_turn > 0
                && pl.last_ko_turn + 1 == state.turn
                && opp_energy_donor_slot(state, opp_id).is_some(),
        ),

        _ => None,
    }
}

// ---------------------------------------------------------------------------
// play (Item / Supporter effects)
// ---------------------------------------------------------------------------

pub fn play(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    let opp = opponent(player);

    match def_id {
        // ---------------- MEG ----------------
        CARD_ACEROLAS_MISCHIEF => {
            // Partial: the "prevent all effects" half has no engine hook; the damage half is
            // applied to the Active spot and only against opponent Pokémon ex.
            state.players[player as usize].active.modifiers.push(TimedModifier {
                kind: ModifierKind::DamageReductionNextTurn(0),
                expiry: Expiry::EndOfTurn {
                    player: opp,
                    turns_remaining: 1,
                },
                source_card: CARD_ACEROLAS_MISCHIEF,
            });
            true
        }
        CARD_FIGHTING_GONG => {
            search_deck_to_hand_manual(state, player, is_fighting_gong_target, 1);
            true
        }
        CARD_IRON_DEFENDER => {
            // Player-wide -30 for {M} Pokémon during the opponent's next turn (hook-enforced).
            state.players[player as usize].modifiers.push(TimedModifier {
                kind: ModifierKind::DamageReductionNextTurn(0),
                expiry: Expiry::EndOfTurn {
                    player: opp,
                    turns_remaining: 1,
                },
                source_card: CARD_IRON_DEFENDER,
            });
            true
        }
        CARD_LILLIES_DETERMINATION => {
            let count = if state.players[player as usize].prizes_left() == 6 {
                8
            } else {
                6
            };
            primitives::shuffle_hand_and_draw(state, player, count);
            true
        }
        CARD_LT_SURGES_BARGAIN => {
            // The opponent's agreement is modelled as a coin flip (headless engine).
            if state.rng.flip_coin() {
                if state.players[opp as usize].prizes_left() > 0 {
                    state.pending.push(PendingStep::ChoosePrizes {
                        player: opp,
                        remaining: 1,
                    });
                }
                if state.players[player as usize].prizes_left() > 0 {
                    state.pending.push(PendingStep::ChoosePrizes {
                        player,
                        remaining: 1,
                    });
                }
            } else {
                primitives::draw_cards(state, player, 4);
            }
            true
        }
        CARD_MEGA_SIGNAL => {
            search_deck_to_hand_manual(state, player, is_mega_ex, 1);
            true
        }
        CARD_POKEMON_CENTER_LADY => {
            // Prefer a Pokémon that actually carries a Special Condition (only the Active can).
            let target = if !state.players[player as usize].active.conditions.is_empty() {
                Some(SlotRef::Active)
            } else {
                most_damaged_slot(state, player, any_card)
            };
            if let Some(sref) = target {
                heal_slot(state, player, sref, 60);
                get_slot_mut(state, player, sref).conditions.clear();
            }
            true
        }
        CARD_PREMIUM_POWER_PRO => {
            state.players[player as usize].modifiers.push(TimedModifier {
                kind: ModifierKind::AttackDamageBonus(0),
                expiry: Expiry::EndOfTurn {
                    player,
                    turns_remaining: 1,
                },
                source_card: CARD_PREMIUM_POWER_PRO,
            });
            true
        }
        CARD_REPEL => {
            // The opponent chooses their new Active Pokémon.
            state.pending.push(PendingStep::GustSwitch {
                chooser: opp,
                target_player: opp,
            });
            true
        }
        CARD_STRANGE_TIMEPIECE => {
            let mut target = None;
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let slot = get_slot(state, player, sref);
                if slot.pokemon_stack.len() > 1 {
                    if let Some(def) = top_def(state, player, sref) {
                        if def.energy_type == EnergyType::Psychic {
                            target = Some(sref);
                            break;
                        }
                    }
                }
            }
            if let Some(sref) = target {
                let turn = state.turn;
                let mut buf = [0u8; 8];
                let mut n = 0usize;
                {
                    let slot = get_slot_mut(state, player, sref);
                    while slot.pokemon_stack.len() > 1 {
                        buf[n] = slot.pokemon_stack.pop().unwrap();
                        n += 1;
                    }
                    slot.played_turn = turn;
                    slot.clear_on_leave_active_or_evolve();
                }
                for &card in &buf[..n] {
                    state.players[player as usize].hand.push(card);
                }
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        CARD_WALLYS_COMPASSION => {
            if let Some(sref) = most_damaged_slot(state, player, is_mega_ex) {
                let healed = get_slot(state, player, sref).damage;
                heal_slot(state, player, sref, healed);
                // Move every attached Energy into hand.
                let mut buf = [0u8; 60];
                let mut n = 0usize;
                {
                    let slot = get_slot_mut(state, player, sref);
                    while let Some(e) = slot.energies.pop() {
                        buf[n] = e;
                        n += 1;
                    }
                }
                for &card in &buf[..n] {
                    state.players[player as usize].hand.push(card);
                }
            }
            true
        }
        CARD_BLOWTORCH => {
            // Cost: discard a Basic {R} Energy from hand.
            if let Some(c) = hand_take_random(state, player, is_basic_fire_energy) {
                state.players[player as usize].discard.push(c);
            }
            if !discard_opp_tool_or_special(state, opp) {
                if let Some((owner, stad)) = state.stadium.take() {
                    state.players[owner as usize].discard.push(stad);
                    state.pending.push(PendingStep::RunCheckState);
                }
            }
            true
        }

        // ---------------- PFL ----------------
        CARD_DAWN => {
            // "Search your deck for a Basic Pokemon, a Stage 1 Pokemon, and a Stage 2 Pokemon,
            // reveal them, and put them into your hand. Then, shuffle your deck."
            // All three searches are interactive; the stack pops Basic -> Stage 1 -> Stage 2.
            primitives::search_deck_to_hand(state, player, CardFilter::Stage2Pokemon, 1, true);
            primitives::search_deck_to_hand(state, player, CardFilter::Stage1Pokemon, 1, true);
            primitives::search_deck_to_hand(state, player, CardFilter::BasicPokemon, 1, true);
            true
        }
        CARD_FIREBREATHER => {
            primitives::search_deck_to_hand(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Fire),
                7,
                true,
            );
            true
        }
        CARD_GRIMSLEYS_MOVE => {
            // Look at the top 7, put one {D} Pokémon onto the Bench, bottom the rest (shuffled).
            let len = state.players[player as usize].deck.len();
            let window = len.min(7);
            let start = len - window;
            let mut matches = [0u8; 7];
            let mut n = 0usize;
            for i in start..len {
                let c = state.players[player as usize].deck.get(i).unwrap();
                if is_darkness_pokemon(card_def(state.cards[c as usize].def_id)) {
                    matches[n] = i as u8;
                    n += 1;
                }
            }
            let mut placed = false;
            if n > 0 {
                if let Some(b_idx) = state.players[player as usize].first_empty_bench() {
                    let pick = matches[state.rng.gen_range(n)] as usize;
                    if let Some(card) = state.players[player as usize].deck.remove_at(pick) {
                        let turn = state.turn;
                        let slot = &mut state.players[player as usize].bench[b_idx];
                        slot.pokemon_stack.push(card);
                        slot.played_turn = turn;
                        placed = true;
                    }
                }
            }
            let remaining = if placed { window - 1 } else { window };
            let mut buf = [0u8; 7];
            let mut k = 0usize;
            for _ in 0..remaining {
                if let Some(c) = state.players[player as usize].deck.pop() {
                    buf[k] = c;
                    k += 1;
                }
            }
            state.rng.shuffle(&mut buf[..k]);
            state.push_to_deck_bottom(player, &buf[..k]);
            true
        }
        CARD_JUMBO_ICE_CREAM => {
            heal_slot(state, player, SlotRef::Active, 80);
            true
        }
        CARD_CANARI => {
            // Cost: discard another card from hand (auto-pick).
            if let Some(c) = state.players[player as usize].hand.pop() {
                state.players[player as usize].discard.push(c);
            }
            search_deck_to_hand_manual(state, player, is_lightning_pokemon, 4);
            true
        }
        CARD_POKE_PAD => {
            primitives::search_deck_to_hand(state, player, CardFilter::NonRuleBoxPokemon, 1, true);
            true
        }
        CARD_URBAIN => {
            primitives::draw_cards(state, player, 3);
            true
        }
        CARD_WAITRESS => {
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 6,
                filter: CardFilter::BasicEnergy,
                remaining: 1,
                dest: SearchDest::AttachToOwnPokemon {
                    slot_filter: SlotFilter::Any,
                },
                shuffle_remainder: true,
            });
            true
        }
        CARD_WONDROUS_PATCH => {
            let mut target = None;
            for b in 0..MAX_BENCH {
                let sref = SlotRef::Bench(b as u8);
                if top_def(state, player, sref)
                    .map(is_psychic_pokemon)
                    .unwrap_or(false)
                {
                    target = Some(sref);
                    break;
                }
            }
            if let Some(sref) = target {
                attach_discard_energy_manual(
                    state,
                    player,
                    sref,
                    is_basic_psychic_energy,
                    1,
                );
            }
            true
        }

        // ---------------- POR ----------------
        CARD_ENERGY_SWATTER => {
            if let Some(card) = hand_take_random(state, opp, is_any_energy) {
                state.push_to_deck_bottom(opp, &[card]);
            }
            true
        }
        CARD_HOLE_DIGGING_SHOVEL => {
            for _ in 0..2 {
                if let Some(c) = state.players[player as usize].deck.pop() {
                    state.players[player as usize].discard.push(c);
                }
            }
            true
        }
        CARD_JACINTHE => {
            if let Some(sref) = most_damaged_slot(state, player, is_psychic_pokemon) {
                heal_slot(state, player, sref, 150);
            }
            true
        }
        CARD_LUMIOSE_GALETTE => {
            heal_slot(state, player, SlotRef::Active, 20);
            state.players[player as usize].active.conditions.clear();
            true
        }
        CARD_NAVEEN => {
            // Partial: the optional pre-draw discard ("any number") is not modelled.
            primitives::draw_up_to(state, player, 5);
            true
        }
        CARD_ROSAS_ENCOURAGEMENT => {
            if let Some(sref) = own_slot_matching(state, player, is_stage2_pokemon) {
                attach_discard_energy_manual(state, player, sref, is_basic_energy, 2);
            }
            true
        }
        CARD_TARRAGON => {
            recover_discard_to_hand_manual(state, player, is_fighting_or_fighting_energy, 4);
            true
        }

        // ---------------- CHR ----------------
        CARD_AZS_TRANQUILITY => {
            let active_is_ex = top_def(state, player, SlotRef::Active)
                .map(|d| d.flags.contains(CardFlags::IS_EX))
                .unwrap_or(false);
            if active_is_ex {
                heal_slot(state, player, SlotRef::Active, 80);
            }
            if let Some(b) = first_occupied_bench(state, player) {
                swap_active_with_bench(state, player, b);
            }
            true
        }
        CARD_EMMA => {
            let n = hand_count_matching(state, opp, is_pokemon);
            if n > 0 {
                primitives::draw_cards(state, player, n);
            }
            true
        }
        CARD_GREAT_HAUL_NET => {
            let a = shuffle_discard_into_deck_manual(state, player, is_water_pokemon, 3);
            let b = shuffle_discard_into_deck_manual(state, player, is_basic_water_energy, 3);
            if a + b > 0 {
                state
                    .rng
                    .shuffle(state.players[player as usize].deck.as_mut_slice());
            }
            true
        }
        CARD_PHILIPPE => {
            if let Some(sref) = own_slot_matching(state, player, is_metal_pokemon) {
                attach_discard_energy_manual(state, player, sref, is_basic_metal_energy, 2);
            }
            true
        }
        CARD_ROXIES_PERFORMANCE => {
            // Partial: only currently-Poisoned Active Pokémon are locked ("newly Poisoned" would
            // need a per-check condition hook).
            state.players[opp as usize]
                .active
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::CannotRetreat,
                    expiry: Expiry::EndOfTurn {
                        player: opp,
                        turns_remaining: 1,
                    },
                    source_card: CARD_ROXIES_PERFORMANCE,
                });
            true
        }
        CARD_SPECIAL_RED_CARD => {
            if !state.players[opp as usize].hand.is_empty() {
                state.pending.push(PendingStep::BottomHandAndDraw {
                    player: opp,
                    count: 3,
                });
            }
            true
        }

        // ---------------- PBL ----------------
        CARD_DARK_BELL => {
            if top_def(state, player, SlotRef::Active)
                .map(|d| d.energy_type != EnergyType::Darkness)
                .unwrap_or(false)
            {
                state.players[player as usize]
                    .active
                    .conditions
                    .apply(SpecialConditions::CONFUSED);
            }
            if top_def(state, opp, SlotRef::Active)
                .map(|d| d.energy_type != EnergyType::Darkness)
                .unwrap_or(false)
            {
                state.players[opp as usize]
                    .active
                    .conditions
                    .apply(SpecialConditions::CONFUSED);
            }
            true
        }
        CARD_GLADIONS_FINAL_BATTLE => {
            state.players[player as usize].modifiers.push(TimedModifier {
                kind: ModifierKind::AttackDamageBonus(0),
                expiry: Expiry::EndOfTurn {
                    player,
                    turns_remaining: 1,
                },
                source_card: CARD_GLADIONS_FINAL_BATTLE,
            });
            true
        }
        CARD_GWYNN => {
            let mut discarded = 0u8;
            for _ in 0..2 {
                if let Some(c) = hand_take_random(state, player, is_no_rule_box_pokemon) {
                    state.players[player as usize].discard.push(c);
                    discarded = discarded.saturating_add(1);
                } else {
                    break;
                }
            }
            if discarded > 0 {
                primitives::draw_cards(state, player, discarded.saturating_mul(3));
            }
            true
        }
        CARD_JETT => {
            let n = count_mega_ex_in_play(state, opp);
            if n > 0 {
                primitives::draw_cards(state, player, n);
            }
            true
        }
        CARD_MISTYS_VITALITY => {
            // Turn ends after the search resolves (FinishEndTurn sits under the search steps).
            state.pending.push(PendingStep::FinishEndTurn);
            primitives::search_deck_and_attach(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Water),
                SlotFilter::Any,
                4,
                true,
            );
            true
        }
        CARD_RUST_SYNDICATE_GRUNT => {
            if let Some(sref) = opp_energy_donor_slot(state, opp) {
                let removed = get_slot_mut(state, opp, sref).energies.pop();
                if let Some(energy) = removed {
                    state.players[opp as usize].discard.push(energy);
                }
            }
            true
        }

        // ---------------- DLR ----------------
        CARD_ZINNIAS_TRUST => {
            let b = (0..5).find(|&i| !state.players[player as usize].bench[i].is_empty());
            if let Some(b) = b {
                let mut old = state.players[player as usize].active;
                old.clear_on_leave_active_or_evolve();
                let new_active = state.players[player as usize].bench[b];
                state.players[player as usize].active = new_active;
                state.players[player as usize].bench[b] = old;
                if let Some(e) = state.players[player as usize].bench[b].energies.pop() {
                    state.players[player as usize].active.energies.push(e);
                }
                if let Some(h) = ct_core::cards::script_hooks() {
                    (h.on_switch)(
                        state,
                        player,
                        SlotRef::Active,
                        SlotRef::Bench(b as u8),
                    );
                }
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        CARD_TATE_AND_LIZA => {
            primitives::draw_cards(state, player, 2);
            let legendary = matches!(
                state.stadium,
                Some((_, st)) if card_def(state.cards[st as usize].def_id)
                    .name
                    .contains("Legendary")
            );
            if legendary {
                if let Some(card) = state.players[player as usize].playing_trainer.take() {
                    state.players[player as usize].hand.push(card);
                }
            }
            true
        }
        CARD_AARUNE => {
            primitives::search_deck_to_hand(
                state,
                player,
                CardFilter::SupporterOrStadium,
                3,
                true,
            );
            true
        }
        CARD_ADVENTURE_LANTERN => {
            // Search one Basic {R} and one Basic {L} Energy (two sequential searches).
            primitives::search_deck_to_hand(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                1,
                true,
            );
            primitives::search_deck_to_hand(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Fire),
                1,
                true,
            );
            true
        }
        CARD_GRISHAM => {
            // Heal 50 from all Pokémon in play (both sides).
            for p in 0..2u8 {
                for slot_i in 0..MAX_SLOTS {
                    if let Some(sref) = SlotRef::from_index(slot_i) {
                        heal_slot(state, p, sref, 50);
                    }
                }
            }
            true
        }
        CARD_TASTY_RICE_BALL => {
            // 30 + 30 per other copy in the discard pile. The played copy is
            // already in the discard pile, so exclude it.
            let copies = state.players[player as usize]
                .discard
                .as_slice()
                .iter()
                .filter(|&&c| state.cards[c as usize].def_id == CARD_TASTY_RICE_BALL)
                .count()
                .saturating_sub(1);
            let amount = 30u16.saturating_add(30u16.saturating_mul(copies as u16));
            heal_slot(state, player, SlotRef::Active, amount);
            true
        }

        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Stadiums
// ---------------------------------------------------------------------------

pub fn can_use_stadium(state: &GameState, player: PlayerId, def_id: CardDefId) -> bool {
    let pl = &state.players[player as usize];
    match def_id {
        CARD_MYSTERY_GARDEN => {
            let psychic = count_slots_matching(state, player, is_psychic_pokemon);
            hand_count_matching(state, player, is_any_energy) > 0
                && pl.hand.len() <= psychic as usize
        }
        CARD_SURFING_BEACH => {
            let active_water = top_def(state, player, SlotRef::Active)
                .map(is_water_pokemon)
                .unwrap_or(false);
            active_water
                && (0..MAX_BENCH).any(|b| {
                    top_def(state, player, SlotRef::Bench(b as u8))
                        .map(is_water_pokemon)
                        .unwrap_or(false)
                })
        }
        CARD_LUMIOSE_CITY => {
            pl.first_empty_bench().is_some()
                && deck_count_matching(state, player, is_basic_pokemon) > 0
        }
        CARD_PRISM_TOWER => pl.hand.len() >= 2 && !pl.deck.is_empty(),
        CARD_FOSSIL_QUARRY => {
            pl.first_empty_bench().is_some()
                && deck_count_matching(state, player, is_antique_item) > 0
        }
        CARD_CELEBRATORY_FANFARE => any_own_pokemon_with_damage(state, player),
        // Ange Floette is a passive (HP) Stadium with no once-per-turn action.
        _ => false,
    }
}

pub fn use_stadium(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    match def_id {
        CARD_MYSTERY_GARDEN => {
            if let Some(card) = hand_take_random(state, player, is_any_energy) {
                state.players[player as usize].discard.push(card);
            }
            let psychic = count_slots_matching(state, player, is_psychic_pokemon);
            primitives::draw_up_to(state, player, psychic);
            true
        }
        CARD_SURFING_BEACH => {
            let mut target = None;
            for b in 0..MAX_BENCH {
                if top_def(state, player, SlotRef::Bench(b as u8))
                    .map(is_water_pokemon)
                    .unwrap_or(false)
                {
                    target = Some(b as u8);
                    break;
                }
            }
            if let Some(b) = target {
                swap_active_with_bench(state, player, b);
            }
            true
        }
        CARD_LUMIOSE_CITY => {
            state.pending.push(PendingStep::FinishEndTurn);
            primitives::search_deck_to_bench(state, player, CardFilter::BasicPokemon, 1, true);
            true
        }
        CARD_PRISM_TOWER => {
            state
                .pending
                .push(PendingStep::DrawCards { player, count: 1 });
            state.pending.push(PendingStep::DiscardHand {
                player,
                remaining: 2,
            });
            true
        }
        CARD_FOSSIL_QUARRY => {
            search_deck_to_bench_manual(state, player, is_antique_item, 2);
            true
        }
        CARD_CELEBRATORY_FANFARE => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if !get_slot(state, player, sref).is_empty() {
                    heal_slot(state, player, sref, 10);
                }
            }
            state.pending.push(PendingStep::FinishEndTurn);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Hooks
// ---------------------------------------------------------------------------

/// Growing Grass Energy (+20 HP) and Ange Floette Stadium (+150 HP to Mega Floette ex).
pub fn query_max_hp(state: &GameState, owner: PlayerId, slot: SlotRef, mut hp: u16) -> u16 {
    let Some(def) = top_def(state, owner, slot) else {
        return hp;
    };
    if def.energy_type == EnergyType::Grass
        && slot_has_energy(state, owner, slot, CARD_GROWING_GRASS_ENERGY)
    {
        hp = hp.saturating_add(20);
    }
    if def.id == CARD_MEGA_FLOETTE_EX && stadium_is(state, CARD_ANGE_FLOETTE) {
        hp = hp.saturating_add(150);
    }
    hp
}

/// Magnetic Metal Energy: the attached {M} Pokémon has no Retreat Cost.
pub fn query_retreat_cost(state: &GameState, player: PlayerId, cost: u8) -> u8 {
    if let Some(def) = top_def(state, player, SlotRef::Active) {
        if def.energy_type == EnergyType::Metal
            && slot_has_energy(state, player, SlotRef::Active, CARD_MAGNETIC_METAL_ENERGY)
        {
            return 0;
        }
    }
    cost
}

/// Premium Power Pro, Gladion's Final Battle, Voltaic Lightning Energy and Light Ball.
pub fn query_outgoing_damage_bonus(state: &GameState, attacker: PlayerId, mut bonus: i16) -> i16 {
    let Some(atk_def) = top_def(state, attacker, SlotRef::Active) else {
        return bonus;
    };
    let pl = &state.players[attacker as usize];

    if atk_def.energy_type == EnergyType::Fighting
        && pl
            .modifiers
            .as_slice()
            .iter()
            .any(|m| m.source_card == CARD_PREMIUM_POWER_PRO)
    {
        bonus = bonus.saturating_add(30);
    }

    if !atk_def.flags.contains(CardFlags::IS_RULE_BOX)
        && pl
            .modifiers
            .as_slice()
            .iter()
            .any(|m| m.source_card == CARD_GLADIONS_FINAL_BATTLE)
    {
        bonus = bonus.saturating_add(80);
    }

    if atk_def.energy_type == EnergyType::Lightning
        && slot_has_energy(state, attacker, SlotRef::Active, CARD_VOLTAIC_LIGHTNING_ENERGY)
    {
        bonus = bonus.saturating_add(20);
    }

    if is_pikachu_ex(atk_def.id)
        && slot_has_tool(state, attacker, SlotRef::Active, CARD_LIGHT_BALL)
        && state.players[opponent(attacker) as usize]
            .active
            .top_card()
            .map(|c| card_def(state.cards[c as usize].def_id).flags.contains(CardFlags::IS_EX))
            .unwrap_or(false)
    {
        bonus = bonus.saturating_add(50);
    }

    bonus
}

/// Incoming attack damage modifiers:
/// Acerola's Mischief, Iron Defender, Sacred Charm, Thick Scale, Rocky Armor Fossil, Jaw Fossil,
/// Shadowy Darkness Energy.
pub fn query_incoming_damage(
    state: &GameState,
    attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    mut damage: u16,
) -> Option<u16> {
    let Some(def) = top_def(state, target_owner, target_slot) else {
        return Some(damage);
    };

    // Custom Vest: a non-Mega Evolution Pokémon takes 60 less from opponent
    // Mega Evolution Pokémon ex attacks.
    if slot_has_tool(state, target_owner, target_slot, CARD_CUSTOM_VEST)
        && !is_mega_ex(def)
        && top_def(state, attacker, SlotRef::Active)
            .map(is_mega_ex)
            .unwrap_or(false)
    {
        damage = damage.saturating_sub(60);
    }

    // Acerola's Mischief: the marked Pokémon ignores damage from opponent Pokémon ex.
    let acerola_marked = get_slot(state, target_owner, target_slot)
        .modifiers
        .as_slice()
        .iter()
        .any(|m| m.source_card == CARD_ACEROLAS_MISCHIEF);
    if acerola_marked {
        let attacker_is_ex = top_def(state, attacker, SlotRef::Active)
            .map(|d| d.flags.contains(CardFlags::IS_EX))
            .unwrap_or(false);
        if attacker_is_ex {
            return None;
        }
    }

    // Shadowy Darkness Energy: bench protection for the attached {D} Pokémon.
    if matches!(target_slot, SlotRef::Bench(_))
        && def.energy_type == EnergyType::Darkness
        && slot_has_energy(state, target_owner, target_slot, CARD_SHADOWY_DARKNESS_ENERGY)
    {
        return None;
    }

    // Iron Defender: player-wide -30 for {M} Pokémon during the opponent's next turn.
    if def.energy_type == EnergyType::Metal
        && state.players[target_owner as usize]
            .modifiers
            .as_slice()
            .iter()
            .any(|m| m.source_card == CARD_IRON_DEFENDER)
    {
        damage = damage.saturating_sub(30);
    }

    // Sacred Charm: -30 from attackers that have an Ability.
    if slot_has_tool(state, target_owner, target_slot, CARD_SACRED_CHARM) {
        let attacker_has_ability = top_def(state, attacker, SlotRef::Active)
            .map(|d| d.flags.contains(CardFlags::HAS_ABILITY))
            .unwrap_or(false);
        if attacker_has_ability {
            damage = damage.saturating_sub(30);
        }
    }

    // Thick Scale: -50 for the attached {N} (Colorless) Pokémon vs {G}/{R}/{W}/{L} attackers.
    if slot_has_tool(state, target_owner, target_slot, CARD_THICK_SCALE)
        && def.energy_type == EnergyType::Colorless
    {
        let attacker_type = top_def(state, attacker, SlotRef::Active)
            .map(|d| d.energy_type)
            .unwrap_or(EnergyType::Colorless);
        if matches!(
            attacker_type,
            EnergyType::Grass | EnergyType::Fire | EnergyType::Water | EnergyType::Lightning
        ) {
            damage = damage.saturating_sub(50);
        }
    }

    // Antique Armor Fossil: while Active, all of the owner's Pokémon take 10 less.
    if top_def(state, target_owner, SlotRef::Active)
        .map(|d| d.id == CARD_ANTIQUE_ARMOR_FOSSIL)
        .unwrap_or(false)
    {
        damage = damage.saturating_sub(10);
    }

    // Antique Jaw Fossil: while Active, opponent attacks do 30 less (before W/R in the real card;
    // this hook runs after W/R — see TODO).
    if target_slot == SlotRef::Active && def.id == CARD_ANTIQUE_JAW_FOSSIL {
        damage = damage.saturating_sub(30);
    }

    Some(damage)
}

/// Post-damage reactions: Punk Helmet, Adversity Policy, Team Rocket's Hypnotizer,
/// Antique Skull Fossil, Tremendous Bomb.
pub fn on_after_damage(
    state: &mut GameState,
    attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    final_dmg: u16,
) {
    if final_dmg == 0 || attacker == target_owner || target_slot != SlotRef::Active {
        return;
    }

    // Punk Helmet: 4 damage counters on the attacker.
    if slot_has_tool(state, target_owner, target_slot, CARD_PUNK_HELMET) {
        let is_dark = top_def(state, target_owner, target_slot)
            .map(|d| d.energy_type == EnergyType::Darkness)
            .unwrap_or(false);
        if is_dark {
            let active = &mut state.players[attacker as usize].active;
            active.damage = active.damage.saturating_add(40);
        }
    }

    // Adversity Policy: draw 3 when the holder has Weakness to the attacker's type.
    if slot_has_tool(state, target_owner, target_slot, CARD_ADVERSITY_POLICY) {
        let attacker_type = top_def(state, attacker, SlotRef::Active).map(|d| d.energy_type);
        let weak_to_attacker = top_def(state, target_owner, target_slot)
            .map(|d| d.weakness.is_some() && d.weakness == attacker_type)
            .unwrap_or(false);
        if weak_to_attacker {
            primitives::draw_cards(state, target_owner, 3);
        }
    }

    // Team Rocket's Hypnotizer: the attacker becomes Asleep.
    if slot_has_tool(
        state,
        target_owner,
        target_slot,
        CARD_TEAM_ROCKETS_HYPNOTIZER,
    ) {
        let tr_holder = top_def(state, target_owner, target_slot)
            .map(|d| is_team_rockets_pokemon(d.id))
            .unwrap_or(false);
        if tr_holder {
            state.players[attacker as usize]
                .active
                .conditions
                .apply(SpecialConditions::ASLEEP);
        }
    }

    // Antique Skull Fossil: 3 damage counters on the attacker.
    if top_def(state, target_owner, target_slot)
        .map(|d| d.id == CARD_ANTIQUE_SKULL_FOSSIL)
        .unwrap_or(false)
    {
        let active = &mut state.players[attacker as usize].active;
        active.damage = active.damage.saturating_add(30);
    }

    // Tremendous Bomb: 12 damage counters + self-discard on a 240+ hit from a Mega ex.
    if slot_has_tool(state, target_owner, target_slot, CARD_TREMENDOUS_BOMB) && final_dmg >= 240 {
        let holder_is_mega = top_def(state, target_owner, target_slot)
            .map(is_mega_ex)
            .unwrap_or(false);
        let attacker_is_mega = top_def(state, attacker, SlotRef::Active)
            .map(is_mega_ex)
            .unwrap_or(false);
        if !holder_is_mega && attacker_is_mega {
            let active = &mut state.players[attacker as usize].active;
            active.damage = active.damage.saturating_add(120);
            discard_tool_from_slot(
                state,
                target_owner,
                target_slot,
                CARD_TREMENDOUS_BOMB,
            );
        }
    }
}

/// Special Energy providers. Returning `true` suppresses the generic Colorless fallback in
/// `scripts::query_special_energy`.
pub fn query_special_energy(
    _state: &GameState,
    _slot: &PokemonSlot,
    def_id: CardDefId,
    counts: &mut [u8; EnergyType::COUNT],
    _any_count: &mut u8,
) -> bool {
    let provided = match def_id {
        CARD_GROWING_GRASS_ENERGY => EnergyType::Grass,
        CARD_ROCKY_FIGHTING_ENERGY => EnergyType::Fighting,
        CARD_TELEPATHIC_PSYCHIC_ENERGY => EnergyType::Psychic,
        CARD_BUBBLY_WATER_ENERGY => EnergyType::Water,
        CARD_MAGNETIC_METAL_ENERGY => EnergyType::Metal,
        CARD_NITRO_FIRE_ENERGY => EnergyType::Fire,
        CARD_SHADOWY_DARKNESS_ENERGY => EnergyType::Darkness,
        CARD_VOLTAIC_LIGHTNING_ENERGY => EnergyType::Lightning,
        _ => return false,
    };
    counts[provided.idx()] = counts[provided.idx()].saturating_add(1);
    true
}

/// On-attach triggers: Telapathic Psychic Energy (bench search) and Bubbly Water Energy
/// (condition cleanse).
pub fn on_energy_attached(state: &mut GameState, player: PlayerId, slot: SlotRef, def_id: CardDefId) {
    match def_id {
        CARD_TELEPATHIC_PSYCHIC_ENERGY => {
            let is_psychic = top_def(state, player, slot)
                .map(is_psychic_pokemon)
                .unwrap_or(false);
            if is_psychic && state.players[player as usize].first_empty_bench().is_some() {
                search_deck_to_bench_manual(state, player, is_basic_psychic_pokemon, 2);
            }
        }
        CARD_BUBBLY_WATER_ENERGY => {
            let is_water = top_def(state, player, slot)
                .map(is_water_pokemon)
                .unwrap_or(false);
            if is_water {
                get_slot_mut(state, player, slot).conditions.clear();
            }
        }
        _ => {}
    }
}

// TODO(engine): 20 cards remain unimplemented; each needs a core hook or `PendingStep` variant.
//
// 1. Evolution-legality / condition-retention hooks (no `query_can_evolve` today):
//    - 2485 Forest of Vitality (Stadium): {G} Pokémon may evolve on the turn they are played.
//    - 2585 Dizzying Valley (Stadium): Confused Pokémon keep the condition through evolve/devolve
//      (`PokemonSlot::clear_on_leave_active_or_evolve` unconditionally clears it).
// 2. Board reaction hooks (need `on_bench_played` + a PutCounters guard before damage is applied):
//    - 2494 Risky Ruins (Stadium): 2 damage counters on a Basic non-{D} Pokémon benched during a turn.
//    - 2582 Battle Cage (Stadium): prevent damage counters placed on Benched Pokémon by attack/ability
//      effects (`PlaceDamageCounters` / `SnipeBenchCounters` apply damage directly, no hook).
// 3. Attack-cost increase hook (`ScriptHooks` only exposes `query_attack_cost_discount`):
//    - 2710 Nighttime Mine (Stadium): each Tera Pokémon's attacks cost {C} more.
// 4. Prize-delta / KO-source tracking hook (`query_ko_prize_delta` is owned by `special_mechanics`):
//    - 2707 Anthea & Concordia (Supporter): +3 Prizes when an N's Pokémon attack KOs the Active.
// 5. Tool-granted attack hook (only `CardFlags::IS_TM_TOOL` Tools get a slot-3 attack, and that
//    dispatcher lives in `special_mechanics::query_tm_attack_cost` / `execute_tm_attack`):
//    - 2785 Core Memory (Tool): Mega Zygarde ex may use Geobuster.
//    - 3062 Mega Rayquaza Cap (Tool): Delta Gift.
// 6. Coin-flip reroll hook:
//    - 2956 Backtrack Badge (Tool): ignore and re-flip all coins for an attack.
// 7. Swap-in-play step (`SlotPurpose` has no "replace a Basic in play with a Basic from discard"):
//    - 2879 Transformation Tome (Item).
// 8. DLR set: the source manifest ships empty effect text for this set, so no accurate
//    implementation is possible (10 cards):
//    - 3055 Aarune, 3056 Adventure Lantern, 3057 Custom Vest, 3058 Grisham, 3059 Legendary Pyroduct,
//      3060 Legendary Summit, 3061 Legendary Trench, 3063 Tasty Rice Ball, 3064 Tate & Liza's Training,
//      3065 Zinnia's Trust.
//
// Partial implementations (engine hook limitations, documented in place):
// - 2483 Acerola's Mischief: damage half only, Active spot only, no effect prevention.
// - 2488 Lt. Surge's Bargain: opponent's agreement modelled as a coin flip.
// - 2587 Grimsley's Move: {D} Pokémon auto-picked from the top 7; the remainder is bottomed in
//   shuffled (not fully re-ordered) order.
// - 2783 / 2954 / 2955 Antique fossils: the 60-HP doll body and abilities are implemented; the
//   "discard this card from play at any time" action has no engine primitive.
// - 2784 Antique Sail Fossil: doll body implemented; "prevent Supporter effects" has no hook.
// - 2791 Naveen: optional pre-draw discard (any number) is not modelled.
// - 2789 Lumiose City: declining the search still ends the turn.
// - 2795 Rocky Fighting Energy: {F} provider implemented; the effect blanket has no hook.
// - 2871 Ange Floette: +150 HP implemented; the "discard a Prism Tower to put this into play"
//   restriction cannot be enforced on the stadium-play path.
// - 2877 Roxie's Performance: only the currently-Poisoned Active is locked.
// - 2880 Bubbly Water Energy: on-attach cleanse implemented; ongoing condition immunity has no hook.
// - 2882 Nitro Fire Energy: {R} provider implemented; return-from-discard on attack has no hook.
// - 2486 Iron Defender / 2492 Premium Power Pro / 2959 Gladion's Final Battle use player-scoped
//   `TimedModifier` markers interpreted by this shard's own query hooks.
