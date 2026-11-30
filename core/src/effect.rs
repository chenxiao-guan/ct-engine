use crate::cards::{
    CARD_PROBE_BENCH8_STADIUM, CARD_PROBE_DISCARD_DRAW, CARD_PROBE_HP_STADIUM,
    CARD_PROBE_TERA_SHIELD, card_def,
};
use crate::state::{GameState, ModifierKind, PokemonSlot};
use crate::types::{
    CardDefId, CardFlags, CardKind, DEFAULT_BENCH_LIMIT, EnergyType, EventMask, MAX_BENCH,
    PlayerId, SlotRef, Stage, TrainerKind, ZoneMask, opponent,
};

/// Query dynamic max HP for a Pokémon slot via CheckHp hooks (read-only `&GameState`).
pub fn query_max_hp(state: &GameState, owner: PlayerId, slot: SlotRef) -> u16 {
    let p_slot = get_slot(state, owner, slot);
    let Some(top_id) = p_slot.top_card() else {
        return 0;
    };
    let def = card_def(state.cards[top_id as usize].def_id);
    let mut hp = def.hp;

    // Broadcast CheckHp to Stadium if it listens.
    if let Some((_, stad_inst)) = state.stadium {
        let s_def = card_def(state.cards[stad_inst as usize].def_id);
        if s_def.zones.contains(ZoneMask::STADIUM) && s_def.listens.contains(EventMask::CHECK_HP) {
            if s_def.id == CARD_PROBE_HP_STADIUM && def.stage == Stage::Basic {
                hp = hp.saturating_add(50);
            }
        }
    }

    hp
}

/// Query dynamic bench limit for a player via CheckBenchLimit hooks (read-only `&GameState`).
pub fn query_bench_limit(state: &GameState, _player: PlayerId) -> u8 {
    let mut limit = DEFAULT_BENCH_LIMIT;

    if let Some((_, stad_inst)) = state.stadium {
        let s_def = card_def(state.cards[stad_inst as usize].def_id);
        if s_def.zones.contains(ZoneMask::STADIUM)
            && s_def.listens.contains(EventMask::CHECK_BENCH_LIMIT)
        {
            if s_def.id == CARD_PROBE_BENCH8_STADIUM {
                limit = MAX_BENCH as u8;
            }
        }
    }

    limit.min(MAX_BENCH as u8)
}

/// Query dynamic retreat cost for a player's Active Pokémon (read-only `&GameState`).
pub fn query_retreat_cost(state: &GameState, player: PlayerId) -> u8 {
    let active = &state.players[player as usize].active;
    let Some(top_id) = active.top_card() else {
        return 0;
    };
    let def = card_def(state.cards[top_id as usize].def_id);
    def.retreat_cost
}

/// Count provided energy by type for a Pokémon slot (read-only `&GameState`).
pub fn query_provided_energy(state: &GameState, slot: &PokemonSlot) -> [u8; EnergyType::COUNT] {
    let mut counts = [0u8; EnergyType::COUNT];
    for &inst_id in slot.energies.as_slice() {
        let def = card_def(state.cards[inst_id as usize].def_id);
        if def.kind == CardKind::Energy {
            counts[def.energy_type.idx()] = counts[def.energy_type.idx()].saturating_add(1);
        }
    }
    counts
}

/// Check whether `provided` energy counts satisfy `cost` (specific types first, then Colorless).
pub fn can_pay_energy_cost(provided: &[u8; EnergyType::COUNT], cost: &[EnergyType]) -> bool {
    let mut rem = *provided;
    let mut colorless_needed = 0u8;
    for &req in cost {
        if req == EnergyType::Colorless {
            colorless_needed += 1;
        } else {
            let idx = req.idx();
            if rem[idx] == 0 {
                return false;
            }
            rem[idx] -= 1;
        }
    }
    let total_left: u16 = rem.iter().map(|&x| x as u16).sum();
    total_left >= colorless_needed as u16
}

/// Pure read-only legality check for playing a Trainer card from hand (`&GameState`!).
pub fn can_play_trainer(state: &GameState, player: PlayerId, def_id: CardDefId) -> bool {
    let pl = &state.players[player as usize];
    let def = card_def(def_id);
    if def.kind != CardKind::Trainer {
        return false;
    }

    match def.trainer_kind {
        Some(TrainerKind::Item) => {
            if pl
                .modifiers
                .as_slice()
                .iter()
                .any(|m| m.kind == ModifierKind::CannotPlayItems)
            {
                return false;
            }
            if def_id == CARD_PROBE_DISCARD_DRAW {
                // Must have at least 2 OTHER cards in hand besides this Item.
                return pl.hand.len() >= 3;
            }
            true
        }
        Some(TrainerKind::Supporter) => {
            if state.turn == 1 && player == state.first_player {
                return false;
            }
            if pl.supporter_played_turn == state.turn {
                return false;
            }
            if pl
                .modifiers
                .as_slice()
                .iter()
                .any(|m| m.kind == ModifierKind::CannotPlaySupporters)
            {
                return false;
            }
            true
        }
        Some(TrainerKind::Stadium) => {
            if pl.stadium_played_turn == state.turn {
                return false;
            }
            // Cannot play a Stadium with the same card identity already in play.
            if let Some((_, cur_stad)) = state.stadium {
                if state.cards[cur_stad as usize].def_id == def_id {
                    return false;
                }
            }
            true
        }
        Some(TrainerKind::Tool) | None => false,
    }
}

/// Three-layer damage pipeline helper: compute final `PutDamage` amount (or `None` if prevented).
/// Applies Tera bench shield (`preventDefault`) and target `TimedModifier` shields.
pub fn resolve_put_damage_hooks(
    state: &GameState,
    _attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    mut damage: u16,
    is_attack_damage: bool,
) -> Option<u16> {
    let slot = get_slot(state, target_owner, target_slot);
    let top_id = slot.top_card()?;
    let def = card_def(state.cards[top_id as usize].def_id);

    // Tera Bench Shield: prevents attack PutDamage while on Bench (does NOT block PutCounters).
    if is_attack_damage
        && matches!(target_slot, SlotRef::Bench(_))
        && (def.flags.contains(CardFlags::IS_TERA)
            || (def.id == CARD_PROBE_TERA_SHIELD
                && def.zones.contains(ZoneMask::BENCH)
                && def.listens.contains(EventMask::PUT_DAMAGE)))
    {
        return None;
    }

    // Target TimedModifiers (PreventAttackDamageNextTurn / DamageReductionNextTurn).
    if is_attack_damage {
        for m in slot.modifiers.as_slice() {
            match m.kind {
                ModifierKind::PreventAttackDamageNextTurn => return None,
                ModifierKind::DamageReductionNextTurn(red) => {
                    damage = damage.saturating_sub(red);
                }
                _ => {}
            }
        }
    }

    Some(damage)
}

/// Apply Weakness (×2) and Resistance (-amount) for Active-vs-Active `DealDamage`.
pub fn apply_weakness_resistance(
    state: &GameState,
    attacker_owner: PlayerId,
    target_owner: PlayerId,
    mut damage: u16,
) -> u16 {
    if damage == 0 {
        return 0;
    }
    let atk_top = match state.players[attacker_owner as usize].active.top_card() {
        Some(id) => id,
        None => return damage,
    };
    let def_top = match state.players[target_owner as usize].active.top_card() {
        Some(id) => id,
        None => return damage,
    };
    let atk_type = card_def(state.cards[atk_top as usize].def_id).energy_type;
    let target_def = card_def(state.cards[def_top as usize].def_id);

    if target_def.weakness == Some(atk_type) {
        damage = damage.saturating_mul(2);
    }
    if let Some((res_type, res_val)) = target_def.resistance {
        if res_type == atk_type {
            damage = damage.saturating_sub(res_val);
        }
    }
    damage
}

#[inline]
pub fn get_slot(state: &GameState, owner: PlayerId, slot: SlotRef) -> &PokemonSlot {
    match slot {
        SlotRef::Active => &state.players[owner as usize].active,
        SlotRef::Bench(b) => &state.players[owner as usize].bench[b as usize],
    }
}

#[inline]
pub fn get_slot_mut(state: &mut GameState, owner: PlayerId, slot: SlotRef) -> &mut PokemonSlot {
    match slot {
        SlotRef::Active => &mut state.players[owner as usize].active,
        SlotRef::Bench(b) => &mut state.players[owner as usize].bench[b as usize],
    }
}

#[inline]
pub fn first_occupied_bench(state: &GameState, owner: PlayerId) -> Option<u8> {
    let pl = &state.players[owner as usize];
    for i in 0..MAX_BENCH {
        if !pl.bench[i].is_empty() {
            return Some(i as u8);
        }
    }
    None
}

#[inline]
pub fn has_outgoing_attack_bonus(state: &GameState, attacker: PlayerId) -> i16 {
    let mut bonus = 0i16;
    for m in state.players[attacker as usize].active.modifiers.as_slice() {
        if let ModifierKind::AttackDamageBonus(b) = m.kind {
            bonus = bonus.saturating_add(b);
        }
    }
    bonus
}

#[inline]
pub fn is_slot_cannot_retreat(state: &GameState, player: PlayerId) -> bool {
    state.players[player as usize]
        .active
        .modifiers
        .as_slice()
        .iter()
        .any(|m| m.kind == ModifierKind::CannotRetreat)
}

#[inline]
pub fn is_slot_cannot_attack(state: &GameState, player: PlayerId) -> bool {
    state.players[player as usize]
        .active
        .modifiers
        .as_slice()
        .iter()
        .any(|m| m.kind == ModifierKind::CannotAttack)
}

#[inline]
pub fn opponent_of(player: PlayerId) -> PlayerId {
    opponent(player)
}
