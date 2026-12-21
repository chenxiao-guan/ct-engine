//! Stable ruleset identity for deterministic replays and `CT-Bench` scoring.
//!
//! `base_rule_hash()` is a deterministic FNV-1a digest over the registered card
//! database (identity, stats, attacks, flags and script IDs) plus the engine
//! ruleset revision. `ct-sets` mixes its own script revision into the final
//! hash exposed as `ct_sets::rule_hash()`.
//!
//! The hash is intentionally conservative: changing card data, attack data or
//! the *ID* a script is bound to changes the hash. Function-body-only script
//! changes cannot be hashed automatically, so `SCRIPT_REVISION` in `ct-sets`
//! must be bumped whenever script semantics change.

use std::sync::OnceLock;

use crate::cards::{AttackExtra, CardDef, all_card_defs};
use crate::types::{CardKind, EnergyType, PlayerId, Stage, TrainerKind};

/// Semantic version of the core ruleset. Bump whenever a rules behaviour change
/// invalidates previously recorded replays even though card data is unchanged.
pub const RULESET_VERSION: u32 = 7;

/// On-disk replay format identifier.
pub const REPLAY_FORMAT: &str = "ct-replay/1";
/// On-disk benchmark scenario format identifier.
pub const SCENARIO_FORMAT: &str = "ct-scenario/1";
/// On-disk benchmark case format identifier.
pub const BENCH_FORMAT: &str = "ct-bench/1";

/// Mix one word into an FNV-1a stream.
#[inline]
pub fn mix(h: &mut u64, v: u64) {
    *h ^= v;
    *h = h.wrapping_mul(0x0000_0100_0000_01b3);
}

#[inline]
pub fn mix_str(h: &mut u64, s: &str) {
    for b in s.as_bytes() {
        mix(h, *b as u64);
    }
    mix(h, 0xff);
}

#[inline]
fn kind_tag(k: CardKind) -> u64 {
    match k {
        CardKind::Pokemon => 1,
        CardKind::Trainer => 2,
        CardKind::Energy => 3,
    }
}

#[inline]
fn trainer_tag(k: Option<TrainerKind>) -> u64 {
    match k {
        None => 0,
        Some(TrainerKind::Item) => 1,
        Some(TrainerKind::Supporter) => 2,
        Some(TrainerKind::Stadium) => 3,
        Some(TrainerKind::Tool) => 4,
    }
}

#[inline]
fn stage_tag(s: Stage) -> u64 {
    match s {
        Stage::Basic => 1,
        Stage::Stage1 => 2,
        Stage::Stage2 => 3,
    }
}

#[inline]
fn energy_tag(e: EnergyType) -> u64 {
    e.idx() as u64
}

#[inline]
fn extra_tag(e: AttackExtra) -> u64 {
    match e {
        AttackExtra::None => 0,
        AttackExtra::ApplyCondition(c) => 1 + c as u64,
        AttackExtra::CoinFlipCondition(c) => 100 + c as u64,
        AttackExtra::CoinFlipBonusDamage(d) => 200 + d as u64,
        AttackExtra::CoinFlipOrNothing => 300,
        AttackExtra::MultiCoinDamage { flips, per_heads } => 400 + (flips as u64) * 1000 + per_heads as u64,
        AttackExtra::FlipUntilTailsDamage(d) => 500 + d as u64,
        AttackExtra::SelfRecoil(d) => 600 + d as u64,
        AttackExtra::HealSelf(d) => 700 + d as u64,
        AttackExtra::DrawCards(n) => 800 + n as u64,
        AttackExtra::DiscardSelfEnergy(n) => 900 + n as u64,
        AttackExtra::SnipeBenchDamage(d) => 1000 + d as u64,
        AttackExtra::SnipeBenchCounters(n) => 1100 + n as u64,
        AttackExtra::SelfDamageReductionNextTurn(d) => 1200 + d as u64,
        AttackExtra::CannotRetreatNextTurn => 1300,
        AttackExtra::CannotAttackNextTurn => 1400,
        AttackExtra::BonusPerSelfEnergy(d) => 1500 + d as u64,
        AttackExtra::BonusPerBothEnergy(d) => 1600 + d as u64,
        AttackExtra::BonusPerOwnBench(d) => 1700 + d as u64,
        AttackExtra::BonusPerOppBench(d) => 1800 + d as u64,
        AttackExtra::BonusPerSelfDamageCounter(d) => 1900 + d as u64,
        AttackExtra::BonusPerOppDamageCounter(d) => 2000 + d as u64,
        AttackExtra::BonusPerOppPrizeTaken(d) => 2100 + d as u64,
        AttackExtra::MillOpponentDeck(n) => 2200 + n as u64,
        AttackExtra::SwitchSelfAfterAttack => 2300,
    }
}

/// Hash a single `CardDef` into the stream (stable across runs/platforms).
pub fn hash_card(h: &mut u64, d: &CardDef) {
    mix(h, d.id as u64);
    mix(h, d.name_id as u64);
    mix_str(h, d.name);
    mix(h, kind_tag(d.kind));
    mix(h, trainer_tag(d.trainer_kind));
    mix(h, stage_tag(d.stage));
    mix(h, d.evolves_from.map(|v| v as u64 + 1).unwrap_or(0));
    mix(h, energy_tag(d.energy_type));
    mix(h, d.hp as u64);
    mix(h, d.weakness.map(|w| energy_tag(w) + 1).unwrap_or(0));
    mix(
        h,
        d.resistance
            .map(|(t, v)| (energy_tag(t) + 1) * 1000 + v as u64)
            .unwrap_or(0),
    );
    mix(h, d.retreat_cost as u64);
    mix(h, d.prize_value as u64);
    mix(h, d.flags.0);
    mix(h, d.listens.0 as u64);
    mix(h, d.zones.0 as u64);
    mix(h, d.script as u64);
    mix(h, d.attacks.len() as u64);
    for a in d.attacks {
        mix_str(h, a.name);
        mix(h, a.cost.len() as u64);
        for c in a.cost {
            mix(h, energy_tag(*c));
        }
        mix(h, a.damage as u64);
        mix(h, a.is_gx as u64);
        mix(h, extra_tag(a.extra));
    }
}

/// Deterministic digest of the currently registered card database + ruleset.
///
/// Call `ct_sets::init_standard()` (or `ct_core::register_card_db`) before the
/// first use so the digest covers the intended database; the result is cached.
pub fn base_rule_hash() -> u64 {
    static HASH: OnceLock<u64> = OnceLock::new();
    *HASH.get_or_init(|| {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        mix_str(&mut h, "ct-engine");
        mix(&mut h, RULESET_VERSION as u64);
        let db = all_card_defs();
        mix(&mut h, db.len() as u64);
        for card in db {
            hash_card(&mut h, card);
        }
        h
    })
}

/// Convenience helper for platform-independent state digests used by replays.
pub fn digest_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        mix(&mut h, *b as u64);
    }
    h
}

/// Readable hex form, used in replay headers and benchmark cases.
pub fn hash_hex(h: u64) -> String {
    format!("{h:016x}")
}

/// Parse a `hash_hex` value.
pub fn parse_hash_hex(s: &str) -> Option<u64> {
    u64::from_str_radix(s.trim(), 16).ok()
}

/// `PlayerId` is 0/1; exposed here so replay modules share one canonical type.
#[inline]
pub fn actor_tag(p: PlayerId) -> u64 {
    p as u64
}
