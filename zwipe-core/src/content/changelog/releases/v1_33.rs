//! The 1.33 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_33_1: Release = Release {
    version: Version::new(1, 33, 1),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &["Long mouse drags and fast flicks swipe cards on wide screens"],
};

pub(crate) const V1_33_0: Release = Release {
    version: Version::new(1, 33, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Sets: search by set name or code, pick any years as chips from a Year popout, and the page opens on the newest year",
    ],
};
