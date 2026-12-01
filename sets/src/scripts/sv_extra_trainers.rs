//! Remaining Scarlet & Violet (G/H/I) Trainers unlocked by the 6 new core hooks (`tools/gen_carddb/shards/sv_extra_trainers.json`).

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

pub fn query_incoming_damage(
    _state: &GameState,
    _attacker: PlayerId,
    _target_owner: PlayerId,
    _target_slot: SlotRef,
    damage: u16,
) -> Option<u16> {
    Some(damage)
}

pub fn query_outgoing_damage_bonus(_state: &GameState, _attacker: PlayerId, bonus: i16) -> i16 {
    bonus
}
