//! Full-Standard-pool fuzzer (G+H+I+J): builds legal 60-card decks with real
//! Basic -> Stage 1 -> Stage 2 evolution lines, Rare Candy, Fossil Dolls,
//! all 22 Special Energies, and all Trainers across the entire 3,210-card pool.
//! Verifies 0 panics, 0 deadlocks, 120-card physical conservation on every step,
//! and full bidirectional `legal_mask` totality on sampled games.

use std::collections::{HashMap, HashSet};
use std::env;
use std::time::Instant;

use ct_core::action::Action;
use ct_core::cards::{
    CARD_FIRE_ENERGY, CARD_GRASS_ENERGY, CARD_PSYCHIC_ENERGY, CARD_WATER_ENERGY, card_def,
};
use ct_core::invariants::{check_invariants, check_mask_totality};
use ct_core::rng::Rng;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, CardFlags, CardKind, DECK_SIZE, EnergyType, Stage};
use ct_sets::generated_cards::{
    CARD_DARKNESS_ENERGY, CARD_FAIRY_ENERGY, CARD_FIGHTING_ENERGY, CARD_LIGHTNING_ENERGY,
    CARD_METAL_ENERGY, CARD_RARE_CANDY, NUM_STANDARD_CARDS,
};
use ct_sets::init_standard;

const BASIC_ENERGIES: [CardDefId; 9] = [
    CARD_GRASS_ENERGY,
    CARD_FIRE_ENERGY,
    CARD_WATER_ENERGY,
    CARD_LIGHTNING_ENERGY,
    CARD_PSYCHIC_ENERGY,
    CARD_FIGHTING_ENERGY,
    CARD_DARKNESS_ENERGY,
    CARD_METAL_ENERGY,
    CARD_FAIRY_ENERGY,
];

fn basic_energy_for_type(t: EnergyType) -> CardDefId {
    match t {
        EnergyType::Grass => CARD_GRASS_ENERGY,
        EnergyType::Fire => CARD_FIRE_ENERGY,
        EnergyType::Water => CARD_WATER_ENERGY,
        EnergyType::Lightning => CARD_LIGHTNING_ENERGY,
        EnergyType::Psychic => CARD_PSYCHIC_ENERGY,
        EnergyType::Fighting => CARD_FIGHTING_ENERGY,
        EnergyType::Darkness => CARD_DARKNESS_ENERGY,
        EnergyType::Metal => CARD_METAL_ENERGY,
        EnergyType::Fairy => CARD_FAIRY_ENERGY,
        EnergyType::Dragon | EnergyType::Colorless => CARD_FIRE_ENERGY,
    }
}

pub struct EvoLine {
    pub basic: CardDefId,
    pub stage1: CardDefId,
    pub stage2: Option<CardDefId>,
}

/// The full Standard pool (G+H+I+J), partitioned by card role, plus every
/// legal Basic -> Stage 1 -> Stage 2 evolution line.
///
/// Reused by `examples/card_activation.rs` (via `#[path]` module inclusion) so
/// the activation run plays the exact same deck shapes as the fuzzer.
pub struct Pool {
    pub basics: Vec<CardDefId>,
    pub stage1s: Vec<CardDefId>,
    pub stage2s: Vec<CardDefId>,
    pub trainers: Vec<CardDefId>,
    pub special_energies: Vec<CardDefId>,
    pub scripted_count: usize,
    pub lines_2: Vec<EvoLine>,
    pub lines_3: Vec<EvoLine>,
}

impl Pool {
    /// Scan the registered Standard card database. Requires `init_standard()`.
    pub fn build() -> Self {
        let mut basics = Vec::new();
        let mut stage1s = Vec::new();
        let mut stage2s = Vec::new();
        let mut trainers = Vec::new();
        let mut special_energies = Vec::new();
        let mut scripted_count = 0usize;

        let mut basics_by_name: HashMap<u16, Vec<CardDefId>> = HashMap::new();
        let mut stage1_by_name: HashMap<u16, Vec<CardDefId>> = HashMap::new();

        for id in 19..(NUM_STANDARD_CARDS as u16) {
            let def = card_def(id);
            if def.script != 0 {
                scripted_count += 1;
            }
            match def.kind {
                CardKind::Pokemon => match def.stage {
                    Stage::Basic => {
                        basics.push(id);
                        basics_by_name.entry(def.name_id).or_default().push(id);
                    }
                    Stage::Stage1 => {
                        stage1s.push(id);
                        stage1_by_name.entry(def.name_id).or_default().push(id);
                    }
                    Stage::Stage2 => {
                        stage2s.push(id);
                    }
                },
                CardKind::Trainer => {
                    trainers.push(id);
                    if def.flags.contains(CardFlags::IS_FOSSIL_DOLL) {
                        basics_by_name.entry(def.name_id).or_default().push(id);
                    }
                }
                CardKind::Energy => {
                    if !def.flags.contains(CardFlags::IS_BASIC_ENERGY) {
                        special_energies.push(id);
                    }
                }
            }
        }

        // Build all legal 2-stage and 3-stage evolution lines
        let mut lines_2: Vec<EvoLine> = Vec::new();
        let mut lines_3: Vec<EvoLine> = Vec::new();
        for &s1 in &stage1s {
            let s1_def = card_def(s1);
            if let Some(from_name) = s1_def.evolves_from {
                if let Some(bs) = basics_by_name.get(&from_name) {
                    for &b in bs {
                        lines_2.push(EvoLine {
                            basic: b,
                            stage1: s1,
                            stage2: None,
                        });
                    }
                }
            }
        }
        for &s2 in &stage2s {
            let s2_def = card_def(s2);
            if let Some(from_s1) = s2_def.evolves_from {
                if let Some(s1_list) = stage1_by_name.get(&from_s1) {
                    for &s1 in s1_list {
                        if let Some(from_b) = card_def(s1).evolves_from {
                            if let Some(b_list) = basics_by_name.get(&from_b) {
                                for &b in b_list {
                                    lines_3.push(EvoLine {
                                        basic: b,
                                        stage1: s1,
                                        stage2: Some(s2),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        Self {
            basics,
            stage1s,
            stage2s,
            trainers,
            special_energies,
            scripted_count,
            lines_2,
            lines_3,
        }
    }

    /// Build a random legal 60-card deck from the pool.
    pub fn build_deck(&self, rng: &mut Rng) -> [CardDefId; DECK_SIZE] {
        let basics = &self.basics;
        let trainers = &self.trainers;
        let special_energies = &self.special_energies;
        let lines_2 = &self.lines_2;
        let lines_3 = &self.lines_3;

        let mut deck = Vec::with_capacity(DECK_SIZE);
        let mut name_counts: HashMap<u16, u8> = HashMap::new();
        let mut has_ace_spec = false;
        let mut deck_energy_types: Vec<CardDefId> = Vec::new();

        let mut try_push = |id: CardDefId, deck: &mut Vec<CardDefId>| -> bool {
            let def = card_def(id);
            if def.flags.contains(CardFlags::IS_ACE_SPEC) && has_ace_spec {
                return false;
            }
            if !def.flags.contains(CardFlags::IS_BASIC_ENERGY) {
                let c = name_counts.entry(def.name_id).or_insert(0);
                if *c >= 4 {
                    return false;
                }
                *c += 1;
            }
            if def.flags.contains(CardFlags::IS_ACE_SPEC) {
                has_ace_spec = true;
            }
            if def.kind == CardKind::Pokemon {
                deck_energy_types.push(basic_energy_for_type(def.energy_type));
            }
            deck.push(id);
            true
        };

        // 1) Guarantee at least 6 true Basic Pokémon first (fast mulligan-free setup)
        for _ in 0..6 {
            let b = basics[rng.gen_range(basics.len())];
            try_push(b, &mut deck);
        }

        // 2) Add 2 three-stage evolution lines (2x Basic + 1x Stage1 + 2x Stage2)
        if !lines_3.is_empty() {
            for _ in 0..2 {
                let line = &lines_3[rng.gen_range(lines_3.len())];
                let _ = try_push(line.basic, &mut deck);
                let _ = try_push(line.basic, &mut deck);
                let _ = try_push(line.stage1, &mut deck);
                if let Some(s2) = line.stage2 {
                    let _ = try_push(s2, &mut deck);
                    let _ = try_push(s2, &mut deck);
                }
            }
            let _ = try_push(CARD_RARE_CANDY, &mut deck);
            let _ = try_push(CARD_RARE_CANDY, &mut deck);
        }

        // 3) Add 2 two-stage evolution lines (2x Basic/Fossil + 2x Stage1)
        if !lines_2.is_empty() {
            for _ in 0..2 {
                let line = &lines_2[rng.gen_range(lines_2.len())];
                let _ = try_push(line.basic, &mut deck);
                let _ = try_push(line.basic, &mut deck);
                let _ = try_push(line.stage1, &mut deck);
                let _ = try_push(line.stage1, &mut deck);
            }
        }

        // 4) Add 4 Special Energies (exercises all 22 SV + Mega Special Energies)
        if !special_energies.is_empty() {
            for _ in 0..4 {
                let se = special_energies[rng.gen_range(special_energies.len())];
                let _ = try_push(se, &mut deck);
            }
        }

        // 5) Fill up to 44 cards with random Trainers
        let mut guard = 0;
        while deck.len() < 44 && guard < 200 {
            guard += 1;
            let t = trainers[rng.gen_range(trainers.len())];
            let _ = try_push(t, &mut deck);
        }

        // 6) Fill remaining 16 slots with Basic Energies (biased to deck's Pokémon types)
        while deck.len() < DECK_SIZE {
            let e = if !deck_energy_types.is_empty() && rng.gen_range(4) < 3 {
                deck_energy_types[rng.gen_range(deck_energy_types.len())]
            } else {
                BASIC_ENERGIES[rng.gen_range(BASIC_ENERGIES.len())]
            };
            deck.push(e);
        }

        let mut arr = [CARD_FIRE_ENERGY; DECK_SIZE];
        arr.copy_from_slice(&deck[..DECK_SIZE]);
        arr
    }
}

fn main() {
    init_standard();

    let n_games: usize = env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10_000);

    let pool = Pool::build();
    let basics = &pool.basics;
    let stage1s = &pool.stage1s;
    let stage2s = &pool.stage2s;
    let trainers = &pool.trainers;
    let special_energies = &pool.special_energies;
    let scripted_count = pool.scripted_count;
    let lines_2 = &pool.lines_2;
    let lines_3 = &pool.lines_3;

    println!(
        "Standard pool: {} total | {} scripted | {} Basics, {} Stage1, {} Stage2 | {} Trainers, {} SpecialE | {} 2-stage & {} 3-stage lines",
        NUM_STANDARD_CARDS - 19,
        scripted_count,
        basics.len(),
        stage1s.len(),
        stage2s.len(),
        trainers.len(),
        special_energies.len(),
        lines_2.len(),
        lines_3.len(),
    );

    let start = Instant::now();
    let mut total_steps: u64 = 0;
    let mut evolutions: u64 = 0;
    let mut special_e_attached: u64 = 0;
    let mut abilities_used: u64 = 0;
    let mut attacks_used: u64 = 0;
    let mut mega_kos: u64 = 0;
    let mut totality_checks: u64 = 0;
    let mut unique_defs_seen: HashSet<CardDefId> = HashSet::new();
    let mut stalemates = 0u32;

    for g_idx in 0..n_games {
        let seed = 200_000 + g_idx as u64;
        let mut rng = Rng::from_seed(seed);

        let d0 = pool.build_deck(&mut rng);
        let d1 = pool.build_deck(&mut rng);
        for &id in d0.iter().chain(d1.iter()) {
            unique_defs_seen.insert(id);
        }

        let mut game = GameState::new(d0, d1, seed);
        let check_totality = g_idx < 32;
        let mut steps = 0u32;
        let mut last_prize_step = 0u32;
        let mut last_prizes = game.players[0].prizes_left() + game.players[1].prizes_left();
        let mut history: Vec<Action> = Vec::with_capacity(64);

        while !game.is_over() {
            if let Err(e) = check_invariants(&game) {
                let tail: Vec<String> = history
                    .iter()
                    .rev()
                    .take(32)
                    .rev()
                    .map(|a| format!("{a:?}"))
                    .collect();
                panic!(
                    "ALL-POOL INVARIANT FAIL seed={seed} step={steps}: {e}\nselected={:?} pending={:?}\nlast actions: {}",
                    game.step_ctx.selected.as_slice(),
                    game.pending.top(),
                    tail.join(" | ")
                );
            }
            if check_totality {
                if let Err(e) = check_mask_totality(&game) {
                    panic!("ALL-POOL TOTALITY FAIL seed={seed} step={steps}: {e}");
                }
                totality_checks += 1;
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
            let action = Action::decode(chosen).unwrap();
            if history.len() >= 64 {
                history.remove(0);
            }
            history.push(action);

            // Telemetry before step
            let p_before = game.active_player as usize;
            let opp_prizes_before = game.players[1 - p_before].prizes_left();
            match action {
                Action::PlayHandOnSlot { hand_idx: h, .. } => {
                    if let Some(&cid) = game.players[p_before].hand.as_slice().get(h as usize) {
                        let def = card_def(game.cards[cid as usize].def_id);
                        match def.kind {
                            CardKind::Pokemon => evolutions += 1,
                            CardKind::Energy if !def.flags.contains(CardFlags::IS_BASIC_ENERGY) => {
                                special_e_attached += 1;
                            }
                            _ => {}
                        }
                    }
                }
                Action::UseAbility(_) => abilities_used += 1,
                Action::Attack(_) => attacks_used += 1,
                _ => {}
            }

            game.step_index(chosen).unwrap_or_else(|e| {
                panic!("Legal action {chosen} ({action:?}) failed on seed={seed} step={steps} pending={:?}: {e}", game.pending.top())
            });

            if matches!(action, Action::Attack(_)) {
                let opp_prizes_after = game.players[1 - p_before].prizes_left();
                if opp_prizes_before.saturating_sub(opp_prizes_after) >= 3 {
                    mega_kos += 1;
                }
            }

            steps += 1;
            total_steps += 1;

            // Legal stalemates exist (e.g. both players recycling their hand with
            // an ability and passing forever). A real game takes a prize long
            // before 800 steps; if none is taken, treat it as a draw and move on
            // instead of failing the run. The hard cap below still catches genuine
            // runaway loops that DO make progress.
            let prizes = game.players[0].prizes_left() + game.players[1].prizes_left();
            if prizes < last_prizes {
                last_prizes = prizes;
                last_prize_step = steps;
            } else if steps - last_prize_step > 800 {
                stalemates += 1;
                break;
            }

            if steps > 10_000 {
                panic!("Infinite loop suspected on seed={seed} after 10000 steps");
            }
        }
        if let Err(e) = check_invariants(&game) {
            panic!("Post-game invariant fail seed={seed}: {e}");
        }
    }

    let elapsed = start.elapsed().as_secs_f64();
    println!("stalemates treated as draws: {stalemates}");
    println!(
        "ALL-POOL FUZZ PASS: {} games ({} steps) in {:.2}s ({:.0} games/s, {:.0} steps/s)",
        n_games,
        total_steps,
        elapsed,
        n_games as f64 / elapsed,
        total_steps as f64 / elapsed
    );
    println!(
        "  Coverage: {}/{} unique cards dealt | evolutions={} | special_e={} | abilities={} | attacks={} | 3-prize_KOs={} | totality_steps={}",
        unique_defs_seen.len(),
        NUM_STANDARD_CARDS,
        evolutions,
        special_e_attached,
        abilities_used,
        attacks_used,
        mega_kos,
        totality_checks,
    );
}
