//! Multi-target damage (Iron Crown ex) and opponent bench shuffle (Sylveon ex).

use ct_core::action::Action;
use ct_core::cards::{CARD_PSYCHIC_ENERGY, CARD_WATER_ENERGY};
use ct_core::invariants::check_invariants;
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::CardDefId;
use ct_sets::generated_cards::{
    CARD_CHARIZARD_EX_OBF, CARD_LIGHTNING_ENERGY, CARD_PIDGEY_OBF,
};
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

fn put_bench(g: &mut GameState, owner: usize, b: usize, def: CardDefId) {
    let cid = g.players[owner].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[owner].bench[b].pokemon_stack.push(cid);
}

#[test]
fn iron_crown_ex_chooses_two_targets_for_50_each() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 1077);
    attach_active(&mut g, CARD_PSYCHIC_ENERGY, 1);
    attach_active(&mut g, CARD_WATER_ENERGY, 2);
    let opp_active = g.players[1].active.top_card().unwrap();
    g.cards[opp_active as usize].def_id = CARD_CHARIZARD_EX_OBF;
    put_bench(&mut g, 1, 0, CARD_PIDGEY_OBF);

    g.step(Action::Attack(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::MultiTargetDamage {
            attacker: 0,
            target_player: 1,
            remaining: 2,
            damage: 50,
            ignore_effects: true,
            ..
        })
    ));
    assert!(g.legal_mask()[Action::SelectSlot(0).encode()]);
    assert!(g.legal_mask()[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::MultiTargetDamage { remaining: 1, .. })
    ));
    assert!(g.legal_mask()[Action::EndOrDone.encode()]);
    g.step(Action::SelectSlot(1)).unwrap();
    assert_eq!(g.players[1].active.damage, 50);
    assert_eq!(g.players[1].bench[0].damage, 50);
    check_invariants(&g).unwrap();
}

#[test]
fn sylveon_ex_shuffles_chosen_opponent_bench_pokemon_into_deck() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 1611);
    attach_active(&mut g, CARD_WATER_ENERGY, 1);
    attach_active(&mut g, CARD_LIGHTNING_ENERGY, 1);
    attach_active(&mut g, CARD_PSYCHIC_ENERGY, 1);
    put_bench(&mut g, 1, 0, CARD_PIDGEY_OBF);
    put_bench(&mut g, 1, 1, CARD_PIDGEY_OBF);
    let energy = g.players[1].deck.pop().unwrap();
    g.cards[energy as usize].def_id = CARD_WATER_ENERGY;
    g.players[1].bench[0].energies.push(energy);

    g.step(Action::Attack(1)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ShuffleBenchToDeck {
            chooser: 0,
            target_player: 1,
            remaining: 2,
            allow_done: true,
            chosen: 0,
        })
    ));
    assert!(!g.legal_mask()[Action::EndOrDone.encode()]);
    g.step(Action::SelectBench(0)).unwrap();
    assert!(g.players[1].bench[0].is_empty());
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ShuffleBenchToDeck {
            remaining: 1,
            chosen: 1,
            ..
        })
    ));
    assert!(g.legal_mask()[Action::EndOrDone.encode()]);
    g.step(Action::SelectBench(1)).unwrap();
    assert!(g.players[1].bench[1].is_empty());
    check_invariants(&g).unwrap();
}
