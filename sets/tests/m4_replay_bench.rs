//! M4 gates: deterministic replay/rule hash, CT-Bench scoring, rotation flags,
//! meta coverage, and LimitlessTCG deck-library legality.

use ct_core::action::Action;
use ct_core::rng::Rng;
use ct_core::state::GameState;
use ct_sets::bench::{BenchCase, Objective, load_cases};
use ct_sets::legality::{FormatProfile, rotated_count, validate_deck};
use ct_sets::meta::{META_DECKS, unimplemented_queue};
use ct_sets::replay::{Replay, Scenario, state_digest};
use ct_sets::{init_standard, rule_hash, rule_hash_hex};

fn random_game(seed: u64) -> (GameState, Vec<Action>) {
    let decks = META_DECKS;
    let mut state = GameState::new(decks[0].2, decks[1].2, seed);
    let mut rng = Rng::from_seed(seed ^ 0xA11CE);
    let mut actions = Vec::new();
    let mut guard = 0;
    while !state.is_over() && guard < 5_000 {
        let mask = state.legal_mask();
        let legal: Vec<usize> = mask
            .iter()
            .enumerate()
            .filter_map(|(i, &ok)| if ok { Some(i) } else { None })
            .collect();
        assert!(!legal.is_empty(), "non-terminal state must have legal actions");
        let pick = legal[rng.gen_range(legal.len())];
        let action = Action::decode(pick).unwrap();
        state.step(action).unwrap();
        actions.push(action);
        guard += 1;
    }
    (state, actions)
}

#[test]
fn rule_hash_is_stable_and_hex_parseable() {
    init_standard();
    let a = rule_hash();
    let b = rule_hash();
    assert_eq!(a, b, "rule hash must be deterministic");
    let h = rule_hash_hex();
    assert_eq!(h.len(), 16);
    assert_eq!(ct_sets::version::parse_rule_hash(&h), Some(a));
}

#[test]
fn replay_roundtrip_and_tamper_detection() {
    init_standard();
    let (_final_state, actions) = random_game(42);
    let mut state = GameState::new(META_DECKS[0].2, META_DECKS[1].2, 42);
    let mut replay = Replay::start(META_DECKS[0].2, META_DECKS[1].2, 42);
    for &action in &actions {
        let before = state.clone();
        state.step(action).unwrap();
        replay.record(&before, &state, action);
    }
    let verified = replay.verify().expect("clean replay must verify");
    assert_eq!(verified.steps, actions.len());
    assert_eq!(verified.final_state.turn, state.turn);

    // JSON roundtrip
    let json = replay.to_json().unwrap();
    let restored = Replay::from_json(&json).unwrap();
    assert_eq!(restored.steps.len(), replay.steps.len());
    assert!(restored.verify().is_ok());

    // Tamper with a state digest
    let mut bad = replay.clone();
    let mid = bad.steps.len() / 2;
    bad.steps[mid].state_digest = "0000000000000000".to_string();
    assert!(bad.verify().is_err());

    // Tamper with the rule hash
    let mut bad = replay.clone();
    bad.rule_hash = "1111111111111111".to_string();
    assert!(bad.verify().is_err());

    // Tamper with an action to an illegal one
    let mut bad = replay.clone();
    if !bad.steps.is_empty() {
        bad.steps[0].action = 0;
        // Either illegal or divergent; both must be rejected.
        assert!(bad.verify().is_err());
    }
}

#[test]
fn scenario_snapshot_roundtrip_and_hash_lock() {
    init_standard();
    let (state, _) = random_game(7);
    let scenario = Scenario::from_state(state.clone(), "test", "snapshot");
    scenario.check_hash().unwrap();
    let json = scenario.to_json().unwrap();
    let restored = Scenario::from_json(&json).unwrap();
    assert_eq!(state_digest(&restored.state), state_digest(&state));
    let mut bad = restored;
    bad.rule_hash = "0000000000000000".to_string();
    assert!(bad.check_hash().is_err());
}

#[test]
fn ctbench_cases_are_golden_and_replayable() {
    init_standard();
    let case_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../bench/cases");
    let cases = load_cases(&case_dir).expect("load cases");
    assert!(cases.len() >= 3);
    for case in cases {
        let score = case
            .evaluate(&case.reference_actions)
            .unwrap_or_else(|e| panic!("{}: {e}", case.id));
        if let Some(expected) = case.reference_score {
            assert_eq!(score.score, expected, "{} golden score drift", case.id);
        }
        let replay = case
            .to_verified_replay(&case.reference_actions)
            .unwrap_or_else(|e| panic!("{}: {e}", case.id));
        assert_eq!(replay.steps.len(), case.reference_actions.len());

        // A deliberately illegal action must be rejected, never silently ignored.
        let mut bad_case: BenchCase = case.clone();
        bad_case.reference_actions = vec![9999];
        assert!(bad_case.evaluate(&bad_case.reference_actions).is_err());
    }
}

#[test]
fn meta_decks_are_legal_and_coverage_gate_passes() {
    init_standard();
    assert_eq!(META_DECKS.len(), 20);
    for (name, _, deck) in META_DECKS.iter() {
        assert_eq!(deck.len(), 60);
        validate_deck(deck, FormatProfile::Current)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(rotated_count(deck), 0, "{name} should be in the current pool");
    }
    let cov = ct_sets::assert_meta_coverage().expect("M4 coverage gate");
    assert!(cov.ratio() >= 0.95, "coverage {:.2}%", cov.ratio() * 100.0);
    // The queue must be sorted by usage and contain only unimplemented cards.
    let queue = unimplemented_queue();
    for win in queue.windows(2) {
        assert!(win[0].usage >= win[1].usage);
    }
    for c in &queue {
        assert!(!ct_sets::meta::card_is_implemented(c.id));
    }
}

#[test]
fn objective_scoring_is_transparent() {
    init_standard();
    let case_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../bench/cases");
    let cases = load_cases(&case_dir).unwrap();
    let case = cases
        .iter()
        .find(|c| c.objective == Objective::PrizeDifferential)
        .expect("prize-differential case");
    let score = case.evaluate(&case.reference_actions).unwrap();
    let hero = case.hero_seat;
    assert_eq!(
        score.score,
        (score.hero_prizes_taken as i64 - score.opp_prizes_taken as i64) * 1000
            + if score.winner == Some(hero) { 500 } else if score.winner == Some(1 - hero) { -500 } else { 0 }
            + if score.sudden_death { 10 } else { 0 }
    );
}
