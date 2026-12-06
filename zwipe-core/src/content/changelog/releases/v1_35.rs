//! The 1.35 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_35_0: Release = Release {
    version: Version::new(1, 35, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Going back or forward between two decks' Add or Remove shows each deck its own cards, and never adds one deck's cards to the other",
        "A card's details panel, the hover preview and the app's draw odds start fresh on the next card or deck",
    ],
};
