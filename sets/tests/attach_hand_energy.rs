//! Attach-from-hand effects: choose the Basic Energy, then its target Pokémon,
//! and optionally repeat or stop early.

use ct_core::action::Action;
use ct_core::cards::{CARD_FIRE_ENERGY, CARD_WATER_ENERGY};
use ct_core::invariants::check_invariants;
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::CardDefId;
use ct_sets::generated_cards::{CARD_LIGHTNING_ENERGY, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_CHANSEY: CardDefId = 1289;
const CARD_PIKACHU_EX: CardDefId = 3119;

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

fn set_active(g: &mut GameState, def: CardDefId) {
    let cid = g.players[0].active.top_card().unwrap();
    g.cards[cid as usize].def_id = def;
}

fn put_bench(g: &mut GameState, def: CardDefId) {
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[0].bench[0].pokemon_stack.push(cid);
}

fn empty_hand_to_discard(g: &mut GameState) {
    while let Some(c) = g.players[0].hand.pop() {
        g.players[0].discard.push(c);
    }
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

#[test]
fn chansey_attaches_chosen_basic_energy_to_chosen_pokemon() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, CARD_CHANSEY);
    put_bench(&mut g, CARD_PIDGEY_OBF);
    attach_active(&mut g, CARD_FIRE_ENERGY);
    empty_hand_to_discard(&mut g);
    let _e0 = add_to_hand(&mut g, CARD_WATER_ENERGY);
    let _e1 = add_to_hand(&mut g, CARD_FIRE_ENERGY);
    let _other = add_to_hand(&mut g, CARD_PIDGEY_OBF);

    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();
    match g.pending.top() {
        Some(PendingStep::AttachHandEnergy {
            player,
            filter: ct_core::pending::CardFilter::BasicEnergy,
            remaining: 1,
            allow_done: false,
            ..
        }) => assert_eq!(player, 0),
        other => panic!("expected attach-from-hand prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(legal[Action::SelectHand(0).encode()]);
    assert!(legal[Action::SelectHand(1).encode()]);
    assert!(!legal[Action::SelectHand(2).encode()], "Pidgey is not Basic Energy");
    g.step(Action::SelectHand(0)).unwrap();
    assert!(g.step_ctx.in_flight.is_some(), "energy is awaiting a target");
    let legal = g.legal_mask();
    assert!(legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap(); // Bench Pidgey

    assert_eq!(g.players[0].bench[0].energies.len(), 1);
    assert_eq!(
        g.cards[g.players[0].bench[0].energies.get(0).unwrap() as usize].def_id,
        CARD_WATER_ENERGY
    );
    assert_eq!(g.players[0].hand.len(), 2);
    assert!(!matches!(
        g.pending.top(),
        Some(PendingStep::AttachHandEnergy { .. })
    ));
    check_invariants(&g).unwrap();
}

#[test]
fn pikachu_ex_may_attach_one_energy_then_stop() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, CARD_PIKACHU_EX);
    put_bench(&mut g, CARD_PIDGEY_OBF);
    attach_active(&mut g, CARD_LIGHTNING_ENERGY);
    empty_hand_to_discard(&mut g);
    let _e0 = add_to_hand(&mut g, CARD_WATER_ENERGY);
    let _e1 = add_to_hand(&mut g, CARD_FIRE_ENERGY);

    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::AttachHandEnergy {
            remaining: 60,
            allow_done: true,
            ..
        })
    ));
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectSlot(1)).unwrap();
    match g.pending.top() {
        Some(PendingStep::AttachHandEnergy {
            remaining: 59,
            ..
        }) => {}
        other => panic!("expected a second optional attach prompt, got {other:?}"),
    }
    assert!(g.legal_mask()[Action::EndOrDone.encode()]);
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.players[0].bench[0].energies.len(), 1);
    assert_eq!(g.players[0].hand.len(), 1);
    check_invariants(&g).unwrap();
}
