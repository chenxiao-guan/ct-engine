//! "Heal from 1 of your Pokémon" effects must let the player choose the target
//! instead of healing the most-damaged slot automatically.

use ct_core::action::Action;
use ct_core::cards::{CARD_FIRE_ENERGY, CARD_GRASS_ENERGY};
use ct_core::invariants::check_invariants;
use ct_core::pending::{AttachedCardDest, PendingStep, SlotFilter, SlotPurpose};
use ct_core::state::GameState;
use ct_core::types::CardDefId;
use ct_sets::generated_cards::{CARD_CHARMANDER_OBF, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_POTION: CardDefId = 372;
const CARD_COMBEE: CardDefId = 583;
const CARD_SUPER_POTION: CardDefId = 1925;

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

fn put_bench_pokemon(g: &mut GameState, player: u8, def: CardDefId) -> u8 {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[player as usize].bench[0].pokemon_stack.push(cid);
    1
}

fn give(g: &mut GameState, player: u8, def: CardDefId) -> u8 {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[player as usize].hand.push(cid);
    (g.players[player as usize].hand.len() - 1) as u8
}

#[test]
fn potion_prompts_for_which_own_pokemon_to_heal() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_bench_pokemon(&mut g, 0, CARD_PIDGEY_OBF);
    g.players[0].active.damage = 20;
    g.players[0].bench[0].damage = 50;
    let potion = give(&mut g, 0, CARD_POTION);

    assert!(g.legal_mask()[Action::SelectHand(potion).encode()]);
    g.step(Action::SelectHand(potion)).unwrap();
    match g.pending.top() {
        Some(PendingStep::ChooseOwnSlot {
            player,
            filter,
            purpose,
        }) => {
            assert_eq!(player, 0);
            assert_eq!(filter, SlotFilter::HasDamage);
            assert_eq!(purpose, SlotPurpose::Heal { amount: 30 });
        }
        other => panic!("expected heal-target prompt, got {other:?}"),
    }
    assert_eq!(
        g.players[0].bench[0].damage, 50,
        "the effect must wait for the target choice"
    );
    let legal = g.legal_mask();
    assert!(legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap();

    assert_eq!(g.players[0].bench[0].damage, 20);
    assert_eq!(g.players[0].active.damage, 20);
    check_invariants(&g).unwrap();
}

#[test]
fn bench_only_heal_attack_filters_to_the_bench() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_bench_pokemon(&mut g, 0, CARD_PIDGEY_OBF);
    g.players[0].active.damage = 20;
    g.players[0].bench[0].damage = 10;
    let cid = g.players[0].active.top_card().unwrap();
    g.cards[cid as usize].def_id = CARD_COMBEE;
    let energy = g.players[0].deck.pop().unwrap();
    g.cards[energy as usize].def_id = CARD_GRASS_ENERGY;
    g.players[0].active.energies.push(energy);

    let attack = Action::Attack(0);
    assert!(g.legal_mask()[attack.encode()]);
    g.step(attack).unwrap();
    match g.pending.top() {
        Some(PendingStep::ChooseOwnSlot { filter, .. }) => {
            assert_eq!(filter, SlotFilter::BenchHasDamage);
        }
        other => panic!("expected BenchHasDamage prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(
        !legal[Action::SelectSlot(0).encode()],
        "the damaged Active is not a legal target for a bench-only heal"
    );
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap();
    assert_eq!(g.players[0].bench[0].damage, 0);
    assert_eq!(g.players[0].active.damage, 20);
    check_invariants(&g).unwrap();
}

#[test]
fn super_potion_heals_then_asks_which_energy_to_discard() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_bench_pokemon(&mut g, 0, CARD_PIDGEY_OBF);
    g.players[0].bench[0].damage = 50;
    let energy = g.players[0].deck.pop().unwrap();
    g.cards[energy as usize].def_id = CARD_GRASS_ENERGY;
    g.players[0].bench[0].energies.push(energy);
    let potion = give(&mut g, 0, CARD_SUPER_POTION);

    g.step(Action::SelectHand(potion)).unwrap();
    match g.pending.top() {
        Some(PendingStep::ChooseOwnSlot {
            purpose: SlotPurpose::HealThenDiscardEnergy { amount: 60 },
            ..
        }) => {}
        other => panic!("expected Super Potion heal prompt, got {other:?}"),
    }
    g.step(Action::SelectSlot(1)).unwrap();
    match g.pending.top() {
        Some(PendingStep::ChooseAttachedCard {
            target_player,
            slot,
            dest: AttachedCardDest::Discard,
            include_tools: false,
            ..
        }) => {
            assert_eq!(target_player, 0);
            assert_eq!(slot, ct_core::types::SlotRef::Bench(0));
        }
        other => panic!("expected energy-discard prompt after healing, got {other:?}"),
    }
    assert_eq!(g.players[0].bench[0].damage, 0);
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    assert!(g.players[0].bench[0].energies.is_empty());
    assert!(g.players[0]
        .discard
        .as_slice()
        .iter()
        .any(|&c| c == energy));
    check_invariants(&g).unwrap();
}
