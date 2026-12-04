//! The 1.10 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_10_7: Release = Release {
    version: Version::new(1, 10, 7),
    date: NaiveDate::from_ymd_opt(2026, 10, 6),
    entries: &[
        "iOS: buttons respond while a list is still scrolling",
        "iOS: swiping back from the screen edge works while a list is still scrolling",
    ],
};

pub(crate) const V1_10_6: Release = Release {
    version: Version::new(1, 10, 6),
    date: NaiveDate::from_ymd_opt(2026, 10, 5),
    entries: &["Changing the theme wipes the new one across the screen"],
};

pub(crate) const V1_10_5: Release = Release {
    version: Version::new(1, 10, 5),
    date: NaiveDate::from_ymd_opt(2026, 10, 3),
    entries: &[
        "The logo resolves in place, without the letters drawing together first",
        "Home shows the mark in a card with the cards swiped, searches run and decks created across everyone",
        "Home says where those counts come from, and says so if they cannot be fetched",
        "Those counts are fetched once a minute at most, however many screens show them",
        "Counts past ten thousand read as 28.0k or 1.2m, so they fit their boxes",
        "Sign in, register and forgot password open on the same card",
        "The Universes Beyond exceptions on Profile ease in one at a time",
    ],
};

pub(crate) const V1_10_4: Release = Release {
    version: Version::new(1, 10, 4),
    date: NaiveDate::from_ymd_opt(2026, 10, 2),
    entries: &[
        "Deck cards: the commander and MVP row waits for every card image, then opens and deals the cards in",
        "Light themes draw the logo in the theme's primary accent",
        "The logo on the home and sign-in screens resolves from static as the screen opens",
    ],
};

pub(crate) const V1_10_3: Release = Release {
    version: Version::new(1, 10, 3),
    date: NaiveDate::from_ymd_opt(2026, 9, 30),
    entries: &[
        "Messages appear at the top left, over the title bar, clear of the buttons",
        "Several messages at once stack; tap to open, tap again to close",
        "Messages stay up longer",
        "Save on the Themes, Exceptions, Deck tags, Oracle tags, Format, Filter and Printing sheets is grayed out until something changes; Back puts things back",
        "Swiping back out of the Oracle tags picker drops your edits, the same as Back",
        "Dark mode and Universes Beyond say what they switched to",
        "Every deck form field and most Profile rows have their own ?",
        "Shorter hints across the app",
        "Commander select no longer offers cards that are only a legendary creature on their back face, or melded cards; a deck that already has one warns",
        "Oathbreaker signature spell select no longer offers Adventure creatures; split cards still qualify",
    ],
};

pub(crate) const V1_10_2: Release = Release {
    version: Version::new(1, 10, 2),
    date: NaiveDate::from_ymd_opt(2026, 9, 22),
    entries: &[
        "Clearing a filter on the add screen works; Apply used to refuse an empty filter",
        "Applying the filter unchanged leaves the card stack where it was",
        "Shaking the phone no longer opens the system Undo prompt",
        "When the filter lists can't load, the app says so and tries again",
        "The command zone strip no longer flashes placeholders or jumps as images load",
        "The welcome message greets you once per launch, not every return to Home",
    ],
};

pub(crate) const V1_10_1: Release = Release {
    version: Version::new(1, 10, 1),
    date: NaiveDate::from_ymd_opt(2026, 9, 6),
    entries: &[
        "Every failure while talking to the server says so, with the same brief message on every screen",
        "A failed card batch while swiping says so instead of the pile running dry",
        "The Decks screen and the commander maybeboard show a note chip when their lists can't load",
        "Links on zwipe.net open in the same tab; Ctrl or middle click still opens a new one",
    ],
};

pub(crate) const V1_10_0: Release = Release {
    version: Version::new(1, 10, 0),
    date: NaiveDate::from_ymd_opt(2026, 9, 1),
    entries: &[
        "A Universes Beyond setting in Profile hides crossover cards from searches and commander picks, with per-franchise exceptions",
        "Set filters check every printing of a card",
        "Searches show a card's in-universe printing when it has one",
        "An empty search says why",
    ],
};
