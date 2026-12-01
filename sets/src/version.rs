//! Engine + ruleset identity for deterministic replay compatibility checks.
//!
//! `ct-core` hashes the registered card database and core ruleset revision.
//! `ct-sets` additionally mixes `SCRIPT_REVISION`, which MUST be bumped
//! whenever a card script's observable behaviour changes.

use ct_core::rules::{base_rule_hash, hash_hex, mix, mix_str};

/// Bump on any script semantic change (not required for data-only edits).
pub const SCRIPT_REVISION: u32 = 21;

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Canonical rule hash exposed to replays, `CT-Bench`, and Python.
pub fn rule_hash() -> u64 {
    crate::init_standard();
    let mut h = base_rule_hash();
    mix(&mut h, SCRIPT_REVISION as u64);
    mix_str(&mut h, ENGINE_VERSION);
    mix_str(&mut h, "ct-sets-standard");
    h
}

pub fn rule_hash_hex() -> String {
    hash_hex(rule_hash())
}

/// Parse a replay header hash.
pub fn parse_rule_hash(s: &str) -> Option<u64> {
    ct_core::rules::parse_hash_hex(s)
}
