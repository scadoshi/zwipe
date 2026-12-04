//! The 1.24 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_24_0: Release = Release {
    version: Version::new(1, 24, 0),
    date: NaiveDate::from_ymd_opt(2026, 11, 19),
    entries: &[
        "Card pages, one for every card with its image, details, prices, tags, stats and printings, open without logging in",
        "Card search opens a card or a page of matches from the nav, the header on a phone and zwipe.net",
        "Send to is a paper-plane button and a side drawer on a phone, opens with Shift+P on the web, says right away when the deck has the card, and Undo takes the card back out",
        "Enter or Go in the theme, Format, Deck tags, Oracle tags and Send to searches picks the top match, highlighted as you type",
        "After a dropped connection, a change lands once with no error, and Create deck and Clone open one new deck",
        "On the web, Share and Clone wait for the deck to load, and Share stays open with no false error until its link is ready",
        "Toasts stamp as they land and sit in front of an open sheet without resizing it",
        "Card rows keep - and + by the count and put the move buttons, now Mainboard, Maybeboard and Sideboard, on their own rows",
        "Undo right after a + or - on a card takes it back, even before it saves",
        "An unset land target shows your format's usual count, and + and - step from it",
        "A card keeps the same art from one refresh to the next",
        "Deck lists and commander suggestions load faster",
        "On the web, the top nav folds into the menu on narrower windows instead of wrapping onto two rows",
        "Chips you can't tap have smaller corners than buttons, and the Star button pops when you star a card",
    ],
};
