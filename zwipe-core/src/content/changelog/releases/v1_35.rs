//! The 1.35 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_35_0: Release = Release {
    version: Version::new(1, 35, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Going back or forward between two decks' Add or Remove shows each deck its own cards, and never adds one deck's cards to the other",
        "A card's details panel, the hover preview and the app's draw odds start fresh on the next card or deck",
        "Sets: tap a card to swipe the set from it, with the stats column on wide screens; Back returns to the grid on that card",
        "Search results: tap a card to swipe the results from it, as in Sets; Back returns to the results on that card",
        "A set's card grid has the keys of search results: d details, i lift, p Printings, Shift+P Send to",
        "Remove picks up where you left off, with its undo history",
        "A deck name you already use shows on the name field in Create, Edit and Clone",
        "Remove's From is one chip naming the board; a tap steps to the next board, so the row fits on one line on a phone",
        "Dynamic swipes fly off without a pause",
        "A card kept around a small pile comes back at rest instead of stuck mid-throw",
        "Fast swipes no longer replay a card's exit",
        "A set's swipe ends on a ghost card you can swipe down to go back",
        "The deck page keeps open chips, folds and scroll when you come back to it",
        "Add ends on a ghost card that points to the filter and refresh, with the panes kept in place",
        "Add from the Maybeboard ends on a ghost card saying it's empty",
        "A hard throw that springs back no longer drags the card underneath",
    ],
};
