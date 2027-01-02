//! The 1.39 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_39_3: Release = Release {
    version: Version::new(1, 39, 3),
    date: NaiveDate::from_ymd_opt(2027, 1, 1),
    entries: &[
        "With a Set picked, price, rarity and artist go by the card's printing in that set",
        "With a Set picked, sorting by price puts cards with no price in it last",
        "Card search sorted by price ranks a foil-only card by its foil price",
        "The Oracle text filter reads both faces of a two-faced card",
        "A failed Undo on Add keeps the swipe, so you can undo it again",
    ],
};

pub(crate) const V1_39_2: Release = Release {
    version: Version::new(1, 39, 2),
    date: NaiveDate::from_ymd_opt(2027, 1, 1),
    entries: &[
        "A new font eases in when you pick it in Settings",
        "Icons are filled shapes instead of outlines",
        "An import keeps going if you leave the deck",
        "On the web, a change made while a deck loads again stays on screen",
        "Creatures with a spell printed on them show in every search",
        "Cards already in the deck leave Add's pile",
        "A deck's Profile says when its cards couldn't load and offers Retry",
        "On the web, a deck's Profile updates once a slow save lands",
        "An old setting left over from closing the app no longer replaces a newer one",
        "On Android, a full disk no longer wipes a saved setting",
    ],
};

pub(crate) const V1_39_1: Release = Release {
    version: Version::new(1, 39, 1),
    date: NaiveDate::from_ymd_opt(2027, 1, 1),
    entries: &[
        "Undo on Remove takes back a move that is still saving",
        "In the app, Undo goes off once an import replaces the deck",
        "On the web, a deck that couldn't load again does so once you're back online",
        "A share link you just made no longer disappears from the deck page",
        "An Oracle tag you take off a deck stays off when you add a deck tag",
        "A partner search keeps the keywords picked in Filter",
        "On the web, Cmd or Ctrl click on Home's Activity, Playstyle or Explore opens a new tab",
        "On the web, Change username and Change email say when the new one is the one you have",
        "Cancel change clears an email change that ran out or was already used",
        "An Account drawer you open again while it saves keeps what you typed",
    ],
};

pub(crate) const V1_39_0: Release = Release {
    version: Version::new(1, 39, 0),
    date: NaiveDate::from_ymd_opt(2027, 1, 1),
    entries: &[
        "Card targets, a count to aim for on lands, ramp, card draw, removal and board wipes",
        "A commander deck's swipe pile deals more of what the deck is short on",
        "Kinds of cards you add or skip in a commander deck come up more or less that day",
        "The swipe pile no longer ranks a card by how often other players keep it",
        "60-card decks aim for 24 lands by default, up from 17",
        "Settings shows what Game colors and Foil effect change",
        "On Android, copying a deck's share link or list works, and a copy that fails says so",
        "Etched cards shine in brushed silver, where foils shine in a rainbow",
        "Pauper and Duel Commander decks are offered the commanders those formats allow",
        "Warnings know banned commanders, restricted cards and cards that allow extra copies",
    ],
};
