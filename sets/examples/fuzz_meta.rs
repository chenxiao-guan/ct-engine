use std::env;
use std::time::Instant;

use ct_core::invariants::{check_invariants, check_mask_totality};
use ct_core::rng::Rng;
use ct_core::state::{GameOutcome, GameState};
use ct_sets::{all_meta_decks, init_standard};

fn main() {
    init_standard();
    let decks = all_meta_decks().expect("failed to parse meta decks");

    let n_games: usize = env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(100_000);
    let first_seed: u64 = env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);

    let start = Instant::now();
    let mut total_steps: u64 = 0;
    let mut p0_wins: u64 = 0;
    let mut p1_wins: u64 = 0;
    let mut ties: u64 = 0;

    for i in 0..n_games {
        let seed = first_seed + i as u64;
        let idx0 = i % decks.len();
        let idx1 = (i / decks.len()) % decks.len();
        let mut game = GameState::new(decks[idx0].1, decks[idx1].1, seed);
        let mut act_rng = Rng::from_seed(seed ^ 0xA5A5_5A5A_1234_5678);
        let check_totality = i < 64; // Full 801-action bidirectional check on first 64 games

        let mut steps = 0u32;
        while !game.is_over() {
            if let Err(e) = check_invariants(&game) {
                panic!(
                    "Invariant failed on seed={seed} ({} vs {}) step={steps}: {e}",
                    decks[idx0].0, decks[idx1].0
                );
            }
            if check_totality {
                if let Err(e) = check_mask_totality(&game) {
                    panic!(
                        "Mask totality failed on seed={seed} ({} vs {}) step={steps}: {e}",
                        decks[idx0].0, decks[idx1].0
                    );
                }
            }

            let mask = game.legal_mask();
            let mut legal = [0usize; ct_core::N_ACTIONS];
            let mut count = 0usize;
            for (idx, &ok) in mask.iter().enumerate() {
                if ok {
                    legal[count] = idx;
                    count += 1;
                }
            }
            assert!(
                count > 0,
                "Deadlock on seed={seed} ({} vs {}) step={steps}",
                decks[idx0].0,
                decks[idx1].0
            );
            let chosen = legal[act_rng.gen_range(count)];
            game.step_index(chosen).unwrap_or_else(|e| {
                panic!(
                    "Legal action {chosen} failed on seed={seed} ({} vs {}) step={steps}: {e}",
                    decks[idx0].0, decks[idx1].0
                )
            });

            steps += 1;
            total_steps += 1;
            if steps > 10_000 {
                panic!(
                    "Infinite loop suspected on seed={seed} ({} vs {}) after 10000 steps",
                    decks[idx0].0, decks[idx1].0
                );
            }
        }

        if let Err(e) = check_invariants(&game) {
            panic!("Post-game invariant failed on seed={seed}: {e}");
        }
        match game.winner {
            Some(GameOutcome::Winner(0)) => p0_wins += 1,
            Some(GameOutcome::Winner(1)) => p1_wins += 1,
            _ => ties += 1,
        }
    }

    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "META FUZZ PASS: {} games ({} steps) in {:.2}s ({:.0} games/s, {:.0} steps/s) | P0={} P1={} Tie/SD={}",
        n_games,
        total_steps,
        elapsed,
        n_games as f64 / elapsed,
        total_steps as f64 / elapsed,
        p0_wins,
        p1_wins,
        ties
    );
}
