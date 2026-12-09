//! Home's personal data: this week's swipes, last week's to compare, and the
//! oracle ids behind the hand's cards. The week's shape is the wire's own
//! (`HttpHomeWeek`), since nothing but Home reads it.

use std::sync::RwLock;
use std::time::{Duration, Instant};

use chrono::{Datelike, Days, NaiveDate};
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::http::contracts::suggestions::{HttpHomeWeek, HttpWeekDay, HttpWeekTotals};

use crate::domain::card::models::newest_set::NewestSetPick;
use crate::domain::deck::models::deck::commander_suggestions::{
    CommanderSuggestionsError, PlayStyleSummary,
};

/// Most distinct basic land cards there are (five basics, five snow-covered,
/// Wastes). The pet card is the first non-basic among this many plus one of
/// the most played cards, so the repository ranks only that many.
pub const PET_CANDIDATES: i64 = 12;

/// How long the deck service keeps the newest set before reading it again.
/// Sets release at most a few times a month, so ten minutes only spares the
/// database a query per Home load.
pub const NEWEST_SET_TTL: Duration = Duration::from_secs(600);

/// One UTC day's swipes on dealt cards, as the repository reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DaySwipes {
    /// The UTC date.
    pub day: NaiveDate,
    /// Right swipes.
    pub added: u32,
    /// Up swipes.
    pub maybed: u32,
    /// Left swipes.
    pub skipped: u32,
}

/// What the repository reads for Home in one transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeCounts {
    /// The database's UTC date.
    pub through: NaiveDate,
    /// Days with swipes from last week's Monday through this week's Sunday,
    /// in any order.
    pub days: Vec<DaySwipes>,
    /// The non-basic card on the most decks' mainboards, and how many.
    pub pet: Option<(Uuid, u32)>,
    /// The card most recently put on a mainboard, and its deck.
    pub last_added: Option<(Uuid, Uuid)>,
    /// The commander most recently saved to the commander maybeboard.
    pub maybeboard_newest: Option<Uuid>,
}

/// The user's pet card with its deck count.
#[derive(Debug, Clone, PartialEq)]
pub struct PetCard {
    /// The card.
    pub card: Card,
    /// Decks running it.
    pub decks: u32,
}

/// The card most recently added and its deck.
#[derive(Debug, Clone, PartialEq)]
pub struct LastAdded {
    /// The card.
    pub card: Card,
    /// Its deck.
    pub deck_id: Uuid,
}

/// The newest set with its card.
#[derive(Debug, Clone, PartialEq)]
pub struct NewestSet {
    /// The set code.
    pub code: String,
    /// The set's name.
    pub name: String,
    /// The card shown for it.
    pub card: Card,
}

/// The hand's personal cards, each `None` when the user has none.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeHand {
    /// The pet card.
    pub pet: Option<PetCard>,
    /// The last card added.
    pub last_added: Option<LastAdded>,
    /// The newest commander maybeboard save.
    pub maybeboard_newest: Option<Card>,
    /// The newest set.
    pub newest_set: Option<NewestSet>,
}

/// Everything the deck domain gives Home.
#[derive(Debug, Clone, PartialEq)]
pub struct Home {
    /// Deck count and color map.
    pub play_style: PlayStyleSummary,
    /// This week and last.
    pub week: HttpHomeWeek,
    /// The hand.
    pub hand: HomeHand,
}

/// The newest set as last read, and when. Shared by every clone of the deck
/// service, so one read serves every user until [`NEWEST_SET_TTL`] passes.
#[derive(Debug, Default)]
pub struct NewestSetCache(RwLock<Option<(Instant, Option<NewestSetPick>)>>);

impl NewestSetCache {
    /// The pick read less than [`NEWEST_SET_TTL`] before `now`, or `None`
    /// when it has to be read again. A read that found no set is kept too.
    ///
    /// # Errors
    ///
    /// Returns [`CommanderSuggestionsError::Database`] when a writer panicked
    /// while holding the lock.
    pub fn fresh(
        &self,
        now: Instant,
    ) -> Result<Option<Option<NewestSetPick>>, CommanderSuggestionsError> {
        let guard = self.0.read().map_err(|_| poisoned())?;
        Ok(guard
            .as_ref()
            .filter(|(read_at, _)| now.saturating_duration_since(*read_at) < NEWEST_SET_TTL)
            .map(|(_, pick)| pick.clone()))
    }

    /// Keeps `pick` as read at `now`.
    ///
    /// # Errors
    ///
    /// Returns [`CommanderSuggestionsError::Database`] when a writer panicked
    /// while holding the lock.
    pub fn store(
        &self,
        now: Instant,
        pick: Option<NewestSetPick>,
    ) -> Result<(), CommanderSuggestionsError> {
        *self.0.write().map_err(|_| poisoned())? = Some((now, pick));
        Ok(())
    }
}

/// The error a poisoned [`NewestSetCache`] lock reads as.
fn poisoned() -> CommanderSuggestionsError {
    CommanderSuggestionsError::Database(anyhow::anyhow!("the newest set cache lock is poisoned"))
}

/// Monday of `day`'s week.
#[must_use]
pub fn monday_of(day: NaiveDate) -> NaiveDate {
    day.checked_sub_days(Days::new(u64::from(day.weekday().num_days_from_monday())))
        .unwrap_or(day)
}

/// The first day [`week`] reads: last week's Monday.
#[must_use]
pub fn week_start(through: NaiveDate) -> NaiveDate {
    monday_of(through)
        .checked_sub_days(Days::new(7))
        .unwrap_or(through)
}

/// This week, Monday to Sunday, from `days`: a day with no row, and every
/// day after `through`, reads as zeros. Last week sums its Monday through the
/// same weekday as `through`.
#[must_use]
pub fn week(through: NaiveDate, days: &[DaySwipes]) -> HttpHomeWeek {
    let monday = monday_of(through);
    let swipes_on = |day: NaiveDate| days.iter().find(|d| d.day == day);
    let this_week = [0u64, 1, 2, 3, 4, 5, 6].map(|offset| {
        let day = monday.checked_add_days(Days::new(offset)).unwrap_or(monday);
        match swipes_on(day).filter(|_| day <= through) {
            Some(d) => HttpWeekDay {
                day,
                added: d.added,
                maybed: d.maybed,
                skipped: d.skipped,
            },
            None => HttpWeekDay {
                day,
                added: 0,
                maybed: 0,
                skipped: 0,
            },
        }
    });
    let last_monday = week_start(through);
    let last_through = through.checked_sub_days(Days::new(7)).unwrap_or(through);
    let last_week = days
        .iter()
        .filter(|d| d.day >= last_monday && d.day <= last_through)
        .fold(HttpWeekTotals::default(), |sum, d| HttpWeekTotals {
            added: sum.added.saturating_add(d.added),
            maybed: sum.maybed.saturating_add(d.maybed),
            skipped: sum.skipped.saturating_add(d.skipped),
        });
    HttpHomeWeek {
        through,
        monday,
        days: this_week,
        last_week,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("a date")
    }

    fn swipes(day: NaiveDate, added: u32, maybed: u32, skipped: u32) -> DaySwipes {
        DaySwipes {
            day,
            added,
            maybed,
            skipped,
        }
    }

    #[test]
    fn a_week_runs_monday_to_sunday_whatever_day_today_is() {
        // 2026-12-09 is a Wednesday.
        for today in [date(2026, 12, 7), date(2026, 12, 9), date(2026, 12, 13)] {
            let w = week(today, &[]);
            assert_eq!(w.monday, date(2026, 12, 7), "{today}");
            let days: Vec<NaiveDate> = w.days.iter().map(|d| d.day).collect();
            assert_eq!(days.first(), Some(&date(2026, 12, 7)));
            assert_eq!(days.last(), Some(&date(2026, 12, 13)));
            assert!(days.windows(2).all(|p| p[0].succ_opt() == Some(p[1])));
        }
    }

    #[test]
    fn a_day_with_no_row_and_every_day_after_today_read_zero() {
        let today = date(2026, 12, 9);
        let rows = [
            swipes(date(2026, 12, 8), 3, 1, 9),
            // A row dated after today (clock skew) stays out.
            swipes(date(2026, 12, 10), 5, 5, 5),
        ];
        let w = week(today, &rows);
        let counts: Vec<(u32, u32, u32)> = w
            .days
            .iter()
            .map(|d| (d.added, d.maybed, d.skipped))
            .collect();
        assert_eq!(
            counts,
            [
                (0, 0, 0),
                (3, 1, 9),
                (0, 0, 0),
                (0, 0, 0),
                (0, 0, 0),
                (0, 0, 0),
                (0, 0, 0)
            ]
        );
    }

    #[test]
    fn last_week_sums_its_monday_through_the_same_weekday() {
        let today = date(2026, 12, 9); // Wednesday
        let rows = [
            swipes(date(2026, 11, 30), 1, 0, 0),   // last Monday: in
            swipes(date(2026, 12, 2), 2, 1, 4),    // last Wednesday: in
            swipes(date(2026, 12, 3), 50, 50, 50), // last Thursday: out
            swipes(date(2026, 11, 29), 70, 0, 0),  // the Sunday before: out
            swipes(date(2026, 12, 8), 7, 0, 0),    // this week: out
        ];
        assert_eq!(
            week(today, &rows).last_week,
            HttpWeekTotals {
                added: 3,
                maybed: 1,
                skipped: 4
            }
        );
    }

    fn pick(code: &str) -> NewestSetPick {
        NewestSetPick {
            code: code.to_string(),
            name: code.to_uppercase(),
            oracle_id: Uuid::nil(),
        }
    }

    #[test]
    fn the_newest_set_is_kept_until_its_ttl_passes() {
        let cache = NewestSetCache::default();
        let read_at = Instant::now();
        assert_eq!(cache.fresh(read_at).unwrap(), None, "nothing read yet");
        cache.store(read_at, Some(pick("trk"))).unwrap();
        let almost = read_at + NEWEST_SET_TTL.saturating_sub(Duration::from_secs(1));
        assert_eq!(cache.fresh(almost).unwrap(), Some(Some(pick("trk"))));
        assert_eq!(cache.fresh(read_at + NEWEST_SET_TTL).unwrap(), None);
    }

    #[test]
    fn an_empty_catalog_is_kept_too() {
        let cache = NewestSetCache::default();
        let read_at = Instant::now();
        cache.store(read_at, None).unwrap();
        assert_eq!(cache.fresh(read_at).unwrap(), Some(None));
    }

    #[test]
    fn the_read_starts_on_last_week_s_monday() {
        assert_eq!(week_start(date(2026, 12, 9)), date(2026, 11, 30));
        assert_eq!(week_start(date(2026, 12, 7)), date(2026, 11, 30));
        assert_eq!(week_start(date(2026, 12, 13)), date(2026, 11, 30));
    }
}
