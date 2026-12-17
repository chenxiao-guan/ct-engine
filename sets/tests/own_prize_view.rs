//! Daisy's Help must expose the viewer's own face-down Prize cards in their
//! observation without leaking them to the opponent.

use ct_core::action::Action;
use ct_core::cards::CARD_FIRE_ENERGY;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, PRIZE_COUNT};
use ct_sets::generated_cards::{CARD_CHARMANDER_OBF, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_DAISYS_HELP: CardDefId = 176;

fn setup_turn2_p0() -> GameState {
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d1[0] = CARD_PIDGEY_OBF;
    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 9001);
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    for _ in 0..2 {
        if matches!(
            g.pending.top(),
            Some(ct_core::pending::PendingStep::SetupChooseBench { .. })
        ) {
            g.step(Action::EndOrDone).unwrap();
        }
    }
    g.step(Action::EndOrDone).unwrap(); // P1 passes turn 1
    g
}

#[test]
fn daisys_help_reveals_own_prizes_only_to_the_viewer() {
    init_standard();
    let mut g = setup_turn2_p0();
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = CARD_DAISYS_HELP;
    g.players[0].hand.push(cid);
    let hand_idx = (g.players[0].hand.len() - 1) as u8;

    let actual: [Option<CardDefId>; PRIZE_COUNT] = {
        let mut out = [None; PRIZE_COUNT];
        for i in 0..PRIZE_COUNT {
            out[i] = g.players[0].prizes[i]
                .card
                .map(|inst| g.cards[inst as usize].def_id);
        }
        out
    };
    assert!(
        actual.iter().any(Option::is_some),
        "the fixture must have face-down prizes"
    );
    assert_eq!(g.observe_view(0).my_revealed_prizes, [None; PRIZE_COUNT]);

    let action = Action::SelectHand(hand_idx);
    assert!(
        g.legal_mask()[action.encode()],
        "Daisy's Help should be playable with a non-empty deck"
    );
    g.step(action).unwrap();

    let view = g.observe_view(0);
    assert_eq!(
        view.my_revealed_prizes, actual,
        "viewer must see every own face-down Prize after Daisy's Help"
    );

    let opp_view = g.observe_view(1);
    assert_eq!(
        opp_view.my_revealed_prizes, [None; PRIZE_COUNT],
        "the opponent must not learn their own unrevealed Prizes from this"
    );
    assert!(
        opp_view
            .opp_revealed_prizes
            .iter()
            .all(Option::is_none),
        "the opponent must not see the viewer's Prizes"
    );
}
