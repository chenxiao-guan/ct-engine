//! JSON-lines stdio driver for dual-engine differential testing against `twinleafgg/ptcg-server`.

use std::io::{self, BufRead, Write};

use ct_core::action::Action;
use ct_core::effect::query_max_hp;
use ct_core::state::{GameOutcome, GamePhase, GameState};
use ct_core::types::{CardDefId, DECK_SIZE, SlotRef};
use ct_sets::decks::lookup_print;
use ct_sets::init_standard;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(tag = "cmd")]
enum Cmd {
    #[serde(rename = "lookup")]
    Lookup { set: String, num: String },
    #[serde(rename = "new")]
    New {
        deck0: Vec<CardDefId>,
        deck1: Vec<CardDefId>,
        first_player: u8,
        seed: u64,
    },
    #[serde(rename = "step")]
    Step { action: Action },
    #[serde(rename = "quit")]
    Quit,
}

#[derive(Serialize)]
struct PlayerSnap {
    active_damage: u16,
    active_hp: u16,
    bench_count: usize,
    hand_len: usize,
    deck_len: usize,
    discard_len: usize,
    prizes_left: usize,
    first_prize: Option<u8>,
    first_bench: Option<u8>,
}

#[derive(Serialize)]
struct StateSnap {
    ok: bool,
    err: Option<String>,
    finished: bool,
    turn: u16,
    active_player: u8,
    winner: Option<u8>,
    pending: Option<String>,
    p0: PlayerSnap,
    p1: PlayerSnap,
}

fn snap_player(g: &GameState, p: u8) -> PlayerSnap {
    let pl = &g.players[p as usize];
    PlayerSnap {
        active_damage: pl.active.damage,
        active_hp: query_max_hp(g, p, SlotRef::Active),
        bench_count: pl.bench_count(),
        hand_len: pl.hand.len(),
        deck_len: pl.deck.len(),
        discard_len: pl.discard.len(),
        prizes_left: pl.prizes_left(),
        first_prize: pl.prizes.iter().position(|pr| pr.card.is_some()).map(|i| i as u8),
        first_bench: pl.bench.iter().position(|b| !b.is_empty()).map(|i| i as u8),
    }
}

fn make_snap(g: &GameState, err: Option<String>) -> StateSnap {
    let winner = match g.winner {
        Some(GameOutcome::Winner(w)) => Some(w),
        _ => None,
    };
    StateSnap {
        ok: err.is_none(),
        err,
        finished: g.phase == GamePhase::Finished,
        turn: g.turn,
        active_player: g.active_player,
        winner,
        pending: g.pending.top().map(|s| format!("{:?}", s)),
        p0: snap_player(g, 0),
        p1: snap_player(g, 1),
    }
}

fn main() {
    init_standard();
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut game: Option<GameState> = None;

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        let cmd: Cmd = match serde_json::from_str(&line) {
            Ok(c) => c,
            Err(e) => {
                let _ = writeln!(out, "{{\"ok\":false,\"err\":{:?}}}", e.to_string());
                let _ = out.flush();
                continue;
            }
        };
        match cmd {
            Cmd::Lookup { set, num } => {
                let id = lookup_print(&set, &num);
                let _ = writeln!(out, "{{\"id\":{}}}", serde_json::to_string(&id).unwrap());
            }
            Cmd::New {
                deck0,
                deck1,
                first_player,
                seed,
            } => {
                if deck0.len() != DECK_SIZE || deck1.len() != DECK_SIZE {
                    let _ = writeln!(out, "{{\"ok\":false,\"err\":\"deck must be 60 cards\"}}");
                } else {
                    let mut d0 = [0u16; DECK_SIZE];
                    let mut d1 = [0u16; DECK_SIZE];
                    d0.copy_from_slice(&deck0);
                    d1.copy_from_slice(&deck1);
                    let g = GameState::new_with_fixed_order(d0, d1, first_player, seed);
                    let s = make_snap(&g, None);
                    game = Some(g);
                    let _ = writeln!(out, "{}", serde_json::to_string(&s).unwrap());
                }
            }
            Cmd::Step { action } => {
                if let Some(g) = game.as_mut() {
                    let res = g.step(action);
                    let err = res.err().map(|s| s.to_string());
                    let s = make_snap(g, err);
                    let _ = writeln!(out, "{}", serde_json::to_string(&s).unwrap());
                } else {
                    let _ = writeln!(out, "{{\"ok\":false,\"err\":\"no active game\"}}");
                }
            }
            Cmd::Quit => break,
        }
        let _ = out.flush();
    }
}
