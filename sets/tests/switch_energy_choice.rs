//! Switch-self cards that also move Energy must ask for the Benched target and
//! for the Energy cards to move.

use ct_core::action::Action;
use ct_core::cards::{CARD_FIRE_ENERGY, CARD_WATER_ENERGY};
use ct_core::invariants::check_invariants;
use ct_core::pending::{PendingStep, SlotFilter, SlotPurpose};
use ct_core::state::GameState;
use ct_core::types::{CardDefId, SlotRef};
use ct_sets::generated_cards::{CARD_CHARMANDER_OBF, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_SCRAMBLE_SWITCH: CardDefId = 1711;
const CARD_ZINNIAS_TRUST: CardDefId = 3065;

fn setup_turn2_p0() -> GameState {
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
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
    g.step(Action::EndOrDone).unwrap();
    g
}

fn put_bench(g: &mut GameState, def: CardDefId) {
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[0].bench[0].pokemon_stack.push(cid);
}

fn give(g: &mut GameState, def: CardDefId) -> u8 {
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
fn scramble_switch_chooses_bench_target_and_how_many_energy_to_move() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_bench(&mut g, CARD_PIDGEY_OBF);
    attach_active(&mut g, CARD_FIRE_ENERGY);
    attach_active(&mut g, CARD_WATER_ENERGY);
    let card = give(&mut g, CARD_SCRAMBLE_SWITCH);
    g.step(Action::SelectHand(card)).unwrap();

    match g.pending.top() {
        Some(PendingStep::ChooseOwnSlot {
            filter, purpose, ..
        }) => {
            assert_eq!(filter, SlotFilter::BenchOnly);
            assert_eq!(
                purpose,
                SlotPurpose::SwitchSelfThenMoveEnergy { move_all: true }
            );
        }
        other => panic!("expected switch target prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(!legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap();

    match g.pending.top() {
        Some(PendingStep::MoveEnergyChoice {
            source,
            destination,
            remaining,
            allow_done,
            ..
        }) => {
            assert_eq!(source, Some(SlotRef::Bench(0)));
            assert_eq!(destination, Some(SlotRef::Active));
            assert_eq!(remaining, 2);
            assert!(allow_done);
        }
        other => panic!("expected post-switch energy prompt, got {other:?}"),
    }
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    assert!(g.legal_mask()[Action::EndOrDone.encode()]);
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.players[0].active.energies.len(), 1);
    assert_eq!(g.players[0].bench[0].energies.len(), 1);
    assert_eq!(
        g.cards[g.players[0].active.top_card().unwrap() as usize].def_id,
        CARD_PIDGEY_OBF
    );
    check_invariants(&g).unwrap();
}

#[test]
fn zinnias_trust_switches_then_moves_exactly_one_energy() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_bench(&mut g, CARD_PIDGEY_OBF);
    attach_active(&mut g, CARD_FIRE_ENERGY);
    let card = give(&mut g, CARD_ZINNIAS_TRUST);
    g.step(Action::SelectHand(card)).unwrap();

    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ChooseOwnSlot {
            filter: SlotFilter::BenchOnly,
            purpose: SlotPurpose::SwitchSelfThenMoveEnergy { move_all: false },
            ..
        })
    ));
    g.step(Action::SelectSlot(1)).unwrap();
    match g.pending.top() {
        Some(PendingStep::MoveEnergyChoice {
            source,
            destination,
            remaining,
            allow_done,
            ..
        }) => {
            assert_eq!(source, Some(SlotRef::Bench(0)));
            assert_eq!(destination, Some(SlotRef::Active));
            assert_eq!(remaining, 1);
            assert!(!allow_done);
        }
        other => panic!("expected exactly-one energy prompt, got {other:?}"),
    }
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    assert_eq!(g.players[0].active.energies.len(), 1);
    assert_eq!(g.players[0].bench[0].energies.len(), 0);
    assert!(
        !matches!(
            g.pending.top(),
            Some(PendingStep::MoveEnergyChoice { .. })
        ),
        "Zinnia's Trust moves exactly one Energy"
    );
    check_invariants(&g).unwrap();
}
