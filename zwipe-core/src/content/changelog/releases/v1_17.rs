//! The 1.17 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_17_0: Release = Release {
    version: Version::new(1, 17, 0),
    date: NaiveDate::from_ymd_opt(2026, 11, 1),
    entries: &[
        "Card roles with no Oracle tags to open show as grey chips",
        "Activity's Card roles, Oracle tags and Most skipped say what fills them while they're empty",
        "Activity's role and tag charts say why they're empty for the pick under Show",
        "Activity's hints say share instead of rate",
        "Links open inside Zwipe instead of switching to the browser",
        "Hints with a guide on zwipe.net link to it",
    ],
};
