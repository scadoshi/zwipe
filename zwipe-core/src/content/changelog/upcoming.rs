//! The versions in progress for the next release.

use crate::content::changelog::Release;
use crate::version::Version;

/// Versions in progress for the next release, rendered at the top of the
/// changelog with an "Upcoming" badge instead of "Latest". The minor
/// version holds the big features; each patch over it groups the smaller
/// changes that belong together.
pub const UPCOMING: &[Release] = &[
    // The Home hand and card fixes.
    Release {
        version: Version::new(1, 38, 0),
        date: None,
        entries: &[
            "This week and the Activity heat map count each day in your own time zone, so an evening swipe lands on the day you made it",
            "Two-faced cards in the Home hand flip or meld in place, and the card opens on the side you left showing",
            "A card opened from the Home hand settles back into its own gap when you close it",
            "An opened card's Flip or Meld sits beside its page button",
            "Card images have the printed card's own rounded corners, with no light specks at the edges",
            "Every dock's Filter button has an x beside it while a filter is on, which clears it at once",
            "Playstyle colors on Home show their symbol and percent wherever they fit",
            "On Vantablack, menus, drawers, dialogs and notices have a faint edge",
            "On narrow screens, the card search on the web and zwipe.net sits in the header's corner when there is no back arrow",
            "Playstyle and Activity have a Retry when they can't load",
            "Leaving a screen while one of its dialogs is open closes the dialog instead of crashing the app",
            "Activity's loading screen has the same shape as the page that replaces it",
        ],
    },
];
