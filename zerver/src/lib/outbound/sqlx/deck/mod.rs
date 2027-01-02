//! Deck management repository implementation.

pub mod error;
pub mod helper;
pub mod models;

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Days, NaiveDate, Utc};
use chrono_tz::Tz;
use sqlx::{PgConnection, QueryBuilder, query, query_as, query_scalar};
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_core::domain::deck::requests::clear_deck_suppressions::ClearDeckSuppressions;
use zwipe_core::domain::deck::requests::clone_deck::CloneDeck;
use zwipe_core::domain::deck::requests::commander_maybeboard::CommanderMaybeboardCard;
use zwipe_core::domain::deck::requests::create_deck_card::CreateDeckCard;
use zwipe_core::domain::deck::requests::create_deck_profile::CreateDeckProfile;
use zwipe_core::domain::deck::requests::delete_deck::DeleteDeck;
use zwipe_core::domain::deck::requests::delete_deck_card::{DeleteDeckCard, DeleteReason};
use zwipe_core::domain::deck::requests::get_deck_profile::GetDeckProfile;
use zwipe_core::domain::deck::requests::get_deck_profiles::GetDeckProfiles;
use zwipe_core::domain::deck::requests::skip_deck_card::SkipDeckCard;
use zwipe_core::domain::deck::requests::update_deck_card::UpdateDeckCard;
use zwipe_core::domain::deck::requests::update_deck_profile::UpdateDeckProfile;
use zwipe_core::domain::deck::tag_profile::PROFILE_EXCLUDED_TAG_PREFIX;
use zwipe_core::domain::deck::{Board, DeckCard, DeckOtherTag, DeckTag, Quantity, TargetsOff};
use zwipe_core::http::contracts::suggestions::{
    ACTIVITY_DAYS, ACTIVITY_MIN_SEEN, ACTIVITY_PASSES_SENT, ACTIVITY_TAGS_SENT,
};

use crate::domain::deck::models::deck::activity::{
    ActivityCounts, ActivityDay, PASS_BASELINE_WEIGHT, PASS_MIN_SCORE, PassCount, RoleRates,
    SwipeOutcomes, TagRates,
};
use crate::domain::deck::models::deck::clear_deck_suppressions::ClearDeckSuppressionsError;
use crate::domain::deck::models::deck::clone_deck::CloneDeckError;
use crate::domain::deck::models::deck::commander_maybeboard::CommanderMaybeboardError;
use crate::domain::deck::models::deck::commander_suggestions;
use crate::domain::deck::models::deck::commander_suggestions::{
    CardColorCounts, CommanderDismissal, CommanderSuggestionsError, MainboardCard, ProfiledDeck,
};
use crate::domain::deck::models::deck::create_deck_profile::CreateDeckProfileError;
use crate::domain::deck::models::deck::delete_deck::DeleteDeckError;
use crate::domain::deck::models::deck::get_deck_profile::GetDeckProfileError;
use crate::domain::deck::models::deck::home::{HomeCounts, LastAddedRow, OutcomeDay};
use crate::domain::deck::models::deck::local_days::{self, DayCounts};
use crate::domain::deck::models::deck::role_lifts::{BoardCounts, DeckSwipe, SwipeOutcome};
use crate::domain::deck::models::deck::share_deck::ShareDeckError;
use crate::domain::deck::models::deck::skip_deck_card::SkipDeckCardError;
use crate::domain::deck::models::deck::update_deck_profile::UpdateDeckProfileError;
use crate::domain::deck::models::deck_card::create_deck_card::CreateDeckCardError;
use crate::domain::deck::models::deck_card::delete_deck_card::DeleteDeckCardError;
use crate::domain::deck::models::deck_card::get_deck_card::GetDeckCardError;
use crate::domain::deck::models::deck_card::import_deck_cards::{
    ImportDeckCardsError, ImportRow, RowPrinting,
};
use crate::domain::deck::models::deck_card::update_deck_card::UpdateDeckCardError;
use crate::domain::deck::ports::DeckRepository;
use crate::outbound::sqlx::deck::error::{IntoDeckCardError, IntoDeckProfileError};
use crate::outbound::sqlx::deck::helper::OwnsDeck;
use crate::outbound::sqlx::deck::models::{DatabaseDeckCard, DatabaseDeckProfile};
use crate::outbound::sqlx::postgres::Postgres;

/// Per-deck ceiling on suppression rows, enforced at ingest by evicting the
/// oldest `suppressed_at` beyond it.
pub(crate) const MAX_SUPPRESSIONS_PER_DECK: i64 = 5_000;

/// Serializes deck tags to a JSONB array of `snake_case` strings for storage.
fn deck_tags_to_json(tags: &[DeckTag]) -> serde_json::Value {
    serde_json::Value::Array(
        tags.iter()
            .map(|t| serde_json::Value::String(t.to_string()))
            .collect(),
    )
}

/// Serializes deck other-tags to a JSONB array of `snake_case` strings for storage.
fn deck_other_tags_to_json(tags: &[DeckOtherTag]) -> serde_json::Value {
    serde_json::Value::Array(
        tags.iter()
            .map(|t| serde_json::Value::String(t.to_string()))
            .collect(),
    )
}

/// Serializes deck oracle-tag slugs to a JSONB array of strings for storage.
fn deck_oracle_tags_to_json(tags: &[String]) -> serde_json::Value {
    serde_json::Value::Array(
        tags.iter()
            .map(|t| serde_json::Value::String(t.clone()))
            .collect(),
    )
}

/// Locks the user's row and counts their decks inside `tx`.
///
/// `FOR NO KEY UPDATE` serializes deck creates and clones per user, so two
/// requests at the cap can't both pass the count, while the deck insert's own
/// foreign key check on the row still goes through.
async fn lock_user_and_count_decks(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: uuid::Uuid,
) -> Result<i64, sqlx::Error> {
    query_scalar!(
        "SELECT id FROM users WHERE id = $1 FOR NO KEY UPDATE",
        user_id
    )
    .fetch_optional(&mut **tx)
    .await?;
    let count = query_scalar!(
        r#"SELECT COUNT(*) AS "count!" FROM decks WHERE user_id = $1"#,
        user_id
    )
    .fetch_one(&mut **tx)
    .await?;
    Ok(count)
}

/// The owner of the deck with the client-picked `id`, when there is one. Read under the
/// caller's lock from [`lock_user_and_count_decks`], so a repeat of a create or clone that
/// waited on the first one finds the deck it made.
async fn deck_owner(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: uuid::Uuid,
) -> Result<Option<uuid::Uuid>, sqlx::Error> {
    query_scalar!("SELECT user_id FROM decks WHERE id = $1", id)
        .fetch_optional(&mut **tx)
        .await
}

/// Marks the deck as changed now, inside a card write's transaction, so the
/// deck list's last changed and Home's recent decks count card edits.
async fn touch_deck(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    deck_id: uuid::Uuid,
) -> Result<(), sqlx::Error> {
    query!("UPDATE decks SET updated_at = now() WHERE id = $1", deck_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

impl DeckRepository for Postgres {
    // == create ==
    async fn create_deck_profile(
        &self,
        request: &CreateDeckProfile,
        deck_limit: i64,
    ) -> Result<DeckProfile, CreateDeckProfileError> {
        let mut tx = self.pool.begin().await?;
        let deck_count = lock_user_and_count_decks(&mut tx, request.user_id).await?;
        if let Some(id) = request.id
            && let Some(owner) = deck_owner(&mut tx, id).await?
        {
            if owner != request.user_id {
                return Err(CreateDeckProfileError::IdTaken);
            }
            tx.rollback().await?;
            let made = GetDeckProfile::new(request.user_id, id);
            return self
                .fetch_deck_profile(&made)
                .await
                .map_err(|e| CreateDeckProfileError::Database(e.into()));
        }
        if deck_count >= deck_limit {
            return Err(if request.email_verified {
                CreateDeckProfileError::LimitReached
            } else {
                CreateDeckProfileError::UnverifiedLimitReached
            });
        }
        let tags_json = deck_tags_to_json(&request.tags);
        let other_tags_json = deck_other_tags_to_json(&request.other_tags);
        let oracle_tags_json = deck_oracle_tags_to_json(&request.oracle_tags);
        let format: Option<String> = request.format.map(|f| f.to_legality_key().to_string());
        let power_level: Option<String> = request.power_level.map(|p| p.to_string());
        let price_target_currency: Option<String> = request
            .price_target_currency
            .map(|c| c.json_key().to_string());
        let database_deck_profile = query_as!(
            DatabaseDeckProfile,
            r#"INSERT INTO decks (id, name, commander_id, partner_commander_id, background_id, signature_spell_id, format, tags, power_level, other_tags, oracle_tags, land_target, ramp_target, draw_target, removal_target, wipe_target, targets_off, price_target, price_target_currency, user_id)
               VALUES (COALESCE($15, gen_random_uuid()), $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $16, $17, $18, $19, $20, $12, $13, $14)
               RETURNING id, name, commander_id, partner_commander_id, background_id, signature_spell_id, format, tags as "tags?", power_level, other_tags as "other_tags?", oracle_tags as "oracle_tags?", land_target, ramp_target, draw_target, removal_target, wipe_target, targets_off, price_target, price_target_currency, share_token, user_id,
                         0::bigint as "card_count",
                         updated_at as "updated_at?",
                         NULL::float8 as "total_price_usd?",
                         NULL::float8 as "total_price_eur?",
                         NULL::float8 as "total_price_tix?",
                         (SELECT sd.name FROM scryfall_data sd WHERE sd.id = commander_id) as "commander_name?",
                         (SELECT sd.name FROM scryfall_data sd WHERE sd.id = partner_commander_id) as "partner_commander_name?",
                         (SELECT sd.name FROM scryfall_data sd WHERE sd.id = background_id) as "background_name?",
                         (SELECT sd.name FROM scryfall_data sd WHERE sd.id = signature_spell_id) as "signature_spell_name?",
                         (SELECT COALESCE(sd.image_uris->>'art_crop', sd.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data sd WHERE sd.id = commander_id) as "commander_art_url?",
                         (SELECT COALESCE(sd.image_uris->>'art_crop', sd.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data sd WHERE sd.id = partner_commander_id) as "partner_commander_art_url?",
                         (SELECT COALESCE(sd.image_uris->>'art_crop', sd.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data sd WHERE sd.id = background_id) as "background_art_url?",
                         (SELECT COALESCE(sd.image_uris->>'art_crop', sd.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data sd WHERE sd.id = signature_spell_id) as "signature_spell_art_url?",
                         (SELECT array_agg(DISTINCT ci)
                            FROM scryfall_data sci, unnest(sci.color_identity) AS ci
                           WHERE sci.id = ANY(ARRAY[commander_id, partner_commander_id, background_id, signature_spell_id]
                                              || ARRAY(SELECT dc2.scryfall_data_id FROM deck_cards dc2 WHERE dc2.deck_id = id AND dc2.board = 'deck'))) as "color_identity?: Vec<String>""#,
            request.name.to_string(),
            request.commander_id,
            request.partner_commander_id,
            request.background_id,
            request.signature_spell_id,
            format,
            tags_json,
            power_level,
            other_tags_json,
            oracle_tags_json,
            request.land_target,
            request.price_target,
            price_target_currency,
            request.user_id,
            request.id,
            request.ramp_target,
            request.draw_target,
            request.removal_target,
            request.wipe_target,
            targets_off_to_json(&request.targets_off)
        )
        .fetch_one(&mut *tx)
        .await?;
        let deck_profile: DeckProfile = database_deck_profile.try_into()?;
        tx.commit().await?;
        Ok(deck_profile)
    }

    async fn create_deck_card(
        &self,
        request: &CreateDeckCard,
        card_limit: i64,
    ) -> Result<DeckCard, CreateDeckCardError> {
        let mut tx = self.pool.begin().await?;
        // Ownership + row lock in one shot; FOR UPDATE serializes concurrent
        // adds (and imports) on this deck, closing the count-then-insert TOCTOU.
        let owned = sqlx::query_scalar!(
            "SELECT id FROM decks WHERE id = $1 AND user_id = $2 FOR UPDATE",
            request.deck_id,
            request.user_id
        )
        .fetch_optional(&mut *tx)
        .await?;
        if owned.is_none() {
            return Err(CreateDeckCardError::Forbidden);
        }
        // Card-limit check under the lock.
        let card_count = deck_total(&mut tx, request.deck_id).await?;
        if exceeds_card_limit(card_count, i64::from(*request.quantity), card_limit) {
            return Err(if request.email_verified {
                CreateDeckCardError::LimitReached
            } else {
                CreateDeckCardError::UnverifiedLimitReached
            });
        }
        // A restored star needs room on the podium, counted under the same
        // lock as the stars a patch sets; without room the card comes in
        // unstarred.
        let mvp_at = match request.mvp_at {
            Some(at) => {
                let starred = query_scalar!(
                    r#"SELECT count(*) AS "count!" FROM deck_cards
                       WHERE deck_id = $1 AND board = 'deck' AND mvp_at IS NOT NULL"#,
                    request.deck_id
                )
                .fetch_one(&mut *tx)
                .await?;
                (starred < 3).then_some(at)
            }
            None => None,
        };
        let finishes = printing_finishes(&mut tx, request.scryfall_data_id).await?;
        let finish = CardFinish::settle(request.finish, &finishes);
        let database_deck_card = query_as!(
            DatabaseDeckCard,
            "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, board, mvp_at, finish) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING deck_id, scryfall_data_id, oracle_id, quantity, board, mvp_at, flagged, finish",
            request.deck_id,
            request.scryfall_data_id,
            request.oracle_id,
            *request.quantity,
            request.board.display_name(),
            mvp_at,
            finish.as_str()
        )
        .fetch_one(&mut *tx)
        .await?;
        // Adding a card cancels any suppression on it (e.g. undoing a removal
        // re-adds the card; the "doesn't fit" signal no longer holds).
        query!(
            "DELETE FROM deck_card_suppressions WHERE deck_id = $1 AND oracle_id = $2",
            request.deck_id,
            request.oracle_id,
        )
        .execute(&mut *tx)
        .await?;
        let deck_card: DeckCard = database_deck_card.try_into()?;
        touch_deck(&mut tx, request.deck_id).await?;
        tx.commit().await?;
        Ok(deck_card)
    }

    // == count ==
    async fn count_cards_in_deck(&self, deck_id: uuid::Uuid) -> Result<i64, anyhow::Error> {
        // Counts ALL boards (mainboard + maybeboard + sideboard); this feeds the
        // per-deck card cap, which applies across every board.
        let count = sqlx::query_scalar!(
            "SELECT COALESCE(SUM(quantity), 0) FROM deck_cards WHERE deck_id = $1",
            deck_id
        )
        .fetch_one(&self.pool)
        .await?
        .unwrap_or(0);
        Ok(count)
    }

    // == get ==
    async fn fetch_deck_profile(
        &self,
        request: &GetDeckProfile,
    ) -> Result<DeckProfile, GetDeckProfileError> {
        let database_deck_profile = query_as!(
            DatabaseDeckProfile,
            r#"SELECT d.id, d.name, d.commander_id, d.partner_commander_id, d.background_id, d.signature_spell_id,
                      d.format, d.tags as "tags?", d.power_level, d.other_tags as "other_tags?", d.oracle_tags as "oracle_tags?", d.land_target, d.ramp_target, d.draw_target, d.removal_target, d.wipe_target, d.targets_off, d.price_target, d.price_target_currency, d.share_token, d.user_id,
                      COALESCE(SUM(dc.quantity) FILTER (WHERE dc.board = 'deck'), 0) as "card_count",
                      d.updated_at as "updated_at?",
                      NULL::float8 as "total_price_usd?",
                      NULL::float8 as "total_price_eur?",
                      NULL::float8 as "total_price_tix?",
                      sd.name as "commander_name?",
                      (SELECT s2.name FROM scryfall_data s2 WHERE s2.id = d.partner_commander_id) as "partner_commander_name?",
                      (SELECT s3.name FROM scryfall_data s3 WHERE s3.id = d.background_id) as "background_name?",
                      (SELECT s4.name FROM scryfall_data s4 WHERE s4.id = d.signature_spell_id) as "signature_spell_name?",
                      -- Command-zone art, as correlated subqueries rather than off the
                      -- joined `sd` so the GROUP BY below stays as it is. COALESCE is
                      -- the front-face fallback double-faced cards need.
                      (SELECT COALESCE(s5.image_uris->>'art_crop', s5.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data s5 WHERE s5.id = d.commander_id) as "commander_art_url?",
                      (SELECT COALESCE(s6.image_uris->>'art_crop', s6.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data s6 WHERE s6.id = d.partner_commander_id) as "partner_commander_art_url?",
                      (SELECT COALESCE(s7.image_uris->>'art_crop', s7.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data s7 WHERE s7.id = d.background_id) as "background_art_url?",
                      (SELECT COALESCE(s8.image_uris->>'art_crop', s8.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data s8 WHERE s8.id = d.signature_spell_id) as "signature_spell_art_url?",
                      (SELECT array_agg(DISTINCT ci)
                         FROM scryfall_data sci, unnest(sci.color_identity) AS ci
                        WHERE sci.id = ANY(ARRAY[d.commander_id, d.partner_commander_id, d.background_id, d.signature_spell_id]
                                           || ARRAY(SELECT dc2.scryfall_data_id FROM deck_cards dc2 WHERE dc2.deck_id = d.id AND dc2.board = 'deck'))) as "color_identity?: Vec<String>"
               FROM decks d
               LEFT JOIN deck_cards dc ON d.id = dc.deck_id
               LEFT JOIN scryfall_data sd ON d.commander_id = sd.id
               WHERE d.id = $1
               GROUP BY d.id, d.name, d.commander_id, d.partner_commander_id, d.background_id, d.signature_spell_id,
                        d.format, d.land_target, d.ramp_target, d.draw_target, d.removal_target, d.wipe_target, d.targets_off, d.price_target, d.price_target_currency, d.share_token, d.user_id, sd.name"#,
            request.deck_id
        )
        .fetch_one(&self.pool)
        .await?;
        if database_deck_profile.user_id != request.user_id {
            return Err(GetDeckProfileError::Forbidden);
        }
        let deck_profile: DeckProfile = database_deck_profile.try_into()?;
        Ok(deck_profile)
    }

    async fn fetch_deck_profiles(
        &self,
        request: &GetDeckProfiles,
    ) -> Result<Vec<DeckProfile>, GetDeckProfileError> {
        let database_deck_profiles = query_as!(
            DatabaseDeckProfile,
            r#"SELECT d.id, d.name, d.commander_id, d.partner_commander_id, d.background_id, d.signature_spell_id,
                      d.format, d.tags as "tags?", d.power_level, d.other_tags as "other_tags?", d.oracle_tags as "oracle_tags?", d.land_target, d.ramp_target, d.draw_target, d.removal_target, d.wipe_target, d.targets_off, d.price_target, d.price_target_currency, d.share_token, d.user_id,
                      COALESCE(SUM(dc.quantity) FILTER (WHERE dc.board = 'deck'), 0) as "card_count",
                      d.updated_at as "updated_at?",
                      totals.usd as "total_price_usd?",
                      totals.eur as "total_price_eur?",
                      totals.tix as "total_price_tix?",
                      sd.name as "commander_name?",
                      (SELECT s2.name FROM scryfall_data s2 WHERE s2.id = d.partner_commander_id) as "partner_commander_name?",
                      (SELECT s3.name FROM scryfall_data s3 WHERE s3.id = d.background_id) as "background_name?",
                      (SELECT s4.name FROM scryfall_data s4 WHERE s4.id = d.signature_spell_id) as "signature_spell_name?",
                      -- Command-zone art, as correlated subqueries rather than off the
                      -- joined `sd` so the GROUP BY below stays as it is. COALESCE is
                      -- the front-face fallback double-faced cards need.
                      (SELECT COALESCE(s5.image_uris->>'art_crop', s5.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data s5 WHERE s5.id = d.commander_id) as "commander_art_url?",
                      (SELECT COALESCE(s6.image_uris->>'art_crop', s6.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data s6 WHERE s6.id = d.partner_commander_id) as "partner_commander_art_url?",
                      (SELECT COALESCE(s7.image_uris->>'art_crop', s7.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data s7 WHERE s7.id = d.background_id) as "background_art_url?",
                      (SELECT COALESCE(s8.image_uris->>'art_crop', s8.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data s8 WHERE s8.id = d.signature_spell_id) as "signature_spell_art_url?",
                      (SELECT array_agg(DISTINCT ci)
                         FROM scryfall_data sci, unnest(sci.color_identity) AS ci
                        WHERE sci.id = ANY(ARRAY[d.commander_id, d.partner_commander_id, d.background_id, d.signature_spell_id]
                                           || ARRAY(SELECT dc2.scryfall_data_id FROM deck_cards dc2 WHERE dc2.deck_id = d.id AND dc2.board = 'deck'))) as "color_identity?: Vec<String>"
               FROM decks d
               -- The deck's prices as DeckMetrics counts them: main board copies at
               -- their price in the copy's finish (the printing's default copy where
               -- the stored finish isn't one it is sold in), then the command zone
               -- cards not already on the main board, one default copy each. `key`
               -- is the finish's suffix on a price name. NULL in a currency nothing
               -- is priced in.
               LEFT JOIN LATERAL (
                   SELECT SUM(n * CASE WHEN prices->>('usd' || key) ~ '^[0-9]+(\.[0-9]+)?$' THEN (prices->>('usd' || key))::float8 END) AS usd,
                          SUM(n * CASE WHEN prices->>('eur' || key) ~ '^[0-9]+(\.[0-9]+)?$' THEN (prices->>('eur' || key))::float8 END) AS eur,
                          SUM(n * CASE WHEN prices->>'tix' ~ '^[0-9]+(\.[0-9]+)?$' THEN (prices->>'tix')::float8 END) AS tix
                     FROM (SELECT mc.quantity AS n, mp.prices,
                                  CASE WHEN mc.finish = ANY(mp.finishes) THEN mc.finish
                                       WHEN 'nonfoil' = ANY(mp.finishes) THEN 'nonfoil'
                                       WHEN 'foil' = ANY(mp.finishes) THEN 'foil'
                                       WHEN 'etched' = ANY(mp.finishes) THEN 'etched'
                                       ELSE 'nonfoil' END AS finish
                             FROM deck_cards mc
                             JOIN scryfall_data mp ON mp.id = mc.scryfall_data_id
                            WHERE mc.deck_id = d.id AND mc.board = 'deck'
                           UNION ALL
                           SELECT 1, zp.prices,
                                  CASE WHEN 'nonfoil' = ANY(zp.finishes) THEN 'nonfoil'
                                       WHEN 'foil' = ANY(zp.finishes) THEN 'foil'
                                       WHEN 'etched' = ANY(zp.finishes) THEN 'etched'
                                       ELSE 'nonfoil' END
                             FROM scryfall_data zp
                            WHERE zp.id = ANY(ARRAY[d.commander_id, d.partner_commander_id, d.background_id, d.signature_spell_id])
                              AND NOT EXISTS (SELECT 1 FROM deck_cards zc
                                               WHERE zc.deck_id = d.id AND zc.board = 'deck' AND zc.scryfall_data_id = zp.id)) AS copies
                    CROSS JOIN LATERAL (SELECT CASE copies.finish WHEN 'nonfoil' THEN '' ELSE '_' || copies.finish END AS key) AS keyed
               ) totals ON true
               LEFT JOIN deck_cards dc ON d.id = dc.deck_id
               LEFT JOIN scryfall_data sd ON d.commander_id = sd.id
               WHERE d.user_id = $1
               GROUP BY d.id, d.name, d.commander_id, d.partner_commander_id, d.background_id, d.signature_spell_id,
                        d.format, d.land_target, d.ramp_target, d.draw_target, d.removal_target, d.wipe_target, d.targets_off, d.price_target, d.price_target_currency, d.share_token, d.user_id, sd.name,
                        totals.usd, totals.eur, totals.tix
               ORDER BY d.updated_at DESC, d.id"#,
            request.user_id
        )
        .fetch_all(&self.pool)
        .await?;
        let deck_profiles: Vec<DeckProfile> = database_deck_profiles
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<Vec<DeckProfile>, IntoDeckProfileError>>()?;
        Ok(deck_profiles)
    }

    async fn fetch_deck_cards(
        &self,
        request: &GetDeckProfile,
    ) -> Result<Vec<DeckCard>, GetDeckCardError> {
        if !request
            .user_id
            .owns_deck(request.deck_id, &self.pool)
            .await?
        {
            return Err(GetDeckCardError::Forbidden);
        }
        let database_deck_cards = query_as!(
            DatabaseDeckCard,
            "SELECT deck_id, scryfall_data_id, oracle_id, quantity, board, mvp_at, flagged, finish FROM deck_cards WHERE deck_id = $1",
            request.deck_id
        )
        .fetch_all(&self.pool)
        .await?;
        let deck_cards: Vec<DeckCard> = database_deck_cards
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<Vec<DeckCard>, IntoDeckCardError>>()?;
        Ok(deck_cards)
    }

    /// Distinct `card_roles` across the deck's mainboard MVPs. Unnests each
    /// MVP's roles array and dedupes, so three MVPs sharing a role contribute
    /// it once: the serve term is a flat lift, not a tally.
    async fn fetch_mvp_card_roles(
        &self,
        request: &GetDeckProfile,
    ) -> Result<Vec<String>, GetDeckCardError> {
        if !request
            .user_id
            .owns_deck(request.deck_id, &self.pool)
            .await?
        {
            return Err(GetDeckCardError::Forbidden);
        }
        let roles = query_scalar!(
            r#"SELECT DISTINCT role AS "role!"
               FROM deck_cards dc
               JOIN card_profiles cp ON cp.scryfall_data_id = dc.scryfall_data_id
               CROSS JOIN LATERAL jsonb_array_elements_text(cp.card_roles) AS role
               WHERE dc.deck_id = $1 AND dc.board = 'deck' AND dc.mvp_at IS NOT NULL"#,
            request.deck_id
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(roles)
    }

    async fn fetch_board_counts(
        &self,
        request: &GetDeckProfile,
    ) -> Result<BoardCounts, GetDeckCardError> {
        if !request
            .user_id
            .owns_deck(request.deck_id, &self.pool)
            .await?
        {
            return Err(GetDeckCardError::Forbidden);
        }
        let totals = query!(
            r#"SELECT COALESCE(SUM(dc.quantity), 0)::bigint AS "cards!",
                      COALESCE(SUM(dc.quantity) FILTER (WHERE sd.type_line ILIKE '%land%'), 0)::bigint AS "lands!"
               FROM deck_cards dc
               JOIN scryfall_data sd ON sd.id = dc.scryfall_data_id
               WHERE dc.deck_id = $1 AND dc.board = 'deck'"#,
            request.deck_id
        )
        .fetch_one(&self.pool)
        .await?;
        let roles = query!(
            r#"SELECT role AS "role!", SUM(dc.quantity)::bigint AS "copies!"
               FROM deck_cards dc
               JOIN card_profiles cp ON cp.scryfall_data_id = dc.scryfall_data_id
               CROSS JOIN LATERAL jsonb_array_elements_text(cp.card_roles) AS role
               WHERE dc.deck_id = $1 AND dc.board = 'deck'
               GROUP BY role"#,
            request.deck_id
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| (row.role, row.copies))
        .collect();
        Ok(BoardCounts {
            cards: totals.cards,
            lands: totals.lands,
            roles,
        })
    }

    async fn fetch_deck_swipes(
        &self,
        request: &GetDeckProfile,
        limit: usize,
    ) -> Result<Vec<DeckSwipe>, GetDeckCardError> {
        if !request
            .user_id
            .owns_deck(request.deck_id, &self.pool)
            .await?
        {
            return Err(GetDeckCardError::Forbidden);
        }
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        // `created_at` is the transaction's time, so rows one statement or transaction wrote share
        // it exactly and a card added on its own is alone at its time.
        let added = query!(
            r#"SELECT dc.created_at AS "at!", cp.card_roles AS "roles!"
               FROM deck_cards dc
               JOIN card_profiles cp ON cp.scryfall_data_id = dc.scryfall_data_id
               WHERE dc.deck_id = $1 AND dc.board = 'deck'
                 AND cp.card_roles <> '[]'::jsonb
                 AND NOT EXISTS (SELECT 1 FROM deck_cards twin
                                  WHERE twin.deck_id = dc.deck_id
                                    AND twin.created_at = dc.created_at
                                    AND twin.scryfall_data_id <> dc.scryfall_data_id)
               ORDER BY dc.created_at DESC
               LIMIT $2"#,
            request.deck_id,
            limit
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| deck_swipe(row.at, SwipeOutcome::Added, row.roles));
        let skipped = query!(
            r#"SELECT dcs.suppressed_at AS "at!", cp.card_roles AS "roles!"
               FROM deck_card_suppressions dcs
               JOIN latest_cards lc ON lc.oracle_id = dcs.oracle_id
               JOIN card_profiles cp ON cp.scryfall_data_id = lc.id
               WHERE dcs.deck_id = $1 AND dcs.source = 'skip'
                 AND cp.card_roles <> '[]'::jsonb
               ORDER BY dcs.suppressed_at DESC, dcs.oracle_id
               LIMIT $2"#,
            request.deck_id,
            limit
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| deck_swipe(row.at, SwipeOutcome::Skipped, row.roles));
        Ok(added.chain(skipped).collect())
    }

    // == update ==
    /// Dynamically builds an `UPDATE` query for only the provided fields.
    ///
    /// Always sets `updated_at` to the current timestamp regardless of which
    /// fields are being updated.
    async fn update_deck_profile(
        &self,
        request: &UpdateDeckProfile,
    ) -> Result<DeckProfile, UpdateDeckProfileError> {
        if !request
            .user_id
            .owns_deck(request.deck_id, &self.pool)
            .await?
        {
            return Err(UpdateDeckProfileError::Forbidden);
        }
        let mut tx = self.pool.begin().await?;
        // A slot an older client sets to a printing zervice removed takes its replacement.
        let translated = current_slots(&mut tx, request).await?;
        let request = &translated;
        let mut qb = QueryBuilder::new("UPDATE decks SET ");
        let mut sep = qb.separated(", ");
        if let Some(name) = &request.name {
            sep.push("name = ").push_bind_unseparated(name.to_string());
        }

        for (column, card) in [
            ("commander_id = ", request.commander_id),
            ("partner_commander_id = ", request.partner_commander_id),
            ("background_id = ", request.background_id),
            ("signature_spell_id = ", request.signature_spell_id),
        ] {
            if let Some(card) = card {
                sep.push(column).push_bind_unseparated(card);
            }
        }
        if let Some(format) = &request.format {
            sep.push("format = ")
                .push_bind_unseparated(format.map(|f| f.to_legality_key().to_string()));
        }
        if let Some(tags) = &request.tags {
            sep.push("tags = ")
                .push_bind_unseparated(deck_tags_to_json(tags));
        }
        if let Some(power_level) = &request.power_level {
            sep.push("power_level = ")
                .push_bind_unseparated(power_level.map(|p| p.to_string()));
        }
        if let Some(other_tags) = &request.other_tags {
            sep.push("other_tags = ")
                .push_bind_unseparated(deck_other_tags_to_json(other_tags));
        }
        if let Some(oracle_tags) = &request.oracle_tags {
            sep.push("oracle_tags = ")
                .push_bind_unseparated(deck_oracle_tags_to_json(oracle_tags));
        }
        for (column, target) in [
            ("land_target = ", request.land_target),
            ("ramp_target = ", request.ramp_target),
            ("draw_target = ", request.draw_target),
            ("removal_target = ", request.removal_target),
            ("wipe_target = ", request.wipe_target),
        ] {
            if let Some(target) = target {
                sep.push(column).push_bind_unseparated(target);
            }
        }
        if let Some(targets_off) = &request.targets_off {
            sep.push("targets_off = ")
                .push_bind_unseparated(targets_off_to_json(targets_off));
        }
        if let Some(price_target) = &request.price_target {
            sep.push("price_target = ")
                .push_bind_unseparated(*price_target);
        }
        if let Some(price_target_currency) = &request.price_target_currency {
            sep.push("price_target_currency = ")
                .push_bind_unseparated(price_target_currency.map(|c| c.json_key().to_string()));
        }
        let now = chrono::Utc::now();
        sep.push("updated_at = ").push_bind_unseparated(now);

        qb.push(" WHERE id = ")
            .push_bind(request.deck_id)
            .push(r" RETURNING id, name, commander_id, partner_commander_id, background_id, signature_spell_id, format, tags, power_level, other_tags, oracle_tags, land_target, ramp_target, draw_target, removal_target, wipe_target, targets_off, price_target, price_target_currency, share_token, user_id,
                       (SELECT COALESCE(SUM(dc.quantity) FILTER (WHERE dc.board = 'deck'), 0) FROM deck_cards dc WHERE dc.deck_id = decks.id) as card_count,
                       updated_at,
                       NULL::float8 as total_price_usd,
                       NULL::float8 as total_price_eur,
                       NULL::float8 as total_price_tix,
                       (SELECT sd.name FROM scryfall_data sd WHERE sd.id = decks.commander_id) as commander_name,
                       (SELECT sd.name FROM scryfall_data sd WHERE sd.id = decks.partner_commander_id) as partner_commander_name,
                       (SELECT sd.name FROM scryfall_data sd WHERE sd.id = decks.background_id) as background_name,
                       (SELECT sd.name FROM scryfall_data sd WHERE sd.id = decks.signature_spell_id) as signature_spell_name,
                       (SELECT COALESCE(sd.image_uris->>'art_crop', sd.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data sd WHERE sd.id = decks.commander_id) as commander_art_url,
                       (SELECT COALESCE(sd.image_uris->>'art_crop', sd.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data sd WHERE sd.id = decks.partner_commander_id) as partner_commander_art_url,
                       (SELECT COALESCE(sd.image_uris->>'art_crop', sd.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data sd WHERE sd.id = decks.background_id) as background_art_url,
                       (SELECT COALESCE(sd.image_uris->>'art_crop', sd.card_faces->0->'image_uris'->>'art_crop') FROM scryfall_data sd WHERE sd.id = decks.signature_spell_id) as signature_spell_art_url,
                       (SELECT array_agg(DISTINCT ci)
                          FROM scryfall_data sci, unnest(sci.color_identity) AS ci
                         WHERE sci.id = ANY(ARRAY[decks.commander_id, decks.partner_commander_id, decks.background_id, decks.signature_spell_id]
                                            || ARRAY(SELECT dc2.scryfall_data_id FROM deck_cards dc2 WHERE dc2.deck_id = decks.id AND dc2.board = 'deck'))) as color_identity");
        let database_deck: DatabaseDeckProfile = qb.build_query_as().fetch_one(&mut *tx).await?;
        let deck_profile: DeckProfile = database_deck.try_into()?;

        tx.commit().await?;
        Ok(deck_profile)
    }

    /// Dynamically builds an `UPDATE` query for the provided fields.
    ///
    /// Supports setting quantity (absolute), board, printing, and/or
    /// MVP star. The database's check constraint on `quantity` stays as the
    /// backstop, surfacing as `QuantityUnderflow` if it ever trips. MVP rules: mainboard
    /// only, at most 3 per deck (checked in the tx under the deck row lock), and moving a card off
    /// the mainboard clears its star in the same UPDATE.
    async fn update_deck_card(
        &self,
        request: &UpdateDeckCard,
        card_limit: i64,
        email_verified: bool,
    ) -> Result<DeckCard, UpdateDeckCardError> {
        let mut tx = self.pool.begin().await?;
        // Ownership + deck row lock in one shot, as in create_deck_card: the
        // MVP count below can't race another star on the same deck.
        let owned = query_scalar!(
            "SELECT id FROM decks WHERE id = $1 AND user_id = $2 FOR UPDATE",
            request.deck_id,
            request.user_id
        )
        .fetch_optional(&mut *tx)
        .await?;
        if owned.is_none() {
            return Err(UpdateDeckCardError::Forbidden);
        }
        // A printing zervice removed, which an older client may still name the row by or swap to,
        // stands for its replacement.
        let translated = current_card_request(&mut tx, request).await?;
        let request = &translated;
        if let Some(quantity) = &request.set_quantity {
            check_raise(&mut tx, request, quantity, card_limit, email_verified).await?;
        }
        if let Some(new_id) = request.new_scryfall_data_id {
            check_same_card(&mut tx, request, new_id).await?;
        }
        if request.mvp == Some(true) {
            // Board rule: the star lands on the mainboard; either the board
            // this request sets, or the row's current board when untouched.
            let effective_board = if let Some(board) = &request.board {
                *board
            } else {
                let current: String = query_scalar!(
                    "SELECT board FROM deck_cards WHERE deck_id = $1 AND scryfall_data_id = $2",
                    request.deck_id,
                    request.scryfall_data_id
                )
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(UpdateDeckCardError::NotFound)?;
                current
                    .parse::<Board>()
                    .map_err(|e| UpdateDeckCardError::Database(anyhow::anyhow!(e)))?
            };
            if effective_board != Board::Deck {
                return Err(UpdateDeckCardError::MvpNotMainboard);
            }
            // Podium cap: at most 3 mainboard MVPs per deck, not counting
            // this row (re-starring an existing MVP stays legal).
            let starred = query_scalar!(
                r#"SELECT count(*) AS "count!" FROM deck_cards
                   WHERE deck_id = $1 AND board = 'deck' AND mvp_at IS NOT NULL
                     AND scryfall_data_id != $2"#,
                request.deck_id,
                request.scryfall_data_id
            )
            .fetch_one(&mut *tx)
            .await?;
            if starred >= 3 {
                return Err(UpdateDeckCardError::MvpCapReached);
            }
        }
        let finish = patch_finish(&mut tx, request).await?;
        let mut qb: QueryBuilder<sqlx::Postgres> = QueryBuilder::new("UPDATE deck_cards SET ");
        let mut sep = qb.separated(", ");
        if let Some(finish) = finish {
            sep.push("finish = ")
                .push_bind_unseparated(finish.as_str().to_owned());
        }
        if let Some(set_quantity) = &request.set_quantity {
            // Absolute set: idempotent, can't underflow (>= 1 by
            // construction).
            sep.push("quantity = ")
                .push_bind_unseparated(**set_quantity);
        }
        if let Some(board) = &request.board {
            sep.push("board = ")
                .push_bind_unseparated(board.display_name().to_string());
        }
        if let Some(new_id) = request.new_scryfall_data_id {
            sep.push("scryfall_data_id = ")
                .push_bind_unseparated(new_id);
        }
        if let Some(mvp) = request.mvp {
            // COALESCE keeps the original vesting clock if a client re-sends
            // true; false clears the star.
            sep.push("mvp_at = CASE WHEN ")
                .push_bind_unseparated(mvp)
                .push_unseparated(" THEN COALESCE(mvp_at, now()) ELSE NULL END");
        } else if request.board.as_ref().is_some_and(|b| *b != Board::Deck) {
            // MVPs are mainboard-only: leaving the mainboard drops the star.
            sep.push("mvp_at = NULL");
        }
        if let Some(flagged) = request.flagged {
            sep.push("flagged = ").push_bind_unseparated(flagged);
        }
        let now = chrono::Utc::now();
        sep.push("updated_at = ").push_bind_unseparated(now);
        qb.push(" WHERE deck_id = ")
            .push_bind(request.deck_id)
            .push(" AND scryfall_data_id = ")
            .push_bind(request.scryfall_data_id)
            .push(" RETURNING deck_id::TEXT, scryfall_data_id::TEXT, oracle_id::TEXT, quantity, board, mvp_at, flagged, finish");
        let database_deck_card: DatabaseDeckCard = qb.build_query_as().fetch_one(&mut *tx).await?;
        let deck_card: DeckCard = database_deck_card.try_into()?;
        touch_deck(&mut tx, request.deck_id).await?;
        tx.commit().await?;
        Ok(deck_card)
    }

    // == delete ==
    async fn delete_deck(&self, request: &DeleteDeck) -> Result<(), DeleteDeckError> {
        if !request
            .user_id
            .owns_deck(request.deck_id, &self.pool)
            .await?
        {
            return Err(DeleteDeckError::Forbidden);
        }
        let mut tx = self.pool.begin().await?;
        let result = query!("DELETE FROM decks WHERE id = $1", request.deck_id)
            .execute(&mut *tx)
            .await?;
        if result.rows_affected() == 0 {
            return Err(DeleteDeckError::NotFound);
        }
        tx.commit().await?;
        Ok(())
    }

    async fn clear_deck_suppressions(
        &self,
        request: &ClearDeckSuppressions,
    ) -> Result<u64, ClearDeckSuppressionsError> {
        if !request
            .user_id
            .owns_deck(request.deck_id, &self.pool)
            .await
            .map_err(|e| ClearDeckSuppressionsError::Database(e.into()))?
        {
            return Err(ClearDeckSuppressionsError::Forbidden);
        }
        let result = query!(
            "DELETE FROM deck_card_suppressions WHERE deck_id = $1",
            request.deck_id,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| ClearDeckSuppressionsError::Database(e.into()))?;
        Ok(result.rows_affected())
    }

    async fn skip_deck_card(&self, request: &SkipDeckCard) -> Result<(), SkipDeckCardError> {
        if !request
            .user_id
            .owns_deck(request.deck_id, &self.pool)
            .await
            .map_err(|e| SkipDeckCardError::Database(e.into()))?
        {
            return Err(SkipDeckCardError::Forbidden);
        }
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| SkipDeckCardError::Database(e.into()))?;
        query!(
            r#"INSERT INTO deck_card_suppressions (deck_id, oracle_id, source)
               VALUES ($1, $2, 'skip')
               ON CONFLICT (deck_id, oracle_id) DO UPDATE SET
                   source = EXCLUDED.source,
                   suppressed_at = now()"#,
            request.deck_id,
            request.oracle_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| SkipDeckCardError::Database(e.into()))?;
        query!(
            r#"DELETE FROM deck_card_suppressions
               WHERE deck_id = $1 AND oracle_id IN (
                   SELECT oracle_id FROM deck_card_suppressions
                   WHERE deck_id = $1
                   ORDER BY suppressed_at DESC
                   OFFSET $2
               )"#,
            request.deck_id,
            MAX_SUPPRESSIONS_PER_DECK,
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| SkipDeckCardError::Database(e.into()))?;
        tx.commit()
            .await
            .map_err(|e| SkipDeckCardError::Database(e.into()))?;
        Ok(())
    }

    async fn unskip_deck_card(&self, request: &SkipDeckCard) -> Result<(), SkipDeckCardError> {
        if !request
            .user_id
            .owns_deck(request.deck_id, &self.pool)
            .await
            .map_err(|e| SkipDeckCardError::Database(e.into()))?
        {
            return Err(SkipDeckCardError::Forbidden);
        }
        // Only skip-sourced rows: an undo must not erase a removal suppression.
        query!(
            r#"DELETE FROM deck_card_suppressions
               WHERE deck_id = $1 AND oracle_id = $2 AND source = 'skip'"#,
            request.deck_id,
            request.oracle_id,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| SkipDeckCardError::Database(e.into()))?;
        Ok(())
    }

    async fn fetch_commander_maybeboard_oracle_ids(
        &self,
        user_id: uuid::Uuid,
    ) -> Result<Vec<uuid::Uuid>, CommanderMaybeboardError> {
        let oracle_ids = query_scalar!(
            r#"SELECT oracle_id FROM commander_maybeboard
               WHERE user_id = $1
               ORDER BY created_at DESC"#,
            user_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| CommanderMaybeboardError::Database(e.into()))?;
        Ok(oracle_ids)
    }

    async fn add_commander_maybeboard_card(
        &self,
        request: &CommanderMaybeboardCard,
        cap: i64,
    ) -> Result<(), CommanderMaybeboardError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| CommanderMaybeboardError::Database(e.into()))?;
        // The user row lock serializes concurrent adds for one user; there
        // is no parent row like a deck to lock, so the count-then-insert
        // TOCTOU closes here instead.
        query!(
            "SELECT 1 as one FROM users WHERE id = $1 FOR UPDATE",
            request.user_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| CommanderMaybeboardError::Database(e.into()))?;
        let known = query_scalar!(
            r#"SELECT EXISTS(SELECT 1 FROM latest_cards WHERE oracle_id = $1) as "exists!""#,
            request.oracle_id,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| CommanderMaybeboardError::Database(e.into()))?;
        // An Art Series card has an oracle id of its own, so a saved one would leave the real card of
        // the same name free to deal.
        let art_series = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM latest_cards WHERE oracle_id = $1 AND layout = 'art_series')",
        )
        .bind(request.oracle_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| CommanderMaybeboardError::Database(e.into()))?;
        if !known || art_series {
            return Err(CommanderMaybeboardError::UnknownCard);
        }
        let inserted = query!(
            r#"INSERT INTO commander_maybeboard (user_id, oracle_id)
               VALUES ($1, $2)
               ON CONFLICT (user_id, oracle_id) DO NOTHING"#,
            request.user_id,
            request.oracle_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| CommanderMaybeboardError::Database(e.into()))?
        .rows_affected();
        // A duplicate add is a no-op success even at cap; only a NEW entry
        // can tip the count over.
        if inserted > 0 {
            let count = query_scalar!(
                r#"SELECT COUNT(*) as "count!" FROM commander_maybeboard WHERE user_id = $1"#,
                request.user_id,
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| CommanderMaybeboardError::Database(e.into()))?;
            if count > cap {
                return Err(CommanderMaybeboardError::LimitReached);
            }
        }
        tx.commit()
            .await
            .map_err(|e| CommanderMaybeboardError::Database(e.into()))?;
        Ok(())
    }

    async fn remove_commander_maybeboard_card(
        &self,
        request: &CommanderMaybeboardCard,
    ) -> Result<(), CommanderMaybeboardError> {
        query!(
            "DELETE FROM commander_maybeboard WHERE user_id = $1 AND oracle_id = $2",
            request.user_id,
            request.oracle_id,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| CommanderMaybeboardError::Database(e.into()))?;
        Ok(())
    }

    async fn clear_commander_maybeboard(
        &self,
        user_id: uuid::Uuid,
    ) -> Result<u64, CommanderMaybeboardError> {
        let result = query!(
            "DELETE FROM commander_maybeboard WHERE user_id = $1",
            user_id
        )
        .execute(&self.pool)
        .await
        .map_err(|e| CommanderMaybeboardError::Database(e.into()))?;
        Ok(result.rows_affected())
    }

    async fn fetch_profiled_decks(
        &self,
        user_id: uuid::Uuid,
    ) -> Result<Vec<ProfiledDeck>, CommanderSuggestionsError> {
        // card_colors is every color across the mainboard's identities, the
        // same union the deck views compute; a deck with a commander takes
        // commander_colors instead, every color across its command zone's
        // identities (commander, partner, background). card_color_counts is
        // the distinct oracle ids across the mainboard and the command zone
        // whose identity holds W, U, B, R and G, then those with an empty
        // identity.
        let rows = query!(
            r#"SELECT s.oracle_id AS "commander_oracle_id?",
                      (SELECT array_agg(DISTINCT ci)
                         FROM scryfall_data z, unnest(z.color_identity) AS ci
                        WHERE z.id IN (d.commander_id, d.partner_commander_id, d.background_id))
                          AS "commander_colors?: Vec<String>",
                      (SELECT array_agg(DISTINCT ci)
                         FROM scryfall_data sci, unnest(sci.color_identity) AS ci
                        WHERE sci.id IN (SELECT dc2.scryfall_data_id FROM deck_cards dc2
                                          WHERE dc2.deck_id = d.id AND dc2.board = 'deck'))
                          AS "card_colors?: Vec<String>",
                      (SELECT ARRAY[
                                  COUNT(DISTINCT m.oracle_id) FILTER (WHERE 'W' = ANY(m.color_identity)),
                                  COUNT(DISTINCT m.oracle_id) FILTER (WHERE 'U' = ANY(m.color_identity)),
                                  COUNT(DISTINCT m.oracle_id) FILTER (WHERE 'B' = ANY(m.color_identity)),
                                  COUNT(DISTINCT m.oracle_id) FILTER (WHERE 'R' = ANY(m.color_identity)),
                                  COUNT(DISTINCT m.oracle_id) FILTER (WHERE 'G' = ANY(m.color_identity)),
                                  COUNT(DISTINCT m.oracle_id) FILTER (WHERE cardinality(m.color_identity) = 0)]
                         FROM (SELECT cc.oracle_id, cs.color_identity
                                 FROM deck_cards cc
                                 JOIN scryfall_data cs ON cs.id = cc.scryfall_data_id
                                WHERE cc.deck_id = d.id AND cc.board = 'deck'
                               UNION ALL
                               SELECT cz.oracle_id, cz.color_identity
                                 FROM scryfall_data cz
                                WHERE cz.id IN (d.commander_id, d.partner_commander_id, d.background_id)
                                  AND cz.oracle_id IS NOT NULL) AS m)
                          AS "card_color_counts!: Vec<i64>",
                      COALESCE(array_agg(dc.oracle_id) FILTER (WHERE dc.board = 'deck'), '{}')
                          AS "mainboard_oracle_ids!: Vec<uuid::Uuid>"
               FROM decks d
               LEFT JOIN scryfall_data s ON s.id = d.commander_id AND s.oracle_id IS NOT NULL
               LEFT JOIN deck_cards dc ON dc.deck_id = d.id
               WHERE d.user_id = $1
               GROUP BY d.id, s.oracle_id
               HAVING s.oracle_id IS NOT NULL OR bool_or(dc.board = 'deck')
               ORDER BY d.updated_at DESC, d.id"#,
            user_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| CommanderSuggestionsError::Database(e.into()))?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let commander_colors = row
                    .commander_oracle_id
                    .map(|_| row.commander_colors.unwrap_or_default());
                ProfiledDeck {
                    commander_oracle_id: row.commander_oracle_id,
                    colors: commander_suggestions::deck_colors(
                        commander_colors,
                        row.card_colors.unwrap_or_default(),
                    ),
                    mainboard_oracle_ids: row.mainboard_oracle_ids,
                    card_colors: CardColorCounts::from_counts(&row.card_color_counts),
                }
            })
            .collect())
    }

    async fn fetch_command_zone_oracle_ids(
        &self,
        user_id: uuid::Uuid,
    ) -> Result<Vec<uuid::Uuid>, CommanderSuggestionsError> {
        query_scalar!(
            r#"SELECT DISTINCT z.oracle_id AS "oracle_id!"
               FROM decks d
               JOIN scryfall_data z
                 ON z.id IN (d.commander_id, d.partner_commander_id, d.background_id)
               WHERE d.user_id = $1 AND z.oracle_id IS NOT NULL"#,
            user_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| CommanderSuggestionsError::Database(e.into()))
    }

    async fn fetch_mainboard_cards(
        &self,
        user_id: uuid::Uuid,
    ) -> Result<Vec<MainboardCard>, CommanderSuggestionsError> {
        let rows = query!(
            r#"SELECT d.id AS deck_id, dc.oracle_id, dc.scryfall_data_id, s.name, s.type_line
               FROM decks d
               JOIN deck_cards dc ON dc.deck_id = d.id AND dc.board = 'deck'
               JOIN scryfall_data s ON s.id = dc.scryfall_data_id
               WHERE d.user_id = $1
               ORDER BY d.updated_at DESC, d.id, dc.oracle_id, dc.scryfall_data_id"#,
            user_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| CommanderSuggestionsError::Database(e.into()))?;
        Ok(rows
            .into_iter()
            .map(|row| MainboardCard {
                deck_id: row.deck_id,
                oracle_id: row.oracle_id,
                scryfall_data_id: row.scryfall_data_id,
                name: row.name,
                type_line: row.type_line,
            })
            .collect())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one query per activity panel, read in order into one ActivityCounts"
    )]
    async fn fetch_activity_counts(
        &self,
        user_id: uuid::Uuid,
        zone: Option<Tz>,
    ) -> Result<ActivityCounts, CommanderSuggestionsError> {
        let db = |e: sqlx::Error| CommanderSuggestionsError::Database(e.into());
        let reach = i32::try_from(ACTIVITY_DAYS).unwrap_or(i32::MAX);
        let mut tx = self.pool.begin().await.map_err(db)?;
        // A day counts every swipe direction on every screen.
        let (through, days) = match zone {
            None => {
                let through =
                    query_scalar!(r#"SELECT (now() AT TIME ZONE 'UTC')::date AS "through!""#)
                        .fetch_one(&mut *tx)
                        .await
                        .map_err(db)?;
                let days = query!(
                    r#"SELECT day,
                              (swipes_right + swipes_left + swipes_up + swipes_down)::int8 AS "swipes!",
                              searches::int8 AS "searches!"
                       FROM user_daily_activity
                       WHERE user_id = $1
                         AND day > $2::date - $3::int4
                         AND swipes_right + swipes_left + swipes_up + swipes_down + searches > 0
                       ORDER BY day"#,
                    user_id,
                    through,
                    reach,
                )
                .fetch_all(&mut *tx)
                .await
                .map_err(db)?
                .into_iter()
                .map(|row| ActivityDay {
                    day: row.day,
                    swipes: saturating_u32(row.swipes),
                    searches: saturating_u32(row.searches),
                })
                .collect();
                (through, days)
            }
            Some(zone) => {
                let through = local_today(&mut tx, zone).await.map_err(db)?;
                let first = through
                    .checked_sub_days(Days::new(
                        u64::try_from(ACTIVITY_DAYS.saturating_sub(1)).unwrap_or_default(),
                    ))
                    .unwrap_or(through);
                let days = fetch_zone_days(&mut tx, user_id, zone, first)
                    .await
                    .map_err(db)?
                    .into_iter()
                    .filter(|&(day, counts)| {
                        day >= first && (counts.swipes > 0 || counts.searches > 0)
                    })
                    .map(|(day, counts)| ActivityDay {
                        day,
                        swipes: saturating_u32(counts.swipes),
                        searches: saturating_u32(counts.searches),
                    })
                    .collect();
                (through, days)
            }
        };
        // The weekly scalars cover every deck and the commanders swiped on
        // their own; the per-card signals below cover only decks with a
        // commander.
        let outcomes = query!(
            r#"SELECT COALESCE(SUM(added), 0)::int8 AS "added!",
                      COALESCE(SUM(skipped), 0)::int8 AS "skipped!",
                      COALESCE(SUM(maybed), 0)::int8 AS "maybed!",
                      COALESCE(SUM(removed), 0)::int8 AS "removed!"
               FROM user_week_signal
               WHERE user_id = $1"#,
            user_id,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        let roles = query!(
            r#"SELECT r.role AS "role!",
                      SUM(s.added)::int8 AS "added!",
                      SUM(s.skipped)::int8 AS "skipped!",
                      SUM(s.maybed)::int8 AS "maybed!",
                      SUM(s.removed)::int8 AS "removed!"
               FROM user_card_signal s
               JOIN latest_cards lc ON lc.oracle_id = s.card_oracle_id
               JOIN card_profiles cp ON cp.scryfall_data_id = lc.id
               CROSS JOIN LATERAL jsonb_array_elements_text(COALESCE(cp.card_roles, '[]'::jsonb)) AS r(role)
               WHERE s.user_id = $1
               GROUP BY r.role
               HAVING SUM(s.added + s.skipped + s.maybed) > 0"#,
            user_id,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?
        .into_iter()
        .map(|row| RoleRates {
            role: row.role,
            outcomes: outcomes_of(row.added, row.skipped, row.maybed, row.removed),
        })
        .collect();
        // Each signal row counts once per tag under a role, the tag's role
        // the first by name when it sits under several. Every other
        // player's swipes on the tag come from the pooled table, which
        // holds the user's too, from every deck; theirs come off, floored at
        // zero. The pool is summed once, then read through a lateral
        // aggregate, one row per tag whatever the plan, so the columns'
        // nullability reads the same on every database `sqlx prepare
        // --check` describes it against.
        let excluded = format!("{PROFILE_EXCLUDED_TAG_PREFIX}%");
        let tags = query!(
            r#"WITH tagged AS (
                   SELECT s.commander_oracle_id, s.card_oracle_id, t.tag, MIN(r.role) AS role,
                          MIN(s.added) AS added, MIN(s.skipped) AS skipped,
                          MIN(s.maybed) AS maybed, MIN(s.removed) AS removed
                   FROM user_card_signal s
                   JOIN latest_cards lc ON lc.oracle_id = s.card_oracle_id
                   JOIN card_profiles cp ON cp.scryfall_data_id = lc.id
                   CROSS JOIN LATERAL jsonb_each(COALESCE(cp.oracle_tags_by_role, '{}'::jsonb)) AS r(role, slugs)
                   CROSS JOIN LATERAL jsonb_array_elements_text(r.slugs) AS t(tag)
                   WHERE s.user_id = $1 AND t.tag NOT LIKE $2
                   GROUP BY s.commander_oracle_id, s.card_oracle_id, t.tag
               ),
               mine AS (
                   SELECT tag, MIN(role) AS role,
                          SUM(added) AS added, SUM(skipped) AS skipped,
                          SUM(maybed) AS maybed, SUM(removed) AS removed
                   FROM tagged
                   GROUP BY tag
                   HAVING SUM(added + skipped + maybed)::int8 >= $3::int8
                   ORDER BY SUM(added + skipped + maybed) DESC, tag
                   LIMIT $4
               ),
               pooled AS (
                   SELECT oracle_tag AS tag,
                          SUM(added) AS added, SUM(skipped) AS skipped,
                          SUM(maybed) AS maybed, SUM(removed) AS removed
                   FROM otag_context_signal
                   WHERE oracle_tag IN (SELECT tag FROM mine)
                   GROUP BY oracle_tag
               )
               SELECT m.tag AS "tag!", m.role AS "role!",
                      m.added::int8 AS "added!", m.skipped::int8 AS "skipped!",
                      m.maybed::int8 AS "maybed!", m.removed::int8 AS "removed!",
                      GREATEST(COALESCE(p.added, 0) - m.added, 0)::int8 AS "all_added!",
                      GREATEST(COALESCE(p.skipped, 0) - m.skipped, 0)::int8 AS "all_skipped!",
                      GREATEST(COALESCE(p.maybed, 0) - m.maybed, 0)::int8 AS "all_maybed!",
                      GREATEST(COALESCE(p.removed, 0) - m.removed, 0)::int8 AS "all_removed!"
               FROM mine m
               CROSS JOIN LATERAL (
                   SELECT SUM(o.added) AS added, SUM(o.skipped) AS skipped,
                          SUM(o.maybed) AS maybed, SUM(o.removed) AS removed
                   FROM pooled o
                   WHERE o.tag = m.tag
               ) p"#,
            user_id,
            excluded,
            i64::try_from(ACTIVITY_MIN_SEEN).unwrap_or(i64::MAX),
            i64::try_from(ACTIVITY_TAGS_SENT).unwrap_or(i64::MAX),
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?
        .into_iter()
        .map(|row| TagRates {
            tag: row.tag,
            role: row.role,
            outcomes: outcomes_of(row.added, row.skipped, row.maybed, row.removed),
            everyone: outcomes_of(row.all_added, row.all_skipped, row.all_maybed, row.all_removed),
        })
        .collect();
        // Skipped more than once and never added or saved, under any
        // commander, ranked by lift against other players. The pooled table
        // holds every player's swipes on each card, the user's included, so
        // theirs come off to leave everyone else's. Every candidate's own
        // swipes are skips, so the user's skip rate is 1 and the lift is the
        // inverse of the others' rate, smoothed toward the overall rate by
        // PASS_BASELINE_WEIGHT dealt cards. A card needs PASS_MIN_SCORE, so
        // one the others skip about as often takes many skips to show. The
        // pool is read through a lateral aggregate, as the tags' is. Both totals
        // are materialized, so they are summed once for all the candidates.
        let passes = query!(
            r#"WITH mine AS (
                   SELECT card_oracle_id,
                          SUM(skipped)::float8 AS skipped,
                          array_agg(commander_oracle_id) FILTER (WHERE skipped > 0) AS commander_ids
                   FROM user_card_signal
                   WHERE user_id = $1
                   GROUP BY card_oracle_id
                   HAVING SUM(added) = 0 AND SUM(maybed) = 0 AND SUM(skipped) > 1
               ),
               overall AS MATERIALIZED (
                   SELECT COALESCE(SUM(skipped)::float8
                                   / NULLIF(SUM(added + skipped + maybed), 0)::float8, 0.5) AS rate
                   FROM commander_card_signal
               ),
               pooled AS MATERIALIZED (
                   SELECT c.card_oracle_id,
                          SUM(c.skipped)::float8 AS skipped,
                          SUM(c.added + c.skipped + c.maybed)::float8 AS seen
                   FROM commander_card_signal c
                   WHERE c.card_oracle_id IN (SELECT card_oracle_id FROM mine)
                   GROUP BY c.card_oracle_id
               ),
               scored AS (
                   SELECT m.card_oracle_id, m.skipped, m.commander_ids,
                          m.skipped * ln(
                              (GREATEST(COALESCE(p.seen, 0) - m.skipped, 0) + $3::float8)
                              / NULLIF(GREATEST(COALESCE(p.skipped, 0) - m.skipped, 0)
                                       + $3::float8 * o.rate, 0)
                          ) AS score
                   FROM mine m
                   CROSS JOIN overall o
                   CROSS JOIN LATERAL (
                       SELECT SUM(q.skipped) AS skipped, SUM(q.seen) AS seen
                       FROM pooled q
                       WHERE q.card_oracle_id = m.card_oracle_id
                   ) p
               )
               SELECT s.card_oracle_id AS "card_oracle_id!",
                      s.skipped::int8 AS "skipped!",
                      COALESCE((SELECT array_agg(lc.name ORDER BY lc.name)
                                FROM latest_cards lc
                                WHERE lc.oracle_id = ANY(s.commander_ids)), '{}')
                          AS "commanders!: Vec<String>"
               FROM scored s
               WHERE s.score >= $4
               ORDER BY s.score DESC, s.skipped DESC, s.card_oracle_id
               LIMIT $2"#,
            user_id,
            i64::try_from(ACTIVITY_PASSES_SENT).unwrap_or(i64::MAX),
            PASS_BASELINE_WEIGHT,
            PASS_MIN_SCORE,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?
        .into_iter()
        .map(|row| PassCount {
            oracle_id: row.card_oracle_id,
            skipped: saturating_u32(row.skipped),
            commanders: row.commanders,
        })
        .collect();
        tx.commit().await.map_err(db)?;
        Ok(ActivityCounts {
            through,
            days,
            outcomes: outcomes_of(
                outcomes.added,
                outcomes.skipped,
                outcomes.maybed,
                outcomes.removed,
            ),
            roles,
            tags,
            passes,
        })
    }

    async fn fetch_home_counts(
        &self,
        user_id: uuid::Uuid,
        zone: Option<Tz>,
    ) -> Result<HomeCounts, CommanderSuggestionsError> {
        let db = |e: sqlx::Error| CommanderSuggestionsError::Database(e.into());
        let (through, week) = match zone {
            None => {
                let through =
                    query_scalar!(r#"SELECT (now() AT TIME ZONE 'UTC')::date AS "through!""#)
                        .fetch_one(&self.pool)
                        .await
                        .map_err(db)?;
                // date_trunc's week starts on Monday. The cast to timestamp keeps the
                // session's time zone out of it.
                let week = query!(
                    r#"SELECT day, added, skipped, maybed, removed
                       FROM user_daily_activity
                       WHERE user_id = $1
                         AND day >= date_trunc('week', $2::date::timestamp)::date - 7
                         AND day <= $2::date
                         AND added + skipped + maybed + removed > 0
                       ORDER BY day"#,
                    user_id,
                    through,
                )
                .fetch_all(&self.pool)
                .await
                .map_err(db)?
                .into_iter()
                .map(|row| OutcomeDay {
                    day: row.day,
                    outcomes: outcomes_of(row.added, row.skipped, row.maybed, row.removed),
                })
                .collect();
                (through, week)
            }
            Some(zone) => {
                let mut conn = self.pool.acquire().await.map_err(db)?;
                let through = local_today(&mut conn, zone).await.map_err(db)?;
                let first = local_days::last_monday(through);
                let week = fetch_zone_days(&mut conn, user_id, zone, first)
                    .await
                    .map_err(db)?
                    .into_iter()
                    .filter(|&(day, counts)| {
                        day >= first
                            && day <= through
                            && (counts.added > 0
                                || counts.skipped > 0
                                || counts.maybed > 0
                                || counts.removed > 0)
                    })
                    .map(|(day, counts)| OutcomeDay {
                        day,
                        outcomes: outcomes_of(
                            counts.added,
                            counts.skipped,
                            counts.maybed,
                            counts.removed,
                        ),
                    })
                    .collect();
                (through, week)
            }
        };
        let last_added = query!(
            r#"SELECT dc.deck_id, d.name AS deck_name, dc.scryfall_data_id,
                      dc.created_at AS added_at
               FROM decks d
               JOIN deck_cards dc ON dc.deck_id = d.id
               WHERE d.user_id = $1
               ORDER BY dc.created_at DESC, dc.deck_id, dc.oracle_id
               LIMIT 1"#,
            user_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?
        .map(|row| LastAddedRow {
            deck_id: row.deck_id,
            deck_name: row.deck_name,
            scryfall_data_id: row.scryfall_data_id,
            added_at: row.added_at,
        });
        Ok(HomeCounts {
            through,
            week,
            last_added,
        })
    }

    async fn dismiss_commander(
        &self,
        request: &CommanderDismissal,
    ) -> Result<(), CommanderSuggestionsError> {
        query!(
            r#"INSERT INTO user_commander_dismissals (user_id, oracle_id)
               VALUES ($1, $2)
               ON CONFLICT (user_id, oracle_id) DO UPDATE SET dismissed_at = now()"#,
            request.user_id,
            request.oracle_id,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| CommanderSuggestionsError::Database(e.into()))?;
        Ok(())
    }

    async fn undismiss_commander(
        &self,
        request: &CommanderDismissal,
    ) -> Result<(), CommanderSuggestionsError> {
        query!(
            "DELETE FROM user_commander_dismissals WHERE user_id = $1 AND oracle_id = $2",
            request.user_id,
            request.oracle_id,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| CommanderSuggestionsError::Database(e.into()))?;
        Ok(())
    }

    async fn clear_commander_dismissals(
        &self,
        user_id: uuid::Uuid,
    ) -> Result<u64, CommanderSuggestionsError> {
        let result = query!(
            "DELETE FROM user_commander_dismissals WHERE user_id = $1",
            user_id
        )
        .execute(&self.pool)
        .await
        .map_err(|e| CommanderSuggestionsError::Database(e.into()))?;
        Ok(result.rows_affected())
    }

    async fn delete_deck_card(&self, request: &DeleteDeckCard) -> Result<(), DeleteDeckCardError> {
        if !request
            .user_id
            .owns_deck(request.deck_id, &self.pool)
            .await?
        {
            return Err(DeleteDeckCardError::Forbidden);
        }
        let mut tx = self.pool.begin().await?;
        // A card an older client names by a printing zervice removed is the row its replacement
        // holds.
        let card_id = current_printing(&mut *tx, request.scryfall_data_id).await?;
        let deleted = query!(
            "DELETE FROM deck_cards WHERE deck_id = $1 AND scryfall_data_id = $2
             RETURNING oracle_id",
            request.deck_id,
            card_id
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(deleted) = deleted else {
            return Err(DeleteDeckCardError::NotFound);
        };
        // A deliberate single-card removal is a "doesn't fit" signal: suppress
        // the card so the deck-aware search stops re-serving it. An undo of an
        // add puts things back as they were, and bulk deletes (replace-mode
        // imports) intentionally don't suppress either.
        if request.reason == DeleteReason::Removal {
            query!(
                r#"INSERT INTO deck_card_suppressions (deck_id, oracle_id, source)
               VALUES ($1, $2, 'removal')
               ON CONFLICT (deck_id, oracle_id) DO UPDATE SET
                   source = EXCLUDED.source,
                   suppressed_at = now()"#,
                request.deck_id,
                deleted.oracle_id,
            )
            .execute(&mut *tx)
            .await?;
        }
        touch_deck(&mut tx, request.deck_id).await?;
        tx.commit().await?;
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one transaction: the ownership lock, the card limit, the upserts, then the replace-mode deletes"
    )]
    async fn apply_import_batch(
        &self,
        user_id: uuid::Uuid,
        deck_id: uuid::Uuid,
        mode: zwipe_core::domain::deck::ImportMode,
        batch: &[ImportRow],
        card_limit: i64,
        email_verified: bool,
    ) -> Result<Vec<DeckCard>, ImportDeckCardsError> {
        let db = |e: sqlx::Error| ImportDeckCardsError::Database(e.into());
        let mut tx = self.pool.begin().await.map_err(db)?;

        // Ownership + row lock in one shot. FOR UPDATE serializes concurrent
        // imports (and card adds) on this deck, closing the limit TOCTOU.
        // Runs before the empty-batch return so a foreign deck is Forbidden
        // regardless of what resolved.
        let owned = sqlx::query_scalar!(
            "SELECT id FROM decks WHERE id = $1 AND user_id = $2 FOR UPDATE",
            deck_id,
            user_id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        if owned.is_none() {
            return Err(ImportDeckCardsError::Forbidden);
        }

        // An import where nothing resolved never wipes a board.
        if batch.is_empty() {
            return Ok(vec![]);
        }

        // The deck's current total, read under the lock.
        let card_count = deck_total(&mut tx, deck_id).await.map_err(db)?;

        // Copies the import takes away: the upsert overwrites a card it names on whichever board
        // holds it, and replace mode also clears every board it names.
        let import_oracle_ids: Vec<uuid::Uuid> = batch.iter().map(|row| row.oracle_id).collect();
        let cleared_boards: Vec<String> = if mode.is_replace() {
            batch
                .iter()
                .map(|row| row.board.display_name().to_string())
                .collect()
        } else {
            Vec::new()
        };
        let outgoing: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(quantity), 0) FROM deck_cards WHERE deck_id = $1 AND (oracle_id = ANY($2) OR board = ANY($3))",
        )
        .bind(deck_id)
        .bind(&import_oracle_ids)
        .bind(&cleared_boards)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        let import_total: i64 = batch.iter().map(|row| i64::from(row.quantity)).sum();
        let post_import_total = add_mode_total(card_count, outgoing, import_total);
        // A total past i64 is over any limit.
        if post_import_total.is_none_or(|total| total > card_limit) {
            return Err(if email_verified {
                ImportDeckCardsError::LimitReached
            } else {
                ImportDeckCardsError::UnverifiedLimitReached
            });
        }

        // Each row's finish, one its printing is sold in: the marked one where it is, else the
        // printing's default. An import never fails over a finish.
        let printing_ids: Vec<uuid::Uuid> = batch.iter().map(|row| row.scryfall_data_id).collect();
        let finishes: HashMap<uuid::Uuid, Vec<String>> = query!(
            "SELECT id, finishes FROM scryfall_data WHERE id = ANY($1)",
            &printing_ids
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?
        .into_iter()
        .map(|printing| (printing.id, printing.finishes))
        .collect();
        // A card already in the deck keeps its printing unless the import names one, so an
        // unnamed row's mark is checked against the kept printing; one it isn't sold in leaves the
        // copy's finish as it is.
        let oracle_ids: Vec<uuid::Uuid> = batch.iter().map(|row| row.oracle_id).collect();
        let kept: HashMap<uuid::Uuid, (CardFinish, Vec<String>)> = query!(
            "SELECT dc.oracle_id, dc.finish, sd.finishes FROM deck_cards dc
             JOIN scryfall_data sd ON sd.id = dc.scryfall_data_id
             WHERE dc.deck_id = $1 AND dc.oracle_id = ANY($2)",
            deck_id,
            &oracle_ids
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?
        .into_iter()
        .map(|row| {
            let finish = row
                .finish
                .parse()
                .unwrap_or_else(|_| CardFinish::default_in(&row.finishes));
            (row.oracle_id, (finish, row.finishes))
        })
        .collect();
        let settled = |row: &ImportRow| {
            if row.printing != RowPrinting::Named
                && let Some((finish, sold)) = kept.get(&row.oracle_id)
            {
                return row.finish.filter(|f| f.is_listed(sold)).unwrap_or(*finish);
            }
            let sold = finishes
                .get(&row.scryfall_data_id)
                .map_or(&[][..], Vec::as_slice);
            CardFinish::settle(row.finish, sold)
        };
        let mut qb: QueryBuilder<sqlx::Postgres> = QueryBuilder::new(
            "INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, board, finish) ",
        );
        qb.push_values(batch, |mut b, row| {
            b.push_bind(deck_id)
                .push_bind(row.scryfall_data_id)
                .push_bind(row.oracle_id)
                .push_bind(row.quantity)
                .push_bind(row.board.display_name())
                .push_bind(settled(row).as_str());
        });
        // A card already in the deck takes the import's finish where the import marked one or
        // named its printing, and keeps its own otherwise.
        let finish_set: Vec<uuid::Uuid> = batch
            .iter()
            .filter(|row| row.finish.is_some() || row.printing == RowPrinting::Named)
            .map(|row| row.oracle_id)
            .collect();
        let named_printings: Vec<uuid::Uuid> = batch
            .iter()
            .filter(|row| row.printing == RowPrinting::Named)
            .map(|row| row.scryfall_data_id)
            .collect();
        // `mvp_at` must follow the board: an import that moves a starred card
        // off the mainboard has to drop the star, or it strands an MVP the
        // podium cap can't see (the cap counts mainboard stars only). A CHECK
        // constraint backs this up. A card already in the deck takes the
        // imported printing only when the import named it.
        qb.push(
            " ON CONFLICT (deck_id, oracle_id) DO UPDATE SET quantity = EXCLUDED.quantity, board = EXCLUDED.board, mvp_at = CASE WHEN EXCLUDED.board = 'deck' THEN deck_cards.mvp_at ELSE NULL END, scryfall_data_id = CASE WHEN EXCLUDED.scryfall_data_id = ANY(",
        );
        qb.push_bind(named_printings);
        qb.push(
            ") THEN EXCLUDED.scryfall_data_id ELSE deck_cards.scryfall_data_id END, finish = CASE WHEN EXCLUDED.oracle_id = ANY(",
        );
        qb.push_bind(finish_set);
        qb.push(
            ") THEN EXCLUDED.finish ELSE deck_cards.finish END RETURNING deck_id::TEXT, scryfall_data_id::TEXT, oracle_id::TEXT, quantity, board, mvp_at, flagged, finish",
        );
        let rows: Vec<DatabaseDeckCard> =
            qb.build_query_as().fetch_all(&mut *tx).await.map_err(db)?;
        let deck_cards: Vec<DeckCard> = rows
            .into_iter()
            .map(|r| {
                r.try_into()
                    .map_err(|e: IntoDeckCardError| ImportDeckCardsError::Database(e.into()))
            })
            .collect::<Result<Vec<_>, _>>()?;

        // Replace mode: each board present in the import becomes exactly the
        // imported list. Boards absent from the import are untouched. Bulk
        // deletes intentionally don't suppress.
        if mode.is_replace() {
            let boards: std::collections::HashSet<Board> =
                batch.iter().map(|row| row.board).collect();
            for board in boards {
                let keep: Vec<uuid::Uuid> = batch
                    .iter()
                    .filter(|row| row.board == board)
                    .map(|row| row.oracle_id)
                    .collect();
                sqlx::query(
                    "DELETE FROM deck_cards WHERE deck_id = $1 AND board = $2 AND NOT (oracle_id = ANY($3))",
                )
                .bind(deck_id)
                .bind(board.display_name())
                .bind(&keep)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            }
        }

        touch_deck(&mut tx, deck_id).await.map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(deck_cards)
    }

    // == clone ==
    async fn clone_deck(
        &self,
        request: &CloneDeck,
        deck_limit: i64,
    ) -> Result<uuid::Uuid, CloneDeckError> {
        let mut tx = self.pool.begin().await?;
        let deck_count = lock_user_and_count_decks(&mut tx, request.user_id).await?;
        if let Some(id) = request.id
            && let Some(owner) = deck_owner(&mut tx, id).await?
        {
            if owner != request.user_id {
                return Err(CloneDeckError::IdTaken);
            }
            tx.rollback().await?;
            return Ok(id);
        }
        if deck_count >= deck_limit {
            return Err(if request.email_verified {
                CloneDeckError::LimitReached
            } else {
                CloneDeckError::UnverifiedLimitReached
            });
        }

        // 1. Insert the new deck row by SELECT-ing from the source. Name and
        //    owner are caller-supplied; commander / partner / background /
        //    signature_spell / format copy column-to-column, sidestepping
        //    any Rust-side serialization. Returns only the new id.
        //
        //    A unique violation on unique_deck_name_per_user is converted to
        //    CloneDeckError::Duplicate via the From<sqlx::Error> impl.
        let new_deck_id = sqlx::query_scalar!(
            r#"
            INSERT INTO decks (
                id, name, commander_id, partner_commander_id, background_id,
                signature_spell_id, format, tags, power_level, other_tags, oracle_tags,
                land_target, ramp_target, draw_target, removal_target, wipe_target, targets_off, price_target, price_target_currency, user_id
            )
            SELECT
                COALESCE($4, gen_random_uuid()), $1, commander_id, partner_commander_id, background_id,
                signature_spell_id, format, tags, power_level, other_tags, oracle_tags,
                land_target, ramp_target, draw_target, removal_target, wipe_target, targets_off, price_target, price_target_currency, $2
            FROM decks
            WHERE id = $3
            RETURNING id
            "#,
            request.new_name.to_string(),
            request.user_id,
            request.source_deck_id,
            request.id,
        )
        .fetch_one(&mut *tx)
        .await?;

        // 2. Bulk copy every deck_cards row from source to new deck in a
        //    single SQL statement. Preserves board / quantity / finish /
        //    scryfall_data_id / oracle_id verbatim. No Rust-side iteration.
        sqlx::query!(
            r#"
            INSERT INTO deck_cards (deck_id, scryfall_data_id, oracle_id, quantity, board, mvp_at, finish)
            SELECT $1, scryfall_data_id, oracle_id, quantity, board, mvp_at, finish
            FROM deck_cards
            WHERE deck_id = $2
            "#,
            new_deck_id,
            request.source_deck_id,
        )
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(new_deck_id)
    }

    // == share ==
    async fn set_share_token(&self, deck_id: uuid::Uuid) -> Result<uuid::Uuid, ShareDeckError> {
        // Always regenerates: re-sharing rotates the token so old links die.
        let token = query_scalar!(
            r#"UPDATE decks SET share_token = gen_random_uuid(), updated_at = now()
               WHERE id = $1
               RETURNING share_token AS "share_token!""#,
            deck_id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ShareDeckError::Database(e.into()))?
        .ok_or(ShareDeckError::NotFound)?;
        Ok(token)
    }

    async fn clear_share_token(&self, deck_id: uuid::Uuid) -> Result<(), ShareDeckError> {
        let result = query!(
            "UPDATE decks SET share_token = NULL, updated_at = now() WHERE id = $1",
            deck_id
        )
        .execute(&self.pool)
        .await
        .map_err(|e| ShareDeckError::Database(e.into()))?;
        if result.rows_affected() == 0 {
            return Err(ShareDeckError::NotFound);
        }
        Ok(())
    }

    async fn fetch_deck_id_by_share_token(
        &self,
        token: uuid::Uuid,
    ) -> Result<Option<(uuid::Uuid, uuid::Uuid)>, anyhow::Error> {
        let row = query!(
            "SELECT id, user_id FROM decks WHERE share_token = $1",
            token
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| (r.id, r.user_id)))
    }
}

/// Today in `zone`, by the database's clock.
async fn local_today(conn: &mut PgConnection, zone: Tz) -> Result<NaiveDate, sqlx::Error> {
    let now: DateTime<Utc> = query_scalar!(r#"SELECT now() AS "now!""#)
        .fetch_one(conn)
        .await?;
    Ok(local_days::local_day(now, zone))
}

/// The user's days from about `first` on, grouped in `zone`: the UTC days before the cutover as
/// they are, and every 15 minute bucket from it on. A caller drops the days before `first`,
/// which a bucket read wide enough for any zone can reach.
async fn fetch_zone_days(
    conn: &mut PgConnection,
    user_id: uuid::Uuid,
    zone: Tz,
    first: NaiveDate,
) -> Result<BTreeMap<NaiveDate, DayCounts>, sqlx::Error> {
    let dated = query!(
        r#"SELECT day,
                  (swipes_right + swipes_left + swipes_up + swipes_down)::int8 AS "swipes!",
                  searches, added, skipped, maybed, removed
           FROM user_daily_activity
           WHERE user_id = $1
             AND day >= $2
             AND day < (SELECT day FROM user_activity_cutover)"#,
        user_id,
        first,
    )
    .fetch_all(&mut *conn)
    .await?;
    // No zone is two days from UTC.
    let from = first.checked_sub_days(Days::new(2)).unwrap_or(first);
    let buckets = query!(
        r#"SELECT bucket,
                  (swipes_right + swipes_left + swipes_up + swipes_down)::int8 AS "swipes!",
                  searches, added, skipped, maybed, removed
           FROM user_activity_buckets
           WHERE user_id = $1
             AND bucket >= GREATEST($2::date, (SELECT day FROM user_activity_cutover))::timestamp
                           AT TIME ZONE 'UTC'"#,
        user_id,
        from,
    )
    .fetch_all(conn)
    .await?;
    Ok(local_days::group(
        dated.into_iter().map(|row| {
            let counts = DayCounts {
                swipes: row.swipes,
                searches: row.searches,
                added: row.added,
                skipped: row.skipped,
                maybed: row.maybed,
                removed: row.removed,
            };
            (row.day, counts)
        }),
        buckets.into_iter().map(|row| {
            let counts = DayCounts {
                swipes: row.swipes,
                searches: row.searches,
                added: row.added,
                skipped: row.skipped,
                maybed: row.maybed,
                removed: row.removed,
            };
            (row.bucket, counts)
        }),
        zone,
    ))
}

/// Four database sums as outcomes, each 0 below zero.
fn outcomes_of(added: i64, skipped: i64, maybed: i64, removed: i64) -> SwipeOutcomes {
    let count = |n: i64| u64::try_from(n).unwrap_or(0);
    SwipeOutcomes {
        added: count(added),
        skipped: count(skipped),
        maybed: count(maybed),
        removed: count(removed),
    }
}

/// A count from the database as a `u32`: 0 below zero and `u32::MAX` past it.
fn saturating_u32(n: i64) -> u32 {
    u32::try_from(n.max(0)).unwrap_or(u32::MAX)
}

/// The finishes Scryfall says the printing `id` is sold in; empty for a printing it lists none
/// for, or one that isn't there.
async fn printing_finishes(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: uuid::Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    let finishes = query_scalar!("SELECT finishes FROM scryfall_data WHERE id = $1", id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(finishes.unwrap_or_default())
}

/// The finish a patch leaves on its row, where it sets the finish or the printing: the finish
/// asked for, settled on the target printing ([`CardFinish::settle`]); else the row's own while
/// the new printing is sold in it; else the new printing's default. `None` when the patch touches neither.
async fn patch_finish(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    request: &UpdateDeckCard,
) -> Result<Option<CardFinish>, UpdateDeckCardError> {
    if request.finish.is_none() && request.new_scryfall_data_id.is_none() {
        return Ok(None);
    }
    let target = request
        .new_scryfall_data_id
        .unwrap_or(request.scryfall_data_id);
    let finishes = printing_finishes(tx, target).await?;
    if let Some(asked) = request.finish {
        return Ok(Some(CardFinish::settle(Some(asked), &finishes)));
    }
    let current: String = query_scalar!(
        "SELECT finish FROM deck_cards WHERE deck_id = $1 AND scryfall_data_id = $2",
        request.deck_id,
        request.scryfall_data_id
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(UpdateDeckCardError::NotFound)?;
    let kept = current
        .parse::<CardFinish>()
        .ok()
        .filter(|finish| finish.is_listed(&finishes));
    Ok(Some(
        kept.unwrap_or_else(|| CardFinish::default_in(&finishes)),
    ))
}

/// Refuses swapping `request`'s card to the printing `new_id` of another card: the row keeps
/// its oracle id, so a printing of another card would break the singleton and commander checks
/// keyed on it.
async fn check_same_card(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    request: &UpdateDeckCard,
    new_id: uuid::Uuid,
) -> Result<(), UpdateDeckCardError> {
    let current = query_scalar!(
        "SELECT oracle_id FROM deck_cards WHERE deck_id = $1 AND scryfall_data_id = $2",
        request.deck_id,
        request.scryfall_data_id
    )
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(UpdateDeckCardError::NotFound)?;
    let swapped = query_scalar!("SELECT oracle_id FROM scryfall_data WHERE id = $1", new_id)
        .fetch_optional(&mut **tx)
        .await?
        .flatten();
    if swapped == Some(current) {
        Ok(())
    } else {
        Err(UpdateDeckCardError::PrintingMismatch)
    }
}

/// Refuses raising `request`'s card to `quantity` past the deck's `card_limit`, under the deck
/// row lock the caller holds, as an add is refused. A lowered or unchanged count always passes,
/// so a deck already over its limit can come down; a card not in the deck is left to the update
/// to report.
async fn check_raise(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    request: &UpdateDeckCard,
    quantity: &Quantity,
    card_limit: i64,
    email_verified: bool,
) -> Result<(), UpdateDeckCardError> {
    let current = query_scalar!(
        "SELECT quantity FROM deck_cards WHERE deck_id = $1 AND scryfall_data_id = $2",
        request.deck_id,
        request.scryfall_data_id
    )
    .fetch_optional(&mut **tx)
    .await?;
    let Some(current) = current.filter(|current| **quantity > *current) else {
        return Ok(());
    };
    let others = deck_total(tx, request.deck_id)
        .await?
        .saturating_sub(i64::from(current));
    if exceeds_card_limit(others, i64::from(**quantity), card_limit) {
        return Err(if email_verified {
            UpdateDeckCardError::LimitReached
        } else {
            UpdateDeckCardError::UnverifiedLimitReached
        });
    }
    Ok(())
}

/// The cards a deck holds toward its limit: every copy on every board, plus one for each filled
/// command zone slot (commander, partner, background, signature spell).
async fn deck_total(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    deck_id: uuid::Uuid,
) -> Result<i64, sqlx::Error> {
    query_scalar!(
        r#"SELECT (
               (SELECT COALESCE(SUM(quantity), 0) FROM deck_cards WHERE deck_id = $1)
               + (SELECT num_nonnulls(commander_id, partner_commander_id, background_id, signature_spell_id)
                  FROM decks WHERE id = $1)
           )::BIGINT AS "total!""#,
        deck_id
    )
    .fetch_one(&mut **tx)
    .await
}

/// Whether adding `adding` cards to a deck holding `card_count` passes `card_limit`.
/// A total past `i64` is over any limit.
fn exceeds_card_limit(card_count: i64, adding: i64, card_limit: i64) -> bool {
    card_count
        .checked_add(adding)
        .is_none_or(|total| total > card_limit)
}

/// A deck's total after an import in either mode: the imported quantities replace
/// the `overlap`, the copies the import takes away. `None` when the total overflows `i64`.
fn add_mode_total(card_count: i64, overlap: i64, import_total: i64) -> Option<i64> {
    card_count.checked_sub(overlap)?.checked_add(import_total)
}

/// `request` with each slot an older client sets to a printing zervice removed set to its
/// replacement instead.
async fn current_slots(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    request: &UpdateDeckProfile,
) -> Result<UpdateDeckProfile, sqlx::Error> {
    let mut slots = [
        request.commander_id,
        request.partner_commander_id,
        request.background_id,
        request.signature_spell_id,
    ];
    for slot in &mut slots {
        if let Some(Some(id)) = slot {
            *id = current_printing(&mut **tx, *id).await?;
        }
    }
    let [
        commander_id,
        partner_commander_id,
        background_id,
        signature_spell_id,
    ] = slots;
    Ok(UpdateDeckProfile {
        commander_id,
        partner_commander_id,
        background_id,
        signature_spell_id,
        ..request.clone()
    })
}

/// One add or skip, with the card's stored role slugs. Roles that don't parse read as none.
fn deck_swipe(
    at: chrono::DateTime<chrono::Utc>,
    outcome: SwipeOutcome,
    roles: serde_json::Value,
) -> DeckSwipe {
    DeckSwipe {
        at,
        outcome,
        roles: serde_json::from_value(roles).unwrap_or_default(),
    }
}

/// `request` with the row it names and the printing it swaps to each set to the replacement when
/// an older client names a printing zervice removed.
async fn current_card_request(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    request: &UpdateDeckCard,
) -> Result<UpdateDeckCard, sqlx::Error> {
    let new_scryfall_data_id = match request.new_scryfall_data_id {
        Some(id) => Some(current_printing(&mut **tx, id).await?),
        None => None,
    };
    Ok(UpdateDeckCard {
        scryfall_data_id: current_printing(&mut **tx, request.scryfall_data_id).await?,
        new_scryfall_data_id,
        ..request.clone()
    })
}

/// The printing `id` stands for now: the live replacement `removed_printings` logs for a printing
/// zervice removed, which an older client
/// may still name, else `id` itself.
async fn current_printing<'e, E: sqlx::PgExecutor<'e>>(
    executor: E,
    id: uuid::Uuid,
) -> Result<uuid::Uuid, sqlx::Error> {
    let replacement: Option<Option<uuid::Uuid>> = query_scalar(
        "SELECT rp.replacement_id FROM removed_printings rp WHERE rp.id = $1 \
         AND EXISTS (SELECT 1 FROM scryfall_data sd WHERE sd.id = rp.replacement_id)",
    )
    .bind(id)
    .fetch_optional(executor)
    .await?;
    Ok(replacement.flatten().unwrap_or(id))
}

/// The off list as stored: a JSON array of names.
fn targets_off_to_json(off: &TargetsOff) -> serde_json::Value {
    serde_json::json!(off)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_limit_counts_the_cards_being_added() {
        assert!(!exceeds_card_limit(99, 1, 100));
        assert!(exceeds_card_limit(99, 2, 100));
    }

    #[test]
    fn an_overflowing_total_is_over_the_limit() {
        assert!(exceeds_card_limit(i64::MAX, 1, 100));
    }

    #[test]
    fn add_mode_total_replaces_the_overlap() {
        assert_eq!(add_mode_total(60, 4, 10), Some(66));
    }

    #[test]
    fn add_mode_total_overflow_is_none() {
        assert_eq!(add_mode_total(i64::MAX, 0, 1), None);
    }
}
