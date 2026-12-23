//! The versions in progress for the next release.

use crate::content::changelog::Release;
use crate::version::Version;

/// Versions in progress for the next release, rendered at the top of the
/// changelog with an "Upcoming" badge instead of "Latest". The minor
/// version holds the big features; each patch over it groups the smaller
/// changes that belong together.
pub const UPCOMING: &[Release] = &[
    // Themes, the menu, dialogs, hints and pressed buttons.
    Release {
        version: Version::new(1, 38, 1),
        date: None,
        entries: &[
            "A picked theme fades over the whole page instead of sweeping across it",
            "On the web and zwipe.net, the header's links show as soon as the header does",
            "The menu scrolls on a phone held sideways",
            "Themes opened from the menu draws over it and closes first",
            "Hints opened in a drawer sit beside their ? and stay on the screen",
            "Escape closes a dialog or a hint and leaves the drawer under it open",
            "A double tap that closes a dialog, a hint or the menu never presses what was behind it",
            "Back, Log out, Flip and a card's buttons answer a press as every other button does",
        ],
    },
    // The Home hand and card fixes.
    Release {
        version: Version::new(1, 38, 0),
        date: None,
        entries: &[
            "This week and the Activity heat map count each day in your own time zone, so an evening swipe lands on the day you made it",
            "Two-faced cards in the Home hand flip or meld in place, and the card opens on the side you left showing",
            "A card opened from the Home hand settles back into its own gap when you close it, and clicking another card right away opens that one",
            "An opened card's Flip or Meld sits beside its page button",
            "Card images have the printed card's own rounded corners, with no light specks at the edges",
            "Every dock's Filter button has an x beside it while a filter is on, which clears it at once",
            "Playstyle colors on Home show their symbol and percent wherever they fit",
            "Every button has the same gray and is easier to read in Send to and the dots menu, close buttons stay still under the pointer, and light and dark sit apart in Themes",
            "Pressing another ? while a hint is open swaps the hint in one press",
            "Help and feedback opens over the menu, which stays open behind it, as Log out does",
            "On Vantablack, menus, drawers, dialogs and notices have a faint edge",
            "On narrow screens, the card search on the web and zwipe.net sits in the header's corner when there is no back arrow",
            "The web's open card search keeps clear of the nav links when the window is resized",
            "Playstyle and Activity have a Retry when they can't load, with no notice repeating it on the web",
            "Leaving a screen while one of its dialogs is open closes the dialog instead of crashing the app",
            "Activity's loading screen has the same shape as the page that replaces it",
        ],
    },
];
