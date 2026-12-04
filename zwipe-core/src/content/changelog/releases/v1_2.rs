//! The 1.2 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_2_1: Release = Release {
    version: Version::new(1, 2, 1),
    date: NaiveDate::from_ymd_opt(2026, 7, 1),
    entries: &[
        "Tap the eye button while swiping to read a card's full rules and stats",
        "The app opens straight into its themed layout",
    ],
};

pub(crate) const V1_2_0: Release = Release {
    version: Version::new(1, 2, 0),
    date: NaiveDate::from_ymd_opt(2026, 6, 30),
    entries: &[
        "Draw-odds view: your chance of drawing a land, ramp, removal and more, by any turn",
        "Set a power level and add deck tags",
        "Dozens more strategy tags, each with a plain-language definition",
        "Toggle synergy suggestions on the add-cards screen",
        "Contradictory include/exclude filters are caught; lands drop out of the add screen once you hit your land target",
        "Create and edit deck screens open at the top; leader-eligibility fixes",
    ],
};
