//! The 1.32 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_32_9: Release = Release {
    version: Version::new(1, 32, 9),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "On wide screens the deck page splits its dock in two: card actions and deck actions",
    ],
};

pub(crate) const V1_32_8: Release = Release {
    version: Version::new(1, 32, 8),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &["Deck rows on phones let their chips wrap under the commander's art"],
};

pub(crate) const V1_32_7: Release = Release {
    version: Version::new(1, 32, 7),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &["The deck page's Tags panel sits as snug as the panels around it"],
};

pub(crate) const V1_32_6: Release = Release {
    version: Version::new(1, 32, 6),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &["Distributions show card types as rows, with every label spelled out"],
};

pub(crate) const V1_32_5: Release = Release {
    version: Version::new(1, 32, 5),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Sets moves into the menu beside Commanders and Guides; headers keep just Back and Search",
    ],
};

pub(crate) const V1_32_4: Release = Release {
    version: Version::new(1, 32, 4),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Set pages take the keyboard: arrows and hjkl move through the cards, f opens the filter",
        "On web the footer reaches the window's edge under the scroll bar",
    ],
};

pub(crate) const V1_32_3: Release = Release {
    version: Version::new(1, 32, 3),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &["Cards in the deck dock is a plain word again, with tighter sides"],
};

pub(crate) const V1_32_2: Release = Release {
    version: Version::new(1, 32, 2),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &["A lifted card takes a longer drag to turn all the way over"],
};

pub(crate) const V1_32_1: Release = Release {
    version: Version::new(1, 32, 1),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Action docks drop the lines between their icons, and the deck page's Cards button sits in its own chip",
    ],
};

pub(crate) const V1_32_0: Release = Release {
    version: Version::new(1, 32, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Cards lean toward your mouse when you hover them, and drag as before when you press",
    ],
};
