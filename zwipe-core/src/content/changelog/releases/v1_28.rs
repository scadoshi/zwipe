//! The 1.28 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_28_0: Release = Release {
    version: Version::new(1, 28, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 5),
    entries: &[
        "A card's Image button lifts it to the middle of the screen, where dragging tilts it and a double-faced card turns over",
        "Double tap a swipe card, or press I on the web, to lift it up close",
        "A swipe card's details have an Image button too",
        "Flick a lifted card to toss it away, tumbling over to show its back",
        "A lifted card dims the whole screen, header included, and the page behind no longer scrolls",
        "A lifted foil or etched printing shows its foil, and so does a surge, galaxy or other foil treatment",
        "A Foil effect setting shows every lifted card as a nonfoil when turned off",
        "Adding cards shows the deck's count against its format's size, with a warning when the deck is full",
        "Adding cards puts From and the source above the card instead of beside the buttons",
        "Commanders saved from the Suggested swipe show on the Maybeboard as soon as you go back",
        "Drag a lifted card to turn it all the way round, and flick it any way, even up, to toss it on from where you let go",
        "Foil, etched and foil-treatment cards shine wherever their image shows",
        "Each deck card keeps its finish, picked in Printings, and its sheen and prices follow it",
        "Printings shows foil prices and has an Image button to see a printing up close",
        "Send to, import and export keep a card's finish",
        "A Sets page lists every Magic set for anyone to browse, signed in or not",
        "Each set has a page of its cards to browse or swipe, with Send to and Create deck",
        "A card's details have a button for its set that opens the set's page",
        "Header titles use all their room before they cut off",
        "Logging in from Send to or Create deck brings you back to where you were",
        "Keyboard keys work on a set's swipe right after a page load, and its phone details drawer has the Image button",
        "A double-faced card with no image keeps its back face, and a card with no image lifts from its details",
        "Undoing a swipe takes back the swipe it undid, so your counts stay right",
        "A lifted card turns more gently at first, and still flips all the way round on a long drag",
    ],
};
