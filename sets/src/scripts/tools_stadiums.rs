//! Standard Tool, Stadium, and Special Energy scripts shard (`tools/gen_carddb/shards/tools_stadiums.json`).
//!
//! Architecture constraints:
//! - Zero string lookups on hot path (match integer `CardDefId`s and `CardFlags` only).
//! - Zero heap allocations on hot path (no `Vec`, `String`, `HashMap`, or closures).
//! - All Tool passive hooks check `!tools_blocked_by_stadium(state)` (Jamming Tower).

use ct_core::cards::{CardDef, card_def};
use ct_core::effect::{get_slot, matches_card_filter};
use ct_core::pending::CardFilter;
use ct_core::state::{GameState, ModifierKind};
use ct_core::types::{
    CardDefId, CardFlags, EnergyType, EventMask, MAX_BENCH, PlayerId, SlotRef,
    SpecialConditions, Stage, ZoneMask, opponent,
};

use crate::generated_cards::NUM_STANDARD_CARDS;

pub const CARD_ROCKETS_WATCHTOWER: CardDefId = 2104;
pub const CARD_LEGENDARY_TRENCH: CardDefId = 3061;
pub const CARD_CALAMITOUS_SNOWY_MOUNTAIN: CardDefId = 554;
pub const CARD_PERILOUS_JUNGLE: CardDefId = 1150;
pub const CARD_LUXURIOUS_CAPE: CardDefId = 936;
pub const CARD_LEAGUE_HQ: CardDefId = 766;
pub const CARD_NIGHTTIME_MINE: CardDefId = 2710;
pub const CARD_FOREST_OF_VITALITY: CardDefId = 2485;
pub const CARD_RISKY_RUINS: CardDefId = 2494;
pub const CARD_BATTLE_CAGE: CardDefId = 2582;
pub const CARD_POWERGLASS: CardDefId = 1386;
pub const CARD_HANDHELD_FAN: CardDefId = 1306;
pub const CARD_DIZZYING_VALLEY: CardDefId = 2585;
pub const CARD_PATROL_CAP: CardDefId = 765;
pub const CARD_BACKTRACK_BADGE: CardDefId = 2956;
use crate::primitives;

// ---------------------------------------------------------------------------
// CardDefId constants (from tools/gen_carddb/shards/tools_stadiums.json)
// ---------------------------------------------------------------------------

// Already scripted in `sets/src/standard.rs` (referenced here for Jamming Tower check):
const CARD_JAMMING_TOWER: CardDefId = 1309;

// Tools implemented in this shard:
const CARD_BIG_AIR_BALLOON: CardDefId = 173;
const CARD_VITALITY_BAND: CardDefId = 379;
const CARD_CHOICE_BELT: CardDefId = 556;
const CARD_ANCIENT_BOOSTER_ENERGY_CAPSULE: CardDefId = 929;
const CARD_FUTURE_BOOSTER_ENERGY_CAPSULE: CardDefId = 934;
const CARD_MAXIMUM_BELT: CardDefId = 1148;
const CARD_BINDING_MOCHI: CardDefId = 1378;
const CARD_GRAVITY_GEMSTONE: CardDefId = 1520;
const CARD_HOPS_CHOICE_BAND: CardDefId = 1916;
const CARD_CYNTHIAS_POWER_WEIGHT: CardDefId = 2087;
const CARD_AIR_BALLOON: CardDefId = 2185;
const CARD_BRAVE_BANGLE: CardDefId = 2269;

// Stadiums implemented in this shard:
const CARD_BEACH_COURT: CardDefId = 351;
const CARD_CALAMITOUS_WASTELAND: CardDefId = 555;
const CARD_PRACTICE_STUDIO: CardDefId = 566;
const CARD_TOWN_STORE: CardDefId = 769;
const CARD_MOONLIT_HILL: CardDefId = 993;
const CARD_COMMUNITY_CENTER: CardDefId = 1302;
const CARD_GRAVITY_MOUNTAIN: CardDefId = 1702;
const CARD_LIVELY_STADIUM: CardDefId = 1705;
const CARD_LEVINCIA: CardDefId = 1918;
const CARD_NS_CASTLE: CardDefId = 1920;
const CARD_POSTWICK: CardDefId = 1922;
const CARD_PARADISE_RESORT: CardDefId = 2293;

const SCRIPTED_TOOLS_AND_STADIUMS: [CardDefId; 37] = [
    // Tools (12)
    CARD_BIG_AIR_BALLOON,
    CARD_VITALITY_BAND,
    CARD_CHOICE_BELT,
    CARD_ANCIENT_BOOSTER_ENERGY_CAPSULE,
    CARD_FUTURE_BOOSTER_ENERGY_CAPSULE,
    CARD_MAXIMUM_BELT,
    CARD_BINDING_MOCHI,
    CARD_GRAVITY_GEMSTONE,
    CARD_HOPS_CHOICE_BAND,
    CARD_CYNTHIAS_POWER_WEIGHT,
    CARD_AIR_BALLOON,
    CARD_BRAVE_BANGLE,
    // Stadiums (12)
    CARD_BEACH_COURT,
    CARD_CALAMITOUS_WASTELAND,
    CARD_PRACTICE_STUDIO,
    CARD_TOWN_STORE,
    CARD_MOONLIT_HILL,
    CARD_COMMUNITY_CENTER,
    CARD_GRAVITY_MOUNTAIN,
    CARD_LIVELY_STADIUM,
    CARD_LEVINCIA,
    CARD_NS_CASTLE,
    CARD_POSTWICK,
    CARD_PARADISE_RESORT,
    CARD_ROCKETS_WATCHTOWER,
    CARD_CALAMITOUS_SNOWY_MOUNTAIN,
    CARD_PERILOUS_JUNGLE,
    CARD_LEAGUE_HQ,
    CARD_NIGHTTIME_MINE,
    CARD_FOREST_OF_VITALITY,
    CARD_RISKY_RUINS,
    CARD_BATTLE_CAGE,
    CARD_POWERGLASS,
    CARD_HANDHELD_FAN,
    CARD_DIZZYING_VALLEY,
    CARD_PATROL_CAP,
    CARD_BACKTRACK_BADGE,
];

pub const fn patch(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    let mut i = 0;
    while i < SCRIPTED_TOOLS_AND_STADIUMS.len() {
        let id = SCRIPTED_TOOLS_AND_STADIUMS[i];
        cards[id as usize].script = id;
        i += 1;
    }

    // Ensure ACE SPEC flag on Maximum Belt
    cards[CARD_MAXIMUM_BELT as usize].flags = cards[CARD_MAXIMUM_BELT as usize]
        .flags
        .union(CardFlags::IS_ACE_SPEC);

    // Stadium zones & event masks
    let hp_stadiums: [CardDefId; 2] = [CARD_GRAVITY_MOUNTAIN, CARD_LIVELY_STADIUM];
    let mut h = 0;
    while h < hp_stadiums.len() {
        let id = hp_stadiums[h] as usize;
        cards[id].zones = ZoneMask::STADIUM;
        cards[id].listens = EventMask::CHECK_HP;
        h += 1;
    }

    let retreat_stadiums: [CardDefId; 4] = [
        CARD_BEACH_COURT,
        CARD_CALAMITOUS_WASTELAND,
        CARD_NS_CASTLE,
        CARD_PARADISE_RESORT,
    ];
    let mut r = 0;
    while r < retreat_stadiums.len() {
        let id = retreat_stadiums[r] as usize;
        cards[id].zones = ZoneMask::STADIUM;
        cards[id].listens = EventMask::CHECK_RETREAT_COST;
        r += 1;
    }

    let dmg_stadiums: [CardDefId; 2] = [CARD_PRACTICE_STUDIO, CARD_POSTWICK];
    let mut d = 0;
    while d < dmg_stadiums.len() {
        let id = dmg_stadiums[d] as usize;
        cards[id].zones = ZoneMask::STADIUM;
        cards[id].listens = EventMask::DEAL_DAMAGE;
        d += 1;
    }

    cards[CARD_ROCKETS_WATCHTOWER as usize].zones = ZoneMask::STADIUM;
    cards[CARD_CALAMITOUS_SNOWY_MOUNTAIN as usize].zones = ZoneMask::STADIUM;
    cards[CARD_PERILOUS_JUNGLE as usize].zones = ZoneMask::STADIUM;
    cards[CARD_LEAGUE_HQ as usize].zones = ZoneMask::STADIUM;
    cards[CARD_NIGHTTIME_MINE as usize].zones = ZoneMask::STADIUM;
    cards[CARD_FOREST_OF_VITALITY as usize].zones = ZoneMask::STADIUM;
    cards[CARD_RISKY_RUINS as usize].zones = ZoneMask::STADIUM;
    cards[CARD_BATTLE_CAGE as usize].zones = ZoneMask::STADIUM;
    cards[CARD_POWERGLASS as usize].zones = ZoneMask::IN_PLAY;
    cards[CARD_HANDHELD_FAN as usize].zones = ZoneMask::IN_PLAY;
    cards[CARD_DIZZYING_VALLEY as usize].zones = ZoneMask::STADIUM;
    cards[CARD_PATROL_CAP as usize].zones = ZoneMask::IN_PLAY;
    cards[CARD_BACKTRACK_BADGE as usize].zones = ZoneMask::IN_PLAY;

    let active_stadiums: [CardDefId; 4] = [
        CARD_TOWN_STORE,
        CARD_MOONLIT_HILL,
        CARD_COMMUNITY_CENTER,
        CARD_LEVINCIA,
    ];
    let mut a = 0;
    while a < active_stadiums.len() {
        let id = active_stadiums[a] as usize;
        cards[id].zones = ZoneMask::STADIUM;
        a += 1;
    }
}

// ---------------------------------------------------------------------------
// Helpers (zero allocation, integer CardDefId / CardFlags matching only)
// ---------------------------------------------------------------------------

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
    let tools = get_slot(state, owner, slot).tools.as_slice();
    for &t in tools {
        if state.cards[t as usize].def_id == tool_def {
            return true;
        }
    }
    false
}

#[inline]
fn active_stadium_def(state: &GameState) -> Option<CardDefId> {
    state
        .stadium
        .map(|(_, stad_inst)| state.cards[stad_inst as usize].def_id)
}

#[inline]
fn is_ancient_pokemon(def: &CardDef) -> bool {
    def.flags.contains(CardFlags::IS_ANCIENT)
        || matches!(
            def.id,
            856 | 877
                | 878
                | 893
                | 894
                | 1034
                | 1046
                | 1073
                | 1074
                | 1092
                | 1093
                | 1094
                | 1105
                | 1115
                | 1119
                | 1219
                | 1250
                | 1349
                | 1473
                | 1494
                | 1563
                | 1621
                | 1641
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

#[inline]
fn is_hops_pokemon(def_id: CardDefId) -> bool {
    matches!(
        def_id,
        1857 | 1858 | 1879 | 1882 | 1888 | 1904 | 1905 | 1906 | 1907 | 1909 | 2346 | 2353
    )
}

#[inline]
fn is_cynthias_pokemon(def_id: CardDefId) -> bool {
    matches!(
        def_id,
        1933 | 1934 | 1977 | 1978 | 2027 | 2028 | 2029 | 2054
    )
}

#[inline]
fn is_ns_pokemon(def_id: CardDefId) -> bool {
    matches!(
        def_id,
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
    )
}

#[inline]
fn is_psyduck(def_id: CardDefId) -> bool {
    def_id == 72
}

#[inline]
fn has_any_damaged_pokemon(state: &GameState, player: PlayerId) -> bool {
    let pl = &state.players[player as usize];
    if !pl.active.is_empty() && pl.active.damage > 0 {
        return true;
    }
    for b in 0..MAX_BENCH {
        if !pl.bench[b].is_empty() && pl.bench[b].damage > 0 {
            return true;
        }
    }
    false
}

#[inline]
fn heal_all_own_pokemon(state: &mut GameState, player: PlayerId, amount: u16) {
    let pl = &mut state.players[player as usize];
    if !pl.active.is_empty() {
        pl.active.damage = pl.active.damage.saturating_sub(amount);
    }
    for b in 0..MAX_BENCH {
        if !pl.bench[b].is_empty() {
            pl.bench[b].damage = pl.bench[b].damage.saturating_sub(amount);
        }
    }
}

#[inline]
fn has_hand_match(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    for &c in state.players[player as usize].hand.as_slice() {
        if matches_card_filter(state.cards[c as usize].def_id, filter) {
            return true;
        }
    }
    false
}

#[inline]
fn has_discard_match(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    for &c in state.players[player as usize].discard.as_slice() {
        if matches_card_filter(state.cards[c as usize].def_id, filter) {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Script Hooks
// ---------------------------------------------------------------------------

pub fn can_play(_state: &GameState, _player: PlayerId, _def_id: CardDefId) -> Option<bool> {
    None
}

pub fn play(_state: &mut GameState, _player: PlayerId, _def_id: CardDefId) -> bool {
    false
}

pub fn can_use_stadium(state: &GameState, player: PlayerId, def_id: CardDefId) -> bool {
    let pl = &state.players[player as usize];
    match def_id {
        CARD_TOWN_STORE => !pl.deck.is_empty(),
        CARD_MOONLIT_HILL => {
            has_any_damaged_pokemon(state, player)
                && has_hand_match(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Psychic),
                )
        }
        CARD_COMMUNITY_CENTER => {
            pl.supporter_played_turn == state.turn && has_any_damaged_pokemon(state, player)
        }
        CARD_LEVINCIA => has_discard_match(
            state,
            player,
            CardFilter::BasicEnergyOfType(EnergyType::Lightning),
        ),
        _ => false,
    }
}

pub fn use_stadium(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    match def_id {
        CARD_TOWN_STORE => {
            primitives::search_deck_to_hand(state, player, CardFilter::Tool, 1, true);
            true
        }
        CARD_MOONLIT_HILL => {
            let mut found_idx = None;
            for (i, &c) in state.players[player as usize]
                .hand
                .as_slice()
                .iter()
                .enumerate()
            {
                if matches_card_filter(
                    state.cards[c as usize].def_id,
                    CardFilter::BasicEnergyOfType(EnergyType::Psychic),
                ) {
                    found_idx = Some(i);
                    break;
                }
            }
            if let Some(idx) = found_idx {
                if let Some(card) = state.players[player as usize].hand.remove_at(idx) {
                    state.players[player as usize].discard.push(card);
                    heal_all_own_pokemon(state, player, 30);
                }
            }
            true
        }
        CARD_COMMUNITY_CENTER => {
            heal_all_own_pokemon(state, player, 10);
            true
        }
        CARD_LEVINCIA => {
            primitives::recover_from_discard_to_hand(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                2,
                true,
            );
            true
        }
        _ => false,
    }
}

/// Legendary Trench doubles every heal.
pub fn query_heal_amount(
    state: &GameState,
    _owner: PlayerId,
    _slot: SlotRef,
    amount: u16,
) -> u16 {
    if let Some((_, stad)) = state.stadium {
        if state.cards[stad as usize].def_id == CARD_LEGENDARY_TRENCH {
            return amount.saturating_mul(2);
        }
    }
    amount
}

pub fn query_max_hp(state: &GameState, owner: PlayerId, slot: SlotRef, mut hp: u16) -> u16 {
    // Luxurious Cape: +100 HP on a holder without a Rule Box.
    if !tools_blocked_by_stadium(state)
        && slot_has_tool(state, owner, slot, CARD_LUXURIOUS_CAPE)
        && get_slot(state, owner, slot)
            .top_card()
            .map(|c| !card_def(state.cards[c as usize].def_id).flags.contains(CardFlags::IS_RULE_BOX))
            .unwrap_or(false)
    {
        hp = hp.saturating_add(100);
    }
    let Some(top_id) = get_slot(state, owner, slot).top_card() else {
        return hp;
    };
    let def = card_def(state.cards[top_id as usize].def_id);

    // Stadium HP modifiers (unaffected by Jamming Tower)
    match active_stadium_def(state) {
        Some(CARD_GRAVITY_MOUNTAIN) if def.stage == Stage::Stage2 => {
            hp = hp.saturating_sub(30);
        }
        Some(CARD_LIVELY_STADIUM) if def.stage == Stage::Basic => {
            hp = hp.saturating_add(30);
        }
        _ => {}
    }

    // Tool HP modifiers (respect Jamming Tower via `slot_has_tool`)
    if is_ancient_pokemon(def) && slot_has_tool(state, owner, slot, CARD_ANCIENT_BOOSTER_ENERGY_CAPSULE)
    {
        hp = hp.saturating_add(60);
    }
    if is_cynthias_pokemon(def.id) && slot_has_tool(state, owner, slot, CARD_CYNTHIAS_POWER_WEIGHT)
    {
        hp = hp.saturating_add(70);
    }

    hp
}

pub fn query_retreat_cost(state: &GameState, player: PlayerId, mut cost: u8) -> u8 {
    for m in get_slot(state, player, SlotRef::Active).modifiers.as_slice() {
        if let ModifierKind::RetreatCostBonusNextTurn(n) = m.kind {
            cost = cost.saturating_add(n);
        }
    }
    let Some(top_id) = state.players[player as usize].active.top_card() else {
        return cost;
    };
    let def = card_def(state.cards[top_id as usize].def_id);

    // "Has no Retreat Cost" overrides
    if def.stage == Stage::Stage2
        && slot_has_tool(state, player, SlotRef::Active, CARD_BIG_AIR_BALLOON)
    {
        return 0;
    }
    if is_future_pokemon(def)
        && slot_has_tool(
            state,
            player,
            SlotRef::Active,
            CARD_FUTURE_BOOSTER_ENERGY_CAPSULE,
        )
    {
        return 0;
    }
    if active_stadium_def(state) == Some(CARD_NS_CASTLE) && is_ns_pokemon(def.id) {
        return 0;
    }

    // Retreat Cost increases (+{C})
    if active_stadium_def(state) == Some(CARD_CALAMITOUS_WASTELAND)
        && def.stage == Stage::Basic
        && def.energy_type != EnergyType::Fighting
    {
        cost = cost.saturating_add(1);
    }
    if slot_has_tool(state, player, SlotRef::Active, CARD_GRAVITY_GEMSTONE) {
        cost = cost.saturating_add(1);
    }
    if slot_has_tool(
        state,
        opponent(player),
        SlotRef::Active,
        CARD_GRAVITY_GEMSTONE,
    ) {
        cost = cost.saturating_add(1);
    }

    // Retreat Cost reductions (-{C})
    if slot_has_tool(state, player, SlotRef::Active, CARD_AIR_BALLOON) {
        cost = cost.saturating_sub(2);
    }
    if active_stadium_def(state) == Some(CARD_BEACH_COURT) && def.stage == Stage::Basic {
        cost = cost.saturating_sub(1);
    }
    if active_stadium_def(state) == Some(CARD_PARADISE_RESORT) && is_psyduck(def.id) {
        cost = cost.saturating_sub(1);
    }

    cost
}

pub fn query_outgoing_damage_bonus(
    state: &GameState,
    attacker: PlayerId,
    mut bonus: i16,
) -> i16 {
    let Some(atk_top) = state.players[attacker as usize].active.top_card() else {
        return bonus;
    };
    let atk_def = card_def(state.cards[atk_top as usize].def_id);
    let opp = opponent(attacker);
    let opp_is_ex = state.players[opp as usize]
        .active
        .top_card()
        .map(|id| {
            card_def(state.cards[id as usize].def_id)
                .flags
                .contains(CardFlags::IS_EX)
        })
        .unwrap_or(false);

    // Stadium damage bonuses
    match active_stadium_def(state) {
        Some(CARD_PRACTICE_STUDIO) if atk_def.stage == Stage::Stage1 => {
            bonus = bonus.saturating_add(10);
        }
        Some(CARD_POSTWICK) if is_hops_pokemon(atk_def.id) => {
            bonus = bonus.saturating_add(30);
        }
        _ => {}
    }

    // Tool damage bonuses (respect Jamming Tower via `slot_has_tool`)
    if slot_has_tool(state, attacker, SlotRef::Active, CARD_VITALITY_BAND) {
        bonus = bonus.saturating_add(10);
    }
    // Choice Belt (556): +30 vs Pokémon V (no Pokémon V exist in SVI+ Standard pool).
    if is_future_pokemon(atk_def)
        && slot_has_tool(
            state,
            attacker,
            SlotRef::Active,
            CARD_FUTURE_BOOSTER_ENERGY_CAPSULE,
        )
    {
        bonus = bonus.saturating_add(20);
    }
    if opp_is_ex && slot_has_tool(state, attacker, SlotRef::Active, CARD_MAXIMUM_BELT) {
        bonus = bonus.saturating_add(50);
    }
    if state.players[attacker as usize]
        .active
        .conditions
        .has(SpecialConditions::POISONED)
        && slot_has_tool(state, attacker, SlotRef::Active, CARD_BINDING_MOCHI)
    {
        bonus = bonus.saturating_add(40);
    }
    if is_hops_pokemon(atk_def.id)
        && slot_has_tool(state, attacker, SlotRef::Active, CARD_HOPS_CHOICE_BAND)
    {
        bonus = bonus.saturating_add(30);
    }
    if !atk_def.flags.contains(CardFlags::IS_RULE_BOX)
        && opp_is_ex
        && slot_has_tool(state, attacker, SlotRef::Active, CARD_BRAVE_BANGLE)
    {
        bonus = bonus.saturating_add(30);
    }

    bonus
}

// ---------------------------------------------------------------------------
// Remaining cards from `tools/gen_carddb/shards/tools_stadiums.json`
// ---------------------------------------------------------------------------
// TODO(engine):
// - Incoming attack damage reduction hook (after Weakness/Resistance):
//   Tools: Rigid Band (183), Rock Chestplate (375), Defiance Vest (932),
//     Occa Berry (1523), Payapa Berry (1524), Babiri Berry (1688),
//     Colbur Berry (1693), Passho Berry (1709), Haban Berry (1767)
//   Stadiums: Full Metal Lab (1143), Neutralization Zone (1383), Granite Cave (2091)
// - Weakness removal hook:
//   Tools: Protective Goggles (182)
// - End-of-turn Tool triggers + TM attack granting:
//   Tools: Leftovers (181), Powerglass (1386),
//     Technical Machine: Blindside (946), Devolution (947), Evolution (948),
//     Turbo Energize (949), Crisis Punch (996), Fluorite (1713)
// - On-damaged / On-KO reactive Tool triggers:
//   Tools: Exp. Share (358), Rocky Helmet (376), Vengeful Punch (770),
//     Cursed Duster (931), Luxurious Cape (936), Heavy Baton (1145),
//     Handheld Fan (1306), Lucky Helmet (1314), Survival Brace (1320),
//     Deluxe Bomb (1517), Amulet of Hope (1687), Lillie's Pearl (1919)
// - Attack cost discount delegation from `standard.rs` to `scripts`:
//   Tools: Counter Gain (1694), Hop's Choice Band (1916, {C} cost reduction)
// - Ability lock delegation from `standard.rs` to `scripts`:
//   Stadiums: Team Rocket's Watchtower (2104)
// - Special Condition immunity / Pokémon Checkup / On-attach-energy / Deck-mill protection:
//   Tools: Patrol Cap (765), Ancient Booster Energy Capsule (929, SC immunity part)
//   Stadiums: Calamitous Snowy Mountain (554), Perilous Jungle (1150), Festival Grounds (1305)
// - Additional Stadium PendingSteps / CardFilters / Supporter tracking:
//   Stadiums: Cycling Road (175, filtered hand discard), Academy at Night (1377, hand-to-top-deck),
//     Grand Tree (1519, Stage 1 -> Stage 2 deck evolution), Spikemuth Gym (2093, Marnie's filter),
//     Team Rocket's Factory (2097, track specific Supporter played this turn)
// - Special Energy hooks (`query_provided_energy`, on-attach-from-hand, on-damaged, mist/boomerang):
//   Energies: Jet Energy (570), Luminous Energy (571), Reversal Energy (572),
//     Therapeutic Energy (573), Medical Energy (952), Mist Energy (1155),
//     Neo Upper Energy (1156), Boomerang Energy (1322), Legacy Energy (1323),
//     Enriching Energy (1716), Spiky Energy (1926), Team Rocket's Energy (2106),
//     Prism Energy (2189), Ignition Energy (2274)
