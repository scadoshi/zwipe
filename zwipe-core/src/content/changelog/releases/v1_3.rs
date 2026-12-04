//! The 1.3 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_3_1: Release = Release {
    version: Version::new(1, 3, 1),
    date: NaiveDate::from_ymd_opt(2026, 7, 3),
    entries: &[
        "Anonymous diagnostics, with no account or gameplay data involved",
        "Internal cleanups for faster, more stable swiping",
    ],
};

pub(crate) const V1_3_0: Release = Release {
    version: Version::new(1, 3, 0),
    date: NaiveDate::from_ymd_opt(2026, 7, 2),
    entries: &[
        "Zwipe remembers your skips per deck",
        "Clear a deck's skips from its More menu",
        "Every deck remembers your place on the add screen, undo history included",
        "Swipe down on the empty stack to step back through your last swipes",
        "Cards sent to the maybeboard appear there immediately",
        "Deck card lists sort alphabetically by default",
        "Your app version shows at the bottom of Profile",
        "Privacy policy updated to cover how your activity personalizes suggestions",
        "Card images ease in as they load, with consistent spacing on every screen size",
    ],
};
