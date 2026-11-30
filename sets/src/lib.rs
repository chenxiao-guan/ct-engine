pub mod decks;
pub mod generated_cards;
pub mod primitives;
pub mod scripts;
pub mod standard;

pub use decks::{
    DECK_CHARIZARD_PIDGEOT, DECK_DRAGAPULT, DECK_GARDEVOIR, DECK_RAGING_BOLT, all_meta_decks,
    parse_ptcgl_decklist,
};
pub use standard::{STANDARD_CARDS, init_standard};
