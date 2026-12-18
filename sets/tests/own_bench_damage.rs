//! "Also does X damage to 1 of your Benched Pokémon" needs an interactive own
//! bench target rather than always hitting the first occupied bench slot.

use ct_core::action::Action;
use ct_core::cards::CARD_FIRE_ENERGY;
use ct_core::invariants::check_invariants;
use ct_core::pending::{PendingStep, SlotFilter, SlotPurpose};
use ct_core::state::{GamePhase, GameState};
use ct_core::types::CardDefId;
use ct_sets::generated_cards::CARD_PIDGEY_OBF;
use ct_sets::init_standard;

const CARD_GIRAFARIG: CardDefId = 1239;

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

#[test]
fn girafarig_chooses_which_own_benched_pokemon_takes_damage() {
    init_standard();
    let mut g = setup_turn2_p0();
    let active = g.players[0].active.top_card().unwrap();
    g.cards[active as usize].def_id = CARD_GIRAFARIG;
    let bench = g.players[0].deck.pop().unwrap();
    g.cards[bench as usize].def_id = CARD_PIDGEY_OBF;
    g.players[0].bench[0].pokemon_stack.push(bench);
    let energy = g.players[0].deck.pop().unwrap();
    g.cards[energy as usize].def_id = CARD_FIRE_ENERGY;
    g.players[0].active.energies.push(energy);

    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[1].active.damage, 30);
    match g.pending.top() {
        Some(PendingStep::ChooseOwnSlot {
            player,
            filter: SlotFilter::BenchOnly,
            purpose: SlotPurpose::DamageOwnBench { amount: 10 },
        }) => assert_eq!(player, 0),
        other => panic!("expected own-bench damage prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(!legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap();
    assert_eq!(g.players[0].bench[0].damage, 10);
    check_invariants(&g).unwrap();
}
