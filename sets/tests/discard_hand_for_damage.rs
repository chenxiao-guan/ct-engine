//! Hand-discard battle effects: choose any number of matching cards, then deal
//! damage (or draw cards) based on how many were discarded.

use ct_core::action::Action;
use ct_core::cards::CARD_WATER_ENERGY;
use ct_core::invariants::check_invariants;
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::CardDefId;
use ct_sets::generated_cards::{
    CARD_CHARIZARD_EX_OBF, CARD_METAL_ENERGY, CARD_PIDGEY_OBF,
};
use ct_sets::init_standard;

const CARD_GHOLDENGO_EX: CardDefId = 909;
const CARD_GWYNN: CardDefId = 2960;

fn setup_turn2_p0() -> GameState {
    let mut d0 = [CARD_PIDGEY_OBF; 60];
    let mut d1 = [CARD_PIDGEY_OBF; 60];
    d0[0] = CARD_PIDGEY_OBF;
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
    g
}

fn set_active(g: &mut GameState, player: u8, def: CardDefId) {
    let cid = g.players[player as usize].active.top_card().unwrap();
    g.cards[cid as usize].def_id = def;
}

fn add_to_hand(g: &mut GameState, def: CardDefId) -> u8 {
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[0].hand.push(cid);
    (g.players[0].hand.len() - 1) as u8
}

fn attach_active(g: &mut GameState, def: CardDefId) {
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[0].active.energies.push(cid);
}

fn empty_hand_to_discard(g: &mut GameState) {
    while let Some(c) = g.players[0].hand.pop() {
        g.players[0].discard.push(c);
    }
}

#[test]
fn gholdengo_discards_chosen_basic_energy_and_scales_damage() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_GHOLDENGO_EX);
    set_active(&mut g, 1, CARD_CHARIZARD_EX_OBF);
    attach_active(&mut g, CARD_METAL_ENERGY);
    empty_hand_to_discard(&mut g);
    let _e0 = add_to_hand(&mut g, CARD_WATER_ENERGY);
    let _e1 = add_to_hand(&mut g, CARD_WATER_ENERGY);
    let _pidgey = add_to_hand(&mut g, CARD_PIDGEY_OBF);
    let discard_before = g.players[0].discard.len();

    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();
    match g.pending.top() {
        Some(PendingStep::DiscardHandForDamage {
            player,
            filter: ct_core::pending::CardFilter::BasicEnergy,
            remaining,
            allow_done,
            base,
            per_count,
            draw_per,
            discarded,
        }) => {
            assert_eq!(player, 0);
            assert_eq!(remaining, 60);
            assert!(allow_done);
            assert_eq!((base, per_count, draw_per, discarded), (0, 50, 0, 0));
        }
        other => panic!("expected hand-discard prompt, got {other:?}"),
    }

    // Only the two Basic Energy cards are selectable; the Pidgey is not.
    let legal = g.legal_mask();
    assert!(legal[Action::SelectHand(0).encode()]);
    assert!(legal[Action::SelectHand(1).encode()]);
    assert!(!legal[Action::SelectHand(2).encode()]);
    assert!(legal[Action::EndOrDone.encode()]);

    g.step(Action::SelectHand(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::DiscardHandForDamage { discarded: 1, .. })
    ));
    assert_eq!(g.players[0].discard.len(), discard_before + 1);
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.players[1].active.damage, 50);
    assert_eq!(g.players[0].hand.len(), 2, "one Energy and the Pidgey remain");
    check_invariants(&g).unwrap();
}

#[test]
fn gwynn_draws_three_per_discarded_rule_box_free_pokemon() {
    init_standard();
    let mut g = setup_turn2_p0();
    empty_hand_to_discard(&mut g);
    let gwynn = add_to_hand(&mut g, CARD_GWYNN);
    let p0 = add_to_hand(&mut g, CARD_PIDGEY_OBF);
    let _p1 = add_to_hand(&mut g, CARD_PIDGEY_OBF);

    g.step(Action::SelectHand(gwynn)).unwrap();
    match g.pending.top() {
        Some(PendingStep::DiscardHandForDamage {
            player,
            filter: ct_core::pending::CardFilter::NonRuleBoxPokemon,
            remaining: 2,
            allow_done: true,
            base: 0,
            per_count: 0,
            draw_per: 3,
            discarded: 0,
        }) => assert_eq!(player, 0),
        other => panic!("expected Gwynn hand-discard prompt, got {other:?}"),
    }
    let discard_before = g.players[0].discard.len();
    g.step(Action::SelectHand(p0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::DiscardHandForDamage { discarded: 1, .. })
    ));
    let hand_before_draw = g.players[0].hand.len();
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(
        g.players[0].hand.len(),
        hand_before_draw + 3,
        "Gwynn draws 3 cards for the one discarded Pokémon"
    );
    assert_eq!(g.players[0].discard.len(), discard_before + 1);
    check_invariants(&g).unwrap();
}
