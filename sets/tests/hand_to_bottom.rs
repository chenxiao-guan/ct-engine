//! Kofu: the player chooses which 2 cards from hand go to the bottom of the
//! deck, then draws 4.

use ct_core::action::Action;
use ct_core::cards::{CARD_FIRE_ENERGY, CARD_WATER_ENERGY};
use ct_core::invariants::check_invariants;
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::CardDefId;
use ct_sets::generated_cards::CARD_PIDGEY_OBF;
use ct_sets::init_standard;

const CARD_KOFU: CardDefId = 1521;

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

fn add_to_hand(g: &mut GameState, def: CardDefId) -> u8 {
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[0].hand.push(cid);
    (g.players[0].hand.len() - 1) as u8
}

#[test]
fn kofu_puts_chosen_cards_on_bottom_then_draws_four() {
    init_standard();
    let mut g = setup_turn2_p0();
    while let Some(c) = g.players[0].hand.pop() {
        g.players[0].discard.push(c);
    }
    let kofu = add_to_hand(&mut g, CARD_KOFU);
    let kept_idx = add_to_hand(&mut g, CARD_PIDGEY_OBF);
    let kept_cid = g.players[0].hand.as_slice()[kept_idx as usize];
    let _bottom_a = add_to_hand(&mut g, CARD_WATER_ENERGY);
    let _bottom_b = add_to_hand(&mut g, CARD_FIRE_ENERGY);
    let deck_before = g.players[0].deck.len();

    let legal = g.legal_mask();
    assert!(legal[Action::SelectHand(kofu).encode()], "Kofu should be playable");
    g.step(Action::SelectHand(kofu)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::HandToBottom {
            player: 0,
            remaining: 2,
            draw_after: 4,
        })
    ));
    // Hand now has kept, bottom_a, bottom_b; all are legal choices.
    let mut legal = g.legal_mask();
    assert!(legal[Action::SelectHand(0).encode()]);
    assert!(legal[Action::SelectHand(1).encode()]);
    assert!(legal[Action::SelectHand(2).encode()]);
    assert!(!legal[Action::EndOrDone.encode()]);
    // Put the Water and Fire Energies on the bottom, keeping Pidgey.
    g.step(Action::SelectHand(1)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::HandToBottom { remaining: 1, .. })
    ));
    legal = g.legal_mask();
    assert!(legal[Action::SelectHand(1).encode()]);
    g.step(Action::SelectHand(1)).unwrap();

    assert!(!matches!(
        g.pending.top(),
        Some(PendingStep::HandToBottom { .. })
    ));
    assert_eq!(g.players[0].hand.len(), 5, "1 kept + 4 drawn");
    assert_eq!(g.players[0].hand.as_slice()[0], kept_cid);
    assert_eq!(g.players[0].deck.len(), deck_before - 2);
    assert_eq!(
        g.cards[g.players[0].deck.as_slice()[0] as usize].def_id,
        CARD_FIRE_ENERGY
    );
    assert_eq!(
        g.cards[g.players[0].deck.as_slice()[1] as usize].def_id,
        CARD_WATER_ENERGY
    );
    check_invariants(&g).unwrap();
}
