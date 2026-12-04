//! The 1.7 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_7_6: Release = Release {
    version: Version::new(1, 7, 6),
    date: NaiveDate::from_ymd_opt(2026, 8, 10),
    entries: &[
        "Featured flavor is the same card for everyone, picked fresh every hour, on the app and zwipe.net",
        "Undo reaches every way you change your deck",
        "Importing a decklist starts the deck's undo history fresh",
        "Every search bar has a clear button",
        "Quick add finds cards you skipped while swiping",
        "Android: reopening the app after the system closed it in the background starts clean instead of crashing",
        "Rate limit messages say how long to wait",
        "Card roles read only real rules text",
        "Tighter zwipe.net home page",
    ],
};

pub(crate) const V1_7_5: Release = Release {
    version: Version::new(1, 7, 5),
    date: NaiveDate::from_ymd_opt(2026, 8, 4),
    entries: &[
        "Undo on your deck's card list, one change at a time",
        "Quick add by card name at the top of your deck's card list",
        "Your deck's name, format, power level and tags show at the top of the card list",
        "Search suggestions float over the screen instead of pushing it around",
        "The command zone and starred MVPs show as card images across the top of your deck's card list",
        "Every card row shows its artwork; the Art chip turns it off",
        "The Maybe and Side board buttons gray out when those boards are empty",
        "Swiped cards fly out from where you let go",
        "Swipes need a fuller drag or a real flick to commit",
        "A card released before the swipe point settles back with a bounce",
        "On the site, the hover card preview hops to the far side of the screen",
        "Rapid quantity taps batch into one update that is safe to retry",
    ],
};

pub(crate) const V1_7_4: Release = Release {
    version: Version::new(1, 7, 4),
    date: NaiveDate::from_ymd_opt(2026, 7, 30),
    entries: &[
        "Fixed a crash when saving a card image to your photos from a long press",
        "Anonymous error and crash reports, with no account or personal data attached",
    ],
};

pub(crate) const V1_7_3: Release = Release {
    version: Version::new(1, 7, 3),
    date: NaiveDate::from_ymd_opt(2026, 7, 24),
    entries: &[
        "Filter edits wait for Apply; Reset, Cancel and tapping outside each say what they did",
        "Average power and toughness in the Distributions section",
        "Oracle tag search puts exact matches first and searches descriptions",
        "Shared deck pages keep card groups in order on phones",
        "Tap an oracle tag in a card's details to read its definition while you swipe",
    ],
};

pub(crate) const V1_7_2: Release = Release {
    version: Version::new(1, 7, 2),
    date: NaiveDate::from_ymd_opt(2026, 7, 20),
    entries: &[
        "Long oracle and deck tags no longer overlap their labels in the deck's Tags section",
        "The Category grouping is now Card role, matching the rest of the app",
        "The card filter applies to the Maybeboard and Sideboard too",
        "Lands sit in their own section at the bottom of the deck list in every grouping",
        "Shared deck pages can show the tokens your cards make",
        "Keyword reminders for the Avatar bending abilities describe what each does",
        "Tap outside any dialog to dismiss it",
        "Clearer in-app guides with color-coded button names; the oracle-tag example cards have their own guide",
    ],
};

pub(crate) const V1_7_1: Release = Release {
    version: Version::new(1, 7, 1),
    date: NaiveDate::from_ymd_opt(2026, 7, 17),
    entries: &[
        "Cards without a printed image show as a text card",
        "Example cards for any oracle tag, from the dictionary",
        "Use a tag straight from the dictionary in your deck's strategy or your card filter",
        "Every oracle tag has a plain-language description",
        "Tap an oracle tag on one of your cards to read it there",
        "Card details restyled to match the rest of the app and open scrolled to the top",
        "The back gesture closes an open dictionary, picker or filter one layer at a time",
        "Hidden scrollbars and soft fade edges on lists and dialogs",
    ],
};

pub(crate) const V1_7_0: Release = Release {
    version: Version::new(1, 7, 0),
    date: NaiveDate::from_ymd_opt(2026, 7, 14),
    entries: &[
        "Oracle-tag dictionary, opened from the oracle-tag picker",
        "Better tags under each card role and over a thousand plain-language descriptions",
        "Filters and pickers open instantly",
        "Flip double-faced cards from the card details",
        "The Export screen shows a loading placeholder instead of a spinner",
        "The changelog updates on its own",
    ],
};
