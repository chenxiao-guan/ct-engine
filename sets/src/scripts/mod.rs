//! Modular card-script shards for conflict-free parallel implementation across the Standard pool.

use ct_core::cards::CardDef;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, PlayerId, SlotRef};

use crate::generated_cards::NUM_STANDARD_CARDS;

pub mod items;
pub mod pokemon_a;
pub mod pokemon_b;
pub mod pokemon_c;
pub mod special_mechanics;
pub mod supporters;
pub mod tools_stadiums;

pub const fn patch_all_scripts(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    items::patch(cards);
    supporters::patch(cards);
    tools_stadiums::patch(cards);
    pokemon_a::patch(cards);
    pokemon_b::patch(cards);
    pokemon_c::patch(cards);
    special_mechanics::patch(cards);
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
    tools_stadiums::can_play(state, player, def_id)
}

pub fn play_trainer(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    special_mechanics::play_item(state, player, def_id)
        || items::play(state, player, def_id)
        || supporters::play(state, player, def_id)
        || tools_stadiums::play(state, player, def_id)
}

pub fn can_use_stadium(state: &GameState, player: PlayerId, def_id: CardDefId) -> bool {
    tools_stadiums::can_use_stadium(state, player, def_id)
}

pub fn use_stadium(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    tools_stadiums::use_stadium(state, player, def_id)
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
}

pub fn on_evolve(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    pokemon_a::on_evolve(state, player, slot, def_id)
        || pokemon_b::on_evolve(state, player, slot, def_id)
        || pokemon_c::on_evolve(state, player, slot, def_id)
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
}

pub fn query_max_hp(state: &GameState, owner: PlayerId, slot: SlotRef, hp: u16) -> u16 {
    let hp = tools_stadiums::query_max_hp(state, owner, slot, hp);
    let hp = pokemon_a::query_max_hp(state, owner, slot, hp);
    let hp = pokemon_b::query_max_hp(state, owner, slot, hp);
    pokemon_c::query_max_hp(state, owner, slot, hp)
}

pub fn query_retreat_cost(state: &GameState, player: PlayerId, cost: u8) -> u8 {
    let cost = tools_stadiums::query_retreat_cost(state, player, cost);
    let cost = pokemon_a::query_retreat_cost(state, player, cost);
    let cost = pokemon_b::query_retreat_cost(state, player, cost);
    pokemon_c::query_retreat_cost(state, player, cost)
}

pub fn query_outgoing_damage_bonus(state: &GameState, attacker: PlayerId, bonus: i16) -> i16 {
    let bonus = tools_stadiums::query_outgoing_damage_bonus(state, attacker, bonus);
    let bonus = pokemon_a::query_outgoing_damage_bonus(state, attacker, bonus);
    let bonus = pokemon_b::query_outgoing_damage_bonus(state, attacker, bonus);
    pokemon_c::query_outgoing_damage_bonus(state, attacker, bonus)
}
