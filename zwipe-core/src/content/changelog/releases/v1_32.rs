//! The 1.32 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_32_0: Release = Release {
    version: Version::new(1, 32, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Cards lean toward your mouse when you hover them, and drag as before when you press",
        "A lifted card takes a longer drag to turn all the way over",
        "Action docks drop the lines between their icons, and the deck page's Cards button sits in its own chip",
        "Cards in the deck dock is a plain word again, with tighter sides",
        "Sets moves into the menu beside Commanders and Guides; headers keep just Back and Search",
        "Set pages take the keyboard: arrows and hjkl move through the cards, f opens the filter",
        "Distributions show card types as rows, with every label spelled out",
        "Deck rows on phones let their chips wrap under the commander's art",
        "On wide screens the deck page splits its dock in two: card actions and deck actions",
        "The deck page's Tags panel sits as snug as the panels around it",
        "On web the footer reaches the window's edge under the scroll bar",
    ],
};
