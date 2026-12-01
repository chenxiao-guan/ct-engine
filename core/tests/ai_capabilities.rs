use ct_core::cards::{
    CARD_AQUAFIN, CARD_EMBERLING, CARD_FIRE_ENERGY, CARD_WATER_ENERGY, sample_fire_deck,
    sample_water_grass_deck,
};
use ct_core::rng::Rng;
use ct_core::{
    Action, GameState, N_ACTIONS, OBS_DIM, OBS_IDS_DIM, OMNISCIENT_DIM, all_attack_metadata,
    all_card_metadata, check_invariants,
};

fn advance_to_player_turn(game: &mut GameState, seed: u64) {
    let mut rng = Rng::from_seed(seed);
    while !game.is_over() && (game.phase != ct_core::GamePhase::PlayerTurn || !game.pending.is_empty()) {
        let mask = game.legal_mask();
        let legal: Vec<usize> = mask
            .iter()
            .enumerate()
            .filter_map(|(i, &ok)| if ok { Some(i) } else { None })
            .collect();
        let pick = legal[rng.gen_range(legal.len())];
        game.step_index(pick).unwrap();
    }
}

#[test]
fn test_strict_fog_of_war_byte_identical_non_leakage() {
    let d0 = sample_fire_deck();
    let d1 = sample_water_grass_deck();
    let mut base = GameState::new(d0, d1, 12345);
    advance_to_player_turn(&mut base, 999);
    assert!(check_invariants(&base).is_ok());

    // Ensure we have a state where P0 is acting (or check both viewers)
    let base_view_p0 = serde_json::to_vec(&base.observe_view(0)).unwrap();
    let mut base_obs_p0 = [0.0f32; OBS_DIM];
    let mut base_ids_p0 = [0i32; OBS_IDS_DIM];
    base.encode_obs(0, &mut base_obs_p0);
    base.encode_obs_ids(0, &mut base_ids_p0);

    // Mutate opponent (P1) hidden zones AND P0's unrevealed deck order
    let mut mutated = base.clone();
    // 1. Reverse P1's deck order
    mutated.players[1].deck.as_mut_slice().reverse();
    // 2. Mutate P1's hidden hand card def_ids
    for &cid in mutated.players[1].hand.as_slice() {
        mutated.cards[cid as usize].def_id = CARD_WATER_ENERGY;
    }
    // 3. Mutate P1's face-down prizes
    for slot in &mut mutated.players[1].prizes {
        if let Some(cid) = slot.card {
            if !slot.face_up {
                mutated.cards[cid as usize].def_id = CARD_AQUAFIN;
            }
        }
    }
    // 4. Reverse P0's own unrevealed deck order (P0 hasn't stacked top/bottom)
    mutated.players[0].deck.as_mut_slice().reverse();
    // 5. Mutate P0's own face-down prizes (since P0 has NOT searched deck yet)
    assert!(!mutated.players[0].knowledge.has_searched_deck);
    for slot in &mut mutated.players[0].prizes {
        if let Some(cid) = slot.card {
            if !slot.face_up {
                mutated.cards[cid as usize].def_id = CARD_FIRE_ENERGY;
            }
        }
    }

    let mut_view_p0 = serde_json::to_vec(&mutated.observe_view(0)).unwrap();
    let mut mut_obs_p0 = [0.0f32; OBS_DIM];
    let mut mut_ids_p0 = [0i32; OBS_IDS_DIM];
    mutated.encode_obs(0, &mut mut_obs_p0);
    mutated.encode_obs_ids(0, &mut mut_ids_p0);

    assert_eq!(
        base_view_p0, mut_view_p0,
        "ObserverView(0) leaked hidden opponent or unrevealed deck/prize info!"
    );
    assert_eq!(
        base_obs_p0.as_slice(),
        mut_obs_p0.as_slice(),
        "encode_obs(0) leaked hidden info!"
    );
    assert_eq!(
        base_ids_p0.as_slice(),
        mut_ids_p0.as_slice(),
        "encode_obs_ids(0) leaked hidden info!"
    );

    // Omniscient view MUST see the difference
    let base_omni = base.omniscient_view(0);
    let mut_omni = mutated.omniscient_view(0);
    assert_ne!(base_omni.opp_hand, mut_omni.opp_hand);
    assert_ne!(base_omni.opp_deck, mut_omni.opp_deck);

    let mut base_omni_vec = [0.0f32; OMNISCIENT_DIM];
    let mut mut_omni_vec = [0.0f32; OMNISCIENT_DIM];
    base.encode_omniscient(0, &mut base_omni_vec);
    mutated.encode_omniscient(0, &mut mut_omni_vec);
    assert_ne!(base_omni_vec.as_slice(), mut_omni_vec.as_slice());
}

#[test]
fn test_player_knowledge_prize_tracker_and_deck_bottom() {
    let d0 = sample_fire_deck();
    let d1 = sample_water_grass_deck();
    let mut game = GameState::new(d0, d1, 777);
    advance_to_player_turn(&mut game, 888);

    // Before searching deck, prize pool is unknown
    let v0 = game.observe_view(0);
    assert!(!v0.my_has_searched_deck);
    assert!(v0.my_known_prize_pool.is_empty());

    // Simulate player 0 legally searching their deck
    game.record_deck_searched(0);
    let v1 = game.observe_view(0);
    assert!(v1.my_has_searched_deck);
    assert_eq!(v1.my_known_prize_pool.len(), 6);

    // Verify known_prize_pool matches sorted ground-truth prizes
    let mut expected: Vec<u16> = game.players[0]
        .prizes
        .iter()
        .filter_map(|p| p.card.map(|c| game.cards[c as usize].def_id))
        .collect();
    expected.sort_unstable();
    assert_eq!(v1.my_known_prize_pool, expected);

    // Bottom-deck 2 cards and verify tracker records them
    let c1 = game.players[0].deck.pop().unwrap();
    let c2 = game.players[0].deck.pop().unwrap();
    game.push_to_deck_bottom(0, &[c1, c2]);
    let v2 = game.observe_view(0);
    assert_eq!(v2.my_known_deck_bottom.len(), 2);
    assert_eq!(
        v2.my_known_deck_bottom,
        vec![game.cards[c1 as usize].def_id, game.cards[c2 as usize].def_id]
    );

    // Shuffling clears known deck top/bottom, but preserves locked prize pool
    game.shuffle_player_deck(0);
    let v3 = game.observe_view(0);
    assert!(v3.my_known_deck_bottom.is_empty());
    assert!(v3.my_known_deck_top.is_empty());
    assert_eq!(v3.my_known_prize_pool, expected);
}

#[test]
fn test_determinize_120_card_conservation_and_observer_invariance() {
    let d0 = sample_fire_deck();
    let d1 = sample_water_grass_deck();

    let prior: [(u16, f32); 3] = [
        (CARD_WATER_ENERGY, 0.5),
        (CARD_AQUAFIN, 0.3),
        (CARD_EMBERLING, 0.2),
    ];

    for seed in 0..50u64 {
        let mut game = GameState::new(d0, d1, 10_000 + seed);
        let mut rng = Rng::from_seed(50_000 + seed);

        // Step a random number of actions into the game
        let steps = 5 + rng.gen_range(30);
        for _ in 0..steps {
            if game.is_over() {
                break;
            }
            let mask = game.legal_mask();
            let legal: Vec<usize> = mask
                .iter()
                .enumerate()
                .filter_map(|(i, &ok)| if ok { Some(i) } else { None })
                .collect();
            let pick = legal[rng.gen_range(legal.len())];
            game.step_index(pick).unwrap();
        }
        assert!(check_invariants(&game).is_ok());

        for viewer in 0..2u8 {
            let orig_view = game.observe_view(viewer);

            // 1. Determinize without prior (exact deck conservation)
            let det1 = game.determinize(viewer, None, 900_000 + seed * 10 + viewer as u64);
            check_invariants(&det1).unwrap_or_else(|e| {
                panic!("determinize(None) invariant failed on seed {seed} viewer {viewer}: {e}")
            });
            assert_eq!(
                det1.observe_view(viewer),
                orig_view,
                "determinize(None) altered viewer {viewer}'s legal ObserverView!"
            );

            // 2. Determinize with opponent prior
            let det2 = game.determinize(viewer, Some(&prior), 950_000 + seed * 10 + viewer as u64);
            check_invariants(&det2).unwrap_or_else(|e| {
                panic!("determinize(Some(prior)) invariant failed on seed {seed} viewer {viewer}: {e}")
            });
            assert_eq!(
                det2.observe_view(viewer),
                orig_view,
                "determinize(Some(prior)) altered viewer {viewer}'s legal ObserverView!"
            );
        }
    }
}

#[test]
fn test_probe_actions_and_metadata_export() {
    let d0 = sample_fire_deck();
    let d1 = sample_water_grass_deck();
    let mut game = GameState::new(d0, d1, 42);
    advance_to_player_turn(&mut game, 43);

    let before = game.clone();
    let probes = game.probe_actions(1234);
    // Probing must never mutate original state
    assert_eq!(game, before);

    let legal_count = game.legal_mask().iter().filter(|&&b| b).count();
    assert_eq!(probes.len(), legal_count);

    // EndOrDone must be present and must end the turn during PlayerTurn
    let end_probe = probes
        .iter()
        .find(|p| p.action_idx == Action::EndOrDone.encode())
        .expect("EndOrDone should be legal in PlayerTurn");
    assert!(end_probe.turn_ended);

    // Metadata export aligns with card DB
    let cards = all_card_metadata();
    let attacks = all_attack_metadata();
    assert!(cards.len() >= 15);
    assert!(!attacks.is_empty());
    assert_eq!(cards[CARD_EMBERLING as usize].name, "Emberling");
    let _ = N_ACTIONS;
}
