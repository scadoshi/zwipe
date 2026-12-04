//! The 1.9 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_9_3: Release = Release {
    version: Version::new(1, 9, 3),
    date: NaiveDate::from_ymd_opt(2026, 8, 20),
    entries: &[
        "Cards sharing a role with your deck's MVPs come up sooner while you swipe",
        "Sign-in no longer rejects a password for failing the current password rules",
        "Changing your email prompts you to verify the new address",
        "Importing a starred card onto another board no longer keeps its MVP star",
        "Choosing a printing while swiping no longer reports it as saved",
        "Corrected in-app help and messages across the deck, card, filter and import screens",
        "Corrected the guides on zwipe.net; every oracle tag has a Zwipe-written description",
    ],
};

pub(crate) const V1_9_2: Release = Release {
    version: Version::new(1, 9, 2),
    date: NaiveDate::from_ymd_opt(2026, 8, 18),
    entries: &[
        "Decks show their command zone's art on the Decks screen",
        "The Decks screen is one connected list; Group by splits it into foldable sections",
        "Grouping a deck's cards by color gives each color combination its own group",
        "Color group headers show mana pips instead of color names",
        "Back closes what's open instead of leaving the screen",
        "Android: fixed a crash when opening Zwipe from a notification, another app or the Play Store while it was already running",
        "Android: switching between light and dark mode no longer closes the app",
        "The guides page on zwipe.net has a search bar",
        "The commander and MVP cards on a shared deck page deal in from above",
        "Deck list color group headers show the same size pips as the decks under them",
    ],
};

pub(crate) const V1_9_1: Release = Release {
    version: Version::new(1, 9, 1),
    date: NaiveDate::from_ymd_opt(2026, 8, 14),
    entries: &[
        "Keyword reminders for the newest sets explain the mechanic instead of pointing at the card",
        "Keyword definitions update on their own, no app update needed",
        "Tapping a card role tag on a commander maybeboard entry shows its description and Examples",
        "Evened out the spacing on the deck list console and the deck profile",
    ],
};

pub(crate) const V1_9_0: Release = Release {
    version: Version::new(1, 9, 0),
    date: NaiveDate::from_ymd_opt(2026, 8, 13),
    entries: &[
        "Swipe up while picking a commander to save it to your commander maybeboard",
        "The commander maybeboard opens from More on the Decks screen, with swipe and quick add",
        "Maybeboard entries expand for details, start a deck, or remove",
        "Expanded card rows inside grouped lists no longer stretch past the screen",
        "Shared deck pages carry the app's deck sections, collapsed until wanted",
        "Card groups on shared deck pages collapse from their headers",
    ],
};
