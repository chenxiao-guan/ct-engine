//! Script-activation coverage over deterministic full-pool random games.
//!
//! Reuses the fuzzer's pool and deck builder (`examples/fuzz_all_pool.rs`,
//! included as a module via `#[path]`) so the two tools play the exact same
//! deck shapes. Every game is deterministic from its seed (`200_000 + index`,
//! same as `fuzz_all_pool`).
//!
//! Usage:
//!   cargo run --release -p ct-sets --features coverage --example card_activation -- [games]
//!
//! Options:
//!   --threshold <percent>   exit non-zero unless at least <percent>% of
//!                           scripted cards were activated
//!   --min-activated <n>     exit non-zero unless at least <n> scripted cards
//!                           were activated
//!   --cap <n>               cap the printed never-activated list (default 40,
//!                           `--all` prints every card)
//!   --by-category           print never-activated cards grouped by role
//!   --per-card              print every scripted card's activation counts
//!   --probe                 print scripted-pool composition (debug aid)
//!
//! Builds without the `coverage` feature compile this example too, but every
//! count is zero (the wrappers are no-ops); a warning is printed.

#[allow(dead_code)]
#[path = "fuzz_all_pool.rs"]
mod fuzz_all_pool;

use std::collections::BTreeMap;
use std::env;
use std::process::ExitCode;
use std::time::Instant;

use ct_core::action::Action;
use ct_core::cards::card_def;
use ct_core::invariants::check_invariants;
use ct_core::rng::Rng;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, CardFlags, CardKind, Stage, TrainerKind};
use ct_sets::coverage::{self, HookKind};
use ct_sets::init_standard;

use fuzz_all_pool::Pool;

const STALEMATE_STEPS: u32 = 800;
const MAX_GAME_STEPS: u32 = 10_000;

#[derive(Default)]
struct GameStats {
    games: usize,
    steps: u64,
    stalemates: u32,
    finished: u32,
}

/// Short role label for a card, used in the never-activated report.
fn role_label(id: CardDefId) -> String {
    let def = card_def(id);
    match def.kind {
        CardKind::Pokemon => {
            let mut s = match def.stage {
                Stage::Basic => "Pokemon/basic".to_string(),
                Stage::Stage1 => "Pokemon/stage1".to_string(),
                Stage::Stage2 => "Pokemon/stage2".to_string(),
            };
            if def.flags.contains(CardFlags::HAS_ACTIVE_ABILITY) {
                s.push_str("+active-ability");
            }
            if def.flags.contains(CardFlags::HAS_ON_EVOLVE_ABILITY) {
                s.push_str("+evolve-ability");
            }
            if def.flags.contains(CardFlags::HAS_ON_BENCH_ABILITY) {
                s.push_str("+bench-ability");
            }
            if def.attacks.is_empty() {
                s.push_str("/no-attacks");
            } else {
                s.push_str(&format!("/{}atk", def.attacks.len()));
            }
            s
        }
        CardKind::Trainer => match def.trainer_kind {
            Some(TrainerKind::Item) => "Trainer/item".to_string(),
            Some(TrainerKind::Supporter) => "Trainer/supporter".to_string(),
            Some(TrainerKind::Stadium) => "Trainer/stadium".to_string(),
            Some(TrainerKind::Tool) => "Trainer/tool".to_string(),
            None => "Trainer/unknown".to_string(),
        },
        CardKind::Energy => {
            if def.flags.contains(CardFlags::IS_BASIC_ENERGY) {
                "Energy/basic".to_string()
            } else {
                "Energy/special".to_string()
            }
        }
    }
}

/// Coarse role bucket with no per-card flags, for grouped reporting.
fn role_bucket(id: CardDefId) -> &'static str {
    let def = card_def(id);
    match def.kind {
        CardKind::Pokemon => {
            let ability = def.flags.contains(CardFlags::HAS_ACTIVE_ABILITY)
                || def.flags.contains(CardFlags::HAS_ON_EVOLVE_ABILITY)
                || def.flags.contains(CardFlags::HAS_ON_BENCH_ABILITY);
            match (def.attacks.is_empty(), ability) {
                (false, true) => "Pokemon (attacks + ability)",
                (false, false) => "Pokemon (attacks only)",
                (true, true) => "Pokemon (ability only, no attacks)",
                (true, false) => "Pokemon (passive only, no attacks/ability)",
            }
        }
        CardKind::Trainer => match def.trainer_kind {
            Some(TrainerKind::Item) => "Trainer Item",
            Some(TrainerKind::Supporter) => "Trainer Supporter",
            Some(TrainerKind::Stadium) => "Trainer Stadium",
            Some(TrainerKind::Tool) => "Trainer Tool",
            None => "Trainer other",
        },
        CardKind::Energy => "Energy",
    }
}

fn play_game(pool: &Pool, seed: u64, stats: &mut GameStats) {
    let mut rng = Rng::from_seed(seed);
    let d0 = pool.build_deck(&mut rng);
    let d1 = pool.build_deck(&mut rng);
    let mut game = GameState::new(d0, d1, seed);
    let mut steps = 0u32;
    let mut last_prize_step = 0u32;
    let mut last_prizes =
        game.players[0].prizes_left() + game.players[1].prizes_left();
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
                "ACTIVATION INVARIANT FAIL seed={seed} step={steps}: {e}\nselected={:?} pending={:?}\nlast actions: {}",
                game.step_ctx.selected.as_slice(),
                game.pending.top(),
                tail.join(" | ")
            );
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
        assert!(count > 0, "deadlock on seed={seed} step={steps}");
        let chosen = legal[rng.gen_range(count)];
        let action = Action::decode(chosen).unwrap();
        if history.len() >= 64 {
            history.remove(0);
        }
        history.push(action);

        game.step_index(chosen).unwrap_or_else(|e| {
            panic!(
                "legal action {chosen} ({action:?}) failed on seed={seed} step={steps} pending={:?}: {e}",
                game.pending.top()
            )
        });

        steps += 1;
        stats.steps += 1;

        let prizes = game.players[0].prizes_left() + game.players[1].prizes_left();
        if prizes < last_prizes {
            last_prizes = prizes;
            last_prize_step = steps;
        } else if steps - last_prize_step > STALEMATE_STEPS {
            stats.stalemates += 1;
            break;
        }
        if steps > MAX_GAME_STEPS {
            panic!("infinite loop suspected on seed={seed} after {MAX_GAME_STEPS} steps");
        }
    }
    if let Err(e) = check_invariants(&game) {
        panic!("post-game invariant fail seed={seed}: {e}");
    }
    stats.games += 1;
    if game.is_over() {
        stats.finished += 1;
    }
}

struct Args {
    games: usize,
    threshold_pct: Option<f64>,
    min_activated: Option<usize>,
    cap: usize,
    all: bool,
    by_category: bool,
    per_card: bool,
    probe: bool,
}

fn parse_args() -> Args {
    let mut args = Args {
        games: 1000,
        threshold_pct: None,
        min_activated: None,
        cap: 40,
        all: false,
        by_category: false,
        per_card: false,
        probe: false,
    };
    let mut positional = 0usize;
    let mut it = env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--threshold" | "--min-coverage" => {
                let v = it.next().expect("--threshold requires a percentage");
                args.threshold_pct = Some(v.parse().expect("invalid percentage"));
            }
            "--min-activated" => {
                let v = it.next().expect("--min-activated requires a count");
                args.min_activated = Some(v.parse().expect("invalid count"));
            }
            "--cap" => {
                let v = it.next().expect("--cap requires a count");
                args.cap = v.parse().expect("invalid count");
            }
            "--all" => args.all = true,
            "--by-category" => args.by_category = true,
            "--per-card" => args.per_card = true,
            "--probe" => args.probe = true,
            "-h" | "--help" => {
                println!(
                    "usage: card_activation [games] [--threshold <pct>] [--min-activated <n>] [--cap <n>] [--all] [--by-category] [--per-card] [--probe]"
                );
                std::process::exit(0);
            }
            other => {
                if positional == 0 {
                    args.games = other.parse().unwrap_or_else(|_| {
                        panic!("invalid game count {other:?}");
                    });
                    positional += 1;
                } else {
                    panic!("unexpected argument {other:?}");
                }
            }
        }
    }
    args
}

fn print_probe() {
    let mut by_role: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    let mut with_script = 0usize;
    let mut no_hook_capable: Vec<CardDefId> = Vec::new();
    for id in 0..ct_sets::generated_cards::NUM_STANDARD_CARDS as CardDefId {
        let def = card_def(id);
        if def.script == 0 {
            continue;
        }
        with_script += 1;
        *by_role.entry(role_label(id)).or_insert(0) += 1;
        *by_kind.entry(role_bucket(id).to_string()).or_insert(0) += 1;
        let action_capable = match def.kind {
            CardKind::Pokemon => {
                !def.attacks.is_empty()
                    || def.flags.contains(CardFlags::HAS_ACTIVE_ABILITY)
                    || def.flags.contains(CardFlags::HAS_ON_EVOLVE_ABILITY)
                    || def.flags.contains(CardFlags::HAS_ON_BENCH_ABILITY)
            }
            CardKind::Trainer => matches!(
                def.trainer_kind,
                Some(TrainerKind::Item)
                    | Some(TrainerKind::Supporter)
                    | Some(TrainerKind::Stadium)
            ),
            CardKind::Energy => false,
        };
        if !action_capable {
            no_hook_capable.push(id);
        }
    }
    println!("PROBE scripted cards: {with_script}");
    println!("PROBE by role bucket:");
    for (k, v) in &by_kind {
        println!("  {v:5}  {k}");
    }
    println!("PROBE by detailed role:");
    for (k, v) in &by_role {
        println!("  {v:5}  {k}");
    }
    println!(
        "PROBE scripted without any 6-hook action path: {} (items/supporters/stadiums count as playable)",
        no_hook_capable.len()
    );
    let mut by_bucket: BTreeMap<&'static str, usize> = BTreeMap::new();
    for &id in &no_hook_capable {
        *by_bucket.entry(role_bucket(id)).or_insert(0) += 1;
    }
    for (k, v) in &by_bucket {
        println!("  {v:5}  {k}");
    }
}

fn main() -> ExitCode {
    let args = parse_args();
    init_standard();

    #[cfg(not(feature = "coverage"))]
    {
        eprintln!(
            "warning: built without `--features coverage`; all counters are no-ops. \
             Re-run with `cargo run --release -p ct-sets --features coverage --example card_activation`."
        );
    }

    if args.probe {
        print_probe();
        return ExitCode::SUCCESS;
    }

    coverage::reset();
    let pool = Pool::build();
    let mut stats = GameStats::default();
    let start = Instant::now();
    for g_idx in 0..args.games {
        // Same deterministic seed stream as `fuzz_all_pool`.
        let seed = 200_000 + g_idx as u64;
        play_game(&pool, seed, &mut stats);
    }
    let elapsed = start.elapsed().as_secs_f64();
    let sum = coverage::summary();
    let pct = if sum.scripted_total == 0 {
        0.0
    } else {
        100.0 * sum.activated as f64 / sum.scripted_total as f64
    };

    println!(
        "Script activation coverage: {}/{} scripted cards activated ({:.1}%), {} never activated, {} activation events",
        sum.activated, sum.scripted_total, pct, sum.never, sum.total_events
    );
    println!("Per hook kind (events / distinct scripted cards):");
    for kind in HookKind::ALL {
        let idx = kind.index();
        println!(
            "  {:<8} {:>8} events / {:>5} cards",
            kind.label(),
            sum.per_kind[idx],
            sum.per_kind_cards[idx]
        );
    }
    println!(
        "Games: {} ({} finished, {} stalemates treated as draws) | {} steps | {:.2}s ({:.1} games/s, {:.0} steps/s)",
        stats.games,
        stats.finished,
        stats.stalemates,
        stats.steps,
        elapsed,
        stats.games as f64 / elapsed.max(1e-9),
        stats.steps as f64 / elapsed.max(1e-9),
    );

    if args.per_card {
        println!("Per-card activation (scripted cards; kind counts in order trainer/ability/stadium/evolve/bench/attack):");
        for id in coverage::scripted_card_ids() {
            let counts = coverage::card_counts(id);
            let total = coverage::card_total(id);
            let def = card_def(id);
            println!(
                "  #{:<5} {:<28} total={:<5} t={} a={} s={} e={} b={} atk={}",
                id,
                def.name,
                total,
                counts[0],
                counts[1],
                counts[2],
                counts[3],
                counts[4],
                counts[5]
            );
        }
    }

    let never = coverage::never_activated_scripted_card_ids();
    if args.by_category {
        let mut buckets: BTreeMap<&'static str, Vec<CardDefId>> = BTreeMap::new();
        for &id in &never {
            buckets.entry(role_bucket(id)).or_default().push(id);
        }
        println!("Never-activated scripted cards by role:");
        for (bucket, ids) in &buckets {
            let sample: Vec<String> = ids
                .iter()
                .take(3)
                .map(|&id| format!("#{id} {}", card_def(id).name))
                .collect();
            println!(
                "  {:<40} {:>4}  (e.g. {}{})",
                bucket,
                ids.len(),
                sample.join(", "),
                if ids.len() > 3 { ", ..." } else { "" }
            );
        }
    }
    if never.is_empty() {
        println!("Never-activated scripted cards: none");
    } else {
        let limit = if args.all { never.len() } else { args.cap.min(never.len()) };
        println!(
            "Never-activated scripted cards ({} total, showing {}):",
            never.len(),
            limit
        );
        for &id in never.iter().take(limit) {
            let def = card_def(id);
            println!("  #{:<5} {:<28} [{}]", id, def.name, role_label(id));
        }
        if limit < never.len() {
            println!(
                "  ... {} more (use --all or --cap <n> to list; --by-category to group)",
                never.len() - limit
            );
        }
    }

    let mut exit = ExitCode::SUCCESS;
    if let Some(threshold) = args.threshold_pct {
        if pct + 1e-9 < threshold {
            eprintln!(
                "threshold not met: {:.1}% < requested {:.1}%",
                pct, threshold
            );
            exit = ExitCode::from(1);
        }
    }
    if let Some(min) = args.min_activated {
        if sum.activated < min {
            eprintln!(
                "threshold not met: {} activated < requested {}",
                sum.activated, min
            );
            exit = ExitCode::from(1);
        }
    }
    exit
}
