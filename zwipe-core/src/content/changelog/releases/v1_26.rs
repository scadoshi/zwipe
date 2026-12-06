//! The 1.26 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_26_5: Release = Release {
    version: Version::new(1, 26, 5),
    date: NaiveDate::from_ymd_opt(2026, 12, 1),
    entries: &[
        "A card's details show the image and Send to buttons together, ahead of Printings",
        "Sheets and drawers are one color under their header",
        "The printing picker is titled Printings",
        "Dialogs, sheets, the card search dropdown, the nav bar and the update notice have stronger borders",
    ],
};

pub(crate) const V1_26_4: Release = Release {
    version: Version::new(1, 26, 4),
    date: NaiveDate::from_ymd_opt(2026, 11, 30),
    entries: &[
        "On the web, opening another MVP card while a card's details are open fades between the two",
        "Panel borders show on the Material and Matte Black dark themes",
        "A card name's mana cost sits level with the name",
        "Tapping a card in a stack opens it smoothly on phones",
        "Drawers slide all the way in instead of appearing partway",
        "A card search's results no longer flash their title in the header while they load",
    ],
};

pub(crate) const V1_26_3: Release = Release {
    version: Version::new(1, 26, 3),
    date: NaiveDate::from_ymd_opt(2026, 11, 27),
    entries: &[
        "On the web, a card's page on a wide window scrolls as one page, with the whole card always in view",
        "On a narrow screen, a card's details fit its text and a long card's reach down over the buttons below",
        "On the web, every panel lifts on hover the same way, a panel inside another lifts alone, and no hovered border gets cut off",
        "Two new Oracle tags have descriptions",
        "A new account's Activity numbers settle on zero instead of loading forever",
    ],
};

pub(crate) const V1_26_2: Release = Release {
    version: Version::new(1, 26, 2),
    date: NaiveDate::from_ymd_opt(2026, 11, 23),
    entries: &[
        "Swipe toasts say one short word, so a stack of them stays one width",
        "Tag and keyword descriptions sit in soft bubbles instead of block quotes with a colored bar, on any panel, sheet or drawer",
    ],
};

pub(crate) const V1_26_1: Release = Release {
    version: Version::new(1, 26, 1),
    date: NaiveDate::from_ymd_opt(2026, 11, 23),
    entries: &[
        "Toasts of different lengths no longer stretch or squeeze each other, and a stack eases to its new width",
        "On the web, Apply in the Suggested swipe keeps the filter you picked",
        "On the web, the top bar no longer leaves an empty space before the card search on wide windows",
        "Ten new Oracle tags have descriptions",
    ],
};

pub(crate) const V1_26_0: Release = Release {
    version: Version::new(1, 26, 0),
    date: NaiveDate::from_ymd_opt(2026, 11, 21),
    entries: &[
        "On Android, the app no longer signs you out now and then after a restart",
        "On Android, Send to, Oracle tag examples and the update screen show their header below the status bar",
        "On Android, opening a card role in a deck's card list no longer leaves doubled pieces of the row behind",
        "In the app, Commanders, a new screen with your commander maybeboard and suggested commanders",
        "In the app, the Themes sheet no longer has a search",
        "An expanded card row puts all its buttons on one line that wraps",
        "In the Suggested swipe, Why this commander? opens inside the card's details instead of the footer",
        "The Activity heatmap no longer draws a scroll bar over its cells",
        "Playstyle's Summary puts each label above its pips and count, so nothing splits on a phone",
        "Panels have squarer corners, and every chip and button shares one smaller corner whether or not you can tap it",
        "On a narrow phone, Home's Decks header no longer cuts off its title",
        "Dividers inside a panel no longer poke past its edge",
        "On the web at phone width, a deck's Cards screen ends with the site footer",
        "On the web, every button in the top bar stands the same height",
        "On the web, Playstyle's Colors runs as tall as Summary beside it",
        "On zwipe.net, the card search button stands as tall as the search box",
    ],
};
