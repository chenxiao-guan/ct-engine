//! M4 meta coverage report: per-archetype behavioural coverage plus the
//! unimplemented high-frequency card queue derived from LimitlessTCG data.
//!
//! Usage:
//!   cargo run --release --example meta_report
//!   cargo run --release --example meta_report -- --json

use ct_core::cards::card_def;
use ct_sets::init_standard;
use ct_sets::meta::{
    META_SNAPSHOT_GENERATED_AT, META_TOTAL_DECKS, META_TOURNAMENT_COUNT, meta_coverage,
    unimplemented_queue,
};

fn main() {
    init_standard();
    let json = std::env::args().any(|a| a == "--json");
    let cov = meta_coverage();
    let queue = unimplemented_queue();

    if json {
        println!("{}", ct_sets::meta_report_json());
        return;
    }

    println!(
        "LimitlessTCG snapshot {} | {} tournaments | {} decks",
        META_SNAPSHOT_GENERATED_AT, META_TOURNAMENT_COUNT, META_TOTAL_DECKS
    );
    println!(
        "Behavioural coverage: {:.2}% of {} card slots ({} / {}), unique cards {:.2}% ({}/{})",
        cov.ratio() * 100.0,
        cov.total_slots,
        cov.implemented_slots,
        cov.total_slots,
        cov.unique_ratio() * 100.0,
        cov.implemented_unique_cards,
        cov.unique_cards
    );
    println!("\nArchetype coverage (representative 60-card lists):");
    for a in &cov.archetypes {
        println!(
            "  {:>5.2}%  {:>4} decks  {}",
            a.ratio() * 100.0,
            a.decks,
            a.name
        );
    }
    println!("\nUnimplemented high-frequency queue (top 20):");
    for c in queue.iter().take(20) {
        println!("  {:>5} copies  #{} {}", c.usage, c.id, card_def(c.id).name);
    }
    match ct_sets::assert_meta_coverage() {
        Ok(_) => println!("\nStandard coverage gate (unimplemented == 0): PASS"),
        Err(e) => {
            eprintln!("\nStandard coverage gate (unimplemented == 0): FAIL: {e}");
            std::process::exit(1);
        }
    }
}
