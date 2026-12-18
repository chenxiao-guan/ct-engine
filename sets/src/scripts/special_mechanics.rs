//! Flagship Standard cards using the 6 zero-overhead `ct-core` hooks:
//! 1. Incoming damage reduction & post-damage reactions (Rocky Helmet, Rigid Band, Full Metal Lab, etc.)
//! 2. All 14 Standard Special Energies (Luminous, Reversal, Jet, Legacy, Neo Upper, Enriching, etc.)
//! 3. Top-N deck search (Electric Generator, Pokégear 3.0, Great Ball, Bug Catching Set, Dusk Ball)
//! 4. KO reactions & prize delta (Exp. Share, Heavy Baton, Legacy Energy, Lillie's Pearl)
//! 5. Technical Machine Tools (TM: Turbo Energize, TM: Devolution, TM: Crisis Punch, TM: Blindside)
//! 6. All 7 Fossils & Dolls (played as 60 HP Basic Pokémon onto Bench)

use ct_core::cards::{AttackCostModifier, CardDef, card_def};
use ct_core::effect::{get_slot, get_slot_mut, query_ability_locked, query_max_hp, query_retreat_cost};
use ct_core::pending::{CardFilter, OpponentHandDest, PendingStep, SearchDest, SlotFilter};
use ct_core::state::{GameState, ModifierKind, PokemonSlot};
use ct_core::types::{
    CardDefId, CardFlags, CardKind, EnergyType, MAX_BENCH, MAX_SLOTS, PlayerId, SlotRef, SpecialConditions as SC, Stage,
    opponent,
};

use crate::generated_cards::{CARD_JAMMING_TOWER, NUM_STANDARD_CARDS};
use crate::primitives;

// --- CardDefId constants (verified from tools/gen_carddb/shards/*.json) ---
// Reactive / Damage-reduction Tools & Stadium
pub const CARD_RIGID_BAND: CardDefId = 183;
pub const CARD_ROCK_CHESTPLATE: CardDefId = 375;
pub const CARD_ROCKY_HELMET: CardDefId = 376;
pub const CARD_EXP_SHARE: CardDefId = 358;
pub const CARD_VENGEFUL_PUNCH: CardDefId = 770;
pub const CARD_DEFIANCE_VEST: CardDefId = 932;
pub const CARD_FULL_METAL_LAB: CardDefId = 1143;
pub const CARD_HEAVY_BATON: CardDefId = 1145;
pub const CARD_LUCKY_HELMET: CardDefId = 1314;
pub const CARD_SURVIVAL_BRACE: CardDefId = 1320;
pub const CARD_LILLIES_PEARL: CardDefId = 1919;
pub const CARD_AMULET_OF_HOPE: CardDefId = 1687;
pub const CARD_MINUN: CardDefId = 831;
pub const CARD_PLUSLE: CardDefId = 830;
pub const CARD_MAGEARNA: CardDefId = 1878;
pub const CARD_CALAMITOUS_SNOWY_MOUNTAIN: CardDefId = 554;
pub const CARD_FARIGIRAF_EX: CardDefId = 1104;
pub const CARD_SYLVEON_PRE: CardDefId = 1736;
pub const CARD_MILOTIC_EX_SSP: CardDefId = 1567;
pub const CARD_CARRACOSTA_BLK: CardDefId = 2129;
pub const CARD_LEFTOVERS: CardDefId = 181;
pub const CARD_PERILOUS_JUNGLE: CardDefId = 1150;
pub const CARD_FROSLAKE: CardDefId = 1209;
pub const CARD_MAGMORTAR: CardDefId = 1792;
pub const CARD_AMARYS: CardDefId = 1764;
pub const CARD_LUXURIOUS_CAPE: CardDefId = 936;
pub const CARD_DELUXE_BOMB: CardDefId = 1517;
pub const CARD_SPARKLING_CRYSTAL: CardDefId = 1525;
pub const CARD_COUNTER_GAIN: CardDefId = 1694;
pub const CARD_INCINEROAR_EX_TEF: CardDefId = 1030;
pub const CARD_BLOODMOON_TWM: CardDefId = 1297;
pub const CARD_BLOODMOON_PRSV: CardDefId = 2339;
pub const CARD_AZUMARILL_SSP: CardDefId = 1599;
pub const CARD_NOIVERN_JTG: CardDefId = 1899;
pub const CARD_ESPATHRA_EX_PAF: CardDefId = 954;
pub const CARD_LEAGUE_HQ: CardDefId = 766;
pub const CARD_NIGHTTIME_MINE: CardDefId = 2710;
pub const CARD_TYRANITAR_JTG: CardDefId = 1866;
pub const CARD_MAUSHOLD_EX_PAR: CardDefId = 925;
pub const CARD_ROSELIA_TEF: CardDefId = 1004;
pub const CARD_ROSERADE_TEF: CardDefId = 1005;
pub const CARD_IRON_JUGULIS_TEF: CardDefId = 1135;
pub const CARD_ORTHWORM_EX: CardDefId = 1493;
pub const CARD_BRUXISH_SSP: CardDefId = 1574;
pub const CARD_MARACTUS_JTG: CardDefId = 1779;
pub const CARD_MARACTUS_BLK: CardDefId = 2114;
pub const CARD_TURTWIG_TEF: CardDefId = 1006;
pub const CARD_BOUFFALANT_SCR: CardDefId = 1502;
pub const CARD_CETITAN_SSP: CardDefId = 1579;
pub const CARD_BRONZONG_PRE: CardDefId = 1749;
pub const CARD_FURFROU_PRE: CardDefId = 1760;
pub const CARD_STEVENS_CARBINK_DRI: CardDefId = 2011;
pub const CARD_MUDSDALE_DRI: CardDefId = 2033;
pub const CARD_KLINKLANG_BLK: CardDefId = 2169;
pub const CARD_HYDREIGON_EX_WHT: CardDefId = 2256;
pub const CARD_MUNKIDORI_EX: CardDefId = 1360;
pub const CARD_BRIAR: CardDefId = 1515;
pub const CARD_ANTHEA_CONCORDIA: CardDefId = 2707;
pub const CARD_HUNTAIL: CardDefId = 1980;
pub const CARD_PECHARUNT_EX: CardDefId = 1362;
pub const CARD_EEVEE_SSP: CardDefId = 1668;
pub const CARD_EEVEE_PRSV: CardDefId = 2337;
pub const CARD_KARRABLAST_BLK: CardDefId = 2115;
pub const CARD_SHELMET_WHT: CardDefId = 2197;
pub const CARD_FOREST_OF_VITALITY: CardDefId = 2485;
pub const CARD_SLAKING_EX: CardDefId = 1672;
pub const CARD_GOURGEIST_PAR: CardDefId = 848;
pub const CARD_CURSED_DUSTER: CardDefId = 931;
pub const CARD_PIKACHU_EX_SSP: CardDefId = 1582;
pub const CARD_CRUSTLE_BLK: CardDefId = 2158;
pub const CARD_MIRAIDON_SSP: CardDefId = 1594;
pub const CARD_GARGANACL_EX: CardDefId = 1472;
pub const CARD_HOOTHOOT_PRE: CardDefId = 1753;
pub const CARD_RIBOMBEE_TEF: CardDefId = 1072;
pub const CARD_TOGEKISS_SSP: CardDefId = 1597;
pub const CARD_RISKY_RUINS: CardDefId = 2494;
pub const CARD_MILTANK_PRE: CardDefId = 1754;
pub const CARD_TM_CORE_MEMORY: CardDefId = 2785;
pub const CARD_TM_MEGA_RAYQUAZA_CAP: CardDefId = 3062;
pub const CARD_MEGA_ZYGARDE_EX: CardDefId = 2762;
pub const CARD_IRON_VALIANT_EX: CardDefId = 859;
pub const CARD_MAGCARGO_TEF: CardDefId = 1025;
pub const CARD_PROTECTIVE_GOGGLES: CardDefId = 182;
pub const CARD_ORANGURU_SSP: CardDefId = 1681;
pub const CARD_ZAMAZENTA_DRI: CardDefId = 2071;
pub const CARD_POLTCHAGEIST_TWM: CardDefId = 1176;
pub const CARD_MISTYS_MAGIKARP_DRI: CardDefId = 1973;
pub const CARD_ROCKETS_KOFFING_DRI: CardDefId = 2050;
pub const CARD_BATTLE_CAGE: CardDefId = 2582;
pub const CARD_LILLIES_RIBOMBEE: CardDefId = 1838;
pub const CARD_ROCKETS_AMPHAROS: CardDefId = 1999;
pub const CARD_PANGORO_DRI: CardDefId = 1870;
pub const CARD_ILLUMISE_TWM: CardDefId = 1166;
pub const CARD_TM_FLUORITE: CardDefId = 1713;
pub const CARD_PALAFIN_TWM: CardDefId = 1216;
pub const CARD_PALAFIN_EX_TWM: CardDefId = 1217;
pub const CARD_TM_EVOLUTION: CardDefId = 948;
pub const CARD_FEZANDIPITI_PRE: CardDefId = 1252;
pub const CARD_SCOVILLAIN_EX: CardDefId = 1562;
pub const CARD_MILOTIC_TWM: CardDefId = 1206;
pub const CARD_CHARMELEON_TEF: CardDefId = 955;
pub const CARD_RELICANTH_PRE: CardDefId = 1080;
pub const CARD_PATROL_CAP: CardDefId = 765;
pub const CARD_BACKTRACK_BADGE: CardDefId = 2956;
pub const CARD_GENESECT_SFA: CardDefId = 1363;
pub const CARD_ALCREMIE_SCR: CardDefId = 1448;
pub const CARD_POWERGLASS: CardDefId = 1386;
pub const CARD_HANDHELD_FAN: CardDefId = 1306;
pub const CARD_GASTRODON_SSP: CardDefId = 1632;
pub const CARD_EEVEE_EX_SVP: CardDefId = 1751;
pub const CARD_EEVEE_EX_PRE: CardDefId = 2338;

// Technical Machine Tools
pub const CARD_TM_BLINDSIDE: CardDefId = 946;
pub const CARD_TM_DEVOLUTION: CardDefId = 947;
pub const CARD_TM_TURBO_ENERGIZE: CardDefId = 949;
pub const CARD_TM_CRISIS_PUNCH: CardDefId = 996;

// Top-N Deck Search Items
pub const CARD_ELECTRIC_GENERATOR: CardDefId = 354;
pub const CARD_POKEGEAR_30: CardDefId = 370;
pub const CARD_GREAT_BALL: CardDefId = 563;
pub const CARD_BUG_CATCHING_SET: CardDefId = 1299;
pub const CARD_DUSK_BALL: CardDefId = 1700;

// Special Energies (all 14 Standard)
pub const CARD_JET_ENERGY: CardDefId = 570;
pub const CARD_LUMINOUS_ENERGY: CardDefId = 571;
pub const CARD_REVERSAL_ENERGY: CardDefId = 572;
pub const CARD_THERAPEUTIC_ENERGY: CardDefId = 573;
pub const CARD_MEDICAL_ENERGY: CardDefId = 952;
pub const CARD_MIST_ENERGY: CardDefId = 1155;
pub const CARD_NEO_UPPER_ENERGY: CardDefId = 1156;
pub const CARD_BOOMERANG_ENERGY: CardDefId = 1322;
pub const CARD_LEGACY_ENERGY: CardDefId = 1323;
pub const CARD_ENRICHING_ENERGY: CardDefId = 1716;
pub const CARD_SPIKY_ENERGY: CardDefId = 1926;
pub const CARD_TEAM_ROCKETS_ENERGY: CardDefId = 2106;
pub const CARD_PRISM_ENERGY: CardDefId = 2189;
pub const CARD_IGNITION_ENERGY: CardDefId = 2274;

// Passive Ability handled by the incoming-damage hook.
pub const CARD_SHAYMIN_FLOWER_CURTAIN: CardDefId = 1936;

// Fossils & Dolls (7 Items)
pub const FOSSIL_DOLLS: [CardDefId; 7] = [170, 171, 172, 945, 1512, 1513, 2268];

static COST_C: [EnergyType; 1] = [EnergyType::Colorless];
static COST_FFFF: [EnergyType; 4] = [
    EnergyType::Fighting,
    EnergyType::Fighting,
    EnergyType::Fighting,
    EnergyType::Fighting,
];
static COST_CCC: [EnergyType; 3] = [
    EnergyType::Colorless,
    EnergyType::Colorless,
    EnergyType::Colorless,
];

pub const fn patch(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    // Mark Top-N Search Items
    let items = [
        CARD_ELECTRIC_GENERATOR,
        CARD_POKEGEAR_30,
        CARD_GREAT_BALL,
        CARD_BUG_CATCHING_SET,
        CARD_DUSK_BALL,
    ];
    let mut i = 0;
    while i < items.len() {
        cards[items[i] as usize].script = items[i];
        i += 1;
    }

    // Mark TM Tools
    let tms = [
        CARD_TM_BLINDSIDE,
        CARD_TM_DEVOLUTION,
        CARD_TM_TURBO_ENERGIZE,
        CARD_TM_CRISIS_PUNCH,
        CARD_TM_CORE_MEMORY,
        CARD_TM_MEGA_RAYQUAZA_CAP,
        CARD_TM_FLUORITE,
        CARD_TM_EVOLUTION,
    ];
    let mut t = 0;
    while t < tms.len() {
        let id = tms[t];
        cards[id as usize].script = id;
        cards[id as usize].flags = cards[id as usize].flags.union(CardFlags::IS_TM_TOOL);
        t += 1;
    }

    // Hook-only reactive Tools & Special Energies: the engine resolves these
    // through `query_incoming_damage` / `on_after_damage` / `query_ko_prize_delta`
    // rather than `play_trainer`, but they are still behaviourally implemented.
    let hook_only: [CardDefId; 94] = [
        CARD_RIGID_BAND,
        CARD_ROCK_CHESTPLATE,
        CARD_ROCKY_HELMET,
        CARD_EXP_SHARE,
        CARD_VENGEFUL_PUNCH,
        CARD_DEFIANCE_VEST,
        CARD_FULL_METAL_LAB,
        CARD_HEAVY_BATON,
        CARD_LUCKY_HELMET,
        CARD_SURVIVAL_BRACE,
        CARD_LILLIES_PEARL,
        CARD_AMULET_OF_HOPE,
        CARD_MINUN,
        CARD_MAGEARNA,
        CARD_FARIGIRAF_EX,
        CARD_SYLVEON_PRE,
        CARD_MILOTIC_EX_SSP,
        CARD_CARRACOSTA_BLK,
        CARD_LEFTOVERS,
        CARD_DELUXE_BOMB,
        CARD_LUXURIOUS_CAPE,
        CARD_COUNTER_GAIN,
        CARD_ESPATHRA_EX_PAF,
        CARD_INCINEROAR_EX_TEF,
        CARD_BLOODMOON_TWM,
        CARD_BLOODMOON_PRSV,
        CARD_AZUMARILL_SSP,
        CARD_NOIVERN_JTG,
        CARD_TYRANITAR_JTG,
        CARD_MAUSHOLD_EX_PAR,
        CARD_ROSELIA_TEF,
        CARD_ROSERADE_TEF,
        CARD_IRON_JUGULIS_TEF,
        CARD_ORTHWORM_EX,
        CARD_BRUXISH_SSP,
        CARD_MARACTUS_JTG,
        CARD_MARACTUS_BLK,
        CARD_TURTWIG_TEF,
        CARD_BOUFFALANT_SCR,
        CARD_CETITAN_SSP,
        CARD_BRONZONG_PRE,
        CARD_FURFROU_PRE,
        CARD_STEVENS_CARBINK_DRI,
        CARD_MUDSDALE_DRI,
        CARD_KLINKLANG_BLK,
        CARD_HYDREIGON_EX_WHT,
        CARD_MUNKIDORI_EX,
        CARD_BRIAR,
        CARD_ANTHEA_CONCORDIA,
        CARD_HUNTAIL,
        CARD_EEVEE_SSP,
        CARD_EEVEE_PRSV,
        CARD_KARRABLAST_BLK,
        CARD_SHELMET_WHT,
        CARD_GOURGEIST_PAR,
        CARD_CURSED_DUSTER,
        CARD_PIKACHU_EX_SSP,
        CARD_CRUSTLE_BLK,
        CARD_GARGANACL_EX,
        CARD_HOOTHOOT_PRE,
        CARD_TOGEKISS_SSP,
        CARD_IRON_VALIANT_EX,
        CARD_MAGCARGO_TEF,
        CARD_PROTECTIVE_GOGGLES,
        CARD_POLTCHAGEIST_TWM,
        CARD_MISTYS_MAGIKARP_DRI,
        CARD_ROCKETS_KOFFING_DRI,
        CARD_GENESECT_SFA,
        CARD_GASTRODON_SSP,
        CARD_EEVEE_EX_SVP,
        CARD_EEVEE_EX_PRE,
        CARD_LILLIES_RIBOMBEE,
        CARD_ROCKETS_AMPHAROS,
        CARD_PANGORO_DRI,
        CARD_ILLUMISE_TWM,
        CARD_FEZANDIPITI_PRE,
        CARD_SCOVILLAIN_EX,
        CARD_MILOTIC_TWM,
        CARD_CHARMELEON_TEF,
        CARD_RELICANTH_PRE,
        CARD_JET_ENERGY,
        CARD_LUMINOUS_ENERGY,
        CARD_REVERSAL_ENERGY,
        CARD_THERAPEUTIC_ENERGY,
        CARD_MEDICAL_ENERGY,
        CARD_MIST_ENERGY,
        CARD_NEO_UPPER_ENERGY,
        CARD_BOOMERANG_ENERGY,
        CARD_LEGACY_ENERGY,
        CARD_ENRICHING_ENERGY,
        CARD_SPIKY_ENERGY,
        CARD_TEAM_ROCKETS_ENERGY,
        CARD_PRISM_ENERGY,
        CARD_IGNITION_ENERGY,
    ];
    let mut h = 0;
    while h < hook_only.len() {
        let id = hook_only[h];
        cards[id as usize].script = id;
        h += 1;
    }

    // Shaymin's Flower Curtain is a passive bench-protection Ability.
    cards[CARD_SHAYMIN_FLOWER_CURTAIN as usize].script = CARD_SHAYMIN_FLOWER_CURTAIN;
    cards[CARD_SHAYMIN_FLOWER_CURTAIN as usize].flags =
        cards[CARD_SHAYMIN_FLOWER_CURTAIN as usize]
            .flags
            .union(CardFlags::HAS_ABILITY)
            .union(CardFlags::HAS_ON_BENCH_ABILITY);

    // Mark ACE SPEC Special Energies & Survival Brace
    cards[CARD_SURVIVAL_BRACE as usize].flags = cards[CARD_SURVIVAL_BRACE as usize]
        .flags
        .union(CardFlags::IS_ACE_SPEC);
    cards[CARD_NEO_UPPER_ENERGY as usize].flags = cards[CARD_NEO_UPPER_ENERGY as usize]
        .flags
        .union(CardFlags::IS_ACE_SPEC);
    cards[CARD_LEGACY_ENERGY as usize].flags = cards[CARD_LEGACY_ENERGY as usize]
        .flags
        .union(CardFlags::IS_ACE_SPEC);
    cards[CARD_ENRICHING_ENERGY as usize].flags = cards[CARD_ENRICHING_ENERGY as usize]
        .flags
        .union(CardFlags::IS_ACE_SPEC);

    // Mark Fossils & Dolls (60 HP Basic Bench items)
    let mut f = 0;
    while f < FOSSIL_DOLLS.len() {
        let id = FOSSIL_DOLLS[f];
        cards[id as usize].script = id;
        cards[id as usize].hp = 60;
        cards[id as usize].prize_value = 1;
        cards[id as usize].flags = cards[id as usize].flags.union(CardFlags::IS_FOSSIL_DOLL);
        f += 1;
    }
}

#[inline]
fn tools_blocked(state: &GameState) -> bool {
    matches!(state.stadium, Some((_, s)) if state.cards[s as usize].def_id == CARD_JAMMING_TOWER)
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

pub fn can_play_item(state: &GameState, player: PlayerId, def_id: CardDefId) -> Option<bool> {
    let pl = &state.players[player as usize];
    match def_id {
        CARD_ELECTRIC_GENERATOR => Some(
            !pl.deck.is_empty()
                && (0..MAX_BENCH).any(|b| {
                    pl.bench[b]
                        .top_card()
                        .map(|c| card_def(state.cards[c as usize].def_id).energy_type == EnergyType::Lightning)
                        .unwrap_or(false)
                }),
        ),
        CARD_POKEGEAR_30 | CARD_GREAT_BALL | CARD_BUG_CATCHING_SET | CARD_DUSK_BALL => {
            Some(!pl.deck.is_empty())
        }
        id if FOSSIL_DOLLS.contains(&id) => Some(pl.first_empty_bench().is_some()),
        _ => None,
    }
}

pub fn play_item(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    match def_id {
        CARD_ELECTRIC_GENERATOR => {
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 5,
                filter: CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                remaining: 2,
                dest: SearchDest::AttachToOwnPokemon {
                    slot_filter: SlotFilter::IsType(EnergyType::Lightning),
                },
                shuffle_remainder: true,
            discard_remainder: false,
            then_filter: None,
            });
            true
        }
        CARD_POKEGEAR_30 => {
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 7,
                filter: CardFilter::Supporter,
                remaining: 1,
                dest: SearchDest::Hand,
                shuffle_remainder: true,
            discard_remainder: false,
            then_filter: None,
            });
            true
        }
        CARD_GREAT_BALL | CARD_DUSK_BALL => {
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 7,
                filter: CardFilter::AnyPokemon,
                remaining: 1,
                dest: SearchDest::Hand,
                shuffle_remainder: true,
            discard_remainder: false,
            then_filter: None,
            });
            true
        }
        CARD_BUG_CATCHING_SET => {
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 7,
                filter: CardFilter::BasicEnergyOfType(EnergyType::Grass),
                remaining: 2,
                dest: SearchDest::Hand,
                shuffle_remainder: true,
            discard_remainder: false,
            then_filter: None,
            });
            true
        }
        _ => false,
    }
}

/// Hook 1a: Incoming attack damage filter (Rigid Band, Rock Chestplate, Defiance Vest, Full Metal Lab, Survival Brace).
pub fn query_incoming_damage(
    state: &GameState,
    attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    mut damage: u16,
) -> Option<u16> {
    // Shaymin (1936) Flower Curtain: prevent all attack damage to this player's
    // Benched Pokémon that do not have a Rule Box.
    if target_slot != SlotRef::Active && target_owner != attacker {
        let target_def = get_slot(state, target_owner, target_slot)
            .top_card()
            .map(|c| card_def(state.cards[c as usize].def_id));
        if target_def
            .map(|d| !d.flags.contains(CardFlags::IS_RULE_BOX))
            .unwrap_or(false)
        {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let is_shaymin = get_slot(state, target_owner, sref)
                    .top_card()
                    .map(|c| state.cards[c as usize].def_id == CARD_SHAYMIN_FLOWER_CURTAIN)
                    .unwrap_or(false);
                if is_shaymin && !query_ability_locked(state, target_owner, sref) {
                    return None;
                }
            }
        }
    }
    let slot = get_slot(state, target_owner, target_slot);
    let top_id = slot.top_card()?;
    let def = card_def(state.cards[top_id as usize].def_id);

    // Full Metal Lab Stadium: Metal Pokémon take -30 attack damage
    if let Some((_, stad_inst)) = state.stadium {
        if state.cards[stad_inst as usize].def_id == CARD_FULL_METAL_LAB
            && def.energy_type == EnergyType::Metal
        {
            damage = damage.saturating_sub(30);
        }
    }

    // Fast-path: skip Tool checks if slot has no Tools
    if !slot.tools.is_empty() && !tools_blocked(state) {
        if def.stage == Stage::Stage1 && slot_has_tool(state, target_owner, target_slot, CARD_RIGID_BAND) {
            damage = damage.saturating_sub(30);
        }
        if def.energy_type == EnergyType::Fighting
            && slot_has_tool(state, target_owner, target_slot, CARD_ROCK_CHESTPLATE)
        {
            damage = damage.saturating_sub(30);
        }
        if slot_has_tool(state, target_owner, target_slot, CARD_DEFIANCE_VEST)
            && state.players[target_owner as usize].prizes_left()
                > state.players[opponent(target_owner) as usize].prizes_left()
        {
            damage = damage.saturating_sub(40);
        }
        // Survival Brace: if at full HP and attack would KO, leave with 10 HP remaining
        if slot.damage == 0 && slot_has_tool(state, target_owner, target_slot, CARD_SURVIVAL_BRACE) {
            let max_hp = query_max_hp(state, target_owner, target_slot);
            if damage >= max_hp && max_hp > 10 {
                damage = max_hp - 10;
            }
        }
    }

    // Passive damage reduction (self + auras), respecting Ability lock.
    let self_unlocked = !query_ability_locked(state, target_owner, target_slot);
    if self_unlocked {
        match def.id {
            CARD_TURTWIG_TEF | CARD_FURFROU_PRE => damage = damage.saturating_sub(20),
            CARD_CETITAN_SSP | CARD_MUDSDALE_DRI => damage = damage.saturating_sub(30),
            _ => {}
        }
    }
    // Bouffalant: another Bouffalant grants all your Basic {C} Pokémon -60.
    if def.stage == Stage::Basic
        && def.energy_type == EnergyType::Colorless
        && other_unlocked_def_in_play(state, target_owner, target_slot, CARD_BOUFFALANT_SCR)
    {
        damage = damage.saturating_sub(60);
    }
    // Bronzong: all your Pokémon take 10 less.
    if has_unlocked_def_in_play(state, target_owner, CARD_BRONZONG_PRE) {
        damage = damage.saturating_sub(10);
    }
    // Steven's Carbink: while on the Bench, your Steven's Pokémon take 30 less.
    if is_stevens_name_id(def.name_id)
        && bench_has_unlocked_def(state, target_owner, CARD_STEVENS_CARBINK_DRI)
    {
        damage = damage.saturating_sub(30);
    }
    // Klinklang: your Pokémon with any {M} Energy take 20 less.
    if has_unlocked_def_in_play(state, target_owner, CARD_KLINKLANG_BLK)
        && get_slot(state, target_owner, target_slot)
            .energies
            .as_slice()
            .iter()
            .any(|&e| {
                card_def(state.cards[e as usize].def_id).energy_type == EnergyType::Metal
            })
    {
        damage = damage.saturating_sub(20);
    }

    // Miraidon C.O.D.E. Protect: your Future Pokémon take no damage from ex.
    if def.flags.contains(CardFlags::IS_FUTURE) {
        let attacker_is_ex = state.players[attacker as usize]
            .active
            .top_card()
            .map(|c| {
                card_def(state.cards[c as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_EX)
            })
            .unwrap_or(false);
        let has_shield = get_slot(state, target_owner, SlotRef::Active)
            .modifiers
            .as_slice()
            .iter()
            .any(|m| m.kind == ModifierKind::PreventFutureDamageFromExNextTurn);
        if attacker_is_ex && has_shield {
            return None;
        }
    }

    // Pikachu ex / Crustle: at full HP they survive a KO with 10 HP left.
    if slot.damage == 0 && (def.id == CARD_PIKACHU_EX_SSP || def.id == CARD_CRUSTLE_BLK) {
        let max_hp = query_max_hp(state, target_owner, target_slot);
        if damage >= max_hp && max_hp > 10 {
            damage = max_hp - 10;
        }
    }

    // Bench protectors: Poltchageist / Misty's Magikarp prevent all attack
    // damage while on the Bench.
    if matches!(target_slot, SlotRef::Bench(_))
        && (def.id == CARD_POLTCHAGEIST_TWM || def.id == CARD_MISTYS_MAGIKARP_DRI)
        && !query_ability_locked(state, target_owner, target_slot)
    {
        return None;
    }

    // Damage-only prevention abilities (no effect prevention needed).
    if attacker != target_owner {
        if let Some(atk) = state.players[attacker as usize]
            .active
            .top_card()
            .map(|c| card_def(state.cards[c as usize].def_id))
        {
            let is_ex = atk.flags.contains(CardFlags::IS_EX);
            let attacker_has_special_energy = get_slot(state, attacker, SlotRef::Active)
                .energies
                .as_slice()
                .iter()
                .any(|&e| {
                    let ed = card_def(state.cards[e as usize].def_id);
                    ed.kind == CardKind::Energy && !ed.flags.contains(CardFlags::IS_BASIC_ENERGY)
                });
            let prevent = match def.id {
                CARD_FARIGIRAF_EX => atk.stage == Stage::Basic && is_ex,
                CARD_SYLVEON_PRE => is_ex,
                CARD_MILOTIC_EX_SSP => atk.flags.contains(CardFlags::IS_TERA),
                CARD_CARRACOSTA_BLK => attacker_has_special_energy,
                _ => false,
            };
            if prevent {
                return None;
            }
        }
    }

    Some(damage)
}

/// Hook 1b: Post-damage reactions (Rocky Helmet, Vengeful Punch, Lucky Helmet, Spiky Energy, Survival Brace discard).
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

    let has_tools = !get_slot(state, target_owner, target_slot).tools.is_empty() && !tools_blocked(state);
    if has_tools {
        // Deluxe Bomb: 12 counters on the Attacking Pokémon, then discard the Tool.
        if slot_has_tool(state, target_owner, target_slot, CARD_DELUXE_BOMB) {
            let atk = opponent(target_owner);
            if !get_slot(state, atk, SlotRef::Active).is_empty() {
                let s = get_slot_mut(state, atk, SlotRef::Active);
                s.damage = s.damage.saturating_add(120);
                state.pending.push(PendingStep::RunCheckState);
            }
            let idx = get_slot(state, target_owner, target_slot)
                .tools
                .as_slice()
                .iter()
                .position(|&t| state.cards[t as usize].def_id == CARD_DELUXE_BOMB);
            if let Some(i) = idx {
                let removed = get_slot_mut(state, target_owner, target_slot)
                    .tools
                    .remove_at(i)
                    .unwrap();
                state.players[target_owner as usize].discard.push(removed);
            }
        }
        if slot_has_tool(state, target_owner, target_slot, CARD_ROCKY_HELMET) {
            state.players[attacker as usize].active.damage = state.players[attacker as usize]
                .active
                .damage
                .saturating_add(20);
        }
        if slot_has_tool(state, target_owner, target_slot, CARD_LUCKY_HELMET) {
            primitives::draw_cards(state, target_owner, 2);
        }
        if slot_has_tool(state, target_owner, target_slot, CARD_VENGEFUL_PUNCH) {
            let cur_dmg = get_slot(state, target_owner, target_slot).damage;
            let max_hp = query_max_hp(state, target_owner, target_slot);
            if cur_dmg >= max_hp {
                state.players[attacker as usize].active.damage = state.players[attacker as usize]
                    .active
                    .damage
                    .saturating_add(40);
            }
        }
        // Discard Survival Brace if triggered (damage == max_hp - 10)
        if slot_has_tool(state, target_owner, target_slot, CARD_SURVIVAL_BRACE) {
            let max_hp = query_max_hp(state, target_owner, target_slot);
            if get_slot(state, target_owner, target_slot).damage + 10 == max_hp {
                let mut idx = None;
                for (i, &t) in get_slot(state, target_owner, target_slot)
                    .tools
                    .as_slice()
                    .iter()
                    .enumerate()
                {
                    if state.cards[t as usize].def_id == CARD_SURVIVAL_BRACE {
                        idx = Some(i);
                        break;
                    }
                }
                if let Some(i) = idx {
                    let removed = get_slot_mut(state, target_owner, target_slot)
                        .tools
                        .remove_at(i)
                        .unwrap();
                    state.players[target_owner as usize].discard.push(removed);
                }
            }
        }
    }

    // Spiky Energy: +20 damage to attacker for each Spiky Energy on Active
    let spiky_count = get_slot(state, target_owner, target_slot)
        .energies
        .as_slice()
        .iter()
        .filter(|&&e| state.cards[e as usize].def_id == CARD_SPIKY_ENERGY)
        .count() as u16;
    if spiky_count > 0 {
        state.players[attacker as usize].active.damage = state.players[attacker as usize]
            .active
            .damage
            .saturating_add(spiky_count * 20);
    }

    // Team Rocket's Koffing: search up to 2 "Koffing" Pokémon onto the Bench.
    if get_slot(state, target_owner, target_slot)
        .top_card()
        .map(|c| state.cards[c as usize].def_id == CARD_ROCKETS_KOFFING_DRI)
        .unwrap_or(false)
    {
        let mut placed = 0u8;
        let mut i = 0usize;
        while i < state.players[target_owner as usize].deck.len() && placed < 2 {
            let c = state.players[target_owner as usize].deck.get(i).unwrap();
            let name_id = card_def(state.cards[c as usize].def_id).name_id;
            if name_id == 128 || name_id == 1120 {
                let Some(b) = state.players[target_owner as usize].first_empty_bench() else {
                    break;
                };
                let card = state.players[target_owner as usize].deck.remove_at(i).unwrap();
                let def_id = state.cards[card as usize].def_id;
                let slot = &mut state.players[target_owner as usize].bench[b];
                slot.pokemon_stack.push(card);
                slot.played_turn = state.turn;
                on_bench_placed(state, target_owner, SlotRef::Bench(b as u8), def_id);
                placed += 1;
            } else {
                i += 1;
            }
        }
        if placed > 0 {
            state
                .rng
                .shuffle(state.players[target_owner as usize].deck.as_mut_slice());
            state.pending.push(PendingStep::RunCheckState);
        }
    }

    // Handheld Fan: move an Energy from the Attacker to the Attacker's Bench.
    if slot_has_tool(state, target_owner, target_slot, CARD_HANDHELD_FAN) {
        let energy = get_slot_mut(state, attacker, SlotRef::Active).energies.pop();
        if let Some(e) = energy {
            let bench_idx = (1..MAX_SLOTS).find(|&i| {
                !get_slot(state, attacker, SlotRef::from_index(i).unwrap()).is_empty()
            });
            if let Some(b) = bench_idx {
                get_slot_mut(state, attacker, SlotRef::Bench((b - 1) as u8))
                    .energies
                    .push(e);
            } else {
                get_slot_mut(state, attacker, SlotRef::Active).energies.push(e);
            }
        }
    }

    // Zamazenta: reflect the damage dealt to it onto the Attacker.
    let reflect = get_slot(state, target_owner, target_slot)
        .modifiers
        .as_slice()
        .iter()
        .any(|m| m.kind == ModifierKind::ReflectDamageNextTurn);
    if reflect {
        let s = get_slot_mut(state, attacker, SlotRef::Active);
        s.damage = s.damage.saturating_add(final_dmg);
        let s = get_slot_mut(state, target_owner, target_slot);
        s.modifiers
            .retain(|m| m.kind != ModifierKind::ReflectDamageNextTurn);
    }

    // Reactive Abilities: hit back at the Attacking Pokémon.
    let target_id = get_slot(state, target_owner, target_slot)
        .top_card()
        .map(|c| state.cards[c as usize].def_id);
    let mut extra = 0u16;
    match target_id {
        Some(CARD_MAUSHOLD_EX_PAR) => {
            // 3 counters per Tandemaus / Maushold / Maushold ex in play.
            const TANDEMAUS: u16 = 296;
            const MAUSHOLD: u16 = 297;
            const MAUSHOLD_EX: u16 = 630;
            let mut count = 0u16;
            for p in 0..2u8 {
                for i in 0..MAX_SLOTS {
                    if let Some(sref) = SlotRef::from_index(i) {
                        if let Some(c) = get_slot(state, p, sref).top_card() {
                            let id = card_def(state.cards[c as usize].def_id).name_id;
                            if id == TANDEMAUS || id == MAUSHOLD || id == MAUSHOLD_EX {
                                count += 1;
                            }
                        }
                    }
                }
            }
            extra = count.saturating_mul(30);
        }
        Some(CARD_ROSELIA_TEF) | Some(CARD_ROSERADE_TEF) => {
            get_slot_mut(state, attacker, SlotRef::Active)
                .conditions
                .apply(SC::POISONED);
        }
        Some(CARD_IRON_JUGULIS_TEF) => extra = 30,
        Some(CARD_BRUXISH_SSP) => extra = 30,
        Some(CARD_MARACTUS_JTG) | Some(CARD_MARACTUS_BLK) => extra = 60,
        Some(CARD_ORTHWORM_EX) => {
            let metal = get_slot(state, target_owner, target_slot)
                .energies
                .as_slice()
                .iter()
                .filter(|&&e| {
                    card_def(state.cards[e as usize].def_id).energy_type == EnergyType::Metal
                })
                .count() as u16;
            extra = metal.saturating_mul(20);
        }
        _ => {}
    }
    if extra > 0 {
        let s = get_slot_mut(state, attacker, SlotRef::Active);
        s.damage = s.damage.saturating_add(extra);
    }
}

/// Hook 2a: Special Energy provider (zero-alloc, only invoked for non-Basic Energies).
pub fn query_special_energy(
    state: &GameState,
    slot: &PokemonSlot,
    def_id: CardDefId,
    counts: &mut [u8; EnergyType::COUNT],
    any_count: &mut u8,
) {
    let top_def = slot.top_card().map(|c| card_def(state.cards[c as usize].def_id));
    match def_id {
        CARD_LUMINOUS_ENERGY => {
            let other_special = slot
                .energies
                .as_slice()
                .iter()
                .filter(|&&e| !card_def(state.cards[e as usize].def_id).flags.contains(CardFlags::IS_BASIC_ENERGY))
                .count()
                > 1;
            if other_special {
                counts[EnergyType::Colorless.idx()] = counts[EnergyType::Colorless.idx()].saturating_add(1);
            } else {
                *any_count = any_count.saturating_add(1);
            }
        }
        CARD_REVERSAL_ENERGY => {
            let owner = slot.top_card().map(|c| state.cards[c as usize].owner).unwrap_or(0);
            let eligible = top_def
                .map(|d| d.stage != Stage::Basic && !d.flags.contains(CardFlags::IS_RULE_BOX))
                .unwrap_or(false)
                && state.players[owner as usize].prizes_left()
                    > state.players[opponent(owner) as usize].prizes_left();
            if eligible {
                *any_count = any_count.saturating_add(3);
            } else {
                counts[EnergyType::Colorless.idx()] = counts[EnergyType::Colorless.idx()].saturating_add(1);
            }
        }
        CARD_LEGACY_ENERGY => {
            *any_count = any_count.saturating_add(1);
        }
        CARD_NEO_UPPER_ENERGY => {
            if top_def.map(|d| d.stage == Stage::Stage2).unwrap_or(false) {
                *any_count = any_count.saturating_add(2);
            } else {
                counts[EnergyType::Colorless.idx()] = counts[EnergyType::Colorless.idx()].saturating_add(1);
            }
        }
        CARD_PRISM_ENERGY => {
            if top_def.map(|d| d.stage == Stage::Basic).unwrap_or(false) {
                *any_count = any_count.saturating_add(1);
            } else {
                counts[EnergyType::Colorless.idx()] = counts[EnergyType::Colorless.idx()].saturating_add(1);
            }
        }
        CARD_IGNITION_ENERGY => {
            let amt = if top_def.map(|d| d.stage != Stage::Basic).unwrap_or(false) {
                3
            } else {
                1
            };
            counts[EnergyType::Colorless.idx()] = counts[EnergyType::Colorless.idx()].saturating_add(amt);
        }
        CARD_TEAM_ROCKETS_ENERGY => {
            *any_count = any_count.saturating_add(2);
        }
        // Jet, Therapeutic, Medical, Mist, Boomerang, Enriching, Spiky -> 1 Colorless
        _ => {
            counts[EnergyType::Colorless.idx()] = counts[EnergyType::Colorless.idx()].saturating_add(1);
        }
    }
}

/// Hook 2b: Special Energy on-attach triggers (Jet Energy, Medical Energy, Therapeutic Energy, Enriching Energy).
pub fn on_energy_attached(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) {
    match def_id {
        CARD_JET_ENERGY => {
            if let SlotRef::Bench(b_idx) = slot {
                let pl = &mut state.players[player as usize];
                let mut old_active = pl.active;
                old_active.clear_on_leave_active_or_evolve();
                let new_active = pl.bench[b_idx as usize];
                pl.active = new_active;
                pl.bench[b_idx as usize] = old_active;
                state.players[player as usize].active.moved_to_active_turn = state.turn;
                state.pending.push(PendingStep::RunCheckState);
            }
        }
        CARD_MEDICAL_ENERGY => {
            let s = get_slot_mut(state, player, slot);
            s.damage = s.damage.saturating_sub(30);
        }
        CARD_THERAPEUTIC_ENERGY => {
            let s = get_slot_mut(state, player, slot);
            s.conditions.remove(SC::ASLEEP | SC::CONFUSED | SC::PARALYZED);
        }
        CARD_ENRICHING_ENERGY => {
            primitives::draw_cards(state, player, 4);
        }
        _ => {}
    }

    // --- Reactions that fire for any Energy attached from hand ---
    let mut damage_added = false;
    // Calamitous Snowy Mountain: 2 counters on a Basic non-{W} Pokémon.
    if let Some((_, stad)) = state.stadium {
        if state.cards[stad as usize].def_id == CARD_CALAMITOUS_SNOWY_MOUNTAIN {
            let def = get_slot(state, player, slot)
                .top_card()
                .map(|c| card_def(state.cards[c as usize].def_id));
            if let Some(def) = def {
                if def.stage == Stage::Basic && def.energy_type != EnergyType::Water {
                    let s = get_slot_mut(state, player, slot);
                    s.damage = s.damage.saturating_add(20);
                    damage_added = true;
                }
            }
        }
    }

    // Magearna: while Active, heal 90 from the Pokémon that just got the Energy.
    if let Some(act) = state.players[player as usize].active.top_card() {
        if state.cards[act as usize].def_id == CARD_MAGEARNA {
            ct_core::effect::heal_slot(state, player, slot, 90);
        }
    }

    // Minun (owned by the opponent): 2 counters when the opponent attaches.
    let minun_owner = opponent(player);
    if has_def_in_play(state, minun_owner, CARD_MINUN)
        && has_def_in_play(state, minun_owner, CARD_PLUSLE)
    {
        let s = get_slot_mut(state, player, slot);
        s.damage = s.damage.saturating_add(20);
        damage_added = true;
    }

    // Damage counters added from an attach must run SBA before the next action;
    // otherwise the Pokémon can sit at damage >= HP as a "zombie".
    if damage_added {
        state.pending.push(PendingStep::RunCheckState);
    }
}

/// `true` if `name_id` belongs to a "Steven's ..." Pokémon.
fn is_stevens_name_id(name_id: u16) -> bool {
    matches!(name_id, 1089 | 1090 | 1092 | 1135 | 1136 | 1137 | 1138)
}

/// `true` if `player` has an unlocked `def` on the Bench.
fn bench_has_unlocked_def(state: &GameState, player: PlayerId, def: CardDefId) -> bool {
    (0..MAX_BENCH).any(|b| {
        let sref = SlotRef::Bench(b as u8);
        get_slot(state, player, sref)
            .top_card()
            .map(|c| {
                state.cards[c as usize].def_id == def
                    && !query_ability_locked(state, player, sref)
            })
            .unwrap_or(false)
    })
}

/// `true` if a slot other than `exclude` has an unlocked `def`.
fn other_unlocked_def_in_play(
    state: &GameState,
    player: PlayerId,
    exclude: SlotRef,
    def: CardDefId,
) -> bool {
    (0..MAX_SLOTS).any(|i| {
        let Some(sref) = SlotRef::from_index(i) else {
            return false;
        };
        if sref == exclude {
            return false;
        }
        get_slot(state, player, sref)
            .top_card()
            .map(|c| {
                state.cards[c as usize].def_id == def
                    && !query_ability_locked(state, player, sref)
            })
            .unwrap_or(false)
    })
}

/// `true` if `player` has any Tera Pokémon in play.
fn has_tera_in_play_anywhere(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_SLOTS).any(|i| {
        SlotRef::from_index(i)
            .and_then(|sref| get_slot(state, player, sref).top_card())
            .map(|c| {
                card_def(state.cards[c as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_TERA)
            })
            .unwrap_or(false)
    })
}

/// `true` if `player` has an unlocked Pokémon with definition `def` in play.
fn has_unlocked_def_in_play(state: &GameState, player: PlayerId, def: CardDefId) -> bool {
    (0..MAX_SLOTS).any(|i| {
        let Some(sref) = SlotRef::from_index(i) else {
            return false;
        };
        get_slot(state, player, sref)
            .top_card()
            .map(|c| {
                state.cards[c as usize].def_id == def
                    && !query_ability_locked(state, player, sref)
            })
            .unwrap_or(false)
    })
}

/// `true` if `player` has a Pokémon with definition `def` anywhere in play.
fn has_def_in_play(state: &GameState, player: PlayerId, def: CardDefId) -> bool {
    (0..MAX_SLOTS).any(|i| {
        SlotRef::from_index(i)
            .and_then(|sref| get_slot(state, player, sref).top_card())
            .map(|c| state.cards[c as usize].def_id == def)
            .unwrap_or(false)
    })
}

/// Hook 4a: KO prize delta (Legacy Energy -1, Lillie's Pearl -1).
pub fn query_ko_prize_delta(state: &GameState, ko_owner: PlayerId, ko_slot: SlotRef) -> i8 {
    let mut delta = 0i8;
    let slot = get_slot(state, ko_owner, ko_slot);
    if slot
        .energies
        .as_slice()
        .iter()
        .any(|&e| state.cards[e as usize].def_id == CARD_LEGACY_ENERGY)
    {
        delta -= 1;
    }
    if slot_has_tool(state, ko_owner, ko_slot, CARD_LILLIES_PEARL) {
        delta -= 1;
    }
    // Ribombee's Plentiful Pollen: +2 Prizes if the marked Pokémon is KO'd.
    for m in get_slot(state, ko_owner, ko_slot).modifiers.as_slice() {
        if let ModifierKind::PrizeBonusNextTurn(n) = m.kind {
            delta += n as i8;
        }
    }

    // Luxurious Cape: a no-Rule-Box holder is KO'd -> opponent takes 1 more Prize.
    if slot_has_tool(state, ko_owner, ko_slot, CARD_LUXURIOUS_CAPE) {
        if let Some(top) = slot.top_card() {
            if !card_def(state.cards[top as usize].def_id)
                .flags
                .contains(CardFlags::IS_RULE_BOX)
            {
                delta += 1;
            }
        }
    }

    // Legendary Summit: a {C} Pokémon KO'd by an attack costs its owner 1 fewer Prize.
    if let Some((_, stad_inst)) = state.stadium {
        if state.cards[stad_inst as usize].def_id
            == crate::scripts::mega_trainers::CARD_LEGENDARY_SUMMIT
        {
            if let Some(top) = slot.top_card() {
                if card_def(state.cards[top as usize].def_id).energy_type == EnergyType::Colorless {
                    delta -= 1;
                }
            }
        }
    }
    // Context-aware prize deltas from the resolving attack.
    if let Some(att) = state.last_attacker {
        let ko_def = slot
            .top_card()
            .map(|c| card_def(state.cards[c as usize].def_id));
        let attacker_ok = att == opponent(ko_owner);
        // Hydreigon ex: opponent's Basic KO'd by this Pokémon's attack.
        let hydreigon_active = get_slot(state, att, SlotRef::Active)
            .top_card()
            .map(|c| state.cards[c as usize].def_id == CARD_HYDREIGON_EX_WHT)
            .unwrap_or(false);
        if attacker_ok
            && hydreigon_active
            && ko_def.map(|d| d.stage == Stage::Basic).unwrap_or(false)
        {
            delta += 1;
        }
        // Briar: Tera attacker, +1 Prize.
        if attacker_ok
            && state.players[att as usize]
                .playing_trainer
                .map(|c| state.cards[c as usize].def_id == CARD_BRIAR)
                .unwrap_or(false)
            && get_slot(state, att, SlotRef::Active)
                .top_card()
                .map(|c| {
                    card_def(state.cards[c as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_TERA)
                })
                .unwrap_or(false)
        {
            delta += 1;
        }
        // Anthea & Concordia: an N's Pokémon attacker, +3 Prizes.
        if attacker_ok
            && state.players[att as usize]
                .playing_trainer
                .map(|c| state.cards[c as usize].def_id == CARD_ANTHEA_CONCORDIA)
                .unwrap_or(false)
            && get_slot(state, att, SlotRef::Active)
                .top_card()
                .map(|c| is_ns_name_id(card_def(state.cards[c as usize].def_id).name_id))
                .unwrap_or(false)
        {
            delta += 3;
        }
        // Munkidori ex: KO'd by an attack while Pecharunt ex is in play, -1 Prize.
        if attacker_ok
            && ko_def.map(|d| d.id == CARD_MUNKIDORI_EX).unwrap_or(false)
            && has_unlocked_def_in_play(state, ko_owner, CARD_PECHARUNT_EX)
        {
            delta -= 1;
        }
    }

    delta
}

/// `true` if `name_id` belongs to an "N's ..." Pokémon.
fn is_ns_name_id(name_id: u16) -> bool {
    matches!(
        name_id,
        972 | 973 | 988 | 996 | 1008 | 1009 | 1010 | 1012 | 1013 | 1014 | 1024 | 1263 | 1264
            | 1265 | 1293
    )
}

/// Discard up to `n` random cards from `owner`'s hand.
fn discard_random_hand(state: &mut GameState, owner: PlayerId, n: u8) {
    for _ in 0..n {
        let len = state.players[owner as usize].hand.len();
        if len == 0 {
            break;
        }
        let i = state.rng.gen_range(len);
        let c = state.players[owner as usize].hand.remove_at(i).unwrap();
        state.players[owner as usize].discard.push(c);
    }
}

/// Hook 4b: Before-KO energy transfer (Exp. Share, Heavy Baton).
pub fn on_before_ko(state: &mut GameState, ko_owner: PlayerId, ko_slot: SlotRef) {
    // Huntail: Basic {W} Energy on the KO'd {W} Pokémon goes to hand instead of
    // the discard pile.
    if has_unlocked_def_in_play(state, ko_owner, CARD_HUNTAIL) {
        let is_water = get_slot(state, ko_owner, ko_slot)
            .top_card()
            .map(|c| card_def(state.cards[c as usize].def_id).energy_type == EnergyType::Water)
            .unwrap_or(false);
        if is_water {
            let mut i = 0usize;
            while i < get_slot(state, ko_owner, ko_slot).energies.len() {
                let id = get_slot(state, ko_owner, ko_slot)
                    .energies
                    .get(i)
                    .unwrap();
                let def = card_def(state.cards[id as usize].def_id);
                if def.flags.contains(CardFlags::IS_BASIC_ENERGY)
                    && def.energy_type == EnergyType::Water
                {
                    let removed = get_slot_mut(state, ko_owner, ko_slot)
                        .energies
                        .remove_at(i)
                        .unwrap();
                    state.players[ko_owner as usize].hand.push(removed);
                } else {
                    i += 1;
                }
            }
        }
    }

    // Togekiss: when the opponent's Active is KO'd, flip a coin for +1 Prize.
    for p in 0..2u8 {
        if p != ko_owner
            && ko_owner == opponent(p)
            && ko_slot == SlotRef::Active
            && has_unlocked_def_in_play(state, p, CARD_TOGEKISS_SSP)
        {
            if state.rng.flip_coin() {
                state.pending_prize_bonus = state.pending_prize_bonus.saturating_add(1);
            }
            break;
        }
    }

    // Gourgeist: when KO'd, discard 2 random cards from the opponent's hand.
    if get_slot(state, ko_owner, ko_slot)
        .top_card()
        .map(|c| state.cards[c as usize].def_id == CARD_GOURGEIST_PAR)
        .unwrap_or(false)
    {
        discard_random_hand(state, opponent(ko_owner), 2);
    }
    // Cursed Duster: when the holder is KO'd, discard 1 random card.
    if !tools_blocked(state) && slot_has_tool(state, ko_owner, ko_slot, CARD_CURSED_DUSTER) {
        discard_random_hand(state, opponent(ko_owner), 1);
    }

    // Amulet of Hope: when the holder is KO'd, search the deck for up to 3 cards.
    // It is not restricted to the Active Spot.
    if !tools_blocked(state) && slot_has_tool(state, ko_owner, ko_slot, CARD_AMULET_OF_HOPE) {
        primitives::search_deck_to_hand(state, ko_owner, CardFilter::Any, 3, true);
    }

    if ko_slot != SlotRef::Active || tools_blocked(state) {
        return;
    }

    // Exp. Share: move 1 Basic Energy from Active to each Benched Pokémon with Exp. Share
    for b in 0..MAX_BENCH {
        if !state.players[ko_owner as usize].bench[b].is_empty()
            && slot_has_tool(state, ko_owner, SlotRef::Bench(b as u8), CARD_EXP_SHARE)
        {
            let e_idx = state.players[ko_owner as usize]
                .active
                .energies
                .as_slice()
                .iter()
                .position(|&e| {
                    card_def(state.cards[e as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_BASIC_ENERGY)
                });
            if let Some(i) = e_idx {
                let card = state.players[ko_owner as usize]
                    .active
                    .energies
                    .remove_at(i)
                    .unwrap();
                state.players[ko_owner as usize].bench[b].energies.push(card);
            }
        }
    }

    // Heavy Baton: if Active has retreat cost >= 4 and Heavy Baton, move up to 3 Basic Energies to Benched Pokémon
    if slot_has_tool(state, ko_owner, SlotRef::Active, CARD_HEAVY_BATON)
        && query_retreat_cost(state, ko_owner) >= 4
    {
        let mut moved = 0;
        for b in 0..MAX_BENCH {
            if state.players[ko_owner as usize].bench[b].is_empty() {
                continue;
            }
            while moved < 3 {
                let e_idx = state.players[ko_owner as usize]
                    .active
                    .energies
                    .as_slice()
                    .iter()
                    .position(|&e| {
                        card_def(state.cards[e as usize].def_id)
                            .flags
                            .contains(CardFlags::IS_BASIC_ENERGY)
                    });
                let Some(i) = e_idx else { break };
                let card = state.players[ko_owner as usize]
                    .active
                    .energies
                    .remove_at(i)
                    .unwrap();
                state.players[ko_owner as usize].bench[b].energies.push(card);
                moved += 1;
            }
            if moved >= 3 {
                break;
            }
        }
    }
}

/// Hook 5a: Query TM Tool attack cost on Active (slot 3 attack).
pub fn query_tm_attack_cost(state: &GameState, player: PlayerId) -> Option<&'static [EnergyType]> {
    if tools_blocked(state) {
        return None;
    }
    for &t in state.players[player as usize].active.tools.as_slice() {
        match state.cards[t as usize].def_id {
            CARD_TM_TURBO_ENERGIZE
            | CARD_TM_DEVOLUTION
            | CARD_TM_MEGA_RAYQUAZA_CAP
            | CARD_TM_FLUORITE
            | CARD_TM_EVOLUTION => return Some(&COST_C),
            CARD_TM_CRISIS_PUNCH | CARD_TM_BLINDSIDE => return Some(&COST_CCC),
            CARD_TM_CORE_MEMORY => {
                // Only a Mega Zygarde ex may use Geobuster.
                if state.players[player as usize]
                    .active
                    .top_card()
                    .map(|c| state.cards[c as usize].def_id == CARD_MEGA_ZYGARDE_EX)
                    .unwrap_or(false)
                {
                    return Some(&COST_FFFF);
                }
            }
            _ => {}
        }
    }
    None
}

/// Hook 5b: Execute TM Tool attack on Active (slot 3 attack).
pub fn execute_tm_attack(state: &mut GameState, attacker: PlayerId) {
    if tools_blocked(state) {
        return;
    }
    let tm_def = state.players[attacker as usize]
        .active
        .tools
        .as_slice()
        .iter()
        .map(|&t| state.cards[t as usize].def_id)
        .find(|&id| {
            matches!(
                id,
                CARD_TM_TURBO_ENERGIZE
                    | CARD_TM_DEVOLUTION
                    | CARD_TM_CRISIS_PUNCH
                    | CARD_TM_BLINDSIDE
                    | CARD_TM_CORE_MEMORY
                    | CARD_TM_MEGA_RAYQUAZA_CAP
                    | CARD_TM_FLUORITE
                    | CARD_TM_EVOLUTION
            )
        });
    let Some(tm_id) = tm_def else { return };
    let defender = opponent(attacker);

    match tm_id {
        CARD_TM_EVOLUTION => {
            state.pending.push(PendingStep::EvolveFromDeckChoose {
                player: attacker,
                remaining: 2,
                include_active: false,
            });
        }
        CARD_TM_FLUORITE => {
            let n = state.players[attacker as usize].active.energies.len();
            for _ in 0..n {
                let e = state.players[attacker as usize].active.energies.pop().unwrap();
                state.players[attacker as usize].discard.push(e);
            }
            for i in 0..MAX_SLOTS {
                let Some(sref) = SlotRef::from_index(i) else {
                    continue;
                };
                let is_tera = get_slot(state, attacker, sref)
                    .top_card()
                    .map(|c| {
                        card_def(state.cards[c as usize].def_id)
                            .flags
                            .contains(CardFlags::IS_TERA)
                    })
                    .unwrap_or(false);
                if is_tera {
                    let dmg = get_slot(state, attacker, sref).damage;
                    if dmg > 0 {
                        ct_core::effect::heal_slot(state, attacker, sref, dmg);
                    }
                }
            }
        }
        CARD_TM_CORE_MEMORY => {
            state.deal_active_damage(attacker, 350);
            let n = state.players[attacker as usize].active.energies.len();
            for _ in 0..n {
                let e = state.players[attacker as usize].active.energies.pop().unwrap();
                state.players[attacker as usize].discard.push(e);
            }
        }
        CARD_TM_MEGA_RAYQUAZA_CAP => {
            // Attach a Basic Energy to each of your Pokémon with this Tool.
            for i in 0..MAX_SLOTS {
                let Some(sref) = SlotRef::from_index(i) else {
                    continue;
                };
                let has_cap = get_slot(state, attacker, sref)
                    .tools
                    .as_slice()
                    .iter()
                    .any(|&t| state.cards[t as usize].def_id == CARD_TM_MEGA_RAYQUAZA_CAP);
                if !has_cap {
                    continue;
                }
                let pos = state.players[attacker as usize]
                    .deck
                    .as_slice()
                    .iter()
                    .position(|&c| {
                        card_def(state.cards[c as usize].def_id)
                            .flags
                            .contains(CardFlags::IS_BASIC_ENERGY)
                    });
                if let Some(p) = pos {
                    let energy = state.players[attacker as usize].deck.remove_at(p).unwrap();
                    get_slot_mut(state, attacker, sref).energies.push(energy);
                }
            }
            state
                .rng
                .shuffle(state.players[attacker as usize].deck.as_mut_slice());
        }
        CARD_TM_TURBO_ENERGIZE => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].bench_count() > 0
            {
                primitives::search_deck_and_attach(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    SlotFilter::BenchOnly,
                    2,
                    true,
                );
            }
        }
        CARD_TM_DEVOLUTION => {
            // Devolve each of opponent's evolved Pokémon by returning top evolution card to opponent's hand
            for s_idx in 0..ct_core::types::MAX_SLOTS {
                let sref = SlotRef::from_index(s_idx).unwrap();
                let slot = get_slot_mut(state, defender, sref);
                if slot.pokemon_stack.len() > 1 {
                    if let Some(top_evo) = slot.pokemon_stack.pop() {
                        slot.clear_on_leave_active_or_evolve();
                        state.players[defender as usize].hand.push(top_evo);
                    }
                }
            }
        }
        CARD_TM_CRISIS_PUNCH => {
            if state.players[defender as usize].prizes_left() == 1 {
                state.deal_active_damage(attacker, 280);
            }
        }
        CARD_TM_BLINDSIDE => {
            primitives::snipe_any_target(state, attacker, 100);
        }
        _ => {}
    }
}


/// "At the end of your turn" triggers. State mutations only (no PendingSteps),
/// because the engine calls this while entering the BetweenTurns phase.
pub fn on_end_turn(state: &mut GameState, player: PlayerId) {
    // Leftovers: heal 20 from the Active Pokémon it is attached to.
    if !tools_blocked(state)
        && slot_has_tool(state, player, SlotRef::Active, CARD_LEFTOVERS)
        && !get_slot(state, player, SlotRef::Active).is_empty()
    {
        ct_core::effect::heal_slot(state, player, SlotRef::Active, 20);
    }

    // Powerglass: attach a Basic Energy from the discard pile to the holder.
    for i in 0..MAX_SLOTS {
        let Some(sref) = SlotRef::from_index(i) else {
            continue;
        };
        if !slot_has_tool(state, player, sref, CARD_POWERGLASS) {
            continue;
        }
        if let Some(pos) = state.players[player as usize]
            .discard
            .as_slice()
            .iter()
            .position(|&c| {
                card_def(state.cards[c as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
            })
        {
            let energy = state.players[player as usize].discard.remove_at(pos).unwrap();
            get_slot_mut(state, player, sref).energies.push(energy);
        }
    }

    // Amarys: at the end of this turn, if the hand has 5+ cards, discard it.
    let amarys_played = state.players[player as usize]
        .playing_trainer
        .map(|c| state.cards[c as usize].def_id == CARD_AMARYS)
        .unwrap_or(false);
    if amarys_played && state.players[player as usize].hand.len() >= 5 {
        let n = state.players[player as usize].hand.len();
        for _ in 0..n {
            let c = state.players[player as usize].hand.pop().unwrap();
            state.players[player as usize].discard.push(c);
        }
    }
}

/// "During Pokémon Checkup" triggers, applied after poison/burn damage and
/// before the SBA check.
pub fn on_checkup(state: &mut GameState) {
    let perilous = matches!(
        state.stadium,
        Some((_, s)) if state.cards[s as usize].def_id == CARD_PERILOUS_JUNGLE
    );

    for p in 0..2u8 {
        for i in 0..MAX_SLOTS {
            let Some(sref) = SlotRef::from_index(i) else {
                continue;
            };
            let Some(top) = get_slot(state, p, sref).top_card() else {
                continue;
            };
            let def = card_def(state.cards[top as usize].def_id);
            let mut extra = 0u16;

            // Perilous Jungle: Poisoned non-{D} Pokémon take 2 more counters.
            if perilous
                && get_slot(state, p, sref).conditions.has(SC::POISONED)
                && def.energy_type != EnergyType::Darkness
            {
                extra = extra.saturating_add(20);
            }

            // Froslass: 1 counter on each Pokémon with an Ability, except Froslass.
            if def.flags.contains(CardFlags::HAS_ABILITY)
                && def.id != CARD_FROSLAKE
                && (has_unlocked_def_in_play(state, 0, CARD_FROSLAKE)
                    || has_unlocked_def_in_play(state, 1, CARD_FROSLAKE))
            {
                extra = extra.saturating_add(10);
            }

            // Magmortar: 3 more counters on that player's opponent's Burned Pokémon.
            let owner = opponent(p);
            if sref == SlotRef::Active
                && get_slot(state, p, sref).conditions.has(SC::BURNED)
                && has_unlocked_def_in_play(state, owner, CARD_MAGMORTAR)
            {
                extra = extra.saturating_add(30);
            }

            if extra > 0 {
                let s = get_slot_mut(state, p, sref);
                s.damage = s.damage.saturating_add(extra);
            }
        }
    }
}


/// Special-condition immunity (Garganacl: all; Hoothoot: Asleep).
pub fn query_condition_immune(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
    cond: u8,
) -> bool {
    let Some(top) = get_slot(state, owner, slot).top_card() else {
        return false;
    };
    if query_ability_locked(state, owner, slot) {
        return false;
    }
    let id = state.cards[top as usize].def_id;
    (id == CARD_GARGANACL_EX) || (id == CARD_HOOTHOOT_PRE && cond == SC::ASLEEP)
}

/// Per-attack legality: player-wide locks, energy thresholds and Slaking's
/// "opponent must have a Pokémon ex" restriction.
pub fn query_can_use_attack(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
    _attack_idx: usize,
) -> bool {
    for m in state.players[player as usize].modifiers.as_slice() {
        match m.kind {
            ModifierKind::CannotAttackNextTurn => return false,
            ModifierKind::CannotAttackWithEnergyAtMostNextTurn(n) => {
                if get_slot(state, player, slot).energies.len() <= n as usize {
                    return false;
                }
            }
            _ => {}
        }
    }
    if def_id == CARD_ILLUMISE_TWM
        && _attack_idx == 0
        && (state.turn != 2 || state.active_player != player)
    {
        return false;
    }
    for m in get_slot(state, player, slot).modifiers.as_slice() {
        if let ModifierKind::AttackLockedNextTurn { attack_idx } = m.kind {
            if attack_idx as usize == _attack_idx {
                return false;
            }
        }
    }
    if def_id == CARD_MILTANK_PRE && _attack_idx == 1 {
        let s = get_slot(state, player, slot);
        if !(s.last_attack == 0 && s.last_attack_turn < state.turn) {
            return false;
        }
    }
    if def_id == CARD_SLAKING_EX {
        let opp = opponent(player);
        let has_ex = (0..MAX_SLOTS).any(|i| {
            SlotRef::from_index(i)
                .and_then(|sref| get_slot(state, opp, sref).top_card())
                .map(|c| {
                    card_def(state.cards[c as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_EX)
                })
                .unwrap_or(false)
        });
        if !has_ex {
            return false;
        }
    }
    true
}

/// Genesect: while it has a Pokémon Tool attached, the opponent cannot play
/// ACE SPEC cards.
pub fn query_cannot_play_ace_spec(state: &GameState, player: PlayerId) -> bool {
    let opp = opponent(player);
    for i in 0..MAX_SLOTS {
        let Some(sref) = SlotRef::from_index(i) else {
            continue;
        };
        let slot = get_slot(state, opp, sref);
        if slot.is_empty() || slot.tools.is_empty() {
            continue;
        }
        let id = slot.top_card().map(|c| state.cards[c as usize].def_id).unwrap_or(0);
        if id == CARD_GENESECT_SFA && !query_ability_locked(state, opp, sref) {
            return true;
        }
    }
    false
}

/// Prevent damage counters from being placed on a slot (Bench protectors and
/// Battle Cage).
pub fn query_prevent_counter_placement(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
) -> bool {
    if !matches!(slot, SlotRef::Bench(_)) {
        return false;
    }
    if matches!(
        state.stadium,
        Some((_, st)) if state.cards[st as usize].def_id == CARD_BATTLE_CAGE
    ) {
        return true;
    }
    let Some(top) = get_slot(state, owner, slot).top_card() else {
        return false;
    };
    let id = state.cards[top as usize].def_id;
    if (id == CARD_POLTCHAGEIST_TWM || id == CARD_MISTYS_MAGIKARP_DRI)
        && !query_ability_locked(state, owner, slot)
    {
        return true;
    }
    false
}

/// Effective Weakness: Protective Goggles nullify it on Basics; Oranguru
/// rewrites it to Colorless for a turn.
pub fn query_weakness(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
    default: Option<EnergyType>,
) -> Option<EnergyType> {
    if !tools_blocked(state) && slot_has_tool(state, owner, slot, CARD_PROTECTIVE_GOGGLES) {
        if get_slot(state, owner, slot)
            .top_card()
            .map(|c| card_def(state.cards[c as usize].def_id).stage == Stage::Basic)
            .unwrap_or(false)
        {
            return None;
        }
    }
    for m in get_slot(state, owner, slot).modifiers.as_slice() {
        if m.kind == ModifierKind::WeaknessToColorlessNextTurn {
            return Some(EnergyType::Colorless);
        }
    }
    default
}

/// Charmeleon: attack effects are prevented while it is the Defending Pokémon.
pub fn query_prevent_attack_effects(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
) -> bool {
    get_slot(state, owner, slot)
        .top_card()
        .map(|c| state.cards[c as usize].def_id == CARD_CHARMELEON_TEF)
        .unwrap_or(false)
        && !query_ability_locked(state, owner, slot)
}

/// Relicanth: each of your evolved Pokémon may use its previous evolutions' attacks.
pub fn query_use_previous_attacks(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
) -> bool {
    get_slot(state, owner, slot).pokemon_stack.len() > 1
        && has_unlocked_def_in_play(state, owner, CARD_RELICANTH_PRE)
}

/// Patrol Cap: while the holder is Active, the owner's deck cannot be discarded
/// by the opponent's effects.
pub fn query_prevent_deck_discard(state: &GameState, owner: PlayerId) -> bool {
    !tools_blocked(state)
        && !get_slot(state, owner, SlotRef::Active).is_empty()
        && slot_has_tool(state, owner, SlotRef::Active, CARD_PATROL_CAP)
}

/// Scovillain ex is both Grass and Fire.
pub fn query_attack_extra_type(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
) -> Option<EnergyType> {
    let top = get_slot(state, owner, slot).top_card()?;
    if state.cards[top as usize].def_id == CARD_SCOVILLAIN_EX {
        Some(EnergyType::Fire)
    } else {
        None
    }
}

/// Milotic: the opponent's Pokémon in play cannot be returned to hand.
pub fn query_cannot_return_pokemon_to_hand(
    state: &GameState,
    owner: PlayerId,
    _slot: SlotRef,
) -> bool {
    has_unlocked_def_in_play(state, opponent(owner), CARD_MILOTIC_TWM)
}

/// Fezandipiti: while it has Darkness Energy, a coin flip can prevent attack damage.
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
    let slot = get_slot(state, target_owner, target_slot);
    let Some(top) = slot.top_card() else {
        return damage;
    };
    if state.cards[top as usize].def_id != CARD_FEZANDIPITI_PRE {
        return damage;
    }
    let has_dark = slot
        .energies
        .as_slice()
        .iter()
        .any(|&c| card_def(state.cards[c as usize].def_id).energy_type == EnergyType::Darkness);
    if has_dark && state.rng.flip_coin() {
        return 0;
    }
    damage
}

/// Extra evolution permissions: first turn / turn played / Stadium auras.
pub fn query_can_evolve(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    evo_def_id: CardDefId,
) -> bool {
    let Some(top) = get_slot(state, player, slot).top_card() else {
        return false;
    };
    let top_def = card_def(state.cards[top as usize].def_id);
    let evo_def = card_def(evo_def_id);
    // Eevee ex may evolve into any Pokémon ex that evolves from Eevee.
    if top_def.name_id == 956
        && evo_def.evolves_from == Some(152)
        && evo_def.flags.contains(CardFlags::IS_RULE_BOX)
    {
        return true;
    }
    if evo_def.evolves_from != Some(top_def.name_id) {
        return false;
    }
    let s = get_slot(state, player, slot);

    // Boosting Evolution (Eevee SSP/PR-SV): Active can evolve on the first turn
    // or the turn it was played.
    if slot == SlotRef::Active
        && (top_def.id == CARD_EEVEE_SSP || top_def.id == CARD_EEVEE_PRSV)
        && (state.turn == 1 || s.played_turn == state.turn)
    {
        return true;
    }

    // Karrablast / Shelmet: evolve on the first turn / turn played while the
    // counterpart is in play.
    if top_def.id == CARD_KARRABLAST_BLK && has_unlocked_def_in_play(state, player, CARD_SHELMET_WHT)
    {
        return true;
    }
    if top_def.id == CARD_SHELMET_WHT && has_unlocked_def_in_play(state, player, CARD_KARRABLAST_BLK)
    {
        return true;
    }

    // Forest of Vitality: {G} Pokémon may evolve into {G} Pokémon on the turn
    // they were played, except during that player's first turn.
    let first_turn_of_player = (player == state.first_player && state.turn == 1)
        || (player != state.first_player && state.turn == 2);
    if matches!(
        state.stadium,
        Some((_, st)) if state.cards[st as usize].def_id == CARD_FOREST_OF_VITALITY
    ) && !first_turn_of_player
        && s.played_turn == state.turn
        && top_def.energy_type == EnergyType::Grass
        && evo_def.energy_type == EnergyType::Grass
    {
        return true;
    }
    false
}

/// Tyranitar: while it is in the opponent's Active Spot, Item cards are locked.
pub fn query_cannot_play_items(state: &GameState, player: PlayerId) -> bool {
    let opp = opponent(player);
    get_slot(state, opp, SlotRef::Active)
        .top_card()
        .map(|c| {
            state.cards[c as usize].def_id == CARD_TYRANITAR_JTG
                && !query_ability_locked(state, opp, SlotRef::Active)
        })
        .unwrap_or(false)
}

/// Attack-cost adjustments for the printed cost of a specific attack.
pub fn query_attack_cost(
    state: &GameState,
    player: PlayerId,
    def_id: CardDefId,
    _attack_idx: usize,
) -> AttackCostModifier {
    const COST_PSYCHIC: [EnergyType; 1] = [EnergyType::Psychic];
    const COST_FREE: [EnergyType; 0] = [];

    let opp = opponent(player);
    let active_def = get_slot(state, player, SlotRef::Active)
        .top_card()
        .map(|c| card_def(state.cards[c as usize].def_id));

    // Sparkling Crystal: 1 any-type discount for a Tera Active.
    if let Some(def) = active_def {
        if def.flags.contains(CardFlags::IS_TERA)
            && slot_has_tool(state, player, SlotRef::Active, CARD_SPARKLING_CRYSTAL)
        {
            return AttackCostModifier::DiscountAny(1);
        }
        // Azumarill: Double-Edge costs {P} while a Tera Pokémon is in play.
        if def_id == CARD_AZUMARILL_SSP && has_tera_in_play_anywhere(state, player) {
            return AttackCostModifier::Override(&COST_PSYCHIC);
        }
        // Noivern: free Frightening Howl when both hands have the same size.
        if def_id == CARD_NOIVERN_JTG
            && state.players[player as usize].hand.len() == state.players[opp as usize].hand.len()
        {
            return AttackCostModifier::Override(&COST_FREE);
        }
    }

    let mut discount = 0u8;
    let mut surcharge = 0u8;

    // Incineroar ex: 1 Colorless less per opponent's Benched Pokémon.
    if def_id == CARD_INCINEROAR_EX_TEF {
        discount = discount.saturating_add(state.players[opp as usize].bench_count() as u8);
    }

    // Bloodmoon Ursaluna ex: 1 Colorless less per Prize the opponent has taken.
    if def_id == CARD_BLOODMOON_TWM || def_id == CARD_BLOODMOON_PRSV {
        let taken = 6u32.saturating_sub(state.players[opp as usize].prizes_left() as u32);
        discount = discount.saturating_add(taken as u8);
    }

    // Counter Gain: 1 Colorless less while behind on Prizes.
    if slot_has_tool(state, player, SlotRef::Active, CARD_COUNTER_GAIN)
        && state.players[player as usize].prizes_left()
            > state.players[opp as usize].prizes_left()
    {
        discount = discount.saturating_add(1);
    }

    // Stadiums: League HQ taxes Basics, Nighttime Mine taxes Tera.
    if let Some((_, stad)) = state.stadium {
        let sid = state.cards[stad as usize].def_id;
        if sid == CARD_LEAGUE_HQ
            && active_def
                .map(|d| d.stage == Stage::Basic)
                .unwrap_or(false)
        {
            surcharge = surcharge.saturating_add(1);
        }
        if sid == CARD_NIGHTTIME_MINE
            && active_def
                .map(|d| d.flags.contains(CardFlags::IS_TERA))
                .unwrap_or(false)
        {
            surcharge = surcharge.saturating_add(1);
        }
    }

    // Espathra ex: opponent's Active attacks cost 1 more.
    let espathra_active = get_slot(state, opp, SlotRef::Active)
        .top_card()
        .map(|c| {
            state.cards[c as usize].def_id == CARD_ESPATHRA_EX_PAF
                && !query_ability_locked(state, opp, SlotRef::Active)
        })
        .unwrap_or(false);
    if espathra_active {
        surcharge = surcharge.saturating_add(1);
    }

    // Rillaboom-style next-turn surcharge sits on the attacker's slot.
    for m in get_slot(state, player, SlotRef::Active).modifiers.as_slice() {
        if let ModifierKind::AttackCostSurchargeNextTurn(n) = m.kind {
            surcharge = surcharge.saturating_add(n);
        }
    }

    if surcharge > discount {
        AttackCostModifier::SurchargeColorless(surcharge - discount)
    } else if discount > surcharge {
        AttackCostModifier::DiscountColorless(discount - surcharge)
    } else {
        AttackCostModifier::None
    }
}


/// Global bench-placement trigger: Risky Ruins puts 2 counters on Basic
/// non-{D} Pokémon placed on either player's Bench.
pub fn on_bench_placed(state: &mut GameState, player: PlayerId, slot: SlotRef, def_id: CardDefId) {
    let active = matches!(
        state.stadium,
        Some((_, st)) if state.cards[st as usize].def_id == CARD_RISKY_RUINS
    );
    if !active {
        return;
    }
    let def = card_def(def_id);
    if def.stage != Stage::Basic || def.energy_type == EnergyType::Darkness {
        return;
    }
    let s = get_slot_mut(state, player, slot);
    s.damage = s.damage.saturating_add(20);
    state.pending.push(PendingStep::RunCheckState);
}


/// Active <-> Bench switch reactions (Iron Valiant ex, Magcargo).
pub fn on_switch(state: &mut GameState, player: PlayerId, from: SlotRef, to: SlotRef) {
    if to == SlotRef::Active {
        state.players[player as usize].active.moved_to_active_turn = state.turn;
    }
    // Iron Valiant ex: moving to the Active Spot puts 2 counters on the opponent.
    if to == SlotRef::Active {
        let moved_in = get_slot(state, player, SlotRef::Active)
            .top_card()
            .map(|c| {
                state.cards[c as usize].def_id == CARD_IRON_VALIANT_EX
                    && !query_ability_locked(state, player, SlotRef::Active)
            })
            .unwrap_or(false);
        if moved_in {
            let opp = opponent(player);
            get_slot_mut(state, opp, SlotRef::Active).damage = get_slot(state, opp, SlotRef::Active)
                .damage
                .saturating_add(20);
        }
    }
    // Palafin: after moving Active -> Bench, swap in a Palafin ex from the deck.
    if from == SlotRef::Active {
        let is_palafin = get_slot(state, player, to)
            .top_card()
            .map(|c| state.cards[c as usize].def_id == CARD_PALAFIN_TWM)
            .unwrap_or(false);
        if is_palafin {
            if let Some(pos) = state.players[player as usize]
                .deck
                .as_slice()
                .iter()
                .position(|&c| state.cards[c as usize].def_id == CARD_PALAFIN_EX_TWM)
            {
                let ex = state.players[player as usize].deck.remove_at(pos).unwrap();
                let old = get_slot_mut(state, player, to).pokemon_stack.pop();
                get_slot_mut(state, player, to).pokemon_stack.push(ex);
                if let Some(old) = old {
                    state.players[player as usize].deck.push(old);
                }
                state
                    .rng
                    .shuffle(state.players[player as usize].deck.as_mut_slice());
            }
        }
    }

    // Magcargo: the opponent's new Active is Burned when their old Active leaves.
    if from == SlotRef::Active {
        for p in 0..2u8 {
            if p != player && has_unlocked_def_in_play(state, p, CARD_MAGCARGO_TEF) {
                get_slot_mut(state, player, SlotRef::Active)
                    .conditions
                    .apply(SC::BURNED);
            }
        }
    }
}


/// Evolution reactions that watch both players (Lillie's Ribombee, Ampharos).
pub fn on_evolve_global(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let mut handled = false;
    // Team Rocket's Ampharos: 4 counters on the opponent's newly evolved Pokémon.
    for p in 0..2u8 {
        if p != player && has_unlocked_def_in_play(state, p, CARD_ROCKETS_AMPHAROS) {
            get_slot_mut(state, player, slot).damage = get_slot(state, player, slot)
                .damage
                .saturating_add(40);
            state.pending.push(PendingStep::RunCheckState);
            handled = true;
        }
    }
    // Lillie's Ribombee: put any number of Basic Pokémon from the opponent's
    // hand onto their Bench.
    if def_id == CARD_LILLIES_RIBOMBEE {
        state.pending.push(PendingStep::ChooseOpponentHandCard {
            player,
            filter: CardFilter::BasicPokemon,
            remaining: 5,
            dest: OpponentHandDest::Bench,
            allow_done: true,
        });
        handled = true;
    }
    handled
}
