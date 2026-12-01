//! `CT-Bench` command line: endgame snapshots, golden replays and scoring.
//!
//! Usage:
//!   cargo run --release --example ctbench -- meta
//!   cargo run --release --example ctbench -- gen-cases bench/cases
//!   cargo run --release --example ctbench -- run bench/cases
//!   cargo run --release --example ctbench -- score bench/cases/dragapult-midgame.json
//!   cargo run --release --example ctbench -- verify /tmp/replay.json

use std::path::PathBuf;

use ct_core::action::Action;
use ct_core::rng::Rng;
use ct_core::state::GameState;
use ct_sets::bench::{BenchCase, Objective, load_cases};
use ct_sets::meta::{META_DECKS, meta_coverage};
use ct_sets::replay::{Replay, Scenario};
use ct_sets::{init_standard, meta_report_json};

fn random_legal(state: &GameState, rng: &mut Rng) -> Action {
    let mask = state.legal_mask();
    let mut legal = [0usize; ct_core::N_ACTIONS];
    let mut n = 0usize;
    for (i, &ok) in mask.iter().enumerate() {
        if ok {
            legal[n] = i;
            n += 1;
        }
    }
    Action::decode(legal[rng.gen_range(n)]).expect("legal action decodes")
}

fn advance(state: &mut GameState, rng: &mut Rng, max_steps: usize, min_turn: u16) {
    let mut steps = 0;
    while !state.is_over() && steps < max_steps {
        if state.turn >= min_turn && state.acting_player().is_some() {
            // Stop at a clean player-turn decision point after the opening.
            if state.players[0].hand.len() + state.players[1].hand.len() > 6 {
                break;
            }
        }
        let a = random_legal(state, rng);
        if state.step(a).is_err() {
            break;
        }
        steps += 1;
    }
}

fn make_case(
    id: &str,
    name: &str,
    description: &str,
    deck0: [u16; 60],
    deck1: [u16; 60],
    seed: u64,
    objective: Objective,
) -> BenchCase {
    let mut state = GameState::new(deck0, deck1, seed);
    let mut rng = Rng::from_seed(seed ^ 0xC7BE_4C4E);
    advance(&mut state, &mut rng, 180, 2);
    let scenario = Scenario::from_state(
        state.clone(),
        name,
        description,
    );
    let mut case = BenchCase::new(id, name, description, 0, objective, scenario, 96);
    let mut actions = Vec::new();
    let mut probe = state;
    let mut plan_rng = Rng::from_seed(seed ^ 0xBEEF_CAFE);
    for _ in 0..32 {
        if probe.is_over() {
            break;
        }
        let a = random_legal(&probe, &mut plan_rng);
        if probe.step(a).is_err() {
            break;
        }
        actions.push(a.encode() as u16);
    }
    case.reference_actions = actions;
    case.reference_score = case.evaluate(&case.reference_actions).ok().map(|s| s.score);
    // Also prove the case produces a verifiable deterministic replay.
    case.to_verified_replay(&case.reference_actions)
        .expect("generated case must produce a valid replay");
    case
}

fn gen_cases(dir: &str) {
    init_standard();
    let d0 = META_DECKS[0].2; // Dragapult
    let d1 = META_DECKS[1].2; // N's Zoroark
    let d2 = META_DECKS[3].2; // Basic Box
    let cases = [
        make_case(
            "dragapult-midgame",
            "Dragapult vs N's Zoroark (midgame)",
            "Turn-2+ decision point from the current LimitlessTCG #1 archetype.",
            d0,
            d1,
            42,
            Objective::PrizeDifferential,
        ),
        make_case(
            "dragapult-lethal-line",
            "Dragapult vs Basic Box (attack line)",
            "Midgame snapshot with an active attacker and a 32-action golden line.",
            d0,
            d2,
            2026,
            Objective::MaxDamage,
        ),
        make_case(
            "basicbox-wincheck",
            "Basic Box vs Dragapult (win check)",
            "Snapshot for evaluating a fresh external agent with a 96-step budget.",
            d2,
            d0,
            7,
            Objective::Win,
        ),
    ];
    std::fs::create_dir_all(dir).expect("create case dir");
    for case in &cases {
        let path = PathBuf::from(dir).join(format!("{}.json", case.id));
        std::fs::write(&path, case.to_json().unwrap()).unwrap();
        println!(
            "wrote {} (digest {}, reference score {:?})",
            path.display(),
            case.digest(),
            case.reference_score
        );
    }
}

fn run_suite(dir: &str) -> i32 {
    init_standard();
    let cases = match load_cases(std::path::Path::new(dir)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut failures = 0;
    for case in &cases {
        match case.evaluate(&case.reference_actions) {
            Ok(score) => {
                let replay_ok = case.to_verified_replay(&case.reference_actions).is_ok();
                let golden_ok = case.reference_score.map(|s| s == score.score).unwrap_or(true);
                let ok = replay_ok && golden_ok;
                if !ok {
                    failures += 1;
                }
                println!(
                    "{} {:20} score={:<7} steps={:<3} turns={:<3} replay={} golden={}",
                    if ok { "PASS" } else { "FAIL" },
                    case.id,
                    score.score,
                    score.steps,
                    score.turns,
                    replay_ok,
                    golden_ok
                );
            }
            Err(e) => {
                failures += 1;
                println!("FAIL {:20} {e}", case.id);
            }
        }
    }
    println!(
        "\n{} cases, {} failures",
        cases.len(),
        failures
    );
    if failures > 0 { 1 } else { 0 }
}

fn main() {
    init_standard();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("meta") => {
            if args.iter().any(|a| a == "--json") {
                println!("{}", meta_report_json());
            } else {
                let cov = meta_coverage();
                println!("meta coverage: {:.2}%", cov.ratio() * 100.0);
                for a in &cov.archetypes {
                    println!("  {:>5.2}%  {}", a.ratio() * 100.0, a.name);
                }
            }
            0
        }
        Some("gen-cases") => {
            gen_cases(args.get(1).map(String::as_str).unwrap_or("bench/cases"));
            0
        }
        Some("run") => run_suite(args.get(1).map(String::as_str).unwrap_or("bench/cases")),
        Some("score") => {
            let Some(path) = args.get(1) else {
                eprintln!("usage: ctbench score <case.json> [action,action,...]");
                return;
            };
            let text = std::fs::read_to_string(path).expect("read case");
            let case = BenchCase::from_json(&text).expect("parse case");
            let actions = match args.get(2) {
                Some(csv) => csv
                    .split(',')
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.trim().parse::<u16>().expect("action index"))
                    .collect::<Vec<_>>(),
                None => case.reference_actions.clone(),
            };
            match case.evaluate(&actions) {
                Ok(score) => {
                    println!("{}", serde_json::to_string_pretty(&score).unwrap());
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        Some("verify") => {
            let Some(path) = args.get(1) else {
                eprintln!("usage: ctbench verify <replay.json>");
                return;
            };
            let text = std::fs::read_to_string(path).expect("read replay");
            let replay = Replay::from_json(&text).expect("parse replay");
            match replay.verify() {
                Ok(v) => {
                    println!(
                        "OK: {} steps, turn {}, result {:?}",
                        v.steps, v.result.turns, v.result
                    );
                    0
                }
                Err(e) => {
                    eprintln!("FAIL: {e}");
                    1
                }
            }
        }
        _ => {
            eprintln!(
                "usage: ctbench <meta|gen-cases|run|score|verify> [args]\n\
                 CT-Bench: model-independent Standard endgame benchmark & replay verifier."
            );
            2
        }
    };
    std::process::exit(code);
}
