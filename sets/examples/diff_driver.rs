//! JSON-lines stdio driver for dual-engine differential testing against `twinleafgg/ptcg-server`.
//! Supports both full-game synchronized play (`new` + `step`) and per-card semantic oracle
//! board setups (`card_info` + `setup_board` + `step_and_drain`).

use std::io::{self, BufRead, Write};

use ct_core::action::Action;
use ct_core::cards::{CARD_FIRE_ENERGY, card_def};
use ct_core::effect::query_max_hp;
use ct_core::pending::PendingStack;
use ct_core::rng::Rng;
use ct_core::state::{CardInst, GameOutcome, GamePhase, GameState, PlayerState, PokemonSlot, PrizeSlot};
use ct_core::types::{CardDefId, CardFlags, CardInstId, DECK_SIZE, PRIZE_COUNT, SlotRef, TOTAL_CARDS};
use ct_sets::decks::lookup_print;
use ct_sets::init_standard;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct SlotSetup {
    card: CardDefId,
    #[serde(default)]
    energies: Vec<CardDefId>,
    #[serde(default)]
    damage: u16,
    #[serde(default)]
    tool: Option<CardDefId>,
}

#[derive(Deserialize)]
struct PlayerSetup {
    active: SlotSetup,
    #[serde(default)]
    bench: Vec<SlotSetup>,
    #[serde(default)]
    hand: Vec<CardDefId>,
    #[serde(default)]
    deck: Vec<CardDefId>,
    #[serde(default)]
    discard: Vec<CardDefId>,
    #[serde(default)]
    prizes: Vec<CardDefId>,
}

#[derive(Deserialize)]
#[serde(tag = "cmd")]
enum Cmd {
    #[serde(rename = "lookup")]
    Lookup { set: String, num: String },
    #[serde(rename = "card_info")]
    CardInfo { set: String, num: String },
    #[serde(rename = "new")]
    New {
        deck0: Vec<CardDefId>,
        deck1: Vec<CardDefId>,
        first_player: u8,
        seed: u64,
    },
    #[serde(rename = "setup_board")]
    SetupBoard {
        p0: PlayerSetup,
        p1: PlayerSetup,
        turn: u16,
        active_player: u8,
        #[serde(default)]
        stadium: Option<CardDefId>,
        #[serde(default = "default_seed")]
        seed: u64,
    },
    #[serde(rename = "step")]
    Step { action: Action },
    #[serde(rename = "step_and_drain")]
    StepAndDrain { action: Action },
    #[serde(rename = "quit")]
    Quit,
}

fn default_seed() -> u64 {
    12345
}

#[derive(Serialize)]
struct AttackInfo {
    name: String,
    damage: u16,
    cost_len: usize,
}

#[derive(Serialize)]
struct CardInfoSnap {
    id: Option<CardDefId>,
    name: Option<String>,
    kind: Option<String>,
    trainer_kind: Option<String>,
    stage: Option<String>,
    hp: u16,
    script: u16,
    has_active_ability: bool,
    is_fossil: bool,
    attacks: Vec<AttackInfo>,
}

#[derive(Serialize)]
struct PlayerSnap {
    active_card_id: Option<CardDefId>,
    active_damage: u16,
    active_hp: u16,
    active_conditions: u8,
    active_energies: usize,
    active_tools: usize,
    bench_count: usize,
    bench_damages: Vec<u16>,
    hand_len: usize,
    deck_len: usize,
    discard_len: usize,
    playing_trainer: bool,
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
    stadium_id: Option<CardDefId>,
    drained_steps: u32,
    p0: PlayerSnap,
    p1: PlayerSnap,
}

fn snap_player(g: &GameState, p: u8) -> PlayerSnap {
    let pl = &g.players[p as usize];
    let active_card_id = pl.active.top_card().map(|c| g.cards[c as usize].def_id);
    let mut bench_damages = Vec::new();
    for b in &pl.bench {
        if !b.is_empty() {
            bench_damages.push(b.damage);
        }
    }
    PlayerSnap {
        active_card_id,
        active_damage: pl.active.damage,
        active_hp: query_max_hp(g, p, SlotRef::Active),
        active_conditions: pl.active.conditions.0,
        active_energies: pl.active.energies.len(),
        active_tools: pl.active.tools.len(),
        bench_count: pl.bench_count(),
        bench_damages,
        hand_len: pl.hand.len(),
        deck_len: pl.deck.len(),
        discard_len: pl.discard.len(),
        playing_trainer: pl.playing_trainer.is_some(),
        prizes_left: pl.prizes_left(),
        first_prize: pl.prizes.iter().position(|pr| pr.card.is_some()).map(|i| i as u8),
        first_bench: pl.bench.iter().position(|b| !b.is_empty()).map(|i| i as u8),
    }
}

fn make_snap(g: &GameState, err: Option<String>, drained_steps: u32) -> StateSnap {
    let winner = match g.winner {
        Some(GameOutcome::Winner(w)) => Some(w),
        _ => None,
    };
    let stadium_id = g.stadium.map(|(cid, _)| g.cards[cid as usize].def_id);
    StateSnap {
        ok: err.is_none(),
        err,
        finished: g.phase == GamePhase::Finished,
        turn: g.turn,
        active_player: g.active_player,
        winner,
        pending: g.pending.top().map(|s| format!("{:?}", s)),
        stadium_id,
        drained_steps,
        p0: snap_player(g, 0),
        p1: snap_player(g, 1),
    }
}

fn build_board(
    p0_cfg: PlayerSetup,
    p1_cfg: PlayerSetup,
    turn: u16,
    active_player: u8,
    stadium_def: Option<CardDefId>,
    seed: u64,
) -> Result<GameState, String> {
    let mut cards = [CardInst { def_id: CARD_FIRE_ENERGY, owner: 0 }; TOTAL_CARDS];
    let mut players = [PlayerState::new(), PlayerState::new()];
    let mut stadium = None;

    let alloc_card = |p_idx: usize,
                      cursor: &mut usize,
                      cards: &mut [CardInst; TOTAL_CARDS],
                      def_id: CardDefId|
     -> Result<CardInstId, String> {
        if *cursor >= DECK_SIZE {
            return Err(format!("player {p_idx} exceeds 60 cards"));
        }
        let cid = (p_idx * DECK_SIZE + *cursor) as CardInstId;
        cards[cid as usize] = CardInst {
            def_id,
            owner: p_idx as u8,
        };
        *cursor += 1;
        Ok(cid)
    };

    let setup_player = |p_idx: usize,
                        cfg: PlayerSetup,
                        cards: &mut [CardInst; TOTAL_CARDS],
                        pl: &mut PlayerState,
                        stadium_slot: &mut Option<(CardInstId, u8)>|
     -> Result<(), String> {
        let mut cursor = 0usize;

        // Optional stadium owned by P0
        if p_idx == 0 {
            if let Some(st_def) = stadium_def {
                let cid = alloc_card(p_idx, &mut cursor, cards, st_def)?;
                *stadium_slot = Some((cid, 0));
            }
        }

        // Active & Bench helper
        let fill_slot = |slot_cfg: SlotSetup,
                         cursor: &mut usize,
                         cards: &mut [CardInst; TOTAL_CARDS]|
         -> Result<PokemonSlot, String> {
            let mut slot = PokemonSlot::empty();
            let cid = alloc_card(p_idx, cursor, cards, slot_cfg.card)?;
            slot.pokemon_stack.push(cid);
            for e in slot_cfg.energies {
                let ec = alloc_card(p_idx, cursor, cards, e)?;
                slot.energies.push(ec);
            }
            if let Some(t) = slot_cfg.tool {
                let tc = alloc_card(p_idx, cursor, cards, t)?;
                slot.tools.push(tc);
            }
            slot.damage = slot_cfg.damage;
            slot.played_turn = 0;
            Ok(slot)
        };

        pl.active = fill_slot(cfg.active, &mut cursor, cards)?;
        for (i, b_cfg) in cfg.bench.into_iter().take(5).enumerate() {
            pl.bench[i] = fill_slot(b_cfg, &mut cursor, cards)?;
        }
        for h in cfg.hand {
            let cid = alloc_card(p_idx, &mut cursor, cards, h)?;
            pl.hand.push(cid);
        }
        for d in cfg.discard {
            let cid = alloc_card(p_idx, &mut cursor, cards, d)?;
            pl.discard.push(cid);
        }
        let prizes_vec = if cfg.prizes.is_empty() {
            vec![CARD_FIRE_ENERGY; PRIZE_COUNT]
        } else {
            cfg.prizes
        };
        for (i, pr) in prizes_vec.into_iter().take(PRIZE_COUNT).enumerate() {
            let cid = alloc_card(p_idx, &mut cursor, cards, pr)?;
            pl.prizes[i] = PrizeSlot {
                card: Some(cid),
                face_up: false,
            };
        }
        // Deck: cfg.deck[0] is TOP of deck -> push in reverse so top() == cfg.deck[0]
        let remaining = DECK_SIZE.saturating_sub(cursor);
        let mut deck_cards = cfg.deck;
        if deck_cards.len() > remaining {
            deck_cards.truncate(remaining);
        }
        while deck_cards.len() < remaining {
            deck_cards.push(CARD_FIRE_ENERGY);
        }
        for d_def in deck_cards.into_iter().rev() {
            let cid = alloc_card(p_idx, &mut cursor, cards, d_def)?;
            pl.deck.push(cid);
        }
        Ok(())
    };

    setup_player(0, p0_cfg, &mut cards, &mut players[0], &mut stadium)?;
    setup_player(1, p1_cfg, &mut cards, &mut players[1], &mut stadium)?;

    Ok(GameState {
        cards,
        players,
        stadium,
        phase: GamePhase::PlayerTurn,
        active_player,
        first_player: active_player,
        turn,
        winner: None,
        pending: PendingStack::new(),
        step_ctx: Default::default(),
        rng: Rng::from_seed(seed),
        ability_lock_counter: 0,
        event_log: ct_core::EventLog::new(),
        last_attacker: None,
        pending_prize_bonus: 0,
        extra_attack_pending: false,
    })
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
            Cmd::CardInfo { set, num } => {
                let snap = if let Some(id) = lookup_print(&set, &num) {
                    let def = card_def(id);
                    CardInfoSnap {
                        id: Some(id),
                        name: Some(def.name.to_string()),
                        kind: Some(format!("{:?}", def.kind)),
                        trainer_kind: def.trainer_kind.map(|t| format!("{:?}", t)),
                        stage: Some(format!("{:?}", def.stage)),
                        hp: def.hp,
                        script: def.script,
                        has_active_ability: def.flags.contains(CardFlags::HAS_ACTIVE_ABILITY),
                        is_fossil: def.flags.contains(CardFlags::IS_FOSSIL_DOLL),
                        attacks: def
                            .attacks
                            .iter()
                            .map(|a| AttackInfo {
                                name: a.name.to_string(),
                                damage: a.damage,
                                cost_len: a.cost.len(),
                            })
                            .collect(),
                    }
                } else {
                    CardInfoSnap {
                        id: None,
                        name: None,
                        kind: None,
                        trainer_kind: None,
                        stage: None,
                        hp: 0,
                        script: 0,
                        has_active_ability: false,
                        is_fossil: false,
                        attacks: Vec::new(),
                    }
                };
                let _ = writeln!(out, "{}", serde_json::to_string(&snap).unwrap());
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
                    let s = make_snap(&g, None, 0);
                    game = Some(g);
                    let _ = writeln!(out, "{}", serde_json::to_string(&s).unwrap());
                }
            }
            Cmd::SetupBoard {
                p0,
                p1,
                turn,
                active_player,
                stadium,
                seed,
            } => match build_board(p0, p1, turn, active_player, stadium, seed) {
                Ok(g) => {
                    let s = make_snap(&g, None, 0);
                    game = Some(g);
                    let _ = writeln!(out, "{}", serde_json::to_string(&s).unwrap());
                }
                Err(e) => {
                    let _ = writeln!(out, "{{\"ok\":false,\"err\":{:?}}}", e);
                }
            },
            Cmd::Step { action } => {
                if let Some(g) = game.as_mut() {
                    let res = g.step(action);
                    let err = res.err().map(|s| s.to_string());
                    let s = make_snap(g, err, 0);
                    let _ = writeln!(out, "{}", serde_json::to_string(&s).unwrap());
                } else {
                    let _ = writeln!(out, "{{\"ok\":false,\"err\":\"no active game\"}}");
                }
            }
            Cmd::StepAndDrain { action } => {
                if let Some(g) = game.as_mut() {
                    let res = g.step(action);
                    let mut err = res.err().map(|s| s.to_string());
                    let mut drained = 0u32;
                    if err.is_none() {
                        while !g.is_over() && !g.pending.is_empty() && drained < 32 {
                            let mask = g.legal_mask();
                            // Pick first non-EndOrDone legal action if available, else EndOrDone
                            let pick = mask
                                .iter()
                                .enumerate()
                                .skip(1)
                                .find(|(_, ok)| **ok)
                                .map(|(i, _)| i)
                                .or_else(|| if mask[0] { Some(0) } else { None });
                            match pick {
                                Some(idx) => {
                                    if let Err(e) = g.step_index(idx) {
                                        err = Some(e.to_string());
                                        break;
                                    }
                                    drained += 1;
                                }
                                None => {
                                    err = Some("deadlock while draining pending".to_string());
                                    break;
                                }
                            }
                        }
                    }
                    let s = make_snap(g, err, drained);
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
