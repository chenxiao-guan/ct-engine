//! Sableye's Lure Out / Accompanying Flute: reveal the top 5 of the opponent's
//! deck and let the attacker put any Basic Pokémon found there onto the
//! opponent's Bench.

use ct_core::action::Action;
use ct_core::cards::CARD_WATER_ENERGY;
use ct_core::invariants::check_invariants;
use ct_core::pending::{CardFilter, PendingStep};
use ct_core::state::{GamePhase, GameState};
use ct_core::types::CardDefId;
use ct_sets::generated_cards::{CARD_DARKNESS_ENERGY, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_SABLEYE: CardDefId = 3026;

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
fn sableye_puts_chosen_opponent_basic_onto_their_bench() {
    init_standard();
    let mut g = setup_turn2_p0();
    let active = g.players[0].active.top_card().unwrap();
    g.cards[active as usize].def_id = CARD_SABLEYE;
    let energy = g.players[0].deck.pop().unwrap();
    g.cards[energy as usize].def_id = CARD_DARKNESS_ENERGY;
    g.players[0].active.energies.push(energy);

    let deck_len = g.players[1].deck.len();
    let top_start = deck_len - 5;
    // Top five (last five in the stack): Water, Pidgey, Water, Pidgey, Water.
    for (offset, def) in [
        CARD_WATER_ENERGY,
        CARD_PIDGEY_OBF,
        CARD_WATER_ENERGY,
        CARD_PIDGEY_OBF,
        CARD_WATER_ENERGY,
    ]
    .into_iter()
    .enumerate()
    {
        let cid = g.players[1].deck.get(top_start + offset).unwrap();
        g.cards[cid as usize].def_id = def;
    }

    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::OpponentTopToBench {
            chooser: 0,
            owner: 1,
            look_count: 5,
            remaining: 5,
            filter: CardFilter::BasicPokemon,
        })
    ));
    let legal = g.legal_mask();
    assert!(legal[Action::EndOrDone.encode()]);
    let first_pidgey = top_start + 1;
    let second_pidgey = top_start + 3;
    assert!(legal[Action::SelectDeck(first_pidgey as u8).encode()]);
    assert!(legal[Action::SelectDeck(second_pidgey as u8).encode()]);
    assert!(!legal[Action::SelectDeck((top_start + 2) as u8).encode()]);

    g.step(Action::SelectDeck(first_pidgey as u8)).unwrap();
    assert_eq!(g.players[1].bench[0].pokemon_stack.len(), 1);
    let benched = g.players[1].bench[0].top_card().unwrap();
    assert_eq!(g.cards[benched as usize].def_id, CARD_PIDGEY_OBF);
    assert_eq!(g.players[1].deck.len(), deck_len - 1);
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::OpponentTopToBench {
            look_count: 4,
            remaining: 4,
            ..
        })
    ));
    // Stop early; the remaining revealed cards return to the deck.
    g.step(Action::EndOrDone).unwrap();
    assert!(!matches!(
        g.pending.top(),
        Some(PendingStep::OpponentTopToBench { .. })
    ));
    assert_eq!(g.players[1].bench[0].pokemon_stack.len(), 1);
    check_invariants(&g).unwrap();
}
