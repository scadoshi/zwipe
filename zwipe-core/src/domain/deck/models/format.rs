//! Deck format classification for Magic: The Gathering.
//!
//! Each format defines deck-building rules: card pool legality, copy limits,
//! deck size constraints, and whether a commander is required.

use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::deck::TargetRole;

/// Error returned when parsing an invalid format string.
#[derive(Debug, Clone, Error)]
#[error("invalid format")]
pub struct InvalidFormat;

/// Magic: The Gathering deck format.
///
/// Variants match the field names in [`Legalities`](crate::domain::card::models::scryfall_data::legalities::Legalities) for direct lookup.
#[expect(missing_docs, reason = "the variants are the format names")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Standard,
    Future,
    Historic,
    Timeless,
    Gladiator,
    Pioneer,
    Modern,
    Legacy,
    Pauper,
    Vintage,
    Penny,
    Commander,
    Oathbreaker,
    StandardBrawl,
    Brawl,
    Alchemy,
    PauperCommander,
    Duel,
    OldSchool,
    Premodern,
    Predh,
    Explorer,
    HistoricBrawl,
}

impl Format {
    /// Returns the key used in the legalities JSONB (matches Legalities struct field names).
    #[must_use]
    pub fn to_legality_key(&self) -> &str {
        match self {
            Self::Standard => "standard",
            Self::Future => "future",
            Self::Historic => "historic",
            Self::Timeless => "timeless",
            Self::Gladiator => "gladiator",
            Self::Pioneer => "pioneer",
            Self::Modern => "modern",
            Self::Legacy => "legacy",
            Self::Pauper => "pauper",
            Self::Vintage => "vintage",
            Self::Penny => "penny",
            Self::Commander => "commander",
            Self::Oathbreaker => "oathbreaker",
            Self::StandardBrawl => "standardbrawl",
            Self::Brawl => "brawl",
            Self::Alchemy => "alchemy",
            Self::PauperCommander => "paupercommander",
            Self::Duel => "duel",
            Self::OldSchool => "oldschool",
            Self::Premodern => "premodern",
            Self::Predh => "predh",
            Self::Explorer => "explorer",
            Self::HistoricBrawl => "historicbrawl",
        }
    }

    /// Human-readable display name.
    #[must_use]
    pub fn display_name(&self) -> &str {
        match self {
            Self::Standard => "Standard",
            Self::Future => "Future",
            Self::Historic => "Historic",
            Self::Timeless => "Timeless",
            Self::Gladiator => "Gladiator",
            Self::Pioneer => "Pioneer",
            Self::Modern => "Modern",
            Self::Legacy => "Legacy",
            Self::Pauper => "Pauper",
            Self::Vintage => "Vintage",
            Self::Penny => "Penny Dreadful",
            Self::Commander => "Commander",
            Self::Oathbreaker => "Oathbreaker",
            Self::StandardBrawl => "Standard Brawl",
            Self::Brawl => "Brawl",
            Self::Alchemy => "Alchemy",
            Self::PauperCommander => "Pauper Commander",
            Self::Duel => "Duel Commander",
            Self::OldSchool => "Old School",
            Self::Premodern => "Premodern",
            Self::Predh => "PreDH",
            Self::Explorer => "Explorer",
            Self::HistoricBrawl => "Historic Brawl",
        }
    }

    /// The card pool this format draws from, for the picker's detail bullets.
    #[must_use]
    pub fn card_pool(&self) -> &'static str {
        match self {
            Self::Standard => "Recent premier sets; rotates yearly",
            Self::Future => "Spoiled cards from unreleased sets",
            Self::Historic => "Every card on Arena; non-rotating",
            Self::Timeless => "Every card on Arena; highest power",
            Self::Gladiator => "Every set on Arena",
            Self::Pioneer => "Return to Ravnica (2012) and newer",
            Self::Modern => "8th Edition (2003) forward, plus Modern Horizons",
            Self::Legacy | Self::Duel => "Nearly every card; eternal",
            Self::Pauper => "Only cards printed at common",
            Self::Vintage => "Nearly every card; some restricted",
            Self::Penny => "Cheapest cards on MTGO; rotates by price",
            Self::Commander => "Nearly every card ever printed",
            Self::Oathbreaker => "Nearly every card; Vintage-style pool",
            Self::StandardBrawl => "Standard-legal cards only",
            Self::Brawl => "Every card on Arena, including digital-only",
            Self::Alchemy => "Standard pool plus digital-only cards",
            Self::PauperCommander => "Commons only; uncommon commander",
            Self::OldSchool => "1993-1994 sets (Alpha onward)",
            Self::Premodern => "4th Edition through Scourge (1995-2003)",
            Self::Predh => "Sets before the first Commander product",
            Self::Explorer => "Pioneer-legal cards on Arena",
            Self::HistoricBrawl => "Every card on Arena; Brawl pool",
        }
    }

    /// Starting life total for this format.
    #[must_use]
    pub fn starting_life(&self) -> u32 {
        match self {
            Self::Commander | Self::Predh => 40,
            Self::PauperCommander => 30,
            Self::Brawl | Self::StandardBrawl | Self::HistoricBrawl => 25,
            Self::Standard
            | Self::Future
            | Self::Historic
            | Self::Timeless
            | Self::Gladiator
            | Self::Pioneer
            | Self::Modern
            | Self::Legacy
            | Self::Pauper
            | Self::Vintage
            | Self::Penny
            | Self::Oathbreaker
            | Self::Alchemy
            | Self::Duel
            | Self::OldSchool
            | Self::Premodern
            | Self::Explorer => 20,
        }
    }

    /// Combat damage from a single commander that loses the game, if the format
    /// uses the commander-damage rule. `None` means the format has no such rule.
    #[must_use]
    pub fn commander_damage(&self) -> Option<u32> {
        match self {
            Self::Commander | Self::Duel | Self::Predh => Some(21),
            Self::PauperCommander => Some(16),
            Self::Standard
            | Self::Future
            | Self::Historic
            | Self::Timeless
            | Self::Gladiator
            | Self::Pioneer
            | Self::Modern
            | Self::Legacy
            | Self::Pauper
            | Self::Vintage
            | Self::Penny
            | Self::Oathbreaker
            | Self::StandardBrawl
            | Self::Brawl
            | Self::Alchemy
            | Self::OldSchool
            | Self::Premodern
            | Self::Explorer
            | Self::HistoricBrawl => None,
        }
    }

    /// Minimum number of cards required by this format.
    #[must_use]
    pub fn min_cards(&self) -> Option<u32> {
        match self {
            // 100-card singletons: the commander formats plus Gladiator
            // (no commander; 100-card minimum).
            Self::Commander
            | Self::PauperCommander
            | Self::Duel
            | Self::Predh
            | Self::Brawl
            | Self::HistoricBrawl
            | Self::Gladiator => Some(100),
            // 60-card formats: the 60-card singletons + open-pool constructed.
            Self::StandardBrawl
            | Self::Oathbreaker
            | Self::Standard
            | Self::Pioneer
            | Self::Modern
            | Self::Legacy
            | Self::Vintage
            | Self::Pauper
            | Self::OldSchool
            | Self::Premodern
            | Self::Explorer
            | Self::Alchemy
            | Self::Historic
            | Self::Timeless
            | Self::Future
            | Self::Penny => Some(60),
        }
    }

    /// Maximum number of cards allowed by this format. `None` means no maximum.
    #[must_use]
    pub fn max_cards(&self) -> Option<u32> {
        match self {
            // Exactly-100 commander singleton formats. `Brawl` is Arena's
            // 100-card Brawl.
            Self::Commander
            | Self::PauperCommander
            | Self::Duel
            | Self::Predh
            | Self::Brawl
            | Self::HistoricBrawl => Some(100),
            // Exactly-60 singleton formats.
            Self::StandardBrawl | Self::Oathbreaker => Some(60),
            // Gladiator (100-min, no cap) and open-pool constructed: no maximum.
            Self::Standard
            | Self::Future
            | Self::Historic
            | Self::Timeless
            | Self::Gladiator
            | Self::Pioneer
            | Self::Modern
            | Self::Legacy
            | Self::Pauper
            | Self::Vintage
            | Self::Penny
            | Self::Alchemy
            | Self::OldSchool
            | Self::Premodern
            | Self::Explorer => None,
        }
    }

    /// Suggested land count when the user hasn't set an explicit target.
    ///
    /// Derived from the format's deck size: ~37 for 100-card formats, ~24 for
    /// 60-card formats. `None` when the format implies no sensible default.
    #[must_use]
    pub fn default_land_target(&self) -> Option<i32> {
        match self.min_cards()? {
            100 => Some(37),
            60 => Some(24),
            _ => None,
        }
    }

    /// Suggested count of `role` when the user hasn't set a target for it.
    ///
    /// Set for 100-card formats only. What a 60-card deck wants depends on the deck, so those
    /// have no default and return `None`.
    #[must_use]
    pub fn default_role_target(&self, role: TargetRole) -> Option<i32> {
        if self.min_cards()? != 100 {
            return None;
        }
        Some(match role {
            TargetRole::Ramp | TargetRole::Draw => 10,
            TargetRole::Removal => 8,
            TargetRole::Wipe => 3,
        })
    }

    /// Maximum copies of a single non-basic-land card.
    #[must_use]
    pub fn copy_max(&self) -> u8 {
        match self {
            Self::Commander
            | Self::Brawl
            | Self::StandardBrawl
            | Self::HistoricBrawl
            | Self::PauperCommander
            | Self::Duel
            | Self::Predh
            | Self::Oathbreaker
            | Self::Gladiator => 1,
            Self::Standard
            | Self::Future
            | Self::Historic
            | Self::Timeless
            | Self::Pioneer
            | Self::Modern
            | Self::Legacy
            | Self::Pauper
            | Self::Vintage
            | Self::Penny
            | Self::Alchemy
            | Self::OldSchool
            | Self::Premodern
            | Self::Explorer => 4,
        }
    }

    /// Whether this format requires a commander.
    #[must_use]
    pub fn has_commander(&self) -> bool {
        matches!(
            self,
            Self::Commander
                | Self::Brawl
                | Self::StandardBrawl
                | Self::HistoricBrawl
                | Self::PauperCommander
                | Self::Duel
                | Self::Predh
                | Self::Oathbreaker
        )
    }

    /// Whether this format enforces color identity based on the commander.
    #[must_use]
    pub fn checks_color_identity(&self) -> bool {
        self.has_commander()
    }

    /// Formats that require a commander, alphabetical.
    #[must_use]
    pub fn commander_formats() -> &'static [Format] {
        &[
            Self::Brawl,
            Self::Commander,
            Self::Duel,
            Self::HistoricBrawl,
            Self::Oathbreaker,
            Self::PauperCommander,
            Self::Predh,
            Self::StandardBrawl,
        ]
    }

    /// All format variants, commander formats first then alphabetical.
    #[must_use]
    pub fn all() -> &'static [Format] {
        &[
            // commander formats
            Self::Brawl,
            Self::Commander,
            Self::Duel,
            Self::HistoricBrawl,
            Self::Oathbreaker,
            Self::PauperCommander,
            Self::Predh,
            Self::StandardBrawl,
            // non-commander formats alphabetical
            Self::Alchemy,
            Self::Explorer,
            Self::Future,
            Self::Gladiator,
            Self::Historic,
            Self::Legacy,
            Self::Modern,
            Self::OldSchool,
            Self::Pauper,
            Self::Penny,
            Self::Pioneer,
            Self::Premodern,
            Self::Standard,
            Self::Timeless,
            Self::Vintage,
        ]
    }

    /// Whether this format supports a partner commander.
    #[must_use]
    pub fn supports_partner(&self) -> bool {
        matches!(self, Self::Commander | Self::Duel | Self::Predh)
    }

    /// Whether this format supports a background enchantment.
    #[must_use]
    pub fn supports_background(&self) -> bool {
        matches!(self, Self::Commander | Self::Duel | Self::Predh)
    }

    /// Whether this format has a signature spell (Oathbreaker only).
    #[must_use]
    pub fn has_signature_spell(&self) -> bool {
        matches!(self, Self::Oathbreaker)
    }

    /// Whether this format supports sideboards.
    ///
    /// Commander-based formats (Commander, Brawl, Oathbreaker, etc.) do not use sideboards.
    #[must_use]
    pub fn has_sideboard(&self) -> bool {
        !self.has_commander()
    }

    /// Maximum sideboard size, if any.
    #[must_use]
    pub fn sideboard_max(&self) -> Option<u32> {
        if self.has_sideboard() { Some(15) } else { None }
    }
}

impl FromStr for Format {
    type Err = InvalidFormat;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_lowercase().as_str() {
            "standard" => Ok(Self::Standard),
            "future" => Ok(Self::Future),
            "historic" => Ok(Self::Historic),
            "timeless" => Ok(Self::Timeless),
            "gladiator" => Ok(Self::Gladiator),
            "pioneer" => Ok(Self::Pioneer),
            "modern" => Ok(Self::Modern),
            "legacy" => Ok(Self::Legacy),
            "pauper" => Ok(Self::Pauper),
            "vintage" => Ok(Self::Vintage),
            "penny" => Ok(Self::Penny),
            "commander" => Ok(Self::Commander),
            "oathbreaker" => Ok(Self::Oathbreaker),
            "standardbrawl" | "standard_brawl" | "standard brawl" => Ok(Self::StandardBrawl),
            "brawl" => Ok(Self::Brawl),
            "alchemy" => Ok(Self::Alchemy),
            "paupercommander" | "pauper_commander" | "pauper commander" => {
                Ok(Self::PauperCommander)
            }
            "duel" => Ok(Self::Duel),
            "oldschool" | "old_school" | "old school" => Ok(Self::OldSchool),
            "premodern" => Ok(Self::Premodern),
            "predh" => Ok(Self::Predh),
            "explorer" => Ok(Self::Explorer),
            "historicbrawl" | "historic_brawl" | "historic brawl" => Ok(Self::HistoricBrawl),
            _ => Err(InvalidFormat),
        }
    }
}

impl std::fmt::Display for Format {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

impl Serialize for Format {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.to_legality_key().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Format {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_formats_round_trip_through_legality_key() {
        for format in Format::all() {
            let key = format.to_legality_key();
            let parsed = key.parse::<Format>().unwrap();
            assert_eq!(*format, parsed);
        }
    }

    #[test]
    fn starting_life_is_at_least_twenty() {
        for format in Format::all() {
            assert!(format.starting_life() >= 20);
        }
    }

    #[test]
    fn commander_damage_only_in_commander_formats() {
        for format in Format::all() {
            if format.commander_damage().is_some() {
                assert!(format.has_commander());
            }
        }
    }

    #[test]
    fn all_formats_round_trip_through_serde() {
        for format in Format::all() {
            let json = serde_json::to_string(format).unwrap();
            let parsed: Format = serde_json::from_str(&json).unwrap();
            assert_eq!(*format, parsed);
        }
    }

    #[test]
    fn commander_rules() {
        assert_eq!(Format::Commander.min_cards(), Some(100));
        assert_eq!(Format::Commander.max_cards(), Some(100));
        assert_eq!(Format::Commander.copy_max(), 1);
        assert!(Format::Commander.has_commander());
        assert!(Format::Commander.checks_color_identity());
    }

    #[test]
    fn standard_rules() {
        assert_eq!(Format::Standard.min_cards(), Some(60));
        assert_eq!(Format::Standard.max_cards(), None);
        assert_eq!(Format::Standard.copy_max(), 4);
        assert!(!Format::Standard.has_commander());
        assert!(!Format::Standard.checks_color_identity());
    }

    #[test]
    fn oathbreaker_rules() {
        // Oathbreaker is a fixed 60-card singleton format: min == max == 60.
        assert_eq!(Format::Oathbreaker.min_cards(), Some(60));
        assert_eq!(Format::Oathbreaker.max_cards(), Some(60));
        assert_eq!(Format::Oathbreaker.copy_max(), 1);
        assert!(Format::Oathbreaker.has_commander());
        assert!(Format::Oathbreaker.has_signature_spell());
        assert!(Format::Oathbreaker.checks_color_identity());
    }

    #[test]
    fn brawl_sizes() {
        // Brawl (Arena's 100-card Brawl) and Historic Brawl are exactly-100
        // commander singletons; Standard Brawl is the exactly-60 variant.
        assert_eq!(Format::Brawl.min_cards(), Some(100));
        assert_eq!(Format::Brawl.max_cards(), Some(100));
        assert_eq!(Format::HistoricBrawl.min_cards(), Some(100));
        assert_eq!(Format::HistoricBrawl.max_cards(), Some(100));
        assert_eq!(Format::StandardBrawl.min_cards(), Some(60));
        assert_eq!(Format::StandardBrawl.max_cards(), Some(60));
    }

    #[test]
    fn gladiator_rules() {
        // 100-card singleton, no commander, minimum 100 with no maximum.
        assert_eq!(Format::Gladiator.min_cards(), Some(100));
        assert_eq!(Format::Gladiator.max_cards(), None);
        assert_eq!(Format::Gladiator.copy_max(), 1);
        assert!(!Format::Gladiator.has_commander());
    }

    #[test]
    fn default_land_target_tracks_deck_size() {
        // 100-card formats suggest ~37 lands, 60-card formats ~24.
        assert_eq!(Format::Commander.default_land_target(), Some(37));
        assert_eq!(Format::Gladiator.default_land_target(), Some(37));
        assert_eq!(Format::Standard.default_land_target(), Some(24));
        assert_eq!(Format::Oathbreaker.default_land_target(), Some(24));
        // Every format yields a target (all map to a 60- or 100-card minimum).
        for format in Format::all() {
            assert!(format.default_land_target().is_some());
        }
    }

    #[test]
    fn only_100_card_formats_have_default_role_targets() {
        let defaults = |format: Format| TargetRole::ALL.map(|r| format.default_role_target(r));
        assert_eq!(
            defaults(Format::Commander),
            [Some(10), Some(10), Some(8), Some(3)]
        );
        assert_eq!(defaults(Format::Gladiator), defaults(Format::Commander));
        for format in [Format::Standard, Format::Modern, Format::Oathbreaker] {
            assert_eq!(defaults(format), [None; 4], "{format:?}");
        }
    }

    #[test]
    fn invalid_format_rejected() {
        assert!("notaformat".parse::<Format>().is_err());
    }
}
