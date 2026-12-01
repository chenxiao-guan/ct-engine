//! Mega Evolution (I/J) Trainers & Special Energies shard (`tools/gen_carddb/shards/mega_trainers.json`).

use ct_core::cards::CardDef;
use ct_core::state::{GameState, PokemonSlot};
use ct_core::types::{CardDefId, EnergyType, PlayerId, SlotRef};

use crate::generated_cards::NUM_STANDARD_CARDS;

pub const fn patch(_cards: &mut [CardDef; NUM_STANDARD_CARDS]) {}

pub fn can_play(_state: &GameState, _player: PlayerId, _def_id: CardDefId) -> Option<bool> {
    None
}

pub fn play(_state: &mut GameState, _player: PlayerId, _def_id: CardDefId) -> bool {
    false
}

pub fn can_use_stadium(_state: &GameState, _player: PlayerId, _def_id: CardDefId) -> bool {
    false
}

pub fn use_stadium(_state: &mut GameState, _player: PlayerId, _def_id: CardDefId) -> bool {
    false
}

pub fn query_max_hp(_state: &GameState, _owner: PlayerId, _slot: SlotRef, hp: u16) -> u16 {
    hp
}

pub fn query_retreat_cost(_state: &GameState, _player: PlayerId, cost: u8) -> u8 {
    cost
}

pub fn query_outgoing_damage_bonus(_state: &GameState, _attacker: PlayerId, bonus: i16) -> i16 {
    bonus
}

pub fn query_incoming_damage(
    _state: &GameState,
    _attacker: PlayerId,
    _target_owner: PlayerId,
    _target_slot: SlotRef,
    damage: u16,
) -> Option<u16> {
    Some(damage)
}

pub fn on_after_damage(
    _state: &mut GameState,
    _attacker: PlayerId,
    _target_owner: PlayerId,
    _target_slot: SlotRef,
    _final_dmg: u16,
) {
}

pub fn query_special_energy(
    _state: &GameState,
    _slot: &PokemonSlot,
    _def_id: CardDefId,
    _counts: &mut [u8; EnergyType::COUNT],
    _any_count: &mut u8,
) -> bool {
    false
}

pub fn on_energy_attached(
    _state: &mut GameState,
    _player: PlayerId,
    _slot: SlotRef,
    _def_id: CardDefId,
) {
}
