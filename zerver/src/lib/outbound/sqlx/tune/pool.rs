//! The cards Adds picks from, read once and held in memory.
//!
//! The placed list is one printing of every card a Commander deck may play, with its place by
//! rank. It is the same for every commander and reading it scans every printing, so the
//! adapter holds it in a [`Kept`] slot for [`LIFETIME`] and [`within`] narrows it to one
//! commander's colors without a query.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use sqlx::types::Json;
use sqlx::{PgPool, query};
use tokio::sync::Mutex;
use tokio::time::Instant;
use zwipe_core::domain::card::scryfall_data::card_faces::CardFaces;

use crate::domain::tune::adds::candidates::{PoolCard, Printing};

/// How long a loaded placed list is served before it is read again. Ranks and cards change
/// with the nightly card sync, so an hour-old list is at most an hour behind it.
pub const LIFETIME: Duration = Duration::from_secs(3600);

/// One card of the placed list: the pool card with what narrowing to a commander reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The card as a pool hands it out.
    pub card: PoolCard,
    /// Its color identity.
    pub identity: Vec<String>,
    /// Its name lowercased by the database.
    pub name: String,
    /// Its front face's name lowercased by the database: the whole name for a one-faced card.
    pub front: String,
}

/// How far down the placed list a pool reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Depths {
    /// The best-ranked cards of any color that may be in the pool.
    pub filler: usize,
    /// The best-ranked cards inside the commander's colors that are in the pool.
    pub ranked: usize,
}

/// The pool for a deck whose colors are `identity`, out of `placed` in its order: every card
/// inside those colors that is among the `depths.filler` best-ranked of any color, among the
/// `depths.ranked` best-ranked inside the colors, or whose lowercased name or front face is
/// among `names`.
pub fn within(
    placed: &[Placed],
    identity: &[String],
    names: &[String],
    depths: Depths,
) -> Vec<PoolCard> {
    let names: HashSet<&str> = names.iter().map(String::as_str).collect();
    let inside = placed
        .iter()
        .filter(|card| card.identity.iter().all(|color| identity.contains(color)));
    let kept = inside.zip(1_usize..).filter(|(card, inside_place)| {
        card.card.place <= depths.filler
            || *inside_place <= depths.ranked
            || names.contains(card.name.as_str())
            || names.contains(card.front.as_str())
    });
    kept.map(|(card, _)| card.card.clone()).collect()
}

/// A value that is loaded once and served from memory until its lifetime runs out.
///
/// Callers go through the slot one at a time, so two that find it empty or expired make one
/// load: the second waits and is served what the first loaded. A load that fails stores
/// nothing, and the next caller loads again. Clones share one slot.
#[derive(Debug)]
pub struct Kept<V> {
    slot: Arc<Mutex<Option<Held<V>>>>,
}

/// A loaded value and when it stops being served.
#[derive(Debug)]
struct Held<V> {
    expires_at: Instant,
    value: Arc<V>,
}

impl<V> Clone for Kept<V> {
    fn clone(&self) -> Self {
        Self {
            slot: Arc::clone(&self.slot),
        }
    }
}

impl<V> Default for Kept<V> {
    fn default() -> Self {
        Self {
            slot: Arc::new(Mutex::new(None)),
        }
    }
}

impl<V> Kept<V> {
    /// The held value while it is younger than `lifetime`, else what `load` returns, held from
    /// then on.
    ///
    /// # Errors
    ///
    /// `load` failing. A value past its lifetime is not served in its place.
    pub async fn get_or_load<F, Fut>(
        &self,
        lifetime: Duration,
        load: F,
    ) -> Result<Arc<V>, anyhow::Error>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<V, anyhow::Error>>,
    {
        let mut slot = self.slot.lock().await;
        if let Some(held) = slot.as_ref()
            && Instant::now() < held.expires_at
        {
            return Ok(Arc::clone(&held.value));
        }
        // Dropped before the load so the old list and the new one are never both in memory.
        *slot = None;
        let value = Arc::new(load().await?);
        let now = Instant::now();
        let expires_at = now.checked_add(lifetime).unwrap_or(now);
        *slot = Some(Held {
            expires_at,
            value: Arc::clone(&value),
        });
        Ok(value)
    }
}

/// The placed list as the adapter holds it.
pub type AddPool = Kept<Vec<Placed>>;

/// Reads the placed list: one printing of each card a Commander deck may play that has an
/// EDHREC rank, best rank first, each with its place among them.
///
/// # Errors
///
/// The query failing, or a place that doesn't fit a `usize`.
pub async fn fetch_placed(pool: &PgPool) -> Result<Vec<Placed>, anyhow::Error> {
    // `place` counts every card of the list, so a card with no color identity keeps its place
    // and is left out only after the count. Every output column is named with its
    // nullability: none of them reaches the reply through an outer join.
    let rows = query!(
        r#"
        WITH legal AS (
            SELECT DISTINCT ON (s.oracle_id)
                   s.id, s.name, s.oracle_id, s.mana_cost, s.cmc, s.type_line, s.oracle_text,
                   s.card_faces, s.color_identity, s.edhrec_rank, s.power, s.toughness,
                   s.loyalty
            FROM scryfall_data s
            WHERE s.legalities->>'commander' = 'legal'
              AND s.edhrec_rank IS NOT NULL
              AND s.layout NOT IN ('token', 'double_faced_token', 'art_series', 'emblem',
                                   'planar', 'scheme', 'vanguard', 'reversible_card')
              AND s.set_type NOT IN ('token', 'memorabilia', 'funny', 'minigame', 'alchemy')
              AND 'paper' = ANY (s.games)
              AND coalesce(s.type_line, '') NOT LIKE 'Basic %'
              AND coalesce(s.type_line, '') !~ '(Token|Conspiracy|Sticker|Attraction|Dungeon)'
            ORDER BY s.oracle_id, (s.lang = 'en') DESC, s.released_at DESC, s.id
        ),
        placed AS (
            SELECT legal.*, row_number() OVER (ORDER BY edhrec_rank, oracle_id) AS place
            FROM legal
        )
        SELECT id AS "id!", name AS "name!", lower(name) AS "lowered!",
               lower(split_part(name, ' // ', 1)) AS "front!", mana_cost, cmc, type_line,
               oracle_text, card_faces AS "card_faces?: Json<CardFaces>",
               color_identity AS "color_identity!", power, toughness, loyalty,
               edhrec_rank AS "rank!", place AS "place!",
               (SELECT p.card_roles
                FROM card_profiles p
                JOIN scryfall_data s2 ON s2.id = p.scryfall_data_id
                WHERE s2.oracle_id = placed.oracle_id
                  AND jsonb_typeof(p.card_roles) = 'array'
                ORDER BY s2.id
                LIMIT 1) AS "roles?: Json<Vec<String>>"
        FROM placed
        WHERE color_identity IS NOT NULL
        ORDER BY place
        "#,
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|row| {
            let printing = Printing {
                id: row.id,
                name: row.name,
                mana_cost: row.mana_cost,
                mana_value: row.cmc.unwrap_or(0.0),
                type_line: row.type_line,
                oracle_text: row.oracle_text,
                faces: row.card_faces.map_or_default(|faces| faces.0.to_vec()),
                power: row.power,
                toughness: row.toughness,
                loyalty: row.loyalty,
                roles: row.roles.map_or_default(|roles| roles.0),
                rank: row.rank,
                place: usize::try_from(row.place)?,
            };
            Ok(Placed {
                card: PoolCard::from(printing),
                identity: row.color_identity,
                name: row.lowered,
                front: row.front,
            })
        })
        .collect()
}
