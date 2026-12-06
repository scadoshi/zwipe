//! The 1.27 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_27_2: Release = Release {
    version: Version::new(1, 27, 2),
    date: NaiveDate::from_ymd_opt(2026, 12, 5),
    entries: &[
        "In the card filter, Apply works right after typing a number, without leaving the box first",
        "On a wide window, the card stats beside a swipe card scroll instead of cutting off their last rows",
        "A swipe shows Last and what you did on the same line as From, at the same size",
    ],
};

pub(crate) const V1_27_1: Release = Release {
    version: Version::new(1, 27, 1),
    date: NaiveDate::from_ymd_opt(2026, 12, 4),
    entries: &[
        "Card search results are titled Search results, with what you searched over the results",
        "The privacy policy covers occasional product and feedback emails, each with a link that stops them",
    ],
};

pub(crate) const V1_27_0: Release = Release {
    version: Version::new(1, 27, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 2),
    entries: &[
        "Pick a printing in a card's Printings, and Send to sends that printing",
        "The swipe screens show the card's stats: beside the card on a wide window, folded at the end of its details otherwise",
        "A card's page shows the card alone, with its details behind the eye as on the swipe screens",
        "A card opened in a deck ends with its stats, folded",
        "Every card list's rows end with the card's stats, folded",
        "A card's stats show its EDHREC rank",
        "On the web, a card page's stats panels have the same border as its details",
        "Send to opens as a small panel out of its button, with your decks as chips, and closes back into it",
        "On the web, Send to's decks stay put when the list has a scrollbar or you hover them",
        "Send to closes the moment you tap, from a card's details too",
    ],
};
