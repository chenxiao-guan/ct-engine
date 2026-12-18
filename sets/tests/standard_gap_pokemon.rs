//! Boundary tests for the second gap batch: Gengar (PAF), Sawsbuck (TEF),
//! Noctowl (SCR) and Amulet of Hope (SSP).

use ct_core::action::Action;
use ct_core::cards::{AttackCostModifier, CARD_FIRE_ENERGY, CARD_GRASS_ENERGY, card_def, script_hooks};
use ct_core::effect::can_play_trainer;
use ct_core::pending::{
    CardFilter, OpponentHandDest, OptionPurpose, PendingStep, SearchDest, SlotFilter,
    SlotPurpose,
};
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{CardDefId, SlotRef, SpecialConditions as SC};
use ct_sets::generated_cards::{
    CARD_CHARMANDER_OBF, CARD_CHARIZARD_EX_OBF, CARD_DRAGAPULT_EX_TWM, CARD_PIDGEY_OBF,
    CARD_TEAL_MASK_OGERPON_EX_TWM,
};
use ct_sets::init_standard;

const CARD_GENGAR_PAF: CardDefId = 984;
const CARD_SAWSBUCK_TEF: CardDefId = 1013;
const CARD_NOCTOWL_SCR: CardDefId = 1498;
const CARD_AMULET_OF_HOPE: CardDefId = 1687;
const CARD_LEGENDARY_TRENCH: CardDefId = 3061;
const CARD_WHIMSICOTT_TEF: CardDefId = 1011;
const CARD_MINUN: CardDefId = 831;
const CARD_PLUSLE: CardDefId = 830;
const CARD_MAGEARNA: CardDefId = 1878;
const CARD_CALAMITOUS_SNOWY_MOUNTAIN: CardDefId = 554;
const CARD_FARIGIRAF_EX: CardDefId = 1104;
const CARD_SYLVEON_PRE: CardDefId = 1736;
const CARD_MILOTIC_EX_SSP: CardDefId = 1567;
const CARD_CARRACOSTA_BLK: CardDefId = 2129;
const CARD_METAPOD_JTG: CardDefId = 1773;
const CARD_ROGGENROLA_WHT: CardDefId = 2235;
const CARD_JET_ENERGY: CardDefId = 570;
const CARD_LEFTOVERS: CardDefId = 181;
const CARD_PERILOUS_JUNGLE: CardDefId = 1150;
const CARD_FROSLAKE: CardDefId = 1209;
const CARD_MAGMORTAR: CardDefId = 1792;
const CARD_LUXURIOUS_CAPE: CardDefId = 936;
const CARD_DELUXE_BOMB: CardDefId = 1517;
const CARD_AMARYS: CardDefId = 1764;
const CARD_LEAGUE_HQ: CardDefId = 766;
const CARD_NIGHTTIME_MINE: CardDefId = 2710;
const CARD_COUNTER_GAIN: CardDefId = 1694;
const CARD_ESPATHRA_EX: CardDefId = 954;
const CARD_INCINEROAR_EX: CardDefId = 1030;
const CARD_BLOODMOON: CardDefId = 1297;
const CARD_AZUMARILL: CardDefId = 1599;
const CARD_NOIVERN: CardDefId = 1899;
const CARD_LYCANROC: CardDefId = 1856;
const CARD_ETHANS_QUILAVA: CardDefId = 1958;
const CARD_ARVENS_GREEDENT: CardDefId = 2084;
const CARD_TYRANITAR: CardDefId = 1866;
const CARD_SPIKY_ENERGY: CardDefId = 1926;
const CARD_ETHANS_ADVENTURE: CardDefId = 2090;
const CARD_ARVENS_SANDWICH: CardDefId = 2086;
const CARD_ULTRA_BALL: CardDefId = 378;
const CARD_MAUSHOLD_EX: CardDefId = 925;
const CARD_ROSELIA: CardDefId = 1004;
const CARD_ROSERADE: CardDefId = 1005;
const CARD_IRON_JUGULIS: CardDefId = 1135;
const CARD_ORTHWORM_EX: CardDefId = 1493;
const CARD_BRUXISH: CardDefId = 1574;
const CARD_MARACTUS_JTG: CardDefId = 1779;
const CARD_MARACTUS_BLK: CardDefId = 2114;
const CARD_TANDEMAUS: CardDefId = 923;
const CARD_METAL_ENERGY: CardDefId = 18;
const CARD_TURTWIG: CardDefId = 1006;
const CARD_BOUFFALANT: CardDefId = 1502;
const CARD_CETITAN: CardDefId = 1579;
const CARD_BRONZONG: CardDefId = 1749;
const CARD_FURFROU: CardDefId = 1760;
const CARD_STEVENS_CARBINK: CardDefId = 2011;
const CARD_MUDSDALE: CardDefId = 2033;
const CARD_KLINKLANG: CardDefId = 2169;
const CARD_STEVENS_METANG: CardDefId = 2069;
const CARD_HYDREIGON_EX: CardDefId = 2256;
const CARD_MUNKIDORI_EX: CardDefId = 1360;
const CARD_BRIAR: CardDefId = 1515;
const CARD_ANTHEA: CardDefId = 2707;
const CARD_HUNTAIL: CardDefId = 1980;
const CARD_PECHARUNT_EX: CardDefId = 1362;
const CARD_NS_ZOROARK_EX: CardDefId = 1869;
const CARD_WATER_ENERGY: CardDefId = 1;
const CARD_MILTANK_PAR: CardDefId = 917;
const CARD_ETHANS_TYPHLOSION: CardDefId = 1959;
const CARD_HOPS_SNORLAX_JTG: CardDefId = 1888;
const CARD_EEVEE_TWM: CardDefId = 1291;
const CARD_VAPOREON: CardDefId = 152;
const CARD_VIVILLON: CardDefId = 1532;
const CARD_PIDOVE_TEF: CardDefId = 1129;
const CARD_UNFEZANT: CardDefId = 1131;
const CARD_ELECTIVIRE: CardDefId = 1431;
const CARD_WALREIN: CardDefId = 1570;
const CARD_RILLABOOM: CardDefId = 1172;
const CARD_SLAKING_EX: CardDefId = 1672;
const CARD_THIEVUL: CardDefId = 890;
const CARD_LICKITUNG: CardDefId = 1120;
const CARD_MANDIBUZZ: CardDefId = 2253;
const CARD_LILLIES_RIBOMBEE: CardDefId = 2345;
const CARD_GOURGEIST: CardDefId = 848;
const CARD_CURSED_DUSTER: CardDefId = 931;
const CARD_PIKACHU_EX: CardDefId = 1582;
const CARD_CRUSTLE: CardDefId = 2158;
const CARD_MIRAIDON: CardDefId = 1594;
const CARD_GARGANACL_EX: CardDefId = 1472;
const CARD_HOOTHOOT: CardDefId = 1753;
const CARD_RIBOMBEE: CardDefId = 1072;
const CARD_TOGEKISS: CardDefId = 1597;
const CARD_RISKY_RUINS: CardDefId = 2494;
const CARD_DRILBUR: CardDefId = 1081;
const CARD_GRAPPLOCT: CardDefId = 980;
const CARD_PINSIR: CardDefId = 1159;
const CARD_GLACEON_TWM: CardDefId = 1210;
const CARD_GLACEON_PRSV: CardDefId = 2335;
const CARD_ROCKETS_GRIMER: CardDefId = 2048;
const CARD_TM_CORE_MEMORY: CardDefId = 2785;
const CARD_TM_MEGA_CAP: CardDefId = 3062;
const CARD_MEGA_ZYGARDE_EX: CardDefId = 2762;
const CARD_FERALIGATR: CardDefId = 1037;
const CARD_WEEZING: CardDefId = 1863;
const CARD_MILTANK_PRE: CardDefId = 1754;
const CARD_AARUNE: CardDefId = 3055;
const CARD_ADVENTURE_LANTERN: CardDefId = 3056;
const CARD_IRON_VALIANT: CardDefId = 859;
const CARD_MAGCARGO: CardDefId = 1025;
const CARD_DIALGA: CardDefId = 1660;
const CARD_DOTTLER: CardDefId = 2013;
const CARD_GOTHORITA: CardDefId = 2231;
const CARD_CHINCHOU: CardDefId = 963;
const CARD_SEAKING: CardDefId = 1727;
const CARD_FESTIVAL_GROUNDS: CardDefId = 1305;
const CARD_PROTECTIVE_GOGGLES: CardDefId = 182;
const CARD_ORANGURU: CardDefId = 1681;
const CARD_ZAMAZENTA: CardDefId = 2071;
const CARD_POLTCHAGEIST: CardDefId = 1176;
const CARD_ROCKETS_KOFFING: CardDefId = 2050;
const CARD_BATTLE_CAGE: CardDefId = 2582;
const CARD_GENESECT: CardDefId = 1363;
const CARD_ALCREMIE: CardDefId = 1448;
const CARD_ACE_SPEC_DRUM: CardDefId = 1136;
const CARD_POWERGLASS: CardDefId = 1386;
const CARD_HANDHELD_FAN: CardDefId = 1306;
const CARD_GASTRODON: CardDefId = 1632;
const CARD_INKAY: CardDefId = 1356;
const CARD_CHARIZARD_EX: CardDefId = 24;
const CARD_WATCHOG: CardDefId = 2262;
const CARD_EXEGGCUTE: CardDefId = 1526;
const CARD_EEVEE_EX: CardDefId = 1751;
const CARD_VAPOREON_EX: CardDefId = 1728;
const CARD_CLEFABLE: CardDefId = 1235;
const CARD_ZOROARK: CardDefId = 2251;
const CARD_MIMIKYU: CardDefId = 2012;
const CARD_SUDOWOODO: CardDefId = 2018;
const CARD_SLOWKING: CardDefId = 1442;
const CARD_TERA_OGERPON: CardDefId = 1181;
const CARD_HYPNO: CardDefId = 1340;
const CARD_CHARMELEON: CardDefId = 955;
const CARD_SABLEYE: CardDefId = 1103;
const CARD_TATE_AND_LIZA: CardDefId = 3064;
const CARD_LEGENDARY_PYRODUCT: CardDefId = 3059;
const CARD_DIZZYING_VALLEY: CardDefId = 2585;
const CARD_LILLIES_RIBOMBEE_DRI: CardDefId = 1838;
const CARD_ROCKETS_AMPHAROS: CardDefId = 1999;
const CARD_PANGORO: CardDefId = 1870;
const CARD_ILLUMISE: CardDefId = 1166;
const CARD_TM_FLUORITE: CardDefId = 1713;
const CARD_OGRES_MASK: CardDefId = 1315;
const CARD_TRANSFORMATION_TOME: CardDefId = 2879;
const CARD_PALAFIN: CardDefId = 1216;
const CARD_PALAFIN_EX: CardDefId = 1217;
const CARD_PALAFIN_OBF_62: CardDefId = 637;
const CARD_OGERPON_EX: CardDefId = 1181;
const CARD_FEZANDIPITI: CardDefId = 1252;
const CARD_TM_EVOLUTION: CardDefId = 948;
const CARD_CHARMANDER: CardDefId = 22;
const CARD_CHARMELEON_EVO: CardDefId = 955;
const CARD_DELCATTY: CardDefId = 1127;
const CARD_ZINNIAS_TRUST: CardDefId = 3065;
const CARD_ESPURR: CardDefId = 1609;
const CARD_PIDOVE: CardDefId = 2177;
const CARD_YANMA: CardDefId = 2347;
const CARD_BLIPBUG: CardDefId = 1941;
const CARD_TYME: CardDefId = 1715;
const CARD_MILOTIC: CardDefId = 1206;
const CARD_SCOVILLAIN_EX: CardDefId = 1562;
const CARD_CHARMELEON_EFFECT: CardDefId = 955;
const CARD_EEVEE: CardDefId = 1373;
const CARD_PERSIAN_EX: CardDefId = 2075;
const CARD_MIME_JR: CardDefId = 969;
const CARD_MR_MIME: CardDefId = 1059;
const CARD_RELICANTH: CardDefId = 1080;
const CARD_PATROL_CAP: CardDefId = 765;
const CARD_LECHONK: CardDefId = 340;
const CARD_BACKTRACK_BADGE: CardDefId = 2956;
const CARD_DIPPLIN: CardDefId = 1174;

const CARD_MISTYS_MAGIKARP: CardDefId = 1973;

fn setup_turn2_p0() -> GameState {
    let mut d0 = [CARD_CHARMANDER_OBF; 60];
    let mut d1 = [CARD_PIDGEY_OBF; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d1[0] = CARD_PIDGEY_OBF;
    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 9001);
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    if matches!(
        g.pending.top(),
        Some(PendingStep::SetupChooseBench { player: 0 })
    ) {
        g.step(Action::EndOrDone).unwrap();
    }
    if matches!(
        g.pending.top(),
        Some(PendingStep::SetupChooseBench { player: 1 })
    ) {
        g.step(Action::EndOrDone).unwrap();
    }
    assert_eq!(g.phase, GamePhase::PlayerTurn);
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.active_player, 0);
    g
}

fn set_active(g: &mut GameState, player: u8, def: CardDefId) {
    let cid = g.players[player as usize].active.top_card().unwrap();
    g.cards[cid as usize].def_id = def;
}

fn give_to_bench(g: &mut GameState, player: u8, bench: usize, def: CardDefId) {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[player as usize].bench[bench].pokemon_stack.push(cid);
}

fn put_stadium(g: &mut GameState, def: CardDefId) {
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.stadium = Some((0, cid));
}

fn give_to_hand(g: &mut GameState, player: u8, def: CardDefId) -> u8 {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[player as usize].hand.push(cid);
    (g.players[player as usize].hand.len() - 1) as u8
}

#[test]
fn gengar_ability_switches_active_with_bench() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_GENGAR_PAF);
    give_to_bench(&mut g, 0, 0, CARD_PIDGEY_OBF);
    let gengar_cid = g.players[0].active.top_card().unwrap();

    assert!(
        g.legal_mask()[Action::UseAbility(0).encode()],
        "Gengar's Night Gate must be usable with a benched Pokémon"
    );
    g.step(Action::UseAbility(0)).unwrap();
    assert!(matches!(g.pending.top(), Some(PendingStep::GustSwitch { .. })));
    g.step(Action::SelectBench(0)).unwrap();

    let active = g.players[0].active.top_card().unwrap();
    assert_eq!(card_def(g.cards[active as usize].def_id).id, CARD_PIDGEY_OBF);
    assert_eq!(g.players[0].active.moved_to_active_turn, g.turn);
    assert_eq!(
        g.players[0].bench[0].top_card().unwrap(),
        gengar_cid,
        "Gengar moves to the bench"
    );
}

#[test]
fn sawsbuck_ability_searches_a_stadium() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_SAWSBUCK_TEF);

    // Put a Stadium on top of the deck.
    let top = *g.players[0].deck.as_slice().last().unwrap();
    g.cards[top as usize].def_id = CARD_LEGENDARY_PYRODUCT;

    assert!(g.legal_mask()[Action::UseAbility(0).encode()]);
    g.step(Action::UseAbility(0)).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, dest, ..
        }) => {
            assert_eq!(filter, CardFilter::Stadium);
            assert_eq!(remaining, 1);
            assert_eq!(dest, SearchDest::Hand);
        }
        other => panic!("expected SearchDeck, got {other:?}"),
    }
    let deck_idx = g.players[0]
        .deck
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_LEGENDARY_PYRODUCT)
        .unwrap() as u8;
    g.step(Action::SelectDeck(deck_idx)).unwrap();
    assert!(g.players[0]
        .hand
        .as_slice()
        .iter()
        .any(|&c| g.cards[c as usize].def_id == CARD_LEGENDARY_PYRODUCT));
}

#[test]
fn noctowl_on_evolve_searches_two_trainers_with_tera_in_play() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_NOCTOWL_SCR);
    give_to_bench(&mut g, 0, 0, CARD_DRAGAPULT_EX_TWM); // Tera in play
    // Ensure the deck actually contains a Trainer card.
    let top = *g.players[0].deck.as_slice().last().unwrap();
    g.cards[top as usize].def_id = CARD_LEGENDARY_PYRODUCT;

    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_evolve)(&mut g, 0, SlotRef::Active, CARD_NOCTOWL_SCR);
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, ..
        }) => {
            assert_eq!(filter, CardFilter::Trainer);
            assert_eq!(remaining, 2);
        }
        other => panic!("expected SearchDeck, got {other:?}"),
    }
}

#[test]
fn amulet_of_hope_searches_three_on_ko() {
    init_standard();
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_AMULET_OF_HOPE);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    assert_eq!(g.players[0].active.tools.len(), 1);

    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_before_ko)(&mut g, 0, SlotRef::Active);
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, ..
        }) => {
            assert_eq!(filter, CardFilter::Any);
            assert_eq!(remaining, 3);
        }
        other => panic!("expected SearchDeck, got {other:?}"),
    }
}


#[test]
fn heal_slot_clamps_and_records_healed_turn() {
    init_standard();
    let mut g = setup_turn2_p0();
    g.players[0].active.damage = 50;
    let turn = g.turn;

    assert_eq!(
        ct_core::effect::heal_slot(&mut g, 0, SlotRef::Active, 30),
        30
    );
    assert_eq!(g.players[0].active.damage, 20);
    assert_eq!(g.players[0].active.healed_turn, turn);

    assert_eq!(
        ct_core::effect::heal_slot(&mut g, 0, SlotRef::Active, 100),
        20,
        "heal is clamped at the current damage"
    );
    assert_eq!(g.players[0].active.damage, 0);
}

#[test]
fn legendary_trench_doubles_every_heal() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_LEGENDARY_TRENCH);
    g.players[0].active.damage = 100;

    assert_eq!(
        ct_core::effect::heal_slot(&mut g, 0, SlotRef::Active, 30),
        60,
        "Legendary Trench doubles the heal amount"
    );
    assert_eq!(g.players[0].active.damage, 40);

    // Without the Stadium the same heal is 30.
    g.stadium = None;
    g.players[0].active.damage = 100;
    assert_eq!(
        ct_core::effect::heal_slot(&mut g, 0, SlotRef::Active, 30),
        30
    );
}

#[test]
fn whimsicott_heals_active_grass_and_discards_its_energy() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_TEAL_MASK_OGERPON_EX_TWM);
    g.players[0].active.damage = 80;
    for _ in 0..2 {
        let cid = g.players[0].deck.pop().unwrap();
        g.cards[cid as usize].def_id = CARD_GRASS_ENERGY;
        g.players[0].active.energies.push(cid);
    }
    let discard_before = g.players[0].discard.len();

    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_evolve)(&mut g, 0, SlotRef::Active, CARD_WHIMSICOTT_TEF);

    assert_eq!(g.players[0].active.damage, 0, "all damage healed");
    assert_eq!(g.players[0].active.energies.len(), 0, "all Energy discarded");
    assert_eq!(g.players[0].discard.len(), discard_before + 2);
}


#[test]
fn calamitous_snowy_mountain_punishes_basic_non_water_attach() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_CALAMITOUS_SNOWY_MOUNTAIN);
    let hooks = script_hooks().expect("standard hooks");

    (hooks.on_energy_attached)(&mut g, 0, SlotRef::Active, CARD_FIRE_ENERGY);
    assert_eq!(g.players[0].active.damage, 20);
}

#[test]
fn magearna_heals_the_receiver_not_the_active() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MAGEARNA);
    give_to_bench(&mut g, 0, 0, CARD_PIDGEY_OBF);
    g.players[0].bench[0].damage = 50;

    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_energy_attached)(&mut g, 0, SlotRef::Bench(0), CARD_FIRE_ENERGY);
    assert_eq!(g.players[0].bench[0].damage, 0);
}

#[test]
fn minun_punishes_opponent_energy_attach_when_plusle_is_in_play() {
    init_standard();
    let mut g = setup_turn2_p0();
    // Player 1 owns Minun + Plusle; player 0 attaches.
    set_active(&mut g, 1, CARD_MINUN);
    give_to_bench(&mut g, 1, 0, CARD_PLUSLE);
    g.players[0].active.damage = 0;

    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_energy_attached)(&mut g, 0, SlotRef::Active, CARD_FIRE_ENERGY);
    assert_eq!(g.players[0].active.damage, 20);
}


#[test]
fn damage_only_prevention_abilities() {
    init_standard();
    let hook = script_hooks().expect("standard hooks").query_incoming_damage;

    // Farigiraf ex: no damage from Basic Pokémon ex.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_FARIGIRAF_EX);
    set_active(&mut g, 1, CARD_TEAL_MASK_OGERPON_EX_TWM);
    assert_eq!(hook(&g, 1, 0, SlotRef::Active, 100), None);
    set_active(&mut g, 1, CARD_CHARMANDER_OBF);
    assert_eq!(hook(&g, 1, 0, SlotRef::Active, 100), Some(100));

    // Sylveon: no damage from Pokémon ex.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_SYLVEON_PRE);
    set_active(&mut g, 1, CARD_TEAL_MASK_OGERPON_EX_TWM);
    assert_eq!(hook(&g, 1, 0, SlotRef::Active, 100), None);

    // Milotic ex: no damage from Tera Pokémon.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MILOTIC_EX_SSP);
    set_active(&mut g, 1, CARD_TEAL_MASK_OGERPON_EX_TWM); // Tera
    assert_eq!(hook(&g, 1, 0, SlotRef::Active, 100), None);

    // Carracosta: no damage from attackers with Special Energy.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_CARRACOSTA_BLK);
    let e = g.players[1].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_JET_ENERGY;
    g.players[1].active.energies.push(e);
    assert_eq!(hook(&g, 1, 0, SlotRef::Active, 100), None);
}

#[test]
fn harden_prevents_small_attack_damage_next_turn() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_METAPOD_JTG);
    let hooks = script_hooks().expect("standard hooks");
    assert!((hooks.execute_attack)(&mut g, 0, CARD_METAPOD_JTG, 0));
    assert_eq!(
        ct_core::effect::resolve_put_damage_hooks(&g, 1, 0, SlotRef::Active, 60, true),
        None
    );
    assert_eq!(
        ct_core::effect::resolve_put_damage_hooks(&g, 1, 0, SlotRef::Active, 70, true),
        Some(70)
    );

    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ROGGENROLA_WHT);
    let hooks = script_hooks().expect("standard hooks");
    assert!((hooks.execute_attack)(&mut g, 0, CARD_ROGGENROLA_WHT, 0));
    assert_eq!(
        ct_core::effect::resolve_put_damage_hooks(&g, 1, 0, SlotRef::Active, 40, true),
        None
    );
    assert_eq!(
        ct_core::effect::resolve_put_damage_hooks(&g, 1, 0, SlotRef::Active, 50, true),
        Some(50)
    );
}


#[test]
fn leftovers_heals_active_at_end_of_turn() {
    init_standard();
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_LEFTOVERS);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    g.players[0].active.damage = 50;

    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_end_turn)(&mut g, 0);
    assert_eq!(g.players[0].active.damage, 30);
}

#[test]
fn checkup_perilous_jungle_punishes_poisoned_non_dark() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_PERILOUS_JUNGLE);
    g.players[0].active.conditions.apply(SC::POISONED);

    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_checkup)(&mut g);
    assert_eq!(g.players[0].active.damage, 20);
}

#[test]
fn checkup_froslass_and_magmortar_add_counters() {
    init_standard();
    // Froslass: +10 on each Pokémon with an Ability, except Froslass itself.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_FROSLAKE);
    set_active(&mut g, 1, CARD_CHARIZARD_EX_OBF); // has an Ability
    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_checkup)(&mut g);
    assert_eq!(g.players[1].active.damage, 10);
    assert_eq!(
        g.players[0].active.damage, 0,
        "Froslass excludes itself from the checkup counter"
    );

    // Magmortar: +30 on the opponent's Burned Pokémon.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MAGMORTAR);
    g.players[1].active.conditions.apply(SC::BURNED);
    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_checkup)(&mut g);
    assert_eq!(g.players[1].active.damage, 30);
}


#[test]
fn luxurious_cape_adds_hp_and_prize() {
    init_standard();
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_LUXURIOUS_CAPE);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    let hooks = script_hooks().expect("standard hooks");
    assert_eq!(
        (hooks.query_max_hp)(&g, 0, SlotRef::Active, 50),
        150,
        "no-Rule-Box holder gets +100 HP"
    );
    assert_eq!(
        (hooks.query_ko_prize_delta)(&g, 0, SlotRef::Active),
        1,
        "opponent takes one more Prize"
    );
}

#[test]
fn deluxe_bomb_puts_12_counters_and_discards_itself() {
    init_standard();
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_DELUXE_BOMB);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    g.players[0].active.damage = 100;
    let discard_before = g.players[0].discard.len();

    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_after_damage)(&mut g, 1, 0, SlotRef::Active, 100);
    assert_eq!(g.players[1].active.damage, 120);
    assert!(g.players[0].active.tools.is_empty(), "Tool is discarded");
    assert_eq!(g.players[0].discard.len(), discard_before + 1);
}

#[test]
fn amarys_discards_a_large_hand_at_end_of_turn() {
    init_standard();
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_AMARYS);
    for _ in 0..4 {
        let c = g.players[0].deck.pop().unwrap();
        g.players[0].hand.push(c);
    }
    g.step(Action::SelectHand(idx)).unwrap();
    assert!(g.players[0].hand.len() >= 5);

    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_end_turn)(&mut g, 0);
    assert_eq!(g.players[0].hand.len(), 0, "Amarys empties a 5+ hand");
}


#[test]
fn attack_cost_queries() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // League HQ taxes Basic attackers.
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_LEAGUE_HQ);
    assert_eq!(
        (hooks.query_attack_cost)(&g, 0, CARD_CHARMANDER_OBF, 0),
        AttackCostModifier::SurchargeColorless(1)
    );

    // Nighttime Mine taxes Tera attackers.
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_NIGHTTIME_MINE);
    set_active(&mut g, 0, CARD_TEAL_MASK_OGERPON_EX_TWM);
    assert_eq!(
        (hooks.query_attack_cost)(&g, 0, CARD_TEAL_MASK_OGERPON_EX_TWM, 0),
        AttackCostModifier::SurchargeColorless(1)
    );

    // Espathra ex taxes the opposing Active.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 1, CARD_ESPATHRA_EX);
    assert_eq!(
        (hooks.query_attack_cost)(&g, 0, CARD_CHARMANDER_OBF, 0),
        AttackCostModifier::SurchargeColorless(1)
    );

    // Incineroar ex discounts one Colorless per opponent's Benched Pokémon.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_INCINEROAR_EX);
    give_to_bench(&mut g, 1, 0, CARD_PIDGEY_OBF);
    give_to_bench(&mut g, 1, 1, CARD_PIDGEY_OBF);
    assert_eq!(
        (hooks.query_attack_cost)(&g, 0, CARD_INCINEROAR_EX, 0),
        AttackCostModifier::DiscountColorless(2)
    );

    // Bloodmoon Ursaluna ex: 1 Colorless less per Prize the opponent took.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_BLOODMOON);
    g.players[1].prizes[0].card = None;
    g.players[1].prizes[1].card = None;
    assert_eq!(
        (hooks.query_attack_cost)(&g, 0, CARD_BLOODMOON, 0),
        AttackCostModifier::DiscountColorless(2)
    );

    // Azumarill: Double-Edge costs {P} with a Tera Pokémon in play.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_AZUMARILL);
    give_to_bench(&mut g, 0, 0, CARD_TEAL_MASK_OGERPON_EX_TWM);
    assert_eq!(
        (hooks.query_attack_cost)(&g, 0, CARD_AZUMARILL, 0),
        AttackCostModifier::Override(&[ct_core::types::EnergyType::Psychic])
    );

    // Noivern: Frightening Howl is free when both hands have the same size.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_NOIVERN);
    while g.players[0].hand.len() > g.players[1].hand.len() {
        let c = g.players[0].hand.pop().unwrap();
        g.players[0].discard.push(c);
    }
    assert_eq!(g.players[0].hand.len(), g.players[1].hand.len());
    assert_eq!(
        (hooks.query_attack_cost)(&g, 0, CARD_NOIVERN, 0),
        AttackCostModifier::Override(&[])
    );

    // Counter Gain: discounted while behind on Prizes.
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_COUNTER_GAIN);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    g.players[1].prizes[0].card = None;
    assert_eq!(
        (hooks.query_attack_cost)(&g, 0, CARD_CHARMANDER_OBF, 0),
        AttackCostModifier::DiscountColorless(1)
    );
}


#[test]
fn bloodmoon_cost_discount_changes_legal_mask() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_BLOODMOON);
    for _ in 0..3 {
        let c = g.players[0].deck.pop().unwrap();
        g.cards[c as usize].def_id = CARD_FIRE_ENERGY;
        g.players[0].active.energies.push(c);
    }
    // With all 6 Prizes remaining the 5-Colorless cost is not payable.
    assert!(!g.legal_mask()[Action::Attack(0).encode()]);
    // Two Prizes taken -> 2 Colorless discount -> 3 Energy are enough.
    g.players[1].prizes[0].card = None;
    g.players[1].prizes[1].card = None;
    assert!(g.legal_mask()[Action::Attack(0).encode()]);
}


#[test]
fn ethans_quilava_searches_a_named_supporter() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ETHANS_QUILAVA);
    let top = *g.players[0].deck.as_slice().last().unwrap();
    g.cards[top as usize].def_id = CARD_ETHANS_ADVENTURE;

    assert!(g.legal_mask()[Action::UseAbility(0).encode()]);
    g.step(Action::UseAbility(0)).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, ..
        }) => {
            assert_eq!(filter, CardFilter::NameId(2090));
            assert_eq!(remaining, 1);
        }
        other => panic!("expected SearchDeck, got {other:?}"),
    }
    let idx = g.players[0]
        .deck
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_ETHANS_ADVENTURE)
        .unwrap() as u8;
    g.step(Action::SelectDeck(idx)).unwrap();
    assert!(g.players[0]
        .hand
        .as_slice()
        .iter()
        .any(|&c| g.cards[c as usize].def_id == CARD_ETHANS_ADVENTURE));
}

#[test]
fn arvens_greedent_recovers_named_items() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ARVENS_GREEDENT);
    for _ in 0..2 {
        let c = g.players[0].deck.pop().unwrap();
        g.cards[c as usize].def_id = CARD_ARVENS_SANDWICH;
        g.players[0].discard.push(c);
    }
    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_evolve)(&mut g, 0, SlotRef::Active, CARD_ARVENS_GREEDENT);
    match g.pending.top() {
        Some(PendingStep::SearchDiscard {
            filter, remaining, ..
        }) => {
            assert_eq!(filter, CardFilter::NameId(2086));
            assert_eq!(remaining, 2);
        }
        other => panic!("expected SearchDiscard, got {other:?}"),
    }
}

#[test]
fn lycanroc_attaches_spiky_energy_from_discard() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_LYCANROC);
    for _ in 0..3 {
        let c = g.players[0].deck.pop().unwrap();
        g.cards[c as usize].def_id = CARD_SPIKY_ENERGY;
        g.players[0].discard.push(c);
    }
    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_evolve)(&mut g, 0, SlotRef::Active, CARD_LYCANROC);
    assert_eq!(g.players[0].active.energies.len(), 2, "up to 2 Spiky Energy");
}

#[test]
fn tyranitar_locks_items_from_the_opponent() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 1, CARD_TYRANITAR);
    let hooks = script_hooks().expect("standard hooks");
    assert!((hooks.query_cannot_play_items)(&g, 0));
    assert!(!(hooks.query_cannot_play_items)(&g, 1), "owner is unaffected");
    assert!(!can_play_trainer(&g, 0, CARD_ULTRA_BALL));

    set_active(&mut g, 1, CARD_PIDGEY_OBF);
    assert!(!(hooks.query_cannot_play_items)(&g, 0));
}


#[test]
fn reactive_abilities_hit_the_attacker() {
    init_standard();
    let check = script_hooks().expect("standard hooks").on_after_damage;

    // Maushold ex: 3 counters per Tandemaus/Maushold line member in play.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MAUSHOLD_EX);
    give_to_bench(&mut g, 0, 0, CARD_TANDEMAUS);
    check(&mut g, 1, 0, SlotRef::Active, 50);
    assert_eq!(g.players[1].active.damage, 60, "2 line members * 30");

    // Poison Point: the attacker becomes Poisoned.
    for def in [CARD_ROSELIA, CARD_ROSERADE] {
        let mut g = setup_turn2_p0();
        set_active(&mut g, 0, def);
        check(&mut g, 1, 0, SlotRef::Active, 30);
        assert!(g.players[1].active.conditions.has(SC::POISONED));
    }

    // Fixed counter abilities.
    for (def, expected) in [
        (CARD_IRON_JUGULIS, 30u16),
        (CARD_BRUXISH, 30),
        (CARD_MARACTUS_JTG, 60),
        (CARD_MARACTUS_BLK, 60),
    ] {
        let mut g = setup_turn2_p0();
        set_active(&mut g, 0, def);
        check(&mut g, 1, 0, SlotRef::Active, 30);
        assert_eq!(g.players[1].active.damage, expected, "card {def}");
    }

    // Orthworm ex: 2 counters per Metal Energy on the target.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ORTHWORM_EX);
    for _ in 0..2 {
        let c = g.players[0].deck.pop().unwrap();
        g.cards[c as usize].def_id = CARD_METAL_ENERGY;
        g.players[0].active.energies.push(c);
    }
    check(&mut g, 1, 0, SlotRef::Active, 30);
    assert_eq!(g.players[1].active.damage, 40);
}


#[test]
fn passive_damage_reduction_abilities() {
    init_standard();
    let hook = script_hooks().expect("standard hooks").query_incoming_damage;

    for (def, expected) in [
        (CARD_TURTWIG, 80u16),
        (CARD_FURFROU, 80),
        (CARD_CETITAN, 70),
        (CARD_MUDSDALE, 70),
    ] {
        let mut g = setup_turn2_p0();
        set_active(&mut g, 0, def);
        assert_eq!(hook(&g, 1, 0, SlotRef::Active, 100), Some(expected), "card {def}");
    }

    // Bouffalant aura: another Bouffalant grants Basic {C} Pokémon -60.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PIDGEY_OBF); // Basic Colorless
    give_to_bench(&mut g, 0, 0, CARD_BOUFFALANT);
    assert_eq!(hook(&g, 1, 0, SlotRef::Active, 100), Some(40));

    // Bronzong: all your Pokémon take 10 less.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PIDGEY_OBF);
    give_to_bench(&mut g, 0, 0, CARD_BRONZONG);
    assert_eq!(hook(&g, 1, 0, SlotRef::Active, 100), Some(90));

    // Steven's Carbink on the Bench protects Steven's Pokémon.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_STEVENS_METANG);
    give_to_bench(&mut g, 0, 0, CARD_STEVENS_CARBINK);
    assert_eq!(hook(&g, 1, 0, SlotRef::Active, 100), Some(70));

    // Klinklang: Pokémon with any {M} Energy take 20 less.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PIDGEY_OBF);
    give_to_bench(&mut g, 0, 0, CARD_KLINKLANG);
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_METAL_ENERGY;
    g.players[0].active.energies.push(e);
    assert_eq!(hook(&g, 1, 0, SlotRef::Active, 100), Some(80));
}


#[test]
fn prize_delta_cards_use_attack_context() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");
    let prize = hooks.query_ko_prize_delta;

    // Hydreigon ex: +1 for KO'ing a Basic with its own attack.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_HYDREIGON_EX);
    set_active(&mut g, 1, CARD_PIDGEY_OBF);
    g.last_attacker = Some(0);
    assert_eq!(prize(&g, 1, SlotRef::Active), 1);

    // Munkidori ex: -1 while Pecharunt ex is in play.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 1, CARD_MUNKIDORI_EX);
    give_to_bench(&mut g, 1, 0, CARD_PECHARUNT_EX);
    g.last_attacker = Some(0);
    assert_eq!(prize(&g, 1, SlotRef::Active), -1);

    // Briar: +1 for a Tera attacker after playing the Supporter this turn.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_TEAL_MASK_OGERPON_EX_TWM);
    let c = g.players[0].deck.pop().unwrap();
    g.cards[c as usize].def_id = CARD_BRIAR;
    g.players[0].playing_trainer = Some(c);
    g.last_attacker = Some(0);
    assert_eq!(prize(&g, 1, SlotRef::Active), 1);

    // Anthea & Concordia: +3 for an N's Pokémon attacker.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_NS_ZOROARK_EX);
    let c = g.players[0].deck.pop().unwrap();
    g.cards[c as usize].def_id = CARD_ANTHEA;
    g.players[0].playing_trainer = Some(c);
    g.last_attacker = Some(0);
    assert_eq!(prize(&g, 1, SlotRef::Active), 3);
}

#[test]
fn huntail_moves_water_energy_to_hand_on_ko() {
    init_standard();
    let mut g = setup_turn2_p0();
    give_to_bench(&mut g, 0, 0, CARD_HUNTAIL);
    set_active(&mut g, 0, CARD_MISTYS_MAGIKARP);
    for def in [CARD_WATER_ENERGY, CARD_WATER_ENERGY, CARD_FIRE_ENERGY] {
        let c = g.players[0].deck.pop().unwrap();
        g.cards[c as usize].def_id = def;
        g.players[0].active.energies.push(c);
    }
    let hand_before = g.players[0].hand.len();
    let hooks = script_hooks().expect("standard hooks");
    (hooks.on_before_ko)(&mut g, 0, SlotRef::Active);
    assert_eq!(g.players[0].hand.len(), hand_before + 2);
    assert_eq!(g.players[0].active.energies.len(), 1, "Fire stays attached");
}


#[test]
fn outgoing_damage_bonus_cards() {
    init_standard();
    let bonus = script_hooks().expect("standard hooks").query_outgoing_damage_bonus;

    // Miltank: +90 only when healed this turn.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MILTANK_PAR);
    assert_eq!(bonus(&g, 0, 0), 0);
    g.players[0].active.healed_turn = g.turn;
    assert_eq!(bonus(&g, 0, 0), 90);

    // Ethan's Typhlosion: +60 per Ethan's Adventure in the discard pile.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ETHANS_TYPHLOSION);
    for _ in 0..2 {
        let c = g.players[0].deck.pop().unwrap();
        g.cards[c as usize].def_id = CARD_ETHANS_ADVENTURE;
        g.players[0].discard.push(c);
    }
    assert_eq!(bonus(&g, 0, 0), 120);

    // Hop's Snorlax: +30 (non-stacking) for Hop's Pokémon.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_HOPS_SNORLAX_JTG);
    assert_eq!(bonus(&g, 0, 0), 30);
}


#[test]
fn evolve_from_deck_cards() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Eevee Ascension: search the deck and evolve the Active.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_EEVEE_TWM);
    let top = *g.players[0].deck.as_slice().last().unwrap();
    g.cards[top as usize].def_id = CARD_VAPOREON;
    assert!((hooks.execute_attack)(&mut g, 0, CARD_EEVEE_TWM, 0));
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            dest: SearchDest::EvolveOnto { slot },
            ..
        }) => assert_eq!(slot, SlotRef::Active),
        other => panic!("expected EvolveOnto, got {other:?}"),
    }
    let idx = g.players[0]
        .deck
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_VAPOREON)
        .unwrap() as u8;
    g.step(Action::SelectDeck(idx)).unwrap();
    assert_eq!(
        card_def(g.cards[g.players[0].active.top_card().unwrap() as usize].def_id).id,
        CARD_VAPOREON
    );

    // Vivillon Evo-Powder: one EvolveOnto step per occupied Bench slot.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_VIVILLON);
    give_to_bench(&mut g, 0, 0, CARD_PIDGEY_OBF);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_VIVILLON, 0));
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            dest: SearchDest::EvolveOnto { slot },
            ..
        }) => assert_eq!(slot, SlotRef::Bench(0)),
        other => panic!("expected Bench EvolveOnto, got {other:?}"),
    }

    // Pidove Emergency Evolution: search Unfezant when at 30 HP or less.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PIDOVE_TEF);
    g.players[0].active.damage = card_def(CARD_PIDOVE_TEF).hp - 20;
    let top = *g.players[0].deck.as_slice().last().unwrap();
    g.cards[top as usize].def_id = CARD_UNFEZANT;
    assert!((hooks.can_use_ability)(&g, 0, SlotRef::Active, CARD_PIDOVE_TEF));
    (hooks.use_ability)(&mut g, 0, SlotRef::Active, CARD_PIDOVE_TEF);
    assert_eq!(
        card_def(g.cards[g.players[0].active.top_card().unwrap() as usize].def_id).id,
        CARD_UNFEZANT
    );
}


#[test]
fn attack_restriction_cards() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Slaking ex can attack only while the opponent has a Pokémon ex.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_SLAKING_EX);
    assert!(!(hooks.query_can_use_attack)(&g, 0, SlotRef::Active, CARD_SLAKING_EX, 0));
    set_active(&mut g, 1, CARD_TEAL_MASK_OGERPON_EX_TWM);
    assert!((hooks.query_can_use_attack)(&g, 0, SlotRef::Active, CARD_SLAKING_EX, 0));

    // Electivire: your Pokémon cannot attack next turn.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ELECTIVIRE);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_ELECTIVIRE, 1));
    assert!(!(hooks.query_can_use_attack)(&g, 0, SlotRef::Active, CARD_ELECTIVIRE, 0));

    // Walrein: Pokémon with <=2 Energy cannot attack next turn.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_WALREIN);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_WALREIN, 0));
    assert!(!(hooks.query_can_use_attack)(&g, 1, SlotRef::Active, CARD_PIDGEY_OBF, 0));
    for _ in 0..3 {
        let c = g.players[1].deck.pop().unwrap();
        g.cards[c as usize].def_id = CARD_WATER_ENERGY;
        g.players[1].active.energies.push(c);
    }
    assert!((hooks.query_can_use_attack)(&g, 1, SlotRef::Active, CARD_PIDGEY_OBF, 0));

    // Rillaboom: Defending attacks and retreat cost more.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_RILLABOOM);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_RILLABOOM, 0));
    assert_eq!(
        (hooks.query_attack_cost)(&g, 1, CARD_PIDGEY_OBF, 0),
        AttackCostModifier::SurchargeColorless(1)
    );
    assert_eq!(
        ct_core::effect::query_retreat_cost(&g, 1),
        card_def(CARD_PIDGEY_OBF).retreat_cost + 1
    );
}


#[test]
fn opponent_hand_choice_cards() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Thievul: choose 2 Energy from the opponent's hand, shuffle into deck.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_THIEVUL);
    g.players[1].hand.clear();
    for _ in 0..2 {
        let c = g.players[1].deck.pop().unwrap();
        g.cards[c as usize].def_id = CARD_FIRE_ENERGY;
        g.players[1].hand.push(c);
    }
    let deck_before = g.players[1].deck.len();
    (hooks.on_evolve)(&mut g, 0, SlotRef::Active, CARD_THIEVUL);
    match g.pending.top() {
        Some(PendingStep::ChooseOpponentHandCard {
            filter, remaining, ..
        }) => {
            assert_eq!(filter, CardFilter::Energy);
            assert_eq!(remaining, 2);
        }
        other => panic!("expected ChooseOpponentHandCard, got {other:?}"),
    }
    while g.players[1].hand.len() > 0 {
        g.step(Action::SelectHand(0)).unwrap();
    }
    assert_eq!(g.players[1].deck.len(), deck_before + 2, "two Energy shuffled back");

    // Mandibuzz: put a Basic with <=70 HP from the opponent's hand onto their Bench.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MANDIBUZZ);
    g.players[1].hand.clear();
    let c = g.players[1].deck.pop().unwrap();
    g.cards[c as usize].def_id = CARD_PIDGEY_OBF;
    g.players[1].hand.push(c);
    assert!((hooks.can_use_ability)(&g, 0, SlotRef::Active, CARD_MANDIBUZZ));
    (hooks.use_ability)(&mut g, 0, SlotRef::Active, CARD_MANDIBUZZ);
    g.step(Action::SelectHand(0)).unwrap();
    assert!(!g.players[1].bench[0].is_empty());

    // Lickitung: attack puts up to 2 Basic Pokémon from the opponent's hand on their Bench.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_LICKITUNG);
    g.players[1].hand.clear();
    for _ in 0..2 {
        let c = g.players[1].deck.pop().unwrap();
        g.cards[c as usize].def_id = CARD_PIDGEY_OBF;
        g.players[1].hand.push(c);
    }
    assert!((hooks.execute_attack)(&mut g, 0, CARD_LICKITUNG, 0));
    match g.pending.top() {
        Some(PendingStep::ChooseOpponentHandCard {
            dest: OpponentHandDest::Bench,
            remaining,
            ..
        }) => assert_eq!(remaining, 2),
        other => panic!("expected bench hand choice, got {other:?}"),
    }

    // Lillie's Ribombee: any number of Basic Pokémon from the opponent's hand.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_LILLIES_RIBOMBEE);
    (hooks.on_evolve)(&mut g, 0, SlotRef::Active, CARD_LILLIES_RIBOMBEE);
    match g.pending.top() {
        Some(PendingStep::ChooseOpponentHandCard {
            dest: OpponentHandDest::Bench,
            ..
        }) => {}
        other => panic!("expected bench hand choice, got {other:?}"),
    }
}

#[test]
fn on_ko_random_hand_discard() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Gourgeist: 2 random cards.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_GOURGEIST);
    g.players[1].hand.clear();
    for _ in 0..3 {
        let c = g.players[1].deck.pop().unwrap();
        g.players[1].hand.push(c);
    }
    (hooks.on_before_ko)(&mut g, 0, SlotRef::Active);
    assert_eq!(g.players[1].hand.len(), 1);

    // Cursed Duster: 1 random card while attached.
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_CURSED_DUSTER);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    g.players[1].hand.clear();
    for _ in 0..2 {
        let c = g.players[1].deck.pop().unwrap();
        g.players[1].hand.push(c);
    }
    (hooks.on_before_ko)(&mut g, 0, SlotRef::Active);
    assert_eq!(g.players[1].hand.len(), 1);
}


#[test]
fn full_hp_survival_and_future_shield() {
    init_standard();
    let hook = script_hooks().expect("standard hooks").query_incoming_damage;

    for def in [CARD_PIKACHU_EX, CARD_CRUSTLE] {
        let mut g = setup_turn2_p0();
        set_active(&mut g, 0, def);
        let hp = card_def(def).hp;
        assert_eq!(hook(&g, 1, 0, SlotRef::Active, hp + 50), Some(hp - 10));
        // Not at full HP: the ability does not apply.
        g.players[0].active.damage = 10;
        assert_eq!(hook(&g, 1, 0, SlotRef::Active, hp + 50), Some(hp + 50));
    }

    // Miraidon puts its Future-damage shield on the Active slot.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MIRAIDON);
    let hooks = script_hooks().expect("standard hooks");
    assert!((hooks.execute_attack)(&mut g, 0, CARD_MIRAIDON, 0));
    assert!(g.players[0].active.modifiers.as_slice().iter().any(|m| {
        m.kind == ct_core::state::ModifierKind::PreventFutureDamageFromExNextTurn
    }));
}


#[test]
fn condition_immunity_and_prize_bonuses() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Garganacl ex: immune to every Special Condition.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_GARGANACL_EX);
    for cond in [SC::POISONED, SC::BURNED, SC::ASLEEP, SC::PARALYZED, SC::CONFUSED] {
        assert!((hooks.query_condition_immune)(&g, 0, SlotRef::Active, cond));
    }

    // Hoothoot: only Asleep is blocked.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_HOOTHOOT);
    assert!((hooks.query_condition_immune)(&g, 0, SlotRef::Active, SC::ASLEEP));
    assert!(!(hooks.query_condition_immune)(&g, 0, SlotRef::Active, SC::POISONED));

    // Ribombee: +2 Prizes if the marked Defending Pokémon is KO'd next turn.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_RIBOMBEE);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_RIBOMBEE, 0));
    assert_eq!((hooks.query_ko_prize_delta)(&g, 1, SlotRef::Active), 2);

    // Togekiss: coin flip can add +1 to the queued Prize bonus.
    let mut g = setup_turn2_p0();
    give_to_bench(&mut g, 0, 0, CARD_TOGEKISS);
    g.last_attacker = Some(0);
    let mut seen = false;
    for _ in 0..100 {
        g.pending_prize_bonus = 0;
        (hooks.on_before_ko)(&mut g, 1, SlotRef::Active);
        if g.pending_prize_bonus == 1 {
            seen = true;
            break;
        }
    }
    assert!(seen, "coin flip never produced heads in 100 attempts");
}


#[test]
fn risky_ruins_and_drilbur_bench_triggers() {
    init_standard();

    // Risky Ruins: 2 counters on a Basic non-{D} Pokémon placed on the Bench.
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_RISKY_RUINS);
    let idx = give_to_hand(&mut g, 0, CARD_PIDGEY_OBF);
    g.step(Action::SelectHand(idx)).unwrap();
    assert_eq!(g.players[0].bench[0].damage, 20);

    // Drilbur: when played to the Bench, discard up to 3 Basic {F} Energy from deck.
    let mut g = setup_turn2_p0();
    let f1 = g.players[0].deck.pop().unwrap();
    let f2 = g.players[0].deck.pop().unwrap();
    let f3 = g.players[0].deck.pop().unwrap();
    for c in [f1, f2, f3] {
        g.cards[c as usize].def_id = 16; // Basic Fighting Energy (builtin id)
        g.players[0].deck.push(c);
    }
    assert!(card_def(CARD_DRILBUR).flags.contains(ct_core::types::CardFlags::HAS_ON_BENCH_ABILITY));
    let idx = give_to_hand(&mut g, 0, CARD_DRILBUR);
    g.step(Action::SelectHand(idx)).unwrap();

    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, dest, ..
        }) => {
            assert_eq!(filter, CardFilter::BasicEnergyOfType(ct_core::types::EnergyType::Fighting));
            assert_eq!(remaining, 3);
            assert_eq!(dest, SearchDest::Discard);
        }
        other => panic!("expected discard search, got {other:?}"),
    }
}


#[test]
fn delayed_end_of_turn_effects() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Grapploct: 30 now, KO at the end of the opponent's next turn.
    let mut probe = setup_turn2_p0();
    probe.deal_active_damage(0, 30);
    println!("DBG probe dmg {}", probe.players[1].active.damage);
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_GRAPPLOCT);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_GRAPPLOCT, 0));
    println!("DBG p1active {:?} mods {:?} dmg {}", g.players[1].active.top_card(), g.players[1].active.modifiers.as_slice().iter().map(|m| m.kind).collect::<Vec<_>>(), g.players[1].active.damage);
    g.resolve_delayed_end_of_turn(1);
    assert_eq!(g.players[1].active.damage, card_def(CARD_PIDGEY_OBF).hp);

    // Glaceon (both printings): 9 counters next turn.
    for def in [CARD_GLACEON_TWM, CARD_GLACEON_PRSV] {
        let mut g = setup_turn2_p0();
        set_active(&mut g, 0, def);
        assert!((hooks.execute_attack)(&mut g, 0, def, 0));
        g.resolve_delayed_end_of_turn(1);
        assert_eq!(g.players[1].active.damage, 30 + 90);
    }

    // Grimer: discard (KO) at the end of the opponent's next turn.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ROCKETS_GRIMER);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_ROCKETS_GRIMER, 0));
    g.resolve_delayed_end_of_turn(1);
    assert!(g.players[1].active.damage >= card_def(CARD_PIDGEY_OBF).hp);

    // Pinsir: discards all of its Energy and schedules the delayed KO.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PINSIR);
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_GRASS_ENERGY;
    g.players[0].active.energies.push(e);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_PINSIR, 0));
    assert!(g.players[0].active.energies.is_empty());
    g.resolve_delayed_end_of_turn(1);
    assert_eq!(g.players[1].active.damage, card_def(CARD_PIDGEY_OBF).hp);
}


#[test]
fn tm_attacks_and_attack_history_cards() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Core Memory: only Mega Zygarde ex, 350 damage + discard all Energy.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MEGA_ZYGARDE_EX);
    set_active(&mut g, 1, CARD_CHARMANDER_OBF);
    let idx = give_to_hand(&mut g, 0, CARD_TM_CORE_MEMORY);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    assert_eq!(
        (hooks.query_tm_attack_cost)(&g, 0),
        Some(&[ct_core::types::EnergyType::Fighting; 4][..])
    );
    (hooks.execute_tm_attack)(&mut g, 0);
    assert_eq!(g.players[1].active.damage, 350);

    // Mega Rayquaza Cap: attach a Basic Energy to each holder.
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_TM_MEGA_CAP);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
    g.players[0].deck.push(e);
    (hooks.execute_tm_attack)(&mut g, 0);
    assert_eq!(g.players[0].active.energies.len(), 1);

    // Feraligatr: pay 5 counters for +120 this turn.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_FERALIGATR);
    (hooks.use_ability)(&mut g, 0, SlotRef::Active, CARD_FERALIGATR);
    assert_eq!(g.players[0].active.damage, 50);
    assert_eq!(ct_core::effect::has_outgoing_attack_bonus(&g, 0), 120);

    // Weezing: Crazy Blast is 170 only after Pervasive Gas last turn.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_WEEZING);
    g.players[0].active.last_attack = 0;
    g.players[0].active.last_attack_turn = 0;
    assert!((hooks.execute_attack)(&mut g, 0, CARD_WEEZING, 1));
    assert_eq!(g.players[1].active.damage, 170);

    // Miltank: Moomoo Rolling requires Rollout during the previous turn.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MILTANK_PRE);
    assert!(!(hooks.query_can_use_attack)(&g, 0, SlotRef::Active, CARD_MILTANK_PRE, 1));
    g.players[0].active.last_attack = 0;
    g.players[0].active.last_attack_turn = 0;
    assert!((hooks.query_can_use_attack)(&g, 0, SlotRef::Active, CARD_MILTANK_PRE, 1));
}


#[test]
fn switch_triggers_and_filtered_searches() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Iron Valiant ex: moving to the Active Spot puts 2 counters on the opponent.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_IRON_VALIANT);
    (hooks.on_switch)(&mut g, 0, SlotRef::Bench(0), SlotRef::Active);
    assert_eq!(g.players[1].active.damage, 20);

    // Magcargo: the opponent's new Active is Burned.
    let mut g = setup_turn2_p0();
    give_to_bench(&mut g, 0, 0, CARD_MAGCARGO);
    (hooks.on_switch)(&mut g, 1, SlotRef::Active, SlotRef::Bench(0));
    assert!(g.players[1].active.conditions.has(SC::BURNED));

    // Aarune: search any combination of Supporter and Stadium.
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_AARUNE);
    g.step(Action::SelectHand(idx)).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, ..
        }) => {
            assert_eq!(filter, CardFilter::SupporterOrStadium);
            assert_eq!(remaining, 3);
        }
        other => panic!("expected SupporterOrStadium search, got {other:?}"),
    }

    // Adventure Lantern: one Basic Fire then one Basic Lightning.
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_ADVENTURE_LANTERN);
    g.step(Action::SelectHand(idx)).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchDeck { filter, .. }) => {
            assert_eq!(filter, CardFilter::BasicEnergyOfType(ct_core::types::EnergyType::Fire));
        }
        other => panic!("expected Fire search, got {other:?}"),
    }

    // Dialga: search 2 cards and put them on top.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_DIALGA);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_DIALGA, 0));
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            dest: SearchDest::TopDeck,
            remaining,
            ..
        }) => assert_eq!(remaining, 2),
        other => panic!("expected TopDeck search, got {other:?}"),
    }
}


#[test]
fn deck_order_cards() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Dottler/Gothorita: reorder the top 5 of the opponent's deck.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_DOTTLER);
    let len = g.players[1].deck.len();
    for i in 0..5 {
        let c = g.players[1].deck.get(len - 1 - i).unwrap();
        g.cards[c as usize].def_id = 16 + (i as u16 % 3);
    }
    assert!((hooks.execute_attack)(&mut g, 0, CARD_DOTTLER, 0));
    match g.pending.top() {
        Some(PendingStep::ReorderTopDeck { count, .. }) => assert_eq!(count, 5),
        other => panic!("expected ReorderTopDeck, got {other:?}"),
    }
    // Pick the current top card five times; the first pick ends up on top.
    let mut first_pick = 0u8;
    let deck_len = g.players[1].deck.len();
    for k in 0..5 {
        let d = deck_len - 1 - k;
        if k == 0 {
            first_pick = g.players[1].deck.get(d).unwrap();
        }
        g.step(Action::SelectDeck(d as u8)).unwrap();
    }
    assert_eq!(g.players[1].deck.top().unwrap(), first_pick);

    // Chinchou: move the top card to the bottom.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_CHINCHOU);
    let len = g.players[0].deck.len();
    g.cards[g.players[0].deck.get(len - 1).unwrap() as usize].def_id = 0;
    g.cards[g.players[0].deck.get(len - 2).unwrap() as usize].def_id = 1;
    assert!((hooks.execute_attack)(&mut g, 0, CARD_CHINCHOU, 0));
    g.step(Action::SelectNumber(1)).unwrap();
    assert_eq!(card_def(g.cards[g.players[0].deck.top().unwrap() as usize].def_id).id, 1);
    assert_eq!(card_def(g.cards[g.players[0].deck.get(0).unwrap() as usize].def_id).id, 0);
}


#[test]
fn festival_lead_grants_second_attack_after_ko() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_FESTIVAL_GROUNDS);
    set_active(&mut g, 0, CARD_SEAKING);
    set_active(&mut g, 1, CARD_PIDGEY_OBF); // 60 HP, Seaking does 60
    give_to_bench(&mut g, 1, 0, CARD_PIDGEY_OBF);
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
    g.players[0].active.energies.push(e);

    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();

    // Resolve the KO: pick a prize and promote the opponent's Bench.
    for _ in 0..4 {
        match g.pending.top() {
            Some(PendingStep::ChoosePrizes { .. }) => {
                let p = g.players[0]
                    .prizes
                    .iter()
                    .position(|pr| pr.card.is_some())
                    .unwrap() as u8;
                g.step(Action::SelectPrize(p)).unwrap();
            }
            Some(PendingStep::PromoteActive { .. }) => {
                g.step(Action::SelectBench(0)).unwrap();
            }
            _ => {}
        }
        if g.phase == ct_core::state::GamePhase::PlayerTurn {
            break;
        }
    }
    assert_eq!(g.active_player, 0, "still the same player's turn");
    assert!(g.legal_mask()[Action::Attack(0).encode()], "second attack allowed");
}


#[test]
fn weakness_override_and_reflect() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Protective Goggles: a Basic holder has no Weakness.
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_PROTECTIVE_GOGGLES);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    assert_eq!(
        (hooks.query_weakness)(&g, 0, SlotRef::Active, Some(ct_core::types::EnergyType::Lightning)),
        None
    );

    // Oranguru: Weakness becomes Colorless.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ORANGURU);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_ORANGURU, 0));
    assert_eq!(
        (hooks.query_weakness)(&g, 1, SlotRef::Active, Some(ct_core::types::EnergyType::Fighting)),
        Some(ct_core::types::EnergyType::Colorless)
    );

    // Zamazenta: Strong Bash marks itself and reflects the next damage taken.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ZAMAZENTA);
    set_active(&mut g, 1, CARD_CHARMANDER_OBF);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_ZAMAZENTA, 0));
    assert_eq!(g.players[1].active.damage, 70);
    (hooks.on_after_damage)(&mut g, 1, 0, SlotRef::Active, 70);
    assert_eq!(g.players[1].active.damage, 140);
    assert!(!g.players[0].active.modifiers.as_slice().iter().any(|m| {
        m.kind == ct_core::state::ModifierKind::ReflectDamageNextTurn
    }));
}


#[test]
fn bench_protection_and_counter_prevention() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Poltchageist / Misty's Magikarp: no attack damage or counters on the Bench.
    for def in [CARD_POLTCHAGEIST, CARD_MISTYS_MAGIKARP] {
        let mut g = setup_turn2_p0();
        give_to_bench(&mut g, 0, 0, def);
        assert_eq!(
            (hooks.query_incoming_damage)(&g, 1, 0, SlotRef::Bench(0), 100),
            None
        );
        assert!((hooks.query_prevent_counter_placement)(&g, 0, SlotRef::Bench(0)));
    }

    // Battle Cage: counters are blocked on Benched Pokémon only.
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_BATTLE_CAGE);
    assert!((hooks.query_prevent_counter_placement)(&g, 0, SlotRef::Bench(0)));
    assert!(!(hooks.query_prevent_counter_placement)(&g, 0, SlotRef::Active));

    // Team Rocket's Koffing: search up to 2 "Koffing" onto the Bench.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ROCKETS_KOFFING);
    let k1 = g.players[0].deck.pop().unwrap();
    let k2 = g.players[0].deck.pop().unwrap();
    for c in [k1, k2] {
        g.cards[c as usize].def_id = 127; // Koffing (name_id 128)
        g.players[0].deck.push(c);
    }
    (hooks.on_after_damage)(&mut g, 1, 0, SlotRef::Active, 30);
    assert_eq!(g.players[0].bench_count(), 2);
}


#[test]
fn ace_spec_lock_and_type_filtered_search() {
    init_standard();

    // Genesect with a Tool locks the opponent out of ACE SPEC cards.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 1, CARD_GENESECT);
    let tool = g.players[1].deck.pop().unwrap();
    g.cards[tool as usize].def_id = 1146; // Hero's Cape (a Pokémon Tool)
    g.players[1].active.tools.push(tool);
    assert!(!ct_core::effect::can_play_trainer(&g, 0, CARD_ACE_SPEC_DRUM));
    assert!(!(script_hooks().unwrap().query_cannot_play_ace_spec)(&g, 1));

    // Alcremie: search Pokémon sharing the attached Basic Energy's type.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ALCREMIE);
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = 0; // Basic Fire Energy
    g.players[0].active.energies.push(e);
    assert!((script_hooks().unwrap().execute_attack)(&mut g, 0, CARD_ALCREMIE, 0));
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, ..
        }) => {
            assert_eq!(filter, CardFilter::PokemonOfType(ct_core::types::EnergyType::Fire));
            assert_eq!(remaining, 5);
        }
        other => panic!("expected type-filtered search, got {other:?}"),
    }
}


#[test]
fn powerglass_and_handheld_fan() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Powerglass: attach a Basic Energy from discard at end of turn.
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_POWERGLASS);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
    g.players[0].discard.push(e);
    (hooks.on_end_turn)(&mut g, 0);
    assert_eq!(g.players[0].active.energies.len(), 1);

    // Handheld Fan: move an Energy from the Attacker to its Bench.
    let mut g = setup_turn2_p0();
    let idx = give_to_hand(&mut g, 0, CARD_HANDHELD_FAN);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    give_to_bench(&mut g, 1, 0, CARD_PIDGEY_OBF);
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
    g.players[1].active.energies.push(e);
    (hooks.on_after_damage)(&mut g, 1, 0, SlotRef::Active, 50);
    assert!(g.players[1].active.energies.is_empty());
    assert_eq!(g.players[1].bench[0].energies.len(), 1);
}


#[test]
fn gastrodon_locks_benched_stage2_and_inkay_shuffles() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Gastrodon on either Bench locks Benched Stage 2 Abilities.
    let mut g = setup_turn2_p0();
    give_to_bench(&mut g, 0, 0, CARD_CHARIZARD_EX);
    assert!(!ct_core::effect::query_ability_locked(&g, 0, SlotRef::Bench(0)));
    give_to_bench(&mut g, 1, 0, CARD_GASTRODON);
    assert!(ct_core::effect::query_ability_locked(&g, 0, SlotRef::Bench(0)));

    // Inkay: optional shuffle of the opponent's deck.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_INKAY);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_INKAY, 0));
    match g.pending.top() {
        Some(PendingStep::ShuffleOwnerDeck { owner: 1, .. }) => {}
        other => panic!("expected ShuffleOwnerDeck, got {other:?}"),
    }
    g.step(Action::SelectNumber(1)).unwrap();
    assert!(g.pending.is_empty());
}


#[test]
fn watchog_override_exeggcute_evolve_and_eevee_ex() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Watchog: Focus Energy sets Hyper Fang's next-turn base damage to 240.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_WATCHOG);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_WATCHOG, 0));
    assert!(g.players[0].active.modifiers.as_slice().iter().any(|m| {
        matches!(
            m.kind,
            ct_core::state::ModifierKind::AttackBaseDamageOverride { amount: 240, .. }
        )
    }));
    let mut hit = false;
    for _ in 0..20 {
        g.players[1].active.damage = 0;
        (hooks.execute_attack)(&mut g, 0, CARD_WATCHOG, 1);
        println!("DBG hyperfang {}", g.players[1].active.damage);
        if g.players[1].active.damage == 240 {
            hit = true;
            break;
        }
    }
    assert!(hit, "Hyper Fang never resolved for 240");

    // Exeggcute: deck search that evolves into Exeggutor onto itself.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_EXEGGCUTE);
    let evo = g.players[0].deck.pop().unwrap();
    g.cards[evo as usize].def_id = 1528; // Exeggutor (evolves from Exeggcute)
    g.players[0].deck.push(evo);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_EXEGGCUTE, 0));
    match g.pending.top() {
        Some(PendingStep::SearchDeck { filter, dest, .. }) => {
            assert_eq!(filter, CardFilter::EvolvesFrom(121));
            assert!(matches!(dest, SearchDest::EvolveOnto { .. }));
        }
        other => panic!("expected evolve search, got {other:?}"),
    }

    // Eevee ex may evolve into any ex that evolves from Eevee.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_EEVEE_EX);
    assert!((hooks.query_can_evolve)(&g, 0, SlotRef::Active, CARD_VAPOREON_EX));
}


#[test]
fn attack_copy_cards() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Clefable copies the opponent's Active attack and uses it.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_CLEFABLE);
    set_active(&mut g, 1, CARD_PIDGEY_OBF);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_CLEFABLE, 0));
    match g.pending.top() {
        Some(PendingStep::ChooseAttack { source_def, .. }) => {
            assert_eq!(source_def, CARD_PIDGEY_OBF);
        }
        other => panic!("expected ChooseAttack, got {other:?}"),
    }
    g.step(Action::SelectNumber(0)).unwrap();
    assert_eq!(g.players[1].active.damage, 20);

    // Zoroark copies in the same way.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ZOROARK);
    set_active(&mut g, 1, CARD_PIDGEY_OBF);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_ZOROARK, 1));
    assert!(matches!(g.pending.top(), Some(PendingStep::ChooseAttack { .. })));

    // Mimikyu only copies from a Tera Pokémon.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MIMIKYU);
    set_active(&mut g, 1, CARD_TERA_OGERPON);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_MIMIKYU, 0));
    assert!(matches!(g.pending.top(), Some(PendingStep::ChooseAttack { .. })));
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MIMIKYU);
    set_active(&mut g, 1, CARD_PIDGEY_OBF);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_MIMIKYU, 0));
    assert!(g.pending.is_empty());

    // Sudowoodo copies on heads only.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_SUDOWOODO);
    set_active(&mut g, 1, CARD_PIDGEY_OBF);
    let mut found = false;
    for _ in 0..100 {
        (hooks.execute_attack)(&mut g, 0, CARD_SUDOWOODO, 1);
        if matches!(g.pending.top(), Some(PendingStep::ChooseAttack { .. })) {
            found = true;
            break;
        }
    }
    assert!(found, "heads never occurred for Sudowoodo");

    // Slowking discards the top card and copies if it is a non-Rule-Box Pokémon.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_SLOWKING);
    let top = g.players[0].deck.pop().unwrap();
    g.cards[top as usize].def_id = CARD_PIDGEY_OBF;
    g.players[0].deck.push(top);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_SLOWKING, 0));
    assert!(matches!(g.pending.top(), Some(PendingStep::ChooseAttack { .. })));
    assert_eq!(g.players[0].discard.top().unwrap(), top);
}


#[test]
fn hypno_sableye_tate_and_dizzying_valley() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Hypno: the Defending Pokémon is marked for the energy-attach turn end.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_HYPNO);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_HYPNO, 0));
    assert!(g.players[1].active.modifiers.as_slice().iter().any(|m| {
        m.kind == ct_core::state::ModifierKind::EnergyAttachEndsTurnNextTurn
    }));

    // Sableye: move counters from the opponent's Bench to their Active.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_SABLEYE);
    give_to_bench(&mut g, 1, 0, CARD_PIDGEY_OBF);
    g.players[1].bench[0].damage = 20;
    assert!((hooks.execute_attack)(&mut g, 0, CARD_SABLEYE, 1));
    assert!(matches!(g.pending.top(), Some(PendingStep::MoveCountersToActive { .. })));
    g.step(Action::SelectSlot(1)).unwrap();
    assert_eq!(g.players[1].bench[0].damage, 10);
    assert_eq!(g.players[1].active.damage, 10);

    // Tate & Liza's Training: returns to hand with a "Legendary" Stadium.
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_LEGENDARY_PYRODUCT);
    let idx = give_to_hand(&mut g, 0, CARD_TATE_AND_LIZA);
    g.step(Action::SelectHand(idx)).unwrap();
    assert!(g.players[0].playing_trainer.is_none());
    assert!(g.players[0].hand.as_slice().iter().any(|&c| g.cards[c as usize].def_id == CARD_TATE_AND_LIZA));

    // Dizzying Valley keeps Confused through evolution.
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_DIZZYING_VALLEY);
    set_active(&mut g, 0, 22); // Charmander (name_id 23, evolves into Charmeleon 955)
    g.players[0].active.conditions.apply(SC::CONFUSED);
    let idx = give_to_hand(&mut g, 0, CARD_CHARMELEON);
    g.turn = 3; // evolution is legal from turn 3 onwards
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    assert!(g.players[0].active.conditions.has(SC::CONFUSED));
}


#[test]
fn evolve_reactions_and_attack_lock() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Lillie's Ribombee: put Basic Pokémon from the opponent's hand onto their Bench.
    let mut g = setup_turn2_p0();
    let idx = g.players[1].hand.as_slice()[0];
    g.cards[idx as usize].def_id = CARD_PIDGEY_OBF;
    (hooks.on_evolve)(&mut g, 0, SlotRef::Active, CARD_LILLIES_RIBOMBEE_DRI);
    match g.pending.top() {
        Some(PendingStep::ChooseOpponentHandCard { filter, dest, .. }) => {
            assert_eq!(filter, CardFilter::BasicPokemon);
            assert_eq!(dest, ct_core::pending::OpponentHandDest::Bench);
        }
        other => panic!("expected opponent-hand bench choice, got {other:?}"),
    }

    // Team Rocket's Ampharos: 4 counters on the opponent's evolved Pokémon.
    let mut g = setup_turn2_p0();
    give_to_bench(&mut g, 1, 0, CARD_ROCKETS_AMPHAROS);
    (hooks.on_evolve)(&mut g, 0, SlotRef::Active, CARD_PIDGEY_OBF);
    assert_eq!(g.players[0].active.damage, 40);

    // Pangoro: lock one of the Defending Pokémon's attacks next turn.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PANGORO);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_PANGORO, 0));
    assert!(matches!(g.pending.top(), Some(PendingStep::ChooseAttackLock { .. })));
    g.step(Action::SelectNumber(0)).unwrap();
    assert!(!(hooks.query_can_use_attack)(
        &g,
        1,
        SlotRef::Active,
        CARD_PIDGEY_OBF,
        0
    ));

    // Illumise: bounce an opponent's Benched Pokémon into their deck.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ILLUMISE);
    give_to_bench(&mut g, 1, 0, CARD_PIDGEY_OBF);
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
    g.players[1].bench[0].energies.push(e);
    let deck_before = g.players[1].deck.len();
    assert!((hooks.execute_attack)(&mut g, 0, CARD_ILLUMISE, 0));
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ShuffleBenchToDeck { .. })
    ));
    g.step(Action::SelectBench(0)).unwrap();
    assert!(g.players[1].bench[0].is_empty());
    assert_eq!(g.players[1].deck.len(), deck_before + 2);
}


#[test]
fn tm_fluorite_ogres_mask_tome_and_palafin() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // TM Fluorite: discard all Energy, heal all Tera Pokémon.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_TERA_OGERPON);
    g.players[0].active.damage = 100;
    for _ in 0..2 {
        let e = g.players[0].deck.pop().unwrap();
        g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
        g.players[0].active.energies.push(e);
    }
    let tool = g.players[0].deck.pop().unwrap();
    g.cards[tool as usize].def_id = CARD_TM_FLUORITE;
    g.players[0].active.tools.push(tool);
    (hooks.execute_tm_attack)(&mut g, 0);
    assert!(g.players[0].active.energies.is_empty());
    assert_eq!(g.players[0].active.damage, 0);

    // Ogre's Mask: swap a discarded Ogerpon ex into play, keeping attachments.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_OGERPON_EX);
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
    g.players[0].active.energies.push(e);
    let old = g.players[0].deck.pop().unwrap();
    g.cards[old as usize].def_id = CARD_OGERPON_EX;
    g.players[0].discard.push(old);
    let idx = give_to_hand(&mut g, 0, CARD_OGRES_MASK);
    g.step(Action::SelectHand(idx)).unwrap();
    assert_eq!(g.players[0].active.top_card().unwrap(), old);
    assert_eq!(g.players[0].active.energies.len(), 1);

    // Transformation Tome: play two at once, swap a Basic from discard into play.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, 22); // Charmander
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
    g.players[0].active.energies.push(e);
    let basic = g.players[0].deck.pop().unwrap();
    g.cards[basic as usize].def_id = CARD_PIDGEY_OBF;
    g.players[0].discard.push(basic);
    let t1 = give_to_hand(&mut g, 0, CARD_TRANSFORMATION_TOME);
    let _ = give_to_hand(&mut g, 0, CARD_TRANSFORMATION_TOME);
    g.step(Action::SelectHand(t1)).unwrap();
    assert_eq!(g.players[0].active.top_card().unwrap(), basic);
    assert_eq!(g.players[0].active.energies.len(), 1);

    // Palafin: moving to the Bench swaps in Palafin ex from the deck.
    let mut g = setup_turn2_p0();
    give_to_bench(&mut g, 0, 0, CARD_PALAFIN);
    let ex = g.players[0].deck.pop().unwrap();
    g.cards[ex as usize].def_id = CARD_PALAFIN_EX;
    g.players[0].deck.push(ex);
    (hooks.on_switch)(&mut g, 0, SlotRef::Active, SlotRef::Bench(0));
    assert_eq!(g.players[0].bench[0].top_card().unwrap(), ex);
}


#[test]
fn fezandipiti_shield_and_tm_evolution() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Fezandipiti: Darkness Energy enables a coin-flip damage shield.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_FEZANDIPITI);
    assert_eq!(
        (hooks.on_incoming_damage_final)(&mut g, 1, 0, SlotRef::Active, 50),
        50
    );
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = 17; // Basic Darkness Energy
    g.players[0].active.energies.push(e);
    let mut blocked = false;
    for _ in 0..100 {
        if (hooks.on_incoming_damage_final)(&mut g, 1, 0, SlotRef::Active, 50) == 0 {
            blocked = true;
            break;
        }
    }
    assert!(blocked, "coin flip never prevented damage");

    // TM Evolution: evolve up to 2 Benched Pokémon from the deck.
    let mut g = setup_turn2_p0();
    let tool = g.players[0].deck.pop().unwrap();
    g.cards[tool as usize].def_id = CARD_TM_EVOLUTION;
    g.players[0].active.tools.push(tool);
    give_to_bench(&mut g, 0, 0, CARD_CHARMANDER);
    let evo = g.players[0].deck.pop().unwrap();
    g.cards[evo as usize].def_id = CARD_CHARMELEON_EVO;
    g.players[0].deck.push(evo);
    (hooks.execute_tm_attack)(&mut g, 0);
    match g.pending.top() {
        Some(PendingStep::EvolveFromDeckChoose { remaining: 2, .. }) => {}
        other => panic!("expected EvolveFromDeckChoose, got {other:?}"),
    }
    g.step(Action::SelectSlot(1)).unwrap();
    let pos = g.players[0]
        .deck
        .as_slice()
        .iter()
        .position(|&c| c == evo)
        .unwrap();
    g.step(Action::SelectDeck(pos as u8)).unwrap();
    assert_eq!(g.players[0].bench[0].top_card().unwrap(), evo);
}


#[test]
fn delcatty_and_zinnia_move_energy() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Delcatty: interactive "any amount, any way".
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_DELCATTY);
    give_to_bench(&mut g, 0, 0, CARD_PIDGEY_OBF);
    for _ in 0..2 {
        let e = g.players[0].deck.pop().unwrap();
        g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
        g.players[0].bench[0].energies.push(e);
    }
    (hooks.use_ability)(&mut g, 0, SlotRef::Active, CARD_DELCATTY);
    assert!(matches!(g.pending.top(), Some(PendingStep::MoveEnergyAny { .. })));
    g.step(Action::SelectSlot(1)).unwrap(); // source: Bench 0
    g.step(Action::SelectSlot(0)).unwrap(); // destination: Active
    assert_eq!(g.players[0].bench[0].energies.len(), 1);
    assert_eq!(g.players[0].active.energies.len(), 1);
    g.step(Action::EndOrDone).unwrap();

    // Zinnia's Trust: switch, then move an Energy from the old Active.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_CHARMANDER);
    give_to_bench(&mut g, 0, 0, CARD_PIDGEY_OBF);
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
    g.players[0].active.energies.push(e);
    let idx = give_to_hand(&mut g, 0, CARD_ZINNIAS_TRUST);
    g.step(Action::SelectHand(idx)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ChooseOwnSlot {
            filter: SlotFilter::BenchOnly,
            purpose: SlotPurpose::SwitchSelfThenMoveEnergy { move_all: false },
            ..
        })
    ));
    g.step(Action::SelectSlot(1)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::MoveEnergyChoice {
            source: Some(SlotRef::Bench(0)),
            destination: Some(SlotRef::Active),
            ..
        })
    ));
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    assert_eq!(g.players[0].active.top_card().map(|c| g.cards[c as usize].def_id), Some(CARD_PIDGEY_OBF));
    assert_eq!(g.players[0].active.energies.len(), 1);
    assert_eq!(g.players[0].bench[0].energies.len(), 0);
}


#[test]
fn reveal_hand_attacks_expose_opponent_hand() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ESPURR);
    assert!(g.observe_view(0).opp_revealed_hand.is_empty());
    assert!((hooks.execute_attack)(&mut g, 0, CARD_ESPURR, 0));
    assert!(!g.observe_view(0).opp_revealed_hand.is_empty());

    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PIDOVE);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_PIDOVE, 0));
    assert!(!g.observe_view(0).opp_revealed_hand.is_empty());

    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_YANMA);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_YANMA, 0));
    assert_eq!(g.players[1].active.damage, 20);
    assert!(!g.observe_view(0).opp_revealed_hand.is_empty());
}


#[test]
fn blipbug_prize_look_and_tyme_guess() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Blipbug: look at one of the opponent's face-down Prizes.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_BLIPBUG);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_BLIPBUG, 0));
    assert!(matches!(g.pending.top(), Some(PendingStep::LookAtOpponentPrize { .. })));
    g.step(Action::SelectNumber(0)).unwrap();
    let view = g.observe_view(0);
    assert!(view.opp_revealed_prizes[0].is_some());

    // Tyme: choose a Pokémon, then the opponent guesses its HP; one side draws 4.
    let mut g = setup_turn2_p0();
    let p0_hand = g.players[0].hand.len();
    let p1_hand = g.players[1].hand.len();
    let idx = give_to_hand(&mut g, 0, CARD_TYME);
    assert!((hooks.can_play_trainer)(&g, 0, CARD_TYME));
    g.step(Action::SelectHand(idx)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::TymeChoosePokemon { .. })
    ));
    let mon_idx = (0..g.players[0].hand.len() as u8)
        .find(|&i| g.legal_mask()[Action::SelectHand(i).encode()])
        .expect("a Pokémon in hand to show");
    g.step(Action::SelectHand(mon_idx)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ChooseOption {
            player: 1,
            purpose: OptionPurpose::TymeGuessGroup { .. },
            count: 5,
        })
    ));
    g.step(Action::SelectNumber(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ChooseOption {
            player: 1,
            purpose: OptionPurpose::TymeGuess { .. },
            count: 10,
        })
    ));
    g.step(Action::SelectNumber(0)).unwrap();
    let d0 = g.players[0].hand.len() as i32 - p0_hand as i32;
    let d1 = g.players[1].hand.len() as i32 - p1_hand as i32;
    assert!(d0 + d1 == 4, "expected one player to draw 4, got {d0}/{d1}");
}


#[test]
fn milotic_return_lock_and_scovillain_dual_type() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Milotic: the opponent's Pokémon in play cannot be returned to hand.
    let mut g = setup_turn2_p0();
    assert!(!(hooks.query_cannot_return_pokemon_to_hand)(&g, 0, SlotRef::Active));
    give_to_bench(&mut g, 1, 0, CARD_MILOTIC);
    assert!((hooks.query_cannot_return_pokemon_to_hand)(&g, 0, SlotRef::Active));

    // Scovillain ex is Fire/Grass: Fire Weakness is doubled even though its
    // printed type is Grass.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_SCOVILLAIN_EX);
    set_active(&mut g, 1, CARD_DIPPLIN);
    g.deal_active_damage(0, 50);
    assert_eq!(g.players[1].active.damage, 100);
}


#[test]
fn charmeleon_effect_shield_and_eevee_distinct_energy() {
    init_standard();

    // Charmeleon blocks attack effects (Burned) but not damage.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, 56); // Fire Pokémon with Heat Wave (30 + Burned)
    set_active(&mut g, 1, CARD_CHARMELEON_EFFECT);
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
    g.players[0].active.energies.push(e);
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[1].active.damage, 30);
    assert!(!g.players[1].active.conditions.has(SC::BURNED));

    // Control: without Charmeleon the effect applies.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, 56);
    let e = g.players[0].deck.pop().unwrap();
    g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
    g.players[0].active.energies.push(e);
    g.step(Action::Attack(0)).unwrap();
    assert!(g.players[1].active.conditions.has(SC::BURNED));

    // Eevee: up to 3 Basic Energy of different types.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_EEVEE);
    let mut energies = [0u8; 3];
    for (k, slot) in energies.iter_mut().enumerate() {
        let c = g.players[0].deck.pop().unwrap();
        g.cards[c as usize].def_id = k as u16; // Fire / Water / Grass
        *slot = c;
    }
    for c in energies {
        g.players[0].deck.push(c);
    }
    (script_hooks().unwrap().execute_attack)(&mut g, 0, CARD_EEVEE, 0);
    for c in energies {
        let pos = g.players[0].deck.as_slice().iter().position(|&x| x == c).unwrap();
        g.step(Action::SelectDeck(pos as u8)).unwrap();
    }
    let hand_defs: Vec<u16> = g.players[0]
        .hand
        .as_slice()
        .iter()
        .map(|&c| g.cards[c as usize].def_id)
        .collect();
    assert!(hand_defs.contains(&0) && hand_defs.contains(&1) && hand_defs.contains(&2));
}


#[test]
fn persian_mime_jr_and_mr_mime() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Persian ex: reveal top 10 and copy an attack, then shuffle them back.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PERSIAN_EX);
    let top = g.players[1].deck.pop().unwrap();
    g.cards[top as usize].def_id = CARD_PIDGEY_OBF;
    g.players[1].deck.push(top);
    let deck_before = g.players[1].deck.len();
    assert!((hooks.execute_attack)(&mut g, 0, CARD_PERSIAN_EX, 0));
    assert!(matches!(g.pending.top(), Some(PendingStep::ChooseRevealedAttack { .. })));
    assert!(!g.step_ctx.top_deck_selected.is_empty());
    let pos = g
        .step_ctx
        .top_deck_selected
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_PIDGEY_OBF)
        .unwrap();
    g.step(Action::SelectNumber(pos as u8)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ChooseRevealedAttackIndex { .. })
    ));
    g.step(Action::SelectNumber(0)).unwrap();
    assert!(g.step_ctx.top_deck_selected.is_empty());
    assert_eq!(g.players[1].deck.len(), deck_before);

    // Mime Jr.: the opponent's Active attack is scheduled for execution.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MIME_JR);
    set_active(&mut g, 1, CARD_PIDGEY_OBF);
    assert!((hooks.execute_attack)(&mut g, 0, CARD_MIME_JR, 0));
    match g.pending.top() {
        Some(PendingStep::ExecuteCopiedAttack { source_def, .. }) => {
            assert_eq!(source_def, CARD_PIDGEY_OBF)
        }
        other => panic!("expected ExecuteCopiedAttack, got {other:?}"),
    }

    // Mr. Mime: reveal hand and use a Supporter effect found there.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_MR_MIME);
    let supp = g.players[1].hand.get(0).unwrap();
    g.cards[supp as usize].def_id = CARD_TYME;
    let mon = g.players[1].hand.get(1).unwrap();
    g.cards[mon as usize].def_id = CARD_PIDGEY_OBF;
    assert!((hooks.execute_attack)(&mut g, 0, CARD_MR_MIME, 0));
    assert_eq!(g.players[0].revealed_opp_hand_turn, g.turn);
}


#[test]
fn relicanth_patrol_cap_and_backtrack_badge() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Relicanth: an evolved Pokémon can use its pre-evolution's attack.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, 22); // Charmander
    let evo = g.players[0].deck.pop().unwrap();
    g.cards[evo as usize].def_id = CARD_CHARMELEON_EVO;
    g.players[0].active.pokemon_stack.push(evo);
    give_to_bench(&mut g, 0, 0, CARD_RELICANTH);
    for _ in 0..2 {
        let e = g.players[0].deck.pop().unwrap();
        g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
        g.players[0].active.energies.push(e);
    }
    assert!(g.legal_mask()[Action::Attack(2).encode()]);
    g.step(Action::Attack(2)).unwrap();
    assert_eq!(g.players[1].active.damage, 30);

    // Patrol Cap: the opponent's mill is blocked while the holder is Active.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PIDGEY_OBF);
    let idx = give_to_hand(&mut g, 0, CARD_PATROL_CAP);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    set_active(&mut g, 1, 84); // Mountain Mashing mills 1
    let e = g.players[1].deck.pop().unwrap();
    g.cards[e as usize].def_id = 16; // Basic Fighting Energy
    g.players[1].active.energies.push(e);
    g.active_player = 1;
    g.turn = 2;
    assert!((hooks.query_prevent_deck_discard)(&g, 0));
    let discard_before = g.players[0].discard.len();
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[0].discard.len(), discard_before);

    // Backtrack Badge: the holder's attack coin flips are re-flipped.
    // Find a seed whose first flip differs from the second.
    let mut seed = 1u64;
    let (first, second) = loop {
        let mut rng = ct_core::rng::Rng::from_seed(seed);
        let a = rng.flip_coin();
        let b = rng.flip_coin();
        if a != b {
            break (a, b);
        }
        seed += 1;
    };
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_LECHONK);
    for _ in 0..3 {
        let e = g.players[0].deck.pop().unwrap();
        g.cards[e as usize].def_id = CARD_FIRE_ENERGY;
        g.players[0].active.energies.push(e);
    }
    let idx = give_to_hand(&mut g, 0, CARD_BACKTRACK_BADGE);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    g.rng = ct_core::rng::Rng::from_seed(seed);
    g.step(Action::Attack(0)).unwrap();
    let expected = if second { 70 } else { 0 };
    assert_eq!(g.players[1].active.damage, expected);
}

#[test]
fn fan_rotom_fan_call_filters_colorless_pokemon_up_to_100_hp() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    const CARD_FAN_ROTOM: u16 = 1501; // Basic, Colorless, 70 HP
    const CARD_HOOTHOOT: u16 = 1497; // Basic, Colorless, 70 HP (valid)
    const CARD_NOCTOWL_100: u16 = 1498; // Stage 1, Colorless, 100 HP (valid)
    const CARD_NOCTOWL_110: u16 = 1123; // Stage 1, Colorless, 110 HP (HP > 100)
    const CARD_BOUFFALANT_120: u16 = 749; // Basic, Colorless, 120 HP (HP > 100)
    const CARD_VAROOM_70: u16 = 1366; // Basic, Metal, 70 HP (non-Colorless)

    let mut g = setup_turn2_p0();
    g.turn = 1;
    set_active(&mut g, 0, CARD_FAN_ROTOM);

    assert!((hooks.can_use_ability)(&g, 0, SlotRef::Active, CARD_FAN_ROTOM));
    (hooks.use_ability)(&mut g, 0, SlotRef::Active, CARD_FAN_ROTOM);

    let filter = match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, ..
        }) => {
            assert_eq!(
                filter,
                CardFilter::PokemonOfTypeMaxHp(ct_core::types::EnergyType::Colorless, 100)
            );
            assert_eq!(remaining, 3);
            filter
        }
        other => panic!("expected Fan Call SearchDeck pending step, got {other:?}"),
    };

    assert!(ct_core::effect::matches_card_filter(CARD_HOOTHOOT, filter));
    assert!(ct_core::effect::matches_card_filter(CARD_NOCTOWL_100, filter));
    assert!(!ct_core::effect::matches_card_filter(CARD_NOCTOWL_110, filter));
    assert!(!ct_core::effect::matches_card_filter(CARD_BOUFFALANT_120, filter));
    assert!(!ct_core::effect::matches_card_filter(CARD_VAROOM_70, filter));
}

#[test]
fn palafin_justice_kick_requires_bench_move() {
    init_standard();
    let hooks = script_hooks().expect("standard hooks");

    // Palafin started in the Active Spot: Justice Kick does nothing.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PALAFIN_OBF_62);
    for _ in 0..2 {
        let c = g.players[0].deck.pop().unwrap();
        g.cards[c as usize].def_id = CARD_WATER_ENERGY;
        g.players[0].active.energies.push(c);
    }
    assert!((hooks.execute_attack)(&mut g, 0, CARD_PALAFIN_OBF_62, 1));
    assert_eq!(g.players[1].active.damage, 0, "no Bench move = no damage");

    // Moved from the Bench to the Active Spot this turn: full 210 damage.
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_PALAFIN_OBF_62);
    for _ in 0..2 {
        let c = g.players[0].deck.pop().unwrap();
        g.cards[c as usize].def_id = CARD_WATER_ENERGY;
        g.players[0].active.energies.push(c);
    }
    g.players[0].active.moved_to_active_turn = g.turn;
    assert!((hooks.execute_attack)(&mut g, 0, CARD_PALAFIN_OBF_62, 1));
    assert_eq!(g.players[1].active.damage, 210);
}
