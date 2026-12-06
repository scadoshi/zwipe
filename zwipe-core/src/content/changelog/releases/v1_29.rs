//! The 1.29 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_29_0: Release = Release {
    version: Version::new(1, 29, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 5),
    entries: &[
        "Adding cards shows the deck's count against its format's size, with a warning when the deck is full",
        "Adding cards puts From and the source above the card instead of beside the buttons",
        "Commanders saved from the Suggested swipe show on the Maybeboard as soon as you go back",
    ],
};
