//! Activity grouped into the days of the viewer's own time zone.

use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, Days, NaiveDate, Utc};
use chrono_tz::Tz;

/// What one day, or one 15 minute bucket, of activity holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DayCounts {
    /// Swipes in every direction.
    pub swipes: i64,
    /// Card searches.
    pub searches: i64,
    /// Cards added from a swipe.
    pub added: i64,
    /// Cards skipped.
    pub skipped: i64,
    /// Cards saved to maybe.
    pub maybed: i64,
    /// Cards removed.
    pub removed: i64,
}

impl DayCounts {
    /// Adds `other` in, stopping at the largest count.
    fn add(&mut self, other: Self) {
        self.swipes = self.swipes.saturating_add(other.swipes);
        self.searches = self.searches.saturating_add(other.searches);
        self.added = self.added.saturating_add(other.added);
        self.skipped = self.skipped.saturating_add(other.skipped);
        self.maybed = self.maybed.saturating_add(other.maybed);
        self.removed = self.removed.saturating_add(other.removed);
    }
}

/// The date `instant` falls on in `zone`.
#[must_use]
pub fn local_day(instant: DateTime<Utc>, zone: Tz) -> NaiveDate {
    instant.with_timezone(&zone).date_naive()
}

/// The Monday a week before the Monday of `day`'s week, where Home's two weeks begin.
#[must_use]
pub fn last_monday(day: NaiveDate) -> NaiveDate {
    let back = u64::from(day.weekday().num_days_from_monday()).saturating_add(7);
    day.checked_sub_days(Days::new(back)).unwrap_or(day)
}

/// The days of `dated`, each already a date, with every bucket of `buckets` added to the date it
/// starts on in `zone`.
#[must_use]
pub fn group(
    dated: impl IntoIterator<Item = (NaiveDate, DayCounts)>,
    buckets: impl IntoIterator<Item = (DateTime<Utc>, DayCounts)>,
    zone: Tz,
) -> BTreeMap<NaiveDate, DayCounts> {
    let mut days: BTreeMap<NaiveDate, DayCounts> = BTreeMap::new();
    let local = buckets
        .into_iter()
        .map(|(start, counts)| (local_day(start, zone), counts));
    for (day, counts) in dated.into_iter().chain(local) {
        days.entry(day).or_default().add(counts);
    }
    days
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn date(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn zone(name: &str) -> Tz {
        name.parse().unwrap()
    }

    fn swipes(swipes: i64) -> DayCounts {
        DayCounts {
            swipes,
            ..DayCounts::default()
        }
    }

    /// The dates each instant falls on in `name`.
    fn days_of<const N: usize>(name: &str, instants: [&str; N]) -> [NaiveDate; N] {
        instants.map(|instant| local_day(at(instant), zone(name)))
    }

    #[test]
    fn a_pacific_evening_stays_on_its_own_day() {
        // Tuesday 4:37 PM Pacific, Wednesday in UTC.
        assert_eq!(
            days_of("America/Los_Angeles", ["2026-12-23T00:30:00Z"]),
            [date("2026-12-22")]
        );
    }

    #[test]
    fn sunday_night_belongs_to_the_week_ending() {
        let day = local_day(at("2026-12-21T07:45:00Z"), zone("America/Los_Angeles"));
        assert_eq!(day, date("2026-12-20"), "a Sunday");
        assert_eq!(last_monday(day), date("2026-12-07"));
        assert_eq!(last_monday(date("2026-12-21")), date("2026-12-14"));
    }

    #[test]
    fn both_daylight_saving_days_end_at_their_own_midnight() {
        // Clocks go forward on 2027-03-14: the day runs from 08:00 to 07:00 UTC.
        assert_eq!(
            days_of(
                "America/Los_Angeles",
                [
                    "2027-03-14T07:45:00Z",
                    "2027-03-14T08:00:00Z",
                    "2027-03-15T06:45:00Z",
                    "2027-03-15T07:00:00Z",
                ]
            ),
            ["2027-03-13", "2027-03-14", "2027-03-14", "2027-03-15"].map(date)
        );
        // Clocks go back on 2027-11-07: the day runs from 07:00 to 08:00 UTC.
        assert_eq!(
            days_of(
                "America/Los_Angeles",
                [
                    "2027-11-07T06:45:00Z",
                    "2027-11-07T07:00:00Z",
                    "2027-11-08T07:45:00Z",
                    "2027-11-08T08:00:00Z",
                ]
            ),
            ["2027-11-06", "2027-11-07", "2027-11-07", "2027-11-08"].map(date)
        );
    }

    #[test]
    fn offsets_off_the_hour_split_on_their_quarter() {
        let edges = ["2026-12-22T18:15:00Z", "2026-12-22T18:30:00Z"];
        assert_eq!(
            days_of("Asia/Kolkata", edges),
            ["2026-12-22", "2026-12-23"].map(date)
        );
        // Kathmandu is 5:45 ahead.
        assert_eq!(
            days_of("Asia/Kathmandu", edges),
            ["2026-12-23", "2026-12-23"].map(date)
        );
        assert_eq!(
            days_of("Asia/Kathmandu", ["2026-12-22T18:00:00Z"]),
            [date("2026-12-22")]
        );
    }

    #[test]
    fn a_zone_ahead_of_utc_counts_on_the_next_day() {
        assert_eq!(
            days_of("Pacific/Auckland", ["2026-12-22T11:00:00Z"]),
            [date("2026-12-23")]
        );
    }

    #[test]
    fn buckets_add_to_the_dated_rows_of_the_same_day() {
        let days = group(
            [(date("2026-12-22"), swipes(2))],
            [
                (at("2026-12-22T20:00:00Z"), swipes(3)),
                (at("2026-12-23T00:30:00Z"), swipes(4)),
                (at("2026-12-23T09:00:00Z"), swipes(5)),
            ],
            zone("America/Los_Angeles"),
        );
        assert_eq!(
            days.into_iter().collect::<Vec<_>>(),
            [
                (date("2026-12-22"), swipes(9)),
                (date("2026-12-23"), swipes(5))
            ]
        );
    }
}
