//! Database-to-domain deck model conversions.

use chrono::{DateTime, Utc};
use sqlx_macros::FromRow;
use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_name::DeckName;
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_core::domain::deck::format::Format;
use zwipe_core::domain::deck::quantity::Quantity;
use zwipe_core::domain::deck::{Board, DeckCard, DeckOtherTag, PowerLevel};

use crate::outbound::sqlx::deck::error::{IntoDeckCardError, IntoDeckProfileError};

/// raw database deck record
/// (unvalidated data from `PostgreSQL`)
#[expect(missing_docs, reason = "each field mirrors the column it is read from")]
#[derive(Debug, Clone, FromRow)]
pub struct DatabaseDeckProfile {
    pub id: Uuid,
    pub name: String,
    pub commander_id: Option<Uuid>,
    pub partner_commander_id: Option<Uuid>,
    pub background_id: Option<Uuid>,
    pub signature_spell_id: Option<Uuid>,
    pub format: Option<String>,
    pub tags: Option<serde_json::Value>,
    pub power_level: Option<String>,
    pub other_tags: Option<serde_json::Value>,
    pub oracle_tags: Option<serde_json::Value>,
    pub land_target: Option<i32>,
    pub ramp_target: Option<i32>,
    pub draw_target: Option<i32>,
    pub removal_target: Option<i32>,
    pub wipe_target: Option<i32>,
    pub targets_off: serde_json::Value,
    pub price_target: Option<f64>,
    pub price_target_currency: Option<String>,
    pub share_token: Option<Uuid>,
    pub user_id: Uuid,
    pub card_count: Option<i64>,
    pub commander_name: Option<String>,
    pub partner_commander_name: Option<String>,
    pub background_name: Option<String>,
    pub signature_spell_name: Option<String>,
    pub color_identity: Option<Vec<String>>,
    pub commander_art_url: Option<String>,
    pub partner_commander_art_url: Option<String>,
    pub background_art_url: Option<String>,
    pub signature_spell_art_url: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
    pub total_price_usd: Option<f64>,
    pub total_price_eur: Option<f64>,
    pub total_price_tix: Option<f64>,
}

/// converts database deck to validated domain deck
impl TryFrom<DatabaseDeckProfile> for DeckProfile {
    type Error = IntoDeckProfileError;
    fn try_from(value: DatabaseDeckProfile) -> Result<Self, Self::Error> {
        let name = DeckName::from_stored(value.name);
        let format = value
            .format
            .as_deref()
            .map(str::parse::<Format>)
            .transpose()?;
        // Unrecognized tag strings are dropped (forward-compatible), like card roles.
        // Deck tags are stored + carried as slugs (Vec<String>); no enum parse.
        let tags = value
            .tags
            .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
            .unwrap_or_default();
        // Unrecognized power level falls back to None (unset), forward-compatible.
        let power_level = value
            .power_level
            .as_deref()
            .and_then(|s| s.parse::<PowerLevel>().ok());
        // Unrecognized other-tag strings are dropped, forward-compatible (like tags).
        let other_tags = value
            .other_tags
            .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
            .map_or_default(|strings| {
                strings
                    .iter()
                    .filter_map(|s| s.parse::<DeckOtherTag>().ok())
                    .collect()
            });
        // Free slugs from the oracle_tags catalog, no enum filter.
        let oracle_tags = value
            .oracle_tags
            .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
            .unwrap_or_default();

        Ok(Self {
            id: value.id,
            name,
            commander_id: value.commander_id,
            partner_commander_id: value.partner_commander_id,
            background_id: value.background_id,
            signature_spell_id: value.signature_spell_id,
            format,
            tags,
            power_level,
            other_tags,
            oracle_tags,
            land_target: value.land_target,
            ramp_target: value.ramp_target,
            draw_target: value.draw_target,
            removal_target: value.removal_target,
            wipe_target: value.wipe_target,
            targets_off: serde_json::from_value(value.targets_off).unwrap_or_default(),
            price_target: value.price_target,
            // Unrecognized currency strings fall back to None (USD), forward-compatible.
            price_target_currency: value
                .price_target_currency
                .as_deref()
                .and_then(PriceCurrency::from_key),
            share_token: value.share_token,
            user_id: value.user_id,
            card_count: value.card_count.unwrap_or(0),
            commander_name: value.commander_name,
            partner_commander_name: value.partner_commander_name,
            background_name: value.background_name,
            signature_spell_name: value.signature_spell_name,
            color_identity: value.color_identity.unwrap_or_default(),
            commander_art_url: value.commander_art_url,
            partner_commander_art_url: value.partner_commander_art_url,
            background_art_url: value.background_art_url,
            signature_spell_art_url: value.signature_spell_art_url,
            updated_at: value.updated_at,
            total_price_usd: value.total_price_usd,
            total_price_eur: value.total_price_eur,
            total_price_tix: value.total_price_tix,
        })
    }
}

/// raw database deck card record
/// (unvalidated data from `PostgreSQL`)
#[expect(missing_docs, reason = "each field mirrors the column it is read from")]
#[derive(Debug, Clone, FromRow)]
pub struct DatabaseDeckCard {
    pub deck_id: String,
    pub scryfall_data_id: String,
    pub oracle_id: String,
    pub quantity: i32,
    pub board: String,
    pub mvp_at: Option<chrono::DateTime<chrono::Utc>>,
    pub flagged: bool,
    pub finish: String,
}

/// converts database deck card to validated domain deck card
impl TryFrom<DatabaseDeckCard> for DeckCard {
    type Error = IntoDeckCardError;
    fn try_from(value: DatabaseDeckCard) -> Result<Self, Self::Error> {
        let deck_id = Uuid::try_parse(&value.deck_id).map_err(IntoDeckCardError::InvalidDeckId)?;
        let scryfall_data_id =
            Uuid::try_parse(&value.scryfall_data_id).map_err(IntoDeckCardError::InvalidCardId)?;
        let oracle_id =
            Uuid::try_parse(&value.oracle_id).map_err(IntoDeckCardError::InvalidOracleId)?;
        let quantity = Quantity::try_from(value.quantity)?;
        let board = value.board.parse::<Board>()?;
        Ok(Self {
            deck_id,
            scryfall_data_id,
            oracle_id,
            quantity,
            board,
            mvp_at: value.mvp_at,
            flagged: value.flagged,
            finish: value
                .finish
                .parse()
                .map_err(IntoDeckCardError::InvalidFinish)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_profile() -> DatabaseDeckProfile {
        DatabaseDeckProfile {
            id: Uuid::new_v4(),
            name: "Test Deck".to_string(),
            commander_id: None,
            partner_commander_id: None,
            background_id: None,
            signature_spell_id: None,
            format: None,
            tags: None,
            power_level: None,
            other_tags: None,
            oracle_tags: None,
            land_target: None,
            ramp_target: None,
            draw_target: None,
            removal_target: None,
            wipe_target: None,
            targets_off: serde_json::json!([]),
            price_target: None,
            price_target_currency: None,
            share_token: None,
            user_id: Uuid::new_v4(),
            card_count: Some(0),
            commander_name: None,
            partner_commander_name: None,
            background_name: None,
            signature_spell_name: None,
            color_identity: None,
            commander_art_url: None,
            partner_commander_art_url: None,
            background_art_url: None,
            signature_spell_art_url: None,
            updated_at: None,
            total_price_usd: None,
            total_price_eur: None,
            total_price_tix: None,
        }
    }

    #[test]
    fn stored_name_reads_back_unchanged() {
        for stored in ["   ", "  Spaced  ", "fuck"] {
            let db = DatabaseDeckProfile {
                name: stored.to_string(),
                ..base_profile()
            };
            let profile = DeckProfile::try_from(db).unwrap();
            assert_eq!(&*profile.name, stored, "stored name {stored:?}");
        }
    }

    #[test]
    fn color_identity_present_passes_through() {
        let db = DatabaseDeckProfile {
            color_identity: Some(vec!["W".to_string(), "U".to_string(), "B".to_string()]),
            ..base_profile()
        };
        let profile = DeckProfile::try_from(db).unwrap();
        assert_eq!(profile.color_identity, vec!["W", "U", "B"]);
    }

    #[test]
    fn color_identity_null_becomes_empty() {
        let db = DatabaseDeckProfile {
            color_identity: None,
            ..base_profile()
        };
        let profile = DeckProfile::try_from(db).unwrap();
        assert_eq!(profile.color_identity, Vec::<String>::new());
    }

    fn row(quantity: i32) -> DatabaseDeckCard {
        DatabaseDeckCard {
            deck_id: Uuid::nil().to_string(),
            scryfall_data_id: Uuid::nil().to_string(),
            oracle_id: Uuid::nil().to_string(),
            quantity,
            board: "deck".to_string(),
            mvp_at: None,
            flagged: false,
            finish: "nonfoil".to_string(),
        }
    }

    #[test]
    fn a_stored_row_converts_only_with_1_to_99_copies() {
        assert_eq!(
            DeckCard::try_from(row(99)).map(|c| *c.quantity).ok(),
            Some(99)
        );
        assert!(DeckCard::try_from(row(100)).is_err());
        assert!(DeckCard::try_from(row(0)).is_err());
    }
}
