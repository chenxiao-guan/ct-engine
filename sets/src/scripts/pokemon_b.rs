//! Standard Pokémon scripts shard B (`tools/gen_carddb/shards/pokemon_b.json`).
//!
//! Zero heap allocations, zero string lookups, 100% `CardDefId`-indexed.
//! Skips IDs already scripted in `sets/src/standard.rs`:
//! 856, 877, 1119, 1181, 1233, 1251, 1285, 1286, 1342, 1343, 1361.

use ct_core::cards::{CardDef, card_def};
use ct_core::effect::{
    apply_weakness_resistance, first_occupied_bench, get_slot, get_slot_mut,
    has_outgoing_attack_bonus, matches_card_filter, matches_slot_filter,
    query_max_hp as core_query_max_hp, resolve_put_damage_hooks,
};
use ct_core::pending::{CardFilter, PendingStep, SlotFilter};
use ct_core::state::{Expiry, GameState, ModifierKind, PokemonSlot, TimedModifier};
use ct_core::types::{
    CardDefId, CardFlags, CardKind, EnergyType, MAX_BENCH, MAX_SLOTS, PRIZE_COUNT, PlayerId,
    SlotRef, SpecialConditions, Stage, opponent,
};

use crate::generated_cards::NUM_STANDARD_CARDS;
use crate::primitives;

// Player-wide once-per-turn flags in `PlayerState.once_per_turn_flags` (bits 8..15 free for shard B)
const FLAG_SUBJUGATING_CHAINS: u16 = 1 << 8;
const FLAG_FAN_CALL: u16 = 1 << 9;

// Referenced Trainer / Pokémon CardDefIds for exact condition checks
const CARD_TULIP: CardDefId = 951;
const CARD_ANCIENT_BOOSTER_CAPSULE: CardDefId = 929;
const CARD_FUTURE_BOOSTER_CAPSULE: CardDefId = 934;
const CARD_KOFU: CardDefId = 1521;

const CARD_IRON_CROWN_EX: CardDefId = 1077;
const CARD_PECHARUNT_EX: CardDefId = 1362;
const CARD_SKELEDIRGE_EX: CardDefId = 907;
const CARD_OKIDOGI: CardDefId = 1267;
const CARD_GALVANTULA: CardDefId = 1325;
const CARD_CARRACOSTA: CardDefId = 1422;
const CARD_VICTINI_SSP: CardDefId = 1546;
const CARD_MORPEKO_PAR: CardDefId = 891;
const CARD_ARCHALUDON: CardDefId = 1490;
const CARD_DIPPLIN_TWM: CardDefId = 1174;
const CARD_GOLDEEN_TWM: CardDefId = 1200;
const CARD_SWIRLIX_TWM: CardDefId = 1245;

// ============================================================================
// Patch table
// ============================================================================

const SCRIPTED_POKEMON: &[CardDefId] = &[
    825, 826, 827, 828, 829, 833, 836, 837, 838, 840, 842, 844, 845, 846, 850, 851, 852, 854, 855,
    857, 860, 861, 862, 863, 867, 868, 869, 870, 874, 875, 878, 879, 881, 882, 883, 885, 887, 888,
    891, 893, 894, 895, 896, 898, 899, 903, 904, 905, 906, 907, 908, 909, 910, 911, 912, 914, 916,
    918, 920, 921, 922, 926, 927, 928, 959, 961, 964, 965, 967, 968, 971, 974, 976, 979, 981, 986,
    987, 988, 989, 990, 1001, 1008, 1009, 1012, 1014, 1015, 1017, 1018, 1020, 1021, 1022, 1024,
    1026, 1027, 1031, 1033, 1034, 1039, 1042, 1043, 1045, 1046, 1047, 1048, 1050, 1052, 1055, 1056,
    1057, 1058, 1064, 1065, 1068, 1069, 1070, 1073, 1074, 1076, 1077, 1083, 1084, 1086, 1088, 1091,
    1092, 1093, 1094, 1095, 1096, 1097, 1098, 1100, 1102, 1105, 1107, 1108, 1110, 1111, 1114, 1115,
    1117, 1118, 1122, 1123, 1124, 1125, 1126, 1128, 1131, 1132, 1133, 1134, 1158, 1161, 1163, 1165,
    1167, 1169, 1171, 1175, 1177, 1178, 1179, 1180, 1183, 1185, 1189, 1192, 1193, 1194, 1195, 1196,
    1199, 1200, 1201, 1202, 1204, 1207, 1211, 1212, 1214, 1218, 1219, 1220, 1221, 1222, 1224, 1225,
    1228, 1232, 1236, 1237, 1238, 1239, 1240, 1241, 1242, 1243, 1244, 1245, 1246, 1247, 1248, 1249, 1250,
    1254, 1255, 1256, 1257, 1258, 1260, 1261, 1262, 1263, 1265, 1266, 1267, 1268, 1270, 1272, 1273,
    1275, 1278, 1279, 1280, 1281, 1282, 1283, 1287, 1288, 1289, 1290, 1292, 1294, 1296, 1324, 1325,
    1327, 1328, 1331, 1332, 1334, 1335, 1337, 1338, 1339, 1341, 1344, 1345, 1347, 1348, 1349, 1350,
    1352, 1353, 1355, 1357, 1358, 1359, 1362, 1365, 1368, 1369, 1370, 1374, 1376, 1389, 1392, 1393,
    1394, 1397, 1399, 1400, 1409, 1410, 1413, 1416, 1420, 1422, 1426, 1428, 1429, 1433, 1434, 1435,
    1436, 1437, 1438, 1440, 1441, 1445, 1446, 1449, 1450, 1454, 1456, 1458, 1459, 1463, 1466, 1467,
    1469, 1471, 1473, 1475, 1476, 1479, 1481, 1484, 1486, 1487, 1490, 1494, 1495, 1496, 1500, 1501,
    1504, 1506, 1507, 1508, 1511, 1528, 1529, 1530, 1534, 1535, 1536, 1539, 1540, 1543, 1544, 1545,
    1546, 1550, 1551, 1553, 1556, 1559, 1560, 1561, 1563, 1564, 1565, 1572, 1573, 1577, 1580, 1581,
    1584, 1585, 1586, 1589, 1590, 1592, 1593,
];

const ACTIVE_ABILITY_POKEMON: &[CardDefId] = &[
    826, 842, 874, 878, 893, 907, 909, 910, 914, 1110, 1125, 1171, 1189, 1194, 1228, 1236, 1244,
    1287, 1362, 1392, 1400, 1501, 1534, 1577, 1584,
];

const ON_EVOLVE_ABILITY_POKEMON: &[CardDefId] = &[851, 1294, 1450];
const ON_BENCH_ABILITY_POKEMON: &[CardDefId] = &[1021, 1348, 1529, 1581];

const FUTURE_POKEMON: &[CardDefId] = &[
    826, 859, 928, 988, 1021, 1058, 1076, 1077, 1095, 1114, 1117, 1135, 1580, 1594,
];

const ANCIENT_POKEMON: &[CardDefId] = &[
    878, 893, 894, 981, 1034, 1046, 1073, 1074, 1092, 1093, 1094, 1105, 1115, 1332, 1349, 1454,
    1473, 1494, 1563,
];

pub const fn patch(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    let mut i = 0;
    while i < SCRIPTED_POKEMON.len() {
        let id = SCRIPTED_POKEMON[i];
        cards[id as usize].script = id;
        i += 1;
    }
    let mut a = 0;
    while a < ACTIVE_ABILITY_POKEMON.len() {
        let id = ACTIVE_ABILITY_POKEMON[a];
        cards[id as usize].flags = cards[id as usize]
            .flags
            .union(CardFlags::HAS_ACTIVE_ABILITY);
        a += 1;
    }
    let mut e = 0;
    while e < ON_EVOLVE_ABILITY_POKEMON.len() {
        let id = ON_EVOLVE_ABILITY_POKEMON[e];
        cards[id as usize].flags = cards[id as usize]
            .flags
            .union(CardFlags::HAS_ON_EVOLVE_ABILITY);
        e += 1;
    }
    let mut b = 0;
    while b < ON_BENCH_ABILITY_POKEMON.len() {
        let id = ON_BENCH_ABILITY_POKEMON[b];
        cards[id as usize].flags = cards[id as usize]
            .flags
            .union(CardFlags::HAS_ON_BENCH_ABILITY);
        b += 1;
    }
    let mut f = 0;
    while f < FUTURE_POKEMON.len() {
        let id = FUTURE_POKEMON[f];
        cards[id as usize].flags = cards[id as usize].flags.union(CardFlags::IS_FUTURE);
        f += 1;
    }
    let mut n = 0;
    while n < ANCIENT_POKEMON.len() {
        let id = ANCIENT_POKEMON[n];
        cards[id as usize].flags = cards[id as usize].flags.union(CardFlags::IS_ANCIENT);
        n += 1;
    }
}

// ============================================================================
// Zero-allocation helpers
// ============================================================================

#[inline]
fn count_energy_of_type(state: &GameState, slot: &PokemonSlot, et: EnergyType) -> u16 {
    let mut c = 0u16;
    for &e in slot.energies.as_slice() {
        if card_def(state.cards[e as usize].def_id).energy_type == et {
            c += 1;
        }
    }
    c
}

#[inline]
fn count_all_own_energy_of_type(state: &GameState, player: PlayerId, et: EnergyType) -> u16 {
    let mut c = count_energy_of_type(state, &state.players[player as usize].active, et);
    for b in 0..MAX_BENCH {
        let sl = &state.players[player as usize].bench[b];
        if !sl.is_empty() {
            c += count_energy_of_type(state, sl, et);
        }
    }
    c
}

#[inline]
fn count_all_opp_energy(state: &GameState, opp: PlayerId) -> u16 {
    let mut c = state.players[opp as usize].active.energies.len() as u16;
    for b in 0..MAX_BENCH {
        let sl = &state.players[opp as usize].bench[b];
        if !sl.is_empty() {
            c += sl.energies.len() as u16;
        }
    }
    c
}

#[inline]
fn count_all_opp_energy_of_type(state: &GameState, opp: PlayerId, et: EnergyType) -> u16 {
    let mut c = count_energy_of_type(state, &state.players[opp as usize].active, et);
    for b in 0..MAX_BENCH {
        let sl = &state.players[opp as usize].bench[b];
        if !sl.is_empty() {
            c += count_energy_of_type(state, sl, et);
        }
    }
    c
}

#[inline]
fn count_special_energy(state: &GameState, slot: &PokemonSlot) -> u16 {
    let mut c = 0u16;
    for &e in slot.energies.as_slice() {
        if !card_def(state.cards[e as usize].def_id)
            .flags
            .contains(CardFlags::IS_BASIC_ENERGY)
        {
            c += 1;
        }
    }
    c
}

#[inline]
fn count_all_opp_special_energy(state: &GameState, opp: PlayerId) -> u16 {
    let mut c = count_special_energy(state, &state.players[opp as usize].active);
    for b in 0..MAX_BENCH {
        let sl = &state.players[opp as usize].bench[b];
        if !sl.is_empty() {
            c += count_special_energy(state, sl);
        }
    }
    c
}

#[inline]
fn count_pokemon_of_type(state: &GameState, player: PlayerId, et: EnergyType) -> u16 {
    let mut c = 0u16;
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let sl = get_slot(state, player, sref);
        if let Some(top) = sl.top_card() {
            if card_def(state.cards[top as usize].def_id).energy_type == et {
                c += 1;
            }
        }
    }
    c
}

#[inline]
fn count_pokemon_in_play(state: &GameState, player: PlayerId) -> u16 {
    let pl = &state.players[player as usize];
    let act = if pl.active.is_empty() { 0 } else { 1 };
    act + (pl.bench_count() as u16)
}

#[inline]
fn count_def_in_play(state: &GameState, player: PlayerId, target_def: CardDefId) -> u16 {
    let mut c = 0u16;
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if let Some(top) = get_slot(state, player, sref).top_card() {
            if state.cards[top as usize].def_id == target_def {
                c += 1;
            }
        }
    }
    c
}

#[inline]
fn count_name_in_play(state: &GameState, player: PlayerId, name_id: u16) -> u16 {
    let mut c = 0u16;
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if let Some(top) = get_slot(state, player, sref).top_card() {
            if card_def(state.cards[top as usize].def_id).name_id == name_id {
                c += 1;
            }
        }
    }
    c
}

#[inline]
fn slot_has_tool(state: &GameState, owner: PlayerId, slot: SlotRef, tool_def: CardDefId) -> bool {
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
fn player_has_hand_match(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    state.players[player as usize]
        .hand
        .as_slice()
        .iter()
        .any(|&c| matches_card_filter(state.cards[c as usize].def_id, filter))
}

#[inline]
fn player_has_slot_match(state: &GameState, player: PlayerId, filter: SlotFilter) -> bool {
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if matches_slot_filter(state, player, sref, filter) {
            return true;
        }
    }
    false
}

#[inline]
fn discard_has_def(state: &GameState, player: PlayerId, target_def: CardDefId) -> bool {
    state.players[player as usize]
        .discard
        .as_slice()
        .iter()
        .any(|&c| state.cards[c as usize].def_id == target_def)
}

#[inline]
fn discard_all_energy_from_slot(state: &mut GameState, owner: PlayerId, slot: SlotRef) -> u16 {
    let mut count = 0u16;
    while let Some(e) = get_slot_mut(state, owner, slot).energies.pop() {
        state.players[owner as usize].discard.push(e);
        count += 1;
    }
    count
}

#[inline]
fn discard_n_energy_from_slot(
    state: &mut GameState,
    owner: PlayerId,
    slot: SlotRef,
    n: u16,
) -> u16 {
    let mut count = 0u16;
    while count < n {
        if let Some(e) = get_slot_mut(state, owner, slot).energies.pop() {
            state.players[owner as usize].discard.push(e);
            count += 1;
        } else {
            break;
        }
    }
    count
}

#[inline]
fn discard_n_energy_of_type_from_slot(
    state: &mut GameState,
    owner: PlayerId,
    slot: SlotRef,
    et: EnergyType,
    n: u16,
) -> u16 {
    let mut count = 0u16;
    while count < n {
        let mut found = None;
        for (i, &e) in get_slot(state, owner, slot)
            .energies
            .as_slice()
            .iter()
            .enumerate()
        {
            if card_def(state.cards[e as usize].def_id).energy_type == et {
                found = Some(i);
                break;
            }
        }
        if let Some(idx) = found {
            let e = get_slot_mut(state, owner, slot)
                .energies
                .remove_at(idx)
                .unwrap();
            state.players[owner as usize].discard.push(e);
            count += 1;
        } else {
            break;
        }
    }
    count
}

#[inline]
fn discard_all_tools_from_slot(state: &mut GameState, owner: PlayerId, slot: SlotRef) -> u16 {
    let mut count = 0u16;
    while let Some(t) = get_slot_mut(state, owner, slot).tools.pop() {
        state.players[owner as usize].discard.push(t);
        count += 1;
    }
    count
}

#[inline]
fn discard_stadium_in_play(state: &mut GameState) -> bool {
    if let Some((owner, stad_inst)) = state.stadium.take() {
        state.players[owner as usize].discard.push(stad_inst);
        true
    } else {
        false
    }
}

#[inline]
fn heal_slot(state: &mut GameState, owner: PlayerId, slot: SlotRef, amt: u16) -> u16 {
    ct_core::effect::heal_slot(state, owner, slot, amt)
}

#[inline]
fn heal_all_pokemon(state: &mut GameState, owner: PlayerId, amt: u16) {
    for s in 0..MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let sl = get_slot_mut(state, owner, sref);
        if !sl.is_empty() {
            sl.damage = sl.damage.saturating_sub(amt);
        }
    }
}

#[inline]
fn deal_direct_active_damage(
    state: &mut GameState,
    attacker: PlayerId,
    base_damage: u16,
    apply_wr: bool,
    apply_hooks: bool,
) {
    let defender = opponent(attacker);
    let bonus = has_outgoing_attack_bonus(state, attacker);
    let raw_dmg = if base_damage > 0 {
        ((base_damage as i32) + (bonus as i32)).max(0) as u16
    } else {
        0
    };
    let wr_dmg = if apply_wr {
        apply_weakness_resistance(state, attacker, defender, raw_dmg)
    } else {
        raw_dmg
    };
    if wr_dmg == 0 {
        return;
    }
    if apply_hooks {
        if let Some(final_dmg) =
            resolve_put_damage_hooks(state, attacker, defender, SlotRef::Active, wr_dmg, true)
        {
            state.players[defender as usize].active.damage = state.players[defender as usize]
                .active
                .damage
                .saturating_add(final_dmg);
        }
    } else {
        state.players[defender as usize].active.damage = state.players[defender as usize]
            .active
            .damage
            .saturating_add(wr_dmg);
    }
}

#[inline]
fn snipe_slot_put_damage(
    state: &mut GameState,
    attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    dmg: u16,
) {
    if dmg == 0 || get_slot(state, target_owner, target_slot).is_empty() {
        return;
    }
    if let Some(final_dmg) =
        resolve_put_damage_hooks(state, attacker, target_owner, target_slot, dmg, true)
    {
        let sl = get_slot_mut(state, target_owner, target_slot);
        sl.damage = sl.damage.saturating_add(final_dmg);
    }
}

#[inline]
fn bench_has_damage(state: &GameState, owner: PlayerId) -> bool {
    for b in 0..MAX_BENCH {
        let sl = &state.players[owner as usize].bench[b];
        if !sl.is_empty() && sl.damage > 0 {
            return true;
        }
    }
    false
}

#[inline]
fn all_bench_have_damage(state: &GameState, owner: PlayerId) -> bool {
    let mut count = 0u8;
    for b in 0..MAX_BENCH {
        let sl = &state.players[owner as usize].bench[b];
        if !sl.is_empty() {
            count += 1;
            if sl.damage == 0 {
                return false;
            }
        }
    }
    count > 0
}

#[inline]
fn attach_first_basic_energy_from_hand(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    target: SlotRef,
) -> bool {
    let mut found = None;
    for (i, &c) in state.players[player as usize]
        .hand
        .as_slice()
        .iter()
        .enumerate()
    {
        if matches_card_filter(state.cards[c as usize].def_id, filter) {
            found = Some(i);
            break;
        }
    }
    if let Some(idx) = found {
        let c = state.players[player as usize].hand.remove_at(idx).unwrap();
        get_slot_mut(state, player, target).energies.push(c);
        true
    } else {
        false
    }
}

#[inline]
fn attach_first_basic_energy_from_discard(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    target: SlotRef,
) -> bool {
    let mut found = None;
    for (i, &c) in state.players[player as usize]
        .discard
        .as_slice()
        .iter()
        .enumerate()
    {
        if matches_card_filter(state.cards[c as usize].def_id, filter) {
            found = Some(i);
            break;
        }
    }
    if let Some(idx) = found {
        let c = state.players[player as usize]
            .discard
            .remove_at(idx)
            .unwrap();
        get_slot_mut(state, player, target).energies.push(c);
        true
    } else {
        false
    }
}

#[inline]
fn return_slot_to_deck_and_promote_if_active(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
) {
    let mut s = *get_slot(state, player, slot);
    get_slot_mut(state, player, slot).reset_empty();
    let deck = &mut state.players[player as usize].deck;
    while let Some(c) = s.tools.pop() {
        deck.push(c);
    }
    while let Some(c) = s.energies.pop() {
        deck.push(c);
    }
    while let Some(c) = s.pokemon_stack.pop() {
        deck.push(c);
    }
    state.pending.push(PendingStep::ShuffleDeck { player });
    if slot == SlotRef::Active && state.players[player as usize].bench_count() > 0 {
        state.pending.push(PendingStep::PromoteActive { player });
    }
}

// ============================================================================
// Abilities: Active, OnEvolve, OnBench
// ============================================================================

pub fn can_use_ability(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let pl = &state.players[player as usize];
    let opp = &state.players[opponent(player) as usize];
    let p_slot = get_slot(state, player, slot);

    match def_id {
        826 => {
            // Iron Bundle — Hyper Blower: on Bench, opp has Bench
            matches!(slot, SlotRef::Bench(_)) && opp.bench_count() > 0
        }
        842 => {
            // Xatu — Clairvoyant Sense: once/turn, Basic {P} in hand, has Bench
            p_slot.ability_used_turn != state.turn
                && pl.bench_count() > 0
                && player_has_hand_match(state, player, CardFilter::BasicEnergyOfType(EnergyType::Psychic))
        }
        874 => {
            // Garganacl — Energizing Rock Salt: once/turn, Basic {F} in discard
            p_slot.ability_used_turn != state.turn
                && player_has_discard_match(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                )
        }
        878 => {
            // Sandy Shocks ex — Magnetic Absorption: once/turn, opp prizes <= 4, Basic {F} in discard
            p_slot.ability_used_turn != state.turn
                && opp.prizes_left() <= 4
                && player_has_discard_match(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                )
        }
        893 => {
            // Brute Bonnet — Toxic Powder: once/turn, has Ancient Booster Energy Capsule attached
            p_slot.ability_used_turn != state.turn
                && slot_has_tool(state, player, slot, CARD_ANCIENT_BOOSTER_CAPSULE)
        }
        CARD_SKELEDIRGE_EX => {
            // Skeledirge ex — Incendiary Song: once/turn, discard Basic {R} from hand
            p_slot.ability_used_turn != state.turn
                && player_has_hand_match(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Fire),
                )
        }
        909 => {
            // Gholdengo ex — Coin Bonus: once/turn, deck non-empty
            p_slot.ability_used_turn != state.turn && !pl.deck.is_empty()
        }
        910 => {
            // Altaria ex — Humming Heal: once/turn, any own Pokémon has damage
            p_slot.ability_used_turn != state.turn
                && player_has_slot_match(state, player, SlotFilter::HasDamage)
        }
        914 => {
            // Porygon-Z — Buggy Turbo: once/turn
            p_slot.ability_used_turn != state.turn
        }
        1110 => {
            // Metang — Metal Maker: once/turn, deck non-empty
            p_slot.ability_used_turn != state.turn && !pl.deck.is_empty()
        }
        1125 => {
            // Dudunsparce — Run Away Draw: deck non-empty, and if Active must have bench
            !pl.deck.is_empty() && (slot != SlotRef::Active || pl.bench_count() > 0)
        }
        1171 => {
            // Thwackey — Boom Boom Groove: once/turn, Active has Festival Lead, deck non-empty
            let active_is_festival = pl
                .active
                .top_card()
                .map(|id| {
                    matches!(
                        state.cards[id as usize].def_id,
                        CARD_DIPPLIN_TWM | CARD_GOLDEEN_TWM | CARD_SWIRLIX_TWM
                    )
                })
                .unwrap_or(false);
            p_slot.ability_used_turn != state.turn && active_is_festival && !pl.deck.is_empty()
        }
        1189 => {
            // Infernape — Pyro Dance: once/turn, Basic {R} or {F} in hand
            p_slot.ability_used_turn != state.turn
                && (player_has_hand_match(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Fire),
                ) || player_has_hand_match(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                ))
        }
        1194 => {
            // Chandelure — Alluring Light: once/turn, either deck non-empty
            p_slot.ability_used_turn != state.turn && (!pl.deck.is_empty() || !opp.deck.is_empty())
        }
        1228 => {
            // Morpeko — Snack Seek: once/turn, deck non-empty
            p_slot.ability_used_turn != state.turn && !pl.deck.is_empty()
        }
        1236 => {
            // Abra — Teleporter: in Active, has bench
            slot == SlotRef::Active && pl.bench_count() > 0
        }
        1244 => {
            // Florges — Captivating Invitation: once/turn, opp has bench
            p_slot.ability_used_turn != state.turn && opp.bench_count() > 0
        }
        1287 => {
            // Tatsugiri — Attract Customers: once/turn, in Active, deck non-empty
            slot == SlotRef::Active && p_slot.ability_used_turn != state.turn && !pl.deck.is_empty()
        }
        CARD_PECHARUNT_EX => {
            // Pecharunt ex — Subjugating Chains: once/turn across all Pecharunt ex, benched {D} != Pecharunt ex
            if (pl.once_per_turn_flags & FLAG_SUBJUGATING_CHAINS) != 0 {
                return false;
            }
            (0..MAX_BENCH).any(|b| {
                if let Some(top) = pl.bench[b].top_card() {
                    let d = card_def(state.cards[top as usize].def_id);
                    d.energy_type == EnergyType::Darkness && d.id != CARD_PECHARUNT_EX
                } else {
                    false
                }
            })
        }
        1392 => {
            // Cradily — Selective Slime: once/turn
            p_slot.ability_used_turn != state.turn
        }
        1400 => {
            // Hydrapple ex — Ripening Charge: once/turn, Basic {G} in hand
            p_slot.ability_used_turn != state.turn
                && player_has_hand_match(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Grass),
                )
        }
        1501 => {
            // Fan Rotom — Fan Call: first turn only, once/turn, deck non-empty
            state.turn <= 2
                && (pl.once_per_turn_flags & FLAG_FAN_CALL) == 0
                && !pl.deck.is_empty()
        }
        1534 => {
            // Shiinotic — Calming Light: once/turn, in Active
            slot == SlotRef::Active && p_slot.ability_used_turn != state.turn
        }
        1577 => {
            // Quaquaval — Up-Tempo: once/turn, hand non-empty, deck non-empty
            p_slot.ability_used_turn != state.turn && !pl.hand.is_empty() && !pl.deck.is_empty()
        }
        1584 => {
            // Magneton — Overvolt Discharge: Basic Energy in discard, {L} Pokémon in play, safe if Active
            (slot != SlotRef::Active || pl.bench_count() > 0)
                && player_has_discard_match(state, player, CardFilter::BasicEnergy)
                && player_has_slot_match(state, player, SlotFilter::IsType(EnergyType::Lightning))
        }
        _ => false,
    }
}

pub fn use_ability(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let cur_turn = state.turn;
    let opp = opponent(player);

    match def_id {
        826 => {
            // Iron Bundle — Hyper Blower
            state.discard_pokemon_slot(player, slot);
            if state.players[opp as usize].bench_count() > 0 {
                state.pending.push(PendingStep::GustSwitch {
                    chooser: opp,
                    target_player: opp,
                });
            }
            true
        }
        842 => {
            // Xatu — Clairvoyant Sense
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            if let Some(b_idx) = first_occupied_bench(state, player) {
                if attach_first_basic_energy_from_hand(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Psychic),
                    SlotRef::Bench(b_idx),
                ) {
                    primitives::draw_cards(state, player, 2);
                }
            }
            true
        }
        874 => {
            // Garganacl — Energizing Rock Salt
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::accelerate_energy_from_discard(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                SlotFilter::Any,
                1,
                0,
                0,
                false,
            );
            true
        }
        878 => {
            // Sandy Shocks ex — Magnetic Absorption
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            attach_first_basic_energy_from_discard(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                slot,
            );
            true
        }
        893 => {
            // Brute Bonnet — Toxic Powder
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            state.players[player as usize]
                .active
                .conditions
                .apply(SpecialConditions::POISONED);
            state.players[opp as usize]
                .active
                .conditions
                .apply(SpecialConditions::POISONED);
            true
        }
        CARD_SKELEDIRGE_EX => {
            // Skeledirge ex — Incendiary Song
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            let mut found = None;
            for (i, &c) in state.players[player as usize]
                .hand
                .as_slice()
                .iter()
                .enumerate()
            {
                if matches_card_filter(
                    state.cards[c as usize].def_id,
                    CardFilter::BasicEnergyOfType(EnergyType::Fire),
                ) {
                    found = Some(i);
                    break;
                }
            }
            if let Some(idx) = found {
                let c = state.players[player as usize].hand.remove_at(idx).unwrap();
                state.players[player as usize].discard.push(c);
                state.players[player as usize].modifiers.push(TimedModifier {
                    kind: ModifierKind::AttackDamageBonus(60),
                    expiry: Expiry::EndOfTurn {
                        player,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            }
            true
        }
        909 => {
            // Gholdengo ex — Coin Bonus
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            let cnt = if slot == SlotRef::Active { 2 } else { 1 };
            primitives::draw_cards(state, player, cnt);
            true
        }
        910 => {
            // Altaria ex — Humming Heal
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            heal_all_pokemon(state, player, 20);
            true
        }
        914 => {
            // Porygon-Z — Buggy Turbo
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            if state.rng.flip_coin() {
                for _ in 0..4 {
                    if !attach_first_basic_energy_from_discard(
                        state,
                        player,
                        CardFilter::BasicEnergy,
                        slot,
                    ) {
                        break;
                    }
                }
            } else {
                discard_n_energy_from_slot(state, player, slot, 1);
            }
            true
        }
        1110 => {
            // Metang — Metal Maker
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            let deck_len = state.players[player as usize].deck.len();
            let look = deck_len.min(4);
            let mut non_metal = [0u8; 4];
            let mut nm_len = 0usize;
            for _ in 0..look {
                if let Some(c) = state.players[player as usize].deck.pop() {
                    if matches_card_filter(
                        state.cards[c as usize].def_id,
                        CardFilter::BasicEnergyOfType(EnergyType::Metal),
                    ) {
                        state.players[player as usize].active.energies.push(c);
                    } else {
                        non_metal[nm_len] = c;
                        nm_len += 1;
                    }
                }
            }
            if nm_len > 0 {
                state.push_to_deck_bottom(player, &non_metal[..nm_len]);
            }
            true
        }
        1125 => {
            // Dudunsparce — Run Away Draw
            for _ in 0..3 {
                if let Some(c) = state.players[player as usize].deck.pop() {
                    state.players[player as usize].hand.push(c);
                }
            }
            return_slot_to_deck_and_promote_if_active(state, player, slot);
            true
        }
        1171 => {
            // Thwackey — Boom Boom Groove
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::search_deck_to_hand(state, player, CardFilter::Any, 1, true);
            true
        }
        1189 => {
            // Infernape — Pyro Dance
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            attach_first_basic_energy_from_hand(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Fire),
                SlotRef::Active,
            );
            attach_first_basic_energy_from_hand(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                SlotRef::Active,
            );
            true
        }
        1194 => {
            // Chandelure — Alluring Light
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::draw_cards(state, opp, 1);
            primitives::draw_cards(state, player, 1);
            true
        }
        1228 => {
            // Morpeko — Snack Seek
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            if let Some(c) = state.players[player as usize].deck.pop() {
                state.players[player as usize].discard.push(c);
            }
            true
        }
        1236 => {
            // Abra — Teleporter
            return_slot_to_deck_and_promote_if_active(state, player, slot);
            true
        }
        1244 => {
            // Florges — Captivating Invitation
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            if state.rng.flip_coin() && state.players[opp as usize].bench_count() > 0 {
                primitives::gust_switch_opponent(state, player);
            }
            true
        }
        1287 => {
            // Tatsugiri — Attract Customers
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            let look = state.players[player as usize].deck.len().min(6);
            let mut kept_others = [0u8; 6];
            let mut k_len = 0usize;
            let mut picked = false;
            for _ in 0..look {
                if let Some(c) = state.players[player as usize].deck.pop() {
                    if !picked
                        && matches_card_filter(state.cards[c as usize].def_id, CardFilter::Supporter)
                    {
                        state.players[player as usize].hand.push(c);
                        picked = true;
                    } else {
                        kept_others[k_len] = c;
                        k_len += 1;
                    }
                }
            }
            for i in 0..k_len {
                state.players[player as usize].deck.push(kept_others[i]);
            }
            state.pending.push(PendingStep::ShuffleDeck { player });
            true
        }
        CARD_PECHARUNT_EX => {
            // Pecharunt ex — Subjugating Chains
            state.players[player as usize].once_per_turn_flags |= FLAG_SUBJUGATING_CHAINS;
            let mut target_b = None;
            for b in 0..MAX_BENCH {
                if let Some(top) = state.players[player as usize].bench[b].top_card() {
                    let d = card_def(state.cards[top as usize].def_id);
                    if d.energy_type == EnergyType::Darkness && d.id != CARD_PECHARUNT_EX {
                        target_b = Some(b);
                        break;
                    }
                }
            }
            if let Some(b_idx) = target_b {
                let mut old_active = state.players[player as usize].active;
                old_active.clear_on_leave_active_or_evolve();
                let mut new_active = state.players[player as usize].bench[b_idx];
                new_active.conditions.apply(SpecialConditions::POISONED);
                state.players[player as usize].active = new_active;
                state.players[player as usize].bench[b_idx] = old_active;
            }
            true
        }
        1392 => {
            // Cradily — Selective Slime
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            if state.rng.flip_coin() {
                state.players[opp as usize]
                    .active
                    .conditions
                    .apply(SpecialConditions::POISONED);
            }
            true
        }
        1400 => {
            // Hydrapple ex — Ripening Charge
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            if attach_first_basic_energy_from_hand(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Grass),
                SlotRef::Active,
            ) {
                heal_slot(state, player, SlotRef::Active, 30);
            }
            true
        }
        1501 => {
            // Fan Rotom — Fan Call: up to 3 Colorless Pokémon with 100 HP or less
            state.players[player as usize].once_per_turn_flags |= FLAG_FAN_CALL;
            primitives::search_deck_to_hand(
                state,
                player,
                CardFilter::PokemonOfTypeMaxHp(EnergyType::Colorless, 100),
                3,
                true,
            );
            true
        }
        1534 => {
            // Shiinotic — Calming Light
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            state.players[opp as usize]
                .active
                .conditions
                .apply(SpecialConditions::ASLEEP);
            true
        }
        1577 => {
            // Quaquaval — Up-Tempo
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            if let Some(c) = state.players[player as usize].hand.pop() {
                state.push_to_deck_bottom(player, &[c]);
            }
            primitives::draw_up_to(state, player, 5);
            true
        }
        1584 => {
            // Magneton — Overvolt Discharge
            let max_hp = core_query_max_hp(state, player, slot);
            get_slot_mut(state, player, slot).damage = max_hp;
            state.pending.push(PendingStep::RunCheckState);
            primitives::accelerate_energy_from_discard(
                state,
                player,
                CardFilter::BasicEnergy,
                SlotFilter::IsType(EnergyType::Lightning),
                3,
                0,
                0,
                true,
            );
            true
        }
        _ => false,
    }
}

pub fn on_evolve(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let opp = opponent(player);
    match def_id {
        851 => {
            // Espathra — Stance: prevent all damage from attacks until end of opp next turn
            get_slot_mut(state, player, slot)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::PreventAttackDamageNextTurn,
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: opp,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
        1294 => {
            // Ambipom — Wicked Tail: flip 2 coins, for each heads shuffle 1 random card from opp hand to deck
            let mut shuffled = false;
            for _ in 0..2 {
                if state.rng.flip_coin() && !state.players[opp as usize].hand.is_empty() {
                    let hlen = state.players[opp as usize].hand.len();
                    let r_idx = state.rng.gen_range(hlen);
                    let c = state.players[opp as usize].hand.remove_at(r_idx).unwrap();
                    state.players[opp as usize].deck.push(c);
                    shuffled = true;
                }
            }
            if shuffled {
                state.pending.push(PendingStep::ShuffleDeck { player: opp });
            }
            true
        }
        1450 => {
            // Dachsbun ex — Time to Chow Down: heal all damage from Evolution Pokémon & discard their Energy
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let sl = get_slot(state, player, sref);
                if let Some(top) = sl.top_card() {
                    let d = card_def(state.cards[top as usize].def_id);
                    if d.stage != Stage::Basic && sl.damage > 0 {
                        get_slot_mut(state, player, sref).damage = 0;
                        discard_all_energy_from_slot(state, player, sref);
                    }
                }
            }
            true
        }
        _ => false,
    }
}

pub fn on_bench(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let opp = opponent(player);
    match def_id {
        1021 => {
            // Iron Leaves ex — Rapid Vernier: switch this Pokémon with Active
            if let SlotRef::Bench(b_idx) = slot {
                if !state.players[player as usize].active.is_empty() {
                    let mut old_active = state.players[player as usize].active;
                    old_active.clear_on_leave_active_or_evolve();
                    let new_active = state.players[player as usize].bench[b_idx as usize];
                    state.players[player as usize].active = new_active;
                    state.players[player as usize].bench[b_idx as usize] = old_active;
                }
            }
            true
        }
        1348 => {
            // Bloodmoon Ursaluna — Battle-Hardened: attach up to 2 Basic {F} from hand
            for _ in 0..2 {
                if !attach_first_basic_energy_from_hand(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                    slot,
                ) {
                    break;
                }
            }
            true
        }
        1529 => {
            // Durant ex — Sudden Shearing: mill top card of opp deck
            if let Some(c) = state.players[opp as usize].deck.pop() {
                state.players[opp as usize].discard.push(c);
            }
            true
        }
        1581 => {
            // Chien-Pao — Snow Sink: discard Stadium in play
            discard_stadium_in_play(state);
            true
        }
        _ => false,
    }
}

// ============================================================================
// Passive hooks: HP, Retreat Cost, Outgoing Damage Bonus
// ============================================================================

pub fn query_max_hp(state: &GameState, owner: PlayerId, slot: SlotRef, mut hp: u16) -> u16 {
    let sl = get_slot(state, owner, slot);
    if let Some(top) = sl.top_card() {
        if state.cards[top as usize].def_id == CARD_OKIDOGI
            && count_energy_of_type(state, sl, EnergyType::Darkness) > 0
        {
            hp = hp.saturating_add(100);
        }
    }
    hp
}

pub fn query_retreat_cost(state: &GameState, player: PlayerId, cost: u8) -> u8 {
    let active = &state.players[player as usize].active;
    if let Some(top) = active.top_card() {
        if state.cards[top as usize].def_id == CARD_MORPEKO_PAR && active.energies.is_empty() {
            return 0;
        }
    }
    if count_def_in_play(state, player, CARD_ARCHALUDON) > 0
        && count_energy_of_type(state, active, EnergyType::Metal) > 0
    {
        return 0;
    }
    cost
}

pub fn query_outgoing_damage_bonus(state: &GameState, attacker: PlayerId, mut bonus: i16) -> i16 {
    let pl = &state.players[attacker as usize];
    let opp = opponent(attacker);
    let Some(atk_top) = pl.active.top_card() else {
        return bonus;
    };
    let atk_def = card_def(state.cards[atk_top as usize].def_id);

    // Skeledirge ex — Incendiary Song (+60 from PlayerState.modifiers)
    for m in pl.modifiers.as_slice() {
        if let ModifierKind::AttackDamageBonus(b) = m.kind {
            bonus = bonus.saturating_add(b);
        }
    }

    // Iron Crown ex — Cobalt Command (+20 per Iron Crown ex in play for Future Pokémon except Iron Crown ex)
    if atk_def.flags.contains(CardFlags::IS_FUTURE) && atk_def.id != CARD_IRON_CROWN_EX {
        let crowns = count_def_in_play(state, attacker, CARD_IRON_CROWN_EX) as i16;
        if crowns > 0 {
            bonus = bonus.saturating_add(crowns * 20);
        }
    }

    // Okidogi — Adrena-Power (+100 if has {D} Energy attached)
    if atk_def.id == CARD_OKIDOGI
        && count_energy_of_type(state, &pl.active, EnergyType::Darkness) > 0
    {
        bonus = bonus.saturating_add(100);
    }

    // Galvantula — Compound Eyes (+50 if opp Active has Ability)
    if atk_def.id == CARD_GALVANTULA {
        if let Some(def_top) = state.players[opp as usize].active.top_card() {
            if card_def(state.cards[def_top as usize].def_id)
                .flags
                .contains(CardFlags::HAS_ABILITY)
            {
                bonus = bonus.saturating_add(50);
            }
        }
    }

    // Carracosta — Primal Knowledge (+30 if opp Active is Evolution)
    if count_def_in_play(state, attacker, CARD_CARRACOSTA) > 0 {
        if let Some(def_top) = state.players[opp as usize].active.top_card() {
            if card_def(state.cards[def_top as usize].def_id).stage != Stage::Basic {
                bonus = bonus.saturating_add(30);
            }
        }
    }

    // Victini — Victory Cheer (+10 for Evolution {R} Pokémon)
    if atk_def.stage != Stage::Basic && atk_def.energy_type == EnergyType::Fire {
        let victinis = count_def_in_play(state, attacker, CARD_VICTINI_SSP) as i16;
        if victinis > 0 {
            bonus = bonus.saturating_add(victinis * 10);
        }
    }

    bonus
}

// ============================================================================
// Attacks
// ============================================================================

pub fn execute_attack(
    state: &mut GameState,
    attacker: PlayerId,
    def_id: CardDefId,
    attack_idx: usize,
) -> bool {
    let defender = opponent(attacker);

    match (def_id, attack_idx) {
        // 825 Dondozo — Supplemental Swallow-Up
        (825, 0) => {
            let look = state.players[attacker as usize].deck.len().min(5);
            let mut others = [0u8; 5];
            let mut o_len = 0usize;
            for _ in 0..look {
                if let Some(c) = state.players[attacker as usize].deck.pop() {
                    if matches_card_filter(state.cards[c as usize].def_id, CardFilter::BasicEnergy)
                    {
                        state.players[attacker as usize].active.energies.push(c);
                    } else {
                        others[o_len] = c;
                        o_len += 1;
                    }
                }
            }
            for i in 0..o_len {
                state.players[attacker as usize].deck.push(others[i]);
            }
            state.pending.push(PendingStep::ShuffleDeck { player: attacker });
            true
        }
        // 826 Iron Bundle — Refrigerated Stream: 80, if Evolution can't attack
        (826, 0) => {
            state.deal_active_damage(attacker, 80);
            if let Some(top) = state.players[defender as usize].active.top_card() {
                if card_def(state.cards[top as usize].def_id).stage != Stage::Basic {
                    state.players[defender as usize]
                        .active
                        .modifiers
                        .push(TimedModifier {
                            kind: ModifierKind::CannotAttack,
                            expiry: Expiry::UntilLeaveActiveOrEvolve {
                                player: defender,
                                turns_remaining: 1,
                            },
                            source_card: def_id,
                        });
                }
            }
            true
        }
        // 827 Chien-Pao — Gather Snow: attach up to 2 Basic {W} from discard to 1 Pokémon
        (827, 0) => {
            if player_has_discard_match(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Water),
            ) {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Water),
                    SlotFilter::Any,
                    2,
                    0,
                    0,
                    true,
                );
            }
            true
        }
        // 828 Mewtwo ex — Transfer Charge & Photon Kinesis
        (828, 0) => {
            if player_has_discard_match(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Psychic),
            ) {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Psychic),
                    SlotFilter::Any,
                    2,
                    0,
                    0,
                    true,
                );
            }
            true
        }
        (828, 1) => {
            let n = count_all_own_energy_of_type(state, attacker, EnergyType::Psychic);
            state.deal_active_damage(attacker, 10u16.saturating_add(n.saturating_mul(30)));
            true
        }
        // 829 Elekid — Crackling Shot: 30 to 1 of opp's Pokémon
        (829, 0) => {
            primitives::snipe_any_target(state, attacker, 30);
            true
        }
        // 833 Zebstrika — Recharge: up to opp prizes taken Basic {L} from discard
        (833, 0) => {
            let taken = PRIZE_COUNT.saturating_sub(state.players[defender as usize].prizes_left());
            if taken > 0
                && player_has_discard_match(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                )
            {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                    SlotFilter::Any,
                    taken as u8,
                    0,
                    0,
                    true,
                );
            }
            true
        }
        // 836 Zekrom — Break Tools (20) & Wild Shock (130 + 40 to 1 own bench)
        (836, 0) => {
            discard_all_tools_from_slot(state, defender, SlotRef::Active);
            state.deal_active_damage(attacker, 20);
            true
        }
        (836, 1) => {
            state.deal_active_damage(attacker, 130);
            if let Some(b) = first_occupied_bench(state, attacker) {
                snipe_slot_put_damage(state, attacker, attacker, SlotRef::Bench(b), 40);
            }
            true
        }
        // 837 Oricorio — Passionate Dance: shuffle hand, draw = both bench count
        (837, 0) => {
            let cnt = (state.players[attacker as usize].bench_count()
                + state.players[defender as usize].bench_count()) as u8;
            primitives::shuffle_hand_and_draw(state, attacker, cnt);
            true
        }
        // 838 Tapu Koko ex — Vengeful Shock: 30 + 90 & Paralyze if KO last turn
        (838, 0) => {
            let ko_last = state.players[attacker as usize].last_ko_turn > 0
                && state.players[attacker as usize].last_ko_turn + 1 == state.turn;
            if ko_last {
                state.deal_active_damage(attacker, 120);
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SpecialConditions::PARALYZED);
            } else {
                state.deal_active_damage(attacker, 30);
            }
            true
        }
        // 844 Deoxys — Psychokinesis: 120, move all Energy to bench
        (844, 1) => {
            state.deal_active_damage(attacker, 120);
            if let Some(b) = first_occupied_bench(state, attacker) {
                while let Some(e) = state.players[attacker as usize].active.energies.pop() {
                    state.players[attacker as usize].bench[b as usize]
                        .energies
                        .push(e);
                }
            }
            true
        }
        // 845 Yamask — Put 3 damage counters on 1 of opp's Pokémon
        (845, 0) => {
            primitives::place_damage_counters(state, attacker, defender, 3, false);
            true
        }
        // 846 Cofagrigus ex — Hollow Hands: 110 + 5 counters on opp bench
        (846, 0) => {
            state.deal_active_damage(attacker, 110);
            if state.players[defender as usize].bench_count() > 0 {
                primitives::place_damage_counters(state, attacker, defender, 5, true);
            }
            true
        }
        // 850 Flittle — 10 + 10 per opp Active Energy
        (850, 0) => {
            let n = state.players[defender as usize].active.energies.len() as u16;
            state.deal_active_damage(attacker, 10u16.saturating_add(n.saturating_mul(10)));
            true
        }
        // 851 Espathra — 70 + 70 if Tulip in discard
        (851, 0) => {
            let bonus = if discard_has_def(state, attacker, CARD_TULIP) {
                70
            } else {
                0
            };
            state.deal_active_damage(attacker, 70 + bonus);
            true
        }
        // 852 Tinkatink — look top card, put in hand (if any)
        (852, 0) => {
            primitives::draw_cards(state, attacker, 1);
            true
        }
        // 854 Tinkatuff — 20 + 40 if {M} attached
        (854, 0) => {
            let bonus = if count_energy_of_type(
                state,
                &state.players[attacker as usize].active,
                EnergyType::Metal,
            ) > 0
            {
                40
            } else {
                0
            };
            state.deal_active_damage(attacker, 20 + bonus);
            true
        }
        // 855 Tinkaton — 30 + discard opp Active Energy; 60 + 120 if {M} attached
        (855, 0) => {
            state.deal_active_damage(attacker, 30);
            discard_n_energy_from_slot(state, defender, SlotRef::Active, 1);
            true
        }
        (855, 1) => {
            let bonus = if count_energy_of_type(
                state,
                &state.players[attacker as usize].active,
                EnergyType::Metal,
            ) > 0
            {
                120
            } else {
                0
            };
            state.deal_active_damage(attacker, 60 + bonus);
            true
        }
        // 857 Gimmighoul — Call for Family
        (857, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            }
            true
        }
        // 860 Onix — 20, coin flip prevent damage/effects
        (860, 0) => {
            state.deal_active_damage(attacker, 20);
            if state.rng.flip_coin() {
                state.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::PreventAttackDamageNextTurn,
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            true
        }
        // 861 Gligar — coin flip Poison (20)
        (861, 0) => {
            if state.rng.flip_coin() {
                let act = &mut state.players[defender as usize].active;
                act.conditions.apply(SpecialConditions::POISONED);
                act.poison_damage = 20;
            }
            true
        }
        // 862 Gliscor — 80 + coin flip Poison (20)
        (862, 1) => {
            state.deal_active_damage(attacker, 80);
            if state.rng.flip_coin() {
                let act = &mut state.players[defender as usize].active;
                act.conditions.apply(SpecialConditions::POISONED);
                act.poison_damage = 20;
            }
            true
        }
        // 863 Groudon — attach {F} from hand; Magma Purge 60x up to 4 energy
        (863, 0) => {
            attach_first_basic_energy_from_hand(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                SlotRef::Active,
            );
            true
        }
        (863, 1) => {
            let n = discard_n_energy_from_slot(state, attacker, SlotRef::Active, 4);
            state.deal_active_damage(attacker, n.saturating_mul(60));
            true
        }
        // 867 Mienshao — 50 (+70 if tool attached this turn: approximate if tool attached)
        (867, 1) => {
            let bonus = if !state.players[attacker as usize].active.tools.is_empty() {
                70
            } else {
                0
            };
            state.deal_active_damage(attacker, 50 + bonus);
            true
        }
        // 868 Hoopa ex — Energy Crush: 50x all opp Energy
        (868, 0) => {
            let n = count_all_opp_energy(state, defender);
            state.deal_active_damage(attacker, n.saturating_mul(50));
            true
        }
        // 869 Minior — 20x opp Active retreat cost
        (869, 0) => {
            let rc = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| card_def(state.cards[id as usize].def_id).retreat_cost as u16)
                .unwrap_or(0);
            state.deal_active_damage(attacker, rc.saturating_mul(20));
            true
        }
        // 870 Toxtricity ex — Gaia Punk: 270, discard 3 {L}
        (870, 1) => {
            state.deal_active_damage(attacker, 270);
            discard_n_energy_of_type_from_slot(
                state,
                attacker,
                SlotRef::Active,
                EnergyType::Lightning,
                3,
            );
            true
        }
        // 875 Klawf — 30+160 if Special Condition; 80 self-Burn
        (875, 0) => {
            let bonus = if !state.players[attacker as usize].active.conditions.is_empty() {
                160
            } else {
                0
            };
            state.deal_active_damage(attacker, 30 + bonus);
            true
        }
        (875, 1) => {
            state.deal_active_damage(attacker, 80);
            state.players[attacker as usize]
                .active
                .conditions
                .apply(SpecialConditions::BURNED);
            true
        }
        // 879 Ting-Lu — attach up to 2 Basic {F} from discard; 220 if <40 dmg on self
        (879, 0) => {
            if player_has_discard_match(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Fighting),
            ) {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                    SlotFilter::Any,
                    2,
                    0,
                    0,
                    true,
                );
            }
            true
        }
        (879, 1) => {
            if state.players[attacker as usize].active.damage < 40 {
                state.deal_active_damage(attacker, 220);
            }
            true
        }
        // 881 Golbat — 30, heal same
        (881, 0) => {
            let before = state.players[defender as usize].active.damage;
            state.deal_active_damage(attacker, 30);
            let dealt = state.players[defender as usize]
                .active
                .damage
                .saturating_sub(before);
            heal_slot(state, attacker, SlotRef::Active, dealt);
            true
        }
        // 882 Crobat — 50, opp can't play Items (or Supporters) next turn
        (882, 0) => {
            state.deal_active_damage(attacker, 50);
            state.players[defender as usize].modifiers.push(TimedModifier {
                kind: ModifierKind::CannotPlayItems,
                expiry: Expiry::EndOfTurn {
                    player: defender,
                    turns_remaining: 1,
                },
                source_card: def_id,
            });
            true
        }
        // 883 Absol — draw up to 5; 20 + 60 if Tool attached
        (883, 0) => {
            primitives::draw_up_to(state, attacker, 5);
            true
        }
        (883, 1) => {
            let bonus = if !state.players[attacker as usize].active.tools.is_empty() {
                60
            } else {
                0
            };
            state.deal_active_damage(attacker, 20 + bonus);
            true
        }
        // 885 Liepard — move all damage from 1 own bench to opp Active
        (885, 0) => {
            for b in 0..MAX_BENCH {
                let d = state.players[attacker as usize].bench[b].damage;
                if !state.players[attacker as usize].bench[b].is_empty() && d > 0 {
                    state.players[attacker as usize].bench[b].damage = 0;
                    state.players[defender as usize].active.damage = state.players
                        [defender as usize]
                        .active
                        .damage
                        .saturating_add(d);
                    break;
                }
            }
            true
        }
        // 887 Garbodor — discard up to all Tools from hand, 50x
        (887, 0) => {
            let mut cnt = 0u16;
            let mut i = 0;
            while i < state.players[attacker as usize].hand.len() {
                let c = state.players[attacker as usize].hand.as_slice()[i];
                if matches_card_filter(state.cards[c as usize].def_id, CardFilter::Tool) {
                    let rem = state.players[attacker as usize].hand.remove_at(i).unwrap();
                    state.players[attacker as usize].discard.push(rem);
                    cnt += 1;
                } else {
                    i += 1;
                }
            }
            state.deal_active_damage(attacker, cnt.saturating_mul(50));
            true
        }
        // 888 Yveltal — 30 + 60 if opp Active is Evolution
        (888, 0) => {
            let bonus = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| {
                    if card_def(state.cards[id as usize].def_id).stage != Stage::Basic {
                        60
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            state.deal_active_damage(attacker, 30 + bonus);
            true
        }
        // 891 Morpeko — 70, move 2 {D} Energy to 1 bench
        (891, 0) => {
            state.deal_active_damage(attacker, 70);
            if let Some(b) = first_occupied_bench(state, attacker) {
                let mut moved = 0u8;
                while moved < 2 {
                    let mut found = None;
                    for (i, &e) in state.players[attacker as usize]
                        .active
                        .energies
                        .as_slice()
                        .iter()
                        .enumerate()
                    {
                        if card_def(state.cards[e as usize].def_id).energy_type
                            == EnergyType::Darkness
                        {
                            found = Some(i);
                            break;
                        }
                    }
                    if let Some(idx) = found {
                        let e = state.players[attacker as usize]
                            .active
                            .energies
                            .remove_at(idx)
                            .unwrap();
                        state.players[attacker as usize].bench[b as usize]
                            .energies
                            .push(e);
                        moved += 1;
                    } else {
                        break;
                    }
                }
            }
            true
        }
        // 894 Roaring Moon ex — Frenzied Gouging & Calamity Storm
        (894, 0) => {
            let opp_hp = core_query_max_hp(state, defender, SlotRef::Active);
            if state.players[defender as usize].active.damage < opp_hp {
                state.players[defender as usize].active.damage = opp_hp;
            }
            state.players[attacker as usize].active.damage = state.players[attacker as usize]
                .active
                .damage
                .saturating_add(200);
            true
        }
        (894, 1) => {
            let bonus = if discard_stadium_in_play(state) {
                120
            } else {
                0
            };
            state.deal_active_damage(attacker, 100 + bonus);
            true
        }
        // 895 Steelix — 130 + 30 to each own bench
        (895, 0) => {
            state.deal_active_damage(attacker, 130);
            for b in 0..MAX_BENCH {
                snipe_slot_put_damage(state, attacker, attacker, SlotRef::Bench(b as u8), 30);
            }
            true
        }
        // 896 Jirachi — search deck for up to 2 Basic Energy to hand
        (896, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            }
            true
        }
        // 898 Ferrothorn — 50 (+100 next turn via AttackDamageBonus)
        (898, 0) => {
            state.deal_active_damage(attacker, 50);
            state.players[attacker as usize]
                .active
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::AttackDamageBonus(100),
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: attacker,
                        turns_remaining: 2,
                    },
                    source_card: def_id,
                });
            true
        }
        // 899 Durant — 20x damage counters on all Durant
        (899, 0) => {
            let nid = card_def(def_id).name_id;
            let mut counters = 0u16;
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let sl = get_slot(state, attacker, sref);
                if let Some(top) = sl.top_card() {
                    if card_def(state.cards[top as usize].def_id).name_id == nid {
                        counters += sl.damage / 10;
                    }
                }
            }
            state.deal_active_damage(attacker, counters.saturating_mul(20));
            true
        }
        // 903 Doublade — +80 next turn
        (903, 0) => {
            state.players[attacker as usize]
                .active
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::AttackDamageBonus(80),
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: attacker,
                        turns_remaining: 2,
                    },
                    source_card: def_id,
                });
            true
        }
        // 904 Aegislash — 120 Shred (ignores effects on opp Active)
        (904, 0) => {
            deal_direct_active_damage(state, attacker, 120, true, false);
            true
        }
        // 905 Aegislash ex — 70x own prizes taken
        (905, 0) => {
            let taken = PRIZE_COUNT.saturating_sub(state.players[attacker as usize].prizes_left());
            state.deal_active_damage(attacker, (taken as u16).saturating_mul(70));
            true
        }
        // 906 Zacian — 30 + attach Basic {M} from discard to 1 bench
        (906, 0) => {
            state.deal_active_damage(attacker, 30);
            if state.players[attacker as usize].bench_count() > 0
                && player_has_discard_match(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Metal),
                )
            {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Metal),
                    SlotFilter::BenchOnly,
                    1,
                    0,
                    0,
                    false,
                );
            }
            true
        }
        // 907 Skeledirge ex — 160 Shred
        (907, 0) => {
            deal_direct_active_damage(state, attacker, 160, true, false);
            true
        }
        // 908 Orthworm — 90 + 150 if <= 3 cards in deck
        (908, 1) => {
            let bonus = if state.players[attacker as usize].deck.len() <= 3 {
                150
            } else {
                0
            };
            state.deal_active_damage(attacker, 90 + bonus);
            true
        }
        // 909 Gholdengo ex — Make It Rain: discard any Basic Energy from hand, 50x
        (909, 0) => {
            let mut cnt = 0u16;
            let mut i = 0;
            while i < state.players[attacker as usize].hand.len() {
                let c = state.players[attacker as usize].hand.as_slice()[i];
                if matches_card_filter(state.cards[c as usize].def_id, CardFilter::BasicEnergy) {
                    let rem = state.players[attacker as usize].hand.remove_at(i).unwrap();
                    state.players[attacker as usize].discard.push(rem);
                    cnt += 1;
                } else {
                    i += 1;
                }
            }
            state.deal_active_damage(attacker, cnt.saturating_mul(50));
            true
        }
        // 910 Altaria ex — Light Pulse: 140
        (910, 0) => {
            state.deal_active_damage(attacker, 140);
            true
        }
        // 911 Tatsugiri — search up to 2 cards + optional switch
        (911, 1) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 2, true);
            }
            true
        }
        // 912 Porygon — 10, coin flip move Energy from opp Active to opp Bench
        (912, 0) => {
            state.deal_active_damage(attacker, 10);
            if state.rng.flip_coin() {
                if let Some(b) = first_occupied_bench(state, defender) {
                    if let Some(e) = state.players[defender as usize].active.energies.pop() {
                        state.players[defender as usize].bench[b as usize]
                            .energies
                            .push(e);
                    }
                }
            }
            true
        }
        // 916 Ambipom — 20x cards in hand
        (916, 1) => {
            let n = state.players[attacker as usize].hand.len() as u16;
            state.deal_active_damage(attacker, n.saturating_mul(20));
            true
        }
        // 918 Whismur — 10 + opp switches Active
        (918, 0) => {
            state.deal_active_damage(attacker, 10);
            if state.players[defender as usize].bench_count() > 0 {
                state.pending.push(PendingStep::GustSwitch {
                    chooser: defender,
                    target_player: defender,
                });
            }
            true
        }
        // 920 Exploud — discard opp Active if evolved this turn
        (920, 0) => {
            let act = &state.players[attacker as usize].active;
            if act.played_turn == state.turn && act.pokemon_stack.len() >= 2 {
                state.discard_pokemon_slot(defender, SlotRef::Active);
            }
            true
        }
        // 921 Spinda — 100 + self Confused
        (921, 0) => {
            state.deal_active_damage(attacker, 100);
            state.players[attacker as usize]
                .active
                .conditions
                .apply(SpecialConditions::CONFUSED);
            true
        }
        // 922 Swablu — heal 30 from 1 own Pokémon
        (922, 1) => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if get_slot(state, attacker, sref).damage > 0 {
                    heal_slot(state, attacker, sref, 30);
                    break;
                }
            }
            true
        }
        // 926 Bombirdier ex — Fast Carrier (turn 1 search up to 3 Basic to bench) & Shadowy Wind
        (926, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 3, true);
            }
            true
        }
        (926, 1) => {
            state.deal_active_damage(attacker, 130);
            if state.players[attacker as usize].bench_count() > 0 {
                let mut s = state.players[attacker as usize].active;
                state.players[attacker as usize].active.reset_empty();
                let hand = &mut state.players[attacker as usize].hand;
                while let Some(c) = s.tools.pop() {
                    hand.push(c);
                }
                while let Some(c) = s.energies.pop() {
                    hand.push(c);
                }
                while let Some(c) = s.pokemon_stack.pop() {
                    hand.push(c);
                }
                state
                    .pending
                    .push(PendingStep::PromoteActive { player: attacker });
            }
            true
        }
        // 927 Cyclizar — 70 + 70 if Supporter played this turn
        (927, 1) => {
            let bonus = if state.players[attacker as usize].supporter_played_turn == state.turn {
                70
            } else {
                0
            };
            state.deal_active_damage(attacker, 70 + bonus);
            true
        }
        // 928 Iron Jugulis — 50 to up to 3 damaged opp Pokémon
        (928, 0) => {
            let mut hits = 0u8;
            for s in 0..MAX_SLOTS {
                if hits >= 3 {
                    break;
                }
                let sref = SlotRef::from_index(s).unwrap();
                let sl = get_slot(state, defender, sref);
                if !sl.is_empty() && sl.damage > 0 {
                    snipe_slot_put_damage(state, attacker, defender, sref, 50);
                    hits += 1;
                }
            }
            true
        }
        // 959 Camerupt — 120 + 120 if discard {F} Energy
        (959, 1) => {
            let discarded = discard_n_energy_of_type_from_slot(
                state,
                attacker,
                SlotRef::Active,
                EnergyType::Fighting,
                1,
            );
            state.deal_active_damage(attacker, if discarded > 0 { 240 } else { 120 });
            true
        }
        // 961 Lapras — up to 3 Basic Energy from discard to hand
        (961, 0) => {
            if player_has_discard_match(state, attacker, CardFilter::BasicEnergy) {
                primitives::recover_from_discard_to_hand(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    3,
                    true,
                );
            }
            true
        }
        // 964 Lanturn — 80 + 120 if {W} Energy attached
        (964, 1) => {
            let bonus = if count_energy_of_type(
                state,
                &state.players[attacker as usize].active,
                EnergyType::Water,
            ) > 0
            {
                120
            } else {
                0
            };
            state.deal_active_damage(attacker, 80 + bonus);
            true
        }
        // 967 Exeggutor — 160, put 2 Energy into hand
        (967, 1) => {
            state.deal_active_damage(attacker, 160);
            for _ in 0..2 {
                if let Some(e) = state.players[attacker as usize].active.energies.pop() {
                    state.players[attacker as usize].hand.push(e);
                }
            }
            true
        }
        // 968 Chimecho — gust + Asleep
        (968, 0) => {
            if state.players[defender as usize].bench_count() > 0 {
                primitives::gust_switch_opponent(state, attacker);
            }
            true
        }
        // 971 Swoobat — 30 + Confused (60)
        (971, 0) => {
            state.deal_active_damage(attacker, 30);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SpecialConditions::CONFUSED);
            true
        }
        // 974 Dedenne — search up to 2 Basic Energy to hand
        (974, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            }
            true
        }
        // 976 Gimmighoul — coin flip prevent damage/effects
        (976, 0) => {
            if state.rng.flip_coin() {
                state.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::PreventAttackDamageNextTurn,
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            true
        }
        // 979 Clobbopus — 20 (ignores Resistance)
        (979, 0) => {
            let bonus = has_outgoing_attack_bonus(state, attacker);
            let mut dmg = ((20i32) + (bonus as i32)).max(0) as u16;
            if let (Some(at), Some(dt)) = (
                state.players[attacker as usize].active.top_card(),
                state.players[defender as usize].active.top_card(),
            ) {
                let atk_type = card_def(state.cards[at as usize].def_id).energy_type;
                if card_def(state.cards[dt as usize].def_id).weakness == Some(atk_type) {
                    dmg = dmg.saturating_mul(2);
                }
            }
            if let Some(final_dmg) =
                resolve_put_damage_hooks(state, attacker, defender, SlotRef::Active, dmg, true)
            {
                state.players[defender as usize].active.damage = state.players[defender as usize]
                    .active
                    .damage
                    .saturating_add(final_dmg);
            }
            true
        }
        // 981 Great Tusk ex — 260 Shred
        (981, 0) => {
            deal_direct_active_damage(state, attacker, 260, true, false);
            true
        }
        // 986 Scrafty — 30, if Basic can't attack
        (986, 0) => {
            state.deal_active_damage(attacker, 30);
            if let Some(top) = state.players[defender as usize].active.top_card() {
                if card_def(state.cards[top as usize].def_id).stage == Stage::Basic {
                    state.players[defender as usize]
                        .active
                        .modifiers
                        .push(TimedModifier {
                            kind: ModifierKind::CannotAttack,
                            expiry: Expiry::UntilLeaveActiveOrEvolve {
                                player: defender,
                                turns_remaining: 1,
                            },
                            source_card: def_id,
                        });
                }
            }
            true
        }
        // 987 Varoom — up to 2 Basic Energy from discard to hand
        (987, 0) => {
            if player_has_discard_match(state, attacker, CardFilter::BasicEnergy) {
                primitives::recover_from_discard_to_hand(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    2,
                    true,
                );
            }
            true
        }
        // 988 Iron Treads ex — 150, discard Future Booster for -150 next turn
        (988, 0) => {
            state.deal_active_damage(attacker, 150);
            let mut removed = false;
            let mut i = 0;
            while i < state.players[attacker as usize].active.tools.len() {
                let t = state.players[attacker as usize].active.tools.as_slice()[i];
                if state.cards[t as usize].def_id == CARD_FUTURE_BOOSTER_CAPSULE {
                    let rem = state.players[attacker as usize]
                        .active
                        .tools
                        .remove_at(i)
                        .unwrap();
                    state.players[attacker as usize].discard.push(rem);
                    removed = true;
                } else {
                    i += 1;
                }
            }
            if removed {
                state.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::DamageReductionNextTurn(150),
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            true
        }
        // 989 Gholdengo — attach Basic {M} from hand; 80x coin flip per {M}
        (989, 0) => {
            while attach_first_basic_energy_from_hand(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Metal),
                SlotRef::Active,
            ) {}
            true
        }
        (989, 1) => {
            let n = count_energy_of_type(
                state,
                &state.players[attacker as usize].active,
                EnergyType::Metal,
            );
            let mut heads = 0u16;
            for _ in 0..n {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            state.deal_active_damage(attacker, heads.saturating_mul(80));
            true
        }
        // 990 Cyclizar — 100, coin flip prevent damage/effects
        (990, 0) => {
            state.deal_active_damage(attacker, 100);
            if state.rng.flip_coin() {
                state.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::PreventAttackDamageNextTurn,
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            true
        }
        // 1001 Shiftry — keep 3 opp bench, shuffle rest; 140 put 1 Energy in hand
        (1001, 0) => {
            if state.players[defender as usize].bench_count() > 3 {
                let mut kept = 0usize;
                let mut shuffled = false;
                for b in 0..MAX_BENCH {
                    if !state.players[defender as usize].bench[b].is_empty() {
                        if kept < 3 {
                            kept += 1;
                        } else {
                            let mut s = state.players[defender as usize].bench[b];
                            state.players[defender as usize].bench[b].reset_empty();
                            let deck = &mut state.players[defender as usize].deck;
                            while let Some(c) = s.tools.pop() {
                                deck.push(c);
                            }
                            while let Some(c) = s.energies.pop() {
                                deck.push(c);
                            }
                            while let Some(c) = s.pokemon_stack.pop() {
                                deck.push(c);
                            }
                            shuffled = true;
                        }
                    }
                }
                if shuffled {
                    state.pending.push(PendingStep::ShuffleDeck { player: defender });
                }
            }
            true
        }
        (1001, 1) => {
            state.deal_active_damage(attacker, 140);
            if let Some(e) = state.players[attacker as usize].active.energies.pop() {
                state.players[attacker as usize].hand.push(e);
            }
            true
        }
        // 1008 Torterra ex — 30x own {G} Pokémon in play
        (1008, 0) => {
            let n = count_pokemon_of_type(state, attacker, EnergyType::Grass);
            state.deal_active_damage(attacker, n.saturating_mul(30));
            true
        }
        // 1009 Shaymin — 60 to 1 opp Bench ex/V
        (1009, 0) => {
            for b in 0..MAX_BENCH {
                if let Some(top) = state.players[defender as usize].bench[b].top_card() {
                    if card_def(state.cards[top as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_RULE_BOX)
                    {
                        snipe_slot_put_damage(state, attacker, defender, SlotRef::Bench(b as u8), 60);
                        break;
                    }
                }
            }
            true
        }
        // 1012 Deerling — 40, discard {G} Energy
        (1012, 1) => {
            state.deal_active_damage(attacker, 40);
            discard_n_energy_of_type_from_slot(
                state,
                attacker,
                SlotRef::Active,
                EnergyType::Grass,
                1,
            );
            true
        }
        // 1014 Grubbin — search up to 2 Basic to bench
        (1014, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            }
            true
        }
        // 1015 Dhelmise — 80 + 80 if {M} on bench
        (1015, 1) => {
            let has_m = (0..MAX_BENCH).any(|b| {
                state.players[attacker as usize].bench[b]
                    .top_card()
                    .map(|id| card_def(state.cards[id as usize].def_id).energy_type == EnergyType::Metal)
                    .unwrap_or(false)
            });
            state.deal_active_damage(attacker, if has_m { 160 } else { 80 });
            true
        }
        // 1017 Brambleghast — 80x coin flip per attached Energy
        (1017, 0) => {
            let n = state.players[attacker as usize].active.energies.len();
            let mut heads = 0u16;
            for _ in 0..n {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            state.deal_active_damage(attacker, heads.saturating_mul(80));
            true
        }
        // 1018 Scovillain ex — Burn + trap; 140 + discard opp hand 1 + mill 1
        (1018, 0) => {
            state.players[defender as usize]
                .active
                .conditions
                .apply(SpecialConditions::BURNED);
            state.players[defender as usize]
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
            true
        }
        (1018, 1) => {
            state.deal_active_damage(attacker, 140);
            if !state.players[defender as usize].hand.is_empty() {
                let r = state.rng.gen_range(state.players[defender as usize].hand.len());
                let c = state.players[defender as usize].hand.remove_at(r).unwrap();
                state.players[defender as usize].discard.push(c);
            }
            if let Some(c) = state.players[defender as usize].deck.pop() {
                state.players[defender as usize].discard.push(c);
            }
            true
        }
        // 1020 Rabsca — 10 + 30 per opp Active Energy
        (1020, 0) => {
            let n = state.players[defender as usize].active.energies.len() as u16;
            state.deal_active_damage(attacker, 10u16.saturating_add(n.saturating_mul(30)));
            true
        }
        // 1022 Ponyta — search 1 Basic Energy to hand
        (1022, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 1, true);
            }
            true
        }
        // 1024 Slugma — 10 + 40 if opp Active Burned
        (1024, 0) => {
            let bonus = if state.players[defender as usize]
                .active
                .conditions
                .has(SpecialConditions::BURNED)
            {
                40
            } else {
                0
            };
            state.deal_active_damage(attacker, 10 + bonus);
            true
        }
        // 1026 Victini — shuffle hand & draw 6; 30 + discard Special Energy
        (1026, 0) => {
            primitives::shuffle_hand_and_draw(state, attacker, 6);
            true
        }
        (1026, 1) => {
            state.deal_active_damage(attacker, 30);
            let mut found = None;
            for (i, &e) in state.players[defender as usize]
                .active
                .energies
                .as_slice()
                .iter()
                .enumerate()
            {
                if !card_def(state.cards[e as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
                {
                    found = Some(i);
                    break;
                }
            }
            if let Some(idx) = found {
                let e = state.players[defender as usize]
                    .active
                    .energies
                    .remove_at(idx)
                    .unwrap();
                state.players[defender as usize].discard.push(e);
            }
            true
        }
        // 1027 Heatmor — 130, flip 3 coins, per tails discard 1 Energy
        (1027, 1) => {
            state.deal_active_damage(attacker, 130);
            let mut tails = 0u16;
            for _ in 0..3 {
                if !state.rng.flip_coin() {
                    tails += 1;
                }
            }
            discard_n_energy_from_slot(state, attacker, SlotRef::Active, tails);
            true
        }
        // 1031 Turtonator — 40 to 1 opp Bench
        (1031, 0) => {
            if let Some(b) = first_occupied_bench(state, defender) {
                snipe_slot_put_damage(state, attacker, defender, SlotRef::Bench(b), 40);
            }
            true
        }
        // 1033 Centiskorch — 180 if opp Active Burned
        (1033, 1) => {
            if state.players[defender as usize]
                .active
                .conditions
                .has(SpecialConditions::BURNED)
            {
                state.deal_active_damage(attacker, 180);
            }
            true
        }
        // 1034 Gouging Fire ex — 260, can't use again until leaves Active (approximate CannotAttack)
        (1034, 1) => {
            state.deal_active_damage(attacker, 260);
            state.players[attacker as usize]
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
            true
        }
        // 1039 Sharpedo — 50, flip 3 coins, per heads discard random card from opp hand
        (1039, 0) => {
            state.deal_active_damage(attacker, 50);
            for _ in 0..3 {
                if state.rng.flip_coin() && !state.players[defender as usize].hand.is_empty() {
                    let r = state.rng.gen_range(state.players[defender as usize].hand.len());
                    let c = state.players[defender as usize].hand.remove_at(r).unwrap();
                    state.players[defender as usize].discard.push(c);
                }
            }
            true
        }
        // 1042 Frosmoth — 100, Defending can't attack
        (1042, 0) => {
            state.deal_active_damage(attacker, 100);
            state.players[defender as usize]
                .active
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::CannotAttack,
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
        // 1043 Wiglett — search Item to hand
        (1043, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Item, 1, true);
            }
            true
        }
        // 1045 Palafin — 130 + 10 self per damage counter on self
        (1045, 0) => {
            state.deal_active_damage(attacker, 130);
            let c = state.players[attacker as usize].active.damage / 10;
            state.players[attacker as usize].active.damage = state.players[attacker as usize]
                .active
                .damage
                .saturating_add(c.saturating_mul(10));
            true
        }
        // 1046 Walking Wake ex — 120 + 120 if Special Condition, Shred (Azure Seas)
        (1046, 0) => {
            let bonus = if !state.players[defender as usize].active.conditions.is_empty() {
                120
            } else {
                0
            };
            deal_direct_active_damage(state, attacker, 120 + bonus, true, false);
            true
        }
        // 1047 Pikachu — 10 to 1 opp Pokémon
        (1047, 0) => {
            primitives::snipe_any_target(state, attacker, 10);
            true
        }
        // 1048 Raichu — 50 to every damaged Pokémon except self
        (1048, 0) => {
            for b in 0..MAX_BENCH {
                let sl = &state.players[attacker as usize].bench[b];
                if !sl.is_empty() && sl.damage > 0 {
                    snipe_slot_put_damage(state, attacker, attacker, SlotRef::Bench(b as u8), 50);
                }
            }
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let sl = get_slot(state, defender, sref);
                if !sl.is_empty() && sl.damage > 0 {
                    snipe_slot_put_damage(state, attacker, defender, sref, 50);
                }
            }
            true
        }
        // 1050 Electivire — 40 + 120 if opp has {W} in play
        (1050, 0) => {
            let bonus = if count_pokemon_of_type(state, defender, EnergyType::Water) > 0 {
                120
            } else {
                0
            };
            state.deal_active_damage(attacker, 40 + bonus);
            true
        }
        // 1052 Vikavolt — 120 + 80 per Benched Charjabug (name_id of 1436)
        (1052, 1) => {
            let charja_nid = card_def(1436).name_id;
            let mut cnt = 0u16;
            for b in 0..MAX_BENCH {
                if let Some(top) = state.players[attacker as usize].bench[b].top_card() {
                    if card_def(state.cards[top as usize].def_id).name_id == charja_nid {
                        cnt += 1;
                    }
                }
            }
            state.deal_active_damage(attacker, 120u16.saturating_add(cnt.saturating_mul(80)));
            true
        }
        // 1055 Boltund — 50 + search up to 2 Basic {L} to bench
        (1055, 0) => {
            state.deal_active_damage(attacker, 50);
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].bench_count() > 0
            {
                primitives::search_deck_and_attach(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                    SlotFilter::BenchOnly,
                    2,
                    true,
                );
            }
            true
        }
        // 1056 Wugtrio ex — discard up to 3 Energy from hand, 60x to 1 opp Pokémon
        (1056, 0) => {
            let mut cnt = 0u16;
            let mut i = 0;
            while cnt < 3 && i < state.players[attacker as usize].hand.len() {
                let c = state.players[attacker as usize].hand.as_slice()[i];
                if card_def(state.cards[c as usize].def_id).kind == CardKind::Energy {
                    let rem = state.players[attacker as usize].hand.remove_at(i).unwrap();
                    state.players[attacker as usize].discard.push(rem);
                    cnt += 1;
                } else {
                    i += 1;
                }
            }
            if cnt > 0 {
                primitives::snipe_any_target(state, attacker, cnt.saturating_mul(60));
            }
            true
        }
        // 1057 Iron Hands — 80 + 80 if opp Active is ex/V
        (1057, 1) => {
            let bonus = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| {
                    if card_def(state.cards[id as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_RULE_BOX)
                    {
                        80
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            state.deal_active_damage(attacker, 80 + bonus);
            true
        }
        // 1064 Bronzor — 10 + 30 if opp Active is {P}
        (1064, 0) => {
            let bonus = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| {
                    if card_def(state.cards[id as usize].def_id).energy_type == EnergyType::Psychic
                    {
                        30
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            state.deal_active_damage(attacker, 10 + bonus);
            true
        }
        // 1068 Reuniclus — look top 8, put any Pokémon onto bench, shuffle others
        (1068, 0) => {
            let look = state.players[attacker as usize].deck.len().min(8);
            let mut others = [0u8; 8];
            let mut o_len = 0usize;
            for _ in 0..look {
                if let Some(c) = state.players[attacker as usize].deck.pop() {
                    if card_def(state.cards[c as usize].def_id).kind == CardKind::Pokemon {
                        if let Some(b) = state.players[attacker as usize].first_empty_bench() {
                            state.players[attacker as usize].bench[b].pokemon_stack.push(c);
                            state.players[attacker as usize].bench[b].played_turn = state.turn;
                        } else {
                            others[o_len] = c;
                            o_len += 1;
                        }
                    } else {
                        others[o_len] = c;
                        o_len += 1;
                    }
                }
            }
            for i in 0..o_len {
                state.players[attacker as usize].deck.push(others[i]);
            }
            state.pending.push(PendingStep::ShuffleDeck { player: attacker });
            true
        }
        // 1069 Elgyem — coin flip prevent damage/effects
        (1069, 0) => {
            if state.rng.flip_coin() {
                state.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::PreventAttackDamageNextTurn,
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            true
        }
        // 1070 Beheeyem — 20x own Pokémon in play
        (1070, 0) => {
            let n = count_pokemon_in_play(state, attacker);
            state.deal_active_damage(attacker, n.saturating_mul(20));
            true
        }
        // 1073 Scream Tail — heal 100 from 1 benched Ancient
        (1073, 0) => {
            for b in 0..MAX_BENCH {
                let sl = &state.players[attacker as usize].bench[b];
                if let Some(top) = sl.top_card() {
                    if card_def(state.cards[top as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_ANCIENT)
                        && sl.damage > 0
                    {
                        heal_slot(state, attacker, SlotRef::Bench(b as u8), 100);
                        break;
                    }
                }
            }
            true
        }
        // 1074 Flutter Mane — 90 + 2 counters on opp bench
        (1074, 0) => {
            state.deal_active_damage(attacker, 90);
            if state.players[defender as usize].bench_count() > 0 {
                primitives::place_damage_counters(state, attacker, defender, 2, true);
            }
            true
        }
        // 1076 Iron Valiant — 100 (+100 if Supporter played this turn)
        (1076, 1) => {
            let bonus = if state.players[attacker as usize].supporter_played_turn == state.turn {
                100
            } else {
                0
            };
            state.deal_active_damage(attacker, 100 + bonus);
            true
        }
        // 1077 Iron Crown ex — Twin Shotels: 50 to 2 opp Pokémon (PutCounters-like, ignores W/R & effects)
        (1077, 0) => {
            let mut hits = 0u8;
            for s in 0..MAX_SLOTS {
                if hits >= 2 {
                    break;
                }
                let sref = SlotRef::from_index(s).unwrap();
                let sl = get_slot_mut(state, defender, sref);
                if !sl.is_empty() {
                    sl.damage = sl.damage.saturating_add(50);
                    hits += 1;
                }
            }
            true
        }
        // 1083 Golett / 1084 Golurk — coin flip prevent damage
        (1083, 0) | (1084, 0) => {
            if state.rng.flip_coin() {
                state.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::PreventAttackDamageNextTurn,
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            true
        }
        // 1084 Golurk — 120 + 120 if opp Active is ex/V
        (1084, 1) => {
            let bonus = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| {
                    if card_def(state.cards[id as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_RULE_BOX)
                    {
                        120
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            state.deal_active_damage(attacker, 120 + bonus);
            true
        }
        // 1086 Lycanroc — 50 + up to 2 Basic {F} from discard to bench
        (1086, 0) => {
            state.deal_active_damage(attacker, 50);
            if state.players[attacker as usize].bench_count() > 0
                && player_has_discard_match(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                )
            {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                    SlotFilter::BenchOnly,
                    2,
                    0,
                    0,
                    true,
                );
            }
            true
        }
        // 1088 Mudsdale — attach 1 Basic {F} from discard to each bench
        (1088, 0) => {
            for b in 0..MAX_BENCH {
                if !state.players[attacker as usize].bench[b].is_empty() {
                    attach_first_basic_energy_from_discard(
                        state,
                        attacker,
                        CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                        SlotRef::Bench(b as u8),
                    );
                }
            }
            true
        }
        // 1091 Coalossal — 40 + 80 per {R} Energy attached
        (1091, 0) => {
            let n = count_energy_of_type(
                state,
                &state.players[attacker as usize].active,
                EnergyType::Fire,
            );
            state.deal_active_damage(attacker, 40u16.saturating_add(n.saturating_mul(80)));
            true
        }
        // 1092 Great Tusk — 80 + 80 if own bench has damage
        (1092, 1) => {
            let bonus = if bench_has_damage(state, attacker) {
                80
            } else {
                0
            };
            state.deal_active_damage(attacker, 80 + bonus);
            true
        }
        // 1093 Great Tusk — Land Collapse: mill 1 (or 4 if Supporter played)
        (1093, 0) => {
            let cnt = if state.players[attacker as usize].supporter_played_turn == state.turn {
                4
            } else {
                1
            };
            for _ in 0..cnt {
                if let Some(c) = state.players[defender as usize].deck.pop() {
                    state.players[defender as usize].discard.push(c);
                }
            }
            true
        }
        // 1094 Sandy Shocks — 20 + 70 if >= 3 Energy in play (ignores Weakness)
        (1094, 0) => {
            let mut total_e = state.players[attacker as usize].active.energies.len();
            for b in 0..MAX_BENCH {
                total_e += state.players[attacker as usize].bench[b].energies.len();
            }
            let dmg = if total_e >= 3 { 90 } else { 20 };
            deal_direct_active_damage(state, attacker, dmg, false, true);
            true
        }
        // 1096 Ekans — coin flip Confused & Poisoned
        (1096, 0) => {
            if state.rng.flip_coin() {
                let act = &mut state.players[defender as usize].active;
                act.conditions.apply(SpecialConditions::CONFUSED);
                act.conditions.apply(SpecialConditions::POISONED);
            }
            true
        }
        // 1097 Arbok — Burned, Confused, Poisoned
        (1097, 0) => {
            let act = &mut state.players[defender as usize].active;
            act.conditions.apply(SpecialConditions::BURNED);
            act.conditions.apply(SpecialConditions::CONFUSED);
            act.conditions.apply(SpecialConditions::POISONED);
            true
        }
        // 1098 Gastly — coin flip discard opp Active Energy
        (1098, 0) => {
            if state.rng.flip_coin() {
                discard_n_energy_from_slot(state, defender, SlotRef::Active, 1);
            }
            true
        }
        // 1100 Gengar ex — 160 + move 1 Energy from opp Active to opp Bench
        (1100, 0) => {
            state.deal_active_damage(attacker, 160);
            if let Some(b) = first_occupied_bench(state, defender) {
                if let Some(e) = state.players[defender as usize].active.energies.pop() {
                    state.players[defender as usize].bench[b as usize]
                        .energies
                        .push(e);
                }
            }
            true
        }
        // 1102 Mightyena — 50 + opp switches
        (1102, 0) => {
            state.deal_active_damage(attacker, 50);
            if state.players[defender as usize].bench_count() > 0 {
                state.pending.push(PendingStep::GustSwitch {
                    chooser: defender,
                    target_player: defender,
                });
            }
            true
        }
        // 1105 Roaring Moon — Vengeance Fletching (70 + 10 per Ancient in discard)
        (1105, 0) => {
            let mut cnt = 0u16;
            for &c in state.players[attacker as usize].discard.as_slice() {
                if card_def(state.cards[c as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_ANCIENT)
                {
                    cnt += 1;
                }
            }
            state.deal_active_damage(attacker, 70u16.saturating_add(cnt.saturating_mul(10)));
            true
        }
        // 1107 Scizor ex — Cross Breaker: discard up to 2 {M}, 120x
        (1107, 1) => {
            let n = discard_n_energy_of_type_from_slot(
                state,
                attacker,
                SlotRef::Active,
                EnergyType::Metal,
                2,
            );
            state.deal_active_damage(attacker, n.saturating_mul(120));
            true
        }
        // 1108 Mawile — gust + 30
        (1108, 0) => {
            if state.players[defender as usize].bench_count() > 0 {
                primitives::gust_switch_opponent(state, attacker);
            }
            state.deal_active_damage(attacker, 30);
            true
        }
        // 1111 Metagross — 60 + 60 next turn
        (1111, 0) => {
            state.deal_active_damage(attacker, 60);
            state.players[attacker as usize]
                .active
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::AttackDamageBonus(60),
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: attacker,
                        turns_remaining: 2,
                    },
                    source_card: def_id,
                });
            true
        }
        // 1114 Iron Treads — 60 + move 1 Energy to bench
        (1114, 0) => {
            state.deal_active_damage(attacker, 60);
            if let Some(b) = first_occupied_bench(state, attacker) {
                if let Some(e) = state.players[attacker as usize].active.energies.pop() {
                    state.players[attacker as usize].bench[b as usize]
                        .energies
                        .push(e);
                }
            }
            true
        }
        // 1115 Koraidon — 30x Ancient Pokémon in play; 130 Shred
        (1115, 0) => {
            let mut cnt = 0u16;
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if let Some(top) = get_slot(state, attacker, sref).top_card() {
                    if card_def(state.cards[top as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_ANCIENT)
                    {
                        cnt += 1;
                    }
                }
            }
            state.deal_active_damage(attacker, cnt.saturating_mul(30));
            true
        }
        (1115, 1) => {
            deal_direct_active_damage(state, attacker, 130, true, false);
            true
        }
        // 1117 Miraidon — 40 + search up to 2 Basic Energy to Future Pokémon
        (1117, 0) => {
            state.deal_active_damage(attacker, 40);
            if !state.players[attacker as usize].deck.is_empty()
                && player_has_slot_match(state, attacker, SlotFilter::HasFlag(CardFlags::IS_FUTURE))
            {
                primitives::search_deck_and_attach(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    SlotFilter::HasFlag(CardFlags::IS_FUTURE),
                    2,
                    true,
                );
            }
            true
        }
        // 1118 Miraidon ex — 60 + 100 if opp Active damaged
        (1118, 0) => {
            let bonus = if state.players[defender as usize].active.damage > 0 {
                100
            } else {
                0
            };
            state.deal_active_damage(attacker, 60 + bonus);
            true
        }
        // 1122 Hoothoot — 20 (reveal opp hand)
        (1122, 0) => {
            state.deal_active_damage(attacker, 20);
            true
        }
        // 1123 Noctowl — 70 + search up to 2 cards
        (1123, 0) => {
            state.deal_active_damage(attacker, 70);
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 2, true);
            }
            true
        }
        // 1124 Dunsparce — 30 + coin flip prevent damage/effects
        (1124, 1) => {
            state.deal_active_damage(attacker, 30);
            if state.rng.flip_coin() {
                state.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::PreventAttackDamageNextTurn,
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            true
        }
        // 1126 Skitty / 1128 Chatot — search Basic to bench
        (1126, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            }
            true
        }
        (1128, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 3, true);
            }
            true
        }
        // 1131 Unfezant — 70, put 2 Energy from opp Active into opp hand
        (1131, 0) => {
            state.deal_active_damage(attacker, 70);
            for _ in 0..2 {
                if let Some(e) = state.players[defender as usize].active.energies.pop() {
                    state.players[defender as usize].hand.push(e);
                }
            }
            true
        }
        // 1132 Minccino — discard up to 2 Tools from opp Pokémon
        (1132, 1) => {
            let mut rem = 2u16;
            for s in 0..MAX_SLOTS {
                if rem == 0 {
                    break;
                }
                let sref = SlotRef::from_index(s).unwrap();
                while rem > 0 {
                    if let Some(t) = get_slot_mut(state, defender, sref).tools.pop() {
                        state.players[defender as usize].discard.push(t);
                        rem -= 1;
                    } else {
                        break;
                    }
                }
            }
            true
        }
        // 1133 Cinccino — Special Roll: 70x Special Energy attached
        (1133, 1) => {
            let n = count_special_energy(state, &state.players[attacker as usize].active);
            state.deal_active_damage(attacker, n.saturating_mul(70));
            true
        }
        // 1134 Drampa — 100 + 120 if all own bench have damage
        (1134, 1) => {
            let bonus = if all_bench_have_damage(state, attacker) {
                120
            } else {
                0
            };
            state.deal_active_damage(attacker, 100 + bonus);
            true
        }
        // 1158 Tangrowth — 150 - 10 per self damage counter
        (1158, 0) => {
            let c = state.players[attacker as usize].active.damage / 10;
            let dmg = 150u16.saturating_sub(c.saturating_mul(10));
            state.deal_active_damage(attacker, dmg);
            true
        }
        // 1161 Ariados — 10 + 30 per {C} in opp Active retreat cost
        (1161, 0) => {
            let rc = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| card_def(state.cards[id as usize].def_id).retreat_cost as u16)
                .unwrap_or(0);
            state.deal_active_damage(attacker, 10u16.saturating_add(rc.saturating_mul(30)));
            true
        }
        // 1163 Sunflora — 60x {R} Energy on all opp Pokémon
        (1163, 0) => {
            let n = count_all_opp_energy_of_type(state, defender, EnergyType::Fire);
            state.deal_active_damage(attacker, n.saturating_mul(60));
            true
        }
        // 1165 Volbeat — search 2 Basic to bench; 20 + 60 if Illumise (1166) on bench
        (1165, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            }
            true
        }
        (1165, 1) => {
            let ill_nid = card_def(1166).name_id;
            let has_ill = (0..MAX_BENCH).any(|b| {
                state.players[attacker as usize].bench[b]
                    .top_card()
                    .map(|id| card_def(state.cards[id as usize].def_id).name_id == ill_nid)
                    .unwrap_or(false)
            });
            state.deal_active_damage(attacker, if has_ill { 80 } else { 20 });
            true
        }
        // 1167 Leafeon — attach Basic {G} from hand to 1 bench & heal all
        (1167, 0) => {
            if let Some(b) = first_occupied_bench(state, attacker) {
                if attach_first_basic_energy_from_hand(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Grass),
                    SlotRef::Bench(b),
                ) {
                    state.players[attacker as usize].bench[b as usize].damage = 0;
                }
            }
            true
        }
        // 1169 Trevenant — 50 + heal same
        (1169, 0) => {
            let before = state.players[defender as usize].active.damage;
            state.deal_active_damage(attacker, 50);
            let dealt = state.players[defender as usize]
                .active
                .damage
                .saturating_sub(before);
            heal_slot(state, attacker, SlotRef::Active, dealt);
            true
        }
        // 1175 Iron Leaves — put up to 2 Pokémon from discard to hand; 100 + 60 if KO last turn
        (1175, 0) => {
            if player_has_discard_match(state, attacker, CardFilter::AnyPokemon) {
                primitives::recover_from_discard_to_hand(
                    state,
                    attacker,
                    CardFilter::AnyPokemon,
                    2,
                    true,
                );
            }
            true
        }
        (1175, 1) => {
            let ko_last = state.players[attacker as usize].last_ko_turn > 0
                && state.players[attacker as usize].last_ko_turn + 1 == state.turn;
            state.deal_active_damage(attacker, if ko_last { 160 } else { 100 });
            true
        }
        // 1177 Poltchageist — Basic {G} from discard to hand
        (1177, 0) => {
            if player_has_discard_match(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Grass),
            ) {
                primitives::recover_from_discard_to_hand(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Grass),
                    1,
                    true,
                );
            }
            true
        }
        // 1178 Sinistcha — 4 counters on opp; discard up to 3 {G} from Active, 70x
        (1178, 0) => {
            primitives::place_damage_counters(state, attacker, defender, 4, false);
            true
        }
        (1178, 1) => {
            let n = discard_n_energy_of_type_from_slot(
                state,
                attacker,
                SlotRef::Active,
                EnergyType::Grass,
                3,
            );
            state.deal_active_damage(attacker, n.saturating_mul(70));
            true
        }
        // 1179 Sinistcha ex — Re-Brew (2 counters per Basic {G} in discard, shuffle into deck) & Matcha Splash (120 + heal 30 all)
        (1179, 0) => {
            let mut cnt = 0u8;
            let mut i = 0;
            while i < state.players[attacker as usize].discard.len() {
                let c = state.players[attacker as usize].discard.as_slice()[i];
                if matches_card_filter(
                    state.cards[c as usize].def_id,
                    CardFilter::BasicEnergyOfType(EnergyType::Grass),
                ) {
                    let rem = state.players[attacker as usize].discard.remove_at(i).unwrap();
                    state.players[attacker as usize].deck.push(rem);
                    cnt = cnt.saturating_add(1);
                } else {
                    i += 1;
                }
            }
            if cnt > 0 {
                state.pending.push(PendingStep::ShuffleDeck { player: attacker });
                primitives::place_damage_counters(
                    state,
                    attacker,
                    defender,
                    cnt.saturating_mul(2),
                    false,
                );
            }
            true
        }
        (1179, 1) => {
            state.deal_active_damage(attacker, 120);
            heal_all_pokemon(state, attacker, 30);
            true
        }
        // 1180 Teal Mask Ogerpon — search up to 2 Basic Energy to hand
        (1180, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            }
            true
        }
        // 1183 Ninetales — 90 + Burned & Confused
        (1183, 0) => {
            state.deal_active_damage(attacker, 90);
            let act = &mut state.players[defender as usize].active;
            act.conditions.apply(SpecialConditions::BURNED);
            act.conditions.apply(SpecialConditions::CONFUSED);
            true
        }
        // 1185 Magcargo ex — 140 + 140 per Energy discarded from top of each deck
        (1185, 1) => {
            let mut e_cnt = 0u16;
            for p in [attacker, defender] {
                if let Some(c) = state.players[p as usize].deck.pop() {
                    if card_def(state.cards[c as usize].def_id).kind == CardKind::Energy {
                        e_cnt += 1;
                    }
                    state.players[p as usize].discard.push(c);
                }
            }
            state.deal_active_damage(attacker, 140u16.saturating_add(e_cnt.saturating_mul(140)));
            true
        }
        // 1192 Litwick — search Basic to bench
        (1192, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            }
            true
        }
        // 1193 Lampent — 60, discard all Energy
        (1193, 1) => {
            state.deal_active_damage(attacker, 60);
            discard_all_energy_from_slot(state, attacker, SlotRef::Active);
            true
        }
        // 1194 Chandelure — 30x opp hand size
        (1194, 0) => {
            let n = state.players[defender as usize].hand.len() as u16;
            state.deal_active_damage(attacker, n.saturating_mul(30));
            true
        }
        // 1195 Chi-Yu — 60 + 60 if Stadium in play, discard Stadium
        (1195, 1) => {
            let had_stad = discard_stadium_in_play(state);
            state.deal_active_damage(attacker, if had_stad { 120 } else { 60 });
            true
        }
        // 1196 Hearthflame Mask Ogerpon ex — 140 + 140 & discard all Energy if Evolution
        (1196, 1) => {
            let is_evo = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| card_def(state.cards[id as usize].def_id).stage != Stage::Basic)
                .unwrap_or(false);
            if is_evo {
                state.deal_active_damage(attacker, 280);
                discard_all_energy_from_slot(state, attacker, SlotRef::Active);
            } else {
                state.deal_active_damage(attacker, 140);
            }
            true
        }
        // 1199 Poliwrath — 120 (optional +120 & shuffle self: do 240 if bench > 0 else 120)
        (1199, 1) => {
            if state.players[attacker as usize].bench_count() > 0 {
                state.deal_active_damage(attacker, 240);
                return_slot_to_deck_and_promote_if_active(state, attacker, SlotRef::Active);
            } else {
                state.deal_active_damage(attacker, 120);
            }
            true
        }
        // 1200 Goldeen — 10, coin flip discard opp Active Energy
        (1200, 0) => {
            state.deal_active_damage(attacker, 10);
            if state.rng.flip_coin() {
                discard_n_energy_from_slot(state, defender, SlotRef::Active, 1);
            }
            true
        }
        // 1201 Seaking — discard opp Active Tools, 50
        (1201, 0) => {
            discard_all_tools_from_slot(state, defender, SlotRef::Active);
            state.deal_active_damage(attacker, 50);
            true
        }
        // 1202 Jynx — search Basic to bench, move 1 Energy to it
        (1202, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            }
            true
        }
        // 1204 Crawdaunt — 40, flip 2 coins, per heads mill 1
        (1204, 0) => {
            state.deal_active_damage(attacker, 40);
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    if let Some(c) = state.players[defender as usize].deck.pop() {
                        state.players[defender as usize].discard.push(c);
                    }
                }
            }
            true
        }
        // 1207 Snorunt — 20, shuffle random card from opp hand to deck
        (1207, 0) => {
            state.deal_active_damage(attacker, 20);
            if !state.players[defender as usize].hand.is_empty() {
                let r = state.rng.gen_range(state.players[defender as usize].hand.len());
                let c = state.players[defender as usize].hand.remove_at(r).unwrap();
                state.players[defender as usize].deck.push(c);
                state.pending.push(PendingStep::ShuffleDeck { player: defender });
            }
            true
        }
        // 1211 Phione — Supporter from discard to hand; 20x opp Active Energy
        (1211, 0) => {
            if player_has_discard_match(state, attacker, CardFilter::Supporter) {
                primitives::recover_from_discard_to_hand(
                    state,
                    attacker,
                    CardFilter::Supporter,
                    1,
                    false,
                );
            }
            true
        }
        (1211, 1) => {
            let n = state.players[defender as usize].active.energies.len() as u16;
            state.deal_active_damage(attacker, n.saturating_mul(20));
            true
        }
        // 1212 Froakie — search up to 2 Basic to bench
        (1212, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            }
            true
        }
        // 1214 Cramorant — discard all Energy, 120 to 1 opp Pokémon
        (1214, 1) => {
            discard_all_energy_from_slot(state, attacker, SlotRef::Active);
            primitives::snipe_any_target(state, attacker, 120);
            true
        }
        // 1218 Iron Bundle — 60, switch self, opp switches
        (1218, 0) => {
            state.deal_active_damage(attacker, 60);
            if state.players[defender as usize].bench_count() > 0 {
                state.pending.push(PendingStep::GustSwitch {
                    chooser: defender,
                    target_player: defender,
                });
            }
            if state.players[attacker as usize].bench_count() > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        // 1219 Walking Wake — put up to 9 counters on self without KO, 20x
        (1219, 1) => {
            let max_hp = core_query_max_hp(state, attacker, SlotRef::Active);
            let cur_dmg = state.players[attacker as usize].active.damage;
            let safe_counters = (max_hp.saturating_sub(cur_dmg).saturating_sub(10) / 10).min(9);
            if safe_counters > 0 {
                state.players[attacker as usize].active.damage =
                    cur_dmg.saturating_add(safe_counters * 10);
                state.deal_active_damage(attacker, safe_counters.saturating_mul(20));
            }
            true
        }
        // 1220 Wellspring Mask Ogerpon ex — Torrential Pump: 100 + shuffle 3 Energy to deck for 120 bench
        (1220, 1) => {
            state.deal_active_damage(attacker, 100);
            if state.players[attacker as usize].active.energies.len() >= 3
                && state.players[defender as usize].bench_count() > 0
            {
                for _ in 0..3 {
                    if let Some(e) = state.players[attacker as usize].active.energies.pop() {
                        state.players[attacker as usize].deck.push(e);
                    }
                }
                state.pending.push(PendingStep::ShuffleDeck { player: attacker });
                if let Some(b) = first_occupied_bench(state, defender) {
                    snipe_slot_put_damage(state, attacker, defender, SlotRef::Bench(b), 120);
                }
            }
            true
        }
        // 1221 Zapdos — 190, discard all Energy
        (1221, 1) => {
            state.deal_active_damage(attacker, 190);
            discard_all_energy_from_slot(state, attacker, SlotRef::Active);
            true
        }
        // 1222 Shinx — reveal opp hand (no-op)
        (1222, 0) => true,
        // 1224 Luxray ex — 120 + discard 1 from opp hand; 250 + discard all Energy
        (1224, 0) => {
            state.deal_active_damage(attacker, 120);
            if !state.players[defender as usize].hand.is_empty() {
                let r = state.rng.gen_range(state.players[defender as usize].hand.len());
                let c = state.players[defender as usize].hand.remove_at(r).unwrap();
                state.players[defender as usize].discard.push(c);
            }
            true
        }
        (1224, 1) => {
            state.deal_active_damage(attacker, 250);
            discard_all_energy_from_slot(state, attacker, SlotRef::Active);
            true
        }
        // 1225 Emolga — 10 + 10 to all bench
        (1225, 0) => {
            state.deal_active_damage(attacker, 10);
            for b in 0..MAX_BENCH {
                snipe_slot_put_damage(state, attacker, attacker, SlotRef::Bench(b as u8), 10);
                snipe_slot_put_damage(state, attacker, defender, SlotRef::Bench(b as u8), 10);
            }
            true
        }
        // 1228 Morpeko — up to 2 Basic Energy from discard
        (1228, 0) => {
            if player_has_discard_match(state, attacker, CardFilter::BasicEnergy) {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    SlotFilter::Any,
                    2,
                    0,
                    0,
                    true,
                );
            }
            true
        }
        // 1232 Kilowattrel — 10 + 120 next turn
        (1232, 0) => {
            state.deal_active_damage(attacker, 10);
            state.players[attacker as usize]
                .active
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::AttackDamageBonus(120),
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: attacker,
                        turns_remaining: 2,
                    },
                    source_card: def_id,
                });
            true
        }
        // 1237 Kadabra — 10 + 30 per opp Active Energy
        (1237, 0) => {
            let n = state.players[defender as usize].active.energies.len() as u16;
            state.deal_active_damage(attacker, 10u16.saturating_add(n.saturating_mul(30)));
            true
        }
        // 1238 Alakazam — Confused; optional arbitrary damage-counter move;
        // 10 + 50 per opp Active Energy.
        (1238, 0) => {
            state.players[defender as usize]
                .active
                .conditions
                .apply(SpecialConditions::CONFUSED);
            state.pending.push(PendingStep::MoveDamageAny {
                player: attacker,
                target_player: defender,
                source: None,
            });
            true
        }
        (1238, 1) => {
            let n = state.players[defender as usize].active.energies.len() as u16;
            state.deal_active_damage(attacker, 10u16.saturating_add(n.saturating_mul(50)));
            true
        }
        // 1239 Girafarig — 30 + 10 to 1 own bench
        (1239, 0) => {
            state.deal_active_damage(attacker, 30);
            if let Some(b) = first_occupied_bench(state, attacker) {
                snipe_slot_put_damage(state, attacker, attacker, SlotRef::Bench(b), 10);
            }
            true
        }
        // 1240 Farigiraf — 40x Stage 1 Pokémon in play
        (1240, 0) => {
            let mut cnt = 0u16;
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if let Some(top) = get_slot(state, attacker, sref).top_card() {
                    if card_def(state.cards[top as usize].def_id).stage == Stage::Stage1 {
                        cnt += 1;
                    }
                }
            }
            state.deal_active_damage(attacker, cnt.saturating_mul(40));
            true
        }
        // 1241 Chimecho — shuffle 1 own bench to deck
        (1241, 1) => {
            if let Some(b) = first_occupied_bench(state, attacker) {
                return_slot_to_deck_and_promote_if_active(state, attacker, SlotRef::Bench(b));
            }
            true
        }
        // 1242 Flabébé — heal 30 from 1 own Pokémon
        (1242, 0) => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if get_slot(state, attacker, sref).damage > 0 {
                    heal_slot(state, attacker, sref, 30);
                    break;
                }
            }
            true
        }
        // 1243 Floette — search up to 3 Basic Energy to hand
        (1243, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 3, true);
            }
            true
        }
        // 1245 Swirlix — 2 counters on 1 opp Pokémon
        (1245, 0) => {
            primitives::place_damage_counters(state, attacker, defender, 2, false);
            true
        }
        // 1246 Slurpuff — flip 2 coins, 90x heads, both tails Confused
        (1246, 0) => {
            let mut heads = 0u16;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            if heads > 0 {
                state.deal_active_damage(attacker, heads.saturating_mul(90));
            } else {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SpecialConditions::CONFUSED);
            }
            true
        }
        // 1247 Sandygast / 1248 Palossand — 10 / 60
        (1247, 0) => {
            state.deal_active_damage(attacker, 10);
            true
        }
        (1248, 0) => {
            state.deal_active_damage(attacker, 60);
            true
        }
        // 1250 Scream Tail ex — turn 2 Supporter lock; 120 + discard opp Active Energy
        (1250, 0) => {
            if state.turn == 2 && attacker != state.first_player {
                state.players[defender as usize].modifiers.push(TimedModifier {
                    kind: ModifierKind::CannotPlaySupporters,
                    expiry: Expiry::EndOfTurn {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            }
            true
        }
        (1250, 1) => {
            state.deal_active_damage(attacker, 120);
            discard_n_energy_from_slot(state, defender, SlotRef::Active, 1);
            true
        }
        // 1254 Sandslash — 120 + 10 to all own bench
        (1254, 1) => {
            state.deal_active_damage(attacker, 120);
            for b in 0..MAX_BENCH {
                snipe_slot_put_damage(state, attacker, attacker, SlotRef::Bench(b as u8), 10);
            }
            true
        }
        // 1255 Hisuian Growlithe — discard Stadium
        (1255, 0) => {
            discard_stadium_in_play(state);
            true
        }
        // 1256 Hisuian Arcanine — 30 + 90 if own bench damaged
        (1256, 0) => {
            let bonus = if bench_has_damage(state, attacker) {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, 30 + bonus);
            true
        }
        // 1257 Nosepass — 60, coin flip tails can't attack
        (1257, 0) => {
            state.deal_active_damage(attacker, 60);
            if !state.rng.flip_coin() {
                state.players[attacker as usize]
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
            true
        }
        // 1258 Probopass — 80 + 80 if opp Active has Tool
        (1258, 0) => {
            let bonus = if !state.players[defender as usize].active.tools.is_empty() {
                80
            } else {
                0
            };
            state.deal_active_damage(attacker, 80 + bonus);
            true
        }
        // 1260 Gurdurr — 50 (+30 & 30 recoil)
        (1260, 1) => {
            state.deal_active_damage(attacker, 80);
            state.players[attacker as usize].active.damage = state.players[attacker as usize]
                .active
                .damage
                .saturating_add(30);
            true
        }
        // 1261 Conkeldurr — 80 + self Confused; 250
        (1261, 0) => {
            state.deal_active_damage(attacker, 80);
            state.players[attacker as usize]
                .active
                .conditions
                .apply(SpecialConditions::CONFUSED);
            true
        }
        (1261, 1) => {
            state.deal_active_damage(attacker, 250);
            true
        }
        // 1262 Greninja ex — Shinobi Blade (170 + search 1) & Mirage Barrage (discard 2, 120 to 2 opp)
        (1262, 0) => {
            state.deal_active_damage(attacker, 170);
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 1, true);
            }
            true
        }
        (1262, 1) => {
            discard_n_energy_from_slot(state, attacker, SlotRef::Active, 2);
            primitives::snipe_any_target(state, attacker, 120);
            if count_pokemon_in_play(state, defender) > 1 {
                primitives::snipe_any_target(state, attacker, 120);
            }
            true
        }
        // 1263 Hawlucha — 50 + 90 if more prizes left
        (1263, 0) => {
            let bonus = if state.players[attacker as usize].prizes_left()
                > state.players[defender as usize].prizes_left()
            {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, 50 + bonus);
            true
        }
        // 1265 Glimmora — coin flip Paralyzed & Poisoned; 30 + 100 if Poisoned
        (1265, 0) => {
            if state.rng.flip_coin() {
                let act = &mut state.players[defender as usize].active;
                act.conditions.apply(SpecialConditions::PARALYZED);
                act.conditions.apply(SpecialConditions::POISONED);
            }
            true
        }
        (1265, 1) => {
            let bonus = if state.players[defender as usize]
                .active
                .conditions
                .has(SpecialConditions::POISONED)
            {
                100
            } else {
                0
            };
            state.deal_active_damage(attacker, 30 + bonus);
            true
        }
        // 1266 Ting-Lu — 30 + if Stadium, 30 to opp bench & discard Stadium
        (1266, 0) => {
            state.deal_active_damage(attacker, 30);
            if discard_stadium_in_play(state) {
                for b in 0..MAX_BENCH {
                    snipe_slot_put_damage(state, attacker, defender, SlotRef::Bench(b as u8), 30);
                }
            }
            true
        }
        // 1268 Cornerstone Mask Ogerpon ex — Demolish: 140 ignores W/R & effects
        (1268, 0) => {
            deal_direct_active_damage(state, attacker, 140, false, false);
            true
        }
        // 1270 Mightyena — 30 + 90 if Mightyena on bench
        (1270, 0) => {
            let nid = card_def(def_id).name_id;
            let has_bench = (0..MAX_BENCH).any(|b| {
                state.players[attacker as usize].bench[b]
                    .top_card()
                    .map(|id| card_def(state.cards[id as usize].def_id).name_id == nid)
                    .unwrap_or(false)
            });
            state.deal_active_damage(attacker, if has_bench { 120 } else { 30 });
            true
        }
        // 1272 Whirlipede — Poisoned + can't retreat
        (1272, 0) => {
            state.players[defender as usize]
                .active
                .conditions
                .apply(SpecialConditions::POISONED);
            state.players[defender as usize]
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
            true
        }
        // 1273 Scolipede — put damage counters until remaining HP is 10
        (1273, 0) => {
            let max_hp = core_query_max_hp(state, defender, SlotRef::Active);
            let target = max_hp.saturating_sub(10);
            if state.players[defender as usize].active.damage < target {
                state.players[defender as usize].active.damage = target;
            }
            true
        }
        // 1275 Skarmory — 90, discard Stadium
        (1275, 1) => {
            state.deal_active_damage(attacker, 90);
            discard_stadium_in_play(state);
            true
        }
        // 1278 Aggron — 50x own Pokémon with damage counters
        (1278, 0) => {
            let mut cnt = 0u16;
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let sl = get_slot(state, attacker, sref);
                if !sl.is_empty() && sl.damage > 0 {
                    cnt += 1;
                }
            }
            state.deal_active_damage(attacker, cnt.saturating_mul(50));
            true
        }
        // 1249 Enamorus — Love Resonance: 80 + 120 if any own Pokémon shares type with any opp Pokémon
        (1249, 1) => {
            let mut own_types = 0u16;
            let mut opp_types = 0u16;
            let p_own = &state.players[attacker as usize];
            if let Some(c) = p_own.active.top_card() {
                own_types |= 1u16 << (card_def(state.cards[c as usize].def_id).energy_type as u8);
            }
            for b in &p_own.bench {
                if let Some(c) = b.top_card() {
                    own_types |= 1u16 << (card_def(state.cards[c as usize].def_id).energy_type as u8);
                }
            }
            let p_opp = &state.players[defender as usize];
            if let Some(c) = p_opp.active.top_card() {
                opp_types |= 1u16 << (card_def(state.cards[c as usize].def_id).energy_type as u8);
            }
            for b in &p_opp.bench {
                if let Some(c) = b.top_card() {
                    opp_types |= 1u16 << (card_def(state.cards[c as usize].def_id).energy_type as u8);
                }
            }
            let dmg = if (own_types & opp_types) != 0 { 200 } else { 80 };
            state.deal_active_damage(attacker, dmg);
            true
        }
        // 1279 Heatran — discard all {M} Energy from self, 50x
        (1279, 0) => {
            let n = discard_n_energy_of_type_from_slot(
                state,
                attacker,
                SlotRef::Active,
                EnergyType::Metal,
                60,
            );
            state.deal_active_damage(attacker, n.saturating_mul(50));
            true
        }
        // 1280 Varoom — attach Basic {M} from discard to self
        (1280, 0) => {
            attach_first_basic_energy_from_discard(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Metal),
                SlotRef::Active,
            );
            true
        }
        // 1281 Revavroom — 30 + 90 if KO last turn
        (1281, 0) => {
            let ko_last = state.players[attacker as usize].last_ko_turn > 0
                && state.players[attacker as usize].last_ko_turn + 1 == state.turn;
            state.deal_active_damage(attacker, if ko_last { 120 } else { 30 });
            true
        }
        // 1282 Applin — search Pokémon to hand
        (1282, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 1, true);
            }
            true
        }
        // 1283 Dipplin — gust + 70
        (1283, 0) => {
            if state.players[defender as usize].bench_count() > 0 {
                primitives::gust_switch_opponent(state, attacker);
            }
            state.deal_active_damage(attacker, 70);
            true
        }
        // 1288 Farfetch'd — 30 + discard Special Energy
        (1288, 0) => {
            state.deal_active_damage(attacker, 30);
            let mut found = None;
            for (i, &e) in state.players[defender as usize]
                .active
                .energies
                .as_slice()
                .iter()
                .enumerate()
            {
                if !card_def(state.cards[e as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
                {
                    found = Some(i);
                    break;
                }
            }
            if let Some(idx) = found {
                let e = state.players[defender as usize]
                    .active
                    .energies
                    .remove_at(idx)
                    .unwrap();
                state.players[defender as usize].discard.push(e);
            }
            true
        }
        // 1289 Chansey — attach Basic Energy from hand
        (1289, 0) => {
            attach_first_basic_energy_from_hand(
                state,
                attacker,
                CardFilter::BasicEnergy,
                SlotRef::Active,
            );
            true
        }
        // 1290 Blissey ex — 180 + draw up to 6
        (1290, 0) => {
            state.deal_active_damage(attacker, 180);
            primitives::draw_up_to(state, attacker, 6);
            true
        }
        // 1292 Snorlax — attach Energy from hand & heal 60
        (1292, 0) => {
            if attach_first_basic_energy_from_hand(
                state,
                attacker,
                CardFilter::BasicEnergy,
                SlotRef::Active,
            ) {
                heal_slot(state, attacker, SlotRef::Active, 60);
            }
            true
        }
        // 1296 Swanna — 20 + 90 if ex/V
        (1296, 0) => {
            let bonus = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| {
                    if card_def(state.cards[id as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_RULE_BOX)
                    {
                        90
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            state.deal_active_damage(attacker, 20 + bonus);
            true
        }
        // 1324 Joltik — 10 + coin flip prevent damage/effects
        (1324, 0) => {
            state.deal_active_damage(attacker, 10);
            if state.rng.flip_coin() {
                state.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::PreventAttackDamageNextTurn,
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            true
        }
        // 1325 Galvantula — 50 + 80 if {L} Energy attached
        (1325, 0) => {
            let bonus = if count_energy_of_type(
                state,
                &state.players[attacker as usize].active,
                EnergyType::Lightning,
            ) > 0
            {
                80
            } else {
                0
            };
            state.deal_active_damage(attacker, 50 + bonus);
            true
        }
        // 1327 Dartrix / 965 Kilowattrel — United Wings (20x / 10x bench)
        (1327, 0) => {
            let mut cnt = 0u16;
            for &c in state.players[attacker as usize].discard.as_slice() {
                let d = card_def(state.cards[c as usize].def_id);
                if d.kind == CardKind::Pokemon
                    && d.attacks.iter().any(|a| a.name == "United Wings")
                {
                    cnt += 1;
                }
            }
            state.deal_active_damage(attacker, cnt.saturating_mul(20));
            true
        }
        (965, 0) => {
            let mut cnt = 0u16;
            for &c in state.players[attacker as usize].discard.as_slice() {
                let d = card_def(state.cards[c as usize].def_id);
                if d.kind == CardKind::Pokemon
                    && d.attacks.iter().any(|a| a.name == "United Wings")
                {
                    cnt += 1;
                }
            }
            if cnt > 0 {
                if let Some(b) = first_occupied_bench(state, defender) {
                    snipe_slot_put_damage(
                        state,
                        attacker,
                        defender,
                        SlotRef::Bench(b),
                        cnt.saturating_mul(10),
                    );
                }
            }
            true
        }
        // 1328 Decidueye — draw up to 7; 170 if discard Basic {G} from hand
        (1328, 0) => {
            primitives::draw_up_to(state, attacker, 7);
            true
        }
        (1328, 1) => {
            let mut found = None;
            for (i, &c) in state.players[attacker as usize]
                .hand
                .as_slice()
                .iter()
                .enumerate()
            {
                if matches_card_filter(
                    state.cards[c as usize].def_id,
                    CardFilter::BasicEnergyOfType(EnergyType::Grass),
                ) {
                    found = Some(i);
                    break;
                }
            }
            if let Some(idx) = found {
                let c = state.players[attacker as usize].hand.remove_at(idx).unwrap();
                state.players[attacker as usize].discard.push(c);
                state.deal_active_damage(attacker, 170);
            }
            true
        }
        // 1331 Houndoom — 100 + -100 on opp Active next turn
        (1331, 1) => {
            state.deal_active_damage(attacker, 100);
            state.players[defender as usize]
                .active
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::AttackDamageBonus(-100),
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
        // 1332 Iron Moth — 30 + heal same
        (1332, 0) => {
            let before = state.players[defender as usize].active.damage;
            state.deal_active_damage(attacker, 30);
            let dealt = state.players[defender as usize]
                .active
                .damage
                .saturating_sub(before);
            heal_slot(state, attacker, SlotRef::Active, dealt);
            true
        }
        // 1334 Seadra — search up to 3 Pokémon to hand
        (1334, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 3, true);
            }
            true
        }
        // 1335 Kingdra ex — King's Order (up to 3 {W} from discard to bench) & Hydro Pump (50 + 50 per {W})
        (1335, 0) => {
            let mut i = 0;
            while i < state.players[attacker as usize].discard.len() {
                let c = state.players[attacker as usize].discard.as_slice()[i];
                let d = card_def(state.cards[c as usize].def_id);
                if d.kind == CardKind::Pokemon && d.energy_type == EnergyType::Water {
                    if let Some(b) = state.players[attacker as usize].first_empty_bench() {
                        let rem = state.players[attacker as usize].discard.remove_at(i).unwrap();
                        state.players[attacker as usize].bench[b].pokemon_stack.push(rem);
                        state.players[attacker as usize].bench[b].played_turn = state.turn;
                        continue;
                    } else {
                        break;
                    }
                }
                i += 1;
            }
            true
        }
        (1335, 1) => {
            let n = count_energy_of_type(
                state,
                &state.players[attacker as usize].active,
                EnergyType::Water,
            );
            state.deal_active_damage(attacker, 50u16.saturating_add(n.saturating_mul(50)));
            true
        }
        // 1337 Weavile — 70, discard all Energy, Paralyze
        (1337, 1) => {
            state.deal_active_damage(attacker, 70);
            discard_all_energy_from_slot(state, attacker, SlotRef::Active);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SpecialConditions::PARALYZED);
            true
        }
        // 1338 Revavroom ex — 20 (+120 if moved to Active? approximate 20); 250 + discard self
        (1338, 0) => {
            state.deal_active_damage(attacker, 20);
            true
        }
        (1338, 1) => {
            state.deal_active_damage(attacker, 250);
            state.discard_pokemon_slot(attacker, SlotRef::Active);
            if state.players[attacker as usize].bench_count() > 0 {
                state
                    .pending
                    .push(PendingStep::PromoteActive { player: attacker });
            }
            true
        }
        // 1339 Drowzee — 10
        (1339, 0) => {
            state.deal_active_damage(attacker, 10);
            true
        }
        // 1341 Duskull — put up to 3 Duskull from discard to bench
        (1341, 0) => {
            let nid = card_def(def_id).name_id;
            let mut placed = 0u8;
            let mut i = 0;
            while placed < 3 && i < state.players[attacker as usize].discard.len() {
                let c = state.players[attacker as usize].discard.as_slice()[i];
                if card_def(state.cards[c as usize].def_id).name_id == nid {
                    if let Some(b) = state.players[attacker as usize].first_empty_bench() {
                        let rem = state.players[attacker as usize].discard.remove_at(i).unwrap();
                        state.players[attacker as usize].bench[b].pokemon_stack.push(rem);
                        state.players[attacker as usize].bench[b].played_turn = state.turn;
                        placed += 1;
                        continue;
                    } else {
                        break;
                    }
                }
                i += 1;
            }
            true
        }
        // 1344 Cresselia — heal 20 all; 80 + 80 (turn face-down prize face-up)
        (1344, 0) => {
            heal_all_pokemon(state, attacker, 20);
            true
        }
        (1344, 1) => {
            let mut flipped = false;
            for p in &mut state.players[attacker as usize].prizes {
                if p.card.is_some() && !p.face_up {
                    p.face_up = true;
                    flipped = true;
                    break;
                }
            }
            state.deal_active_damage(attacker, if flipped { 160 } else { 80 });
            true
        }
        // 1345 Sylveon — coin flip shuffle 1 opp bench to deck
        (1345, 0) => {
            if state.rng.flip_coin() {
                if let Some(b) = first_occupied_bench(state, defender) {
                    return_slot_to_deck_and_promote_if_active(
                        state,
                        defender,
                        SlotRef::Bench(b),
                    );
                }
            }
            true
        }
        // 1347 Toxicroak — 90 + 90 if Evolution
        (1347, 1) => {
            let is_evo = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| card_def(state.cards[id as usize].def_id).stage != Stage::Basic)
                .unwrap_or(false);
            state.deal_active_damage(attacker, if is_evo { 180 } else { 90 });
            true
        }
        // 1349 Slither Wing — 20 + 120 if opp has Future in play
        (1349, 0) => {
            let has_fut = (0..MAX_SLOTS).any(|s| {
                get_slot(state, defender, SlotRef::from_index(s).unwrap())
                    .top_card()
                    .map(|id| {
                        card_def(state.cards[id as usize].def_id)
                            .flags
                            .contains(CardFlags::IS_FUTURE)
                    })
                    .unwrap_or(false)
            });
            state.deal_active_damage(attacker, if has_fut { 140 } else { 20 });
            true
        }
        // 1350 Zubat — search Supporter to hand
        (1350, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Supporter, 1, true);
            }
            true
        }
        // 1352 Crobat — 120 + Poisoned (20)
        (1352, 0) => {
            state.deal_active_damage(attacker, 120);
            let act = &mut state.players[defender as usize].active;
            act.conditions.apply(SpecialConditions::POISONED);
            act.poison_damage = 20;
            true
        }
        // 1353 Absol — 20 + 50 if >= 3 {D} Energy in play
        (1353, 0) => {
            let n = count_all_own_energy_of_type(state, attacker, EnergyType::Darkness);
            state.deal_active_damage(attacker, if n >= 3 { 70 } else { 20 });
            true
        }
        // 1355 Zoroark — 60x opp ex/V in play
        (1355, 0) => {
            let mut cnt = 0u16;
            for s in 0..MAX_SLOTS {
                if let Some(top) =
                    get_slot(state, defender, SlotRef::from_index(s).unwrap()).top_card()
                {
                    if card_def(state.cards[top as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_RULE_BOX)
                    {
                        cnt += 1;
                    }
                }
            }
            state.deal_active_damage(attacker, cnt.saturating_mul(60));
            true
        }
        // 1357 Malamar — gust + 120
        (1357, 0) => {
            if state.players[defender as usize].bench_count() > 0 {
                primitives::gust_switch_opponent(state, attacker);
            }
            state.deal_active_damage(attacker, 120);
            true
        }
        // 1358 Yveltal — 2 counters on each damaged opp Pokémon; 100 + coin flip discard Energy
        (1358, 0) => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let sl = get_slot_mut(state, defender, sref);
                if !sl.is_empty() && sl.damage > 0 {
                    sl.damage = sl.damage.saturating_add(20);
                }
            }
            true
        }
        (1358, 1) => {
            state.deal_active_damage(attacker, 100);
            if state.rng.flip_coin() {
                discard_n_energy_from_slot(state, defender, SlotRef::Active, 1);
            }
            true
        }
        // 1359 Okidogi ex — Poisonous Musculature & Chain-Crazed
        (1359, 0) => {
            let mut attached = false;
            for _ in 0..2 {
                let mut found = None;
                for (i, &c) in state.players[attacker as usize]
                    .deck
                    .as_slice()
                    .iter()
                    .enumerate()
                {
                    if matches_card_filter(
                        state.cards[c as usize].def_id,
                        CardFilter::BasicEnergyOfType(EnergyType::Darkness),
                    ) {
                        found = Some(i);
                        break;
                    }
                }
                if let Some(idx) = found {
                    let c = state.players[attacker as usize].deck.remove_at(idx).unwrap();
                    state.players[attacker as usize].active.energies.push(c);
                    attached = true;
                } else {
                    break;
                }
            }
            state.pending.push(PendingStep::ShuffleDeck { player: attacker });
            if attached {
                state.players[attacker as usize]
                    .active
                    .conditions
                    .apply(SpecialConditions::POISONED);
            }
            true
        }
        (1359, 1) => {
            let bonus = if state.players[attacker as usize]
                .active
                .conditions
                .has(SpecialConditions::POISONED)
            {
                130
            } else {
                0
            };
            state.deal_active_damage(attacker, 130 + bonus);
            true
        }
        // 1362 Pecharunt ex — Irritated Outburst: 60x opp prizes taken
        (1362, 0) => {
            let taken = PRIZE_COUNT.saturating_sub(state.players[defender as usize].prizes_left());
            state.deal_active_damage(attacker, (taken as u16).saturating_mul(60));
            true
        }
        // 1365 Copperajah — 130 (+100 & can't attack next turn)
        (1365, 0) => {
            state.deal_active_damage(attacker, 230);
            state.players[attacker as usize]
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
            true
        }
        // 1368 Fraxure — 80 + mill 1 self
        (1368, 0) => {
            state.deal_active_damage(attacker, 80);
            if let Some(c) = state.players[attacker as usize].deck.pop() {
                state.players[attacker as usize].discard.push(c);
            }
            true
        }
        // 1369 Haxorus — KO if opp Active has Special Energy; 230 + mill 3 self
        (1369, 0) => {
            if count_special_energy(state, &state.players[defender as usize].active) > 0 {
                let hp = core_query_max_hp(state, defender, SlotRef::Active);
                if state.players[defender as usize].active.damage < hp {
                    state.players[defender as usize].active.damage = hp;
                }
            }
            true
        }
        (1369, 1) => {
            state.deal_active_damage(attacker, 230);
            for _ in 0..3 {
                if let Some(c) = state.players[attacker as usize].deck.pop() {
                    state.players[attacker as usize].discard.push(c);
                }
            }
            true
        }
        // 1370 Kyurem — Trifrost: discard all Energy, 110 to 3 opp Pokémon
        (1370, 0) => {
            discard_all_energy_from_slot(state, attacker, SlotRef::Active);
            let opp_cnt = count_pokemon_in_play(state, defender).min(3);
            for _ in 0..opp_cnt {
                primitives::snipe_any_target(state, attacker, 110);
            }
            true
        }
        // 1374 Furfrou / 1481 Jirachi — 30 / 0 + Basic Energy from discard to 1 bench
        (1374, 0) => {
            state.deal_active_damage(attacker, 30);
            if state.players[attacker as usize].bench_count() > 0
                && player_has_discard_match(state, attacker, CardFilter::BasicEnergy)
            {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    SlotFilter::BenchOnly,
                    1,
                    0,
                    0,
                    false,
                );
            }
            true
        }
        (1481, 0) => {
            if state.players[attacker as usize].bench_count() > 0
                && player_has_discard_match(state, attacker, CardFilter::BasicEnergy)
            {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    SlotFilter::BenchOnly,
                    1,
                    0,
                    0,
                    false,
                );
            }
            true
        }
        // 1376 Bewear — 30 + search Basic Energy & attach to self
        (1376, 0) => {
            state.deal_active_damage(attacker, 30);
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_and_attach(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    SlotFilter::Any,
                    1,
                    true,
                );
            }
            true
        }
        // 1389 Ledian — 70 ignores W/R & effects
        (1389, 0) => {
            deal_direct_active_damage(state, attacker, 70, false, false);
            true
        }
        // 1392 Cradily — 100x Special Conditions on opp Active
        (1392, 0) => {
            let cond = state.players[defender as usize].active.conditions.0;
            let cnt = cond.count_ones() as u16;
            state.deal_active_damage(attacker, cnt.saturating_mul(100));
            true
        }
        // 1393 Carnivine — 130 - 10 per self damage counter
        (1393, 1) => {
            let c = state.players[attacker as usize].active.damage / 10;
            state.deal_active_damage(attacker, 130u16.saturating_sub(c.saturating_mul(10)));
            true
        }
        // 1394 Mow Rotom — discard Tools & Special Energy from opp Active, 30
        (1394, 0) => {
            discard_all_tools_from_slot(state, defender, SlotRef::Active);
            let mut i = 0;
            while i < state.players[defender as usize].active.energies.len() {
                let e = state.players[defender as usize].active.energies.as_slice()[i];
                if !card_def(state.cards[e as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
                {
                    let rem = state.players[defender as usize]
                        .active
                        .energies
                        .remove_at(i)
                        .unwrap();
                    state.players[defender as usize].discard.push(rem);
                } else {
                    i += 1;
                }
            }
            state.deal_active_damage(attacker, 30);
            true
        }
        // 1397 Eldegoss — shuffle self to deck, search up to 3 cards
        (1397, 0) => {
            if state.players[attacker as usize].bench_count() > 0 {
                return_slot_to_deck_and_promote_if_active(state, attacker, SlotRef::Active);
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 3, true);
            }
            true
        }
        // 1399 Dipplin — 20
        (1399, 0) => {
            state.deal_active_damage(attacker, 20);
            true
        }
        // 1400 Hydrapple ex — Syrup Storm: 30 + 30 per {G} Energy on own Pokémon
        (1400, 0) => {
            let n = count_all_own_energy_of_type(state, attacker, EnergyType::Grass);
            state.deal_active_damage(attacker, 30u16.saturating_add(n.saturating_mul(30)));
            true
        }
        // 1409 Salazzle — opp discards 1 (or 3 if evolved this turn)
        (1409, 0) => {
            let act = &state.players[attacker as usize].active;
            let cnt = if act.played_turn == state.turn && act.pokemon_stack.len() >= 2 {
                3
            } else {
                1
            };
            let actual = cnt.min(state.players[defender as usize].hand.len() as u8);
            if actual > 0 {
                state.pending.push(PendingStep::DiscardHand {
                    player: defender,
                    remaining: actual,
                });
            }
            true
        }
        // 1410 Turtonator — 50 + Burned + can't retreat
        (1410, 0) => {
            state.deal_active_damage(attacker, 50);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SpecialConditions::BURNED);
            state.players[defender as usize]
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
            true
        }
        // 1413 Cinderace ex — Garnet Volley: 180 to 1 opp Pokémon
        (1413, 1) => {
            primitives::snipe_any_target(state, attacker, 180);
            true
        }
        // 1416 Lapras ex — Larimar Rain: look top 20, attach Energy, shuffle rest
        (1416, 1) => {
            let look = state.players[attacker as usize].deck.len().min(20);
            let mut others = [0u8; 20];
            let mut o_len = 0usize;
            for _ in 0..look {
                if let Some(c) = state.players[attacker as usize].deck.pop() {
                    if card_def(state.cards[c as usize].def_id).kind == CardKind::Energy {
                        state.players[attacker as usize].active.energies.push(c);
                    } else {
                        others[o_len] = c;
                        o_len += 1;
                    }
                }
            }
            for i in 0..o_len {
                state.players[attacker as usize].deck.push(others[i]);
            }
            state.pending.push(PendingStep::ShuffleDeck { player: attacker });
            true
        }
        // 1420 Lumineon — 20 + draw up to 6
        (1420, 0) => {
            state.deal_active_damage(attacker, 20);
            primitives::draw_up_to(state, attacker, 6);
            true
        }
        // 1426 Crabominable — 250
        (1426, 0) => {
            state.deal_active_damage(attacker, 250);
            let _ = CARD_KOFU;
            true
        }
        // 1428 Drednaw — 80 + 80 if opp Active damaged
        (1428, 0) => {
            let bonus = if state.players[defender as usize].active.damage > 0 {
                80
            } else {
                0
            };
            state.deal_active_damage(attacker, 80 + bonus);
            true
        }
        // 1429 Veluza — 110 Shred
        (1429, 0) => {
            deal_direct_active_damage(state, attacker, 110, true, false);
            true
        }
        // 1433 Lanturn — Confused (80)
        (1433, 0) => {
            state.players[defender as usize]
                .active
                .conditions
                .apply(SpecialConditions::CONFUSED);
            true
        }
        // 1434 Joltik — Jolting Charge: search up to 2 Basic {G} + 2 Basic {L}
        (1434, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                let mask = (1u16 << (EnergyType::Grass as u8))
                    | (1u16 << (EnergyType::Lightning as u8));
                primitives::search_deck_and_attach(
                    state,
                    attacker,
                    CardFilter::BasicEnergyMask(mask),
                    SlotFilter::Any,
                    4,
                    true,
                );
            }
            true
        }
        // 1435 Galvantula ex — Charged Web (110 + 110 vs ex/V) & Fulgurite (180 + discard all + Item Lock)
        (1435, 0) => {
            let bonus = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| {
                    if card_def(state.cards[id as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_RULE_BOX)
                    {
                        110
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            state.deal_active_damage(attacker, 110 + bonus);
            true
        }
        (1435, 1) => {
            state.deal_active_damage(attacker, 180);
            discard_all_energy_from_slot(state, attacker, SlotRef::Active);
            primitives::apply_item_lock_next_turn(state, attacker, def_id);
            true
        }
        // 1436 Charjabug — search up to 3 Basic to bench
        (1436, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 3, true);
            }
            true
        }
        // 1437 Vikavolt — 90 + switch to bench {L}
        (1437, 0) => {
            state.deal_active_damage(attacker, 90);
            if state.players[attacker as usize].bench_count() > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        // 1438 Togedemaru — 30 + Paralyze if 1 prize left
        (1438, 0) => {
            state.deal_active_damage(attacker, 30);
            if state.players[attacker as usize].prizes_left() == 1 {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SpecialConditions::PARALYZED);
            }
            true
        }
        // 1440 Pawmi — 20 to 1 opp Pokémon
        (1440, 0) => {
            primitives::snipe_any_target(state, attacker, 20);
            true
        }
        // 1441 Slowpoke — 1 Pokémon from discard to hand
        (1441, 0) => {
            if player_has_discard_match(state, attacker, CardFilter::AnyPokemon) {
                primitives::recover_from_discard_to_hand(
                    state,
                    attacker,
                    CardFilter::AnyPokemon,
                    1,
                    false,
                );
            }
            true
        }
        // 1445 Drifblim — 50x Drifloon/Drifblim in play + 30 to each
        (1445, 0) => {
            let blim_nid = card_def(def_id).name_id;
            let loon_nid = card_def(1444).name_id;
            let cnt = count_name_in_play(state, attacker, blim_nid)
                + count_name_in_play(state, attacker, loon_nid);
            state.deal_active_damage(attacker, cnt.saturating_mul(50));
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if let Some(top) = get_slot(state, attacker, sref).top_card() {
                    let nid = card_def(state.cards[top as usize].def_id).name_id;
                    if nid == blim_nid || nid == loon_nid {
                        snipe_slot_put_damage(state, attacker, attacker, sref, 30);
                    }
                }
            }
            true
        }
        // 1446 Comfey — each player draws 3
        (1446, 0) => {
            primitives::draw_cards(state, defender, 3);
            primitives::draw_cards(state, attacker, 3);
            true
        }
        // 1449 Fidough — search Basic to bench
        (1449, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            }
            true
        }
        // 1454 Iron Boulder — 170 if equal hand size
        (1454, 0) => {
            if state.players[attacker as usize].hand.len()
                == state.players[defender as usize].hand.len()
            {
                state.deal_active_damage(attacker, 170);
            }
            true
        }
        // 1456 Marowak — -40 damage taken; 60 + 120 if Cubone on bench damaged
        (1456, 0) => {
            state.players[defender as usize]
                .active
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::AttackDamageBonus(-40),
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
        (1456, 1) => {
            let cubone_nid = card_def(1455).name_id;
            let has_dmg_cubone = (0..MAX_BENCH).any(|b| {
                let sl = &state.players[attacker as usize].bench[b];
                sl.damage > 0
                    && sl
                        .top_card()
                        .map(|id| card_def(state.cards[id as usize].def_id).name_id == cubone_nid)
                        .unwrap_or(false)
            });
            state.deal_active_damage(attacker, if has_dmg_cubone { 180 } else { 60 });
            true
        }
        // 1458 Rhydon / 1459 Rhyperior — 80/180 + discard opp Active Energy
        (1458, 0) => {
            state.deal_active_damage(attacker, 80);
            if state.rng.flip_coin() {
                discard_n_energy_from_slot(state, defender, SlotRef::Active, 1);
            }
            true
        }
        (1459, 0) => {
            state.deal_active_damage(attacker, 180);
            discard_n_energy_from_slot(state, defender, SlotRef::Active, 1);
            true
        }
        // 1463 Medicham ex — Chi-Atsu (HP to 50) & Yoga Kick (190 ignores W/R)
        (1463, 0) => {
            let max_hp = core_query_max_hp(state, defender, SlotRef::Active);
            let target = max_hp.saturating_sub(50);
            if state.players[defender as usize].active.damage < target {
                state.players[defender as usize].active.damage = target;
            }
            true
        }
        (1463, 1) => {
            deal_direct_active_damage(state, attacker, 190, false, true);
            true
        }
        // 1466 Mienfoo — 10 + discard random card from opp hand
        (1466, 0) => {
            state.deal_active_damage(attacker, 10);
            if !state.players[defender as usize].hand.is_empty() {
                let r = state.rng.gen_range(state.players[defender as usize].hand.len());
                let c = state.players[defender as usize].hand.remove_at(r).unwrap();
                state.players[defender as usize].discard.push(c);
            }
            true
        }
        // 1467 Mienshao — 30 + 60 if opp hand <= 5
        (1467, 0) => {
            let bonus = if state.players[defender as usize].hand.len() <= 5 {
                60
            } else {
                0
            };
            state.deal_active_damage(attacker, 30 + bonus);
            true
        }
        // 1469 Diancie — 40x Special Energy on opp Pokémon
        (1469, 0) => {
            let n = count_all_opp_special_energy(state, defender);
            state.deal_active_damage(attacker, n.saturating_mul(40));
            true
        }
        // 1471 Falinks — search up to 2 Basic to bench; 30
        (1471, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            }
            true
        }
        // 1473 Koraidon — 50 + 70 if opp Active is ex
        (1473, 0) => {
            let bonus = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| {
                    if card_def(state.cards[id as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_EX)
                    {
                        70
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            state.deal_active_damage(attacker, 50 + bonus);
            true
        }
        // 1475 Swalot — 10 + 160 if more Energy than opp Active
        (1475, 0) => {
            let bonus = if state.players[attacker as usize].active.energies.len()
                > state.players[defender as usize].active.energies.len()
            {
                160
            } else {
                0
            };
            state.deal_active_damage(attacker, 10 + bonus);
            true
        }
        // 1476 Pangoro — gust; 160 + self Confused
        (1476, 0) => {
            if state.players[defender as usize].bench_count() > 0 {
                primitives::gust_switch_opponent(state, attacker);
            }
            true
        }
        (1476, 1) => {
            state.deal_active_damage(attacker, 160);
            state.players[attacker as usize]
                .active
                .conditions
                .apply(SpecialConditions::CONFUSED);
            true
        }
        // 1479 Grimmsnarl — opp switches, 160 to new Active
        (1479, 0) => {
            if state.players[defender as usize].bench_count() > 0 {
                state.pending.push(PendingStep::DealAccumulatedDamage {
                    attacker,
                    base: 160,
                    per_count: 0,
                });
                state.pending.push(PendingStep::GustSwitch {
                    chooser: defender,
                    target_player: defender,
                });
            }
            true
        }
        // 1484 Klinklang — 130, discard all Energy
        (1484, 0) => {
            state.deal_active_damage(attacker, 130);
            discard_all_energy_from_slot(state, attacker, SlotRef::Active);
            true
        }
        // 1486 Meltan — search Tool to hand
        (1486, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Tool, 1, true);
            }
            true
        }
        // 1487 Melmetal — discard Tools from self, if any deal 250
        (1487, 1) => {
            if discard_all_tools_from_slot(state, attacker, SlotRef::Active) > 0 {
                state.deal_active_damage(attacker, 250);
            }
            true
        }
        // 1494 Raging Bolt — 30x own Energy to 1 opp Pokémon
        (1494, 0) => {
            let n = state.players[attacker as usize].active.energies.len() as u16;
            if n > 0 {
                primitives::snipe_any_target(state, attacker, n.saturating_mul(30));
            }
            true
        }
        // 1495 Tauros — 70 + coin flip discard opp Active Energy
        (1495, 0) => {
            state.deal_active_damage(attacker, 70);
            if state.rng.flip_coin() {
                discard_n_energy_from_slot(state, defender, SlotRef::Active, 1);
            }
            true
        }
        // 1496 Eevee / 1530 Scatterbug — search Basic to bench
        (1496, 0) | (1530, 0) => {
            if !state.players[attacker as usize].deck.is_empty()
                && state.players[attacker as usize].first_empty_bench().is_some()
            {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            }
            true
        }
        // 1500 Purugly — 80 + coin flip prevent damage/effects
        (1500, 0) => {
            state.deal_active_damage(attacker, 80);
            if state.rng.flip_coin() {
                state.players[attacker as usize]
                    .active
                    .modifiers
                    .push(TimedModifier {
                        kind: ModifierKind::PreventAttackDamageNextTurn,
                        expiry: Expiry::UntilLeaveActiveOrEvolve {
                            player: defender,
                            turns_remaining: 1,
                        },
                        source_card: def_id,
                    });
            }
            true
        }
        // 1501 Fan Rotom — 70 only if Stadium in play
        (1501, 0) => {
            if state.stadium.is_some() {
                state.deal_active_damage(attacker, 70);
            }
            true
        }
        // 1504 Fletchling — 10 + opp switches
        (1504, 0) => {
            state.deal_active_damage(attacker, 10);
            if state.players[defender as usize].bench_count() > 0 {
                state.pending.push(PendingStep::GustSwitch {
                    chooser: defender,
                    target_player: defender,
                });
            }
            true
        }
        // 1506 Talonflame — 110 + 110 if opp Active retreat >= 2
        (1506, 0) => {
            let rc = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| card_def(state.cards[id as usize].def_id).retreat_cost)
                .unwrap_or(0);
            state.deal_active_damage(attacker, if rc >= 2 { 220 } else { 110 });
            true
        }
        // 1507 Wooloo / 1508 Dubwool — 30/70 + discard Stadium
        (1507, 0) => {
            state.deal_active_damage(attacker, 30);
            discard_stadium_in_play(state);
            true
        }
        (1508, 0) => {
            state.deal_active_damage(attacker, 70);
            discard_stadium_in_play(state);
            true
        }
        // 1511 Terapagos ex — Unified Beatdown (30x bench, not P2 turn 1) & Crown Opal (180)
        (1511, 0) => {
            if state.turn == 2 && attacker != state.first_player {
                return true;
            }
            let b = state.players[attacker as usize].bench_count() as u16;
            state.deal_active_damage(attacker, b.saturating_mul(30));
            true
        }
        (1511, 1) => {
            state.deal_active_damage(attacker, 180);
            true
        }
        // 1528 Exeggutor — 60x coin flip per Energy on both Active
        (1528, 0) => {
            let n = state.players[attacker as usize].active.energies.len()
                + state.players[defender as usize].active.energies.len();
            let mut heads = 0u16;
            for _ in 0..n {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            state.deal_active_damage(attacker, heads.saturating_mul(60));
            true
        }
        // 1534 Shiinotic — 60 + 30x flip until tails
        (1534, 0) => {
            let mut heads = 0u16;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            state.deal_active_damage(attacker, 60u16.saturating_add(heads.saturating_mul(30)));
            true
        }
        // 1535 Dhelmise — up to 2 Pokémon from discard; discard opp Tools + 80
        (1535, 0) => {
            if player_has_discard_match(state, attacker, CardFilter::AnyPokemon) {
                primitives::recover_from_discard_to_hand(
                    state,
                    attacker,
                    CardFilter::AnyPokemon,
                    2,
                    true,
                );
            }
            true
        }
        (1535, 1) => {
            discard_all_tools_from_slot(state, defender, SlotRef::Active);
            state.deal_active_damage(attacker, 80);
            true
        }
        // 1536 Zarude — 80 (+80 & put all Energy in hand)
        (1536, 1) => {
            let has_e = !state.players[attacker as usize].active.energies.is_empty();
            if has_e {
                state.deal_active_damage(attacker, 160);
                while let Some(e) = state.players[attacker as usize].active.energies.pop() {
                    state.players[attacker as usize].hand.push(e);
                }
            } else {
                state.deal_active_damage(attacker, 80);
            }
            true
        }
        // 1539 Rabsca — 40 + 200 if <= 3 cards in deck
        (1539, 1) => {
            let bonus = if state.players[attacker as usize].deck.len() <= 3 {
                200
            } else {
                0
            };
            state.deal_active_damage(attacker, 40 + bonus);
            true
        }
        // 1540 Wo-Chien — 20 (+120 to 2 opp bench if <=3 in deck); 130 + mill 3 self
        (1540, 0) => {
            state.deal_active_damage(attacker, 20);
            if state.players[attacker as usize].deck.len() <= 3 {
                let mut hits = 0u8;
                for b in 0..MAX_BENCH {
                    if hits >= 2 {
                        break;
                    }
                    if !state.players[defender as usize].bench[b].is_empty() {
                        snipe_slot_put_damage(
                            state,
                            attacker,
                            defender,
                            SlotRef::Bench(b as u8),
                            120,
                        );
                        hits += 1;
                    }
                }
            }
            true
        }
        (1540, 1) => {
            state.deal_active_damage(attacker, 130);
            for _ in 0..3 {
                if let Some(c) = state.players[attacker as usize].deck.pop() {
                    state.players[attacker as usize].discard.push(c);
                }
            }
            true
        }
        // 1543 Paldean Tauros — 90 + 90 if Stage 1
        (1543, 1) => {
            let is_s1 = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| card_def(state.cards[id as usize].def_id).stage == Stage::Stage1)
                .unwrap_or(false);
            state.deal_active_damage(attacker, if is_s1 { 180 } else { 90 });
            true
        }
        // 1544 Ho-Oh — 100 + 100 if Tera on bench
        (1544, 1) => {
            let has_tera = (0..MAX_BENCH).any(|b| {
                state.players[attacker as usize].bench[b]
                    .top_card()
                    .map(|id| {
                        card_def(state.cards[id as usize].def_id)
                            .flags
                            .contains(CardFlags::IS_TERA)
                    })
                    .unwrap_or(false)
            });
            state.deal_active_damage(attacker, if has_tera { 200 } else { 100 });
            true
        }
        // 1545 Castform Sunny Form — 50, move all Energy to 1 bench
        (1545, 1) => {
            state.deal_active_damage(attacker, 50);
            if let Some(b) = first_occupied_bench(state, attacker) {
                while let Some(e) = state.players[attacker as usize].active.energies.pop() {
                    state.players[attacker as usize].bench[b as usize]
                        .energies
                        .push(e);
                }
            }
            true
        }
        // 1550 Volcarona — 30 + heal same
        (1550, 0) => {
            let before = state.players[defender as usize].active.damage;
            state.deal_active_damage(attacker, 30);
            let dealt = state.players[defender as usize]
                .active
                .damage
                .saturating_sub(before);
            heal_slot(state, attacker, SlotRef::Active, dealt);
            true
        }
        // 1551 Oricorio — up to 2 Basic Energy from discard to 1 bench
        (1551, 0) => {
            if state.players[attacker as usize].bench_count() > 0
                && player_has_discard_match(state, attacker, CardFilter::BasicEnergy)
            {
                primitives::accelerate_energy_from_discard(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    SlotFilter::BenchOnly,
                    2,
                    0,
                    0,
                    true,
                );
            }
            true
        }
        // 1553 Centiskorch — 130 + 30 to each own bench
        (1553, 0) => {
            state.deal_active_damage(attacker, 130);
            for b in 0..MAX_BENCH {
                snipe_slot_put_damage(state, attacker, attacker, SlotRef::Bench(b as u8), 30);
            }
            true
        }
        // 1556 Skeledirge — 60 + 20 per bench (both)
        (1556, 0) => {
            let cnt = (state.players[attacker as usize].bench_count()
                + state.players[defender as usize].bench_count()) as u16;
            state.deal_active_damage(attacker, 60u16.saturating_add(cnt.saturating_mul(20)));
            true
        }
        // 1559 Armarouge — discard all {R} Energy, 180 to 1 opp bench
        (1559, 1) => {
            discard_n_energy_of_type_from_slot(
                state,
                attacker,
                SlotRef::Active,
                EnergyType::Fire,
                60,
            );
            if let Some(b) = first_occupied_bench(state, defender) {
                snipe_slot_put_damage(state, attacker, defender, SlotRef::Bench(b), 180);
            }
            true
        }
        // 1560 Ceruledge — discard all Special Energy from all opp Pokémon
        (1560, 0) => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let mut i = 0;
                while i < get_slot(state, defender, sref).energies.len() {
                    let e = get_slot(state, defender, sref).energies.as_slice()[i];
                    if !card_def(state.cards[e as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_BASIC_ENERGY)
                    {
                        let rem = get_slot_mut(state, defender, sref)
                            .energies
                            .remove_at(i)
                            .unwrap();
                        state.players[defender as usize].discard.push(rem);
                    } else {
                        i += 1;
                    }
                }
            }
            true
        }
        // 1561 Ceruledge ex — Abyssal Flames (30 + 20 per Energy in discard) & Raging Amethyst (280 + discard all)
        (1561, 0) => {
            let mut cnt = 0u16;
            for &c in state.players[attacker as usize].discard.as_slice() {
                if card_def(state.cards[c as usize].def_id).kind == CardKind::Energy {
                    cnt += 1;
                }
            }
            state.deal_active_damage(attacker, 30u16.saturating_add(cnt.saturating_mul(20)));
            true
        }
        (1561, 1) => {
            state.deal_active_damage(attacker, 280);
            discard_all_energy_from_slot(state, attacker, SlotRef::Active);
            true
        }
        // 1563 Gouging Fire — 100 + 70 if opp prizes <= 4
        (1563, 1) => {
            let bonus = if state.players[defender as usize].prizes_left() <= 4 {
                70
            } else {
                0
            };
            state.deal_active_damage(attacker, 100 + bonus);
            true
        }
        // 1564 Paldean Tauros — 30 + put 2 Energy from opp Stage 2 Active to hand
        (1564, 0) => {
            state.deal_active_damage(attacker, 30);
            let is_s2 = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| card_def(state.cards[id as usize].def_id).stage == Stage::Stage2)
                .unwrap_or(false);
            if is_s2 {
                for _ in 0..2 {
                    if let Some(e) = state.players[defender as usize].active.energies.pop() {
                        state.players[defender as usize].hand.push(e);
                    }
                }
            }
            true
        }
        // 1565 Mantine — 50 to 1 opp Pokémon
        (1565, 1) => {
            primitives::snipe_any_target(state, attacker, 50);
            true
        }
        // 1572 Cryogonal — search 1 Pokémon to hand
        (1572, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 1, true);
            }
            true
        }
        // 1573 Black Kyurem ex — 90 + Paralyzed if opp Active is {N}
        (1573, 0) => {
            state.deal_active_damage(attacker, 90);
            if let Some(top) = state.players[defender as usize].active.top_card() {
                if card_def(state.cards[top as usize].def_id).energy_type == EnergyType::Dragon {
                    state.players[defender as usize]
                        .active
                        .conditions
                        .apply(SpecialConditions::PARALYZED);
                }
            }
            true
        }
        // 1580 Iron Bundle — 200 - 50 per {C} in opp Active retreat cost
        (1580, 0) => {
            let rc = state.players[defender as usize]
                .active
                .top_card()
                .map(|id| card_def(state.cards[id as usize].def_id).retreat_cost as u16)
                .unwrap_or(0);
            state.deal_active_damage(attacker, 200u16.saturating_sub(rc.saturating_mul(50)));
            true
        }
        // 1581 Chien-Pao — 120 + put 1 Energy in hand
        (1581, 0) => {
            state.deal_active_damage(attacker, 120);
            if let Some(e) = state.players[attacker as usize].active.energies.pop() {
                state.players[attacker as usize].hand.push(e);
            }
            true
        }
        // 1585 Magnezone — 80 + Confused + can't retreat
        (1585, 0) => {
            state.deal_active_damage(attacker, 80);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SpecialConditions::CONFUSED);
            state.players[defender as usize]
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
            true
        }
        // 1586 Rotom — discard opp hand Items & Tools; 20x opp Active Energy
        (1586, 0) => {
            let mut i = 0;
            while i < state.players[defender as usize].hand.len() {
                let c = state.players[defender as usize].hand.as_slice()[i];
                let d = state.cards[c as usize].def_id;
                if matches_card_filter(d, CardFilter::Item)
                    || matches_card_filter(d, CardFilter::Tool)
                {
                    let rem = state.players[defender as usize].hand.remove_at(i).unwrap();
                    state.players[defender as usize].discard.push(rem);
                } else {
                    i += 1;
                }
            }
            true
        }
        (1586, 1) => {
            let n = state.players[defender as usize].active.energies.len() as u16;
            state.deal_active_damage(attacker, n.saturating_mul(20));
            true
        }
        // 1589 Stunfisk — 50 + coin flip Paralyze & discard Energy
        (1589, 0) => {
            state.deal_active_damage(attacker, 50);
            if state.rng.flip_coin() {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SpecialConditions::PARALYZED);
                discard_n_energy_from_slot(state, defender, SlotRef::Active, 1);
            }
            true
        }
        // 1590 Tapu Koko — search up to 2 Pokémon; 90 + 90 if more prizes left
        (1590, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 2, true);
            }
            true
        }
        (1590, 1) => {
            let bonus = if state.players[attacker as usize].prizes_left()
                > state.players[defender as usize].prizes_left()
            {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, 90 + bonus);
            true
        }
        // 1592 Kilowattrel — 160 + move all Energy to bench
        (1592, 1) => {
            state.deal_active_damage(attacker, 160);
            if let Some(b) = first_occupied_bench(state, attacker) {
                while let Some(e) = state.players[attacker as usize].active.energies.pop() {
                    state.players[attacker as usize].bench[b as usize]
                        .energies
                        .push(e);
                }
            }
            true
        }
        // 1593 Kilowattrel ex — switch self + attach up to 2 Basic {L} from hand; 40 + 40 per {L}
        (1593, 0) => {
            if state.players[attacker as usize].bench_count() > 0 {
                primitives::switch_self(state, attacker);
            }
            for _ in 0..2 {
                if !attach_first_basic_energy_from_hand(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                    SlotRef::Active,
                ) {
                    break;
                }
            }
            true
        }
        (1593, 1) => {
            let n = count_energy_of_type(
                state,
                &state.players[attacker as usize].active,
                EnergyType::Lightning,
            );
            state.deal_active_damage(attacker, 40u16.saturating_add(n.saturating_mul(40)));
            true
        }
        _ => false,
    }
}

// ============================================================================
// Unexpressible / Deferred Mechanics (TODO(engine))
// ============================================================================
// TODO(engine):
// - On-KO triggered abilities (Cofagrigus ex 846, Gourgeist 848, Munkidori ex 1360) and
//   retaliation abilities on taking attack damage (Maushold ex 925, Iron Jugulis 1135,
//   Heatran 1279, Orthworm ex 1493, Bruxish 1574, Iron Boulder ex 1095).
// - Attack-cost reduction / alternate-cost passives (Incineroar ex 1030, Bloodmoon Ursaluna ex 1297,
//   Kyurem 1370, Crabominable 1426, Veluza 1429, Azumarill 1599, Conkeldurr 1261, Iron Jugulis 928)
//   and opponent attack-cost increase (Espathra ex 954, Rillaboom 1172).
// - Opponent retreat-cost increase (Ariados 1161, Rillaboom 1172).
// - Attack-copying / Trainer-copying attacks (Clefable 1235, Mime Jr. 969, Mr. Mime 1059, Slowking 1442).
// - Active-slot ability locks (Flutter Mane 1074), damage-prevention passives (Aegislash 904,
//   Farigiraf ex 1104, Cornerstone Mask Ogerpon ex 1268, Drednaw 1428, Milotic ex 1567,
//   Poltchageist 1176, Resolute Heart Pikachu ex 1582, Exoskeleton/Thicket/Soft Wool/Solid Body
//   flat -30, Curly Wall Bouffalant 1502, Stellar Veil Jirachi 896).
// - Dual-typing abilities (Iron Treads 1114, Scovillain ex 1562) and previous-evolution attack
//   access (Relicanth 1080 Memory Dive) and Festival Lead double-attack (1174/1200/1245).
// - Extra prize-taking modifiers (Iron Hands ex 840 Amp You Very Much, Togekiss 1597, Ribombee 1072).
// - Between-turns Checkup ability damage (Froslass 1209 Freezing Shroud) & end-of-turn
//   mandatory mill (Great Tusk ex 981 Quaking Demolition).
// - Delayed end-of-next-turn KO / damage (Grapploct 980, Pinsir 1159, Glaceon 1210).
// - Interactive Trainer-only deck search (Noctowl 1498 Jewel Seeker), deck-to-discard search
//   (Drilbur 1081), deck-to-Tool attach (Farfetch'd 1288), and interactive Energy movement
//   between slots (Blissey ex 1290 Happy Switch, Delcatty 1127).
