//! The versions in progress for the next release.

use crate::content::changelog::Release;
use crate::version::Version;

/// Versions in progress for the next release, rendered at the top of the
/// changelog with an "Upcoming" badge instead of "Latest". The minor
/// version holds the big features; each patch over it groups the smaller
/// changes that belong together.
pub const UPCOMING: &[Release] = &[
    // Layout polish.
    Release {
        version: Version::new(1, 36, 3),
        date: None,
        entries: &[
            "Featured cards show their whole name on a line of its own, with Flip after the role chip below it",
            "Export lists each board A to Z",
            "Commander swipe and tag examples keep the card clear of the side panels on narrower windows",
            "Commander swipe from the Maybeboard is titled Maybeboard, so its chips stay on one row",
            "Stat tables drop the lines between rows, keeping the one under the header",
            "The wide card page's details panel hides its scroll bar, as the stats column does",
            "Loading screens on the web ghost the real controls, matching the app",
        ],
    },
    // Keys and card handling.
    Release {
        version: Version::new(1, 36, 2),
        date: None,
        entries: &[
            "With a card lifted up close, v turns it over and nothing behind it",
            "Every page's keyboard hints list exactly the keys that work there",
            "Pressing / to open the filter puts the cursor in the name field every time",
            "Hovering, opening or flipping a card that shows in several groups acts on that one only",
            "The browser's Forward button brings the deck page back where you left it",
        ],
    },
    // Undo and swipe fixes.
    Release {
        version: Version::new(1, 36, 1),
        date: None,
        entries: &[
            "Undoing a removed card no longer fails on foil-only printings",
            "Undo after removing a foil-only card works again in older app versions",
            "Undo in Add skips cards you already took back on the deck page, and the deck count stays right after undoing a promoted maybe",
            "Undoing a swipe in Add or Remove takes it back out of your stats",
            "Undoing a swipe just after midnight UTC or into a new week takes it back out of Activity's totals",
            "Remove no longer resumes on a stale card after a filter change",
            "Switching Add to the Maybeboard no longer shows a stray 'Try a filter' toast",
        ],
    },
    // The big features.
    Release {
        version: Version::new(1, 36, 0),
        date: None,
        entries: &[
            "Double-faced cards now turn over in 3D everywhere they flip, and Flip sits under the card instead of on it",
            "Printings has Foil and Etched toggles in its dock, and prices follow the finish you pick",
            "With Foil or Etched on in Printings, every printing sold in that finish shines, and the shine fades in and out",
            "On Sets and Decks the arrow keys and h j k l pick a row and Enter opens it",
            "Select a search result to swipe through the results from that card",
            "Card stacks on the deck page lean toward your cursor as you move over them",
            "The deck page featured cards lean toward the cursor on hover, the same as the stacks",
            "Swipes are always Dynamic, so the Swipe style setting is gone from Config",
            "Warnings says when your commander is also in the main list, and Fix removes the extra copy",
            "Hide Universes Beyond only hides cards from swipe suggestions, so search, sets, decks and card pages show every card",
            "Commander suggestions on Home and Playstyle follow Hide Universes Beyond",
        ],
    },
];
