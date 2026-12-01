//! LimitlessTCG meta snapshot access + behavioural coverage accounting.
//!
//! A card counts as *behaviourally implemented* when either a `ct-sets` script
//! claims it (`CardDef::script != 0`) or the generated card data was fully
//! lowered into pure-data `AttackExtra` variants (`!CardFlags::NEEDS_SCRIPT`).
//! The latter covers vanilla Pokémon with no Ability and simple attacks.

use ct_core::cards::card_def;
use ct_core::types::CardDefId;

pub use crate::meta_generated::{
    META_CARD_USAGE, META_DECKS, META_SNAPSHOT_GENERATED_AT, META_TOP_ARCHETYPES,
    META_TOTAL_DECKS, META_TOURNAMENT_COUNT,
};
use ct_core::types::CardFlags;

/// The Standard release gate is absolute: every card in the Standard pool must
/// resolve to a real implementation (`unimplemented == 0`). The historical
/// 95% tournament-slot tolerance has been removed.
pub const META_COVERAGE_GATE: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArchetypeCoverage {
    pub name: &'static str,
    pub decks: u32,
    pub slots: u32,
    pub implemented_slots: u32,
}

impl ArchetypeCoverage {
    pub fn ratio(&self) -> f64 {
        if self.slots == 0 {
            1.0
        } else {
            self.implemented_slots as f64 / self.slots as f64
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MetaCoverage {
    pub total_decks: u32,
    pub total_slots: u32,
    pub implemented_slots: u32,
    /// Unique cards observed across all captured decks.
    pub unique_cards: u32,
    pub implemented_unique_cards: u32,
    pub archetypes: Vec<ArchetypeCoverage>,
}

impl MetaCoverage {
    pub fn ratio(&self) -> f64 {
        if self.total_slots == 0 {
            1.0
        } else {
            self.implemented_slots as f64 / self.total_slots as f64
        }
    }

    pub fn unique_ratio(&self) -> f64 {
        if self.unique_cards == 0 {
            1.0
        } else {
            self.implemented_unique_cards as f64 / self.unique_cards as f64
        }
    }
}

#[inline]
pub fn card_is_implemented(id: CardDefId) -> bool {
    if (id as usize) >= crate::generated_cards::NUM_STANDARD_CARDS {
        return false;
    }
    let def = card_def(id);
    def.script != 0 || !def.flags.contains(CardFlags::NEEDS_SCRIPT)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnimplementedCard {
    pub id: CardDefId,
    pub usage: u32,
}

impl UnimplementedCard {
    pub fn name(&self) -> &'static str {
        card_def(self.id).name
    }
}

/// Number of behaviourally implemented Standard cards (ids 19..).
pub fn implemented_card_count() -> usize {
    (19..crate::generated_cards::NUM_STANDARD_CARDS)
        .filter(|&id| card_is_implemented(id as CardDefId))
        .count()
}

/// Total functional Standard cards (excludes the 19 builtin/basic-energy IDs).
pub fn total_card_count() -> usize {
    crate::generated_cards::NUM_STANDARD_CARDS - 19
}

/// Compute coverage over the representative meta decklist library.
pub fn meta_coverage() -> MetaCoverage {
    let mut archetypes = Vec::with_capacity(META_DECKS.len());
    let mut total_slots = 0u32;
    let mut implemented_slots = 0u32;
    for (name, decks, deck) in META_DECKS.iter() {
        let slots = deck.len() as u32;
        let implemented = deck.iter().filter(|&&id| card_is_implemented(id)).count() as u32;
        total_slots += slots;
        implemented_slots += implemented;
        archetypes.push(ArchetypeCoverage {
            name,
            decks: *decks,
            slots,
            implemented_slots: implemented,
        });
    }
    let mut unique_cards = 0u32;
    let mut implemented_unique_cards = 0u32;
    for &(id, _) in META_CARD_USAGE.iter() {
        unique_cards += 1;
        if card_is_implemented(id) {
            implemented_unique_cards += 1;
        }
    }
    MetaCoverage {
        total_decks: META_TOTAL_DECKS,
        total_slots,
        implemented_slots,
        unique_cards,
        implemented_unique_cards,
        archetypes,
    }
}

/// Every Standard card whose behaviour is not implemented yet, in `CardDefId`
/// order. `usage` is `0` here because this is the full gap, not the
/// tournament-usage-ranked subset ([`unimplemented_queue`]).
pub fn unimplemented_cards() -> Vec<UnimplementedCard> {
    (19..crate::generated_cards::NUM_STANDARD_CARDS)
        .filter(|&id| !card_is_implemented(id as CardDefId))
        .map(|id| UnimplementedCard {
            id: id as CardDefId,
            usage: 0,
        })
        .collect()
}

/// Sorted "unimplemented high-frequency card queue" from real tournament usage.
pub fn unimplemented_queue() -> Vec<UnimplementedCard> {
    // Reprints share one Functional Card ID; aggregate them before sorting.
    let mut merged: Vec<UnimplementedCard> = Vec::new();
    for &(id, usage) in META_CARD_USAGE.iter() {
        if card_is_implemented(id) {
            continue;
        }
        if let Some(existing) = merged.iter_mut().find(|c| c.id == id) {
            existing.usage = existing.usage.saturating_add(usage);
        } else {
            merged.push(UnimplementedCard { id, usage });
        }
    }
    merged.sort_by(|a, b| b.usage.cmp(&a.usage).then_with(|| a.id.cmp(&b.id)));
    merged
}

/// Standard release gate: `unimplemented == 0`, with no tolerance.
pub fn assert_meta_coverage() -> Result<MetaCoverage, String> {
    let cov = meta_coverage();
    let missing = unimplemented_cards();
    if !missing.is_empty() {
        return Err(format!(
            "{} Standard cards are still unimplemented (gate requires unimplemented == 0)",
            missing.len()
        ));
    }
    if cov.ratio() + f64::EPSILON < META_COVERAGE_GATE {
        return Err(format!(
            "meta coverage {:.2}% is below the 100% gate ({} / {} slots)",
            cov.ratio() * 100.0,
            cov.implemented_slots,
            cov.total_slots
        ));
    }
    Ok(cov)
}

/// Compact JSON report used by the `ctbench meta` CLI and CI.
pub fn meta_report_json() -> String {
    let cov = meta_coverage();
    let archetypes: Vec<String> = cov
        .archetypes
        .iter()
        .map(|a| {
            format!(
                "{{\"name\":{:?},\"decks\":{},\"coverage\":{:.6}}}",
                a.name,
                a.decks,
                a.ratio()
            )
        })
        .collect();
    let queue: Vec<String> = unimplemented_queue()
        .iter()
        .take(32)
        .map(|c| {
            format!(
                "{{\"id\":{},\"name\":{:?},\"usage\":{}}}",
                c.id,
                card_def(c.id).name,
                c.usage
            )
        })
        .collect();
    format!(
        "{{\"snapshot\":{:?},\"tournaments\":{},\"decks\":{},\"slots\":{},\"implemented_slots\":{},\"coverage\":{:.6},\"gate\":{},\"unique_cards\":{},\"implemented_unique_cards\":{},\"implemented_cards\":{},\"total_cards\":{},\"archetypes\":[{}],\"unimplemented_queue\":[{}]}}",
        META_SNAPSHOT_GENERATED_AT,
        META_TOURNAMENT_COUNT,
        META_TOTAL_DECKS,
        cov.total_slots,
        cov.implemented_slots,
        cov.ratio(),
        META_COVERAGE_GATE,
        cov.unique_cards,
        cov.implemented_unique_cards,
        implemented_card_count(),
        total_card_count(),
        archetypes.join(","),
        queue.join(",")
    )
}
