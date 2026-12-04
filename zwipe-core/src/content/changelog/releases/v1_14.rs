//! The 1.14 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_14_0: Release = Release {
    version: Version::new(1, 14, 0),
    date: NaiveDate::from_ymd_opt(2026, 10, 23),
    entries: &[
        "Profile's Pending row shows when the confirmation link expires",
        "The changelog narrows by year, month and version",
        "Field labels with a ? sit centered with it, with more room above the field",
        "Delete account's password field sits a line below the warning",
    ],
};
