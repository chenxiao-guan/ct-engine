use std::hint::black_box;
use std::time::Instant;

use ct_core::cards::{sample_fire_deck, sample_water_grass_deck};
use ct_core::rng::Rng;
use ct_core::state::GameState;

fn main() {
    let d0 = sample_fire_deck();
    let d1 = sample_water_grass_deck();

    println!("sizeof(GameState) = {} bytes", std::mem::size_of::<GameState>());

    // 1. Clone benchmark (1,000,000 clones)
    let sample_game = GameState::new(d0, d1, 42);
    let clone_iters: u64 = 1_000_000;
    let t_clone = Instant::now();
    for _ in 0..clone_iters {
        let c = black_box(sample_game.clone());
        black_box(c);
    }
    let clone_ns = t_clone.elapsed().as_nanos() as f64 / clone_iters as f64;
    println!("clone(): {:.1} ns ({:.4} µs) [gate: < 1.0 µs]", clone_ns, clone_ns / 1000.0);

    // 2. Full-game single-core throughput benchmark (10,000 games)
    let n_games: usize = 10_000;
    let mut total_steps: u64 = 0;
    let t_games = Instant::now();
    let mut fastest_game_ns = u64::MAX;
    let mut fastest_game_steps = 0u64;
    let mut fastest_game_seed = 0u64;

    for i in 0..n_games {
        let seed = 10_000 + i as u64;
        let t_game = Instant::now();
        let mut game = GameState::new(d0, d1, seed);
        let mut rng = Rng::from_seed(seed ^ 0xDEAD_BEEF);
        let mut legal = [0usize; ct_core::N_ACTIONS];
        let mut game_steps = 0u64;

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
            game_steps += 1;
        }
        black_box(game.winner);
        let game_ns = t_game.elapsed().as_nanos() as u64;
        if game_ns < fastest_game_ns {
            fastest_game_ns = game_ns;
            fastest_game_steps = game_steps;
            fastest_game_seed = seed;
        }
    }

    let secs = t_games.elapsed().as_secs_f64();
    let gps = n_games as f64 / secs;
    let sps = total_steps as f64 / secs;
    let us_per_game = (secs * 1_000_000.0) / n_games as f64;

    println!(
        "full games (1 core): {} games ({} steps) in {:.3}s -> {:.0} games/s ({:.1} µs/game), {:.0} steps/s [gate: >= 5,000 games/s]",
        n_games, total_steps, secs, gps, us_per_game, sps
    );
    println!(
        "fastest full game (1 core): {:.1} µs ({:.0} ns, seed {}, {} steps)",
        fastest_game_ns as f64 / 1_000.0,
        fastest_game_ns,
        fastest_game_seed,
        fastest_game_steps
    );
}
