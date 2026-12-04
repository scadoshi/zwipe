//! The 1.25 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_25_0: Release = Release {
    version: Version::new(1, 25, 0),
    date: NaiveDate::from_ymd_opt(2026, 11, 20),
    entries: &[
        "On the web, Commanders, a new screen with your commander maybeboard and suggested commanders",
        "New guides for card search, suggested commanders, a deck's card list and keyboard shortcuts",
        "Card search results load more as you scroll, and going back from a card keeps your place",
        "On the web, card search results work from the keyboard, have a hint and show the nav when you're logged out",
        "Card searches and opened tag examples count toward Searches run on Home and Activity while you're logged in",
        "Card searches on zwipe.net count toward Searches run on Home",
        "On a card's page, tapping a tag under a card role opens its description and example cards",
        "Playstyle's Oracle tags show Decks, Cards and Impact as colored bars",
        "A Brawl deck's commander picker only offers commanders legal in Brawl",
        "Commander swipes deal cards in the order the filter's sort sets",
        "A commander search or deal that fails shows Retry instead of loading forever",
        "Sorting by Rarity goes from common to mythic instead of alphabetically",
        "Toasts land with a bigger stamp, and only the ones you still need follow you to the next screen",
        "Hints fit on a phone screen without scrolling, and a long one keeps its title and buttons in place",
        "On the web and zwipe.net, the Themes search's clear button is red",
        "zwipe.net's search icon matches the other header icons",
    ],
};
