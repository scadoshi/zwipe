//! Whether a user's This week last had a swipe, for the client to remember, so the next Home's
//! loading chart stands as tall as the week that lands: a week with no swipe draws no key.

use chrono::NaiveDate;
use uuid::Uuid;

use super::{WeekTotals, monday_of};

/// A [`KeptWeek::line`]'s word for a week with a swipe.
const SWIPED: &str = "swiped";
/// A [`KeptWeek::line`]'s word for a week with none.
const NO_SWIPE: &str = "none";

/// Whether a week had a swipe, and which week it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeptWeek {
    monday: NaiveDate,
    swiped: bool,
}

impl KeptWeek {
    /// What there is to remember of the week `totals` counts.
    #[must_use]
    pub fn of(totals: &WeekTotals) -> Self {
        let [monday, ..] = totals.days;
        Self {
            monday: monday.day,
            swiped: totals.this_week > 0,
        }
    }

    /// Whether the week holding `today` had a swipe when this was kept. A week that has begun since
    /// had none.
    #[must_use]
    pub fn swiped_by(self, today: NaiveDate) -> bool {
        self.swiped && self.monday == monday_of(today)
    }

    /// This and the user it is for, as one line for a client's store.
    #[must_use]
    pub fn line(self, user: Uuid) -> String {
        let word = if self.swiped { SWIPED } else { NO_SWIPE };
        format!("{user}|{}|{word}", self.monday)
    }

    /// What a [`line`](Self::line) holds for `user`, or `None` when it is another user's or is not
    /// one.
    #[must_use]
    pub fn from_line(line: &str, user: Uuid) -> Option<Self> {
        let (owner, kept) = line.split_once('|')?;
        if owner != user.to_string() {
            return None;
        }
        let (monday, word) = kept.split_once('|')?;
        let swiped = match word {
            SWIPED => true,
            NO_SWIPE => false,
            _ => return None,
        };
        Some(Self {
            monday: monday.parse().ok()?,
            swiped,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    #[test]
    fn a_week_with_a_swipe_counts_until_the_next_one_begins() {
        let swiped = KeptWeek {
            monday: day("2026-12-21"),
            swiped: true,
        };
        assert!(swiped.swiped_by(day("2026-12-21")));
        assert!(swiped.swiped_by(day("2026-12-27")));
        assert!(!swiped.swiped_by(day("2026-12-28")), "a new week");
        let none = KeptWeek {
            swiped: false,
            ..swiped
        };
        assert!(!none.swiped_by(day("2026-12-27")));
    }

    #[test]
    fn a_week_reads_back_for_its_user_only() {
        let user = Uuid::from_u128(7);
        for swiped in [true, false] {
            let kept = KeptWeek {
                monday: day("2026-12-21"),
                swiped,
            };
            let line = kept.line(user);
            assert_eq!(KeptWeek::from_line(&line, user), Some(kept));
            assert_eq!(KeptWeek::from_line(&line, Uuid::from_u128(8)), None);
        }
        for rest in ["", "swiped", "2026-12-21", "2026-12-21|", "x|none"] {
            assert_eq!(
                KeptWeek::from_line(&format!("{user}|{rest}"), user),
                None,
                "{rest}"
            );
        }
    }
}
