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
    date: NaiveDate::from_ymd_opt(2026, 11, 27),
    entries: &[
        "Pick a printing in a card's Printings, and Send to sends that printing",
        "On the web, a card's page on a wide window scrolls as one page, with the whole card always in view",
        "The swipe screens show the card's stats: beside the card on a wide window, folded at the end of its details otherwise",
        "A card's page shows the card alone, with its details behind the eye as on the swipe screens",
        "On a narrow screen, a card's details fit its text and a long card's reach down over the buttons below",
        "A card opened in a deck ends with its stats, folded",
        "Every card list's rows end with the card's stats, folded",
        "On the web, every panel lifts on hover the same way, a panel inside another lifts alone, and no hovered border gets cut off",
        "Two new Oracle tags have descriptions",
        "A new account's Activity numbers settle on zero instead of loading forever",
        "A card's stats show its EDHREC rank",
        "On the web, opening another MVP card while a card's details are open fades between the two",
        "On the web, a card page's stats panels have the same border as its details",
        "Panel borders show on the Material and Matte Black dark themes",
        "A card name's mana cost sits level with the name",
        "Tapping a card in a stack opens it smoothly on phones",
        "Drawers slide all the way in instead of appearing partway",
        "A card search's results no longer flash their title in the header while they load",
        "Send to opens as a small panel out of its button, with your decks as chips, and closes back into it",
        "A card's details show the image and Send to buttons together, ahead of Printings",
        "Sheets and drawers are one color under their header",
        "On the web, Send to's decks stay put when the list has a scrollbar or you hover them",
        "The printing picker is titled Printings",
        "Dialogs, sheets, the card search dropdown, the nav bar and the update notice have stronger borders",
        "Send to closes the moment you tap, from a card's details too",
    ],
};
