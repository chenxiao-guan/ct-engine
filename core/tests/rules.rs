use ct_core::action::Action;
use ct_core::cards::{
    CARD_BLAZEFOX, CARD_EMBERLING, CARD_FIRE_ENERGY, CARD_GRASS_ENERGY,
    CARD_PROBE_BENCH8_STADIUM, CARD_PROBE_DISCARD_DRAW, CARD_PROBE_GUARD_SHELL,
    CARD_PROBE_HP_STADIUM, CARD_PROBE_TERA_SHIELD, CARD_TITAN_EX, CARD_VENOMBUG,
    CARD_WATER_ENERGY, sample_fire_deck, sample_water_grass_deck,
};
use ct_core::effect::{query_bench_limit, query_max_hp};
use ct_core::invariants::{check_invariants, check_mask_totality};
use ct_core::pending::PendingStep;
use ct_core::state::{GameOutcome, GamePhase, GameState};
use ct_core::types::{CardDefId, SlotRef, SpecialConditions as SC};

fn finish_setup_minimal(game: &mut GameState) {
    while game.phase == GamePhase::Setup {
        let mask = game.legal_mask();
        let act = if mask[Action::EndOrDone.encode()] {
            Action::EndOrDone
        } else if mask[Action::SelectNumber(0).encode()] {
            Action::SelectNumber(0)
        } else {
            let idx = mask.iter().position(|&b| b).expect("legal action in setup");
            Action::decode(idx).unwrap()
        };
        game.step(act).expect("setup step");
    }
    check_invariants(game).unwrap();
}

/// Helper: build a clean Turn 1/2 state by placing specific cards directly in a valid 120-card state.
fn make_clean_game(deck0: [CardDefId; 60], deck1: [CardDefId; 60], seed: u64) -> GameState {
    let mut g = GameState::new(deck0, deck1, seed);
    finish_setup_minimal(&mut g);
    g
}

fn find_hand_idx(game: &GameState, player: u8, def_id: CardDefId) -> Option<u8> {
    game.players[player as usize]
        .hand
        .as_slice()
        .iter()
        .position(|&id| game.cards[id as usize].def_id == def_id)
        .map(|i| i as u8)
}

/// Move a specific card def from player's deck to hand (preserving 120-card conservation).
fn tutor_to_hand(game: &mut GameState, player: u8, def_id: CardDefId) -> u8 {
    if let Some(h) = find_hand_idx(game, player, def_id) {
        return h;
    }
    let deck = &mut game.players[player as usize].deck;
    let pos = deck
        .as_slice()
        .iter()
        .position(|&id| game.cards[id as usize].def_id == def_id)
        .expect("card must exist in deck");
    let inst = deck.remove_at(pos).unwrap();
    game.players[player as usize].hand.push(inst);
    (game.players[player as usize].hand.len() - 1) as u8
}

#[test]
fn test_determinism_and_serde_roundtrip() {
    let d0 = sample_fire_deck();
    let d1 = sample_water_grass_deck();
    let mut g1 = GameState::new(d0, d1, 42);
    let mut g2 = GameState::new(d0, d1, 42);

    let mut step_rng = ct_core::rng::Rng::from_seed(999);
    for step_i in 0..80 {
        if g1.is_over() {
            break;
        }
        let mask = g1.legal_mask();
        let legal: Vec<usize> = mask
            .iter()
            .enumerate()
            .filter_map(|(i, &b)| b.then_some(i))
            .collect();
        let pick = legal[step_rng.gen_range(legal.len())];
        g1.step_index(pick).unwrap();
        g2.step_index(pick).unwrap();

        if step_i == 25 {
            let json = serde_json::to_string(&g1).unwrap();
            g1 = serde_json::from_str(&json).unwrap();
        }
        assert_eq!(g1, g2);
        check_invariants(&g1).unwrap();
    }
}

#[test]
fn test_turn1_restrictions_and_mask_totality() {
    let mut g = make_clean_game(sample_fire_deck(), sample_fire_deck(), 7);
    assert_eq!(g.turn, 1);
    let p0 = g.active_player;
    assert_eq!(p0, g.first_player);

    // First player must draw 1 card at the start of Turn 1 (60 - 7 hand - 6 prizes = 47,
    // minus 1 Active = 6 in hand, plus 1 Turn-1 draw = 7 in hand and 46 in deck).
    assert_eq!(g.players[p0 as usize].hand.len(), 7, "first player should draw at start of turn 1");
    assert_eq!(g.players[p0 as usize].deck.len(), 46, "first player deck should decrease by 1 on turn 1 draw");
    assert!(
        g.event_log
            .visible_events(p0)
            .iter()
            .any(|e| e.kind == ct_core::knowledge::EventKind::TurnStarted && e.turn == 1 && e.actor == p0),
        "Turn 1 should emit a TurnStarted event for first_player"
    );

    // Attach energy so attack would otherwise be affordable, verify Attack is STILL illegal on T1.
    let e_idx = tutor_to_hand(&mut g, p0, CARD_FIRE_ENERGY);
    g.step(Action::PlayHandOnSlot {
        hand_idx: e_idx,
        slot_idx: 0,
    })
    .unwrap();

    let mask = g.legal_mask();
    assert!(!mask[Action::Attack(0).encode()], "first player cannot attack on turn 1");
    assert!(!mask[Action::Attack(1).encode()]);
    check_mask_totality(&g).unwrap();
}

#[test]
fn test_special_conditions_mutual_exclusion_and_retreat_clear() {
    let mut cond = SC::default();
    cond.apply(SC::POISONED);
    cond.apply(SC::BURNED);
    cond.apply(SC::ASLEEP);
    assert!(cond.has(SC::POISONED) && cond.has(SC::BURNED) && cond.has(SC::ASLEEP));

    // Applying Paralyzed overwrites Asleep, keeps Poisoned & Burned.
    cond.apply(SC::PARALYZED);
    assert!(cond.has(SC::POISONED) && cond.has(SC::BURNED));
    assert!(!cond.has(SC::ASLEEP) && cond.has(SC::PARALYZED));

    // Applying Confused overwrites Paralyzed.
    cond.apply(SC::CONFUSED);
    assert!(!cond.has(SC::PARALYZED) && cond.has(SC::CONFUSED));

    // Retreat clears Poisoned/Confused on old Active.
    let mut g = make_clean_game(sample_fire_deck(), sample_water_grass_deck(), 11);
    let p = g.active_player;
    // Put a Basic on bench and attach 2 energies to active so any starter can retreat.
    let b_card = tutor_to_hand(&mut g, p, CARD_EMBERLING);
    g.step(Action::SelectHand(b_card)).unwrap();
    // Directly attach energies via legal turn-end + attach or move from deck cleanly for test.
    for _ in 0..2 {
        let e = tutor_to_hand(&mut g, p, CARD_FIRE_ENERGY);
        let inst = g.players[p as usize].hand.remove_at(e as usize).unwrap();
        g.players[p as usize].active.energies.push(inst);
    }
    g.players[p as usize].active.conditions.apply(SC::POISONED);
    g.players[p as usize].active.conditions.apply(SC::CONFUSED);

    g.step(Action::RetreatToBench(0)).unwrap();
    while let Some(PendingStep::DiscardRetreatEnergy { .. }) = g.pending.top() {
        g.step(Action::SelectActiveEnergy(0)).unwrap();
    }
    assert!(g.players[p as usize].bench[0].conditions.is_empty());
    check_invariants(&g).unwrap();
}

#[test]
fn test_probe1_hp_stadium_aura_and_immediate_ko_on_removal() {
    let mut g = make_clean_game(sample_fire_deck(), sample_fire_deck(), 13);
    let p = g.active_player;
    // Ensure P has a Basic Emberling (70 HP) on Bench 0 and Vitality Stadium in hand.
    let emb = tutor_to_hand(&mut g, p, CARD_EMBERLING);
    g.step(Action::SelectHand(emb)).unwrap();
    let stad = tutor_to_hand(&mut g, p, CARD_PROBE_HP_STADIUM);
    g.step(Action::SelectHand(stad)).unwrap();

    assert_eq!(query_max_hp(&g, p, SlotRef::Bench(0)), 120); // 70 + 50
    g.players[p as usize].bench[0].damage = 80; // survives at 120 HP!
    check_invariants(&g).unwrap();

    // Advance to opponent's turn and replace Stadium with Expanded Arena -> instant KO!
    g.step(Action::EndOrDone).unwrap();
    let opp = g.active_player;
    let prizes_before = g.players[opp as usize].prizes_left();
    let stad2 = tutor_to_hand(&mut g, opp, CARD_PROBE_BENCH8_STADIUM);
    g.step(Action::SelectHand(stad2)).unwrap();

    // Emberling should be KO'd immediately and opponent prompted to choose 1 prize.
    assert!(g.players[p as usize].bench[0].is_empty());
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ChoosePrizes { player, remaining: 1 }) if player == opp
    ));
    g.step(Action::SelectPrize(0)).unwrap();
    assert_eq!(g.players[opp as usize].prizes_left(), prizes_before - 1);
    check_invariants(&g).unwrap();
}

#[test]
fn test_probe2_multistep_pending_stack_and_mid_step_clone_isolation() {
    let mut g = make_clean_game(sample_fire_deck(), sample_water_grass_deck(), 19);
    let p = g.active_player;
    let item = tutor_to_hand(&mut g, p, CARD_PROBE_DISCARD_DRAW);
    let hand_before = g.players[p as usize].hand.len();
    let discard_before = g.players[p as usize].discard.len();

    // Play Cycle Kit -> pauses at DiscardHand { remaining: 2 }
    g.step(Action::SelectHand(item)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::DiscardHand { player, remaining: 2 }) if player == p
    ));

    // Discard 1st card
    g.step(Action::SelectHand(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::DiscardHand { player, remaining: 1 }) if player == p
    ));

    // Clone MID-RESOLUTION and take two different 2nd-discard choices!
    let mut branch_a = g.clone();
    let mut branch_b = g.clone();
    let card_0 = branch_a.players[p as usize].hand.get(0).unwrap();
    let card_1 = branch_b.players[p as usize].hand.get(1).unwrap();

    branch_a.step(Action::SelectHand(0)).unwrap();
    branch_b.step(Action::SelectHand(1)).unwrap();

    // Both branches must finish DrawCards(2) automatically and diverge cleanly.
    assert!(branch_a.pending.is_empty());
    assert!(branch_b.pending.is_empty());
    assert!(branch_a.players[p as usize].discard.contains(card_0));
    assert!(!branch_a.players[p as usize].discard.contains(card_1));
    assert!(branch_b.players[p as usize].discard.contains(card_1));
    assert_eq!(branch_a.players[p as usize].hand.len(), hand_before - 1 - 2 + 2);
    assert_eq!(branch_a.players[p as usize].discard.len(), discard_before + 3);
    check_invariants(&branch_a).unwrap();
    check_invariants(&branch_b).unwrap();
}

#[test]
fn test_probe3_tera_bench_blocks_put_damage_but_not_put_counters() {
    let mut d0 = [CARD_WATER_ENERGY; 60];
    for s in &mut d0[0..20] {
        *s = CARD_PROBE_TERA_SHIELD;
    }
    let mut d1 = [CARD_WATER_ENERGY; 60];
    for s in &mut d1[0..20] {
        *s = CARD_PROBE_TERA_SHIELD;
    }
    let mut g = make_clean_game(d0, d1, 23);

    // End Turn 1 so Turn 2 player can attack.
    let p_first = g.active_player;
    let b_idx = tutor_to_hand(&mut g, p_first, CARD_PROBE_TERA_SHIELD);
    g.step(Action::SelectHand(b_idx)).unwrap();
    g.step(Action::EndOrDone).unwrap();

    let atk_p = g.active_player;
    let def_p = 1 - atk_p;
    assert!(!g.players[def_p as usize].bench[0].is_empty());

    // Attach 1 energy to attacker.
    let e = tutor_to_hand(&mut g, atk_p, CARD_WATER_ENERGY);
    g.step(Action::PlayHandOnSlot {
        hand_idx: e,
        slot_idx: 0,
    })
    .unwrap();

    // Branch A: Attack 0 (SnipeBenchDamage 20) -> blocked on benched Tera!
    let mut g_dmg = g.clone();
    g_dmg.step(Action::Attack(0)).unwrap();
    assert_eq!(g_dmg.players[def_p as usize].active.damage, 40);
    assert_eq!(
        g_dmg.players[def_p as usize].bench[0].damage, 0,
        "Tera bench shield must block PutDamage"
    );

    // Branch B: Attack 1 (SnipeBenchCounters 2) -> bypasses Tera bench shield!
    let mut g_cnt = g.clone();
    g_cnt.step(Action::Attack(1)).unwrap();
    assert_eq!(g_cnt.players[def_p as usize].active.damage, 20);
    assert_eq!(
        g_cnt.players[def_p as usize].bench[0].damage, 20,
        "PutCounters must bypass Tera bench shield"
    );
    check_invariants(&g_dmg).unwrap();
    check_invariants(&g_cnt).unwrap();
}

#[test]
fn test_probe4_guard_shell_timed_modifier_reduces_damage_and_expires() {
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    for s in &mut d0[0..20] {
        *s = CARD_PROBE_GUARD_SHELL;
    }
    let mut d1 = [CARD_GRASS_ENERGY; 60];
    for s in &mut d1[0..20] {
        *s = CARD_TITAN_EX;
    }
    let mut g = make_clean_game(d0, d1, 31);
    // Ensure Guard Shell (player 0) attacks on Turn 2 or 3.
    if g.active_player == 0 {
        g.step(Action::EndOrDone).unwrap();
        g.step(Action::EndOrDone).unwrap();
    } else {
        g.step(Action::EndOrDone).unwrap();
    }
    assert_eq!(g.active_player, 0);

    // Attach 1 energy to Guard Shell and use Iron Guard (-30 incoming damage next turn).
    let e0 = tutor_to_hand(&mut g, 0, CARD_FIRE_ENERGY);
    g.step(Action::PlayHandOnSlot {
        hand_idx: e0,
        slot_idx: 0,
    })
    .unwrap();
    g.step(Action::Attack(0)).unwrap();

    // Now it's Player 1's turn with Titan ex. Give Titan ex 2 energies and attack with Stun Slam (90).
    assert_eq!(g.active_player, 1);
    for _ in 0..2 {
        let e1 = tutor_to_hand(&mut g, 1, CARD_GRASS_ENERGY);
        let inst = g.players[1].hand.remove_at(e1 as usize).unwrap();
        g.players[1].active.energies.push(inst);
    }
    g.step(Action::Attack(0)).unwrap();

    // Guard Shell should take 90 - 30 = 60 damage, and modifier must expire after Player 1's turn!
    assert_eq!(g.players[0].active.damage, 60);
    assert!(g.players[0].active.modifiers.as_slice().is_empty());
    check_invariants(&g).unwrap();
}

#[test]
fn test_probe5_expanded_arena_bench_8_to_5_forced_shrink() {
    let mut d = [CARD_FIRE_ENERGY; 60];
    for s in &mut d[0..30] {
        *s = CARD_EMBERLING;
    }
    for s in &mut d[30..36] {
        *s = CARD_PROBE_BENCH8_STADIUM;
    }
    for s in &mut d[36..42] {
        *s = CARD_PROBE_HP_STADIUM;
    }
    let mut g = make_clean_game(d, d, 37);
    let p = g.active_player;
    let stad8 = tutor_to_hand(&mut g, p, CARD_PROBE_BENCH8_STADIUM);
    g.step(Action::SelectHand(stad8)).unwrap();
    assert_eq!(query_bench_limit(&g, p), 8);

    // Bench 6 Emberlings!
    while g.players[p as usize].bench_count() < 6 {
        let emb = tutor_to_hand(&mut g, p, CARD_EMBERLING);
        g.step(Action::SelectHand(emb)).unwrap();
    }
    assert_eq!(g.players[p as usize].bench_count(), 6);
    check_invariants(&g).unwrap();

    // Opponent replaces Expanded Arena with Vitality Stadium -> forced shrink to 5!
    g.step(Action::EndOrDone).unwrap();
    let opp = g.active_player;
    let stad_hp = tutor_to_hand(&mut g, opp, CARD_PROBE_HP_STADIUM);
    g.step(Action::SelectHand(stad_hp)).unwrap();

    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::DiscardBenchToLimit { player, target_limit: 5 }) if player == p
    ));
    g.step(Action::SelectBench(5)).unwrap();
    assert_eq!(g.players[p as usize].bench_count(), 5);
    assert!(g.pending.is_empty());
    check_invariants(&g).unwrap();
}

#[test]
fn test_deck_out_loss_and_ex_two_prizes() {
    // Deck-out test: empty opponent's deck, end turn -> opponent loses immediately.
    let mut g = make_clean_game(sample_fire_deck(), sample_water_grass_deck(), 55);
    let p = g.active_player;
    let opp = 1 - p;
    while let Some(c) = g.players[opp as usize].deck.pop() {
        g.players[opp as usize].discard.push(c);
    }
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.phase, GamePhase::Finished);
    assert_eq!(g.winner, Some(GameOutcome::Winner(p)));
    check_invariants(&g).unwrap();

    // Verify unused imports are exercised: Blazefox, Pyrodrake, Venombug exist in builtin table.
    assert_eq!(ct_core::card_def(CARD_BLAZEFOX).evolves_from, Some(CARD_EMBERLING));
    assert_eq!(ct_core::card_def(CARD_VENOMBUG).resistance, Some((ct_core::EnergyType::Water, 30)));
    assert_eq!(ct_core::card_def(CARD_TITAN_EX).prize_value, 2);
}
