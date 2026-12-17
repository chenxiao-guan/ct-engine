//! Generalized printed-text contracts for Standard Item / Supporter Trainers.
//!
//! `prompt_contract.rs` audits "search your deck" cards; this file extends the
//! same idea to two more text-derived behaviours. The card lists come from
//! `tools/gen_carddb/gen_trainer_contract.mjs`, which reads ONLY the printed
//! text in `tools/gen_carddb/manifest.json`:
//!
//! * `HAND_DISCARD_TRAINERS`: cards whose text says "You can use this card only
//!   if you discard ... from your hand". When the hand has enough other cards,
//!   playing one must stop on `PendingStep::DiscardHand` for the acting player
//!   (the engine must not silently auto-pick the card). The generated count is
//!   the number of cards the printed cost asks for; the audit checks both the
//!   first `remaining` value and the number of hand choices prompted.
//! * `DRAW_TRAINERS`: cards whose printed text starts with an unconditional
//!   fixed "Draw N cards." clause and that do not reset/discard/shuffle the
//!   hand first. Playing one must shrink P0's deck by exactly N.
//!
//! Why deck shrink instead of raw hand delta? A few included cards have small
//! follow-up hand moves that are not part of the draw clause (Roark puts a
//! Basic Energy from discard into hand; Tate & Liza's self-return only triggers
//! with a "Legendary" Stadium in play, which the fixture omits). Deck shrink is
//! exactly the observable draw effect, so we assert that equality; for hand
//! size we only assert the sound lower bound `hand_after >= hand_before - 1 + N`.
//!
//! Conditionals kept false by the audit fixture (asserted in `audit_board`):
//! no Stadium in play (Falkner, Tate & Liza), the opponent's Active is a non-ex
//! Basic (Norman), the opponent still has all 6 Prizes (Emcee's Hype), and P0
//! has 7 cards in hand at play time so Billy & O'Nare's "10 or more cards"
//! extra draw does not trigger. Any fixture drift fails loudly instead of
//! silently changing what the draw contracts mean.
//!
//! Debt ledgers:
//!   * `HAND_DISCARD_DEBT` lists cards that still auto-pick their discard. Each
//!     entry carries card name, id and reason.
//!   * `DRAW_DEBT` is currently empty.
//! Both ledgers fail if an entry stops being needed (or disappears from the
//! generated list), and any non-ledgered violation fails with a readable list.
//! Cards that cannot be played on the fixture are skipped and printed, never
//! failed; a minimum exercised count guards against the board silently losing
//! its playable targets.

use ct_core::action::{
    A_END_OR_DONE, A_PLAY_HAND_ON_SLOT, A_SELECT_BENCH, A_SELECT_DECK, A_SELECT_DISCARD,
    A_SELECT_ENERGY, A_SELECT_HAND, A_SELECT_NUMBER, A_SELECT_PRIZE, A_SELECT_SLOT, Action,
    N_ACTIONS,
};
use ct_core::cards::{CARD_FIRE_ENERGY, card_def};
use ct_core::pending::PendingStep;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, CardFlags, CardKind, Stage, TrainerKind};
use ct_sets::generated_cards::{
    CARD_CHARMANDER_OBF, CARD_DREEPY_TWM, CARD_PIDGEY_OBF, NUM_STANDARD_CARDS,
};
use ct_sets::init_standard;
use ct_sets::trainer_contract_generated::{DRAW_TRAINERS, HAND_DISCARD_TRAINERS};

/// Jet Energy: a Special Energy attached to the opponent's Active so
/// Blowtorch's "Tool or Special Energy in play" legality guard is satisfied.
const CARD_JET_ENERGY: CardDefId = 570;
/// Magnemite (SVI-family Basic Lightning, no Ability): a valid Canari target in
/// the deck. It is a script-less generated card, hence its raw id.
const CARD_MAGNEMITE_LIGHTNING: CardDefId = 99;

/// Seeds replayed per card, mirroring `prompt_contract.rs`.
const SEEDS: u64 = 64;

/// Minimum exercised counts guarding the synthetic board against regressions.
/// The current fixture exercises all 9 + 13 generated entries.
const MIN_HAND_DISCARD_EXERCISED: usize = 8;
const MIN_DRAW_EXERCISED: usize = 12;

/// Hand-discard cards that still auto-pick instead of prompting. Every entry is
/// known debt with a reason — shrink this list, never grow it casually. The
/// audit fails if a ledgered card starts prompting (stale entry) and if a card
/// outside the ledger stops prompting.
const HAND_DISCARD_DEBT: &[(CardDefId, &str, &str)] = &[];

/// Draw cards whose observed deck shrink does not match the printed count.
/// Empty: every generated fixed-draw card currently matches. Same stale-entry
/// rule as `HAND_DISCARD_DEBT`.
const DRAW_DEBT: &[(CardDefId, &str, &str)] = &[];

// ---------------------------------------------------------------------------
// Audit board
// ---------------------------------------------------------------------------

fn first_basic_hand_index(g: &GameState, player: u8) -> Option<u8> {
    g.players[player as usize]
        .hand
        .as_slice()
        .iter()
        .position(|&c| {
            let def = card_def(g.cards[c as usize].def_id);
            def.kind == CardKind::Pokemon && def.stage == Stage::Basic
        })
        .map(|i| i as u8)
}

/// Play through the opening: both players put a Basic in the Active Spot and
/// decline to bench from hand. Keeping the whole opening hand in hand is what
/// gives `Iris's Fighting Spirit` (hand <= 7) and the discard costs enough
/// options. Benches are populated afterwards from deck filler.
fn run_setup(g: &mut GameState) {
    for _ in 0..40 {
        let pending = g.pending.top();
        let player = match pending {
            Some(PendingStep::SetupChooseActive { player }) => player,
            Some(PendingStep::SetupChooseBench { .. }) => {
                let _ = g.step(Action::EndOrDone);
                continue;
            }
            _ => return,
        };
        if let Some(idx) = first_basic_hand_index(g, player) {
            if g.step(Action::SelectHand(idx)).is_ok() {
                continue;
            }
        }
        if g.step(Action::EndOrDone).is_err() {
            return;
        }
    }
}

/// Move a deck card onto `player`'s bench. Taking it from the deck (instead of
/// the opening hand) keeps P0's hand at 7 cards when the card under test is
/// played, matching the printed hand-cost / conditional-draw assumptions.
fn put_bench_from_deck(g: &mut GameState, player: u8, def: CardDefId) {
    let cid = g.players[player as usize]
        .deck
        .pop()
        .expect("audit deck has filler cards");
    g.cards[cid as usize].def_id = def;
    let slot = g.players[player as usize]
        .first_empty_bench()
        .expect("audit bench has room");
    let _ = g.players[player as usize].bench[slot].pokemon_stack.push(cid);
}

/// Put a Basic Energy in `player`'s discard pile (Superior Energy Retrieval
/// cannot legally be played without one).
fn seed_discard_from_deck(g: &mut GameState, player: u8, def: CardDefId) {
    let cid = g.players[player as usize]
        .deck
        .pop()
        .expect("audit deck has filler cards");
    g.cards[cid as usize].def_id = def;
    let _ = g.players[player as usize].discard.push(cid);
}

/// Attach a Special Energy to `player`'s Active (Blowtorch legality guard).
fn attach_special_energy_from_deck(g: &mut GameState, player: u8, def: CardDefId) {
    let cid = g.players[player as usize]
        .deck
        .pop()
        .expect("audit deck has filler cards");
    g.cards[cid as usize].def_id = def;
    let _ = g.players[player as usize].active.energies.push(cid);
}

/// Synthetic board with every resource the generated lists need:
///
/// * P0: 7-card hand at play time (card under test + 6 others, four of them
///   Basic Fire Energy so Blowtorch has a real choice), a non-ex Basic Active,
///   a populated bench, 46+ cards in deck, and one Basic Energy in discard.
/// * P1: a non-ex Basic Active (Dreepy), a populated bench (two Pidgey), 6
///   Prizes left, and a Special Energy attached to the Active.
/// * Deck targets: Basic Energy for searches, a Lightning Basic for Canari, and
///   extra Pokemon for search effects.
fn audit_board(seed: u64, card: CardDefId) -> GameState {
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];

    // P0 opening hand (indices 0..=6): active Basic, the card under test, and
    // five fillers (indices 0..=6 are popped in order).
    d0[0] = CARD_CHARMANDER_OBF;
    d0[1] = card;
    d0[2] = CARD_FIRE_ENERGY;
    d0[3] = CARD_FIRE_ENERGY;
    d0[4] = CARD_FIRE_ENERGY;
    d0[5] = CARD_FIRE_ENERGY;
    d0[6] = CARD_PIDGEY_OBF;

    // Indices 7..=12 become Prize cards (Fire Energy filler). Index 13 is P0's
    // turn-2 draw, so P0 holds 7 cards when the card under test is played.
    d0[13] = CARD_FIRE_ENERGY;

    // Deck targets below the first draws: Fire Energy, a Lightning Basic for
    // Canari, and extra Pokemon for search effects.
    d0[20] = CARD_MAGNEMITE_LIGHTNING;
    d0[21] = CARD_PIDGEY_OBF;
    d0[22] = CARD_CHARMANDER_OBF;

    // P1: non-ex Basic Active (Norman) and two Basic bench targets (Morty's
    // Conviction / Ryme). Indices 1..=2 are also Basic so setup can pick a
    // non-ex Active; they stay in hand because setup declines to bench.
    d1[0] = CARD_DREEPY_TWM;
    d1[1] = CARD_PIDGEY_OBF;
    d1[2] = CARD_PIDGEY_OBF;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, seed);
    run_setup(&mut g);
    if g.active_player == 1 && g.turn == 1 {
        let _ = g.step(Action::EndOrDone); // P1 goes first and passes turn 1.
    }

    // Populate both benches from deck filler (never from P0's hand).
    put_bench_from_deck(&mut g, 0, CARD_PIDGEY_OBF);
    put_bench_from_deck(&mut g, 0, CARD_CHARMANDER_OBF);
    put_bench_from_deck(&mut g, 1, CARD_PIDGEY_OBF);
    put_bench_from_deck(&mut g, 1, CARD_PIDGEY_OBF);

    // Superior Energy Retrieval's legality requires a Basic Energy in discard.
    seed_discard_from_deck(&mut g, 0, CARD_FIRE_ENERGY);
    // Blowtorch's legality requires an opponent Tool or Special Energy in play.
    attach_special_energy_from_deck(&mut g, 1, CARD_JET_ENERGY);

    // Fixture invariants the generated expectations rely on. A failure here
    // means the board changed and the conditional-draw expectations below must
    // be revisited rather than silently re-interpreted.
    assert_eq!(g.turn, 2, "audit board must start on turn 2");
    assert_eq!(g.active_player, 0, "audit board must start on P0's turn");
    assert_eq!(
        g.players[0].hand.len(),
        7,
        "P0 must hold the test card plus 6 other cards at play time"
    );
    assert!(
        g.stadium.is_none(),
        "no Stadium: keeps Falkner and Tate & Liza's base effects"
    );
    assert_eq!(
        g.players[1].prizes_left(),
        6,
        "opponent keeps 6 Prizes: keeps Emcee's Hype's base draw"
    );
    assert!(
        g.players[0].active.energies.is_empty(),
        "no Energy on P0's Active: keeps Grusha-style energy checks out of the fixture"
    );
    let opp_active = g.players[1].active.top_card().expect("opponent Active");
    assert!(
        !card_def(g.cards[opp_active as usize].def_id)
            .flags
            .contains(CardFlags::IS_EX),
        "opponent Active must be non-ex: keeps Norman's base draw"
    );
    assert!(
        g.players[0].bench_count() > 0 && g.players[1].bench_count() > 0,
        "both benches must be populated"
    );
    g
}

// ---------------------------------------------------------------------------
// Generic prompt stepper
// ---------------------------------------------------------------------------

fn first_legal(mask: &[bool; N_ACTIONS], start: usize, end: usize) -> Option<Action> {
    (start..end).find(|&idx| mask[idx]).and_then(Action::decode)
}

fn first_legal_ranges(mask: &[bool; N_ACTIONS], ranges: &[(usize, usize)]) -> Option<Action> {
    ranges.iter().find_map(|&(start, end)| first_legal(mask, start, end))
}

/// Pick a deterministic legal action for a prompt that is not the behaviour
/// under test (search confirmations, discard costs, switches, ...). Prefer
/// "done"/fail-to-find, then the first legal card/slot.
fn prompt_action(mask: &[bool; N_ACTIONS], step: PendingStep) -> Option<Action> {
    let done = || mask[A_END_OR_DONE].then_some(Action::EndOrDone);
    match step {
        PendingStep::DiscardHand { .. }
        | PendingStep::DiscardHandFiltered { .. }
        | PendingStep::HandToDeck { .. }
        | PendingStep::RareCandyChooseStage2 { .. }
        | PendingStep::ChooseOpponentHandCard { .. } => {
            first_legal(mask, A_SELECT_HAND, A_PLAY_HAND_ON_SLOT).or_else(done)
        }
        PendingStep::SearchDeck { .. }
        | PendingStep::SearchTopDeck { .. }
        | PendingStep::LookTopDeckPick { .. }
        | PendingStep::SearchDiscard { .. }
        | PendingStep::DiscardFromTop { .. } => done()
            .or_else(|| first_legal(mask, A_SELECT_DECK, A_SELECT_DISCARD))
            .or_else(|| first_legal(mask, A_SELECT_DISCARD, N_ACTIONS)),
        PendingStep::ReorderTopDeck { .. }
        | PendingStep::ChooseRevealedAttack { .. }
        | PendingStep::ChooseRevealedAttackIndex { .. }
        | PendingStep::ChooseAttack { .. }
        | PendingStep::ChooseAttackLock { .. } => {
            done().or_else(|| first_legal(mask, A_SELECT_DECK, A_SELECT_DISCARD))
        }
        PendingStep::GustSwitch { .. } | PendingStep::PromoteActive { .. } => {
            first_legal(mask, A_SELECT_BENCH, A_SELECT_PRIZE).or_else(done)
        }
        PendingStep::ChooseOption { .. } => {
            first_legal(mask, A_SELECT_NUMBER, A_SELECT_HAND).or_else(done)
        }
        PendingStep::ChooseOpponentDiscardTarget { .. } => first_legal_ranges(
            mask,
            &[
                (A_SELECT_SLOT, A_SELECT_DECK),
                (A_SELECT_NUMBER, A_SELECT_HAND),
            ],
        )
        .or_else(done),
        PendingStep::ChooseOpponentDiscardCard { .. } => first_legal_ranges(
            mask,
            &[
                (A_SELECT_ENERGY, A_SELECT_NUMBER),
                (A_SELECT_NUMBER, A_SELECT_HAND),
            ],
        )
        .or_else(done),
        PendingStep::ChoosePrizes { .. } => {
            first_legal(mask, A_SELECT_PRIZE, A_SELECT_ENERGY).or_else(done)
        }
        PendingStep::ChooseOwnSlot { .. }
        | PendingStep::PlaceDamageCounters { .. }
        | PendingStep::MoveDamageTarget { .. }
        | PendingStep::DiscardBasicEnergyFromPlay { .. }
        | PendingStep::SnipeChooseTarget { .. }
        | PendingStep::DiscardRetreatEnergy { .. }
        | PendingStep::DiscardBenchToLimit { .. }
        | PendingStep::EvolveFromDeckChoose { .. }
        | PendingStep::MoveEnergyAny { .. } => first_legal_ranges(
            mask,
            &[
                (A_SELECT_SLOT, A_SELECT_DECK),
                (A_SELECT_BENCH, A_SELECT_PRIZE),
                (A_SELECT_HAND, A_PLAY_HAND_ON_SLOT),
            ],
        )
        .or_else(done),
        PendingStep::TopCardToBottom { .. } | PendingStep::ShuffleOwnerDeck { .. } => done(),
        _ => done()
            .or_else(|| first_legal(mask, A_SELECT_DECK, A_SELECT_DISCARD))
            .or_else(|| first_legal(mask, A_SELECT_HAND, A_PLAY_HAND_ON_SLOT))
            .or_else(|| first_legal(mask, A_SELECT_SLOT, A_SELECT_DECK)),
    }
}

/// Step through non-decision prompts until the played card's effect is done.
/// Returns the non-automatic pending steps that were observed and resolved, in
/// order. `FinishEndTurn` is not entered: ending the turn is outside these
/// contracts (no generated card in either list ends the turn).
fn drive_effect(g: &mut GameState) -> Result<Vec<PendingStep>, String> {
    let mut seen = Vec::new();
    for _ in 0..64 {
        let Some(top) = g.pending.top() else {
            return Ok(seen);
        };
        if matches!(top, PendingStep::FinishEndTurn) {
            return Ok(seen);
        }
        if top.is_automatic() {
            return Err(format!("automatic pending step was not drained: {top:?}"));
        }
        seen.push(top);
        let mask = g.legal_mask();
        let action = prompt_action(&mask, top)
            .ok_or_else(|| format!("no legal action for pending step {top:?}"))?;
        g.step(action).map_err(|e| {
            format!("pending step {top:?} rejected action {action:?}: {e}")
        })?;
    }
    Err("pending prompts did not terminate within 64 steps".to_string())
}

// ---------------------------------------------------------------------------
// Play probe
// ---------------------------------------------------------------------------

struct PlayOutcome {
    /// Non-automatic pending steps observed and resolved while the card's
    /// effect ran (includes `DiscardHand` prompts and search/switch prompts).
    seen: Vec<PendingStep>,
    /// Other cards in P0's hand when the card was played (i.e. available for
    /// a hand-discard cost). The card under test itself is excluded.
    hand_options: usize,
    deck_before: usize,
    deck_after: usize,
    hand_before: usize,
    hand_after: usize,
}

enum PlayProbe {
    /// The card was not playable on the fixture (counted as skipped, never a
    /// failure).
    Skipped(String),
    Played(PlayOutcome),
}

/// Set up a fresh board and play `card` once, stepping through non-decision
/// costs/prompts. Returns `Skipped` when the card cannot be played on the
/// fixture (illegal at play time, or the play action is rejected).
fn play_on_board(seed: u64, card: CardDefId) -> Result<PlayProbe, String> {
    let mut g = audit_board(seed, card);
    let Some(idx) = g.players[0]
        .hand
        .as_slice()
        .iter()
        .position(|&c| g.cards[c as usize].def_id == card)
    else {
        return Ok(PlayProbe::Skipped(
            "test card not found in opening hand".to_string(),
        ));
    };
    let hand_before = g.players[0].hand.len();
    let deck_before = g.players[0].deck.len();
    let hand_options = hand_before.saturating_sub(1);
    if !g.legal_mask()[Action::SelectHand(idx as u8).encode()] {
        return Ok(PlayProbe::Skipped(
            "card is not legal to play on the audit board".to_string(),
        ));
    }
    if let Err(e) = g.step(Action::SelectHand(idx as u8)) {
        return Ok(PlayProbe::Skipped(format!(
            "engine rejected the play action: {e}"
        )));
    }
    let seen = drive_effect(&mut g)?;
    Ok(PlayProbe::Played(PlayOutcome {
        seen,
        hand_options,
        deck_before,
        deck_after: g.players[0].deck.len(),
        hand_before,
        hand_after: g.players[0].hand.len(),
    }))
}

// ---------------------------------------------------------------------------
// Contract: hand-discard cards must ask which card(s) to discard
// ---------------------------------------------------------------------------

#[test]
fn hand_discard_trainers_must_prompt() {
    init_standard();

    let mut failures: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut exercised = 0usize;
    let mut prompted = 0usize;

    // Stale-entry guard: every debt entry must still be in the generated list.
    for (id, name, _reason) in HAND_DISCARD_DEBT {
        if !HAND_DISCARD_TRAINERS.iter().any(|(gid, _)| gid == id) {
            failures.push(format!(
                "HAND_DISCARD_DEBT entry {name} ({id}) is not in generated HAND_DISCARD_TRAINERS — remove it"
            ));
        }
    }

    for &(id, cost) in HAND_DISCARD_TRAINERS {
        if (id as usize) >= NUM_STANDARD_CARDS {
            failures.push(format!(
                "generated hand-discard card {id} is outside the card DB (NUM_STANDARD_CARDS = {NUM_STANDARD_CARDS}); regenerate the list"
            ));
            continue;
        }
        let def = card_def(id);
        if def.kind != CardKind::Trainer
            || !matches!(
                def.trainer_kind,
                Some(TrainerKind::Item) | Some(TrainerKind::Supporter)
            )
        {
            failures.push(format!(
                "{} ({id}) is in HAND_DISCARD_TRAINERS but is not an Item/Supporter Trainer",
                def.name
            ));
            continue;
        }

        let ledger = HAND_DISCARD_DEBT.iter().find(|(lid, _, _)| *lid == id);
        let mut played_any = false;
        let mut silent_any = false;
        let mut prompt_sequences: Vec<Vec<u8>> = Vec::new();
        let mut skip_reasons: Vec<String> = Vec::new();
        let mut harness_failed = false;

        for seed in 1..=SEEDS {
            match play_on_board(seed, id) {
                Ok(PlayProbe::Skipped(reason)) => skip_reasons.push(reason),
                Ok(PlayProbe::Played(outcome)) => {
                    // The contract only applies when the hand has enough other
                    // cards to pay the printed cost.
                    if outcome.hand_options < cost as usize {
                        skip_reasons.push(format!(
                            "hand had only {} other card(s) for a cost of {cost}",
                            outcome.hand_options
                        ));
                        continue;
                    }
                    played_any = true;
                    let prompts: Vec<u8> = outcome
                        .seen
                        .iter()
                        .filter_map(|step| match step {
                            PendingStep::DiscardHand {
                                player: 0,
                                remaining,
                            }
                            | PendingStep::DiscardHandFiltered {
                                player: 0,
                                remaining,
                                ..
                            } => Some(*remaining),
                            _ => None,
                        })
                        .collect();
                    if prompts.is_empty() {
                        silent_any = true;
                    } else if !prompt_sequences.contains(&prompts) {
                        prompt_sequences.push(prompts);
                    }
                }
                Err(e) => {
                    failures.push(format!("{} ({id}): harness error: {e}", def.name));
                    harness_failed = true;
                    break;
                }
            }
        }
        if harness_failed {
            continue;
        }
        if !played_any {
            skipped.push(format!(
                "{} ({id}): {}",
                def.name,
                skip_reasons.join("; ")
            ));
            continue;
        }
        exercised += 1;

        match ledger {
            Some((_, name, _)) => {
                if !prompt_sequences.is_empty() {
                    failures.push(format!(
                        "{name} ({id}) now prompts for its hand discard (remaining {prompt_sequences:?}) — remove it from HAND_DISCARD_DEBT"
                    ));
                }
            }
            None => {
                if silent_any {
                    failures.push(format!(
                        "{} ({id}) requires discarding {cost} card(s) from hand but resolved without a DiscardHand prompt (auto-picked or skipped the cost)",
                        def.name
                    ));
                }
                if !prompt_sequences.is_empty() {
                    prompted += 1;
                }
                for seq in &prompt_sequences {
                    if seq.first() != Some(&cost) {
                        failures.push(format!(
                            "{} ({id}) first DiscardHand prompt asked for {:?} card(s), but the printed cost is {cost}",
                            def.name,
                            seq.first()
                        ));
                    }
                    if seq.len() != cost as usize {
                        failures.push(format!(
                            "{} ({id}) prompted for {} hand choice(s), but the printed cost is {cost}",
                            def.name,
                            seq.len()
                        ));
                    }
                }
            }
        }
    }

    if !skipped.is_empty() {
        println!(
            "trainer hand-discard audit: {} card(s) skipped: {}",
            skipped.len(),
            skipped.join(" | ")
        );
    }
    println!(
        "trainer hand-discard audit: generated={} exercised={} prompted={} debt={} skipped={}",
        HAND_DISCARD_TRAINERS.len(),
        exercised,
        prompted,
        HAND_DISCARD_DEBT.len(),
        skipped.len()
    );

    assert!(
        failures.is_empty(),
        "trainer hand-discard contract violations:\n{}",
        failures.join("\n")
    );
    assert!(
        exercised >= MIN_HAND_DISCARD_EXERCISED,
        "hand-discard audit exercised only {exercised} card(s) (expected >= {MIN_HAND_DISCARD_EXERCISED}); the synthetic board regressed"
    );
}

// ---------------------------------------------------------------------------
// Contract: fixed-draw cards must draw the printed count
// ---------------------------------------------------------------------------

#[test]
fn draw_trainers_must_draw_printed_count() {
    init_standard();

    let mut failures: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut exercised = 0usize;

    // Stale-entry guard: every debt entry must still be in the generated list.
    for (id, name, _reason) in DRAW_DEBT {
        if !DRAW_TRAINERS.iter().any(|(gid, _)| gid == id) {
            failures.push(format!(
                "DRAW_DEBT entry {name} ({id}) is not in generated DRAW_TRAINERS — remove it"
            ));
        }
    }

    for &(id, expected) in DRAW_TRAINERS {
        if (id as usize) >= NUM_STANDARD_CARDS {
            failures.push(format!(
                "generated draw card {id} is outside the card DB (NUM_STANDARD_CARDS = {NUM_STANDARD_CARDS}); regenerate the list"
            ));
            continue;
        }
        let def = card_def(id);
        if def.kind != CardKind::Trainer
            || !matches!(
                def.trainer_kind,
                Some(TrainerKind::Item) | Some(TrainerKind::Supporter)
            )
        {
            failures.push(format!(
                "{} ({id}) is in DRAW_TRAINERS but is not an Item/Supporter Trainer",
                def.name
            ));
            continue;
        }

        let ledger = DRAW_DEBT.iter().find(|(lid, _, _)| *lid == id);
        let mut played_any = false;
        let mut mismatch_any = false;
        let mut observed: Vec<(u64, i64)> = Vec::new();
        let mut skip_reasons: Vec<String> = Vec::new();
        let mut harness_failed = false;

        for seed in 1..=SEEDS {
            match play_on_board(seed, id) {
                Ok(PlayProbe::Skipped(reason)) => skip_reasons.push(reason),
                Ok(PlayProbe::Played(outcome)) => {
                    played_any = true;
                    // Deck shrink is the exact observable draw count; hand size
                    // can also grow from independent follow-up effects (Roark),
                    // so for hand size we only assert the sound lower bound
                    // `hand_before - 1 + expected`.
                    let drawn = outcome.deck_before as i64 - outcome.deck_after as i64;
                    let min_hand_after =
                        outcome.hand_before + expected as usize - 1;
                    if drawn != expected as i64 {
                        mismatch_any = true;
                        observed.push((seed, drawn));
                    } else if outcome.hand_after < min_hand_after {
                        failures.push(format!(
                            "{} ({id}) shrank the deck by {expected} but left {} card(s) in hand, expected at least {min_hand_after} (seed {seed})",
                            def.name, outcome.hand_after
                        ));
                    }
                }
                Err(e) => {
                    failures.push(format!("{} ({id}): harness error: {e}", def.name));
                    harness_failed = true;
                    break;
                }
            }
        }
        if harness_failed {
            continue;
        }
        if !played_any {
            skipped.push(format!(
                "{} ({id}): {}",
                def.name,
                skip_reasons.join("; ")
            ));
            continue;
        }
        exercised += 1;

        match ledger {
            Some((_, name, _)) => {
                if !mismatch_any {
                    failures.push(format!(
                        "{name} ({id}) now draws the printed count ({expected}) — remove it from DRAW_DEBT"
                    ));
                }
            }
            None => {
                if mismatch_any {
                    let samples: Vec<String> = observed
                        .iter()
                        .take(4)
                        .map(|(seed, drawn)| format!("seed {seed}: deck shrank by {drawn}"))
                        .collect();
                    failures.push(format!(
                        "{} ({id}) printed draw count is {expected}, but the deck shrank by {}; samples: {}",
                        def.name,
                        observed.first().map(|(_, d)| *d).unwrap_or(-1),
                        samples.join(", ")
                    ));
                }
            }
        }
    }

    if !skipped.is_empty() {
        println!(
            "trainer draw audit: {} card(s) skipped: {}",
            skipped.len(),
            skipped.join(" | ")
        );
    }
    println!(
        "trainer draw audit: generated={} exercised={} debt={} skipped={}",
        DRAW_TRAINERS.len(),
        exercised,
        DRAW_DEBT.len(),
        skipped.len()
    );

    assert!(
        failures.is_empty(),
        "trainer draw contract violations:\n{}",
        failures.join("\n")
    );
    assert!(
        exercised >= MIN_DRAW_EXERCISED,
        "draw audit exercised only {exercised} card(s) (expected >= {MIN_DRAW_EXERCISED}); the synthetic board regressed"
    );
}
