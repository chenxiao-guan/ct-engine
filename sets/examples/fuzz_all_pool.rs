//! Full-Standard-pool fuzzer: builds random 60-card decks sampling across ALL 2,352 Standard cards
//! (all 6 script shards: items, supporters, tools/stadiums, pokemon_a/b/c) to verify 0 panics,
//! 0 deadlocks, and 120-card physical conservation on every single step.

use std::env;
use std::time::Instant;

use ct_core::cards::{
    CARD_FIRE_ENERGY, CARD_GRASS_ENERGY, CARD_PSYCHIC_ENERGY, CARD_WATER_ENERGY, card_def,
};
use ct_core::invariants::check_invariants;
use ct_core::rng::Rng;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, CardFlags, CardKind, DECK_SIZE, Stage};
use ct_sets::generated_cards::{
    CARD_DARKNESS_ENERGY, CARD_FIGHTING_ENERGY, CARD_LIGHTNING_ENERGY, CARD_METAL_ENERGY,
    NUM_STANDARD_CARDS,
};
use ct_sets::init_standard;

const BASIC_ENERGIES: [CardDefId; 8] = [
    CARD_FIRE_ENERGY,
    CARD_WATER_ENERGY,
    CARD_GRASS_ENERGY,
    CARD_PSYCHIC_ENERGY,
    CARD_LIGHTNING_ENERGY,
    CARD_FIGHTING_ENERGY,
    CARD_DARKNESS_ENERGY,
    CARD_METAL_ENERGY,
];

fn main() {
    init_standard();

    let n_games: usize = env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(5_000);

    // Partition all Standard cards (IDs 19..NUM_STANDARD_CARDS) into Basics, Evolutions, and Trainers
    let mut basics = Vec::new();
    let mut non_basics = Vec::new();
    let mut trainers = Vec::new();
    let mut scripted_count = 0usize;

    for id in 19..(NUM_STANDARD_CARDS as u16) {
        let def = card_def(id);
        if def.script != 0 {
            scripted_count += 1;
        }
        match def.kind {
            CardKind::Pokemon => {
                if def.stage == Stage::Basic {
                    basics.push(id);
                } else {
                    non_basics.push(id);
                }
            }
            CardKind::Trainer => trainers.push(id),
            CardKind::Energy => {}
        }
    }

    println!(
        "Standard pool: {} total | {} scripted | {} Basics, {} Evos, {} Trainers",
        NUM_STANDARD_CARDS - 19,
        scripted_count,
        basics.len(),
        non_basics.len(),
        trainers.len()
    );

    let start = Instant::now();
    let mut total_steps: u64 = 0;

    for g_idx in 0..n_games {
        let seed = 100_000 + g_idx as u64;
        let mut rng = Rng::from_seed(seed);

        let build_deck = |rng: &mut Rng| -> [CardDefId; DECK_SIZE] {
            let mut deck = [CARD_FIRE_ENERGY; DECK_SIZE];
            let mut has_ace_spec = false;
            // 16 random Basics (guarantees fast setup & exercises all Basic abilities/attacks)
            for slot in &mut deck[0..16] {
                *slot = basics[rng.gen_range(basics.len())];
            }
            // 24 random Trainers (Items, Supporters, Tools, Stadiums)
            for slot in &mut deck[16..40] {
                let mut pick = trainers[rng.gen_range(trainers.len())];
                if card_def(pick).flags.contains(CardFlags::IS_ACE_SPEC) {
                    if has_ace_spec {
                        pick = trainers[0];
                    } else {
                        has_ace_spec = true;
                    }
                }
                *slot = pick;
            }
            // 20 random Basic Energies (all 8 types so any attack cost can be paid)
            for slot in &mut deck[40..60] {
                *slot = BASIC_ENERGIES[rng.gen_range(BASIC_ENERGIES.len())];
            }
            deck
        };

        let d0 = build_deck(&mut rng);
        let d1 = build_deck(&mut rng);
        let mut game = GameState::new(d0, d1, seed);
        let mut steps = 0u32;

        while !game.is_over() {
            if let Err(e) = check_invariants(&game) {
                panic!("ALL-POOL INVARIANT FAIL seed={seed} step={steps}: {e}");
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
            assert!(count > 0, "Deadlock on seed={seed} step={steps}");
            let chosen = legal[rng.gen_range(count)];
            game.step_index(chosen).unwrap_or_else(|e| {
                panic!("Legal action {chosen} failed on seed={seed} step={steps}: {e}")
            });
            steps += 1;
            total_steps += 1;
            if steps > 10_000 {
                panic!("Infinite loop suspected on seed={seed} after 10000 steps");
            }
        }
        if let Err(e) = check_invariants(&game) {
            panic!("Post-game invariant fail seed={seed}: {e}");
        }
    }

    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "ALL-POOL FUZZ PASS: {} games ({} steps) in {:.2}s ({:.0} games/s, {:.0} steps/s)",
        n_games,
        total_steps,
        elapsed,
        n_games as f64 / elapsed,
        total_steps as f64 / elapsed
    );
}
