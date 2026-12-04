//! The 1.26 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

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
