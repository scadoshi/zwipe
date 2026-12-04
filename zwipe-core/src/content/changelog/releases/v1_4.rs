//! The 1.4 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_4_0: Release = Release {
    version: Version::new(1, 4, 0),
    date: NaiveDate::from_ymd_opt(2026, 7, 8),
    entries: &[
        "The commander picker leads with the community's most-built commanders, in a fresh order each day",
        "Partners that name each other pair automatically",
        "Star up to three MVP cards per deck",
        "Share a deck with a public link from its More menu",
    ],
};
