//! Moving Energy on the opponent's side must let the attacker choose the source
//! Pokemon, the destination, and the exact Energy card.

use ct_core::action::Action;
use ct_core::cards::{CARD_FIRE_ENERGY, CARD_PSYCHIC_ENERGY, CARD_WATER_ENERGY};
use ct_core::invariants::check_invariants;
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{CardDefId, SlotRef};
use ct_sets::generated_cards::{CARD_CHARIZARD_EX_OBF, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_ELGYEM: CardDefId = 2146;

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

fn put_bench(g: &mut GameState, player: u8, def: CardDefId) {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[player as usize].bench[0].pokemon_stack.push(cid);
}

fn attach(g: &mut GameState, player: u8, slot: SlotRef, def: CardDefId) {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    match slot {
        SlotRef::Active => {
            g.players[player as usize].active.energies.push(cid);
        }
        SlotRef::Bench(b) => {
            g.players[player as usize].bench[b as usize].energies.push(cid);
        }
    }
}

#[test]
fn elgyem_chooses_opponent_source_destination_and_energy() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_ELGYEM);
    attach(&mut g, 0, SlotRef::Active, CARD_PSYCHIC_ENERGY);
    set_active(&mut g, 1, CARD_CHARIZARD_EX_OBF);
    put_bench(&mut g, 1, CARD_PIDGEY_OBF);
    attach(&mut g, 1, SlotRef::Active, CARD_FIRE_ENERGY);
    attach(&mut g, 1, SlotRef::Active, CARD_WATER_ENERGY);
    attach(&mut g, 1, SlotRef::Bench(0), CARD_FIRE_ENERGY);

    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.acting_player(), Some(0), "the attacker chooses the move");
    match g.pending.top() {
        Some(PendingStep::MoveOpponentEnergyChoice {
            chooser,
            target_player,
            source,
            destination,
            remaining,
            allow_done,
        }) => {
            assert_eq!(
                (chooser, target_player, source, destination, remaining, allow_done),
                (0, 1, None, None, 1, false)
            );
        }
        other => panic!("expected opponent energy move prompt, got {other:?}"),
    }

    // Both opponent slots with Energy are legal sources.
    let legal = g.legal_mask();
    assert!(legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(0)).unwrap(); // source = opponent Active
    match g.pending.top() {
        Some(PendingStep::MoveOpponentEnergyChoice {
            source: Some(SlotRef::Active),
            destination: None,
            ..
        }) => {}
        other => panic!("expected destination prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(!legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap(); // destination = opponent Bench

    let legal = g.legal_mask();
    assert!(legal[Action::SelectActiveEnergy(0).encode()]);
    assert!(legal[Action::SelectActiveEnergy(1).encode()]);
    g.step(Action::SelectActiveEnergy(0)).unwrap();

    assert_eq!(g.players[1].active.energies.len(), 1);
    assert_eq!(g.players[1].bench[0].energies.len(), 2);
    assert!(
        !matches!(
            g.pending.top(),
            Some(PendingStep::MoveOpponentEnergyChoice { .. })
        ),
        "Elgyem moves exactly one Energy"
    );
    check_invariants(&g).unwrap();
}
