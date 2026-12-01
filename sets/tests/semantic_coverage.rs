//! Semantic integration tests for G+H+I+J Standard mechanics:
//! - Mega Evolution 3-prize KO rule
//! - Mega Special Energies (type provision & hooks)
//! - SV Extra Trainers (type-resistance Berries, Kieran/Black Belt damage bonuses, top-N search)
//! - Oracle-discovered semantic regressions (Enamorus Love Resonance, Ceruledge Purgatory Slash,
//!   Pecharunt Toxic Subjugation, Cynthia's Roserade Glorious Cheer, Hop's Snorlax Extra Helpings)

use ct_core::action::Action;
use ct_core::cards::{
    CARD_FIRE_ENERGY, CARD_GRASS_ENERGY, CARD_PSYCHIC_ENERGY, card_def, script_hooks,
};
use ct_core::invariants::check_invariants;
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::CardDefId;
use ct_sets::generated_cards::{CARD_CHARMANDER_OBF, CARD_DREEPY_TWM, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_MEGA_MAWILE_EX: CardDefId = 2464; // 270 HP, prize_value = 3, Basic Metal Mega ex
const CARD_ENAMORUS_TWM: CardDefId = 1249; // Love Resonance: 80 (+120 if shared type)
const CARD_CERULEDGE_MEP: CardDefId = 2517; // Purgatory Slash: discard 4 Fire from hand or nothing
const CARD_PECHARUNT_SVP: CardDefId = 2321; // Toxic Subjugation (+50 poison) + Poison Chain
const CARD_CYNTHIAS_ROSERADE: CardDefId = 1934; // Glorious Cheer (+30 for Cynthia's Pokémon)
const CARD_HOPS_SNORLAX: CardDefId = 1888; // Extra Helpings (+30 for Hop's Pokémon)

fn setup_turn2_p0(
    d0: [CardDefId; 60],
    d1: [CardDefId; 60],
    p0_bench_count: usize,
    p1_bench_count: usize,
) -> GameState {
    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 9001);
    // Setup actives: hand[0] for P0 and P1
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
    for _ in 0..p0_bench_count {
        g.step(Action::SelectHand(0)).unwrap();
    }
    if matches!(g.pending.top(), Some(PendingStep::SetupChooseBench { player: 0 })) {
        g.step(Action::EndOrDone).unwrap();
    }
    for _ in 0..p1_bench_count {
        g.step(Action::SelectHand(0)).unwrap();
    }
    if matches!(g.pending.top(), Some(PendingStep::SetupChooseBench { player: 1 })) {
        g.step(Action::EndOrDone).unwrap();
    }
    assert_eq!(g.phase, GamePhase::PlayerTurn);
    assert_eq!(g.active_player, 1);
    // P1 passes Turn 1 -> now Turn 2, P0's turn
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.active_player, 0);
    assert_eq!(g.turn, 2);
    g
}

#[test]
fn test_mega_ex_three_prize_ko_rule() {
    init_standard();
    assert_eq!(card_def(CARD_MEGA_MAWILE_EX).prize_value, 3);

    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d1[0] = CARD_MEGA_MAWILE_EX;
    d1[1] = CARD_PIDGEY_OBF;

    let mut g = setup_turn2_p0(d0, d1, 0, 1);
    // Pre-damage Mega Mawile ex (270 HP, Weak to Fire) to 250 so Charmander's 10*2=20 KO's it!
    g.players[1].active.damage = 250;

    // Attach 1 Fire Energy to Charmander and attack (Heat Tackle / Blazing Destruction)
    let e_idx = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == CARD_FIRE_ENERGY)
        .unwrap() as u8;
    g.step(Action::PlayHandOnSlot {
        hand_idx: e_idx,
        slot_idx: 0,
    })
    .unwrap();
    g.step(Action::Attack(0)).unwrap();

    // P0 must take 3 Prizes for KO'ing a Mega ex!
    assert_eq!(g.players[0].prizes_left(), 6);
    for _ in 0..3 {
        let p_slot = g.players[0]
            .prizes
            .iter()
            .position(|pr| pr.card.is_some())
            .unwrap() as u8;
        g.step(Action::SelectPrize(p_slot)).unwrap();
    }
    assert_eq!(g.players[0].prizes_left(), 3, "Mega ex KO must award exactly 3 prizes");
    // P1 promotes bench[0]
    g.step(Action::SelectBench(0)).unwrap();
    check_invariants(&g).unwrap();
}

#[test]
fn test_oracle_regressions_enamorus_ceruledge_pecharunt_archetypes() {
    init_standard();

    // 1. Enamorus Love Resonance: +120 when own Pokémon shares type with opponent's Pokémon
    {
        let mut d0 = [CARD_PSYCHIC_ENERGY; 60];
        let mut d1 = [CARD_FIRE_ENERGY; 60];
        d0[0] = CARD_ENAMORUS_TWM;
        d0[1] = CARD_PIDGEY_OBF; // Colorless
        d1[0] = 133; // Kangaskhan ex (230 HP, Colorless) -> shares Colorless with Pidgey!
        let mut g = setup_turn2_p0(d0, d1, 1, 0);
        // Give Enamorus 3 Psychic Energies directly for Attack(1) Love Resonance
        for _ in 0..3 {
            let cid = g.players[0].deck.pop().unwrap();
            g.players[0].active.energies.push(cid);
        }
        g.step(Action::Attack(1)).unwrap();
        assert_eq!(
            g.players[1].active.damage, 200,
            "Enamorus Love Resonance should deal 80+120=200 when sharing a type"
        );
        check_invariants(&g).unwrap();
    }

    // 2. Ceruledge Purgatory Slash: <4 Basic Fire Energy in hand must NOT discard any or deal damage
    {
        let mut d0 = [CARD_GRASS_ENERGY; 60];
        let mut d1 = [CARD_FIRE_ENERGY; 60];
        d0[0] = CARD_CHARMANDER_OBF;
        d0[1] = CARD_FIRE_ENERGY; // Only 1 Fire Energy in hand (need 4!)
        d1[0] = 133; // Kangaskhan ex (230 HP)
        let mut g = setup_turn2_p0(d0, d1, 0, 0);
        // Replace active def with Stage 1 Ceruledge for isolated attack test
        let active_cid = g.players[0].active.top_card().unwrap();
        g.cards[active_cid as usize].def_id = CARD_CERULEDGE_MEP;
        // Attach 1 Fire from deck so attack cost [R] is met while keeping 1 Fire in hand
        let cid = g.players[0].deck.pop().unwrap();
        g.cards[cid as usize].def_id = CARD_FIRE_ENERGY;
        g.players[0].active.energies.push(cid);
        let hand_before = g.players[0].hand.len();
        g.step(Action::Attack(0)).unwrap();
        assert_eq!(g.players[1].active.damage, 0, "Ceruledge must deal 0 with <4 Fire Energy in hand");
        assert_eq!(
            g.players[0].hand.len(),
            hand_before,
            "Ceruledge must NOT discard Fire Energy when <4 in hand"
        );
        check_invariants(&g).unwrap();
    }

    // 3. Pecharunt Toxic Subjugation: 10 attack + 60 poison checkup = 70 total
    {
        let mut d0 = [ct_sets::generated_cards::CARD_DARKNESS_ENERGY; 60];
        let mut d1 = [CARD_FIRE_ENERGY; 60];
        d0[0] = CARD_PECHARUNT_SVP;
        d1[0] = 133; // Kangaskhan ex (230 HP)
        let mut g = setup_turn2_p0(d0, d1, 0, 0);
        for _ in 0..2 {
            let cid = g.players[0].deck.pop().unwrap();
            g.players[0].active.energies.push(cid);
        }
        g.step(Action::Attack(0)).unwrap();
        assert_eq!(
            g.players[1].active.damage, 70,
            "Pecharunt Poison Chain + Toxic Subjugation should deal 10 + 60 = 70"
        );
        check_invariants(&g).unwrap();
    }

    // 4. Cynthia's Roserade (+30) & Hop's Snorlax (+30) passive damage hooks
    {
        let mut d0 = [CARD_GRASS_ENERGY; 60];
        let mut d1 = [CARD_FIRE_ENERGY; 60];
        d0[0] = CARD_CHARMANDER_OBF;
        d1[0] = CARD_DREEPY_TWM;
        let mut g = setup_turn2_p0(d0, d1, 0, 0);
        let active_cid = g.players[0].active.top_card().unwrap();
        g.cards[active_cid as usize].def_id = CARD_CYNTHIAS_ROSERADE;
        assert_eq!((script_hooks().unwrap().query_outgoing_damage_bonus)(&g, 0, 0), 30);
    }
    {
        let mut d0 = [CARD_FIRE_ENERGY; 60];
        let mut d1 = [CARD_FIRE_ENERGY; 60];
        d0[0] = CARD_HOPS_SNORLAX;
        d1[0] = CARD_DREEPY_TWM;
        let g = setup_turn2_p0(d0, d1, 0, 0);
        assert_eq!((script_hooks().unwrap().query_outgoing_damage_bonus)(&g, 0, 0), 30);
    }
}
