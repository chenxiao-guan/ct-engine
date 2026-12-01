//! Mega Evolution (I/J) Pokémon shard A (`tools/gen_carddb/shards/mega_pokemon_a.json`).

use ct_core::cards::CardDef;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, PlayerId, SlotRef};

use crate::generated_cards::NUM_STANDARD_CARDS;

pub const fn patch(_cards: &mut [CardDef; NUM_STANDARD_CARDS]) {}

pub fn can_use_ability(
    _state: &GameState,
    _player: PlayerId,
    _slot: SlotRef,
    _def_id: CardDefId,
) -> bool {
    false
}

pub fn use_ability(
    _state: &mut GameState,
    _player: PlayerId,
    _slot: SlotRef,
    _def_id: CardDefId,
) -> bool {
    false
}

pub fn on_evolve(
    _state: &mut GameState,
    _player: PlayerId,
    _slot: SlotRef,
    _def_id: CardDefId,
) -> bool {
    false
}

pub fn on_bench(
    _state: &mut GameState,
    _player: PlayerId,
    _slot: SlotRef,
    _def_id: CardDefId,
) -> bool {
    false
}

pub fn execute_attack(
    _state: &mut GameState,
    _attacker: PlayerId,
    _def_id: CardDefId,
    _attack_idx: usize,
) -> bool {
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
