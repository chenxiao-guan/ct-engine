//! Opponent-side target selection: discard an attached Tool / Energy from a
//! chosen opponent Pokémon, or a Stadium, instead of greedily picking the first
//! eligible card.

use ct_core::action::Action;
use ct_core::cards::CARD_FIRE_ENERGY;
use ct_core::invariants::check_invariants;
use ct_core::pending::{AttachedCardDest, PendingStep};
use ct_core::state::GameState;
use ct_core::types::{CardDefId, SlotRef};
use ct_sets::generated_cards::{
    CARD_CHARMANDER_OBF, CARD_DEFIANCE_BAND, CARD_DREEPY_TWM, CARD_PIDGEY_OBF,
};
use ct_sets::init_standard;

const CARD_BLOWTORCH: CardDefId = 2583;
const CARD_ENHANCED_HAMMER: CardDefId = 1304;
const CARD_JET_ENERGY: CardDefId = 570;
const CARD_JAMMING_TOWER: CardDefId = 1309;
const CARD_TEAM_STAR_GRUNT: CardDefId = 377;

fn setup_turn2_p0_with_p1_bench() -> GameState {
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d1[0] = CARD_PIDGEY_OBF;
    d1[1] = CARD_DREEPY_TWM;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 9001);
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    if matches!(
        g.pending.top(),
        Some(PendingStep::SetupChooseBench { player: 0 })
    ) {
        g.step(Action::EndOrDone).unwrap();
    }
    g.step(Action::SelectHand(0)).unwrap(); // P1 benches Dreepy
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

fn attach(g: &mut GameState, player: u8, slot: SlotRef, def: CardDefId, is_tool: bool) -> u8 {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    let slot = match slot {
        SlotRef::Active => &mut g.players[player as usize].active,
        SlotRef::Bench(b) => &mut g.players[player as usize].bench[b as usize],
    };
    if is_tool {
        slot.tools.push(cid);
    } else {
        slot.energies.push(cid);
    }
    cid
}

fn put_stadium(g: &mut GameState, owner: u8, def: CardDefId) {
    let cid = g.players[owner as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.stadium = Some((owner, cid));
}

fn play_trainer(g: &mut GameState, card: CardDefId) {
    let idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == card)
        .expect("test card in hand");
    assert!(g.legal_mask()[Action::SelectHand(idx as u8).encode()]);
    g.step(Action::SelectHand(idx as u8)).unwrap();
}

fn discard_fire_energy(g: &mut GameState) {
    match g.pending.top() {
        Some(PendingStep::DiscardHandFiltered {
            player,
            filter,
            remaining,
            allow_done,
        }) => {
            assert_eq!(player, 0);
            assert_eq!(
                filter,
                ct_core::pending::CardFilter::BasicEnergyOfType(
                    ct_core::types::EnergyType::Fire
                )
            );
            assert_eq!(remaining, 1);
            assert!(!allow_done);
        }
        other => panic!("expected filtered hand-discard cost, got {other:?}"),
    }
    let idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| {
            g.cards[c as usize].def_id == CARD_FIRE_ENERGY
        })
        .expect("Basic Fire Energy in hand");
    let legal = g.legal_mask();
    assert!(legal[Action::SelectHand(idx as u8).encode()]);
    let non_matching = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id != CARD_FIRE_ENERGY);
    if let Some(other) = non_matching {
        assert!(!legal[Action::SelectHand(other as u8).encode()]);
    }
    g.step(Action::SelectHand(idx as u8)).unwrap();
}

#[test]
fn blowtorch_chooses_between_opponent_tool_and_special_energy_then_card() {
    init_standard();
    let mut g = setup_turn2_p0_with_p1_bench();
    attach(&mut g, 1, SlotRef::Active, CARD_DEFIANCE_BAND, true);
    attach(&mut g, 1, SlotRef::Active, CARD_JET_ENERGY, false);
    give(&mut g, 0, CARD_BLOWTORCH);
    let _fire = give(&mut g, 0, CARD_FIRE_ENERGY);
    let _other = give(&mut g, 0, CARD_PIDGEY_OBF);

    play_trainer(&mut g, CARD_BLOWTORCH);
    discard_fire_energy(&mut g);

    match g.pending.top() {
        Some(PendingStep::ChooseOpponentDiscardTarget {
            chooser,
            target_player,
            include_tools,
            include_basic_energy,
            include_special_energy,
            include_stadium,
        }) => {
            assert_eq!(chooser, 0);
            assert_eq!(target_player, 1);
            assert!(include_tools);
            assert!(!include_basic_energy);
            assert!(include_special_energy);
            assert!(include_stadium);
        }
        other => panic!("expected opponent target prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(legal[Action::SelectSlot(0).encode()]);
    assert!(
        !legal[Action::SelectNumber(0).encode()],
        "there is no Stadium on the fixture"
    );
    g.step(Action::SelectSlot(0)).unwrap();

    match g.pending.top() {
        Some(PendingStep::ChooseAttachedCard {
            target_player,
            slot,
            include_tools,
            include_special_energy,
            ..
        }) => {
            assert_eq!(target_player, 1);
            assert_eq!(slot, SlotRef::Active);
            assert!(include_tools);
            assert!(include_special_energy);
        }
        other => panic!("expected attached-card prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(legal[Action::SelectNumber(0).encode()], "Tool is selectable");
    assert!(
        legal[Action::SelectActiveEnergy(0).encode()],
        "Special Energy is selectable"
    );

    g.step(Action::SelectNumber(0)).unwrap(); // discard the Tool
    assert!(g.players[1].active.tools.is_empty());
    assert_eq!(g.players[1].active.energies.len(), 1);
    assert!(g.players[1]
        .discard
        .as_slice()
        .iter()
        .any(|&c| g.cards[c as usize].def_id == CARD_DEFIANCE_BAND));
    assert!(!matches!(
        g.pending.top(),
        Some(PendingStep::ChooseAttachedCard { .. })
    ));
    check_invariants(&g).unwrap();
}

#[test]
fn blowtorch_can_choose_the_stadium_instead_of_an_attached_card() {
    init_standard();
    let mut g = setup_turn2_p0_with_p1_bench();
    attach(&mut g, 1, SlotRef::Active, CARD_JET_ENERGY, false);
    put_stadium(&mut g, 1, CARD_JAMMING_TOWER);
    give(&mut g, 0, CARD_BLOWTORCH);
    let _fire = give(&mut g, 0, CARD_FIRE_ENERGY);

    play_trainer(&mut g, CARD_BLOWTORCH);
    discard_fire_energy(&mut g);
    let legal = g.legal_mask();
    assert!(legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectNumber(0).encode()]);
    g.step(Action::SelectNumber(0)).unwrap(); // discard the Stadium

    assert!(g.stadium.is_none());
    assert_eq!(g.players[1].active.energies.len(), 1);
    assert!(g.players[1]
        .discard
        .as_slice()
        .iter()
        .any(|&c| g.cards[c as usize].def_id == CARD_JAMMING_TOWER));
    check_invariants(&g).unwrap();
}

#[test]
fn enhanced_hammer_prompts_for_slot_and_specific_special_energy() {
    init_standard();
    let mut g = setup_turn2_p0_with_p1_bench();
    attach(&mut g, 1, SlotRef::Active, CARD_JET_ENERGY, false);
    attach(&mut g, 1, SlotRef::Bench(0), CARD_JET_ENERGY, false);
    give(&mut g, 0, CARD_ENHANCED_HAMMER);

    play_trainer(&mut g, CARD_ENHANCED_HAMMER);
    match g.pending.top() {
        Some(PendingStep::ChooseOpponentDiscardTarget {
            include_basic_energy,
            include_special_energy,
            ..
        }) => {
            assert!(!include_basic_energy);
            assert!(include_special_energy);
        }
        other => panic!("expected opponent target prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap(); // bench Dreepy
    assert!(g.legal_mask()[Action::SelectActiveEnergy(0).encode()]);
    g.step(Action::SelectActiveEnergy(0)).unwrap();

    assert_eq!(g.players[1].bench[0].energies.len(), 0);
    assert_eq!(g.players[1].active.energies.len(), 1);
    check_invariants(&g).unwrap();
}

#[test]
fn team_star_grunt_moves_the_chosen_opponent_energy_to_their_deck_top() {
    init_standard();
    let mut g = setup_turn2_p0_with_p1_bench();
    let _basic = attach(&mut g, 1, SlotRef::Active, CARD_FIRE_ENERGY, false);
    let special = attach(&mut g, 1, SlotRef::Active, CARD_JET_ENERGY, false);
    give(&mut g, 0, CARD_TEAM_STAR_GRUNT);

    play_trainer(&mut g, CARD_TEAM_STAR_GRUNT);
    match g.pending.top() {
        Some(PendingStep::ChooseAttachedCard {
            target_player,
            slot,
            include_basic_energy,
            include_special_energy,
            dest: AttachedCardDest::TopDeck,
            ..
        }) => {
            assert_eq!(target_player, 1);
            assert_eq!(slot, SlotRef::Active);
            assert!(include_basic_energy);
            assert!(include_special_energy);
        }
        other => panic!("expected opponent energy prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(legal[Action::SelectActiveEnergy(0).encode()]);
    assert!(legal[Action::SelectActiveEnergy(1).encode()]);
    g.step(Action::SelectActiveEnergy(1)).unwrap();

    assert_eq!(g.players[1].active.energies.len(), 1);
    assert_eq!(
        g.players[1].deck.as_slice().last().copied(),
        Some(special),
        "the chosen Energy must be placed on top of the opponent's deck"
    );
    check_invariants(&g).unwrap();
}
