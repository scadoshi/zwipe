//! The card roles a deck can set a target count for.

use crate::domain::card::card_role::CardRole;

/// A card role with a target count on the deck. Lands have their own target, and the other roles
/// depend too much on the deck to aim for a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TargetRole {
    /// Mana ahead of the curve.
    Ramp,
    /// Extra cards.
    Draw,
    /// Answers to one threat.
    Removal,
    /// Answers to the whole board.
    Wipe,
}

impl TargetRole {
    /// Every role with a target, in the order a deck shows them.
    pub const ALL: [Self; 4] = [Self::Ramp, Self::Draw, Self::Removal, Self::Wipe];

    /// The card role this target counts.
    #[must_use]
    pub fn card_role(self) -> CardRole {
        match self {
            Self::Ramp => CardRole::Ramp,
            Self::Draw => CardRole::Draw,
            Self::Removal => CardRole::Removal,
            Self::Wipe => CardRole::Wipe,
        }
    }
}
