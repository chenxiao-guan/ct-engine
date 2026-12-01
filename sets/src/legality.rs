//! Standard deck legality with rotation-profile support.
//!
//! Rotated cards remain in the database (so Functional Card IDs never shift),
//! but are flagged `CardFlags::IS_ROTATED`. A `FormatProfile` decides whether
//! those flags are enforced.

use ct_core::cards::card_def;
use ct_core::types::{CardDefId, CardFlags, DECK_SIZE};

use crate::generated_cards::ACTIVE_REGULATION_MARKS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatProfile {
    /// Every print parsed into the database (G+H+I+J today).
    Current,
    /// Enforce the generated rotation flags (e.g. H+I+J for standard-2026).
    RotatedFiltered,
    /// No rotation/4-copy checks; intended for sandbox research.
    Unlimited,
}

/// Which regulation marks the currently generated database treats as active.
pub fn active_regulation_marks() -> &'static [&'static str] {
    &ACTIVE_REGULATION_MARKS
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeckValidationError {
    pub index: usize,
    pub card: CardDefId,
    pub reason: &'static str,
}

impl core::fmt::Display for DeckValidationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "card #{} '{}' (id {}): {}",
            self.index,
            card_def(self.card).name,
            self.card,
            self.reason
        )
    }
}

impl std::error::Error for DeckValidationError {}

/// Validate a 60-card deck under a format profile.
///
/// Checks card IDs, the 60-card size, the 4-copy rule (Basic Energy exempt),
/// the single ACE SPEC rule, and rotation when `RotatedFiltered` is selected.
pub fn validate_deck(
    deck: &[CardDefId; DECK_SIZE],
    profile: FormatProfile,
) -> Result<(), DeckValidationError> {
    let mut name_counts = [0u8; u16::MAX as usize + 1];
    let mut ace_specs = 0u8;
    for (index, &id) in deck.iter().enumerate() {
        if (id as usize) >= crate::generated_cards::NUM_STANDARD_CARDS {
            return Err(DeckValidationError {
                index,
                card: id,
                reason: "card id outside the Standard database",
            });
        }
        let def = card_def(id);
        if profile == FormatProfile::Unlimited {
            continue;
        }
        if profile == FormatProfile::RotatedFiltered && def.flags.contains(CardFlags::IS_ROTATED) {
            return Err(DeckValidationError {
                index,
                card: id,
                reason: "card is rotated out of this Standard profile",
            });
        }
        if def.flags.contains(CardFlags::IS_ACE_SPEC) {
            ace_specs += 1;
            if ace_specs > 1 {
                return Err(DeckValidationError {
                    index,
                    card: id,
                    reason: "more than 1 ACE SPEC card",
                });
            }
        }
        if !def.flags.contains(CardFlags::IS_BASIC_ENERGY) {
            let c = &mut name_counts[def.name_id as usize];
            *c += 1;
            if *c > 4 {
                return Err(DeckValidationError {
                    index,
                    card: id,
                    reason: "more than 4 copies of this card name",
                });
            }
        }
    }
    Ok(())
}

/// Number of cards in `deck` that are flagged rotated under the current
/// generated rotation profile.
pub fn rotated_count(deck: &[CardDefId; DECK_SIZE]) -> usize {
    deck.iter()
        .filter(|&&id| card_def(id).flags.contains(CardFlags::IS_ROTATED))
        .count()
}
