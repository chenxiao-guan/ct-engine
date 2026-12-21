//! Machine-readable generated card pool coverage-gap report.
//!
//! The list is authoritative: it comes from the live `CardDef` table after
//! `init_standard()` applied every script shard, so `unimplemented == 0` is
//! exactly the release condition tracked by issue #11.
//!
//! Usage:
//!   cargo run --release --example coverage_report -- --json
//!   cargo run --release --example coverage_report

use ct_core::cards::card_def;
use ct_core::types::CardFlags;
use ct_sets::init_standard;
use ct_sets::meta::{implemented_card_count, total_card_count, unimplemented_cards};

fn main() {
    init_standard();
    let cards = unimplemented_cards();

    if std::env::args().any(|a| a == "--json") {
        let items: Vec<String> = cards
            .iter()
            .map(|c| {
                let def = card_def(c.id);
                format!(
                    "{{\"id\":{},\"name\":{:?},\"kind\":\"{:?}\",\"script\":{},\"needs_script\":{}}}",
                    c.id,
                    def.name,
                    def.kind,
                    def.script,
                    def.flags.contains(CardFlags::NEEDS_SCRIPT)
                )
            })
            .collect();
        println!(
            "{{\"total\":{},\"implemented\":{},\"unimplemented\":{},\"cards\":[{}]}}",
            total_card_count(),
            implemented_card_count(),
            cards.len(),
            items.join(",")
        );
        return;
    }

    println!(
        "Generated card pool behavioural coverage: {}/{} implemented, {} missing",
        implemented_card_count(),
        total_card_count(),
        cards.len()
    );
    for c in &cards {
        let def = card_def(c.id);
        println!("  #{:<5} {:?} {}", c.id, def.kind, def.name);
    }
}
