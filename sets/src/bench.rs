//! `CT-Bench`: model-independent endgame benchmark cases, replay scoring and
//! rule/tactical validation.
//!
//! A case is a deterministic `GameState` snapshot + a legal-action budget.
//! Any external AI can emit action indices; the scorer validates every action
//! against `legal_mask`, checks invariants after every step, and computes a
//! transparent objective-specific score. No neural network or training code is
//! involved.

use serde::{Deserialize, Serialize};

use ct_core::action::Action;
use ct_core::cards::card_def;
use ct_core::rules::BENCH_FORMAT;
use ct_core::state::{GameOutcome, GameState};
use ct_core::types::{PlayerId, SlotRef};

use crate::replay::{Replay, ReplayError, Scenario, state_digest};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Objective {
    /// Win the game from the snapshot.
    Win,
    /// Maximise (own prizes taken - opponent prizes taken).
    PrizeDifferential,
    /// Maximise damage dealt to the opponent's board.
    MaxDamage,
    /// Survive as many turns as possible, then maximise remaining HP.
    Survive,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BenchCase {
    pub format: String,
    pub id: String,
    pub name: String,
    pub description: String,
    pub hero_seat: u8,
    pub objective: Objective,
    pub scenario: Scenario,
    pub max_steps: u32,
    /// Optional golden line used by CI; may be empty for open cases.
    #[serde(default)]
    pub reference_actions: Vec<u16>,
    #[serde(default)]
    pub reference_score: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchScore {
    pub valid: bool,
    pub steps: usize,
    pub turns: u16,
    pub winner: Option<u8>,
    pub draw: bool,
    pub sudden_death: bool,
    pub hero_prizes_taken: u8,
    pub opp_prizes_taken: u8,
    pub damage_dealt: u32,
    pub damage_taken: u32,
    pub hero_board_hp: u32,
    pub score: i64,
}

#[derive(Clone, Debug)]
pub enum BenchError {
    Scenario(ReplayError),
    NoActions,
    StepLimit { limit: u32 },
    GameOver { step: usize },
    IllegalAction { step: usize, reason: String },
    Invariant { step: usize, reason: String },
    BadFormat(String),
}

impl core::fmt::Display for BenchError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            BenchError::Scenario(e) => write!(f, "invalid scenario: {e}"),
            BenchError::NoActions => write!(f, "case contains no reference actions"),
            BenchError::StepLimit { limit } => write!(f, "exceeded max_steps ({limit})"),
            BenchError::GameOver { step } => write!(f, "action submitted at step {step} after game over"),
            BenchError::IllegalAction { step, reason } => {
                write!(f, "step {step}: illegal action: {reason}")
            }
            BenchError::Invariant { step, reason } => {
                write!(f, "step {step}: invariant violation: {reason}")
            }
            BenchError::BadFormat(s) => write!(f, "bad case format: {s}"),
        }
    }
}

impl std::error::Error for BenchError {}

fn board_damage(state: &GameState, owner: PlayerId) -> u32 {
    let mut total = 0u32;
    for s in 0..9u8 {
        if let Some(sref) = SlotRef::from_index(s as usize) {
            let slot = match sref {
                SlotRef::Active => &state.players[owner as usize].active,
                SlotRef::Bench(i) => &state.players[owner as usize].bench[i as usize],
            };
            if !slot.is_empty() {
                total += slot.damage as u32;
            }
        }
    }
    total
}

fn board_hp(state: &GameState, owner: PlayerId) -> u32 {
    let mut total = 0u32;
    for s in 0..9u8 {
        if let Some(sref) = SlotRef::from_index(s as usize) {
            let slot = match sref {
                SlotRef::Active => &state.players[owner as usize].active,
                SlotRef::Bench(i) => &state.players[owner as usize].bench[i as usize],
            };
            if let Some(top) = slot.top_card() {
                let max_hp = ct_core::effect::query_max_hp(state, owner, sref) as u32;
                let dmg = state.cards.get(top as usize).map(|_| slot.damage as u32).unwrap_or(0);
                total += max_hp.saturating_sub(dmg.min(max_hp));
            }
        }
    }
    total
}

impl BenchCase {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        description: impl Into<String>,
        hero_seat: u8,
        objective: Objective,
        scenario: Scenario,
        max_steps: u32,
    ) -> Self {
        Self {
            format: BENCH_FORMAT.to_string(),
            id: id.into(),
            name: name.into(),
            description: description.into(),
            hero_seat,
            objective,
            scenario,
            max_steps,
            reference_actions: Vec::new(),
            reference_score: None,
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }

    /// Validate ruleset identity and the snapshot itself.
    pub fn validate(&self) -> Result<(), BenchError> {
        if self.format != BENCH_FORMAT {
            return Err(BenchError::BadFormat(self.format.clone()));
        }
        if self.hero_seat > 1 {
            return Err(BenchError::BadFormat("hero_seat must be 0 or 1".into()));
        }
        self.scenario.check_hash().map_err(BenchError::Scenario)
    }

    /// Score an externally supplied action sequence. Stops exactly when the
    /// sequence ends or the game ends; trailing actions after game over are an
    /// error so a harness bug cannot silently be ignored.
    pub fn evaluate(&self, actions: &[u16]) -> Result<BenchScore, BenchError> {
        self.validate()?;
        let mut state = self.scenario.state.clone();
        let hero = self.hero_seat;
        let opp = 1 - hero;
        let hero_prizes_start = state.players[hero as usize].prizes_left();
        let opp_prizes_start = state.players[opp as usize].prizes_left();
        let opp_damage_start = board_damage(&state, opp);
        let hero_damage_start = board_damage(&state, hero);

        for (i, &encoded) in actions.iter().enumerate() {
            if i as u32 >= self.max_steps {
                return Err(BenchError::StepLimit {
                    limit: self.max_steps,
                });
            }
            if state.is_over() {
                return Err(BenchError::GameOver { step: i });
            }
            let action = Action::decode(encoded as usize).ok_or_else(|| BenchError::IllegalAction {
                step: i,
                reason: format!("action index {encoded} out of range"),
            })?;
            if !state.legal_mask()[action.encode()] {
                return Err(BenchError::IllegalAction {
                    step: i,
                    reason: format!("action {action:?} is not legal for {:?}", state.acting_player()),
                });
            }
            state.step(action).map_err(|e| BenchError::IllegalAction {
                step: i,
                reason: e.to_string(),
            })?;
            ct_core::check_invariants(&state).map_err(|e| BenchError::Invariant { step: i, reason: e })?;
        }

        let winner = match state.winner {
            Some(GameOutcome::Winner(p)) => Some(p),
            _ => None,
        };
        let draw = matches!(state.winner, Some(GameOutcome::Draw));
        let sudden_death = matches!(state.winner, Some(GameOutcome::SuddenDeathNeeded));
        let hero_prizes_taken = hero_prizes_start.saturating_sub(state.players[hero as usize].prizes_left());
        let opp_prizes_taken = opp_prizes_start.saturating_sub(state.players[opp as usize].prizes_left());
        let opp_damage = board_damage(&state, opp);
        let hero_damage = board_damage(&state, hero);
        let damage_dealt = opp_damage.saturating_sub(opp_damage_start);
        let damage_taken = hero_damage.saturating_sub(hero_damage_start);
        let hero_board_hp = board_hp(&state, hero);

        let mut score = match self.objective {
            Objective::Win => match winner {
                Some(p) if p == hero => 10_000,
                Some(_) => -10_000,
                None => 0,
            },
            Objective::PrizeDifferential => {
                (hero_prizes_taken as i64 - opp_prizes_taken as i64) * 1_000
            }
            Objective::MaxDamage => damage_dealt as i64,
            Objective::Survive => (state.turn as i64) * 100 + hero_board_hp as i64,
        };
        if winner == Some(hero) {
            score += 500;
        } else if winner == Some(opp) {
            score -= 500;
        }
        if draw {
            score += 0;
        }
        if sudden_death {
            score += 10;
        }
        Ok(BenchScore {
            valid: true,
            steps: actions.len(),
            turns: state.turn,
            winner,
            draw,
            sudden_death,
            hero_prizes_taken: hero_prizes_taken as u8,
            opp_prizes_taken: opp_prizes_taken as u8,
            damage_dealt,
            damage_taken,
            hero_board_hp,
            score,
        })
    }

    /// Build a replay from the scenario + an action sequence and verify it.
    pub fn to_verified_replay(&self, actions: &[u16]) -> Result<Replay, BenchError> {
        self.validate()?;
        let mut state = self.scenario.state.clone();
        let mut replay = Replay::from_state(
            state.clone(),
            vec![0u16; 60].try_into().unwrap_or([0u16; 60]),
            vec![0u16; 60].try_into().unwrap_or([0u16; 60]),
            0,
        );
        for (i, &encoded) in actions.iter().enumerate() {
            if state.is_over() {
                return Err(BenchError::GameOver { step: i });
            }
            let action = Action::decode(encoded as usize).ok_or_else(|| BenchError::IllegalAction {
                step: i,
                reason: format!("action index {encoded} out of range"),
            })?;
            if !state.legal_mask()[action.encode()] {
                return Err(BenchError::IllegalAction {
                    step: i,
                    reason: format!("action {action:?} is not legal"),
                });
            }
            let before = state.clone();
            state.step(action).map_err(|e| BenchError::IllegalAction {
                step: i,
                reason: e.to_string(),
            })?;
            replay.record(&before, &state, action);
        }
        replay.verify().map_err(|e| BenchError::Scenario(e))?;
        Ok(replay)
    }

    /// Copy of the scenario state, for an external agent to drive.
    pub fn initial_state(&self) -> GameState {
        self.scenario.state.clone()
    }

    pub fn digest(&self) -> String {
        state_digest(&self.scenario.state)
    }
}

/// Load every `*.json` case from a directory, sorted by filename.
pub fn load_cases(dir: &std::path::Path) -> Result<Vec<BenchCase>, String> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("read {}: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    paths.sort();
    let mut cases = Vec::new();
    for p in paths {
        let text = std::fs::read_to_string(&p).map_err(|e| format!("read {}: {e}", p.display()))?;
        let case = BenchCase::from_json(&text).map_err(|e| format!("parse {}: {e}", p.display()))?;
        case.validate().map_err(|e| format!("{}: {e}", p.display()))?;
        cases.push(case);
    }
    Ok(cases)
}

/// Human-readable card name for CLI reports.
pub fn card_name(id: ct_core::types::CardDefId) -> &'static str {
    card_def(id).name
}
