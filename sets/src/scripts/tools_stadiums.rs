//! Standard Tool, Stadium, and Special Energy scripts shard (`tools/gen_carddb/shards/tools_stadiums.json`).

use ct_core::cards::CardDef;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, PlayerId, SlotRef};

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
