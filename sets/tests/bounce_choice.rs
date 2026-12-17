//! Returning a chosen Pokémon to hand must respect the target choice and the
//! attached-card handling of each card text.

use ct_core::action::Action;
use ct_core::cards::CARD_FIRE_ENERGY;
use ct_core::invariants::check_invariants;
use ct_core::pending::{PendingStep, SlotFilter, SlotPurpose};
use ct_core::state::GameState;
use ct_core::types::{CardDefId, SlotRef};
use ct_sets::generated_cards::{CARD_DEFIANCE_BAND, CARD_CHARMANDER_OBF, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_PENNY: CardDefId = 367;
const CARD_PROFESSOR_TUROS_SCENARIO: CardDefId = 941;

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

fn give(g: &mut GameState, player: u8, def: CardDefId) -> u8 {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[player as usize].hand.push(cid);
    (g.players[player as usize].hand.len() - 1) as u8
}

fn put_bench(g: &mut GameState, player: u8, def: CardDefId) -> u8 {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[player as usize].bench[0].pokemon_stack.push(cid);
    cid
}

fn attach(g: &mut GameState, player: u8, slot: SlotRef, def: CardDefId, tool: bool) -> u8 {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    let s = match slot {
        SlotRef::Active => &mut g.players[player as usize].active,
        SlotRef::Bench(b) => &mut g.players[player as usize].bench[b as usize],
    };
    if tool {
        s.tools.push(cid);
    } else {
        s.energies.push(cid);
    }
    cid
}

fn contains(hand: &[u8], cid: u8) -> bool {
    hand.contains(&cid)
}

#[test]
fn penny_returns_the_chosen_basic_pokemon_and_its_attachments_to_hand() {
    init_standard();
    let mut g = setup_turn2_p0();
    let pidgey = put_bench(&mut g, 0, CARD_PIDGEY_OBF);
    let energy = attach(&mut g, 0, SlotRef::Bench(0), CARD_FIRE_ENERGY, false);
    let tool = attach(&mut g, 0, SlotRef::Bench(0), CARD_DEFIANCE_BAND, true);
    let penny = give(&mut g, 0, CARD_PENNY);

    g.step(Action::SelectHand(penny)).unwrap();
    match g.pending.top() {
        Some(PendingStep::ChooseOwnSlot {
            player,
            filter,
            purpose,
        }) => {
            assert_eq!(player, 0);
            assert_eq!(filter, SlotFilter::BasicPokemon);
            assert_eq!(
                purpose,
                SlotPurpose::ReturnToHand {
                    discard_attachments: false
                }
            );
        }
        other => panic!("expected return-to-hand target prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap();

    assert!(g.players[0].bench[0].is_empty());
    assert!(contains(g.players[0].hand.as_slice(), pidgey));
    assert!(contains(g.players[0].hand.as_slice(), energy));
    assert!(contains(g.players[0].hand.as_slice(), tool));
    check_invariants(&g).unwrap();
}

#[test]
fn turos_scenario_returns_the_pokemon_but_discards_attachments() {
    init_standard();
    let mut g = setup_turn2_p0();
    let pidgey = put_bench(&mut g, 0, CARD_PIDGEY_OBF);
    let energy = attach(&mut g, 0, SlotRef::Bench(0), CARD_FIRE_ENERGY, false);
    let tool = attach(&mut g, 0, SlotRef::Bench(0), CARD_DEFIANCE_BAND, true);
    let turo = give(&mut g, 0, CARD_PROFESSOR_TUROS_SCENARIO);

    g.step(Action::SelectHand(turo)).unwrap();
    match g.pending.top() {
        Some(PendingStep::ChooseOwnSlot { filter, purpose, .. }) => {
            assert_eq!(filter, SlotFilter::Any);
            assert_eq!(
                purpose,
                SlotPurpose::ReturnToHand {
                    discard_attachments: true
                }
            );
        }
        other => panic!("expected return-to-hand target prompt, got {other:?}"),
    }
    g.step(Action::SelectSlot(1)).unwrap();

    assert!(g.players[0].bench[0].is_empty());
    assert!(contains(g.players[0].hand.as_slice(), pidgey));
    assert!(!contains(g.players[0].hand.as_slice(), energy));
    assert!(!contains(g.players[0].hand.as_slice(), tool));
    assert!(contains(g.players[0].discard.as_slice(), energy));
    assert!(contains(g.players[0].discard.as_slice(), tool));
    check_invariants(&g).unwrap();
}
