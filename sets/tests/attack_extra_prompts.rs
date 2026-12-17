//! Pure-data AttackExtra effects that require a choice must prompt instead of
//! silently using a fixed target/Energy.

use ct_core::action::Action;
use ct_core::cards::CARD_FIRE_ENERGY;
use ct_core::invariants::check_invariants;
use ct_core::pending::{AttachedCardDest, PendingStep};
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{CardDefId, SlotRef};
use ct_sets::generated_cards::{CARD_CHARIZARD_EX_OBF, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_NINETALES: CardDefId = 1542;
const CARD_SALANDIT: CardDefId = 1408;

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

fn set_active(g: &mut GameState, player: u8, def: CardDefId) {
    let cid = g.players[player as usize].active.top_card().unwrap();
    g.cards[cid as usize].def_id = def;
}

fn put_opponent_bench(g: &mut GameState, def: CardDefId) {
    let cid = g.players[1].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[1].bench[0].pokemon_stack.push(cid);
}

fn attach_active(g: &mut GameState, def: CardDefId) {
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[0].active.energies.push(cid);
}

#[test]
fn snipe_bench_damage_prompts_and_restricts_target_to_bench() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_NINETALES);
    set_active(&mut g, 1, CARD_CHARIZARD_EX_OBF);
    put_opponent_bench(&mut g, CARD_PIDGEY_OBF);
    attach_active(&mut g, CARD_FIRE_ENERGY);

    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[1].active.damage, 50);
    match g.pending.top() {
        Some(PendingStep::SnipeChooseTarget {
            attacker,
            target_player,
            damage,
            bench_only,
            per_damage_counter,
            ..
        }) => {
            assert_eq!(
                (attacker, target_player, damage, bench_only, per_damage_counter),
                (0, 1, 30, true, 0)
            );
        }
        other => panic!("expected bench-only snipe prompt, got {other:?}"),
    }
    let legal = g.legal_mask();
    assert!(!legal[Action::SelectSlot(0).encode()], "Active cannot be sniped");
    assert!(legal[Action::SelectSlot(1).encode()]);
    g.step(Action::SelectSlot(1)).unwrap();
    assert_eq!(g.players[1].bench[0].damage, 30);
    check_invariants(&g).unwrap();
}

#[test]
fn discard_self_energy_prompts_for_the_attached_card() {
    init_standard();
    let mut g = setup_turn2_p0();
    set_active(&mut g, 0, CARD_SALANDIT);
    attach_active(&mut g, CARD_FIRE_ENERGY);
    attach_active(&mut g, CARD_FIRE_ENERGY);

    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[1].active.damage, 30);
    match g.pending.top() {
        Some(PendingStep::ChooseAttachedCard {
            chooser,
            target_player,
            slot,
            dest: AttachedCardDest::Discard,
            allow_done: false,
            ..
        }) => {
            assert_eq!((chooser, target_player, slot), (0, 0, SlotRef::Active));
        }
        other => panic!("expected attached-energy discard prompt, got {other:?}"),
    }
    assert!(g.legal_mask()[Action::SelectActiveEnergy(0).encode()]);
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    assert_eq!(g.players[0].active.energies.len(), 1);
    assert_eq!(g.players[0].discard.len(), 1);
    check_invariants(&g).unwrap();
}
