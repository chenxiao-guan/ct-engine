//! Deterministic, rule-hash-locked replay format and endgame scenario snapshots.
//!
//! Replays are pure JSON: they contain the initial `GameState` (so the RNG
//! stream, hidden deck order and prize layout are exact), the 60-card decks,
//! a ruleset hash, and one action index per step with a post-step state digest.
//! `verify()` re-simulates the whole game and rejects any divergence, illegal
//! action, or rule-hash mismatch. No model or Python dependency is involved.

use serde::{Deserialize, Serialize};

use ct_core::action::Action;
use ct_core::rules::{REPLAY_FORMAT, SCENARIO_FORMAT, digest_bytes, hash_hex};
use ct_core::state::{GameOutcome, GameState};
use ct_core::types::{CardDefId, DECK_SIZE, PlayerId};

use crate::version::{ENGINE_VERSION, parse_rule_hash, rule_hash_hex};

/// One recorded action plus the digest of the state immediately afterwards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayStep {
    pub action: u16,
    pub player: u8,
    pub turn: u16,
    pub state_digest: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayResult {
    pub winner: Option<u8>,
    pub draw: bool,
    pub sudden_death: bool,
    pub turns: u16,
    pub steps: usize,
}

impl ReplayResult {
    pub fn from_state(state: &GameState, steps: usize) -> Self {
        Self {
            winner: match state.winner {
                Some(GameOutcome::Winner(p)) => Some(p),
                _ => None,
            },
            draw: matches!(state.winner, Some(GameOutcome::Draw)),
            sudden_death: matches!(state.winner, Some(GameOutcome::SuddenDeathNeeded)),
            turns: state.turn,
            steps,
        }
    }
}

/// Portable, deterministic replay document.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Replay {
    pub format: String,
    pub rule_hash: String,
    pub engine_version: String,
    pub seed: u64,
    pub deck0: Vec<CardDefId>,
    pub deck1: Vec<CardDefId>,
    pub initial_state: GameState,
    pub steps: Vec<ReplayStep>,
    pub result: Option<ReplayResult>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplayError {
    Format(String),
    RuleHash { expected: String, actual: String },
    IllegalAction { step: usize, reason: String },
    Divergence { step: usize, expected: String, actual: String },
    ActingPlayer { step: usize, expected: u8, actual: Option<u8> },
    Turn { step: usize, expected: u16, actual: u16 },
    Invariant { step: usize, reason: String },
}

impl core::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ReplayError::Format(s) => write!(f, "unsupported replay format: {s}"),
            ReplayError::RuleHash { expected, actual } => write!(
                f,
                "rule_hash mismatch: replay was recorded with {expected}, current engine is {actual}"
            ),
            ReplayError::IllegalAction { step, reason } => {
                write!(f, "step {step}: illegal action: {reason}")
            }
            ReplayError::Divergence {
                step,
                expected,
                actual,
            } => write!(f, "step {step}: state digest mismatch {expected} != {actual}"),
            ReplayError::ActingPlayer {
                step,
                expected,
                actual,
            } => write!(
                f,
                "step {step}: expected player {expected}, got {actual:?}"
            ),
            ReplayError::Turn {
                step,
                expected,
                actual,
            } => write!(f, "step {step}: expected turn {expected}, got {actual}"),
            ReplayError::Invariant { step, reason } => {
                write!(f, "step {step}: invariant violation: {reason}")
            }
        }
    }
}

impl std::error::Error for ReplayError {}

/// Stable digest of a complete `GameState` (including RNG + hidden zones).
pub fn state_digest(state: &GameState) -> String {
    match state.to_json() {
        Ok(json) => hash_hex(digest_bytes(json.as_bytes())),
        Err(_) => String::from("0000000000000000"),
    }
}

#[derive(Clone, Debug)]
pub struct ReplayVerification {
    pub steps: usize,
    pub final_state: GameState,
    pub result: ReplayResult,
}

impl Replay {
    /// Start a replay from a freshly dealt game (setup actions included).
    pub fn start(
        deck0: [CardDefId; DECK_SIZE],
        deck1: [CardDefId; DECK_SIZE],
        seed: u64,
    ) -> Self {
        crate::init_standard();
        let state = GameState::new(deck0, deck1, seed);
        Self {
            format: REPLAY_FORMAT.to_string(),
            rule_hash: rule_hash_hex(),
            engine_version: ENGINE_VERSION.to_string(),
            seed,
            deck0: deck0.to_vec(),
            deck1: deck1.to_vec(),
            initial_state: state,
            steps: Vec::new(),
            result: None,
        }
    }

    /// Start from an existing state (endgame / scenario replay). `seed` is the
    /// original deal seed for provenance only; determinism comes from the state.
    pub fn from_state(state: GameState, deck0: [CardDefId; DECK_SIZE], deck1: [CardDefId; DECK_SIZE], seed: u64) -> Self {
        crate::init_standard();
        Self {
            format: REPLAY_FORMAT.to_string(),
            rule_hash: rule_hash_hex(),
            engine_version: ENGINE_VERSION.to_string(),
            seed,
            deck0: deck0.to_vec(),
            deck1: deck1.to_vec(),
            initial_state: state,
            steps: Vec::new(),
            result: None,
        }
    }

    pub fn record(&mut self, before: &GameState, after: &GameState, action: Action) {
        let player = before.acting_player().unwrap_or(0);
        self.steps.push(ReplayStep {
            action: action.encode() as u16,
            player,
            turn: before.turn,
            state_digest: state_digest(after),
        });
        self.result = Some(ReplayResult::from_state(after, self.steps.len()));
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }

    /// Verify ruleset identity, then replay and check every digest + invariant.
    pub fn verify(&self) -> Result<ReplayVerification, ReplayError> {
        if self.format != REPLAY_FORMAT {
            return Err(ReplayError::Format(self.format.clone()));
        }
        let expected_hash = rule_hash_hex();
        let parsed = parse_rule_hash(&self.rule_hash)
            .ok_or_else(|| ReplayError::Format(format!("bad rule_hash '{}'", self.rule_hash)))?;
        let current = parse_rule_hash(&expected_hash).unwrap_or(0);
        if parsed != current {
            return Err(ReplayError::RuleHash {
                expected: self.rule_hash.clone(),
                actual: expected_hash,
            });
        }
        ct_core::check_invariants(&self.initial_state)
            .map_err(|reason| ReplayError::Invariant { step: 0, reason })?;
        let mut state = self.initial_state.clone();
        // The initial digest is implicit: verify each post-action digest.
        for (i, step) in self.steps.iter().enumerate() {
            if state.is_over() {
                return Err(ReplayError::IllegalAction {
                    step: i,
                    reason: "game already over".to_string(),
                });
            }
            let actual_player = state.acting_player();
            if actual_player != Some(step.player) {
                return Err(ReplayError::ActingPlayer {
                    step: i,
                    expected: step.player,
                    actual: actual_player,
                });
            }
            if state.turn != step.turn {
                return Err(ReplayError::Turn {
                    step: i,
                    expected: step.turn,
                    actual: state.turn,
                });
            }
            let action = Action::decode(step.action as usize).ok_or_else(|| {
                ReplayError::IllegalAction {
                    step: i,
                    reason: format!("action index {} out of range", step.action),
                }
            })?;
            if !state.legal_mask()[action.encode()] {
                return Err(ReplayError::IllegalAction {
                    step: i,
                    reason: format!("action {action:?} is not legal"),
                });
            }
            if let Err(e) = state.step(action) {
                return Err(ReplayError::IllegalAction {
                    step: i,
                    reason: e.to_string(),
                });
            }
            if let Err(e) = ct_core::check_invariants(&state) {
                return Err(ReplayError::Invariant { step: i, reason: e });
            }
            let actual = state_digest(&state);
            if actual != step.state_digest {
                return Err(ReplayError::Divergence {
                    step: i,
                    expected: step.state_digest.clone(),
                    actual,
                });
            }
        }
        let result = ReplayResult::from_state(&state, self.steps.len());
        if let Some(recorded) = self.result {
            if recorded != result {
                return Err(ReplayError::Divergence {
                    step: self.steps.len(),
                    expected: format!("{recorded:?}"),
                    actual: format!("{result:?}"),
                });
            }
        }
        Ok(ReplayVerification {
            steps: self.steps.len(),
            final_state: state,
            result,
        })
    }
}

/// Endgame snapshot used as the input of a `CT-Bench` case.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scenario {
    pub format: String,
    pub rule_hash: String,
    pub name: String,
    pub description: String,
    pub source: String,
    pub state: GameState,
    pub max_steps: u32,
}

impl Scenario {
    pub fn from_state(state: GameState, name: impl Into<String>, description: impl Into<String>) -> Self {
        crate::init_standard();
        Self {
            format: SCENARIO_FORMAT.to_string(),
            rule_hash: rule_hash_hex(),
            name: name.into(),
            description: description.into(),
            source: "ct-engine".to_string(),
            state,
            max_steps: 512,
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }

    pub fn check_hash(&self) -> Result<(), ReplayError> {
        if self.format != SCENARIO_FORMAT {
            return Err(ReplayError::Format(self.format.clone()));
        }
        let expected = rule_hash_hex();
        if self.rule_hash != expected {
            return Err(ReplayError::RuleHash {
                expected: self.rule_hash.clone(),
                actual: expected,
            });
        }
        ct_core::check_invariants(&self.state).map_err(|e| ReplayError::Invariant { step: 0, reason: e })
    }
}

pub fn actor_of(state: &GameState) -> Option<PlayerId> {
    state.acting_player()
}
