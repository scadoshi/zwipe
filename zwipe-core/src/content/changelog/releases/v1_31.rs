//! The 1.31 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_31_2: Release = Release {
    version: Version::new(1, 31, 2),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Coming back to a deck finds it as you left it: grouping, boards, toggles, folds, the open card, drawers and scroll",
        "On a wide window, the swipe screens' chips sit beside the stats column",
    ],
};

pub(crate) const V1_31_1: Release = Release {
    version: Version::new(1, 31, 1),
    date: NaiveDate::from_ymd_opt(2026, 12, 5),
    entries: &[
        "Header titles use all their room before they cut off",
        "Logging in from Send to or Create deck brings you back to where you were",
        "Keyboard keys work on a set's swipe right after a page load, and its phone details drawer has the Image button",
        "A double-faced card with no image keeps its back face, and a card with no image lifts from its details",
        "Undoing a swipe takes back the swipe it undid, so your counts stay right",
        "A lifted card turns more gently at first, and still flips all the way round on a long drag",
    ],
};

pub(crate) const V1_31_0: Release = Release {
    version: Version::new(1, 31, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 5),
    entries: &[
        "A Sets page lists every Magic set for anyone to browse, signed in or not",
        "Each set has a page of its cards to browse or swipe, with Send to and Create deck",
        "A card's details have a button for its set that opens the set's page",
    ],
};
