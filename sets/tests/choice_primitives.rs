//! Regression tests for the interactive primitives added for the remaining
//! deck-search cards: modal choice, hand-to-deck reveal, discard-from-top, and
//! the chained top-deck look (Drayton).

use ct_core::action::Action;
use ct_core::cards::{CARD_FIRE_ENERGY, CARD_GRASS_ENERGY, card_def};
use ct_core::pending::{CardFilter, OptionPurpose, PendingStep, SearchDest};
use ct_core::state::GameState;
use ct_core::types::{CardDefId, CardKind, Stage};
use ct_sets::generated_cards::*;
use ct_sets::init_standard;

const CARD_BROCKS_SCOUTING: CardDefId = 1914;
const CARD_DEDUCTION_KIT: CardDefId = 1696;
const CARD_PERRIN: CardDefId = 1316;
const CARD_RAIFORT: CardDefId = 1317;
const CARD_DRAYTON: CardDefId = 1699;
const CARD_CRISPIN: CardDefId = 1516;

/// Board where P0 is on turn 2 with the audit hand: index 1 is the card under
/// test, index 5 keeps a Basic Pokemon in hand for hand-choice cards.
fn turn2_p0(card: CardDefId, deck_extra: &[(usize, CardDefId)]) -> GameState {
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF; // active
    d0[1] = card;
    d0[2] = CARD_FIRE_ENERGY;
    d0[3] = CARD_FIRE_ENERGY;
    d0[4] = CARD_NEST_BALL;
    d0[5] = CARD_PIDGEY_OBF; // stays in hand (we bench nothing)
    d0[6] = CARD_FIRE_ENERGY;
    for &(i, c) in deck_extra {
        d0[i] = c;
    }
    d1[0] = CARD_DREEPY_TWM;
    d1[1] = CARD_HAWLUCHA_SVI;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 77);
    settle_setup(&mut g);
    if g.active_player == 1 && g.turn == 1 {
        g.step(Action::EndOrDone).unwrap();
    }
    assert_eq!(g.turn, 2);
    assert_eq!(g.active_player, 0);
    g
}

fn settle_setup(g: &mut GameState) {
    for _ in 0..20 {
        match g.pending.top() {
            Some(PendingStep::SetupChooseActive { player }) => {
                assert!(player == 0 || player == 1);
                let idx = first_basic_in_hand(g, player).expect("a Basic to start with");
                g.step(Action::SelectHand(idx)).unwrap();
            }
            Some(PendingStep::SetupChooseBench { .. }) => {
                g.step(Action::EndOrDone).unwrap();
            }
            _ => return,
        }
    }
}

fn first_basic_in_hand(g: &GameState, player: u8) -> Option<u8> {
    g.players[player as usize]
        .hand
        .as_slice()
        .iter()
        .position(|&c| {
            let def = card_def(g.cards[c as usize].def_id);
            def.kind == CardKind::Pokemon && def.stage == Stage::Basic
        })
        .map(|i| i as u8)
}

fn hand_index(g: &GameState, card: CardDefId) -> u8 {
    g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == card)
        .expect("card in hand") as u8
}

fn deck_index_of(g: &GameState, card: CardDefId) -> u8 {
    g.players[0]
        .deck
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == card)
        .expect("card in deck") as u8
}

/// Brock's Scouting asks which mode first, then searches that many.
#[test]
fn test_brock_scouting_modal() {
    init_standard();

    let mut g = turn2_p0(CARD_BROCKS_SCOUTING, &[(20, CARD_CHARMANDER_OBF), (21, CARD_PIDGEY_OBF)]);
    let idx = hand_index(&g, CARD_BROCKS_SCOUTING);
    g.step(Action::SelectHand(idx)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ChooseOption {
            purpose: OptionPurpose::BrockScouting,
            count: 2,
            ..
        })
    ));

    g.step(Action::SelectNumber(0)).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, ..
        }) => {
            assert_eq!(filter, CardFilter::BasicPokemon);
            assert_eq!(remaining, 2);
        }
        other => panic!("expected Basic search, got {other:?}"),
    }

    // The other mode offers exactly one Evolution Pokemon.
    let mut g = turn2_p0(CARD_BROCKS_SCOUTING, &[(20, CARD_CHARMANDER_OBF)]);
    let idx = hand_index(&g, CARD_BROCKS_SCOUTING);
    g.step(Action::SelectHand(idx)).unwrap();
    g.step(Action::SelectNumber(1)).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, ..
        }) => {
            assert_eq!(filter, CardFilter::EvolutionPokemon);
            assert_eq!(remaining, 1);
        }
        other => panic!("expected Evolution search, got {other:?}"),
    }
}

/// Deduction Kit: keep the top 3 (reorder) or shuffle them to the bottom.
#[test]
fn test_deduction_kit_modal() {
    init_standard();

    let mut g = turn2_p0(
        CARD_DEDUCTION_KIT,
        &[(20, CARD_CHARMANDER_OBF), (21, CARD_PIDGEY_OBF), (22, CARD_FIRE_ENERGY)],
    );
    let deck_before = g.players[0].deck.as_slice().len();
    let idx = hand_index(&g, CARD_DEDUCTION_KIT);
    g.step(Action::SelectHand(idx)).unwrap();
    g.step(Action::SelectNumber(0)).unwrap();
    match g.pending.top() {
        Some(PendingStep::ReorderTopDeck { player, owner, count }) => {
            assert_eq!(player, 0);
            assert_eq!(owner, 0);
            assert_eq!(count, 3);
        }
        other => panic!("expected ReorderTopDeck, got {other:?}"),
    }

    // Reorder all three picks: the deck keeps the same cards.
    for _ in 0..3 {
        let len = g.players[0].deck.as_slice().len();
        g.step(Action::SelectDeck((len - 1) as u8)).unwrap();
    }
    assert!(g.pending.top().is_none());
    assert_eq!(g.players[0].deck.as_slice().len(), deck_before);

    // Shuffle-to-bottom branch.
    let mut g = turn2_p0(
        CARD_DEDUCTION_KIT,
        &[(20, CARD_CHARMANDER_OBF), (21, CARD_PIDGEY_OBF), (22, CARD_FIRE_ENERGY)],
    );
    let idx = hand_index(&g, CARD_DEDUCTION_KIT);
    g.step(Action::SelectHand(idx)).unwrap();
    g.step(Action::SelectNumber(1)).unwrap();
    assert!(g.pending.top().is_none());
    assert_eq!(g.players[0].deck.as_slice().len(), deck_before);
}

/// Perrin: pick Pokemon from hand, put them into the deck, then search that many.
#[test]
fn test_perrin_hand_to_deck_then_search() {
    init_standard();

    let mut g = turn2_p0(CARD_PERRIN, &[(20, CARD_CHARMANDER_OBF), (21, CARD_PIDGEY_OBF)]);
    let deck_before = g.players[0].deck.as_slice().len();
    let idx = hand_index(&g, CARD_PERRIN);
    g.step(Action::SelectHand(idx)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::HandToDeck {
            max: 2,
            remaining: 2,
            ..
        })
    ));

    // Put the benched-nothing Pidgey back into the deck.
    let pidgey = hand_index(&g, CARD_PIDGEY_OBF);
    g.step(Action::SelectHand(pidgey)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::HandToDeck { remaining: 1, .. })
    ));
    // The revealed card goes into the deck immediately.
    assert_eq!(g.players[0].deck.as_slice().len(), deck_before + 1);

    g.step(Action::EndOrDone).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter, remaining, ..
        }) => {
            assert_eq!(filter, CardFilter::AnyPokemon);
            assert_eq!(remaining, 1);
        }
        other => panic!("expected a 1-card Pokemon search, got {other:?}"),
    }
}

/// Raifort: discard any number from the top 5, then reorder what is left.
#[test]
fn test_raifort_discard_from_top_then_reorder() {
    init_standard();

    let mut g = turn2_p0(
        CARD_RAIFORT,
        &[
            (20, CARD_CHARMANDER_OBF),
            (21, CARD_PIDGEY_OBF),
            (22, CARD_NEST_BALL),
            (23, CARD_FIRE_ENERGY),
            (24, CARD_FIRE_ENERGY),
        ],
    );
    let idx = hand_index(&g, CARD_RAIFORT);
    g.step(Action::SelectHand(idx)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::DiscardFromTop { look_count: 5, .. })
    ));

    let discard_before = g.players[0].discard.as_slice().len();
    let len = g.players[0].deck.as_slice().len();
    g.step(Action::SelectDeck((len - 1) as u8)).unwrap();
    assert_eq!(g.players[0].discard.as_slice().len(), discard_before + 1);
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::DiscardFromTop { look_count: 4, .. })
    ));

    g.step(Action::EndOrDone).unwrap();
    match g.pending.top() {
        Some(PendingStep::ReorderTopDeck { count, .. }) => assert_eq!(count, 4),
        other => panic!("expected ReorderTopDeck 4, got {other:?}"),
    }
    for _ in 0..4 {
        let len = g.players[0].deck.as_slice().len();
        g.step(Action::SelectDeck((len - 1) as u8)).unwrap();
    }
    assert!(g.pending.top().is_none());
}

/// Drayton: one Pokemon, then one Trainer, from the same top-7 window.
#[test]
fn test_drayton_two_picks_from_one_window() {
    init_standard();

    let mut g = turn2_p0(
        CARD_DRAYTON,
        &[
            // 0..7 hand, 7..13 prizes, 13 is drawn at the start of turn 2, so the
            // live top of the deck is 14.
            (14, CARD_CHARMANDER_OBF),
            (15, CARD_NEST_BALL),
            (20, CARD_FIRE_ENERGY),
        ],
    );
    let idx = hand_index(&g, CARD_DRAYTON);
    g.step(Action::SelectHand(idx)).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchTopDeck {
            look_count,
            filter,
            then_filter: Some(next),
            ..
        }) => {
            assert_eq!(look_count, 7);
            assert_eq!(filter, CardFilter::AnyPokemon);
            assert_eq!(next, CardFilter::Trainer);
        }
        other => panic!("expected chained SearchTopDeck, got {other:?}"),
    }

    let poke = deck_index_of(&g, CARD_CHARMANDER_OBF);
    g.step(Action::SelectDeck(poke)).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchTopDeck {
            look_count,
            filter,
            then_filter: None,
            ..
        }) => {
            assert_eq!(look_count, 6);
            assert_eq!(filter, CardFilter::Trainer);
        }
        other => panic!("expected Trainer step, got {other:?}"),
    }

    let trainer = deck_index_of(&g, CARD_NEST_BALL);
    g.step(Action::SelectDeck(trainer)).unwrap();
    assert!(g.pending.top().is_none());
}

/// Crispin: one Basic Energy to hand, then one attached to a Pokemon.
#[test]
fn test_crispin_hand_then_attach() {
    init_standard();

    let mut g = turn2_p0(
        CARD_CRISPIN,
        &[(20, CARD_FIRE_ENERGY), (21, CARD_GRASS_ENERGY)],
    );
    let idx = hand_index(&g, CARD_CRISPIN);
    g.step(Action::SelectHand(idx)).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter,
            remaining,
            dest,
            ..
        }) => {
            assert_eq!(filter, CardFilter::BasicEnergy);
            assert_eq!(remaining, 1);
            assert_eq!(dest, SearchDest::Hand);
        }
        other => panic!("expected the hand search, got {other:?}"),
    }
    g.step(Action::EndOrDone).unwrap();
    match g.pending.top() {
        Some(PendingStep::SearchDeck {
            filter,
            dest: SearchDest::AttachToOwnPokemon { .. },
            ..
        }) => assert_eq!(filter, CardFilter::BasicEnergy),
        other => panic!("expected the attach search, got {other:?}"),
    }

    let energy = deck_index_of(&g, CARD_FIRE_ENERGY);
    g.step(Action::SelectDeck(energy)).unwrap();
    assert!(matches!(g.pending.top(), Some(PendingStep::ChooseOwnSlot { .. })));
}
