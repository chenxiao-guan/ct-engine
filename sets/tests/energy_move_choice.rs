//! Energy Switch and Poppy: choose the source, destination, and specific
//! attached Energy; Poppy also stops after one of its two moves.

use ct_core::action::Action;
use ct_core::cards::{CARD_FIRE_ENERGY, CARD_WATER_ENERGY};
use ct_core::invariants::check_invariants;
use ct_core::pending::PendingStep;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, SlotRef};
use ct_sets::generated_cards::{CARD_CHARMANDER_OBF, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_ENERGY_SWITCH: CardDefId = 357;
const CARD_POPPY: CardDefId = 767;
const CARD_JET_ENERGY: CardDefId = 570;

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

fn attach(g: &mut GameState, slot: SlotRef, def: CardDefId) {
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    match slot {
        SlotRef::Active => {
            g.players[0].active.energies.push(cid);
        }
        SlotRef::Bench(b) => {
            g.players[0].bench[b as usize].energies.push(cid);
        }
    }
}

#[test]
fn energy_switch_chooses_source_destination_and_specific_basic_energy() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_bench(&mut g, CARD_PIDGEY_OBF);
    attach(&mut g, SlotRef::Active, CARD_JET_ENERGY);
    attach(&mut g, SlotRef::Active, CARD_FIRE_ENERGY);
    let card = give(&mut g, CARD_ENERGY_SWITCH);
    assert!(g.legal_mask()[Action::SelectHand(card).encode()]);
    g.step(Action::SelectHand(card)).unwrap();

    match g.pending.top() {
        Some(PendingStep::MoveEnergyChoice {
            source,
            destination,
            remaining,
            allow_done,
            include_basic_energy,
            include_special_energy,
            ..
        }) => {
            assert_eq!(source, None);
            assert_eq!(destination, None);
            assert_eq!(remaining, 1);
            assert!(!allow_done);
            assert!(include_basic_energy);
            assert!(!include_special_energy);
        }
        other => panic!("expected energy-move prompt, got {other:?}"),
    }

    let legal = g.legal_mask();
    assert!(legal[Action::SelectSlot(0).encode()]);
    assert!(
        !legal[Action::SelectSlot(1).encode()],
        "the bench has no Basic Energy to move"
    );
    g.step(Action::SelectSlot(0)).unwrap(); // source = Active
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::MoveEnergyChoice {
            source: Some(SlotRef::Active),
            destination: None,
            ..
        })
    ));
    assert!(g.legal_mask()[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap(); // destination = Bench

    let legal = g.legal_mask();
    assert!(
        !legal[Action::SelectActiveEnergy(0).encode()],
        "the Special Energy at index 0 must be filtered out"
    );
    assert!(legal[Action::SelectActiveEnergy(1).encode()]);
    g.step(Action::SelectActiveEnergy(1)).unwrap();

    assert_eq!(g.players[0].active.energies.len(), 1);
    assert_eq!(
        g.cards[g.players[0].active.energies.get(0).unwrap() as usize].def_id,
        CARD_JET_ENERGY
    );
    assert_eq!(g.players[0].bench[0].energies.len(), 1);
    assert_eq!(
        g.cards[g.players[0].bench[0].energies.get(0).unwrap() as usize].def_id,
        CARD_FIRE_ENERGY
    );
    assert!(
        !matches!(
            g.pending.top(),
            Some(PendingStep::MoveEnergyChoice { .. })
        ),
        "Energy Switch moves exactly one Energy"
    );
    check_invariants(&g).unwrap();
}

#[test]
fn poppy_moves_one_of_two_energies_then_can_stop() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_bench(&mut g, CARD_PIDGEY_OBF);
    attach(&mut g, SlotRef::Bench(0), CARD_FIRE_ENERGY);
    attach(&mut g, SlotRef::Bench(0), CARD_WATER_ENERGY);
    let card = give(&mut g, CARD_POPPY);
    assert!(g.legal_mask()[Action::SelectHand(card).encode()]);
    g.step(Action::SelectHand(card)).unwrap();

    g.step(Action::SelectSlot(1)).unwrap(); // source = Bench
    g.step(Action::SelectSlot(0)).unwrap(); // destination = Active
    g.step(Action::SelectActiveEnergy(0)).unwrap(); // move one Energy

    assert!(g.legal_mask()[Action::EndOrDone.encode()]);
    assert_eq!(g.players[0].active.energies.len(), 1);
    assert_eq!(g.players[0].bench[0].energies.len(), 1);
    g.step(Action::EndOrDone).unwrap();
    assert!(
        !matches!(
            g.pending.top(),
            Some(PendingStep::MoveEnergyChoice { .. })
        ),
        "Poppy is 'up to 2', so stopping after one move must finish the card"
    );
    check_invariants(&g).unwrap();
}
