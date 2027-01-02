//! The 1.40 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_40_0: Release = Release {
    version: Version::new(1, 40, 0),
    date: NaiveDate::from_ymd_opt(2027, 1, 1),
    entries: &[
        "Workshop, a new button on your deck that suggests changes, each with its reason",
        "Cuts finds the cards your deck can do without",
        "Adds finds cards your deck is missing",
        "Every account with a verified email gets free Workshop runs each day",
    ],
};
