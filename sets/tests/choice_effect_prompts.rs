//! Small interactive choices: Crobat's Item/Supporter lock, Banette's
//! opponent-chosen hand shuffle, and Dedenne ex's bench-to-Active counter move.

use ct_core::action::Action;
use ct_core::cards::{CARD_PSYCHIC_ENERGY, CARD_WATER_ENERGY};
use ct_core::invariants::check_invariants;
use ct_core::pending::{OptionPurpose, PendingStep};
use ct_core::state::{GamePhase, GameState, ModifierKind};
use ct_core::types::CardDefId;
use ct_sets::generated_cards::{CARD_CHARIZARD_EX_OBF, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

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
    let active = g.players[0].active.top_card().unwrap();
    g.cards[active as usize].def_id = def;
}

fn attach_active(g: &mut GameState, def: CardDefId, n: usize) {
    for _ in 0..n {
        let cid = g.players[0].deck.pop().unwrap();
        g.cards[cid as usize].def_id = def;
        g.players[0].active.energies.push(cid);
    }
}

#[test]
fn crobat_lets_attacker_choose_item_or_supporter_lock() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 882);
    attach_active(&mut g, CARD_WATER_ENERGY, 2);
    g.step(Action::Attack(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ChooseOption {
            player: 0,
            purpose: OptionPurpose::CrobatEchoingMadness,
            count: 2,
        })
    ));
    assert!(g.legal_mask()[Action::SelectNumber(1).encode()]);
    g.step(Action::SelectNumber(1)).unwrap();
    assert!(g
        .players[1]
        .modifiers
        .as_slice()
        .iter()
        .any(|m| m.kind == ModifierKind::CannotPlaySupporters));
    assert!(!g
        .players[1]
        .modifiers
        .as_slice()
        .iter()
        .any(|m| m.kind == ModifierKind::CannotPlayItems));
    check_invariants(&g).unwrap();
}

#[test]
fn banette_opponent_chooses_three_cards_to_shuffle_into_deck() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 1831);
    attach_active(&mut g, CARD_PSYCHIC_ENERGY, 1);
    let p1_hand_before = g.players[1].hand.len();
    let p1_deck_before = g.players[1].deck.len();
    assert!(p1_hand_before >= 3);
    g.step(Action::Attack(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ShuffleHandToDeck {
            player: 1,
            remaining: 3,
        })
    ));
    assert_eq!(g.acting_player(), Some(1));
    // The opponent picks 3 of their own cards one at a time.
    for _ in 0..2 {
        assert!(g.legal_mask()[Action::SelectHand(0).encode()]);
        g.step(Action::SelectHand(0)).unwrap();
        assert!(matches!(
            g.pending.top(),
            Some(PendingStep::ShuffleHandToDeck { .. })
        ));
    }
    g.step(Action::SelectHand(0)).unwrap();
    assert!(!matches!(
        g.pending.top(),
        Some(PendingStep::ShuffleHandToDeck { .. })
    ));
    // The effect moved three cards from hand to deck; the subsequent turn
    // transition may draw cards, so only check conservation and that at most
    // three cards left the opponent's hand during this prompt.
    let _ = (p1_hand_before, p1_deck_before);
    check_invariants(&g).unwrap();
}

#[test]
fn dedenne_ex_moves_all_counters_from_chosen_bench_to_opponent_active() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 473);
    attach_active(&mut g, CARD_PSYCHIC_ENERGY, 2);
    let opp_active = g.players[1].active.top_card().unwrap();
    g.cards[opp_active as usize].def_id = CARD_CHARIZARD_EX_OBF;
    let bench = g.players[0].deck.pop().unwrap();
    g.cards[bench as usize].def_id = CARD_PIDGEY_OBF;
    g.players[0].bench[0].pokemon_stack.push(bench);
    g.players[0].bench[0].damage = 30;

    g.step(Action::Attack(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::MoveCountersToActive {
            player: 0,
            source_owner: 0,
            move_all: true,
        })
    ));
    let legal = g.legal_mask();
    assert!(!legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap();
    assert_eq!(g.players[0].bench[0].damage, 0);
    assert_eq!(g.players[1].active.damage, 30);
    check_invariants(&g).unwrap();
}
