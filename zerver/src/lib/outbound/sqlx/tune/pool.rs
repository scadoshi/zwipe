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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use anyhow::anyhow;
    use uuid::Uuid;

    use super::*;

    /// A card of the placed list at `place` with color identity `colors`, one letter a color.
    fn placed(name: &str, colors: &str, place: usize) -> Placed {
        let printing = Printing {
            id: Uuid::from_u128(u128::try_from(place).unwrap()),
            name: name.to_owned(),
            mana_cost: None,
            mana_value: 0.0,
            type_line: Some("Instant".to_owned()),
            oracle_text: None,
            faces: Vec::new(),
            power: None,
            toughness: None,
            loyalty: None,
            roles: Vec::new(),
            rank: i32::try_from(place).unwrap(),
            place,
        };
        Placed {
            card: PoolCard::from(printing),
            identity: colors.chars().map(String::from).collect(),
            name: name.to_lowercase(),
            front: name.split(" // ").next().unwrap().to_lowercase(),
        }
    }

    fn colors(colors: &str) -> Vec<String> {
        colors.chars().map(String::from).collect()
    }

    fn names_of(pool: &[PoolCard]) -> Vec<&str> {
        pool.iter().map(|card| card.card.name.as_str()).collect()
    }

    fn list() -> Vec<Placed> {
        vec![
            placed("Ring", "", 1),
            placed("Counter", "U", 2),
            placed("Bolt", "R", 3),
            placed("Helix", "RW", 4),
            placed("Slash", "R", 5),
            placed("Charm", "WBR", 6),
            placed("Fire // Ice", "UR", 7),
            placed("Path", "W", 8),
            placed("Shock", "R", 9),
        ]
    }

    #[test]
    fn a_pool_holds_the_cards_inside_the_colors_that_either_depth_reaches() {
        let depths = Depths {
            filler: 4,
            ranked: 2,
        };
        // Inside red: Ring, Bolt, Slash, Shock. The filler depth reaches the first two, the
        // ranked depth the same two, and neither reaches Slash or Shock.
        let red = within(&list(), &colors("R"), &[], depths);
        assert_eq!(names_of(&red), ["Ring", "Bolt"]);
        // Inside red and white, Helix is fourth of any color and third inside.
        let boros = within(&list(), &colors("RW"), &[], depths);
        assert_eq!(names_of(&boros), ["Ring", "Bolt", "Helix"]);
        let deep = Depths {
            filler: 1,
            ranked: 3,
        };
        let ranked = within(&list(), &colors("R"), &[], deep);
        assert_eq!(names_of(&ranked), ["Ring", "Bolt", "Slash"]);
        let places: Vec<usize> = ranked.iter().map(|card| card.place).collect();
        assert_eq!(places, [1, 3, 5], "a place counts cards outside the colors");
    }

    #[test]
    fn a_named_card_is_in_the_pool_past_both_depths_only_inside_the_colors() {
        let depths = Depths {
            filler: 1,
            ranked: 1,
        };
        let names = ["shock".to_owned(), "fire".to_owned(), "path".to_owned()];
        let red = within(&list(), &colors("R"), &names, depths);
        assert_eq!(names_of(&red), ["Ring", "Shock"]);
        let izzet = within(&list(), &colors("UR"), &names, depths);
        assert_eq!(names_of(&izzet), ["Ring", "Fire // Ice", "Shock"]);
        let whole = ["fire // ice".to_owned()];
        let by_whole_name = within(&list(), &colors("UR"), &whole, depths);
        assert_eq!(names_of(&by_whole_name), ["Ring", "Fire // Ice"]);
        let colorless = within(&list(), &[], &names, depths);
        assert_eq!(names_of(&colorless), ["Ring"]);
    }

    #[tokio::test]
    async fn a_second_call_is_served_from_memory_without_loading() {
        let kept: Kept<u32> = Kept::default();
        let loads = AtomicU32::new(0);
        for _ in 0..3 {
            let value = kept
                .get_or_load(LIFETIME, || async {
                    loads.fetch_add(1, Ordering::SeqCst);
                    Ok(7)
                })
                .await
                .unwrap();
            assert_eq!(*value, 7);
        }
        assert_eq!(loads.load(Ordering::SeqCst), 1);
        let clone = kept.clone();
        let value = clone
            .get_or_load(LIFETIME, || async { Err(anyhow!("a clone loaded again")) })
            .await
            .unwrap();
        assert_eq!(*value, 7, "a clone shares the slot");
    }

    #[tokio::test]
    async fn a_failed_load_is_not_held_and_the_next_call_loads_again() {
        let kept: Kept<u32> = Kept::default();
        let loads = AtomicU32::new(0);
        let failed = kept
            .get_or_load(LIFETIME, || async {
                loads.fetch_add(1, Ordering::SeqCst);
                Err(anyhow!("database down"))
            })
            .await;
        assert_eq!(failed.unwrap_err().to_string(), "database down");
        let value = kept
            .get_or_load(LIFETIME, || async {
                loads.fetch_add(1, Ordering::SeqCst);
                Ok(7)
            })
            .await
            .unwrap();
        assert_eq!(*value, 7);
        assert_eq!(loads.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_value_is_loaded_again_once_its_lifetime_runs_out() {
        let kept: Kept<u32> = Kept::default();
        let first = kept.get_or_load(LIFETIME, || async { Ok(1) }).await;
        assert_eq!(*first.unwrap(), 1);
        let short = LIFETIME.checked_sub(Duration::from_secs(1)).unwrap();
        tokio::time::advance(short).await;
        let held = kept.get_or_load(LIFETIME, || async { Ok(2) }).await;
        assert_eq!(*held.unwrap(), 1, "a second short of the hour");
        tokio::time::advance(Duration::from_secs(1)).await;
        let failed = kept
            .get_or_load(LIFETIME, || async { Err(anyhow!("database down")) })
            .await;
        assert!(
            failed.is_err(),
            "an expired value is not served for a failed load"
        );
        let again = kept.get_or_load(LIFETIME, || async { Ok(3) }).await;
        assert_eq!(*again.unwrap(), 3);
    }

    // Paused time ends the load's sleep only once the runtime has nothing else to run, so
    // every other caller is already waiting on the slot when it finishes.
    #[tokio::test(start_paused = true)]
    async fn callers_that_arrive_cold_together_make_one_load() {
        let kept: Kept<u32> = Kept::default();
        let loads = Arc::new(AtomicU32::new(0));
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let kept = kept.clone();
                let loads = Arc::clone(&loads);
                tokio::spawn(async move {
                    let value = kept
                        .get_or_load(LIFETIME, || async {
                            loads.fetch_add(1, Ordering::SeqCst);
                            tokio::time::sleep(Duration::from_millis(20)).await;
                            Ok(42)
                        })
                        .await;
                    *value.unwrap()
                })
            })
            .collect();
        for task in tasks {
            assert_eq!(task.await.unwrap(), 42);
        }
        assert_eq!(loads.load(Ordering::SeqCst), 1);
    }
}
