//! The 1.16 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_16_2: Release = Release {
    version: Version::new(1, 16, 2),
    date: NaiveDate::from_ymd_opt(2026, 10, 29),
    entries: &[
        "Activity's Oracle tags chart lists its tags highest share first",
        "Activity's Oracle tags chart shows up to ten tags where your rate beats other players'",
        "Activity's counts roll until the rest of the screen loads, then land with it",
    ],
};

pub(crate) const V1_16_1: Release = Release {
    version: Version::new(1, 16, 1),
    date: NaiveDate::from_ymd_opt(2026, 10, 28),
    entries: &[
        "The color map's key sits under a rule, the way a panel's buttons do",
        "Featured flavor's card name, price and buttons sit under a rule",
        "Activity shows its tags and Totals as ghosts while it loads, keeping the grid's space empty",
        "Activity opens with your own counts: decks created, searches run and cards swiped",
        "Config names the theme's mode Dark or Light, capitalized",
    ],
};

pub(crate) const V1_16_0: Release = Release {
    version: Version::new(1, 16, 0),
    date: NaiveDate::from_ymd_opt(2026, 10, 27),
    entries: &[
        "An Activity screen, opened from Home's counters, maps your swipes and searches over the last year",
        "Activity shows what your swipes came to and your rates by card role and oracle tag",
        "Activity lists your most skipped cards, the ones you skip and never keep",
        "Home's Playstyle button sits at the end of the color map's key",
        "Featured flavor's Image and Buy are buttons beside its card name and price",
        "Home's counts switch between everybody and only you",
        "Chart titles are chips centered over their charts, with their ? beside them",
        "Playstyle with no decks shows Home's line, Build a deck to see your playstyle",
    ],
};
