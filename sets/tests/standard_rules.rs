use ct_core::action::Action;
use ct_core::cards::CARD_FIRE_ENERGY;
use ct_core::effect::{query_ability_locked, query_bench_limit, query_max_hp};
use ct_core::invariants::{check_invariants, check_mask_totality};
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::SlotRef;
use ct_sets::decks::{
    DECK_CHARIZARD_PIDGEOT, DECK_DRAGAPULT, DECK_GARDEVOIR, DECK_RAGING_BOLT, all_meta_decks,
    lookup_print, parse_ptcgl_decklist,
};
use ct_sets::generated_cards::*;
use ct_sets::init_standard;

#[test]
fn test_ptcgl_import_and_reprint_merging() {
    init_standard();

    // All 4 meta decks must parse cleanly into 60-card decks
    let decks = all_meta_decks().expect("all 4 meta decks should parse");
    assert_eq!(decks.len(), 4);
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
