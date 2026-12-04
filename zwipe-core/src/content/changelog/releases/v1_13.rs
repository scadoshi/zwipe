//! The 1.13 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_13_0: Release = Release {
    version: Version::new(1, 13, 0),
    date: NaiveDate::from_ymd_opt(2026, 10, 22),
    entries: &[
        "Registering sends a verification email and takes you to log in",
        "Changing your email takes effect once you confirm it from the new address",
        "Passwords do not match waits until you finish typing the confirmation",
    ],
};
