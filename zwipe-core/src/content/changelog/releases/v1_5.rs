//! The 1.5 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_5_0: Release = Release {
    version: Version::new(1, 5, 0),
    date: NaiveDate::from_ymd_opt(2026, 7, 10),
    entries: &[
        "Swipe back from the left edge to return to the previous page",
        "Every screen keeps its own filters per deck",
        "An expanded card stays highlighted so you keep your place",
        "Smoother loading screens; a filter no longer carries over between screens",
    ],
};
