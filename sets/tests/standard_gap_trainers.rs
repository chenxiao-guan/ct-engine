//! Boundary tests for the first Delta Reign (DLR) trainer batch.
//!
//! These cards used the overlay-filled text from `tools/gen_carddb/overlays/`
//! and are implemented on existing hooks: heal, incoming-damage, ability-lock
//! and KO-prize-delta.

use ct_core::action::Action;
use ct_core::cards::{card_def, script_hooks};
use ct_core::effect::query_ability_locked;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{CardDefId, SlotRef};
use ct_sets::generated_cards::{CARD_CHARMANDER_OBF, CARD_CHARIZARD_EX_OBF, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_CUSTOM_VEST: CardDefId = 3057;
const CARD_GRISHAM: CardDefId = 3058;
const CARD_LEGENDARY_PYRODUCT: CardDefId = 3059;
const CARD_LEGENDARY_SUMMIT: CardDefId = 3060;
const CARD_TASTY_RICE_BALL: CardDefId = 3063;
const CARD_MEGA_MAWILE_EX: CardDefId = 2464;

fn setup_turn2_p0() -> GameState {
    let mut d0 = [CARD_CHARMANDER_OBF; 60];
    let mut d1 = [CARD_PIDGEY_OBF; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d1[0] = CARD_PIDGEY_OBF;
    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 9001);
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    if matches!(
        g.pending.top(),
        Some(ct_core::pending::PendingStep::SetupChooseBench { player: 0 })
    ) {
        g.step(Action::EndOrDone).unwrap();
    }
    if matches!(
        g.pending.top(),
        Some(ct_core::pending::PendingStep::SetupChooseBench { player: 1 })
    ) {
        g.step(Action::EndOrDone).unwrap();
    }
    assert_eq!(g.phase, GamePhase::PlayerTurn);
    assert_eq!(g.active_player, 1);
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.active_player, 0);
    g
}

fn give_card(g: &mut GameState, player: u8, def: CardDefId) -> u8 {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[player as usize].hand.push(cid);
    (g.players[player as usize].hand.len() - 1) as u8
}

fn put_stadium(g: &mut GameState, def: CardDefId) {
    let cid = g.players[0].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.stadium = Some((0, cid));
}

#[test]
fn grisham_heals_every_pokemon_in_play_by_50() {
    init_standard();
    let mut g = setup_turn2_p0();
    g.players[0].active.damage = 80;
    g.players[1].active.damage = 100;
    // Put a damaged benched Pokémon on P0's bench.
    let bench_cid = g.players[0].deck.pop().unwrap();
    g.cards[bench_cid as usize].def_id = CARD_PIDGEY_OBF;
    g.players[0].bench[0].pokemon_stack.push(bench_cid);
    g.players[0].bench[0].damage = 30;

    let idx = give_card(&mut g, 0, CARD_GRISHAM);
    g.step(Action::SelectHand(idx)).unwrap();

    assert_eq!(g.players[0].active.damage, 30);
    assert_eq!(g.players[0].bench[0].damage, 0, "heal clamps at 0");
    assert_eq!(g.players[1].active.damage, 50);
}

#[test]
fn tasty_rice_ball_scales_with_copies_already_in_discard() {
    init_standard();
    let mut g = setup_turn2_p0();
    g.players[0].active.damage = 100;

    for _ in 0..2 {
        let cid = g.players[0].deck.pop().unwrap();
        g.cards[cid as usize].def_id = CARD_TASTY_RICE_BALL;
        g.players[0].discard.push(cid);
    }

    let idx = give_card(&mut g, 0, CARD_TASTY_RICE_BALL);
    g.step(Action::SelectHand(idx)).unwrap();

    // 30 base + 2 other copies * 30 = 90; the played copy is excluded.
    assert_eq!(g.players[0].active.damage, 10);
}

#[test]
fn tasty_rice_ball_not_playable_without_damage() {
    init_standard();
    let mut g = setup_turn2_p0();
    g.players[0].active.damage = 0;
    let idx = give_card(&mut g, 0, CARD_TASTY_RICE_BALL);
    assert!(
        !g.legal_mask()[Action::SelectHand(idx).encode()],
        "Tasty Rice Ball requires a damaged Active"
    );
}

#[test]
fn custom_vest_reduces_mega_ex_attack_damage_by_60() {
    init_standard();
    let mut g = setup_turn2_p0();
    g.cards[g.players[1].active.top_card().unwrap() as usize].def_id = CARD_MEGA_MAWILE_EX;

    let idx = give_card(&mut g, 0, CARD_CUSTOM_VEST);
    g.step(Action::PlayHandOnSlot {
        hand_idx: idx,
        slot_idx: 0,
    })
    .unwrap();
    assert!(g.players[0].active.tools.len() == 1);

    let hooks = script_hooks().expect("standard hooks");
    let damage = (hooks.query_incoming_damage)(&g, 1, 0, SlotRef::Active, 200);
    assert_eq!(damage, Some(140), "Custom Vest reduces Mega ex damage by 60");
}

#[test]
fn legendary_pyroduct_locks_only_evolution_abilities() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_LEGENDARY_PYRODUCT);

    g.cards[g.players[0].active.top_card().unwrap() as usize].def_id = CARD_CHARIZARD_EX_OBF;
    assert!(
        query_ability_locked(&g, 0, SlotRef::Active),
        "Stage2 Ability must be locked by Legendary Pyroduct"
    );

    g.cards[g.players[0].active.top_card().unwrap() as usize].def_id = CARD_PIDGEY_OBF;
    assert!(
        !query_ability_locked(&g, 0, SlotRef::Active),
        "Basic Pokémon keep their Ability"
    );
}

#[test]
fn legendary_summit_reduces_prize_for_colorless_ko_only() {
    init_standard();
    let mut g = setup_turn2_p0();
    put_stadium(&mut g, CARD_LEGENDARY_SUMMIT);
    let hooks = script_hooks().expect("standard hooks");

    g.cards[g.players[1].active.top_card().unwrap() as usize].def_id = CARD_PIDGEY_OBF;
    assert_eq!(
        (hooks.query_ko_prize_delta)(&g, 1, SlotRef::Active),
        -1,
        "Colorless KO takes one fewer Prize"
    );

    g.cards[g.players[1].active.top_card().unwrap() as usize].def_id = CARD_CHARMANDER_OBF;
    assert_eq!(
        (hooks.query_ko_prize_delta)(&g, 1, SlotRef::Active),
        0,
        "non-Colorless KO is unaffected"
    );
    assert_eq!(card_def(CARD_LEGENDARY_SUMMIT).name, "Legendary Summit");
}

#[test]
fn spikemuth_gym_is_activatable_via_use_stadium() {
    init_standard();
    let mut g = setup_turn2_p0();
    const CARD_SPIKEMUTH_GYM: CardDefId = 2093;
    const CARD_MARNIES_PURRLOIN: CardDefId = 2055;

    // Place a Marnie's Pokémon in P0's deck and put Spikemuth Gym into play.
    let target = g.players[0].deck.as_slice()[0];
    g.cards[target as usize].def_id = CARD_MARNIES_PURRLOIN;
    put_stadium(&mut g, CARD_SPIKEMUTH_GYM);

    let mask = g.legal_mask();
    assert!(
        mask[Action::UseStadium.encode()],
        "Spikemuth Gym (script=0 hook-based stadium) must expose Action::UseStadium"
    );

    let hand_before = g.players[0].hand.len();
    g.step(Action::UseStadium).unwrap();
    assert_eq!(g.players[0].hand.len(), hand_before + 1);
    assert!(
        !g.legal_mask()[Action::UseStadium.encode()],
        "Spikemuth Gym cannot be used twice in the same turn"
    );
}
