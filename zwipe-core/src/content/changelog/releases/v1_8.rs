//! The 1.8 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_8_1: Release = Release {
    version: Version::new(1, 8, 1),
    date: NaiveDate::from_ymd_opt(2026, 8, 12),
    entries: &[
        "Tap a group header on your deck's card list to collapse it",
        "Search finds cards whose newer foreign printing was hiding the English one",
        "Loading screens for the deck list and deck cards match the real layouts",
        "The commander and MVP cards at the top of the deck deal in from above",
        "Deck list group headers drop their underline",
    ],
};

pub(crate) const V1_8_0: Release = Release {
    version: Version::new(1, 8, 0),
    date: NaiveDate::from_ymd_opt(2026, 8, 12),
    entries: &[
        "The deck list has Group by and Show rows",
        "A one-time tip on the deck list covers the new rows; ? brings it back",
        "The import and export screens keep their controls in place while results scroll underneath",
        "Bolder chip row labels",
    ],
};
