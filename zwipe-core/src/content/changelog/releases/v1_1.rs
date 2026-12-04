//! The 1.1 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_1_4: Release = Release {
    version: Version::new(1, 1, 4),
    date: NaiveDate::from_ymd_opt(2026, 6, 29),
    entries: &[
        "Set a land target, your own or the format default, with a heads-up if you drop below it",
        "Filter cards by price in USD, EUR or Tix",
        "Set a deck price target with alerts as your total approaches and passes it",
        "Deck Stats, Distributions, Mana and Warnings are tap-to-expand sections",
        "More consistent filter controls; fixed a flicker on startup",
    ],
};

pub(crate) const V1_1_3: Release = Release {
    version: Version::new(1, 1, 3),
    date: NaiveDate::from_ymd_opt(2026, 6, 28),
    entries: &[
        "Card names show while you swipe, including alternate art and non-English printings",
        "Tap a field to set your format, commander or tags, with your deck name checked as you type",
        "More strategy tags with definitions, plus format and power-level pickers",
        "Read the Privacy Policy in-app, from Profile",
        "Sign-in, sign-up and profile forms show errors under each field",
    ],
};

pub(crate) const V1_1_2: Release = Release {
    version: Version::new(1, 1, 2),
    date: NaiveDate::from_ymd_opt(2026, 6, 27),
    entries: &["Filter controls match across the card-swipe screens"],
};

pub(crate) const V1_1_1: Release = Release {
    version: Version::new(1, 1, 1),
    date: NaiveDate::from_ymd_opt(2026, 6, 26),
    entries: &[
        "Every screen has a Help button to report a problem or open our Discord",
        "Quick tips on the Import and Export screens",
        "Bug fixes and reliability improvements",
    ],
};

pub(crate) const V1_1_0: Release = Release {
    version: Version::new(1, 1, 0),
    date: NaiveDate::from_ymd_opt(2026, 6, 24),
    entries: &[
        "Add up to 5 strategy tags, shown on the deck list and deck page",
        "A Zwipe option swipes through legal commanders, partners, backgrounds and signature spells instead of searching",
        "Tap any deck card to expand it, with mana cost, type, rules text and power/toughness or loyalty",
        "Tap a keyword for a plain-language reminder; a Keywords button lists every keyword on the card",
        "Drop shadows on mana symbols, roomier pips, smoother card details and scrollable dialogs",
    ],
};
