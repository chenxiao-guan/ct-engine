//! Multi-Energy discard attacks: choose one or more attached Energy cards from
//! the allowed own Pokémon and deal damage for each discarded card.

use ct_core::action::Action;
use ct_core::cards::CARD_WATER_ENERGY;
use ct_core::invariants::check_invariants;
use ct_core::pending::{CardFilter, PendingStep};
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{CardDefId, SpecialConditions as SC};
use ct_sets::generated_cards::{
    CARD_CHARIZARD_EX_OBF, CARD_LIGHTNING_ENERGY, CARD_PIDGEY_OBF,
};
use ct_sets::init_standard;

const CARD_CHIEN_PAO_EX: CardDefId = 441;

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
fn chien_pao_may_discard_any_number_of_water_energy_for_damage() {
    init_standard();
    let mut g = setup_turn2_p0();
    let active = g.players[0].active.top_card().unwrap();
    g.cards[active as usize].def_id = CARD_CHIEN_PAO_EX;
    let opp_active = g.players[1].active.top_card().unwrap();
    g.cards[opp_active as usize].def_id = CARD_CHARIZARD_EX_OBF;
    for _ in 0..3 {
        let cid = g.players[0].deck.pop().unwrap();
        g.cards[cid as usize].def_id = CARD_WATER_ENERGY;
        g.players[0].active.energies.push(cid);
    }

    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();
    match g.pending.top() {
        Some(PendingStep::DiscardEnergyForDamage {
            player,
            filter: CardFilter::BasicEnergyOfType(ct_core::types::EnergyType::Water),
            fixed_source: None,
            source: None,
            remaining: 60,
            allow_done: true,
            base: 0,
            per_count: 60,
            discarded: 0,
            ..
        }) => assert_eq!(player, 0),
        other => panic!("expected energy-discard prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::EndOrDone.encode()]);
    g.step(Action::SelectSlot(0)).unwrap();
    match g.pending.top() {
        Some(PendingStep::DiscardEnergyForDamage {
            source: Some(ct_core::types::SlotRef::Active),
            discarded: 0,
            ..
        }) => {}
        other => panic!("expected active Energy choice, got {other:?}"),
    }
    assert!(g.legal_mask()[Action::SelectActiveEnergy(0).encode()]);
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    assert_eq!(g.players[0].active.energies.len(), 2);
    match g.pending.top() {
        Some(PendingStep::DiscardEnergyForDamage {
            source: None,
            discarded: 1,
            ..
        }) => {}
        other => panic!("expected an optional second discard prompt, got {other:?}"),
    }
    assert_eq!(g.players[1].active.damage, 0);
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.players[1].active.damage, 60);
    check_invariants(&g).unwrap();
}

#[test]
fn bellibolt_paralyzes_only_after_discarding_two_lightning() {
    init_standard();
    let mut g = setup_turn2_p0();
    let active = g.players[0].active.top_card().unwrap();
    g.cards[active as usize].def_id = 459;
    let opp_active = g.players[1].active.top_card().unwrap();
    g.cards[opp_active as usize].def_id = CARD_CHARIZARD_EX_OBF;
    for _ in 0..3 {
        let cid = g.players[0].deck.pop().unwrap();
        g.cards[cid as usize].def_id = CARD_LIGHTNING_ENERGY;
        g.players[0].active.energies.push(cid);
    }

    assert!(g.legal_mask()[Action::Attack(1).encode()]);
    g.step(Action::Attack(1)).unwrap();
    match g.pending.top() {
        Some(PendingStep::DiscardEnergyForDamage {
            fixed_source: Some(ct_core::types::SlotRef::Active),
            source: Some(ct_core::types::SlotRef::Active),
            remaining: 2,
            allow_done: true,
            then_paralyze_at: 2,
            ..
        }) => {}
        other => panic!("expected optional Lightning discard prompt, got {other:?}"),
    }
    // One discard is not enough to Paralyze.
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    assert!(!g.players[1].active.conditions.has(SC::PARALYZED));
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::DiscardEnergyForDamage { remaining: 1, .. })
    ));
    g.step(Action::EndOrDone).unwrap();
    assert!(!g.players[1].active.conditions.has(SC::PARALYZED));

    // Discarding both applies Paralyzed.
    let _ = g.legal_mask();
    // The attack already resolved above; build the same situation again.
    let mut g = setup_turn2_p0();
    let active = g.players[0].active.top_card().unwrap();
    g.cards[active as usize].def_id = 459;
    let opp_active = g.players[1].active.top_card().unwrap();
    g.cards[opp_active as usize].def_id = CARD_CHARIZARD_EX_OBF;
    for _ in 0..3 {
        let cid = g.players[0].deck.pop().unwrap();
        g.cards[cid as usize].def_id = CARD_LIGHTNING_ENERGY;
        g.players[0].active.energies.push(cid);
    }
    g.step(Action::Attack(1)).unwrap();
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    assert!(g.players[1].active.conditions.has(SC::PARALYZED));
    check_invariants(&g).unwrap();
}

#[test]
fn staraptor_discards_two_energy_and_snipes_a_bench_target() {
    init_standard();
    let mut g = setup_turn2_p0();
    let active = g.players[0].active.top_card().unwrap();
    g.cards[active as usize].def_id = 2701;
    let opp_active = g.players[1].active.top_card().unwrap();
    g.cards[opp_active as usize].def_id = CARD_CHARIZARD_EX_OBF;
    let bench = g.players[1].deck.pop().unwrap();
    g.cards[bench as usize].def_id = CARD_PIDGEY_OBF;
    g.players[1].bench[0].pokemon_stack.push(bench);
    for _ in 0..3 {
        let cid = g.players[0].deck.pop().unwrap();
        g.cards[cid as usize].def_id = CARD_WATER_ENERGY;
        g.players[0].active.energies.push(cid);
    }

    assert!(g.legal_mask()[Action::Attack(1).encode()]);
    g.step(Action::Attack(1)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::DiscardEnergyForDamage {
            fixed_source: Some(ct_core::types::SlotRef::Active),
            allow_done: false,
            then_snipe_damage: 50,
            ..
        })
    ));
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::SnipeChooseTarget {
            damage: 50,
            bench_only: true,
            ..
        })
    ));
    assert!(g.legal_mask()[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap();
    assert_eq!(g.players[1].bench[0].damage, 50);
    check_invariants(&g).unwrap();
}
