//! Where one showing of a deck card sits on the deck page: the card in one group.
//!
//! A grouping can show one deck card in several groups (Card role puts a removal creature with a
//! sacrifice ability under three roles). What a reader does to one of those showings stays on it:
//! its hover, its pin, its open row, its face and the keyboard cursor's stop are a [`Spot`]'s. What
//! belongs to the deck card itself (its Star, its Flag, its quantity, the details drawer's card) is
//! still the card's, so every showing agrees on it.

use std::fmt;
use std::num::ParseIntError;
use std::str::FromStr;

use uuid::Uuid;

/// One showing of a card on the deck page: the card's printing and the group it shows in.
///
/// The group is its key folded to a number ([`GroupId::of`]), so a spot is `Copy` like the card id
/// it stands beside. Two groups whose keys fold alike would share their spots; the fold is 64 bits
/// over a page's few dozen keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Spot {
    /// The group the card shows in.
    group: GroupId,
    /// The printing's Scryfall id.
    card: Uuid,
}

/// A deck page group's key, folded to a number with 64-bit FNV-1a.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(u64);

/// FNV-1a's 64-bit offset basis.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a's 64-bit prime.
const FNV_PRIME: u64 = 0x0100_0000_01b3;

impl GroupId {
    /// The id of the group keyed `key`: a deck page section's fold key, or the empty key for a
    /// host that shows its cards in one group.
    #[must_use]
    pub fn of(key: &str) -> Self {
        let folded = key.bytes().fold(FNV_OFFSET, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
        });
        Self(folded)
    }
}

impl Spot {
    /// Card `card` in the group `group`, as the page names it back (`data-group`).
    #[must_use]
    pub const fn at(group: GroupId, card: Uuid) -> Self {
        Self { group, card }
    }

    /// Card `card` in the group keyed `group`.
    #[must_use]
    pub fn new(group: &str, card: Uuid) -> Self {
        Self {
            group: GroupId::of(group),
            card,
        }
    }

    /// The printing's Scryfall id.
    #[must_use]
    pub const fn card(self) -> Uuid {
        self.card
    }

    /// The same showing of another printing: a printing swap keeps the card in its group.
    #[must_use]
    pub const fn with_card(self, card: Uuid) -> Self {
        Self { card, ..self }
    }

    /// The group the card shows in.
    #[must_use]
    pub const fn group(self) -> GroupId {
        self.group
    }

    /// Whether this is a showing in the group keyed `group`.
    #[must_use]
    pub fn in_group(self, group: &str) -> bool {
        self.group == GroupId::of(group)
    }

    /// The spot whose [`Spot::key`] is `key` for card `card`; `None` when `key` is not one of
    /// `card`'s spots.
    #[must_use]
    pub fn from_key(card: Uuid, key: Uuid) -> Option<Self> {
        let group = u64::try_from(card.as_u128() ^ key.as_u128()).ok()?;
        Some(Self {
            group: GroupId(group),
            card,
        })
    }

    /// `key` after card `from` became card `to` (a printing change or its Undo): `to` where it was
    /// `from`, the same showing of `to` where it was a showing of `from`, else unchanged. An open
    /// row or a face kept by card or by showing follows the card.
    #[must_use]
    pub fn follow(key: Uuid, from: Uuid, to: Uuid) -> Uuid {
        if key == from {
            return to;
        }
        Self::from_key(from, key).map_or(key, |spot| spot.with_card(to).key())
    }

    /// The spot as one id, for state a host keeps by `Uuid` (an open row, a shown face): the
    /// card's id with the group folded into its low half. Two showings of one card differ; one
    /// spot always gives the same id. It is not the card's id, so nothing finds a card by it.
    #[must_use]
    pub fn key(self) -> Uuid {
        Uuid::from_u128(self.card.as_u128() ^ u128::from(self.group.0))
    }
}

impl fmt::Display for GroupId {
    /// Sixteen hex digits, as the page's `data-group` attribute carries it beside a card's
    /// `data-row`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl FromStr for GroupId {
    type Err = ParseIntError;

    /// A group id as [`GroupId`]'s `Display` writes it.
    fn from_str(hex: &str) -> Result<Self, Self::Err> {
        u64::from_str_radix(hex, 16).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(n: u128) -> Uuid {
        Uuid::from_u128(n << 64 | n)
    }

    #[test]
    fn one_card_in_two_groups_is_two_spots() {
        let a = Spot::new("Counters", card(7));
        let b = Spot::new("Tokens", card(7));
        assert_ne!(a, b);
        assert_ne!(a.key(), b.key(), "each showing keeps its own state");
        assert_eq!(a.card(), b.card(), "both show the one deck card");
        assert!(a.in_group("Counters") && !a.in_group("Tokens"));
    }

    #[test]
    fn a_spot_is_the_same_on_every_render() {
        let made = Spot::new("Creatures", card(3));
        assert_eq!(made, Spot::new("Creatures", card(3)));
        assert_eq!(made.key(), Spot::new("Creatures", card(3)).key());
        assert_ne!(
            made.key(),
            card(3),
            "the key is never taken for the card's id"
        );
    }

    #[test]
    fn a_spot_reads_back_from_its_key() {
        let spot = Spot::new("Tokens", card(5));
        assert_eq!(Spot::from_key(card(5), spot.key()), Some(spot));
        assert_eq!(
            Spot::from_key(card(6), spot.key()),
            None,
            "another card's key is not one of its spots"
        );
    }

    #[test]
    fn an_open_showing_follows_its_card_to_a_new_printing() {
        let open = Spot::new("Tokens", card(5));
        assert_eq!(
            Spot::follow(open.key(), card(5), card(6)),
            Spot::new("Tokens", card(6)).key()
        );
        assert_eq!(
            Spot::follow(card(5), card(5), card(6)),
            card(6),
            "a card-keyed row too"
        );
        let other = Spot::new("Tokens", card(8));
        assert_eq!(Spot::follow(other.key(), card(5), card(6)), other.key());
    }

    #[test]
    fn a_group_id_reads_back_as_the_page_writes_it() {
        let group = GroupId::of("Counters");
        assert_eq!(group.to_string().parse(), Ok(group));
        assert_eq!(group.to_string().len(), 16);
    }

    #[test]
    fn a_page_of_group_keys_folds_apart() {
        let keys = [
            "",
            "Creatures",
            "Artifacts",
            "Instants",
            "Sorceries",
            "Lands",
            "Aggression",
            "Counters",
            "Tokens",
            "Ramp",
            "Removal",
            "Draw",
            "0",
            "1",
            "2",
            "3",
            "WU",
            "UW",
        ];
        let mut ids: Vec<GroupId> = keys.iter().map(|k| GroupId::of(k)).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), keys.len());
    }
}
