//! The versions in progress for the next release.

use crate::content::changelog::Release;
use crate::version::Version;

/// Versions in progress for the next release, rendered at the top of the
/// changelog with an "Upcoming" badge instead of "Latest".
pub const UPCOMING: &[Release] = &[Release {
    version: Version::new(1, 27, 1),
    date: None,
    entries: &[
        "Card search results are titled Search results, with what you searched over the results",
        "The privacy policy covers occasional product and feedback emails, each with a link that stops them",
        "A card's image button lifts the card to the middle of the screen, where dragging tilts it and a double-faced card turns over",
        "Double tap a swipe card to lift it up close and tilt it",
        "A swipe card's details have an Image button that lifts the card, and I does the same on the web",
        "A lifted foil or etched printing shows its foil, and so does a surge, galaxy or other foil treatment",
        "A Foil effect setting shows every lifted card as a nonfoil when turned off",
        "In the card filter, Apply works right after typing a number, without leaving the box first",
        "Adding cards shows the deck's count against its format's size, with a warning when the deck is full",
        "On a wide window, the card stats beside a swipe card scroll instead of cutting off their last rows",
        "Adding cards puts From and the source above the card instead of beside the buttons",
        "A swipe shows Last and what you did on the same line as From, at the same size",
    ],
}];
