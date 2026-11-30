use std::hint::black_box;
use std::time::Instant;

use ct_core::rng::Rng;
use ct_core::state::GameState;
use ct_sets::{all_meta_decks, init_standard};

fn main() {
    init_standard();
    let decks = all_meta_decks().expect("failed to parse meta decks");

    println!("sizeof(GameState) = {} bytes", std::mem::size_of::<GameState>());

    // 1. Clone benchmark (1,000,000 clones)
    let sample_game = GameState::new(decks[0].1, decks[1].1, 42);
    let clone_iters: u64 = 1_000_000;
    let t_clone = Instant::now();
    for _ in 0..clone_iters {
        let c = black_box(sample_game.clone());
        black_box(c);
    }
    let clone_ns = t_clone.elapsed().as_nanos() as f64 / clone_iters as f64;
    println!(
        "clone(): {:.1} ns ({:.4} µs) [gate: < 1.0 µs]",
        clone_ns,
        clone_ns / 1000.0
    );

    // 2. Full-game single-core throughput benchmark across all 4x4 meta matchups (10,000 games)
    let n_games: usize = 10_000;
    let mut total_steps: u64 = 0;
    let t_games = Instant::now();

    for i in 0..n_games {
        let seed = 10_000 + i as u64;
        let idx0 = i % decks.len();
        let idx1 = (i / decks.len()) % decks.len();
        let mut game = GameState::new(decks[idx0].1, decks[idx1].1, seed);
        let mut rng = Rng::from_seed(seed ^ 0xDEAD_BEEF);
        let mut legal = [0usize; ct_core::N_ACTIONS];

        while !game.is_over() {
            let mask = game.legal_mask();
            let mut count = 0usize;
            for (idx, &ok) in mask.iter().enumerate() {
                if ok {
                    legal[count] = idx;
                    count += 1;
                }
            }
            let pick = legal[rng.gen_range(count)];
            let _ = game.step_index(pick);
            total_steps += 1;
        }
        black_box(game.winner);
    }

    let secs = t_games.elapsed().as_secs_f64();
    let gps = n_games as f64 / secs;
    let sps = total_steps as f64 / secs;
    let us_per_game = (secs * 1_000_000.0) / n_games as f64;

    println!(
        "meta full games (1 core): {} games ({} steps) in {:.3}s -> {:.0} games/s ({:.1} µs/game), {:.0} steps/s [M2 gate: >= 3,000 games/s]",
        n_games, total_steps, secs, gps, us_per_game, sps
    );
}
