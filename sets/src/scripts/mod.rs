//! Modular card-script shards for conflict-free parallel implementation across the G+H+I+J Standard pool.

use ct_core::cards::{AttackCostModifier, CardDef};
use ct_core::state::{GameState, PokemonSlot};
use ct_core::types::{CardDefId, EnergyType, PlayerId, SlotRef};

use crate::generated_cards::NUM_STANDARD_CARDS;

pub mod items;
pub mod mega_pokemon_a;
pub mod mega_pokemon_b;
pub mod mega_trainers;
pub mod pokemon_a;
pub mod pokemon_b;
pub mod pokemon_c;
pub mod special_mechanics;
pub mod sun_moon;
pub mod supporters;
pub mod sv_extra_trainers;
pub mod tools_stadiums;

pub const fn patch_all_scripts(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    items::patch(cards);
    supporters::patch(cards);
    tools_stadiums::patch(cards);
    sv_extra_trainers::patch(cards);
    mega_trainers::patch(cards);
    pokemon_a::patch(cards);
    pokemon_b::patch(cards);
    pokemon_c::patch(cards);
    mega_pokemon_a::patch(cards);
    mega_pokemon_b::patch(cards);
    special_mechanics::patch(cards);
    sun_moon::patch(cards);
}

pub fn can_play_trainer(state: &GameState, player: PlayerId, def_id: CardDefId) -> Option<bool> {
    if let Some(v) = special_mechanics::can_play_item(state, player, def_id) {
        return Some(v);
    }
    if let Some(v) = items::can_play(state, player, def_id) {
        return Some(v);
    }
    if let Some(v) = supporters::can_play(state, player, def_id) {
        return Some(v);
    }
    if let Some(v) = tools_stadiums::can_play(state, player, def_id) {
        return Some(v);
    }
    if let Some(v) = sv_extra_trainers::can_play(state, player, def_id) {
        return Some(v);
    }
    if let Some(v) = mega_trainers::can_play(state, player, def_id) {
        return Some(v);
    }
    sun_moon::can_play(state, player, def_id)
}

pub fn play_trainer(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    special_mechanics::play_item(state, player, def_id)
        || items::play(state, player, def_id)
        || supporters::play(state, player, def_id)
        || tools_stadiums::play(state, player, def_id)
        || sv_extra_trainers::play(state, player, def_id)
        || mega_trainers::play(state, player, def_id)
        || sun_moon::play(state, player, def_id)
}

pub fn can_use_stadium(state: &GameState, player: PlayerId, def_id: CardDefId) -> bool {
    tools_stadiums::can_use_stadium(state, player, def_id)
        || sv_extra_trainers::can_use_stadium(state, player, def_id)
        || mega_trainers::can_use_stadium(state, player, def_id)
}

pub fn use_stadium(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    tools_stadiums::use_stadium(state, player, def_id)
        || sv_extra_trainers::use_stadium(state, player, def_id)
        || mega_trainers::use_stadium(state, player, def_id)
}

pub fn can_use_ability(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    pokemon_a::can_use_ability(state, player, slot, def_id)
        || pokemon_b::can_use_ability(state, player, slot, def_id)
        || pokemon_c::can_use_ability(state, player, slot, def_id)
        || mega_pokemon_a::can_use_ability(state, player, slot, def_id)
        || mega_pokemon_b::can_use_ability(state, player, slot, def_id)
        || sun_moon::can_use_ability(state, player, slot, def_id)
}

pub fn use_ability(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    pokemon_a::use_ability(state, player, slot, def_id)
        || pokemon_b::use_ability(state, player, slot, def_id)
        || pokemon_c::use_ability(state, player, slot, def_id)
        || mega_pokemon_a::use_ability(state, player, slot, def_id)
        || mega_pokemon_b::use_ability(state, player, slot, def_id)
        || sun_moon::use_ability(state, player, slot, def_id)
}

pub fn on_evolve(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    special_mechanics::on_evolve_global(state, player, slot, def_id)
        || pokemon_a::on_evolve(state, player, slot, def_id)
        || pokemon_b::on_evolve(state, player, slot, def_id)
        || pokemon_c::on_evolve(state, player, slot, def_id)
        || mega_pokemon_a::on_evolve(state, player, slot, def_id)
        || mega_pokemon_b::on_evolve(state, player, slot, def_id)
        || sun_moon::on_evolve(state, player, slot, def_id)
}

pub fn on_bench(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    pokemon_a::on_bench(state, player, slot, def_id)
        || pokemon_b::on_bench(state, player, slot, def_id)
        || pokemon_c::on_bench(state, player, slot, def_id)
        || mega_pokemon_a::on_bench(state, player, slot, def_id)
        || mega_pokemon_b::on_bench(state, player, slot, def_id)
        || sun_moon::on_bench(state, player, slot, def_id)
}

pub fn execute_attack(
    state: &mut GameState,
    attacker: PlayerId,
    def_id: CardDefId,
    attack_idx: usize,
) -> bool {
    pokemon_a::execute_attack(state, attacker, def_id, attack_idx)
        || pokemon_b::execute_attack(state, attacker, def_id, attack_idx)
        || pokemon_c::execute_attack(state, attacker, def_id, attack_idx)
        || mega_pokemon_a::execute_attack(state, attacker, def_id, attack_idx)
        || mega_pokemon_b::execute_attack(state, attacker, def_id, attack_idx)
        || sun_moon::execute_attack(state, attacker, def_id, attack_idx)
}

pub fn query_heal_amount(state: &GameState, owner: PlayerId, slot: SlotRef, amount: u16) -> u16 {
    tools_stadiums::query_heal_amount(state, owner, slot, amount)
}

pub fn query_attack_cost(
    state: &GameState,
    player: PlayerId,
    def_id: ct_core::types::CardDefId,
    attack_idx: usize,
) -> AttackCostModifier {
    special_mechanics::query_attack_cost(state, player, def_id, attack_idx)
}

pub fn query_cannot_play_items(state: &GameState, player: PlayerId) -> bool {
    special_mechanics::query_cannot_play_items(state, player)
}

pub fn query_can_evolve(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    evo_def_id: CardDefId,
) -> bool {
    special_mechanics::query_can_evolve(state, player, slot, evo_def_id)
}

pub fn query_can_use_attack(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
    attack_idx: usize,
) -> bool {
    special_mechanics::query_can_use_attack(state, player, slot, def_id, attack_idx)
}

pub fn query_condition_immune(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
    cond: u8,
) -> bool {
    special_mechanics::query_condition_immune(state, owner, slot, cond)
}

pub fn on_bench_placed(state: &mut GameState, player: PlayerId, slot: SlotRef, def_id: CardDefId) {
    special_mechanics::on_bench_placed(state, player, slot, def_id);
}

pub fn on_switch(state: &mut GameState, player: PlayerId, from: SlotRef, to: SlotRef) {
    special_mechanics::on_switch(state, player, from, to);
    sun_moon::on_switch(state, player, from, to);
}

pub fn query_weakness(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
    default: Option<EnergyType>,
) -> Option<EnergyType> {
    special_mechanics::query_weakness(state, owner, slot, default)
}

pub fn query_prevent_counter_placement(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
) -> bool {
    special_mechanics::query_prevent_counter_placement(state, owner, slot)
}

pub fn query_cannot_play_ace_spec(state: &GameState, player: PlayerId) -> bool {
    special_mechanics::query_cannot_play_ace_spec(state, player)
}

pub fn on_incoming_damage_final(
    state: &mut GameState,
    attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    damage: u16,
) -> u16 {
    let damage =
        special_mechanics::on_incoming_damage_final(state, attacker, target_owner, target_slot, damage);
    sun_moon::on_incoming_damage_final(state, attacker, target_owner, target_slot, damage)
}

pub fn query_attack_extra_type(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
) -> Option<EnergyType> {
    special_mechanics::query_attack_extra_type(state, owner, slot)
}

pub fn query_cannot_return_pokemon_to_hand(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
) -> bool {
    special_mechanics::query_cannot_return_pokemon_to_hand(state, owner, slot)
}

pub fn query_prevent_attack_effects(
    state: &GameState,
    owner: PlayerId,
    slot: SlotRef,
) -> bool {
    special_mechanics::query_prevent_attack_effects(state, owner, slot)
}

pub fn query_use_previous_attacks(state: &GameState, owner: PlayerId, slot: SlotRef) -> bool {
    special_mechanics::query_use_previous_attacks(state, owner, slot)
}

pub fn query_prevent_deck_discard(state: &GameState, owner: PlayerId) -> bool {
    special_mechanics::query_prevent_deck_discard(state, owner)
}

pub fn on_end_turn(state: &mut GameState, player: PlayerId) {
    special_mechanics::on_end_turn(state, player);
}

pub fn on_checkup(state: &mut GameState) {
    special_mechanics::on_checkup(state);
}

pub fn query_max_hp(state: &GameState, owner: PlayerId, slot: SlotRef, hp: u16) -> u16 {
    let hp = tools_stadiums::query_max_hp(state, owner, slot, hp);
    let hp = mega_trainers::query_max_hp(state, owner, slot, hp);
    let hp = pokemon_a::query_max_hp(state, owner, slot, hp);
    let hp = pokemon_b::query_max_hp(state, owner, slot, hp);
    let hp = pokemon_c::query_max_hp(state, owner, slot, hp);
    let hp = mega_pokemon_a::query_max_hp(state, owner, slot, hp);
    mega_pokemon_b::query_max_hp(state, owner, slot, hp)
}

pub fn query_retreat_cost(state: &GameState, player: PlayerId, cost: u8) -> u8 {
    let cost = tools_stadiums::query_retreat_cost(state, player, cost);
    let cost = mega_trainers::query_retreat_cost(state, player, cost);
    let cost = pokemon_a::query_retreat_cost(state, player, cost);
    let cost = pokemon_b::query_retreat_cost(state, player, cost);
    let cost = pokemon_c::query_retreat_cost(state, player, cost);
    let cost = mega_pokemon_a::query_retreat_cost(state, player, cost);
    let cost = mega_pokemon_b::query_retreat_cost(state, player, cost);
    sun_moon::query_retreat_cost(state, player, cost)
}

pub fn query_outgoing_damage_bonus(state: &GameState, attacker: PlayerId, bonus: i16) -> i16 {
    let bonus = tools_stadiums::query_outgoing_damage_bonus(state, attacker, bonus);
    let bonus = sv_extra_trainers::query_outgoing_damage_bonus(state, attacker, bonus);
    let bonus = mega_trainers::query_outgoing_damage_bonus(state, attacker, bonus);
    let bonus = pokemon_a::query_outgoing_damage_bonus(state, attacker, bonus);
    let bonus = pokemon_b::query_outgoing_damage_bonus(state, attacker, bonus);
    let bonus = pokemon_c::query_outgoing_damage_bonus(state, attacker, bonus);
    let bonus = mega_pokemon_a::query_outgoing_damage_bonus(state, attacker, bonus);
    mega_pokemon_b::query_outgoing_damage_bonus(state, attacker, bonus)
}

pub fn query_incoming_damage(
    state: &GameState,
    attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    damage: u16,
) -> Option<u16> {
    let d = special_mechanics::query_incoming_damage(state, attacker, target_owner, target_slot, damage)?;
    let d = sv_extra_trainers::query_incoming_damage(state, attacker, target_owner, target_slot, d)?;
    let d = mega_trainers::query_incoming_damage(state, attacker, target_owner, target_slot, d)?;
    sun_moon::query_incoming_damage(state, attacker, target_owner, target_slot, d)
}

pub fn on_after_damage(
    state: &mut GameState,
    attacker: PlayerId,
    target_owner: PlayerId,
    target_slot: SlotRef,
    final_dmg: u16,
) {
    special_mechanics::on_after_damage(state, attacker, target_owner, target_slot, final_dmg);
    mega_trainers::on_after_damage(state, attacker, target_owner, target_slot, final_dmg);
    sun_moon::on_after_damage(state, attacker, target_owner, target_slot, final_dmg);
}

pub fn query_special_energy(
    state: &GameState,
    slot: &PokemonSlot,
    def_id: CardDefId,
    counts: &mut [u8; EnergyType::COUNT],
    any_count: &mut u8,
) {
    if !mega_trainers::query_special_energy(state, slot, def_id, counts, any_count) {
        if !sun_moon::query_special_energy(state, slot, def_id, counts, any_count) {
            special_mechanics::query_special_energy(state, slot, def_id, counts, any_count);
        }
    }
}

pub fn on_energy_attached(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) {
    special_mechanics::on_energy_attached(state, player, slot, def_id);
    mega_trainers::on_energy_attached(state, player, slot, def_id);
    sun_moon::on_energy_attached(state, player, slot, def_id);
}
