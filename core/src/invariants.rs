use crate::action::{Action, N_ACTIONS};
use crate::effect::{get_slot, query_max_hp};
use crate::state::{GamePhase, GameState};
use crate::types::{
    DECK_SIZE, MAX_BENCH, MAX_SLOTS, PRIZE_COUNT, SlotRef, SpecialConditions as SC, TOTAL_CARDS,
};

/// Verify all physical conservation and PTCG state-machine invariants.
pub fn check_invariants(state: &GameState) -> Result<(), String> {
    // 1. 120-card exact conservation: every CardInstId 0..120 appears in exactly one zone,
    //    and belongs to its owner's zones (or shared Stadium).
    let mut seen = [0u8; TOTAL_CARDS];

    let mut mark = |id: u8, expected_owner: u8, zone: &str| -> Result<(), String> {
        let idx = id as usize;
        if idx >= TOTAL_CARDS {
            return Err(format!("card id {id} out of range in {zone}"));
        }
        if state.cards[idx].owner != expected_owner {
            return Err(format!(
                "card id {id} owned by {} found in player {expected_owner}'s {zone}",
                state.cards[idx].owner
            ));
        }
        seen[idx] += 1;
        if seen[idx] > 1 {
            return Err(format!("duplicate card id {id} detected in {zone}"));
        }
        Ok(())
    };

    for p in 0..2u8 {
        let pl = &state.players[p as usize];
        for &c in pl.deck.as_slice() {
            mark(c, p, "deck")?;
        }
        for &c in pl.hand.as_slice() {
            mark(c, p, "hand")?;
        }
        for &c in pl.discard.as_slice() {
            mark(c, p, "discard")?;
        }
        for &c in pl.lost_zone.as_slice() {
            mark(c, p, "lost_zone")?;
        }
        for slot in &pl.prizes {
            if let Some(c) = slot.card {
                mark(c, p, "prizes")?;
            }
        }
        if let Some(c) = pl.playing_trainer {
            mark(c, p, "playing_trainer")?;
        }
        for s_idx in 0..MAX_SLOTS {
            let sref = SlotRef::from_index(s_idx).unwrap();
            let slot = get_slot(state, p, sref);
            for &c in slot.pokemon_stack.as_slice() {
                mark(c, p, "pokemon_stack")?;
            }
            for &c in slot.energies.as_slice() {
                mark(c, p, "energies")?;
            }
            for &c in slot.tools.as_slice() {
                mark(c, p, "tools")?;
            }
            // Empty slot must not carry stray energies/tools/damage/conditions
            if slot.is_empty()
                && (!slot.energies.is_empty()
                    || !slot.tools.is_empty()
                    || slot.damage != 0
                    || !slot.conditions.is_empty())
            {
                return Err(format!(
                    "player {p} empty slot {sref:?} has leftover attachments/damage/conditions"
                ));
            }
            // Bench slots must never carry Special Conditions
            if matches!(sref, SlotRef::Bench(_)) && !slot.conditions.is_empty() {
                return Err(format!(
                    "player {p} bench slot {sref:?} has non-empty special conditions {:?}",
                    slot.conditions
                ));
            }
            // Rotation-based Special Conditions (Asleep/Paralyzed/Confused) are mutually exclusive
            let rot_bits = (slot.conditions.0 & SC::ROTATION_MASK).count_ones();
            if rot_bits > 1 {
                return Err(format!(
                    "player {p} slot {sref:?} has conflicting rotation conditions {:?}",
                    slot.conditions
                ));
            }
        }
    }

    if let Some((owner, stad)) = state.stadium {
        mark(stad, owner, "stadium")?;
    }
    if let Some(c) = state.step_ctx.in_flight {
        let owner = state.cards[c as usize].owner;
        mark(c, owner, "step_ctx.in_flight")?;
    }
    for &c in state.step_ctx.top_deck_selected.as_slice() {
        let owner = state.cards[c as usize].owner;
        mark(c, owner, "step_ctx.top_deck_selected")?;
    }
    if state.pending.is_empty()
        && (state.step_ctx.in_flight.is_some()
            || !state.step_ctx.top_deck_selected.is_empty())
    {
        return Err("step_ctx transit cards present while pending stack is empty".into());
    }

    for i in 0..TOTAL_CARDS {
        if seen[i] != 1 {
            return Err(format!(
                "card conservation violated: id {i} (owner {}) count={}",
                i / DECK_SIZE,
                seen[i]
            ));
        }
    }

    // 2. Stable-state checks during PlayerTurn with empty pending stack
    if state.phase == GamePhase::PlayerTurn && state.pending.is_empty() {
        for p in 0..2u8 {
            let pl = &state.players[p as usize];
            if pl.active.is_empty() {
                return Err(format!("player {p} has empty Active during PlayerTurn"));
            }
            if pl.bench_count() > pl.bench_limit as usize {
                return Err(format!(
                    "player {p} bench_count {} > bench_limit {}",
                    pl.bench_count(),
                    pl.bench_limit
                ));
            }
            // No zombie Pokémon (damage >= max_hp) should remain in play
            for s_idx in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s_idx).unwrap();
                let slot = get_slot(state, p, sref);
                if !slot.is_empty() {
                    let max_hp = query_max_hp(state, p, sref);
                    if slot.damage >= max_hp {
                        return Err(format!(
                            "zombie Pokémon on player {p} {sref:?}: damage {} >= hp {max_hp}",
                            slot.damage
                        ));
                    }
                }
            }
        }
    }

    // 3. Liveness: non-finished game must have at least one legal action
    if state.phase != GamePhase::Finished {
        let mask = state.legal_mask();
        if !mask.iter().any(|&b| b) {
            return Err(format!(
                "deadlock: no legal actions in phase {:?}, pending {:?}",
                state.phase,
                state.pending.top()
            ));
        }
    } else {
        if state.winner.is_none() {
            return Err("phase is Finished but winner is None".into());
        }
        // Check prizes count sanity
        for p in 0..2u8 {
            if state.players[p as usize].prizes_left() > PRIZE_COUNT {
                return Err("prizes_left exceeded PRIZE_COUNT".into());
            }
        }
    }

    let _ = MAX_BENCH;
    Ok(())
}

/// Strict bidirectional mask contract:
/// every `legal_mask[a] == true` MUST succeed on a cloned state,
/// and every `legal_mask[a] == false` MUST return `Err`.
pub fn check_mask_totality(state: &GameState) -> Result<(), String> {
    if state.phase == GamePhase::Finished {
        return Ok(());
    }
    let mask = state.legal_mask();
    for idx in 0..N_ACTIONS {
        let mut copy = state.clone();
        let res = copy.step(Action::decode(idx).unwrap());
        if mask[idx] && res.is_err() {
            return Err(format!(
                "mask[{idx}] ({:?}) was true but step() failed: {:?}",
                Action::decode(idx),
                res
            ));
        }
        if !mask[idx] && res.is_ok() {
            return Err(format!(
                "mask[{idx}] ({:?}) was false but step() succeeded",
                Action::decode(idx)
            ));
        }
    }
    Ok(())
}
