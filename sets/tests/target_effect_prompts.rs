//! Interactive opponent-target / hand-reveal effects for Tsareena ex and
//! Kecleon.

use ct_core::action::Action;
use ct_core::cards::{CARD_GRASS_ENERGY, CARD_WATER_ENERGY, card_def};
use ct_core::invariants::check_invariants;
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::CardDefId;
use ct_sets::generated_cards::{
    CARD_CHARIZARD_EX_OBF, CARD_CHARMANDER_OBF, CARD_DREEPY_TWM, CARD_PIDGEY_OBF,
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

fn add_to_hand(g: &mut GameState, def: CardDefId) -> u8 {
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[0].hand.push(cid);
    (g.players[0].hand.len() - 1) as u8
}

#[test]
fn tsareena_ex_puts_counters_until_target_has_30_hp() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 816);
    attach_active(&mut g, CARD_GRASS_ENERGY, 1);
    let opp_active = g.players[1].active.top_card().unwrap();
    g.cards[opp_active as usize].def_id = CARD_CHARIZARD_EX_OBF;
    let opp_hp = card_def(CARD_CHARIZARD_EX_OBF).hp;
    assert_eq!(g.players[1].active.damage, 0);
    g.step(Action::Attack(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::PutCountersUntilRemainingHp {
            attacker: 0,
            target_player: 1,
            remaining_hp: 30,
        })
    ));
    assert!(g.legal_mask()[Action::SelectSlot(0).encode()]);
    g.step(Action::SelectSlot(0)).unwrap();
    assert_eq!(g.players[1].active.damage, opp_hp - 30);
    check_invariants(&g).unwrap();
}

#[test]
fn kecleon_reveals_selected_pokemon_and_scales_with_distinct_types() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 3049);
    attach_active(&mut g, CARD_WATER_ENERGY, 2);
    let opp_active = g.players[1].active.top_card().unwrap();
    g.cards[opp_active as usize].def_id = CARD_CHARIZARD_EX_OBF;
    while let Some(c) = g.players[0].hand.pop() {
        g.players[0].discard.push(c);
    }
    let _pidgey = add_to_hand(&mut g, CARD_PIDGEY_OBF);
    let _charmander = add_to_hand(&mut g, CARD_CHARMANDER_OBF);
    let _dreepy = add_to_hand(&mut g, CARD_DREEPY_TWM);

    g.step(Action::Attack(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::RevealHandPokemonForDamage {
            player: 0,
            seen_types: 0,
            per_type_damage: 30,
        })
    ));
    assert!(g.legal_mask()[Action::EndOrDone.encode()]);
    // Reveal Colorless (Pidgey) and Fire (Charmander): two distinct types.
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(1)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::RevealHandPokemonForDamage { .. })
    ));
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.players[1].active.damage, 60);
    check_invariants(&g).unwrap();
}
