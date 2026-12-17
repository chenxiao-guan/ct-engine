//! Script-activation coverage counters.
//!
//! Enabled by the `coverage` Cargo feature (`cargo run --release -p ct-sets
//! --features coverage --example card_activation`). When the feature is off,
//! every public function here is an inlined no-op and the static counters do
//! not exist, so default builds keep the engine's zero-overhead hot path.
//!
//! When the feature is on, the six card-script entry points in
//! `sets/src/standard.rs` record an activation for every scripted card
//! (`card_def(id).script != 0`) they dispatch:
//!
//! | [`HookKind`] | wrapper in `standard.rs` | trigger |
//! |---|---|---|
//! | `Trainer`  | `play_trainer`  | scripted Item / Supporter resolved from hand |
//! | `Ability`  | `use_ability`   | activatable Ability used |
//! | `Stadium`  | `use_stadium`   | once-per-turn Stadium effect used |
//! | `Evolve`   | `on_evolve`     | on-evolve Ability triggered by evolving |
//! | `Bench`    | `on_bench`      | on-bench Ability triggered by benching |
//! | `Attack`   | `execute_attack`| attack dispatched to the script shard |
//!
//! `Attack` counts dispatch to the card's script shard; when a shard does not
//! override a particular attack index the wrapper returns `false` and the
//! engine falls back to the auto-compiled attack path. Passive cards whose
//! scripts are only reached through `query_*` / trigger hooks (Tools, Special
//! Energies, most Stadiums, passive Abilities) therefore never record an
//! action-hook activation; callers should treat them separately (the scenario
//! matrix does so with an explicit ledger).
//!
//! Counters are relaxed atomics: coverage is diagnostics, never
//! synchronization. `reset` is intended to be called between independent
//! phases (e.g. before the scenario matrix and before random games).

use ct_core::types::CardDefId;

/// The six action entry points that dispatch a card script.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HookKind {
    Trainer,
    Ability,
    Stadium,
    Evolve,
    Bench,
    Attack,
}

impl HookKind {
    /// All hook kinds in report order.
    pub const ALL: [HookKind; Self::COUNT] = [
        HookKind::Trainer,
        HookKind::Ability,
        HookKind::Stadium,
        HookKind::Evolve,
        HookKind::Bench,
        HookKind::Attack,
    ];
    pub const COUNT: usize = 6;

    #[inline]
    pub const fn index(self) -> usize {
        match self {
            HookKind::Trainer => 0,
            HookKind::Ability => 1,
            HookKind::Stadium => 2,
            HookKind::Evolve => 3,
            HookKind::Bench => 4,
            HookKind::Attack => 5,
        }
    }

    /// Stable lowercase label used in reports.
    pub const fn label(self) -> &'static str {
        match self {
            HookKind::Trainer => "trainer",
            HookKind::Ability => "ability",
            HookKind::Stadium => "stadium",
            HookKind::Evolve => "evolve",
            HookKind::Bench => "bench",
            HookKind::Attack => "attack",
        }
    }
}

/// Highest `CardDefId` tracked. The Standard pool is ~3229 cards; a small
/// fixed bound keeps per-card counters in static memory with no allocation.
pub const MAX_CARD_ID: usize = 4096;

/// Per-kind aggregate counters, in [`HookKind::ALL`] order.
pub type KindCounts = [u64; HookKind::COUNT];

/// Per-card counters (one slot per [`HookKind`]).
pub type CardKindCounts = [u32; HookKind::COUNT];

#[cfg(feature = "coverage")]
mod imp {
    use super::*;
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

    static KIND_COUNTS: [AtomicU64; HookKind::COUNT] =
        [const { AtomicU64::new(0) }; HookKind::COUNT];
    static CARD_KIND_COUNTS: [[AtomicU32; MAX_CARD_ID]; HookKind::COUNT] =
        [const { [const { AtomicU32::new(0) }; MAX_CARD_ID] }; HookKind::COUNT];
    static CARD_TOTALS: [AtomicU32; MAX_CARD_ID] =
        [const { AtomicU32::new(0) }; MAX_CARD_ID];

    pub fn reset() {
        for slot in &KIND_COUNTS {
            slot.store(0, Ordering::Relaxed);
        }
        for row in &CARD_KIND_COUNTS {
            for slot in row {
                slot.store(0, Ordering::Relaxed);
            }
        }
        for slot in &CARD_TOTALS {
            slot.store(0, Ordering::Relaxed);
        }
    }

    pub fn record(kind: HookKind, card_id: CardDefId) {
        let card_idx = card_id as usize;
        if card_idx >= MAX_CARD_ID {
            return;
        }
        let kind_idx = kind.index();
        KIND_COUNTS[kind_idx].fetch_add(1, Ordering::Relaxed);
        CARD_KIND_COUNTS[kind_idx][card_idx].fetch_add(1, Ordering::Relaxed);
        CARD_TOTALS[card_idx].fetch_add(1, Ordering::Relaxed);
    }

    pub fn per_kind() -> KindCounts {
        let mut out = [0u64; HookKind::COUNT];
        for (i, slot) in KIND_COUNTS.iter().enumerate() {
            out[i] = slot.load(Ordering::Relaxed);
        }
        out
    }

    pub fn card_counts(card_id: CardDefId) -> CardKindCounts {
        let mut out = [0u32; HookKind::COUNT];
        let card_idx = card_id as usize;
        if card_idx >= MAX_CARD_ID {
            return out;
        }
        for (i, row) in CARD_KIND_COUNTS.iter().enumerate() {
            out[i] = row[card_idx].load(Ordering::Relaxed);
        }
        out
    }

    pub fn card_total(card_id: CardDefId) -> u32 {
        let card_idx = card_id as usize;
        if card_idx >= MAX_CARD_ID {
            return 0;
        }
        CARD_TOTALS[card_idx].load(Ordering::Relaxed)
    }

    pub fn snapshot() -> Snapshot {
        let mut cards = Vec::new();
        for card_idx in 0..MAX_CARD_ID {
            let total = CARD_TOTALS[card_idx].load(Ordering::Relaxed);
            if total == 0 {
                continue;
            }
            let mut counts = [0u32; HookKind::COUNT];
            for (i, row) in CARD_KIND_COUNTS.iter().enumerate() {
                counts[i] = row[card_idx].load(Ordering::Relaxed);
            }
            cards.push(CardCoverage {
                card_id: card_idx as CardDefId,
                counts,
                total,
            });
        }
        Snapshot {
            per_kind: per_kind(),
            cards,
        }
    }
}

#[cfg(not(feature = "coverage"))]
mod imp {
    use super::*;

    #[inline]
    pub fn reset() {}

    #[inline]
    pub fn record(_kind: HookKind, _card_id: CardDefId) {}

    #[inline]
    pub fn per_kind() -> KindCounts {
        [0; HookKind::COUNT]
    }

    #[inline]
    pub fn card_counts(_card_id: CardDefId) -> CardKindCounts {
        [0; HookKind::COUNT]
    }

    #[inline]
    pub fn card_total(_card_id: CardDefId) -> u32 {
        0
    }

    #[inline]
    pub fn snapshot() -> Snapshot {
        Snapshot {
            per_kind: [0; HookKind::COUNT],
            cards: Vec::new(),
        }
    }
}

/// One card's activation counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardCoverage {
    pub card_id: CardDefId,
    /// Counts in [`HookKind::ALL`] order.
    pub counts: CardKindCounts,
    pub total: u32,
}

impl CardCoverage {
    #[inline]
    pub fn count(&self, kind: HookKind) -> u32 {
        self.counts[kind.index()]
    }
}

/// Point-in-time copy of the counters.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    /// Aggregate activation events per hook kind.
    pub per_kind: KindCounts,
    /// Cards with at least one activation, sorted by `card_id`.
    pub cards: Vec<CardCoverage>,
}

impl Snapshot {
    /// Number of distinct activated cards.
    pub fn activated_cards(&self) -> usize {
        self.cards.len()
    }
}

/// Clear all counters. No-op without the `coverage` feature.
#[inline]
pub fn reset() {
    imp::reset();
}

/// Record one activation of `card_id`'s script at `kind`.
///
/// Callers are responsible for filtering to scripted cards
/// (`card_def(card_id).script != 0`); `standard.rs` does this at each wrapper.
#[inline]
pub fn record(kind: HookKind, card_id: CardDefId) {
    imp::record(kind, card_id);
}

/// Aggregate activation events per hook kind.
#[inline]
pub fn per_kind() -> KindCounts {
    imp::per_kind()
}

/// Per-kind activation counts for one card.
#[inline]
pub fn card_counts(card_id: CardDefId) -> CardKindCounts {
    imp::card_counts(card_id)
}

/// Total activation events for one card (sum over hook kinds).
#[inline]
pub fn card_total(card_id: CardDefId) -> u32 {
    imp::card_total(card_id)
}

/// Point-in-time snapshot of all non-zero card counters.
#[inline]
pub fn snapshot() -> Snapshot {
    imp::snapshot()
}

/// All card ids in the Standard pool that carry a script (`script != 0`),
/// in ascending id order.
///
/// Requires `init_standard()` to have registered the card database first.
pub fn scripted_card_ids() -> Vec<CardDefId> {
    let mut ids = Vec::new();
    for id in 0..crate::generated_cards::NUM_STANDARD_CARDS as CardDefId {
        if ct_core::cards::card_def(id).script != 0 {
            ids.push(id);
        }
    }
    ids
}

/// Scripted cards with at least one recorded activation, ascending by id.
pub fn activated_scripted_card_ids() -> Vec<CardDefId> {
    scripted_card_ids()
        .into_iter()
        .filter(|&id| card_total(id) > 0)
        .collect()
}

/// Scripted cards that have never recorded an activation, ascending by id.
pub fn never_activated_scripted_card_ids() -> Vec<CardDefId> {
    scripted_card_ids()
        .into_iter()
        .filter(|&id| card_total(id) == 0)
        .collect()
}

/// Summary counts over the scripted pool.
#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub scripted_total: usize,
    pub activated: usize,
    pub never: usize,
    /// Aggregate events per hook kind.
    pub per_kind: KindCounts,
    /// Distinct scripted cards activated per hook kind.
    pub per_kind_cards: [usize; HookKind::COUNT],
    /// Total activation events across all cards (including any non-scripted
    /// ids, which should be zero when the wrapper guard is correct).
    pub total_events: u64,
}

/// Build a [`Summary`] over the scripted pool.
///
/// Requires `init_standard()` to have registered the card database first.
pub fn summary() -> Summary {
    let scripted = scripted_card_ids();
    let snap = snapshot();
    let per_kind = snap.per_kind;
    let mut per_kind_cards = [0usize; HookKind::COUNT];
    let mut activated = 0usize;
    for id in &scripted {
        if card_total(*id) > 0 {
            activated += 1;
        }
        let counts = card_counts(*id);
        for (kind_idx, &c) in counts.iter().enumerate() {
            if c > 0 {
                per_kind_cards[kind_idx] += 1;
            }
        }
    }
    let total_events = snap.cards.iter().map(|c| c.total as u64).sum();
    Summary {
        scripted_total: scripted.len(),
        activated,
        never: scripted.len().saturating_sub(activated),
        per_kind,
        per_kind_cards,
        total_events,
    }
}
