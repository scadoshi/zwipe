//! The 1.0 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_0_10: Release = Release {
    version: Version::new(1, 0, 10),
    date: NaiveDate::from_ymd_opt(2026, 6, 23),
    entries: &[
        "Commander search shows a Searching hint while results load",
        "Buy links show an arrow to signal they open an external store",
        "A clearer update-required screen",
        "Small under-the-hood polish",
    ],
};

pub(crate) const V1_0_9: Release = Release {
    version: Version::new(1, 0, 9),
    date: NaiveDate::from_ymd_opt(2026, 6, 15),
    entries: &[
        "A new app icon",
        "Deck list redone with color-coded detail tags; the card count turns yellow when a deck is the wrong size for its format",
        "Oathbreaker, Brawl, Historic Brawl and Gladiator use their correct legal deck sizes",
        "Profile reorganized into Account and Preferences cards, edited in a slide-up sheet, with account deletion under More",
        "Deck view panels and charts carry their titles inside each card",
        "The home-screen quote no longer flickers as you navigate, and refreshes over time",
        "To mainboard button labels, wrapping for long deck names, solid loading placeholders and warmer Gruvbox text",
    ],
};

pub(crate) const V1_0_7: Release = Release {
    version: Version::new(1, 0, 7),
    date: NaiveDate::from_ymd_opt(2026, 6, 12),
    entries: &[
        "A subtle background grid and layered panels across every screen",
        "Rebuilt theme picker with color swatches, dark mode on top and colorblind-friendly themes grouped together",
        "Preferences opens as a sheet with live preview",
        "Filters and deck card lists show colored mana pips instead of letters",
        "Tap a card's name on the home screen to open its full art",
        "Cleaner sheets and dialogs with consistent headings and dividers",
        "Small polish to inputs, chips, spacing and headers across the app",
    ],
};

pub(crate) const V1_0_6: Release = Release {
    version: Version::new(1, 0, 6),
    date: NaiveDate::from_ymd_opt(2026, 6, 11),
    entries: &[
        "Card suggestions order the add stack by fit with your deck's leader",
        "The add-cards screen fills instantly with leader-matched suggestions",
        "Cards already in your deck are hidden from suggestions",
        "Pick any sort to override the smart default",
        "Import a full deck from a deck-list URL onto your existing deck",
        "One-time hints on key screens, with a ? button to bring any tip back",
        "Swipe tips are color-coded by direction",
        "Empty decks show one-tap Add cards and Import buttons",
        "Resend verification shows a cooldown, plus a Check again button",
        "Changing your email, username or password sends a notification email",
    ],
};

pub(crate) const V1_0_2: Release = Release {
    version: Version::new(1, 0, 2),
    date: NaiveDate::from_ymd_opt(2026, 6, 8),
    entries: &[
        "Faster catalog searches, especially on cellular",
        "In-deck filters narrow correctly by type, set, format legality, leader eligibility and rarity",
        "Card images have rounded corners everywhere",
        "Login, sign-up and edit screens show loading states",
        "Show/hide button on every password field",
        "Loading skeletons replace blank flashes on deck lists, profiles, stats and home",
        "Confirmation dialogs darken the background again",
    ],
};

pub(crate) const V1_0_1: Release = Release {
    version: Version::new(1, 0, 1),
    date: NaiveDate::from_ymd_opt(2026, 6, 7),
    // Placeholder until the original release notes turn up.
    entries: &["Various performance improvements"],
};

pub(crate) const V1_0_0: Release = Release {
    version: Version::new(1, 0, 0),
    date: NaiveDate::from_ymd_opt(2026, 6, 6),
    entries: &["Initial release"],
};
