use crate::cards::{
    AttackCostModifier, CARD_PROBE_BENCH8_STADIUM, CARD_PROBE_DISCARD_DRAW,
    CARD_PROBE_HP_STADIUM, CARD_PROBE_TERA_SHIELD, card_def, script_hooks,
};
use crate::pending::{CardFilter, SlotFilter};
use crate::state::{GameState, ModifierKind, PokemonSlot};
use crate::types::{
    CardDefId, CardFlags, CardKind, DEFAULT_BENCH_LIMIT, EnergyType, EventMask, MAX_BENCH,
    PlayerId, SlotRef, Stage, TrainerKind, ZoneMask, opponent,
};

/// Pure-data card filter matcher (zero closures, zero string lookups).
#[inline]
pub fn matches_card_filter(def_id: CardDefId, filter: CardFilter) -> bool {
    let def = card_def(def_id);
    match filter {
        CardFilter::Any => true,
        CardFilter::BasicPokemon => def.kind == CardKind::Pokemon && def.stage == Stage::Basic,
        CardFilter::BasicPokemonMaxHp(max_hp) => {
            def.kind == CardKind::Pokemon && def.stage == Stage::Basic && def.hp <= max_hp
        }
        CardFilter::BasicNonRuleBox => {
            def.kind == CardKind::Pokemon
                && def.stage == Stage::Basic
                && !def.flags.contains(CardFlags::IS_RULE_BOX)
        }
        CardFilter::AnyPokemon => def.kind == CardKind::Pokemon,
        CardFilter::Stage2Pokemon => def.kind == CardKind::Pokemon && def.stage == Stage::Stage2,
        CardFilter::Item => {
            def.kind == CardKind::Trainer && def.trainer_kind == Some(TrainerKind::Item)
        }
        CardFilter::Tool => {
            def.kind == CardKind::Trainer && def.trainer_kind == Some(TrainerKind::Tool)
        }
        CardFilter::Supporter => {
            def.kind == CardKind::Trainer && def.trainer_kind == Some(TrainerKind::Supporter)
        }
        CardFilter::Stadium => {
            def.kind == CardKind::Trainer && def.trainer_kind == Some(TrainerKind::Stadium)
        }
        CardFilter::BasicEnergy => {
            def.kind == CardKind::Energy && def.flags.contains(CardFlags::IS_BASIC_ENERGY)
        }
        CardFilter::BasicEnergyOfType(et) => {
            def.kind == CardKind::Energy
                && def.flags.contains(CardFlags::IS_BASIC_ENERGY)
                && def.energy_type == et
        }
        CardFilter::BasicEnergyMask(mask) => {
            def.kind == CardKind::Energy
                && def.flags.contains(CardFlags::IS_BASIC_ENERGY)
                && ((mask & (1u16 << (def.energy_type as u8))) != 0)
        }
        CardFilter::PokemonOrBasicEnergy => {
            def.kind == CardKind::Pokemon
                || (def.kind == CardKind::Energy && def.flags.contains(CardFlags::IS_BASIC_ENERGY))
        }
        CardFilter::Trainer => def.kind == CardKind::Trainer,
        CardFilter::NameId(id) => def.name_id == id,
        CardFilter::NameIdPair(a, b) => def.name_id == a || def.name_id == b,
        CardFilter::Energy => def.kind == CardKind::Energy,
        CardFilter::SupporterOrStadium => {
            def.kind == CardKind::Trainer
                && (def.trainer_kind == Some(TrainerKind::Supporter)
                    || def.trainer_kind == Some(TrainerKind::Stadium))
        }
        CardFilter::PokemonOfType(et) => def.kind == CardKind::Pokemon && def.energy_type == et,
        CardFilter::PokemonOfTypeMaxHp(et, max_hp) => {
            def.kind == CardKind::Pokemon && def.energy_type == et && def.hp <= max_hp
        }
        CardFilter::PokemonEx => {
            def.kind == CardKind::Pokemon && def.flags.contains(CardFlags::IS_EX)
        }
        CardFilter::Stage1Pokemon => def.kind == CardKind::Pokemon && def.stage == Stage::Stage1,
        CardFilter::EvolutionPokemon => {
            def.kind == CardKind::Pokemon && def.stage != Stage::Basic
        }
        CardFilter::NonRuleBoxPokemon => {
            def.kind == CardKind::Pokemon && !def.flags.contains(CardFlags::IS_RULE_BOX)
        }
        CardFilter::TeraPokemon => {
            def.kind == CardKind::Pokemon && def.flags.contains(CardFlags::IS_TERA)
        }
        CardFilter::FuturePokemon => {
            def.kind == CardKind::Pokemon && def.flags.contains(CardFlags::IS_FUTURE)
        }
        CardFilter::TeamRocketsPokemon => {
            def.kind == CardKind::Pokemon && def.flags.contains(CardFlags::IS_TEAM_ROCKET_POKEMON)
        }
        CardFilter::BasicTeamRocketsPokemon => {
            def.kind == CardKind::Pokemon
                && def.stage == Stage::Basic
                && def.flags.contains(CardFlags::IS_TEAM_ROCKET_POKEMON)
        }
        CardFilter::EvolutionTeamRocketsPokemon => {
            def.kind == CardKind::Pokemon
                && def.stage != Stage::Basic
                && def.flags.contains(CardFlags::IS_TEAM_ROCKET_POKEMON)
        }
        CardFilter::TeamRocketsSupporter => {
            def.kind == CardKind::Trainer
                && def.trainer_kind == Some(TrainerKind::Supporter)
                && def.flags.contains(CardFlags::IS_TEAM_ROCKET_SUPPORTER)
        }
        CardFilter::BasicHopsPokemon => {
            def.kind == CardKind::Pokemon
                && def.stage == Stage::Basic
                && def.flags.contains(CardFlags::IS_HOP_POKEMON)
        }
        CardFilter::EthanPokemonOrBasicFireEnergy => {
            (def.kind == CardKind::Pokemon && def.flags.contains(CardFlags::IS_ETHAN_POKEMON))
                || (def.kind == CardKind::Energy
                    && def.flags.contains(CardFlags::IS_BASIC_ENERGY)
                    && def.energy_type == EnergyType::Fire)
        }
        CardFilter::TmTool => {
            def.kind == CardKind::Trainer && def.flags.contains(CardFlags::IS_TM_TOOL)
        }
        CardFilter::NonRuleBoxPokemonOrBasicEnergy => {
            (def.kind == CardKind::Pokemon && !def.flags.contains(CardFlags::IS_RULE_BOX))
                || (def.kind == CardKind::Energy
                    && def.flags.contains(CardFlags::IS_BASIC_ENERGY))
        }
        CardFilter::EvolvesFrom(name_id) => def.evolves_from == Some(name_id),
        CardFilter::BasicPokemonNotGx => {
            def.kind == CardKind::Pokemon
                && def.stage == Stage::Basic
                && !def.flags.contains(CardFlags::IS_GX)
        }
        CardFilter::EvolvesFromOfType(name_id, et) => {
            def.evolves_from == Some(name_id) && def.energy_type == et
        }
    }
}

/// Pure-data board slot filter matcher (read-only `&GameState`).
pub fn matches_slot_filter(
    state: &GameState,
    owner: PlayerId,
    slot_ref: SlotRef,
    filter: SlotFilter,
) -> bool {
    let slot = get_slot(state, owner, slot_ref);
    let Some(top_id) = slot.top_card() else {
        return false;
    };
    let def = card_def(state.cards[top_id as usize].def_id);
    match filter {
        SlotFilter::Any => true,
        SlotFilter::ActiveOnly => matches!(slot_ref, SlotRef::Active),
        SlotFilter::BenchOnly => matches!(slot_ref, SlotRef::Bench(_)),
        SlotFilter::HasDamage => slot.damage > 0,
        SlotFilter::BasicPokemon => def.kind == CardKind::Pokemon && def.stage == Stage::Basic,
        SlotFilter::BenchHasDamage => {
            matches!(slot_ref, SlotRef::Bench(_)) && slot.damage > 0
        }
        SlotFilter::DamagedRemainingHpAtMost(max) => {
            slot.damage > 0
                && query_max_hp(state, owner, slot_ref).saturating_sub(slot.damage) <= max
        }
        SlotFilter::IsType(et) => def.energy_type == et,
        SlotFilter::HasFlag(f) => def.flags.contains(f),
        SlotFilter::HasBasicEnergy => slot.energies.as_slice().iter().any(|&e| {
            card_def(state.cards[e as usize].def_id)
                .flags
                .contains(CardFlags::IS_BASIC_ENERGY)
        }),
        SlotFilter::BasicEligibleForRareCandy => {
            if def.stage != Stage::Basic || slot.played_turn >= state.turn || state.turn <= 2 {
                return false;
            }
            let Some(hooks) = script_hooks() else {
                return false;
            };
            // Must have a matching Stage 2 in owner's hand
            state.players[owner as usize]
                .hand
                .as_slice()
                .iter()
                .any(|&h| {
                    let h_def = state.cards[h as usize].def_id;
                    (hooks.can_rare_candy_evolve)(state, def.id, h_def)
                })
        }
    }
}

/// Query whether a Pokémon's Abilities are currently locked (read-only `&GameState`).
pub fn query_ability_locked(state: &GameState, owner: PlayerId, slot: SlotRef) -> bool {
    if state.ability_lock_counter > 0 {
        return true;
    }
    if let Some(hooks) = script_hooks() {
        return (hooks.query_ability_locked)(state, owner, slot);
    }
    false
}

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

    if let Some(hooks) = script_hooks() {
        hp = (hooks.query_max_hp)(state, owner, slot, hp);
    }

    hp
}

/// Query dynamic bench limit for a player via CheckBenchLimit hooks (read-only `&GameState`).
pub fn query_bench_limit(state: &GameState, player: PlayerId) -> u8 {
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

    if let Some(hooks) = script_hooks() {
        limit = (hooks.query_bench_limit)(state, player, limit);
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
    let mut cost = def.retreat_cost;
    if let Some(hooks) = script_hooks() {
        cost = (hooks.query_retreat_cost)(state, player, cost);
    }
    cost
}

/// Count provided energy by type + wildcard `ANY` count for a Pokémon slot (read-only `&GameState`).
/// Fast path: Basic Energies never invoke script hooks.
pub fn query_provided_energy_ext(
    state: &GameState,
    slot: &PokemonSlot,
) -> ([u8; EnergyType::COUNT], u8) {
    let mut counts = [0u8; EnergyType::COUNT];
    let mut any_count = 0u8;
    for &inst_id in slot.energies.as_slice() {
        let def = card_def(state.cards[inst_id as usize].def_id);
        if def.kind == CardKind::Energy {
            if def.flags.contains(CardFlags::IS_BASIC_ENERGY) {
                counts[def.energy_type.idx()] = counts[def.energy_type.idx()].saturating_add(1);
            } else if let Some(hooks) = script_hooks() {
                (hooks.query_special_energy)(state, slot, def.id, &mut counts, &mut any_count);
            } else {
                counts[def.energy_type.idx()] = counts[def.energy_type.idx()].saturating_add(1);
            }
        }
    }
    (counts, any_count)
}

/// Count provided energy by type for a Pokémon slot (read-only `&GameState`).
pub fn query_provided_energy(state: &GameState, slot: &PokemonSlot) -> [u8; EnergyType::COUNT] {
    query_provided_energy_ext(state, slot).0
}

/// Apply an `AttackCostModifier` to a printed cost and check payment.
///
/// `any_count` is the number of any-type Energy provided by Special Energy;
/// it behaves like `DiscountAny` because those Energy can pay any requirement.
pub fn can_pay_attack_cost(
    provided: &[u8; EnergyType::COUNT],
    base: &[EnergyType],
    modifier: AttackCostModifier,
    any_count: u8,
) -> bool {
    let mut buf = [EnergyType::Colorless; 8];
    let mut n = 0usize;
    let source = match modifier {
        AttackCostModifier::Override(cost) => cost,
        _ => base,
    };
    for &c in source.iter().take(8) {
        buf[n] = c;
        n += 1;
    }
    let mut discount_any = any_count;
    match modifier {
        AttackCostModifier::None => {}
        AttackCostModifier::DiscountAny(x) => {
            discount_any = discount_any.saturating_add(x);
        }
        AttackCostModifier::DiscountColorless(x) => {
            let mut left = x;
            let mut w = 0usize;
            for r in 0..n {
                if left > 0 && buf[r] == EnergyType::Colorless {
                    left -= 1;
                } else {
                    buf[w] = buf[r];
                    w += 1;
                }
            }
            n = w;
        }
        AttackCostModifier::SurchargeColorless(x) => {
            for _ in 0..x {
                if n >= 8 {
                    break;
                }
                buf[n] = EnergyType::Colorless;
                n += 1;
            }
        }
        AttackCostModifier::Override(_) => {}
    }
    can_pay_energy_cost_with_discount(provided, &buf[..n], discount_any)
}

/// Check whether `provided` energy counts satisfy `cost` with `discount` any-type reductions.
pub fn can_pay_energy_cost_with_discount(
    provided: &[u8; EnergyType::COUNT],
    cost: &[EnergyType],
    discount: u8,
) -> bool {
    if discount == 0 {
        return can_pay_energy_cost(provided, cost);
    }
    if cost.len() <= discount as usize {
        return true;
    }
    // Try waiving 1 cost requirement of any type (handles Sparkling Crystal's 1-energy any-type reduction exactly)
    let mut reduced = [EnergyType::Colorless; 8];
    let n = cost.len().min(8);
    for skip in 0..n {
        let mut k = 0;
        for (i, &c) in cost.iter().take(n).enumerate() {
            if i != skip {
                reduced[k] = c;
                k += 1;
            }
        }
        if can_pay_energy_cost_with_discount(provided, &reduced[..k], discount - 1) {
            return true;
        }
    }
    false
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
    if def.flags.contains(CardFlags::IS_ACE_SPEC) {
        if let Some(hooks) = script_hooks() {
            if (hooks.query_cannot_play_ace_spec)(state, player) {
                return false;
            }
        }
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
            if let Some(hooks) = script_hooks() {
                if (hooks.query_cannot_play_items)(state, player) {
                    return false;
                }
            }
            if def_id == CARD_PROBE_DISCARD_DRAW {
                return pl.hand.len() >= 3;
            }
            if def.script != 0 {
                if let Some(hooks) = script_hooks() {
                    return (hooks.can_play_trainer)(state, player, def_id);
                }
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
            if def.script != 0 {
                if let Some(hooks) = script_hooks() {
                    return (hooks.can_play_trainer)(state, player, def_id);
                }
            }
            true
        }
        Some(TrainerKind::Stadium) => {
            if pl.stadium_played_turn == state.turn {
                return false;
            }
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
                ModifierKind::PreventAttackDamageAtMostNextTurn(max) => {
                    if damage <= max {
                        return None;
                    }
                }
                ModifierKind::DamageReductionNextTurn(red) => {
                    damage = damage.saturating_sub(red);
                }
                _ => {}
            }
        }
        if let Some(hooks) = script_hooks() {
            damage = (hooks.query_incoming_damage)(state, _attacker, target_owner, target_slot, damage)?;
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

    let weakness = if let Some(hooks) = script_hooks() {
        (hooks.query_weakness)(state, target_owner, SlotRef::Active, target_def.weakness)
    } else {
        target_def.weakness
    };
    let extra_type = script_hooks().and_then(|h| {
        (h.query_attack_extra_type)(state, attacker_owner, SlotRef::Active)
    });
    if weakness.is_some() && (weakness == Some(atk_type) || weakness == extra_type) {
        damage = damage.saturating_mul(2);
    }
    if let Some((res_type, res_val)) = target_def.resistance {
        if res_type == atk_type {
            damage = damage.saturating_sub(res_val);
        }
    }
    damage
}

/// Heal up to `amount` damage from a slot, clamped at the current damage.
///
/// Runs the `query_heal_amount` script hook first (Legendary Trench doubles the
/// amount) and records `healed_turn` so "healed this turn" conditions can be
/// queried. Returns the amount actually healed.
pub fn heal_slot(state: &mut GameState, owner: PlayerId, slot: SlotRef, amount: u16) -> u16 {
    if amount == 0 {
        return 0;
    }
    if get_slot(state, owner, slot)
        .modifiers
        .as_slice()
        .iter()
        .any(|m| m.kind == ModifierKind::CannotBeHealed)
    {
        return 0;
    }
    let mut amt = amount;
    if let Some(hooks) = script_hooks() {
        amt = (hooks.query_heal_amount)(state, owner, slot, amt);
    }
    let turn = state.turn;
    let s = get_slot_mut(state, owner, slot);
    let healed = amt.min(s.damage);
    s.damage -= healed;
    if healed > 0 {
        s.healed_turn = turn;
    }
    healed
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
    let defender = opponent(attacker);
    let defender_is_ex_or_v = state.players[defender as usize]
        .active
        .top_card()
        .map_or(false, |c| {
            let def = card_def(state.cards[c as usize].def_id);
            def.flags.contains(CardFlags::IS_EX)
                || def.name.ends_with(" V")
                || def.name.ends_with("VMAX")
                || def.name.ends_with("VSTAR")
        });
    if defender_is_ex_or_v {
        for m in state.players[attacker as usize].modifiers.as_slice() {
            if let ModifierKind::AttackDamageBonusVsEx(b) = m.kind {
                bonus = bonus.saturating_add(b);
            }
        }
    }
    if let Some(hooks) = script_hooks() {
        bonus = (hooks.query_outgoing_damage_bonus)(state, attacker, bonus);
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
