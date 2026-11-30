//! Standard Supporter card scripts shard (all Supporters from `tools/gen_carddb/shards/supporters.json`).

use ct_core::cards::CardDef;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, PlayerId};

use crate::generated_cards::NUM_STANDARD_CARDS;

pub const fn patch(_cards: &mut [CardDef; NUM_STANDARD_CARDS]) {}

pub fn can_play(_state: &GameState, _player: PlayerId, _def_id: CardDefId) -> Option<bool> {
    None
}

pub fn play(_state: &mut GameState, _player: PlayerId, _def_id: CardDefId) -> bool {
    false
}
