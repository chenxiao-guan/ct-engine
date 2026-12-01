use ct_core::action::Action;
use ct_core::cards::{CARD_FIRE_ENERGY, CARD_GRASS_ENERGY, card_def};
use ct_core::effect::{matches_card_filter, query_ability_locked, query_bench_limit, query_max_hp};
use ct_core::invariants::{check_invariants, check_mask_totality};
use ct_core::pending::{CardFilter, PendingStep, SearchDest};
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{CardDefId, CardFlags, CardKind, SlotRef};
use ct_sets::decks::{
    DECK_CHARIZARD_PIDGEOT, DECK_DRAGAPULT, DECK_GARDEVOIR, DECK_RAGING_BOLT, all_meta_decks,
    lookup_print, parse_ptcgl_decklist,
};
use ct_sets::generated_cards::*;

/// 1657 is one of the ids tagged with `CardFlags::IS_FUTURE` by the script patch.
const CARD_FUTURE_PROBE: CardDefId = 1657;
use ct_sets::init_standard;

#[test]
fn test_ptcgl_import_and_reprint_merging() {
    init_standard();

    // All 4 meta decks must parse cleanly into 60-card decks
    let decks = all_meta_decks().expect("all 4 meta decks should parse");
    assert!(decks.len() >= 20, "expected flagship + Limitless meta decks");
    for (name, deck) in &decks {
        assert_eq!(deck.len(), 60, "{name} should have 60 cards");
    }

    // Reprint merging: Nest Ball SVI 181 and Nest Ball PAF 84 map to the exact same Functional CardDefId
    let nest_svi = lookup_print("SVI", "181").expect("Nest Ball SVI 181");
    let nest_paf = lookup_print("PAF", "84").expect("Nest Ball PAF 84");
    assert_eq!(nest_svi, nest_paf, "Nest Ball reprints must merge into one Functional Card ID");

    // Charizard ex OBF 125 and PAF 54 merge into one Functional CardDefId
    let zard_obf = lookup_print("OBF", "125").expect("Charizard ex OBF 125");
    let zard_paf = lookup_print("PAF", "54").expect("Charizard ex PAF 54");
    assert_eq!(zard_obf, zard_paf, "Charizard ex reprints must merge");

    // Invalid >4 copies rejected
    let bad = format!(
        "5 Nest Ball SVI 181\n55 Basic {{R}} Energy SVE 2\n"
    );
    assert!(parse_ptcgl_decklist(&bad).is_err());

    let _ = (
        DECK_CHARIZARD_PIDGEOT,
        DECK_DRAGAPULT,
        DECK_GARDEVOIR,
        DECK_RAGING_BOLT,
    );
}

#[test]
fn test_search_deck_allow_fail_to_find_and_gust_switch() {
    init_standard();
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    // Put Charmander, Nest Ball, Boss's Orders in P0's opening hand
    d0[0] = CARD_CHARMANDER_OBF;
    d0[1] = CARD_NEST_BALL;
    d0[2] = CARD_BOSS_ORDERS;
    d0[3] = CARD_JUDGE;
    d0[15] = CARD_PIDGEY_OBF; // In deck

    // P1 has 2 Basics in opening hand
    d1[0] = CARD_DREEPY_TWM;
    d1[1] = CARD_HAWLUCHA_SVI;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 77);
    // Setup: P0 active = Charmander (idx 0), P1 active = Dreepy (idx 0)
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    // P0 bench: Done; P1 bench: Hawlucha (idx 0) -> auto-completes since no more basics!
    g.step(Action::EndOrDone).unwrap();
    g.step(Action::SelectHand(0)).unwrap();

    assert_eq!(g.phase, GamePhase::PlayerTurn);
    assert_eq!(g.active_player, 1);
    // P1 ends turn 1 -> now Turn 2, P0's turn (can play Supporters!)
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.active_player, 0);
    assert_eq!(g.turn, 2);

    // P0 plays Nest Ball (hand idx 0) -> SearchDeck with allow_fail_to_find = true!
    let nest_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_NEST_BALL)
        .unwrap() as u8;
    g.step(Action::SelectHand(nest_idx)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::SearchDeck {
            allow_fail_to_find: true,
            ..
        })
    ));
    // Verify fail-to-find (EndOrDone) is legal even when Pidgey is in deck!
    let mask = g.legal_mask();
    assert!(mask[Action::EndOrDone.encode()]);
    check_mask_totality(&g).unwrap();
    // Choose fail-to-find
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.players[0].bench_count(), 0);
    check_invariants(&g).unwrap();

    // P0 plays Boss's Orders -> GustSwitch P1's Hawlucha (bench 0) to Active!
    let boss_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_BOSS_ORDERS)
        .unwrap() as u8;
    g.step(Action::SelectHand(boss_idx)).unwrap();
    assert!(matches!(g.pending.top(), Some(PendingStep::GustSwitch { .. })));
    g.step(Action::SelectBench(0)).unwrap();
    let p1_active_def = g.cards[g.players[1].active.top_card().unwrap() as usize].def_id;
    assert_eq!(p1_active_def, CARD_HAWLUCHA_SVI);
    check_invariants(&g).unwrap();
}

#[test]
fn test_ability_lock_klefki_and_iron_thorns() {
    init_standard();
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    // P0: Mew ex (Active) + Pidgeot ex? Let's put Mew ex + Fezandipiti ex
    d0[0] = CARD_MEW_EX_MEW;
    d0[1] = CARD_FEZANDIPITI_EX_SFA;
    // P1: Klefki (Active) + Iron Thorns ex (Bench)
    d1[0] = CARD_KLEFKI_SVI;
    d1[1] = CARD_IRON_THORNS_EX_TWM;

    let mut g = GameState::new_with_fixed_order(d0, d1, 0, 99);
    g.step(Action::SelectHand(0)).unwrap(); // P0 active = Mew ex
    g.step(Action::SelectHand(0)).unwrap(); // P1 active = Klefki
    g.step(Action::EndOrDone).unwrap(); // P0 bench done
    g.step(Action::SelectHand(0)).unwrap(); // P1 bench = Iron Thorns ex
    g.step(Action::EndOrDone).unwrap(); // P1 bench done

    // While Klefki is Active, Mew ex (Basic) is Ability-locked!
    assert!(query_ability_locked(&g, 0, SlotRef::Active));
    // Klefki itself is NOT locked by Klefki
    assert!(!query_ability_locked(&g, 1, SlotRef::Active));
    // Even if P0 has <3 cards in hand, Mew ex Restart must be blocked
    while g.players[0].hand.len() > 2 {
        let c = g.players[0].hand.pop().unwrap();
        g.players[0].discard.push(c);
    }
    let mask = g.legal_mask();
    assert!(!mask[Action::UseAbility(0).encode()]);
    check_invariants(&g).unwrap();
}

#[test]
fn test_bravery_charm_and_jamming_tower_plus_area_zero() {
    init_standard();
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_DRIFLOON_SVI; // 70 HP Basic
    d0[1] = CARD_BRAVERY_CHARM; // +50 HP -> 120 HP
    d0[2] = CARD_TEAL_MASK_OGERPON_EX_TWM; // Tera!
    d0[3] = CARD_AREA_ZERO_UNDERDEPTHS; // Bench 8 with Tera
    d1[0] = CARD_CHARMANDER_OBF;
    d1[1] = CARD_JAMMING_TOWER;

    let mut g = GameState::new_with_fixed_order(d0, d1, 0, 123);
    g.step(Action::SelectHand(0)).unwrap(); // P0 active = Drifloon
    g.step(Action::SelectHand(0)).unwrap(); // P1 active = Charmander
    g.step(Action::SelectHand(1)).unwrap(); // P0 bench = Teal Mask Ogerpon ex (auto-completes P0 bench!)
    g.step(Action::EndOrDone).unwrap(); // P1 bench done -> Turn 1 P0!

    // Base HP of Drifloon = 70
    assert_eq!(query_max_hp(&g, 0, SlotRef::Active), 70);
    // Attach Bravery Charm to Active (slot 0)
    let charm_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_BRAVERY_CHARM)
        .unwrap() as u8;
    g.step(Action::PlayHandOnSlot {
        hand_idx: charm_idx,
        slot_idx: 0,
    })
    .unwrap();
    assert_eq!(query_max_hp(&g, 0, SlotRef::Active), 120);

    // Play Area Zero Underdepths -> P0 has Tera so bench limit = 8, P1 has no Tera so bench limit = 5!
    let az_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_AREA_ZERO_UNDERDEPTHS)
        .unwrap() as u8;
    g.step(Action::SelectHand(az_idx)).unwrap();
    assert_eq!(query_bench_limit(&g, 0), 8);
    assert_eq!(query_bench_limit(&g, 1), 5);

    // Put 90 damage on Drifloon (alive at 90/120), end turn
    g.players[0].active.damage = 90;
    g.step(Action::EndOrDone).unwrap();

    // P1 plays Jamming Tower -> Bravery Charm disabled -> Drifloon HP drops to 70 <= 90 -> immediate KO!
    let jt_idx = g.players[1]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_JAMMING_TOWER)
        .unwrap() as u8;
    g.step(Action::SelectHand(jt_idx)).unwrap();
    assert!(g.players[0].active.is_empty(), "Drifloon should be KO'd immediately by Jamming Tower");
    check_invariants(&g).unwrap();
}

#[test]
fn test_budew_item_lock() {
    init_standard();
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d0[1] = CARD_NEST_BALL;
    d1[0] = CARD_BUDEW_PRE; // 0-cost attack Itchy Pollen!

    let mut g = GameState::new_with_fixed_order(d0, d1, 0, 55);
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::EndOrDone).unwrap();
    g.step(Action::EndOrDone).unwrap();

    // Turn 1 P0 passes
    g.step(Action::EndOrDone).unwrap();
    // Turn 2 P1 uses Budew's Itchy Pollen (Attack 0, 0 energy cost!)
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[0].active.damage, 10);
    assert_eq!(g.active_player, 0);

    // Turn 3 P0 CANNOT play Nest Ball due to Item Lock!
    let nest_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_NEST_BALL)
        .unwrap() as u8;
    let mask = g.legal_mask();
    assert!(!mask[Action::SelectHand(nest_idx).encode()]);
    check_invariants(&g).unwrap();
}

#[test]
fn test_ace_spec_deck_limit_and_effects() {
    init_standard();

    // 1. Decklist validation: >1 ACE SPEC must be rejected (both duplicate and two different ACE SPECs)
    let two_diff = "1 Prime Catcher TEF 157\n1 Unfair Stamp TWM 165\n58 Basic {R} Energy SVE 2\n";
    assert!(
        parse_ptcgl_decklist(two_diff).is_err(),
        "deck with 2 different ACE SPECs must be rejected"
    );
    let two_same = "2 Prime Catcher TEF 157\n58 Basic {R} Energy SVE 2\n";
    assert!(
        parse_ptcgl_decklist(two_same).is_err(),
        "deck with 2 copies of same ACE SPEC must be rejected"
    );

    // 2. Prime Catcher (gust opponent + switch self) & Hero's Cape (+100 HP) & Unfair Stamp & Sparkling Crystal
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d0[1] = CARD_PIDGEY_OBF;
    d0[2] = CARD_PRIME_CATCHER;
    d0[3] = CARD_HEROS_CAPE;
    d0[4] = CARD_UNFAIR_STAMP;
    d1[0] = CARD_DREEPY_TWM;
    d1[1] = CARD_HAWLUCHA_SVI;

    let mut g = GameState::new_with_fixed_order(d0, d1, 0, 202);
    g.step(Action::SelectHand(0)).unwrap(); // P0 active = Charmander
    g.step(Action::SelectHand(0)).unwrap(); // P1 active = Dreepy
    g.step(Action::SelectHand(0)).unwrap(); // P0 bench = Pidgey (auto-done)
    g.step(Action::SelectHand(0)).unwrap(); // P1 bench = Hawlucha (auto-done)

    // Unfair Stamp must NOT be playable when no Pokémon was KO'd last turn
    let stamp_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_UNFAIR_STAMP)
        .unwrap() as u8;
    assert!(!g.legal_mask()[Action::SelectHand(stamp_idx).encode()]);

    // Hero's Cape gives +100 HP (Charmander 60 -> 160)
    let cape_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_HEROS_CAPE)
        .unwrap() as u8;
    g.step(Action::PlayHandOnSlot {
        hand_idx: cape_idx,
        slot_idx: 0,
    })
    .unwrap();
    assert_eq!(query_max_hp(&g, 0, SlotRef::Active), 160);

    // Prime Catcher gusts P1's Hawlucha to Active, then switches P0's Pidgey to Active!
    let pc_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_PRIME_CATCHER)
        .unwrap() as u8;
    g.step(Action::SelectHand(pc_idx)).unwrap();
    g.step(Action::SelectBench(0)).unwrap(); // Gust P1 Hawlucha
    g.step(Action::SelectBench(0)).unwrap(); // Switch P0 Pidgey
    assert_eq!(
        g.cards[g.players[1].active.top_card().unwrap() as usize].def_id,
        CARD_HAWLUCHA_SVI
    );
    assert_eq!(
        g.cards[g.players[0].active.top_card().unwrap() as usize].def_id,
        CARD_PIDGEY_OBF
    );

    // Simulate KO last turn -> Unfair Stamp becomes legal -> P0 draws 5, P1 draws 2!
    g.turn = 3;
    g.players[0].last_ko_turn = 2;
    let stamp_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_UNFAIR_STAMP)
        .unwrap() as u8;
    assert!(g.legal_mask()[Action::SelectHand(stamp_idx).encode()]);
    g.step(Action::SelectHand(stamp_idx)).unwrap();
    assert_eq!(g.players[0].hand.len(), 5);
    assert_eq!(g.players[1].hand.len(), 2);
    check_invariants(&g).unwrap();
}

#[test]
fn test_sparkling_crystal_tera_discount() {
    init_standard();
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    // Teal Mask Ogerpon ex (Tera, attack cost [Grass, Grass, Grass] -> with Sparkling Crystal needs only 2 Grass!)
    d0[0] = CARD_TEAL_MASK_OGERPON_EX_TWM;
    d0[1] = CARD_SPARKLING_CRYSTAL;
    d0[2] = ct_core::cards::CARD_GRASS_ENERGY;
    d0[3] = ct_core::cards::CARD_GRASS_ENERGY;
    d1[0] = CARD_CHARMANDER_OBF;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 303);
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::EndOrDone).unwrap();
    g.step(Action::EndOrDone).unwrap();

    // P1 ends turn 1 -> Turn 2 P0
    g.step(Action::EndOrDone).unwrap();
    // Attach 1 Grass Energy manually + 1 via Teal Dance = 2 Grass Energies (not enough for 3-Grass cost yet!)
    let g_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == ct_core::cards::CARD_GRASS_ENERGY)
        .unwrap() as u8;
    g.step(Action::PlayHandOnSlot {
        hand_idx: g_idx,
        slot_idx: 0,
    })
    .unwrap();
    g.step(Action::UseAbility(0)).unwrap(); // Teal Dance attaches 2nd Grass Energy
    assert!(!g.legal_mask()[Action::Attack(0).encode()], "needs 3 Grass without Crystal");

    // Attach Sparkling Crystal to Tera Active -> Attack 0 becomes legal with only 2 Grass!
    let sc_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_SPARKLING_CRYSTAL)
        .unwrap() as u8;
    g.step(Action::PlayHandOnSlot {
        hand_idx: sc_idx,
        slot_idx: 0,
    })
    .unwrap();
    assert!(
        g.legal_mask()[Action::Attack(0).encode()],
        "Sparkling Crystal should discount Tera attack cost by 1"
    );
    check_invariants(&g).unwrap();
}

#[test]
fn test_six_special_mechanics_hooks() {
    init_standard();
    use ct_sets::scripts::special_mechanics::*;

    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    // P0: Charmander Active, Pidgey Bench, Jet Energy, Luminous Energy, Pokégear 3.0, Fossil, TM Turbo Energize
    d0[0] = CARD_CHARMANDER_OBF;
    d0[1] = CARD_PIDGEY_OBF;
    d0[2] = CARD_JET_ENERGY;
    d0[3] = 170; // Antique Dome Fossil
    d0[4] = CARD_POKEGEAR_30;
    d0[5] = CARD_TM_TURBO_ENERGIZE;
    d0[14] = CARD_IONO; // Top-7 deck contains Iono for Pokégear 3.0!

    // P1: Charmander Active, Rocky Helmet, Legacy Energy
    d1[0] = CARD_CHARMANDER_OBF;
    d1[1] = CARD_PIDGEY_OBF;
    d1[2] = CARD_ROCKY_HELMET;
    d1[3] = CARD_LEGACY_ENERGY;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 404);
    g.step(Action::SelectHand(0)).unwrap(); // P0 active = Charmander
    g.step(Action::SelectHand(0)).unwrap(); // P1 active = Charmander
    g.step(Action::SelectHand(0)).unwrap(); // P0 bench[0] = Pidgey (auto-done)
    g.step(Action::SelectHand(0)).unwrap(); // P1 bench[0] = Pidgey (auto-done)

    // Turn 1 P1: Attach Rocky Helmet + Legacy Energy to P1 Active, end turn
    let rh_idx = g.players[1]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_ROCKY_HELMET)
        .unwrap() as u8;
    g.step(Action::PlayHandOnSlot {
        hand_idx: rh_idx,
        slot_idx: 0,
    })
    .unwrap();
    let leg_idx = g.players[1]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_LEGACY_ENERGY)
        .unwrap() as u8;
    g.step(Action::PlayHandOnSlot {
        hand_idx: leg_idx,
        slot_idx: 0,
    })
    .unwrap();
    g.step(Action::EndOrDone).unwrap();

    // Turn 2 P0:
    // 1. Play Antique Dome Fossil (Item -> 60 HP Basic Bench!)
    let fos_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == 170)
        .unwrap() as u8;
    g.step(Action::SelectHand(fos_idx)).unwrap();
    assert_eq!(g.players[0].bench_count(), 2);
    assert_eq!(query_max_hp(&g, 0, SlotRef::Bench(1)), 60);

    // 2. Play Pokégear 3.0 -> SearchTopDeck(7, Supporter) -> pick Iono!
    let pg_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_POKEGEAR_30)
        .unwrap() as u8;
    g.step(Action::SelectHand(pg_idx)).unwrap();
    assert!(matches!(g.pending.top(), Some(PendingStep::SearchTopDeck { .. })));
    // Fail-to-find or pick legal deck card
    g.step(Action::EndOrDone).unwrap();

    // 3. Attach Jet Energy to Bench[0] (Pidgey) -> auto-switches Pidgey to Active!
    let jet_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_JET_ENERGY)
        .unwrap() as u8;
    g.step(Action::PlayHandOnSlot {
        hand_idx: jet_idx,
        slot_idx: 1, // Bench[0]
    })
    .unwrap();
    assert_eq!(
        g.cards[g.players[0].active.top_card().unwrap() as usize].def_id,
        CARD_PIDGEY_OBF,
        "Jet Energy should switch Benched Pokémon to Active"
    );

    // 4. Attach TM: Turbo Energize -> Attack(3) becomes legal with 1 Colorless (Jet Energy)!
    let tm_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_TM_TURBO_ENERGIZE)
        .unwrap() as u8;
    g.step(Action::PlayHandOnSlot {
        hand_idx: tm_idx,
        slot_idx: 0,
    })
    .unwrap();
    assert!(g.legal_mask()[Action::Attack(3).encode()], "TM slot 3 attack should be legal");

    // 5. Instead of TM, use Pidgey's Attack(0) (Gust 20 dmg) into P1's Rocky Helmet -> P0 takes 20 recoil!
    //    AND TM: Turbo Energize auto-discards at end of P0's turn!
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[1].active.damage, 20);
    assert_eq!(g.players[0].active.damage, 20, "Rocky Helmet should deal 20 recoil");
    assert!(
        g.players[0].active.tools.is_empty(),
        "TM Tool should auto-discard at end of turn"
    );
    check_invariants(&g).unwrap();
}

#[test]
fn test_ciphermaniac_top_deck_order_and_fail_to_find_conservation() {
    init_standard();
    // d0: Charmander active, Ciphermaniac + Pidgey in hand; d1: two Basics.
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d0[1] = 1140; // Ciphermaniac's Codebreaking
    d0[2] = CARD_PIDGEY_OBF;
    d1[0] = CARD_DREEPY_TWM;
    d1[1] = CARD_HAWLUCHA_SVI;

    let setup = || {
        let mut g = GameState::new_with_fixed_order(d0, d1, 1, 1234);
        g.step(Action::SelectHand(0)).unwrap(); // P0 active Charmander
        g.step(Action::SelectHand(0)).unwrap(); // P1 active Dreepy
        g.step(Action::EndOrDone).unwrap(); // P0 no bench
        g.step(Action::SelectHand(0)).unwrap(); // P1 bench Hawlucha
        assert_eq!(g.phase, GamePhase::PlayerTurn);
        g.step(Action::EndOrDone).unwrap(); // P1 ends T1 -> P0 T2
        assert_eq!(g.active_player, 0);
        g
    };

    // --- fail-to-find after one selection: the selected card must return to deck.
    {
        let mut g = setup();
        let idx = g.players[0]
            .hand
            .as_slice()
            .iter()
            .position(|&c| g.cards[c as usize].def_id == 1140)
            .unwrap() as u8;
        g.step(Action::SelectHand(idx)).unwrap();
        assert!(matches!(
            g.pending.top(),
            Some(PendingStep::SearchDeck {
                dest: ct_core::pending::SearchDest::TopDeck,
                remaining: 2,
                ..
            })
        ));
        let picked = g.players[0].deck.get(0).unwrap();
        g.step(Action::SelectDeck(0)).unwrap();
        assert_eq!(g.step_ctx.top_deck_selected.as_slice(), &[picked]);
        check_invariants(&g).unwrap();
        g.step(Action::EndOrDone).unwrap();
        assert!(g.step_ctx.top_deck_selected.is_empty());
        check_invariants(&g).unwrap();
        assert!(g.players[0].deck.as_slice().contains(&picked));
    }

    // --- success: search 2, shuffle, then put selected on top in order.
    {
        let mut g = setup();
        let idx = g.players[0]
            .hand
            .as_slice()
            .iter()
            .position(|&c| g.cards[c as usize].def_id == 1140)
            .unwrap() as u8;
        g.step(Action::SelectHand(idx)).unwrap();
        let first = g.players[0].deck.get(0).unwrap();
        g.step(Action::SelectDeck(0)).unwrap();
        let second_idx = 5usize.min(g.players[0].deck.len() - 1);
        let second = g.players[0].deck.get(second_idx).unwrap();
        g.step(Action::SelectDeck(second_idx as u8)).unwrap();
        assert!(g.step_ctx.top_deck_selected.is_empty());
        let len = g.players[0].deck.len();
        assert_eq!(g.players[0].deck.get(len - 1), Some(second), "last selected is on top");
        assert_eq!(g.players[0].deck.get(len - 2), Some(first), "first selected is below it");
        check_invariants(&g).unwrap();
    }
}

/// Cyrano (SSP 170) must search interactively, not grab ex cards from the top of the deck.
#[test]
fn test_cyrano_searches_deck_for_ex_interactively() {
    init_standard();
    const CARD_CYRANO: CardDefId = 1695;
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF; // opening active
    d0[1] = CARD_CYRANO; // opening hand
    // Indices 0..7 are the opening hand, 7..13 the prizes; keep the targets below both.
    d0[20] = CARD_PIDGEOT_EX_OBF;
    d0[21] = CARD_CHARIZARD_EX_OBF;
    d1[0] = CARD_DREEPY_TWM;
    d1[1] = CARD_HAWLUCHA_SVI;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 77);
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::EndOrDone).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.active_player, 0);
    assert_eq!(g.turn, 2);

    let hand_before = g.players[0].hand.as_slice().len();
    let deck_before = g.players[0].deck.as_slice().len();
    let cyrano_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_CYRANO)
        .expect("Cyrano in opening hand") as u8;

    g.step(Action::SelectHand(cyrano_idx)).unwrap();

    // The card must ask, not resolve: pending SearchDeck for Pokemon ex, up to 3.
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter,
            remaining,
            dest,
            allow_fail_to_find,
            ..
        }) => {
            assert_eq!(filter, CardFilter::PokemonEx);
            assert_eq!(remaining, 3);
            assert_eq!(dest, SearchDest::Hand);
            assert!(allow_fail_to_find);
        }
        other => panic!("expected SearchDeck, got {other:?}"),
    }
    assert_eq!(g.players[0].hand.as_slice().len(), hand_before - 1, "only Cyrano left the hand");
    assert_eq!(g.players[0].deck.as_slice().len(), deck_before, "nothing drawn yet");

    // Only the ex cards in the deck are offered, plain energy is not.
    let is_ex = |g: &GameState| -> Vec<usize> {
        g.players[0]
            .deck
            .as_slice()
            .iter()
            .enumerate()
            .filter(|(_, &c)| {
                let def = card_def(g.cards[c as usize].def_id);
                def.kind == CardKind::Pokemon && def.flags.contains(CardFlags::IS_EX)
            })
            .map(|(i, _)| i)
            .collect()
    };
    let mask = g.legal_mask();
    let ex_indices = is_ex(&g);
    assert_eq!(ex_indices.len(), 2, "two ex cards are in the deck");
    for &i in &ex_indices {
        assert!(mask[Action::SelectDeck(i as u8).encode()]);
    }
    let energy_idx = g.players[0]
        .deck
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_FIRE_ENERGY)
        .unwrap();
    assert!(!mask[Action::SelectDeck(energy_idx as u8).encode()]);

    // Pick both ex cards, then finish: 2 cards to hand, deck shuffled afterwards.
    for _ in 0..2 {
        let idx = is_ex(&g)[0];
        g.step(Action::SelectDeck(idx as u8)).unwrap();
    }
    assert_eq!(g.players[0].hand.as_slice().len(), hand_before + 1);
    assert!(g.pending.top().is_some(), "remaining target still open");
    g.step(Action::EndOrDone).unwrap();
    assert!(g.pending.top().is_none());
    check_invariants(&g).unwrap();
}

/// Dawn (PFL 87) must ask for Basic / Stage 1 / Stage 2 separately instead of
/// silently grabbing the Stage 1 from the top of the deck.
#[test]
fn test_dawn_prompts_basic_stage1_stage2() {
    init_standard();
    const CARD_DAWN: CardDefId = 2584;
    let charmeleon = lookup_print("PAF", "8").expect("Charmeleon PAF 8");
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d0[1] = CARD_DAWN;
    // Indices 0..7 are the opening hand, 7..13 the prizes; keep the targets below both.
    d0[20] = CARD_PIDGEY_OBF; // Basic
    d0[21] = charmeleon; // Stage 1
    d0[22] = CARD_CHARIZARD_EX_OBF; // Stage 2
    d1[0] = CARD_DREEPY_TWM;
    d1[1] = CARD_HAWLUCHA_SVI;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 77);
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::EndOrDone).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::EndOrDone).unwrap();

    let hand_before = g.players[0].hand.as_slice().len();
    let deck_before = g.players[0].deck.as_slice().len();
    let dawn_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_DAWN)
        .expect("Dawn in opening hand") as u8;
    g.step(Action::SelectHand(dawn_idx)).unwrap();

    assert_eq!(g.players[0].hand.as_slice().len(), hand_before - 1);
    assert_eq!(g.players[0].deck.as_slice().len(), deck_before, "no auto-pick before asking");

    let mut prompts = Vec::new();
    for _ in 0..3 {
        match g.pending.top() {
            Some(PendingStep::SearchDeck {
                filter, remaining, dest, ..
            }) => {
                assert_eq!(remaining, 1);
                assert_eq!(dest, SearchDest::Hand);
                prompts.push(filter);
            }
            other => panic!("expected SearchDeck, got {other:?}"),
        }
        g.step(Action::EndOrDone).unwrap();
    }
    assert_eq!(
        prompts,
        vec![
            CardFilter::BasicPokemon,
            CardFilter::Stage1Pokemon,
            CardFilter::Stage2Pokemon,
        ]
    );
    assert!(g.pending.top().is_none());
    assert_eq!(g.players[0].hand.as_slice().len(), hand_before - 1, "declining all takes nothing");
    check_invariants(&g).unwrap();
}

/// The deck-search filters added for the interactive-search conversions must match
/// the right card classes (they replace the old script-layer `Sel` predicates).
#[test]
fn test_deck_search_filters() {
    init_standard();
    let charmeleon = lookup_print("PAF", "8").expect("Charmeleon PAF 8");

    assert!(matches_card_filter(charmeleon, CardFilter::EvolutionPokemon));
    assert!(matches_card_filter(
        CARD_CHARIZARD_EX_OBF,
        CardFilter::EvolutionPokemon
    ));
    assert!(!matches_card_filter(
        CARD_CHARMANDER_OBF,
        CardFilter::EvolutionPokemon
    ));

    assert!(matches_card_filter(
        CARD_CHARMANDER_OBF,
        CardFilter::NonRuleBoxPokemon
    ));
    assert!(!matches_card_filter(
        CARD_CHARIZARD_EX_OBF,
        CardFilter::NonRuleBoxPokemon
    ));

    assert!(matches_card_filter(charmeleon, CardFilter::Stage1Pokemon));
    assert!(!matches_card_filter(
        CARD_CHARIZARD_EX_OBF,
        CardFilter::Stage1Pokemon
    ));

    // Future Pokemon keep their pre-existing id allowlist; patch() tags the flag.
    let future = CARD_FUTURE_PROBE;
    assert!(card_def(future).flags.contains(CardFlags::IS_FUTURE));
    assert!(matches_card_filter(future, CardFilter::FuturePokemon));
    assert!(!matches_card_filter(
        CARD_CHARMANDER_OBF,
        CardFilter::FuturePokemon
    ));

    // Brand groups are tagged by the script patch pass.
    let tr_basic = 1941;
    let tr_evolution = 1946;
    assert!(matches_card_filter(tr_basic, CardFilter::TeamRocketsPokemon));
    assert!(matches_card_filter(
        tr_basic,
        CardFilter::BasicTeamRocketsPokemon
    ));
    assert!(!matches_card_filter(
        tr_basic,
        CardFilter::EvolutionTeamRocketsPokemon
    ));
    assert!(matches_card_filter(
        tr_evolution,
        CardFilter::EvolutionTeamRocketsPokemon
    ));
    assert!(matches_card_filter(2100, CardFilter::TeamRocketsSupporter));
    assert!(!matches_card_filter(CARD_BOSS_ORDERS, CardFilter::TeamRocketsSupporter));

    assert!(matches_card_filter(1888, CardFilter::BasicHopsPokemon));
    assert!(matches_card_filter(1927, CardFilter::EthanPokemonOrBasicFireEnergy));
    assert!(matches_card_filter(
        CARD_FIRE_ENERGY,
        CardFilter::EthanPokemonOrBasicFireEnergy
    ));
    assert!(!matches_card_filter(
        CARD_GRASS_ENERGY,
        CardFilter::EthanPokemonOrBasicFireEnergy
    ));

    assert!(matches_card_filter(948, CardFilter::TmTool));
    assert!(!matches_card_filter(CARD_DEFIANCE_BAND, CardFilter::TmTool));

    // Tera Pokemon are flagged by the standard pool patching pass.
    let tera = (0..NUM_STANDARD_CARDS as u16)
        .find(|&id| card_def(id).flags.contains(CardFlags::IS_TERA))
        .expect("standard pool has a Tera Pokemon");
    assert!(matches_card_filter(tera, CardFilter::TeraPokemon));
    assert!(!matches_card_filter(
        CARD_CHARMANDER_OBF,
        CardFilter::TeraPokemon
    ));
}
