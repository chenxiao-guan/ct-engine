//! Remaining Scarlet & Violet (G/H/I/J) Trainers unlocked by the new core hooks
//! (`tools/gen_carddb/shards/sv_extra_trainers.json`).
//!
//! Architecture constraints (identical to the other shards):
//! - Zero string lookups on the hot path: match integer `CardDefId`s / `CardFlags` only.
//! - Zero heap allocations: fixed arrays + `CardStack` only, no `Vec`/`String`/`HashMap`.
//! - Every `PendingStep` pushed here is precondition-guarded so the pending stack can
//!   never deadlock (interactive steps only when the legality check proved an option).
//! - Tool hooks honour `CARD_JAMMING_TOWER`.
//!
//! Several cards on the manifest need information the engine's discrete action space
//! cannot express (choosing an arbitrary card from hand, reordering, end-of-turn
//! triggers, ...). Those use a fixed, *legal* deterministic policy (documented inline)
//! instead of asking a question the engine cannot put on the wire.

use ct_core::cards::{CardDef, card_def};
use ct_core::effect::{get_slot, get_slot_mut, matches_slot_filter, query_max_hp};
use ct_core::pending::{CardFilter, DiscardDest, PendingStep, SearchDest, SlotFilter};
use ct_core::state::{Expiry, GameState, ModifierKind, TimedModifier};
use ct_core::types::{
    CardDefId, CardFlags, CardInstId, CardKind, EnergyType, MAX_BENCH, MAX_SLOTS, PlayerId,
    SlotRef, SpecialConditions as SC, Stage, TrainerKind, ZoneMask, opponent,
};

use crate::generated_cards::NUM_STANDARD_CARDS;
use crate::primitives;

// ---------------------------------------------------------------------------
// CardDefId constants (the manifest `id` is the functional CardDefId)
// ---------------------------------------------------------------------------

const CARD_JAMMING_TOWER: CardDefId = 1309;
const CARD_NEMONA: CardDefId = 364;

// Items
const CARD_GRABBER: CardDefId = 180;
const CARD_CRUSHING_HAMMER: CardDefId = 352;
const CARD_ENERGY_SWITCH: CardDefId = 357;
const CARD_POTION: CardDefId = 372;
const CARD_TECHNO_RADAR: CardDefId = 950;
const CARD_SUPERIOR_ENERGY_RETRIEVAL: CardDefId = 569;
const CARD_NEMONAS_BACKPACK: CardDefId = 994;
const CARD_REBOOT_POD: CardDefId = 1152;
const CARD_ACCOMPANYING_FLUTE: CardDefId = 1298;
const CARD_ENHANCED_HAMMER: CardDefId = 1304;
const CARD_HYPER_AROMA: CardDefId = 1308;
const CARD_LOVE_BALL: CardDefId = 1312;
const CARD_SCOOP_UP_CYCLONE: CardDefId = 1318;
const CARD_POKE_VITAL_A: CardDefId = 1385;
const CARD_GLASS_TRUMPET: CardDefId = 1518;
const CARD_BRILLIANT_BLENDER: CardDefId = 1689;
const CARD_CHILL_TEASER_TOY: CardDefId = 1691;
const CARD_DEDUCTION_KIT: CardDefId = 1696;
const CARD_ENERGY_SEARCH_PRO: CardDefId = 1701;
const CARD_SCRAMBLE_SWITCH: CardDefId = 1711;
const CARD_TERA_ORB: CardDefId = 1714;
const CARD_ROTO_STICK: CardDefId = 1770;
const CARD_HOPS_BAG: CardDefId = 1915;
const CARD_NS_PP_UP: CardDefId = 1921;
const CARD_SUPER_POTION: CardDefId = 1925;
const CARD_ARVENS_SANDWICH: CardDefId = 2086;
const CARD_TEAM_ROCKETS_BOTHER_BOT: CardDefId = 2096;
const CARD_TEAM_ROCKETS_GREAT_BALL: CardDefId = 2099;
const CARD_TEAM_ROCKETS_TRANSCEIVER: CardDefId = 2102;
const CARD_TM_MACHINE: CardDefId = 2105;
const CARD_TOOL_SCRAPPER: CardDefId = 2273;

// Supporters
const CARD_BILLS_TRANSFER: CardDefId = 174;
const CARD_ERIKAS_INVITATION: CardDefId = 178;
const CARD_GIOVANNIS_CHARISMA: CardDefId = 179;
const CARD_JACQ: CardDefId = 359;
const CARD_PENNY: CardDefId = 367;
const CARD_TEAM_STAR_GRUNT: CardDefId = 377;
const CARD_DENDRA: CardDefId = 559;
const CARD_FIGHTING_AU_LAIT: CardDefId = 561;
const CARD_SAGUARO: CardDefId = 567;
const CARD_GEETA: CardDefId = 762;
const CARD_ORTEGA: CardDefId = 764;
const CARD_POPPY: CardDefId = 767;
const CARD_PROFESSOR_TUROS_SCENARIO: CardDefId = 941;
const CARD_RIKA: CardDefId = 942;
const CARD_TULIP: CardDefId = 951;
const CARD_PALDEAN_STUDENT: CardDefId = 995;
const CARD_BIANCAS_DEVOTION: CardDefId = 1137;
const CARD_ERI: CardDefId = 1141;
const CARD_EXPLORERS_GUIDANCE: CardDefId = 1142;
const CARD_SALVATORE: CardDefId = 1154;
const CARD_HASSEL: CardDefId = 1307;
const CARD_KIERAN: CardDefId = 1310;
const CARD_LANAS_AID: CardDefId = 1311;
const CARD_PERRIN: CardDefId = 1316;
const CARD_RAIFORT: CardDefId = 1317;
const CARD_COLRESSS_TENACITY: CardDefId = 1380;
const CARD_JANINES_SECRET_ART: CardDefId = 1382;
const CARD_CRISPIN: CardDefId = 1516;
const CARD_KOFU: CardDefId = 1521;
const CARD_CYRANO: CardDefId = 1695;
const CARD_DRAYTON: CardDefId = 1699;
const CARD_JASMINES_GAZE: CardDefId = 1703;
const CARD_LISIAS_APPEAL: CardDefId = 1704;
const CARD_BLACK_BELTS_TRAINING: CardDefId = 1765;
const CARD_BROCKS_SCOUTING: CardDefId = 1914;
const CARD_RUFFIAN: CardDefId = 1924;
const CARD_ETHANS_ADVENTURE: CardDefId = 2090;
const CARD_TEAM_ROCKETS_ARCHER: CardDefId = 2094;
const CARD_TEAM_ROCKETS_GIOVANNI: CardDefId = 2098;
const CARD_TEAM_ROCKETS_PETREL: CardDefId = 2100;
const CARD_TEAM_ROCKETS_PROTON: CardDefId = 2101;
const CARD_NS_PLAN: CardDefId = 2188;
const CARD_HILDA: CardDefId = 2272;

// Tools (type-resistance Berries)
const CARD_OCCA_BERRY: CardDefId = 1523;
const CARD_PAYAPA_BERRY: CardDefId = 1524;
const CARD_BABIRI_BERRY: CardDefId = 1688;
const CARD_COLBUR_BERRY: CardDefId = 1693;
const CARD_PASSHO_BERRY: CardDefId = 1709;
const CARD_HABAN_BERRY: CardDefId = 1767;

// Stadiums
const CARD_CYCLING_ROAD: CardDefId = 175;
const CARD_FESTIVAL_GROUNDS: CardDefId = 1305;
const CARD_ACADEMY_AT_NIGHT: CardDefId = 1377;
const CARD_NEUTRALIZATION_ZONE: CardDefId = 1383;
const CARD_GRAND_TREE: CardDefId = 1519;
const CARD_GRANITE_CAVE: CardDefId = 2091;
const CARD_SPIKEMUTH_GYM: CardDefId = 2093;
const CARD_TEAM_ROCKETS_FACTORY: CardDefId = 2097;

const SCRIPTED: [CardDefId; 88] = [
    CARD_GRABBER,
    CARD_CRUSHING_HAMMER,
    CARD_ENERGY_SWITCH,
    CARD_POTION,
    CARD_SUPERIOR_ENERGY_RETRIEVAL,
    CARD_TECHNO_RADAR,
    CARD_NEMONAS_BACKPACK,
    CARD_REBOOT_POD,
    CARD_ACCOMPANYING_FLUTE,
    CARD_ENHANCED_HAMMER,
    CARD_HYPER_AROMA,
    CARD_LOVE_BALL,
    CARD_SCOOP_UP_CYCLONE,
    CARD_POKE_VITAL_A,
    CARD_GLASS_TRUMPET,
    CARD_BRILLIANT_BLENDER,
    CARD_CHILL_TEASER_TOY,
    CARD_DEDUCTION_KIT,
    CARD_ENERGY_SEARCH_PRO,
    CARD_SCRAMBLE_SWITCH,
    CARD_TERA_ORB,
    CARD_ROTO_STICK,
    CARD_HOPS_BAG,
    CARD_NS_PP_UP,
    CARD_SUPER_POTION,
    CARD_ARVENS_SANDWICH,
    CARD_TEAM_ROCKETS_BOTHER_BOT,
    CARD_TEAM_ROCKETS_GREAT_BALL,
    CARD_TEAM_ROCKETS_TRANSCEIVER,
    CARD_TM_MACHINE,
    CARD_TOOL_SCRAPPER,
    CARD_BILLS_TRANSFER,
    CARD_ERIKAS_INVITATION,
    CARD_GIOVANNIS_CHARISMA,
    CARD_JACQ,
    CARD_PENNY,
    CARD_TEAM_STAR_GRUNT,
    CARD_DENDRA,
    CARD_FIGHTING_AU_LAIT,
    CARD_SAGUARO,
    CARD_GEETA,
    CARD_ORTEGA,
    CARD_POPPY,
    CARD_PROFESSOR_TUROS_SCENARIO,
    CARD_RIKA,
    CARD_TULIP,
    CARD_PALDEAN_STUDENT,
    CARD_BIANCAS_DEVOTION,
    CARD_ERI,
    CARD_EXPLORERS_GUIDANCE,
    CARD_SALVATORE,
    CARD_HASSEL,
    CARD_KIERAN,
    CARD_LANAS_AID,
    CARD_PERRIN,
    CARD_RAIFORT,
    CARD_COLRESSS_TENACITY,
    CARD_JANINES_SECRET_ART,
    CARD_CRISPIN,
    CARD_KOFU,
    CARD_CYRANO,
    CARD_DRAYTON,
    CARD_JASMINES_GAZE,
    CARD_LISIAS_APPEAL,
    CARD_BLACK_BELTS_TRAINING,
    CARD_BROCKS_SCOUTING,
    CARD_RUFFIAN,
    CARD_ETHANS_ADVENTURE,
    CARD_TEAM_ROCKETS_ARCHER,
    CARD_TEAM_ROCKETS_GIOVANNI,
    CARD_TEAM_ROCKETS_PETREL,
    CARD_TEAM_ROCKETS_PROTON,
    CARD_NS_PLAN,
    CARD_HILDA,
    CARD_OCCA_BERRY,
    CARD_PAYAPA_BERRY,
    CARD_BABIRI_BERRY,
    CARD_COLBUR_BERRY,
    CARD_PASSHO_BERRY,
    CARD_HABAN_BERRY,
    CARD_CYCLING_ROAD,
    CARD_FESTIVAL_GROUNDS,
    CARD_ACADEMY_AT_NIGHT,
    CARD_NEUTRALIZATION_ZONE,
    CARD_GRAND_TREE,
    CARD_GRANITE_CAVE,
    CARD_SPIKEMUTH_GYM,
    CARD_TEAM_ROCKETS_FACTORY,
];

const STADIUMS: [CardDefId; 8] = [
    CARD_CYCLING_ROAD,
    CARD_FESTIVAL_GROUNDS,
    CARD_ACADEMY_AT_NIGHT,
    CARD_NEUTRALIZATION_ZONE,
    CARD_GRAND_TREE,
    CARD_GRANITE_CAVE,
    CARD_SPIKEMUTH_GYM,
    CARD_TEAM_ROCKETS_FACTORY,
];

pub const fn patch(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    let mut i = 0;
    while i < SCRIPTED.len() {
        let id = SCRIPTED[i];
        cards[id as usize].script = id;
        i += 1;
    }

    let mut s = 0;
    while s < STADIUMS.len() {
        cards[STADIUMS[s] as usize].zones = ZoneMask::STADIUM;
        s += 1;
    }
}

// ---------------------------------------------------------------------------
// Pure-data helpers (integers, fixed arrays; zero allocation)
// ---------------------------------------------------------------------------

#[inline]
fn is_basic_energy(def: &CardDef) -> bool {
    def.kind == CardKind::Energy && def.flags.contains(CardFlags::IS_BASIC_ENERGY)
}

#[inline]
fn is_basic_energy_of(def: &CardDef, et: EnergyType) -> bool {
    is_basic_energy(def) && def.energy_type == et
}

/// Zero-allocation archetype predicates (name-tag matching done at compile time).
const fn is_tr_pokemon(id: CardDefId) -> bool {
    matches!(
        id,
        1941 | 1945
            | 1946
            | 1956
            | 1962
            | 1963
            | 1976
            | 1995
            | 1997
            | 1998
            | 1999
            | 2004
            | 2005
            | 2006
            | 2007
            | 2010
            | 2012
            | 2013
            | 2014
            | 2019
            | 2020
            | 2021
            | 2037
            | 2038
            | 2039
            | 2040
            | 2041
            | 2042
            | 2043
            | 2044
            | 2045
            | 2046
            | 2047
            | 2048
            | 2049
            | 2050
            | 2051
            | 2052
            | 2053
            | 2072
            | 2073
            | 2074
            | 2075
            | 2078
            | 2079
            | 2080
            | 2642
            | 2643
            | 2654
            | 2655
            | 2669
            | 2693
    )
}

const fn is_tr_supporter(id: CardDefId) -> bool {
    matches!(id, 2094 | 2095 | 2098 | 2100 | 2101)
}

const fn is_ethan_pokemon(id: CardDefId) -> bool {
    matches!(id, 1927 | 1957 | 1958 | 1959 | 1960 | 1961 | 1964 | 1996 | 2018)
}

const fn is_arven_pokemon(id: CardDefId) -> bool {
    matches!(id, 2034 | 2035 | 2063 | 2064 | 2083 | 2084)
}

const fn is_hops_pokemon(id: CardDefId) -> bool {
    matches!(
        id,
        1857 | 1858 | 1879 | 1882 | 1888 | 1904 | 1905 | 1906 | 1907 | 1909 | 2346 | 2353 | 2640
            | 2651
            | 2652
    )
}

const fn is_marnie_pokemon(id: CardDefId) -> bool {
    matches!(id, 2055 | 2056 | 2057 | 2058 | 2059 | 2060 | 2061 | 2062 | 2361)
}

const fn is_stevens_pokemon(id: CardDefId) -> bool {
    matches!(id, 2008 | 2009 | 2011 | 2067 | 2068 | 2069 | 2070 | 2362)
}

const fn is_ns_pokemon(id: CardDefId) -> bool {
    matches!(
        id,
        1797 | 1798
            | 1820
            | 1835
            | 1867
            | 1868
            | 1869
            | 1874
            | 1875
            | 1876
            | 1887
            | 2343
            | 2351
            | 2624
            | 2625
            | 2626
            | 2690
    )
}

#[inline]
fn is_future_pokemon(def: &CardDef) -> bool {
    def.flags.contains(CardFlags::IS_FUTURE)
        || matches!(
            def.id,
            798 | 826
                | 840
                | 859
                | 928
                | 1021
                | 1057
                | 1058
                | 1076
                | 1077
                | 1095
                | 1114
                | 1117
                | 1118
                | 1135
                | 1175
                | 1218
                | 1233
                | 1332
                | 1454
                | 1580
                | 1594
                | 1657
        )
}

/// Declarative card predicate used by the hand-rolled deck/discard searches below.
#[derive(Clone, Copy)]
enum Sel {
    PokemonAny,
    BasicPokemon,
    Evolution,
    Stage1,
    NonRuleBoxPokemon,
    TeraPokemon,
    FuturePokemon,
    BasicTrPokemon,
    EvolutionTrPokemon,
    BasicHopsPokemon,
    MarniePokemon,
    TrainerAny,
    TrSupporter,
    TmTool,
    Stadium,
    EnergyAny,
    BasicEnergy,
    DarknessBasicEnergy,
    NemonaCard,
    NonRuleBoxPokemonOrBasicEnergy,
    PsychicPokemonOrBasicPsychicEnergy,
    EthanPokemonOrBasicFireEnergy,
}

#[inline]
fn sel_matches(_state: &GameState, id: CardDefId, sel: Sel) -> bool {
    let def = card_def(id);
    match sel {
        Sel::PokemonAny => def.kind == CardKind::Pokemon,
        Sel::BasicPokemon => def.kind == CardKind::Pokemon && def.stage == Stage::Basic,
        Sel::Evolution => def.kind == CardKind::Pokemon && def.stage != Stage::Basic,
        Sel::Stage1 => def.kind == CardKind::Pokemon && def.stage == Stage::Stage1,
        Sel::NonRuleBoxPokemon => {
            def.kind == CardKind::Pokemon && !def.flags.contains(CardFlags::IS_RULE_BOX)
        }
        Sel::TeraPokemon => def.kind == CardKind::Pokemon && def.flags.contains(CardFlags::IS_TERA),
        Sel::FuturePokemon => def.kind == CardKind::Pokemon && is_future_pokemon(def),
        Sel::BasicTrPokemon => {
            def.kind == CardKind::Pokemon && def.stage == Stage::Basic && is_tr_pokemon(id)
        }
        Sel::EvolutionTrPokemon => {
            def.kind == CardKind::Pokemon && def.stage != Stage::Basic && is_tr_pokemon(id)
        }
        Sel::BasicHopsPokemon => {
            def.kind == CardKind::Pokemon && def.stage == Stage::Basic && is_hops_pokemon(id)
        }
        Sel::MarniePokemon => def.kind == CardKind::Pokemon && is_marnie_pokemon(id),
        Sel::TrainerAny => def.kind == CardKind::Trainer,
        Sel::TrSupporter => {
            def.kind == CardKind::Trainer
                && def.trainer_kind == Some(TrainerKind::Supporter)
                && is_tr_supporter(id)
        }
        Sel::TmTool => def.kind == CardKind::Trainer && def.flags.contains(CardFlags::IS_TM_TOOL),
        Sel::Stadium => {
            def.kind == CardKind::Trainer && def.trainer_kind == Some(TrainerKind::Stadium)
        }
        Sel::EnergyAny => def.kind == CardKind::Energy,
        Sel::BasicEnergy => is_basic_energy(def),
        Sel::DarknessBasicEnergy => is_basic_energy_of(def, EnergyType::Darkness),
        Sel::NemonaCard => id == CARD_NEMONA || id == CARD_NEMONAS_BACKPACK,
        Sel::NonRuleBoxPokemonOrBasicEnergy => {
            (def.kind == CardKind::Pokemon && !def.flags.contains(CardFlags::IS_RULE_BOX))
                || is_basic_energy(def)
        }
        Sel::PsychicPokemonOrBasicPsychicEnergy => {
            (def.kind == CardKind::Pokemon && def.energy_type == EnergyType::Psychic)
                || is_basic_energy_of(def, EnergyType::Psychic)
        }
        Sel::EthanPokemonOrBasicFireEnergy => {
            (def.kind == CardKind::Pokemon && is_ethan_pokemon(id))
                || is_basic_energy_of(def, EnergyType::Fire)
        }
    }
}

/// Tool-slot helpers (Jamming Tower aware).
#[inline]
fn tools_blocked_by_stadium(state: &GameState) -> bool {
    matches!(
        state.stadium,
        Some((_, s)) if state.cards[s as usize].def_id == CARD_JAMMING_TOWER
    )
}

#[inline]
fn slot_has_tool(state: &GameState, owner: PlayerId, slot: SlotRef, tool: CardDefId) -> bool {
    if tools_blocked_by_stadium(state) {
        return false;
    }
    get_slot(state, owner, slot)
        .tools
        .as_slice()
        .iter()
        .any(|&t| state.cards[t as usize].def_id == tool)
}

#[inline]
fn shuffle_deck(state: &mut GameState, player: PlayerId) {
    state
        .rng
        .shuffle(state.players[player as usize].deck.as_mut_slice());
}

#[inline]
fn count_occupied_slots(state: &GameState, player: PlayerId) -> u8 {
    let mut n = 0u8;
    for s in 0..MAX_SLOTS {
        if !get_slot(state, player, SlotRef::from_index(s).unwrap()).is_empty() {
            n = n.saturating_add(1);
        }
    }
    n
}

#[inline]
fn player_has_basic_energy_in_play(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_SLOTS).any(|s| {
        get_slot(state, player, SlotRef::from_index(s).unwrap())
            .energies
            .as_slice()
            .iter()
            .any(|&e| is_basic_energy(card_def(state.cards[e as usize].def_id)))
    })
}

#[inline]
fn player_has_energy_in_play(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_SLOTS).any(|s| {
        !get_slot(state, player, SlotRef::from_index(s).unwrap())
            .energies
            .is_empty()
    })
}

#[inline]
fn player_has_tera_in_play(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_SLOTS).any(|s| {
        get_slot(state, player, SlotRef::from_index(s).unwrap())
            .top_card()
            .map(|c| {
                card_def(state.cards[c as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_TERA)
            })
            .unwrap_or(false)
    })
}

#[inline]
fn player_has_discard_sel(state: &GameState, player: PlayerId, sel: Sel) -> bool {
    state.players[player as usize]
        .discard
        .as_slice()
        .iter()
        .any(|&c| sel_matches(state, state.cards[c as usize].def_id, sel))
}

#[inline]
fn player_has_hand_sel(state: &GameState, player: PlayerId, sel: Sel) -> bool {
    state.players[player as usize]
        .hand
        .as_slice()
        .iter()
        .any(|&c| sel_matches(state, state.cards[c as usize].def_id, sel))
}

/// First attached Energy of `owner` (Active first, then Bench), optionally special-only.
fn slot_energy_index(
    state: &GameState,
    owner: PlayerId,
    special_only: bool,
) -> Option<(SlotRef, usize)> {
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot(state, owner, sref);
        if slot.is_empty() {
            continue;
        }
        for (i, &e) in slot.energies.as_slice().iter().enumerate() {
            if special_only && is_basic_energy(card_def(state.cards[e as usize].def_id)) {
                continue;
            }
            return Some((sref, i));
        }
    }
    None
}

#[inline]
fn most_damaged_slot(state: &GameState, player: PlayerId) -> Option<SlotRef> {
    let mut best = None;
    let mut best_dmg = 0u16;
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot(state, player, sref);
        if !slot.is_empty() && slot.damage > best_dmg {
            best_dmg = slot.damage;
            best = Some(sref);
        }
    }
    best
}

#[inline]
fn heal_slot(state: &mut GameState, player: PlayerId, sref: SlotRef, amount: u16) -> u16 {
    ct_core::effect::heal_slot(state, player, sref, amount)
}

/// Pick the Pokémon we put back into hand: prefer a damaged / plain Benched slot, then the
/// Active Spot (only when a promotion target exists). Never ties the game by scooping a lone
/// Active Pokémon.
fn scoop_slot(state: &GameState, player: PlayerId, basic_only: bool) -> Option<SlotRef> {
    let pl = &state.players[player as usize];
    let mut fallback = None;
    for b in 0..MAX_BENCH {
        let sref = SlotRef::Bench(b as u8);
        let slot = &pl.bench[b];
        let Some(top) = slot.top_card() else { continue };
        let def = card_def(state.cards[top as usize].def_id);
        if basic_only && def.stage != Stage::Basic {
            continue;
        }
        if fallback.is_none() {
            fallback = Some(sref);
        }
        if slot.damage > 0 {
            return Some(sref);
        }
    }
    if fallback.is_some() {
        return fallback;
    }
    if pl.bench_count() > 0 {
        if let Some(top) = pl.active.top_card() {
            let def = card_def(state.cards[top as usize].def_id);
            if !basic_only || def.stage == Stage::Basic {
                return Some(SlotRef::Active);
            }
        }
    }
    None
}

/// Put a Pokémon in play back into `player`'s hand (the whole evolution stack), routing the
/// attached cards to hand (Penny / Scoop Up Cyclone) or discard (Professor Turo's Scenario).
fn return_pokemon(state: &mut GameState, player: PlayerId, sref: SlotRef, keep_attachments: bool) {
    let mut taken = *get_slot(state, player, sref);
    get_slot_mut(state, player, sref).reset_empty();
    {
        let pl = &mut state.players[player as usize];
        while let Some(c) = taken.tools.pop() {
            if keep_attachments {
                pl.hand.push(c);
            } else {
                pl.discard.push(c);
            }
        }
        while let Some(c) = taken.energies.pop() {
            if keep_attachments {
                pl.hand.push(c);
            } else {
                pl.discard.push(c);
            }
        }
        while let Some(c) = taken.pokemon_stack.pop() {
            pl.hand.push(c);
        }
    }
    if sref == SlotRef::Active {
        state.pending.push(PendingStep::RunCheckState);
    }
}

/// Evolve the Pokémon in `sref` with deck card `card` (Salvatore / Grand Tree).
fn evolve_from_deck(state: &mut GameState, player: PlayerId, sref: SlotRef, card: CardInstId) -> bool {
    if !state.players[player as usize].deck.remove_item(card) {
        return false;
    }
    let cur_turn = state.turn;
    let slot = get_slot_mut(state, player, sref);
    slot.pokemon_stack.push(card);
    slot.played_turn = cur_turn;
    slot.clear_on_leave_active_or_evolve();
    state.pending.push(PendingStep::RunCheckState);
    true
}

/// Search `player`'s deck for up to `max` matching cards and put them into hand.
/// Returns how many were taken. Caller shuffles the deck afterwards.
fn deck_take_hand(state: &mut GameState, player: PlayerId, sel: Sel, max: u8) -> u8 {
    let mut buf = [0u8; 8];
    let mut n = 0usize;
    {
        let deck = &state.players[player as usize].deck;
        let len = deck.len();
        let mut i = 0usize;
        while i < len && n < (max as usize).min(buf.len()) {
            let c = deck.get(len - 1 - i).unwrap();
            if sel_matches(state, state.cards[c as usize].def_id, sel) {
                buf[n] = c;
                n += 1;
            }
            i += 1;
        }
    }
    for k in 0..n {
        if state.players[player as usize].deck.remove_item(buf[k]) {
            state.players[player as usize].hand.push(buf[k]);
        }
    }
    n as u8
}

/// Search `player`'s deck for up to `max` matching Basic Pokémon and put them onto the Bench.
fn deck_take_bench(state: &mut GameState, player: PlayerId, sel: Sel, max: u8) -> u8 {
    let pl = &state.players[player as usize];
    let space = (pl.bench_limit as usize).min(MAX_BENCH) - pl.bench_count().min(MAX_BENCH);
    let cap = (max as usize).min(space).min(8);
    let mut buf = [0u8; 8];
    let mut n = 0usize;
    {
        let deck = &state.players[player as usize].deck;
        let len = deck.len();
        let mut i = 0usize;
        while i < len && n < cap {
            let c = deck.get(len - 1 - i).unwrap();
            if sel_matches(state, state.cards[c as usize].def_id, sel) {
                buf[n] = c;
                n += 1;
            }
            i += 1;
        }
    }
    for k in 0..n {
        if !state.players[player as usize].deck.remove_item(buf[k]) {
            continue;
        }
        if let Some(b) = state.players[player as usize].first_empty_bench() {
            let slot = &mut state.players[player as usize].bench[b];
            slot.pokemon_stack.push(buf[k]);
            slot.played_turn = state.turn;
        } else {
            state.players[player as usize].hand.push(buf[k]);
        }
    }
    n as u8
}

/// Recover up to `max` matching cards from `player`'s discard pile into hand.
fn discard_take_hand(state: &mut GameState, player: PlayerId, sel: Sel, max: u8) -> u8 {
    let mut buf = [0u8; 8];
    let mut n = 0usize;
    {
        let discard = &state.players[player as usize].discard;
        let len = discard.len();
        let mut i = 0usize;
        while i < len && n < (max as usize).min(buf.len()) {
            let c = discard.get(len - 1 - i).unwrap();
            if sel_matches(state, state.cards[c as usize].def_id, sel) {
                buf[n] = c;
                n += 1;
            }
            i += 1;
        }
    }
    for k in 0..n {
        if state.players[player as usize].discard.remove_item(buf[k]) {
            state.players[player as usize].hand.push(buf[k]);
        }
    }
    n as u8
}

/// Move the first `count` cards of the hand to the bottom of the deck. Returns the count moved.
fn hand_to_bottom(state: &mut GameState, player: PlayerId, count: u8) -> u8 {
    let mut buf = [0u8; 8];
    let mut n = 0usize;
    while n < (count as usize).min(buf.len()) {
        match state.players[player as usize].hand.remove_at(0) {
            Some(c) => {
                buf[n] = c;
                n += 1;
            }
            None => break,
        }
    }
    if n > 0 {
        state.push_to_deck_bottom(player, &buf[..n]);
    }
    n as u8
}

/// Look at the top `look` cards, take the `take` highest-value ones, discard the rest
/// (Explorer's Guidance). Deterministic policy so no hidden choice is needed.
fn look_top_take_discard(state: &mut GameState, player: PlayerId, look: u8, take: u8) {
    let deck_len = state.players[player as usize].deck.len();
    let n = (look as usize).min(deck_len).min(8);
    if n == 0 {
        return;
    }
    let start = deck_len - n;
    let mut buf = [0u8; 8];
    let mut cnt = 0usize;
    for i in start..deck_len {
        buf[cnt] = state.players[player as usize].deck.get(i).unwrap();
        cnt += 1;
    }
    let mut picked = [false; 8];
    for _ in 0..(take as usize).min(cnt) {
        let mut best: Option<usize> = None;
        let mut best_score = 0u8;
        for k in 0..cnt {
            if picked[k] {
                continue;
            }
            let def = card_def(state.cards[buf[k] as usize].def_id);
            let score = match def.kind {
                CardKind::Pokemon => {
                    if def.stage == Stage::Basic {
                        3
                    } else {
                        4
                    }
                }
                CardKind::Energy => 2,
                CardKind::Trainer => 1,
            };
            if score > best_score {
                best_score = score;
                best = Some(k);
            }
        }
        match best {
            Some(k) => picked[k] = true,
            None => break,
        }
    }
    for k in 0..cnt {
        state.players[player as usize].deck.remove_item(buf[k]);
        if picked[k] {
            state.players[player as usize].hand.push(buf[k]);
        } else {
            state.players[player as usize].discard.push(buf[k]);
        }
    }
}

/// Love Ball: a Pokémon with the same name as one of the opponent's Pokémon in play.
fn love_ball_target(state: &GameState, player: PlayerId, opp: PlayerId) -> Option<CardInstId> {
    for &c in state.players[player as usize].deck.as_slice() {
        let d = card_def(state.cards[c as usize].def_id);
        if d.kind != CardKind::Pokemon {
            continue;
        }
        for s in 0..MAX_SLOTS {
            if let Some(top) = get_slot(state, opp, SlotRef::from_index(s).unwrap()).top_card() {
                if card_def(state.cards[top as usize].def_id).name_id == d.name_id {
                    return Some(c);
                }
            }
        }
    }
    None
}

/// Salvatore: an evolution card without an Ability that evolves from one of our Pokémon.
fn salvatore_plan(state: &GameState, player: PlayerId) -> Option<(SlotRef, CardInstId)> {
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let Some(top) = get_slot(state, player, sref).top_card() else {
            continue;
        };
        let base_name = card_def(state.cards[top as usize].def_id).name_id;
        for &c in state.players[player as usize].deck.as_slice() {
            let d = card_def(state.cards[c as usize].def_id);
            if d.kind == CardKind::Pokemon
                && d.stage != Stage::Basic
                && d.evolves_from == Some(base_name)
                && !d.flags.contains(CardFlags::HAS_ABILITY)
            {
                return Some((sref, c));
            }
        }
    }
    None
}

/// Grand Tree: (Basic slot, Stage 1 in deck) pair that the stadium may evolve.
fn grand_tree_plan(state: &GameState, player: PlayerId) -> Option<(SlotRef, CardInstId)> {
    if state.turn == 1 && player == state.first_player {
        return None;
    }
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot(state, player, sref);
        let Some(top) = slot.top_card() else { continue };
        let base = card_def(state.cards[top as usize].def_id);
        if base.stage != Stage::Basic || slot.played_turn >= state.turn {
            continue;
        }
        for &c in state.players[player as usize].deck.as_slice() {
            let d = card_def(state.cards[c as usize].def_id);
            if d.stage == Stage::Stage1 && d.evolves_from == Some(base.name_id) {
                return Some((sref, c));
            }
        }
    }
    None
}

fn stage2_for(state: &GameState, player: PlayerId, sref: SlotRef) -> Option<CardInstId> {
    let top = get_slot(state, player, sref).top_card()?;
    let name_id = card_def(state.cards[top as usize].def_id).name_id;
    for &c in state.players[player as usize].deck.as_slice() {
        let d = card_def(state.cards[c as usize].def_id);
        if d.stage == Stage::Stage2 && d.evolves_from == Some(name_id) {
            return Some(c);
        }
    }
    None
}

#[inline]
fn opp_hand_has_basic(state: &GameState, opp: PlayerId) -> bool {
    state.players[opp as usize].hand.as_slice().iter().any(|&c| {
        let d = card_def(state.cards[c as usize].def_id);
        d.kind == CardKind::Pokemon && d.stage == Stage::Basic
    })
}

#[inline]
fn opp_hand_has_pokemon(state: &GameState, opp: PlayerId) -> bool {
    state.players[opp as usize].hand.as_slice().iter().any(|&c| {
        card_def(state.cards[c as usize].def_id).kind == CardKind::Pokemon
    })
}

#[inline]
fn opp_hand_has_item(state: &GameState, opp: PlayerId) -> bool {
    state.players[opp as usize].hand.as_slice().iter().any(|&c| {
        card_def(state.cards[c as usize].def_id).trainer_kind == Some(TrainerKind::Item)
    })
}

#[inline]
fn opp_bench_has_basic(state: &GameState, opp: PlayerId) -> bool {
    (0..MAX_BENCH).any(|b| {
        get_slot(state, opp, SlotRef::Bench(b as u8))
            .top_card()
            .map(|c| card_def(state.cards[c as usize].def_id).stage == Stage::Basic)
            .unwrap_or(false)
    })
}

#[inline]
fn any_tool_attached(state: &GameState) -> bool {
    for p in 0..2u8 {
        for s in 0..MAX_SLOTS {
            if !get_slot(state, p, SlotRef::from_index(s).unwrap())
                .tools
                .is_empty()
            {
                return true;
            }
        }
    }
    false
}

#[inline]
fn opp_slot_with_tool_and_special(state: &GameState, opp: PlayerId) -> Option<SlotRef> {
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot(state, opp, sref);
        if slot.is_empty() || slot.tools.is_empty() {
            continue;
        }
        if slot
            .energies
            .as_slice()
            .iter()
            .any(|&e| !is_basic_energy(card_def(state.cards[e as usize].def_id)))
        {
            return Some(sref);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Legality (read-only)
// ---------------------------------------------------------------------------

pub fn can_play(state: &GameState, player: PlayerId, def_id: CardDefId) -> Option<bool> {
    let pl = &state.players[player as usize];
    let opp_id = opponent(player);
    let opp = &state.players[opp_id as usize];

    match def_id {
        // ---- Items ----
        CARD_GRABBER => Some(opp_hand_has_pokemon(state, opp_id)),
        CARD_CRUSHING_HAMMER => Some(slot_energy_index(state, opp_id, false).is_some()),
        CARD_ENHANCED_HAMMER => Some(slot_energy_index(state, opp_id, true).is_some()),
        CARD_ENERGY_SWITCH => Some(
            count_occupied_slots(state, player) >= 2
                && player_has_basic_energy_in_play(state, player),
        ),
        CARD_POTION | CARD_POKE_VITAL_A | CARD_SUPER_POTION => {
            Some(most_damaged_slot(state, player).is_some())
        }
        CARD_FIGHTING_AU_LAIT => Some(
            pl.prizes_left() > opp.prizes_left() && most_damaged_slot(state, player).is_some(),
        ),
        CARD_ARVENS_SANDWICH => Some(!pl.active.is_empty() && pl.active.damage > 0),
        CARD_SUPERIOR_ENERGY_RETRIEVAL => Some(
            pl.hand.len() >= 3
                && player_has_discard_sel(state, player, Sel::BasicEnergy),
        ),
        CARD_TECHNO_RADAR => Some(pl.hand.len() >= 2 && !pl.deck.is_empty()),
        CARD_NEMONAS_BACKPACK => Some(player_has_discard_sel(state, player, Sel::NemonaCard)),
        CARD_REBOOT_POD => Some(
            player_has_discard_sel(state, player, Sel::BasicEnergy)
                && player_has_future_pokemon(state, player),
        ),
        CARD_ACCOMPANYING_FLUTE => Some(
            !opp.deck.is_empty() && opp.first_empty_bench().is_some(),
        ),
        CARD_HYPER_AROMA => Some(!pl.deck.is_empty()),
        CARD_LOVE_BALL => Some(love_ball_target(state, player, opp_id).is_some()),
        CARD_SCOOP_UP_CYCLONE => Some(scoop_slot(state, player, false).is_some()),
        CARD_GLASS_TRUMPET => Some(
            player_has_tera_in_play(state, player)
                && player_has_discard_sel(state, player, Sel::BasicEnergy)
                && player_has_benched_colorless(state, player),
        ),
        CARD_BRILLIANT_BLENDER => Some(!pl.deck.is_empty()),
        CARD_CHILL_TEASER_TOY => Some(
            state.turn == 2
                && player != state.first_player
                && slot_energy_index(state, opp_id, false).is_some(),
        ),
        CARD_DEDUCTION_KIT => Some(!pl.deck.is_empty()),
        CARD_ENERGY_SEARCH_PRO => Some(player_has_deck_sel(state, player, Sel::BasicEnergy)),
        CARD_SCRAMBLE_SWITCH => Some(pl.bench_count() > 0 && !pl.active.is_empty()),
        CARD_TERA_ORB => Some(!pl.deck.is_empty()),
        CARD_ROTO_STICK => Some(!pl.deck.is_empty()),
        CARD_HOPS_BAG => Some(!pl.deck.is_empty() && pl.first_empty_bench().is_some()),
        CARD_NS_PP_UP => Some(
            player_has_benched_ns(state, player)
                && player_has_discard_sel(state, player, Sel::BasicEnergy),
        ),
        CARD_TEAM_ROCKETS_BOTHER_BOT => {
            Some(opp.prizes.iter().any(|p| p.card.is_some() && !p.face_up))
        }
        CARD_TEAM_ROCKETS_GREAT_BALL => Some(!pl.deck.is_empty()),
        CARD_TEAM_ROCKETS_TRANSCEIVER => Some(!pl.deck.is_empty()),
        CARD_TM_MACHINE => Some(!pl.deck.is_empty()),
        CARD_TOOL_SCRAPPER => Some(any_tool_attached(state)),

        // ---- Supporters ----
        CARD_BILLS_TRANSFER
        | CARD_JACQ
        | CARD_RIKA
        | CARD_PALDEAN_STUDENT
        | CARD_EXPLORERS_GUIDANCE
        | CARD_DRAYTON
        | CARD_CYRANO
        | CARD_COLRESSS_TENACITY
        | CARD_BROCKS_SCOUTING
        | CARD_ETHANS_ADVENTURE
        | CARD_TEAM_ROCKETS_PETREL
        | CARD_TEAM_ROCKETS_PROTON
        | CARD_HILDA => Some(!pl.deck.is_empty()),
        CARD_ERIKAS_INVITATION => {
            Some(opp_hand_has_basic(state, opp_id) && opp.first_empty_bench().is_some())
        }
        CARD_GIOVANNIS_CHARISMA => Some(slot_energy_index(state, opp_id, false).is_some()),
        CARD_PENNY => Some(scoop_slot(state, player, true).is_some()),
        CARD_TEAM_STAR_GRUNT => Some(!opp.active.energies.is_empty()),
        CARD_DENDRA => Some(pl.hand.len() >= 2),
        CARD_SAGUARO => Some(most_damaged_slot(state, player).is_some()),
        CARD_GEETA => Some(!pl.deck.is_empty() && !pl.active.is_empty()),
        CARD_ORTEGA => Some(!opp.hand.is_empty()),
        CARD_POPPY => Some(
            player_has_energy_in_play(state, player) && count_occupied_slots(state, player) >= 2,
        ),
        CARD_PROFESSOR_TUROS_SCENARIO => Some(scoop_slot(state, player, false).is_some()),
        CARD_TULIP => Some(player_has_discard_sel(
            state,
            player,
            Sel::PsychicPokemonOrBasicPsychicEnergy,
        )),
        CARD_BIANCAS_DEVOTION => Some(bianca_target(state, player).is_some()),
        CARD_ERI => Some(opp_hand_has_item(state, opp_id)),
        CARD_SALVATORE => Some(salvatore_plan(state, player).is_some()),
        CARD_HASSEL => {
            Some(pl.last_ko_turn > 0 && pl.last_ko_turn + 1 == state.turn && !pl.deck.is_empty())
        }
        CARD_KIERAN => Some(pl.has_any_pokemon_in_play()),
        CARD_LANAS_AID => Some(player_has_discard_sel(
            state,
            player,
            Sel::NonRuleBoxPokemonOrBasicEnergy,
        )),
        CARD_PERRIN => Some(player_has_hand_sel(state, player, Sel::PokemonAny) && !pl.deck.is_empty()),
        CARD_RAIFORT => Some(!pl.deck.is_empty()),
        CARD_JANINES_SECRET_ART => Some(
            player_has_darkness_slot(state, player)
                && player_has_deck_sel(state, player, Sel::DarknessBasicEnergy),
        ),
        CARD_CRISPIN => Some(player_has_deck_sel(state, player, Sel::BasicEnergy)),
        CARD_KOFU => Some(pl.hand.len() >= 3),
        CARD_JASMINES_GAZE => Some(pl.has_any_pokemon_in_play()),
        CARD_LISIAS_APPEAL => Some(opp_bench_has_basic(state, opp_id)),
        CARD_BLACK_BELTS_TRAINING => Some(pl.has_any_pokemon_in_play()),
        CARD_RUFFIAN => Some(opp_slot_with_tool_and_special(state, opp_id).is_some()),
        CARD_TEAM_ROCKETS_ARCHER => {
            Some(pl.last_ko_turn > 0 && pl.last_ko_turn + 1 == state.turn)
        }
        CARD_TEAM_ROCKETS_GIOVANNI => Some(tr_active_and_bench(state, player)),
        CARD_NS_PLAN => Some(
            !pl.active.is_empty() && player_has_benched_energy(state, player),
        ),
        _ => None,
    }
}

/// Extra read-only predicates kept out of `can_play`'s match for readability.
#[inline]
fn bianca_target(state: &GameState, player: PlayerId) -> Option<SlotRef> {
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot(state, player, sref);
        if slot.is_empty() || slot.damage == 0 {
            continue;
        }
        if query_max_hp(state, player, sref).saturating_sub(slot.damage) <= 30 {
            return Some(sref);
        }
    }
    None
}

#[inline]
fn player_has_future_pokemon(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_SLOTS).any(|s| {
        get_slot(state, player, SlotRef::from_index(s).unwrap())
            .top_card()
            .map(|c| {
                let def = card_def(state.cards[c as usize].def_id);
                def.kind == CardKind::Pokemon && is_future_pokemon(def)
            })
            .unwrap_or(false)
    })
}

#[inline]
fn player_has_benched_colorless(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_BENCH).any(|b| {
        matches_slot_filter(
            state,
            player,
            SlotRef::Bench(b as u8),
            SlotFilter::IsType(EnergyType::Colorless),
        )
    })
}

#[inline]
fn player_has_deck_sel(state: &GameState, player: PlayerId, sel: Sel) -> bool {
    state.players[player as usize]
        .deck
        .as_slice()
        .iter()
        .any(|&c| sel_matches(state, state.cards[c as usize].def_id, sel))
}

#[inline]
fn player_has_benched_ns(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_BENCH).any(|b| {
        get_slot(state, player, SlotRef::Bench(b as u8))
            .top_card()
            .map(|c| is_ns_pokemon(state.cards[c as usize].def_id))
            .unwrap_or(false)
    })
}

#[inline]
fn player_has_benched_energy(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_BENCH).any(|b| {
        !get_slot(state, player, SlotRef::Bench(b as u8))
            .energies
            .is_empty()
    })
}

#[inline]
fn player_has_darkness_slot(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_SLOTS).any(|s| {
        get_slot(state, player, SlotRef::from_index(s).unwrap())
            .top_card()
            .map(|c| card_def(state.cards[c as usize].def_id).energy_type == EnergyType::Darkness)
            .unwrap_or(false)
    })
}

#[inline]
fn tr_active_and_bench(state: &GameState, player: PlayerId) -> bool {
    let active_tr = state.players[player as usize]
        .active
        .top_card()
        .map(|c| is_tr_pokemon(state.cards[c as usize].def_id))
        .unwrap_or(false);
    if !active_tr {
        return false;
    }
    (0..MAX_BENCH).any(|b| {
        get_slot(state, player, SlotRef::Bench(b as u8))
            .top_card()
            .map(|c| is_tr_pokemon(state.cards[c as usize].def_id))
            .unwrap_or(false)
    })
}

// ---------------------------------------------------------------------------
// Item / Supporter effects
// ---------------------------------------------------------------------------

pub fn play(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    let opp = opponent(player);
    match def_id {
        // ---- Items ----
        CARD_GRABBER => {
            let mut found = None;
            for (i, &c) in state.players[opp as usize].hand.as_slice().iter().enumerate() {
                if card_def(state.cards[c as usize].def_id).kind == CardKind::Pokemon {
                    found = Some(i);
                    break;
                }
            }
            if let Some(i) = found {
                if let Some(card) = state.players[opp as usize].hand.remove_at(i) {
                    state.push_to_deck_bottom(opp, &[card]);
                }
            }
            true
        }
        CARD_CRUSHING_HAMMER => {
            if state.rng.flip_coin() {
                if let Some((sref, idx)) = slot_energy_index(state, opp, false) {
                    if let Some(card) = get_slot_mut(state, opp, sref).energies.remove_at(idx) {
                        state.players[opp as usize].discard.push(card);
                    }
                }
            }
            true
        }
        CARD_ENHANCED_HAMMER => {
            if let Some((sref, idx)) = slot_energy_index(state, opp, true) {
                if let Some(card) = get_slot_mut(state, opp, sref).energies.remove_at(idx) {
                    state.players[opp as usize].discard.push(card);
                }
            }
            true
        }
        CARD_ENERGY_SWITCH => {
            let mut src: Option<(SlotRef, usize)> = None;
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let slot = get_slot(state, player, sref);
                if slot.is_empty() {
                    continue;
                }
                for (i, &e) in slot.energies.as_slice().iter().enumerate() {
                    if is_basic_energy(card_def(state.cards[e as usize].def_id)) {
                        src = Some((sref, i));
                        break;
                    }
                }
                if src.is_some() {
                    break;
                }
            }
            if let Some((src_ref, idx)) = src {
                let dest = if src_ref != SlotRef::Active
                    && !state.players[player as usize].active.is_empty()
                {
                    Some(SlotRef::Active)
                } else {
                    (0..MAX_BENCH).find_map(|b| {
                        let sref = SlotRef::Bench(b as u8);
                        if sref != src_ref && !get_slot(state, player, sref).is_empty() {
                            Some(sref)
                        } else {
                            None
                        }
                    })
                };
                if let Some(d) = dest {
                    if let Some(card) = get_slot_mut(state, player, src_ref).energies.remove_at(idx) {
                        get_slot_mut(state, player, d).energies.push(card);
                    }
                }
            }
            true
        }
        CARD_POTION | CARD_POKE_VITAL_A | CARD_SUPER_POTION => {
            let amount = match def_id {
                CARD_POTION => 30,
                CARD_POKE_VITAL_A => 150,
                _ => 60,
            };
            if let Some(sref) = most_damaged_slot(state, player) {
                heal_slot(state, player, sref, amount);
                if def_id == CARD_SUPER_POTION
                    && !get_slot(state, player, sref).energies.is_empty()
                {
                    if let Some(card) = get_slot_mut(state, player, sref).energies.remove_at(0) {
                        state.players[player as usize].discard.push(card);
                    }
                }
            }
            true
        }
        CARD_ARVENS_SANDWICH => {
            if let Some(top) = state.players[player as usize].active.top_card() {
                let is_arven = is_arven_pokemon(state.cards[top as usize].def_id);
                let amount = if is_arven { 100 } else { 30 };
                let active = &mut state.players[player as usize].active;
                active.damage = active.damage.saturating_sub(amount);
            }
            true
        }
        CARD_SUPERIOR_ENERGY_RETRIEVAL => {
            state.pending.push(PendingStep::SearchDiscard {
                player,
                filter: CardFilter::BasicEnergy,
                remaining: 4,
                dest: DiscardDest::Hand,
                allow_done: true,
                shuffle_after: false,
            });
            state.pending.push(PendingStep::DiscardHand {
                player,
                remaining: 2,
            });
            true
        }
        CARD_TECHNO_RADAR => {
            deck_take_hand(state, player, Sel::FuturePokemon, 2);
            shuffle_deck(state, player);
            state.pending.push(PendingStep::DiscardHand {
                player,
                remaining: 1,
            });
            true
        }
        CARD_NEMONAS_BACKPACK => {
            discard_take_hand(state, player, Sel::NemonaCard, 2);
            true
        }
        CARD_REBOOT_POD => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let Some(top) = get_slot(state, player, sref).top_card() else {
                    continue;
                };
                if !is_future_pokemon(card_def(state.cards[top as usize].def_id)) {
                    continue;
                }
                let mut pick = None;
                for &c in state.players[player as usize].discard.as_slice() {
                    if is_basic_energy(card_def(state.cards[c as usize].def_id)) {
                        pick = Some(c);
                        break;
                    }
                }
                if let Some(c) = pick {
                    if state.players[player as usize].discard.remove_item(c) {
                        get_slot_mut(state, player, sref).energies.push(c);
                    }
                }
            }
            true
        }
        CARD_ACCOMPANYING_FLUTE => {
            let deck_len = state.players[opp as usize].deck.len();
            let look = deck_len.min(5);
            if look == 0 {
                return true;
            }
            let start = deck_len - look;
            let mut buf = [0u8; 5];
            let mut n = 0usize;
            for i in start..deck_len {
                buf[n] = state.players[opp as usize].deck.get(i).unwrap();
                n += 1;
            }
            for k in 0..n {
                let c = buf[k];
                let def = card_def(state.cards[c as usize].def_id);
                if def.kind != CardKind::Pokemon || def.stage != Stage::Basic {
                    continue;
                }
                if let Some(b) = state.players[opp as usize].first_empty_bench() {
                    state.players[opp as usize].deck.remove_item(c);
                    let slot = &mut state.players[opp as usize].bench[b];
                    slot.pokemon_stack.push(c);
                    slot.played_turn = state.turn;
                } else {
                    break;
                }
            }
            shuffle_deck(state, opp);
            true
        }
        CARD_HYPER_AROMA => {
            deck_take_hand(state, player, Sel::Stage1, 3);
            shuffle_deck(state, player);
            true
        }
        CARD_LOVE_BALL => {
            if let Some(c) = love_ball_target(state, player, opp) {
                if state.players[player as usize].deck.remove_item(c) {
                    state.players[player as usize].hand.push(c);
                }
            }
            shuffle_deck(state, player);
            true
        }
        CARD_SCOOP_UP_CYCLONE => {
            if let Some(sref) = scoop_slot(state, player, false) {
                return_pokemon(state, player, sref, true);
            }
            true
        }
        CARD_GLASS_TRUMPET => {
            let mut attached = 0u8;
            for b in 0..MAX_BENCH {
                if attached >= 2 {
                    break;
                }
                let sref = SlotRef::Bench(b as u8);
                if !matches_slot_filter(
                    state,
                    player,
                    sref,
                    SlotFilter::IsType(EnergyType::Colorless),
                ) {
                    continue;
                }
                let mut pick = None;
                for &c in state.players[player as usize].discard.as_slice() {
                    if is_basic_energy(card_def(state.cards[c as usize].def_id)) {
                        pick = Some(c);
                        break;
                    }
                }
                if let Some(c) = pick {
                    if state.players[player as usize].discard.remove_item(c) {
                        get_slot_mut(state, player, sref).energies.push(c);
                        attached += 1;
                    }
                } else {
                    break;
                }
            }
            true
        }
        CARD_BRILLIANT_BLENDER => {
            let mut buf = [0u8; 5];
            let mut n = 0usize;
            while n < buf.len() {
                match state.players[player as usize].deck.pop() {
                    Some(c) => {
                        buf[n] = c;
                        n += 1;
                    }
                    None => break,
                }
            }
            for &c in &buf[..n] {
                state.players[player as usize].discard.push(c);
            }
            shuffle_deck(state, player);
            true
        }
        CARD_CHILL_TEASER_TOY => {
            if let Some((sref, idx)) = slot_energy_index(state, opp, false) {
                if let Some(card) = get_slot_mut(state, opp, sref).energies.remove_at(idx) {
                    state.players[opp as usize].hand.push(card);
                }
            }
            true
        }
        CARD_DEDUCTION_KIT => {
            let mut buf = [0u8; 3];
            let mut n = 0usize;
            while n < buf.len() {
                match state.players[player as usize].deck.pop() {
                    Some(c) => {
                        buf[n] = c;
                        n += 1;
                    }
                    None => break,
                }
            }
            if n > 1 {
                state.rng.shuffle(&mut buf[..n]);
            }
            if n > 0 {
                state.push_to_deck_bottom(player, &buf[..n]);
            }
            true
        }
        CARD_ENERGY_SEARCH_PRO => {
            const ALL: [EnergyType; EnergyType::COUNT] = [
                EnergyType::Grass,
                EnergyType::Fire,
                EnergyType::Water,
                EnergyType::Lightning,
                EnergyType::Psychic,
                EnergyType::Fighting,
                EnergyType::Darkness,
                EnergyType::Metal,
                EnergyType::Dragon,
                EnergyType::Colorless,
            ];
            for et in ALL {
                let mut pick = None;
                for &c in state.players[player as usize].deck.as_slice() {
                    if is_basic_energy_of(card_def(state.cards[c as usize].def_id), et) {
                        pick = Some(c);
                        break;
                    }
                }
                if let Some(c) = pick {
                    if state.players[player as usize].deck.remove_item(c) {
                        state.players[player as usize].hand.push(c);
                    }
                }
            }
            shuffle_deck(state, player);
            true
        }
        CARD_SCRAMBLE_SWITCH => {
            let mut target = None;
            for b in 0..MAX_BENCH {
                if !get_slot(state, player, SlotRef::Bench(b as u8)).is_empty() {
                    target = Some(b);
                    break;
                }
            }
            if let Some(b) = target {
                {
                    let pl = &mut state.players[player as usize];
                    let mut old = pl.active;
                    old.clear_on_leave_active_or_evolve();
                    let new = pl.bench[b as usize];
                    pl.active = new;
                    pl.bench[b as usize] = old;
                }
                // Move any amount of Energy from the Pokémon moved to the Bench to the new Active.
                loop {
                    let taken = get_slot_mut(state, player, SlotRef::Bench(b as u8))
                        .energies
                        .pop();
                    match taken {
                        Some(c) => {
                            get_slot_mut(state, player, SlotRef::Active).energies.push(c);
                        }
                        None => break,
                    }
                }
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        CARD_TERA_ORB => {
            deck_take_hand(state, player, Sel::TeraPokemon, 1);
            shuffle_deck(state, player);
            true
        }
        CARD_ROTO_STICK => {
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 4,
                filter: CardFilter::Supporter,
                remaining: 4,
                dest: SearchDest::Hand,
                shuffle_remainder: true,
            });
            true
        }
        CARD_HOPS_BAG => {
            deck_take_bench(state, player, Sel::BasicHopsPokemon, 2);
            shuffle_deck(state, player);
            true
        }
        CARD_NS_PP_UP => {
            let mut bench_target = None;
            for b in 0..MAX_BENCH {
                let sref = SlotRef::Bench(b as u8);
                if let Some(top) = get_slot(state, player, sref).top_card() {
                    if is_ns_pokemon(state.cards[top as usize].def_id) {
                        bench_target = Some(sref);
                        break;
                    }
                }
            }
            if let Some(sref) = bench_target {
                let mut pick = None;
                for &c in state.players[player as usize].discard.as_slice() {
                    if is_basic_energy(card_def(state.cards[c as usize].def_id)) {
                        pick = Some(c);
                        break;
                    }
                }
                if let Some(c) = pick {
                    if state.players[player as usize].discard.remove_item(c) {
                        get_slot_mut(state, player, sref).energies.push(c);
                    }
                }
            }
            true
        }
        CARD_TEAM_ROCKETS_BOTHER_BOT => {
            let mut prize_idx = None;
            for (i, slot) in state.players[opp as usize].prizes.iter().enumerate() {
                if slot.card.is_some() && !slot.face_up {
                    prize_idx = Some(i);
                    break;
                }
            }
            if let Some(i) = prize_idx {
                let hand_len = state.players[opp as usize].hand.len();
                if hand_len > 0 {
                    let h = state.rng.gen_range(hand_len);
                    if let Some(hc) = state.players[opp as usize].hand.remove_at(h) {
                        if let Some(pc) = state.players[opp as usize].prizes[i].card.take() {
                            state.players[opp as usize].prizes[i].card = Some(hc);
                            state.players[opp as usize].hand.push(pc);
                        } else {
                            state.players[opp as usize].hand.push(hc);
                        }
                    }
                }
                state.players[opp as usize].prizes[i].face_up = true;
            }
            true
        }
        CARD_TEAM_ROCKETS_GREAT_BALL => {
            if state.rng.flip_coin() {
                deck_take_hand(state, player, Sel::EvolutionTrPokemon, 1);
            } else {
                deck_take_hand(state, player, Sel::BasicTrPokemon, 1);
            }
            shuffle_deck(state, player);
            true
        }
        CARD_TEAM_ROCKETS_TRANSCEIVER => {
            deck_take_hand(state, player, Sel::TrSupporter, 1);
            shuffle_deck(state, player);
            true
        }
        CARD_TM_MACHINE => {
            deck_take_hand(state, player, Sel::TmTool, 3);
            shuffle_deck(state, player);
            true
        }
        CARD_TOOL_SCRAPPER => {
            let mut removed = 0u8;
            // Two sweeps so that a second Tool on the same Pokémon can also be chosen.
            for _ in 0..2 {
                for owner in [opp, player] {
                    if removed >= 2 {
                        break;
                    }
                    for s in 0..MAX_SLOTS {
                        if removed >= 2 {
                            break;
                        }
                        let sref = SlotRef::from_index(s).unwrap();
                        if get_slot(state, owner, sref).tools.is_empty() {
                            continue;
                        }
                        if let Some(t) = get_slot_mut(state, owner, sref).tools.pop() {
                            state.players[owner as usize].discard.push(t);
                            removed += 1;
                        }
                    }
                }
                if removed >= 2 {
                    break;
                }
            }
            true
        }

        // ---- Supporters ----
        CARD_BILLS_TRANSFER => {
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 8,
                filter: CardFilter::AnyPokemon,
                remaining: 8,
                dest: SearchDest::Hand,
                shuffle_remainder: true,
            });
            true
        }
        CARD_ERIKAS_INVITATION => {
            let mut found = None;
            for (i, &c) in state.players[opp as usize].hand.as_slice().iter().enumerate() {
                let d = card_def(state.cards[c as usize].def_id);
                if d.kind == CardKind::Pokemon && d.stage == Stage::Basic {
                    found = Some(i);
                    break;
                }
            }
            if let (Some(i), Some(b)) = (
                found,
                state.players[opp as usize].first_empty_bench(),
            ) {
                if let Some(card) = state.players[opp as usize].hand.remove_at(i) {
                    let slot = &mut state.players[opp as usize].bench[b];
                    slot.pokemon_stack.push(card);
                    slot.played_turn = state.turn;
                    let po = &mut state.players[opp as usize];
                    let mut old = po.active;
                    old.clear_on_leave_active_or_evolve();
                    let new = po.bench[b];
                    po.active = new;
                    po.bench[b] = old;
                    state.pending.push(PendingStep::RunCheckState);
                }
            }
            true
        }
        CARD_GIOVANNIS_CHARISMA => {
            let mut moved = false;
            if let Some((sref, idx)) = slot_energy_index(state, opp, false) {
                if let Some(card) = get_slot_mut(state, opp, sref).energies.remove_at(idx) {
                    state.players[opp as usize].hand.push(card);
                    moved = true;
                }
            }
            if moved && !state.players[player as usize].active.is_empty() {
                let mut found = None;
                for (i, &c) in state.players[player as usize].hand.as_slice().iter().enumerate() {
                    if card_def(state.cards[c as usize].def_id).kind == CardKind::Energy {
                        found = Some(i);
                        break;
                    }
                }
                if let Some(i) = found {
                    if let Some(card) = state.players[player as usize].hand.remove_at(i) {
                        get_slot_mut(state, player, SlotRef::Active)
                            .energies
                            .push(card);
                    }
                }
            }
            true
        }
        CARD_JACQ => {
            deck_take_hand(state, player, Sel::Evolution, 2);
            shuffle_deck(state, player);
            true
        }
        CARD_PENNY => {
            if let Some(sref) = scoop_slot(state, player, true) {
                return_pokemon(state, player, sref, true);
            }
            true
        }
        CARD_TEAM_STAR_GRUNT => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if get_slot(state, opp, sref).energies.is_empty() {
                    continue;
                }
                if let Some(card) = get_slot_mut(state, opp, sref).energies.remove_at(0) {
                    state.players[opp as usize].deck.push(card);
                    break;
                }
            }
            true
        }
        CARD_DENDRA => {
            let n = hand_to_bottom(state, player, 1);
            if n > 0 {
                state.pending.push(PendingStep::DrawUpTo {
                    player,
                    target_hand_size: 5,
                });
            }
            true
        }
        CARD_FIGHTING_AU_LAIT => {
            if let Some(sref) = most_damaged_slot(state, player) {
                heal_slot(state, player, sref, 60);
            }
            true
        }
        CARD_SAGUARO => {
            let mut healed = 0u8;
            for s in 0..MAX_SLOTS {
                if healed >= 2 {
                    break;
                }
                let sref = SlotRef::from_index(s).unwrap();
                if get_slot(state, player, sref).damage > 0 {
                    heal_slot(state, player, sref, 50);
                    healed += 1;
                }
            }
            true
        }
        CARD_GEETA => {
            primitives::search_deck_and_attach(
                state,
                player,
                CardFilter::BasicEnergy,
                SlotFilter::Any,
                2,
                true,
            );
            if !state.players[player as usize].active.is_empty() {
                let modifier = TimedModifier {
                    kind: ModifierKind::CannotAttack,
                    expiry: Expiry::EndOfTurn {
                        player,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                };
                state.players[player as usize].active.modifiers.push(modifier);
            }
            true
        }
        CARD_ORTEGA => {
            if !state.players[opp as usize].hand.is_empty() {
                if let Some(card) = state.players[opp as usize].hand.remove_at(0) {
                    state.push_to_deck_bottom(opp, &[card]);
                    primitives::draw_cards(state, opp, 1);
                }
            }
            true
        }
        CARD_POPPY => {
            let active_ok = !state.players[player as usize].active.is_empty();
            let mut src = None;
            for b in 0..MAX_BENCH {
                let sref = SlotRef::Bench(b as u8);
                if !get_slot(state, player, sref).energies.is_empty() {
                    src = Some(sref);
                    break;
                }
            }
            if let Some(s) = src {
                if active_ok {
                    for _ in 0..2 {
                        if get_slot(state, player, s).energies.is_empty() {
                            break;
                        }
                        if let Some(card) = get_slot_mut(state, player, s).energies.remove_at(0) {
                            get_slot_mut(state, player, SlotRef::Active)
                                .energies
                                .push(card);
                        }
                    }
                }
            } else if active_ok {
                let dest = (0..MAX_BENCH).find_map(|b| {
                    let sref = SlotRef::Bench(b as u8);
                    if !get_slot(state, player, sref).is_empty() {
                        Some(sref)
                    } else {
                        None
                    }
                });
                if let Some(d) = dest {
                    for _ in 0..2 {
                        if get_slot(state, player, SlotRef::Active).energies.is_empty() {
                            break;
                        }
                        if let Some(card) =
                            get_slot_mut(state, player, SlotRef::Active).energies.remove_at(0)
                        {
                            get_slot_mut(state, player, d).energies.push(card);
                        }
                    }
                }
            }
            true
        }
        CARD_PROFESSOR_TUROS_SCENARIO => {
            if let Some(sref) = scoop_slot(state, player, false) {
                return_pokemon(state, player, sref, false);
            }
            true
        }
        CARD_RIKA => {
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 4,
                filter: CardFilter::Any,
                remaining: 2,
                dest: SearchDest::Hand,
                shuffle_remainder: false,
            });
            true
        }
        CARD_TULIP => {
            discard_take_hand(state, player, Sel::PsychicPokemonOrBasicPsychicEnergy, 4);
            true
        }
        CARD_PALDEAN_STUDENT => {
            let extra = state.players[player as usize]
                .discard
                .as_slice()
                .iter()
                .filter(|&&c| state.cards[c as usize].def_id == CARD_PALDEAN_STUDENT)
                .count() as u8;
            deck_take_hand(state, player, Sel::NonRuleBoxPokemon, 1u8.saturating_add(extra));
            shuffle_deck(state, player);
            true
        }
        CARD_BIANCAS_DEVOTION => {
            if let Some(sref) = bianca_target(state, player) {
                get_slot_mut(state, player, sref).damage = 0;
            }
            true
        }
        CARD_ERI => {
            let mut removed = 0u8;
            let mut i = 0usize;
            while i < state.players[opp as usize].hand.len() && removed < 2 {
                let c = state.players[opp as usize].hand.get(i).unwrap();
                if card_def(state.cards[c as usize].def_id).trainer_kind
                    == Some(TrainerKind::Item)
                {
                    if let Some(card) = state.players[opp as usize].hand.remove_at(i) {
                        state.players[opp as usize].discard.push(card);
                        removed += 1;
                    }
                } else {
                    i += 1;
                }
            }
            true
        }
        CARD_EXPLORERS_GUIDANCE => {
            look_top_take_discard(state, player, 6, 2);
            true
        }
        CARD_SALVATORE => {
            if let Some((sref, card)) = salvatore_plan(state, player) {
                evolve_from_deck(state, player, sref, card);
            }
            shuffle_deck(state, player);
            true
        }
        CARD_HASSEL => {
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 8,
                filter: CardFilter::Any,
                remaining: 3,
                dest: SearchDest::Hand,
                shuffle_remainder: true,
            });
            true
        }
        CARD_KIERAN => {
            if !state.players[player as usize].active.is_empty() {
                let modifier = TimedModifier {
                    kind: ModifierKind::AttackDamageBonus(0),
                    expiry: Expiry::EndOfTurn {
                        player,
                        turns_remaining: 1,
                    },
                    source_card: CARD_KIERAN,
                };
                state.players[player as usize].active.modifiers.push(modifier);
            }
            true
        }
        CARD_LANAS_AID => {
            discard_take_hand(state, player, Sel::NonRuleBoxPokemonOrBasicEnergy, 3);
            true
        }
        CARD_PERRIN => {
            let mut buf = [0u8; 2];
            let mut n = 0usize;
            let mut i = 0usize;
            while i < state.players[player as usize].hand.len() && n < buf.len() {
                let c = state.players[player as usize].hand.get(i).unwrap();
                if card_def(state.cards[c as usize].def_id).kind == CardKind::Pokemon {
                    if let Some(card) = state.players[player as usize].hand.remove_at(i) {
                        buf[n] = card;
                        n += 1;
                    }
                } else {
                    i += 1;
                }
            }
            for &c in &buf[..n] {
                state.players[player as usize].deck.push(c);
            }
            shuffle_deck(state, player);
            if n > 0 {
                deck_take_hand(state, player, Sel::PokemonAny, n as u8);
                shuffle_deck(state, player);
            }
            true
        }
        CARD_RAIFORT => {
            // Policy: the AI elects to discard none of the looked-at cards and puts them back
            // in their original order (a legal resolution of "discard any number").
            true
        }
        CARD_COLRESSS_TENACITY => {
            deck_take_hand(state, player, Sel::Stadium, 1);
            deck_take_hand(state, player, Sel::EnergyAny, 1);
            shuffle_deck(state, player);
            true
        }
        CARD_JANINES_SECRET_ART => {
            let mut attached = 0u8;
            let mut poisoned_active = false;
            for s in 0..MAX_SLOTS {
                if attached >= 2 {
                    break;
                }
                let sref = SlotRef::from_index(s).unwrap();
                if get_slot(state, player, sref).is_empty() {
                    continue;
                }
                let Some(top) = get_slot(state, player, sref).top_card() else {
                    continue;
                };
                if card_def(state.cards[top as usize].def_id).energy_type != EnergyType::Darkness {
                    continue;
                }
                let mut pick = None;
                for &c in state.players[player as usize].deck.as_slice() {
                    if sel_matches(state, state.cards[c as usize].def_id, Sel::DarknessBasicEnergy) {
                        pick = Some(c);
                        break;
                    }
                }
                if let Some(c) = pick {
                    if state.players[player as usize].deck.remove_item(c) {
                        get_slot_mut(state, player, sref).energies.push(c);
                        attached += 1;
                        if sref == SlotRef::Active {
                            poisoned_active = true;
                        }
                    }
                }
            }
            shuffle_deck(state, player);
            if poisoned_active && !state.players[player as usize].active.is_empty() {
                state.players[player as usize]
                    .active
                    .conditions
                    .apply(SC::POISONED);
            }
            true
        }
        CARD_CRISPIN => {
            let mut first: Option<CardInstId> = None;
            let mut first_type: Option<EnergyType> = None;
            for &c in state.players[player as usize].deck.as_slice() {
                let d = card_def(state.cards[c as usize].def_id);
                if is_basic_energy(d) {
                    first = Some(c);
                    first_type = Some(d.energy_type);
                    break;
                }
            }
            let mut second: Option<CardInstId> = None;
            if let Some(ft) = first_type {
                for &c in state.players[player as usize].deck.as_slice() {
                    let d = card_def(state.cards[c as usize].def_id);
                    if is_basic_energy(d) && d.energy_type != ft {
                        second = Some(c);
                        break;
                    }
                }
            }
            if let Some(c) = first {
                if state.players[player as usize].deck.remove_item(c) {
                    state.players[player as usize].hand.push(c);
                }
            }
            if let Some(c) = second {
                if !state.players[player as usize].deck.remove_item(c) {
                    shuffle_deck(state, player);
                    return true;
                }
                let dest = if !state.players[player as usize].active.is_empty() {
                    Some(SlotRef::Active)
                } else {
                    (0..MAX_BENCH).find_map(|b| {
                        let sref = SlotRef::Bench(b as u8);
                        if !get_slot(state, player, sref).is_empty() {
                            Some(sref)
                        } else {
                            None
                        }
                    })
                };
                match dest {
                    Some(d) => {
                        get_slot_mut(state, player, d).energies.push(c);
                    }
                    None => {
                        state.players[player as usize].hand.push(c);
                    }
                }
            }
            shuffle_deck(state, player);
            true
        }
        CARD_KOFU => {
            let n = hand_to_bottom(state, player, 2);
            if n >= 2 {
                primitives::draw_cards(state, player, 4);
            }
            true
        }
        CARD_CYRANO => {
            // "Search your deck for up to 3 Pokemon ex, reveal them, and put them into your
            // hand. Then, shuffle your deck." Interactive: the player picks 0..3 ex cards.
            primitives::search_deck_to_hand(state, player, CardFilter::PokemonEx, 3, true);
            true
        }
        CARD_DRAYTON => {
            let deck_len = state.players[player as usize].deck.len();
            let look = deck_len.min(7);
            if look > 0 {
                let start = deck_len - look;
                let mut poke: Option<CardInstId> = None;
                let mut trainer: Option<CardInstId> = None;
                for i in start..deck_len {
                    let c = state.players[player as usize].deck.get(i).unwrap();
                    match card_def(state.cards[c as usize].def_id).kind {
                        CardKind::Pokemon if poke.is_none() => poke = Some(c),
                        CardKind::Trainer if trainer.is_none() => trainer = Some(c),
                        _ => {}
                    }
                }
                if let Some(c) = poke {
                    state.players[player as usize].deck.remove_item(c);
                    state.players[player as usize].hand.push(c);
                }
                if let Some(c) = trainer {
                    state.players[player as usize].deck.remove_item(c);
                    state.players[player as usize].hand.push(c);
                }
            }
            shuffle_deck(state, player);
            true
        }
        CARD_JASMINES_GAZE => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if get_slot(state, player, sref).is_empty() {
                    continue;
                }
                let modifier = TimedModifier {
                    kind: ModifierKind::DamageReductionNextTurn(30),
                    expiry: Expiry::EndOfTurn {
                        player,
                        turns_remaining: 2,
                    },
                    source_card: def_id,
                };
                get_slot_mut(state, player, sref).modifiers.push(modifier);
            }
            true
        }
        CARD_LISIAS_APPEAL => {
            let mut target = None;
            for b in 0..MAX_BENCH {
                let sref = SlotRef::Bench(b as u8);
                if let Some(top) = get_slot(state, opp, sref).top_card() {
                    if card_def(state.cards[top as usize].def_id).stage == Stage::Basic {
                        target = Some(b);
                        break;
                    }
                }
            }
            if let Some(b) = target {
                let po = &mut state.players[opp as usize];
                let mut old = po.active;
                old.clear_on_leave_active_or_evolve();
                let new = po.bench[b];
                po.active = new;
                po.bench[b] = old;
                po.active.conditions.apply(SC::CONFUSED);
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        CARD_BLACK_BELTS_TRAINING => {
            if !state.players[player as usize].active.is_empty() {
                let modifier = TimedModifier {
                    kind: ModifierKind::AttackDamageBonus(0),
                    expiry: Expiry::EndOfTurn {
                        player,
                        turns_remaining: 1,
                    },
                    source_card: CARD_BLACK_BELTS_TRAINING,
                };
                state.players[player as usize].active.modifiers.push(modifier);
            }
            true
        }
        CARD_BROCKS_SCOUTING => {
            let n = deck_take_hand(state, player, Sel::BasicPokemon, 2);
            if n == 0 {
                deck_take_hand(state, player, Sel::Evolution, 1);
            }
            shuffle_deck(state, player);
            true
        }
        CARD_RUFFIAN => {
            if let Some(sref) = opp_slot_with_tool_and_special(state, opp) {
                if let Some(t) = get_slot_mut(state, opp, sref).tools.pop() {
                    state.players[opp as usize].discard.push(t);
                }
                let mut idx = None;
                {
                    let slot = get_slot(state, opp, sref);
                    for (i, &e) in slot.energies.as_slice().iter().enumerate() {
                        if !is_basic_energy(card_def(state.cards[e as usize].def_id)) {
                            idx = Some(i);
                            break;
                        }
                    }
                }
                if let Some(i) = idx {
                    if let Some(card) = get_slot_mut(state, opp, sref).energies.remove_at(i) {
                        state.players[opp as usize].discard.push(card);
                    }
                }
            }
            true
        }
        CARD_ETHANS_ADVENTURE => {
            deck_take_hand(state, player, Sel::EthanPokemonOrBasicFireEnergy, 3);
            shuffle_deck(state, player);
            true
        }
        CARD_TEAM_ROCKETS_ARCHER => {
            primitives::shuffle_hand_and_draw(state, opp, 3);
            primitives::shuffle_hand_and_draw(state, player, 5);
            true
        }
        CARD_TEAM_ROCKETS_GIOVANNI => {
            if tr_active_and_bench(state, player) {
                let mut btarget = None;
                for b in 0..MAX_BENCH {
                    if let Some(top) = get_slot(state, player, SlotRef::Bench(b as u8)).top_card() {
                        if is_tr_pokemon(state.cards[top as usize].def_id) {
                            btarget = Some(b);
                            break;
                        }
                    }
                }
                if let Some(b) = btarget {
                    {
                        let pl = &mut state.players[player as usize];
                        let mut old = pl.active;
                        old.clear_on_leave_active_or_evolve();
                        let new = pl.bench[b];
                        pl.active = new;
                        pl.bench[b] = old;
                    }
                    let mut opp_target = None;
                    for b in 0..MAX_BENCH {
                        if !get_slot(state, opp, SlotRef::Bench(b as u8)).is_empty() {
                            opp_target = Some(b);
                            break;
                        }
                    }
                    if let Some(ob) = opp_target {
                        let po = &mut state.players[opp as usize];
                        let mut old = po.active;
                        old.clear_on_leave_active_or_evolve();
                        let new = po.bench[ob];
                        po.active = new;
                        po.bench[ob] = old;
                    }
                    state.pending.push(PendingStep::RunCheckState);
                }
            }
            true
        }
        CARD_TEAM_ROCKETS_PETREL => {
            deck_take_hand(state, player, Sel::TrainerAny, 1);
            shuffle_deck(state, player);
            true
        }
        CARD_TEAM_ROCKETS_PROTON => {
            // NOTE: the "may be used on your first turn if you go first" clause cannot be honoured
            // because `ct_core::effect::can_play_trainer` rejects Supporters before the shard hook.
            deck_take_hand(state, player, Sel::BasicTrPokemon, 3);
            shuffle_deck(state, player);
            true
        }
        CARD_NS_PLAN => {
            if !state.players[player as usize].active.is_empty() {
                let mut moved = 0u8;
                for b in 0..MAX_BENCH {
                    if moved >= 2 {
                        break;
                    }
                    let sref = SlotRef::Bench(b as u8);
                    while moved < 2 && !get_slot(state, player, sref).energies.is_empty() {
                        if let Some(card) = get_slot_mut(state, player, sref).energies.remove_at(0) {
                            get_slot_mut(state, player, SlotRef::Active)
                                .energies
                                .push(card);
                            moved += 1;
                        }
                    }
                }
            }
            true
        }
        CARD_HILDA => {
            deck_take_hand(state, player, Sel::Evolution, 1);
            deck_take_hand(state, player, Sel::EnergyAny, 1);
            shuffle_deck(state, player);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Stadium once-per-turn effects
// ---------------------------------------------------------------------------

pub fn can_use_stadium(state: &GameState, player: PlayerId, def_id: CardDefId) -> bool {
    let pl = &state.players[player as usize];
    match def_id {
        CARD_CYCLING_ROAD => {
            player_has_hand_sel(state, player, Sel::BasicEnergy) && !pl.deck.is_empty()
        }
        CARD_ACADEMY_AT_NIGHT => !pl.hand.is_empty(),
        CARD_GRAND_TREE => grand_tree_plan(state, player).is_some(),
        CARD_SPIKEMUTH_GYM => {
            !pl.deck.is_empty() && player_has_deck_sel(state, player, Sel::MarniePokemon)
        }
        CARD_TEAM_ROCKETS_FACTORY => {
            pl.supporter_played_turn == state.turn
                && pl
                    .playing_trainer
                    .map(|c| is_tr_supporter(state.cards[c as usize].def_id))
                    .unwrap_or(false)
                && !pl.deck.is_empty()
        }
        CARD_FESTIVAL_GROUNDS => {
            let mut any = false;
            for p in 0..2u8 {
                for s in 0..MAX_SLOTS {
                    let slot = get_slot(state, p, SlotRef::from_index(s).unwrap());
                    if !slot.energies.is_empty() && !slot.conditions.is_empty() {
                        any = true;
                    }
                }
            }
            any
        }
        _ => false,
    }
}

pub fn use_stadium(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    match def_id {
        CARD_CYCLING_ROAD => {
            let mut found = None;
            for (i, &c) in state.players[player as usize].hand.as_slice().iter().enumerate() {
                if is_basic_energy(card_def(state.cards[c as usize].def_id)) {
                    found = Some(i);
                    break;
                }
            }
            if let Some(i) = found {
                if let Some(card) = state.players[player as usize].hand.remove_at(i) {
                    state.players[player as usize].discard.push(card);
                    primitives::draw_cards(state, player, 1);
                }
            }
            true
        }
        CARD_ACADEMY_AT_NIGHT => {
            if let Some(card) = state.players[player as usize].hand.remove_at(0) {
                // `deck.push` is the top of the deck (the stack pops from the end).
                state.players[player as usize].deck.push(card);
            }
            true
        }
        CARD_GRAND_TREE => {
            if let Some((sref, card)) = grand_tree_plan(state, player) {
                evolve_from_deck(state, player, sref, card);
                if let Some(c2) = stage2_for(state, player, sref) {
                    evolve_from_deck(state, player, sref, c2);
                }
            }
            shuffle_deck(state, player);
            true
        }
        CARD_SPIKEMUTH_GYM => {
            deck_take_hand(state, player, Sel::MarniePokemon, 1);
            shuffle_deck(state, player);
            true
        }
        CARD_TEAM_ROCKETS_FACTORY => {
            primitives::draw_cards(state, player, 2);
            true
        }
        CARD_FESTIVAL_GROUNDS => {
            // Continuous effect approximated as a once-per-turn clean-up: every Pokémon that has
            // an Energy attached recovers from all Special Conditions (both sides).
            for p in 0..2u8 {
                for s in 0..MAX_SLOTS {
                    let sref = SlotRef::from_index(s).unwrap();
                    let has_energy = !get_slot(state, p, sref).energies.is_empty();
                    if has_energy && !get_slot(state, p, sref).is_empty() {
                        get_slot_mut(state, p, sref).conditions.clear();
                    }
                }
            }
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Damage hooks
// ---------------------------------------------------------------------------

/// Incoming attack damage filter: type-resistance Berries, Granite Cave, Neutralization Zone.
pub fn query_incoming_damage(
    state: &GameState,
    attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    damage: u16,
) -> Option<u16> {
    let slot = get_slot(state, target_owner, target_slot);
    let Some(top) = slot.top_card() else {
        return Some(damage);
    };
    let def = card_def(state.cards[top as usize].def_id);
    let mut dmg = damage;

    if let Some((_, stad)) = state.stadium {
        match state.cards[stad as usize].def_id {
            CARD_GRANITE_CAVE => {
                if is_stevens_pokemon(def.id) {
                    dmg = dmg.saturating_sub(30);
                }
            }
            CARD_NEUTRALIZATION_ZONE => {
                // No Pokémon V exist in the Standard pool; the ex check covers the rule.
                let attacker_is_ex = state.players[attacker as usize]
                    .active
                    .top_card()
                    .map(|c| {
                        card_def(state.cards[c as usize].def_id)
                            .flags
                            .contains(CardFlags::IS_EX)
                    })
                    .unwrap_or(false);
                if attacker_is_ex && !def.flags.contains(CardFlags::IS_RULE_BOX) {
                    return None;
                }
            }
            _ => {}
        }
    }

    if !slot.tools.is_empty() && !tools_blocked_by_stadium(state) {
        let attack_type = state.players[attacker as usize]
            .active
            .top_card()
            .map(|c| card_def(state.cards[c as usize].def_id).energy_type);
        if let Some(et) = attack_type {
            // NOTE: the printed "then discard this card" rider cannot run from a read-only hook
            // (it needs `on_after_damage`, which is not routed to this shard).
            let berry = match et {
                EnergyType::Fire => Some(CARD_OCCA_BERRY),
                EnergyType::Psychic => Some(CARD_PAYAPA_BERRY),
                EnergyType::Metal => Some(CARD_BABIRI_BERRY),
                EnergyType::Darkness => Some(CARD_COLBUR_BERRY),
                EnergyType::Water => Some(CARD_PASSHO_BERRY),
                EnergyType::Dragon => Some(CARD_HABAN_BERRY),
                _ => None,
            };
            if let Some(tool) = berry {
                if slot_has_tool(state, target_owner, target_slot, tool) {
                    dmg = dmg.saturating_sub(60);
                }
            }
        }
    }

    Some(dmg)
}

/// Outgoing damage bonus: Kieran (+30) and Black Belt's Training (+40) against an Active ex.
pub fn query_outgoing_damage_bonus(state: &GameState, attacker: PlayerId, bonus: i16) -> i16 {
    let active = &state.players[attacker as usize].active;
    let opp_is_ex = state.players[opponent(attacker) as usize]
        .active
        .top_card()
        .map(|c| {
            card_def(state.cards[c as usize].def_id)
                .flags
                .contains(CardFlags::IS_EX)
        })
        .unwrap_or(false);
    if !opp_is_ex {
        return bonus;
    }
    let mut out = bonus;
    for m in active.modifiers.as_slice() {
        match m.source_card {
            CARD_KIERAN => out = out.saturating_add(30),
            CARD_BLACK_BELTS_TRAINING => out = out.saturating_add(40),
            _ => {}
        }
    }
    out
}

// ---------------------------------------------------------------------------
// TODO(engine): manifest cards that cannot be expressed with the hooks routed to this shard
// ---------------------------------------------------------------------------
//
// The following need a core hook that `ct-core` does not dispatch to `sv_extra_trainers`
// (or information the discrete action space cannot carry). They are intentionally left
// unscripted rather than mis-implemented; add the hook, then wire it in `scripts/mod.rs`.
//
// End-of-turn Tool triggers (needs `on_end_of_turn(player)` for Tools in play):
//   - 181  Leftovers (MEW 163)         — heal 20 from the Active at end of turn
//   - 1386 Powerglass (SFA 63)         — attach a Basic Energy from discard to the Active
//
// Static Tool modifiers (needs `query_incoming_damage`'s Weakness removal / HP / prize delta):
//   - 182  Protective Goggles (MEW 164) — Basic Pokémon has no Weakness (no Weakness query)
//   - 765  Patrol Cap (OBF 191)         — deck-discard protection query
//   - 936  Luxurious Cape (PAR 166)     — +100 HP (HP hook not routed here) + -1 prize on KO
//   - 1694 Counter Gain (SSP 169)       — attack-cost discount (`query_attack_cost_discount`)
//
// Post-damage / KO reactions (needs `on_after_damage` / `on_before_ko` routed here):
//   - 931  Cursed Duster (PAR 161)      — opponent discards a random card on KO
//   - 1306 Handheld Fan (TWM 150)       — move an Energy from the attacker to their Bench
//   - 1517 Deluxe Bomb (SCR 134)        — 12 damage counters on the attacker
//   - 1687 Amulet of Hope (SSP 162)     — search 3 cards when KO'd by attack damage
//
// Stadiums with hooks owned by other shards / missing hooks:
//   - 554  Calamitous Snowy Mountain (PAL 174) — on-attach-energy (`special_mechanics`)
//   - 766  Pokémon League Headquarters (OBF 192) — Basic attack cost +{C}
//   - 1150 Perilous Jungle (TEF 156)           — Pokémon Checkup poison counters
//   - 2104 Team Rocket's Watchtower (DRI 180)  — {C} ability lock (`standard.rs` hook)
//
// Technical Machine Tools (TM attack hooks live in `special_mechanics`):
//   - 948  Technical Machine: Evolution (PAR 178)
//   - 1713 Technical Machine: Fluorite (SSP 188)
//
// Unmodelled mechanics / hidden information:
//   - 1140 Ciphermaniac's Codebreaking (TEF 145) — needs `SearchDest::TopOfDeck` (2 in any order)
//   - 1315 Ogre's Mask (TWM 159)                 — in-place Ogerpon ex swap (discard <-> play)
//   - 1515 Briar (SCR 132)                       — +1 prize on a Tera KO (prize-delta modifier)
//   - 1715 Tyme (SSP 190)                        — opponent guesses hidden HP
//   - 1764 Amarys (PRE 93)                       — end-of-turn conditional hand discard
//
// Known approximations in the implemented set (documented at the call site):
//   - Berries reduce damage but cannot discard themselves (read-only hook).
//   - Festival Grounds clears conditions once per turn instead of continuously.
//   - Jasmine's Gaze covers Pokémon already in play (not ones played later).
//   - "Choose" effects (Penny, Scoop Up Cyclone, Professor Turo's Scenario, Poppy, Kieran,
//     Tool Scrapper, Crushing/Enhanced Hammer, N's Plan, Grabber, Ortega) use a fixed
//     greedy policy instead of a hidden-information choice.
//   - Raifort resolves as "discard none" (the looked-at cards keep their order), which is a
//     legal reading of "discard any number".
//   - Geeta's can't-attack rider is stored on the Active slot, so switching out clears it.
//   - Superior Energy Retrieval cannot exclude the two cards discarded as its own cost
//     (`SearchDiscard` runs after `DiscardHand`, so they are visible to the search).
//   - Team Rocket's Archer can only check "a Pokémon of yours was KO'd", not that it was a
//     Team Rocket's Pokémon (the KO record stores no card identity).
//   - Team Rocket's Proton's "use on your first turn if you go first" clause is unreachable:
//     `ct_core::effect::can_play_trainer` rejects Supporters before the script hook runs.

// ---------------------------------------------------------------------------
// Shard-local regression tests: every implemented script is executed once on a
// purpose-built board and the 120-card conservation / liveness invariants are checked.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::standard::init_standard;
    use ct_core::action::Action;
    use ct_core::cards::CARD_FIRE_ENERGY;
    use ct_core::invariants::check_invariants;
    use ct_core::state::GamePhase;

    const BASIC_ENERGIES: [CardDefId; 8] = [0, 1, 2, 3, 15, 16, 17, 18];

    fn base_deck() -> [CardDefId; 60] {
        let mut d = [CARD_FIRE_ENERGY; 60];
        d[0] = 34; // Pidgey (Basic, Colorless)
        d[1] = 34;
        d[2] = 22; // Charmander (Basic, Fire)
        d[3] = 1181; // Teal Mask Ogerpon ex (Basic, Tera)
        d
    }

    fn finish_setup(g: &mut GameState) {
        let mut guard = 0;
        while g.phase == GamePhase::Setup && guard < 200 {
            guard += 1;
            let mask = g.legal_mask();
            if mask[Action::EndOrDone.encode()] {
                g.step(Action::EndOrDone).unwrap();
            } else {
                let idx = mask.iter().position(|&b| b).expect("setup deadlock");
                g.step_index(idx).unwrap();
            }
        }
        assert_eq!(g.phase, GamePhase::PlayerTurn);
    }

    /// First player is fixed to 1 so `player 0` is on turn 2 and may play Supporters.
    fn started(seed: u64) -> GameState {
        let deck = base_deck();
        let mut g = GameState::new_with_fixed_order(deck, deck, 1, seed);
        finish_setup(&mut g);
        g.step(Action::EndOrDone).unwrap();
        assert_eq!(g.active_player, 0);
        assert_eq!(g.turn, 2);
        g
    }

    fn drive(g: &mut GameState) {
        for _ in 0..600 {
            if g.is_over() || g.pending.is_empty() {
                return;
            }
            let mask = g.legal_mask();
            let Some(idx) = mask.iter().position(|&b| b) else {
                return;
            };
            if g.step_index(idx).is_err() {
                return;
            }
        }
        panic!("pending steps never drained");
    }

    fn inject(g: &mut GameState, p: PlayerId, def: CardDefId) -> Option<CardInstId> {
        let c = g.players[p as usize].deck.pop()?;
        g.cards[c as usize].def_id = def;
        Some(c)
    }

    /// Purpose-built board that satisfies the preconditions of almost every script.
    fn stock(g: &mut GameState) {
        // Fighting Au Lait: P0 must have more Prize cards remaining than P1.
        if let Some(c) = g.players[1].prizes[5].card.take() {
            g.players[1].hand.push(c);
        }
        // Hassel / Team Rocket's Archer: a KO during the opponent's last turn.
        if g.turn >= 2 {
            g.players[0].last_ko_turn = g.turn - 1;
        }
        // P0 Active: damaged Basic Tera ex (Glass Trumpet / Bianca's Devotion / potions).
        let active = g.players[0].active.top_card().unwrap();
        g.cards[active as usize].def_id = 1181;
        let max_hp = query_max_hp(g, 0, SlotRef::Active);
        g.players[0].active.damage = max_hp.saturating_sub(25);
        // P0 Bench: Colorless / Future / N's / Marnie's (Darkness).
        let layout: [CardDefId; 4] = [34, 1233, 1867, 2055];
        for (i, &def) in layout.iter().enumerate() {
            let sref = SlotRef::Bench(i as u8);
            let inst = match get_slot(g, 0, sref).top_card() {
                Some(c) => c,
                None => {
                    let Some(c) = inject(g, 0, def) else { continue };
                    let slot = get_slot_mut(g, 0, sref);
                    slot.pokemon_stack.push(c);
                    slot.played_turn = 0;
                    c
                }
            };
            g.cards[inst as usize].def_id = def;
        }
        // Energy on our Active + Bench (Energy Switch / Poppy / N's Plan / retreat costs).
        for _ in 0..2 {
            if let Some(c) = inject(g, 0, 0) {
                get_slot_mut(g, 0, SlotRef::Active).energies.push(c);
            }
        }
        if let Some(c) = inject(g, 0, 2) {
            get_slot_mut(g, 0, SlotRef::Bench(0)).energies.push(c);
        }
        // P1 Active: an ex holding a Tool and a Special Energy (Ruffian / hammers / berries).
        let p1_active = g.players[1].active.top_card().unwrap();
        g.cards[p1_active as usize].def_id = 700;
        if let Some(t) = inject(g, 1, CARD_OCCA_BERRY) {
            get_slot_mut(g, 1, SlotRef::Active).tools.push(t);
        }
        if let Some(e) = inject(g, 1, 570) {
            get_slot_mut(g, 1, SlotRef::Active).energies.push(e);
        }
        // P1 Bench: a Basic Pokémon (Lisia's Appeal) plus a Basic Energy.
        if let Some(b) = g.players[1].first_empty_bench() {
            if let Some(c) = inject(g, 1, 34) {
                let slot = &mut g.players[1].bench[b];
                slot.pokemon_stack.push(c);
                slot.played_turn = 0;
            }
            if let Some(e) = inject(g, 1, 17) {
                g.players[1].bench[b].energies.push(e);
            }
        }
        // P1 hand: a Basic Pokémon and an Item (Erika's Invitation / Eri / Grabber).
        if let Some(c) = inject(g, 1, 34) {
            g.players[1].hand.push(c);
        }
        if let Some(c) = inject(g, 1, CARD_CRUSHING_HAMMER) {
            g.players[1].hand.push(c);
        }
        // P0 hand: Energy of every type + a Pokémon (Giovanni / Geeta / Perrin).
        for &d in &BASIC_ENERGIES {
            if let Some(c) = inject(g, 0, d) {
                g.players[0].hand.push(c);
            }
        }
        if let Some(c) = inject(g, 0, 34) {
            g.players[0].hand.push(c);
        }
        // P0 discard: Energy, Pokémon, Trainers, Tool, Stadium, Nemona.
        for &d in &[0u16, 3, 17] {
            if let Some(c) = inject(g, 0, d) {
                g.players[0].discard.push(c);
            }
        }
        for _ in 0..2 {
            if let Some(c) = inject(g, 0, 34) {
                g.players[0].discard.push(c);
            }
        }
        for &d in &[CARD_NEMONA, CARD_CRUSHING_HAMMER, 376u16, CARD_GRANITE_CAVE] {
            if let Some(c) = inject(g, 0, d) {
                g.players[0].discard.push(c);
            }
        }
        // P0 deck: evolution lines + every search target this shard can ask for.
        const DECK_SEED: [CardDefId; 16] = [
            35,   // Pidgeotto (evolves from the Pidgey on our Bench)
            700,  // Charizard ex (Cyrano / Love Ball)
            1181, // Tera Pokémon (Tera Orb)
            1233, // Future Pokémon (Techno Radar / Reboot Pod)
            1857, // Hop's Silicobra (Hop's Bag)
            2055, // Marnie's Purrloin (Spikemuth Gym)
            2037, // Team Rocket's Ekans (Great Ball / Proton)
            1957, // Ethan's Cyndaquil (Ethan's Adventure)
            0, 1, 3, 17, // Basic Energies (Crispin / Energy Search Pro)
            CARD_NEMONA,       // 364
            2094,              // Team Rocket's Archer (Transceiver)
            946,               // TM: Blindside (TM Machine)
            CARD_GRANITE_CAVE, // Stadium (Colress's Tenacity)
        ];
        for &d in &DECK_SEED {
            if let Some(c) = inject(g, 0, d) {
                g.push_to_deck_bottom(0, &[c]);
            }
        }
    }

    fn tune_board(g: &mut GameState, id: CardDefId) {
        if id == CARD_TEAM_ROCKETS_GIOVANNI {
            // Requires a Team Rocket's Active and a Team Rocket's Benched Pokémon.
            let a = g.players[0].active.top_card().unwrap();
            g.cards[a as usize].def_id = 2037;
            let b = get_slot(g, 0, SlotRef::Bench(3)).top_card().unwrap();
            g.cards[b as usize].def_id = 2037;
        }
    }

    #[test]
    fn every_item_and_supporter_script_executes_cleanly() {
        init_standard();
        let mut fired = 0usize;
        let mut skipped: Vec<(CardDefId, &'static str)> = Vec::new();
        for (i, &id) in SCRIPTED.iter().enumerate() {
            let kind = card_def(id).trainer_kind;
            if kind == Some(TrainerKind::Tool) || kind == Some(TrainerKind::Stadium) {
                continue;
            }
            let mut g = started(2_000 + i as u64);
            stock(&mut g);
            tune_board(&mut g, id);
            let Some(inst) = inject(&mut g, 0, id) else {
                continue;
            };
            g.players[0].hand.push(inst);
            let idx = g.players[0]
                .hand
                .as_slice()
                .iter()
                .position(|&c| c == inst)
                .unwrap();
            let action = Action::SelectHand(idx as u8);
            if !g.legal_mask()[action.encode()] {
                skipped.push((id, card_def(id).name));
                continue;
            }
            g.step(action)
                .unwrap_or_else(|e| panic!("card {id} failed to start: {e}"));
            drive(&mut g);
            check_invariants(&g).unwrap_or_else(|e| panic!("card {id}: {e}"));
            fired += 1;
        }
        eprintln!("sv_extra_trainers: {fired} items/supporters fired, skipped {skipped:?}");
        assert_eq!(fired, 74, "skipped: {skipped:?}");
    }

    #[test]
    fn stadium_scripts_execute_cleanly() {
        init_standard();
        let mut used = 0usize;
        let mut skipped: Vec<(CardDefId, &'static str)> = Vec::new();
        for (i, &id) in STADIUMS.iter().enumerate() {
            let mut g = started(4_000 + i as u64);
            stock(&mut g);
            let Some(inst) = inject(&mut g, 0, id) else {
                continue;
            };
            g.players[0].hand.push(inst);
            let idx = g.players[0]
                .hand
                .as_slice()
                .iter()
                .position(|&c| c == inst)
                .unwrap();
            g.step(Action::SelectHand(idx as u8))
                .unwrap_or_else(|e| panic!("stadium {id} failed to start: {e}"));
            drive(&mut g);
            check_invariants(&g).unwrap();

            if id == CARD_TEAM_ROCKETS_FACTORY {
                // Fabricate "played a Team Rocket's Supporter this turn".
                if let Some(c) = inject(&mut g, 0, CARD_TEAM_ROCKETS_ARCHER) {
                    g.players[0].playing_trainer = Some(c);
                    g.players[0].supporter_played_turn = g.turn;
                }
            }
            if id == CARD_FESTIVAL_GROUNDS {
                g.players[0].active.conditions.apply(SC::POISONED);
            }
            g.players[0].stadium_used_turn = 0;

            if g.legal_mask()[Action::UseStadium.encode()] {
                g.step(Action::UseStadium).unwrap();
                drive(&mut g);
                check_invariants(&g).unwrap_or_else(|e| panic!("stadium use {id}: {e}"));
                used += 1;
            } else {
                skipped.push((id, card_def(id).name));
            }
        }
        eprintln!("sv_extra_trainers: {used} stadium effects used, skipped {skipped:?}");
        assert_eq!(used, 6, "skipped: {skipped:?}");
        for (id, _) in &skipped {
            assert!(matches!(
                *id,
                CARD_GRANITE_CAVE | CARD_NEUTRALIZATION_ZONE
            ));
        }
    }

    #[test]
    fn damage_hooks_apply() {
        init_standard();
        let mut g = started(7_000);
        stock(&mut g);

        // Occa Berry: a Fire attacker deals 60 less to the Berry holder.
        let p0_active = g.players[0].active.top_card().unwrap();
        g.cards[p0_active as usize].def_id = 22; // Charmander (Fire)
        assert_eq!(
            query_incoming_damage(&g, 0, 1, SlotRef::Active, 100),
            Some(40)
        );

        // Jamming Tower switches every Tool effect off.
        let jt = inject(&mut g, 0, CARD_JAMMING_TOWER).unwrap();
        g.stadium = Some((0, jt));
        assert_eq!(
            query_incoming_damage(&g, 0, 1, SlotRef::Active, 100),
            Some(100)
        );
        g.stadium = None;
        g.players[0].discard.push(jt);

        // Granite Cave: Steven's Pokémon take 30 less from any attacker.
        let gc = inject(&mut g, 0, CARD_GRANITE_CAVE).unwrap();
        g.stadium = Some((0, gc));
        let steven = g.players[0].active.top_card().unwrap();
        g.cards[steven as usize].def_id = 2008; // Steven's Baltoy
        assert_eq!(
            query_incoming_damage(&g, 1, 0, SlotRef::Active, 100),
            Some(70)
        );
        g.stadium = None;
        g.players[0].discard.push(gc);

        // Neutralization Zone: non-Rule-Box targets are shielded from an ex attacker.
        let nz = inject(&mut g, 0, CARD_NEUTRALIZATION_ZONE).unwrap();
        g.stadium = Some((0, nz));
        let p1_active = g.players[1].active.top_card().unwrap();
        g.cards[p1_active as usize].def_id = 700; // an ex attacker
        assert_eq!(
            query_incoming_damage(&g, 1, 0, SlotRef::Bench(0), 100),
            None
        );
        g.cards[steven as usize].def_id = 1181; // an ex target is not protected
        assert_eq!(
            query_incoming_damage(&g, 1, 0, SlotRef::Active, 100),
            Some(100)
        );
        g.stadium = None;
        g.players[0].discard.push(nz);

        // Outgoing bonuses: Kieran +30 / Black Belt's Training +40, only vs an Active ex.
        g.cards[p1_active as usize].def_id = 700;
        g.players[0].active.modifiers.push(TimedModifier {
            kind: ModifierKind::AttackDamageBonus(0),
            expiry: Expiry::EndOfTurn {
                player: 0,
                turns_remaining: 1,
            },
            source_card: CARD_KIERAN,
        });
        assert_eq!(query_outgoing_damage_bonus(&g, 0, 0), 30);
        g.players[0]
            .active
            .modifiers
            .retain(|m| m.source_card != CARD_KIERAN);
        g.players[0].active.modifiers.push(TimedModifier {
            kind: ModifierKind::AttackDamageBonus(0),
            expiry: Expiry::EndOfTurn {
                player: 0,
                turns_remaining: 1,
            },
            source_card: CARD_BLACK_BELTS_TRAINING,
        });
        assert_eq!(query_outgoing_damage_bonus(&g, 0, 0), 40);
        // No Rule Box on the defending Active -> no bonus.
        g.cards[p1_active as usize].def_id = 34;
        assert_eq!(query_outgoing_damage_bonus(&g, 0, 0), 0);
    }
}
