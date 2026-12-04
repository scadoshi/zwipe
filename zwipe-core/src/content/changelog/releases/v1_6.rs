//! The 1.6 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_6_0: Release = Release {
    version: Version::new(1, 6, 0),
    date: NaiveDate::from_ymd_opt(2026, 7, 12),
    entries: &[
        "In-app changelog, from your Profile",
        "Cleaner deck card screen with squircle mana pips, an inline price tag and power/toughness on each row",
        "Theme and dark-mode controls moved to your Profile",
        "Seventeen new themes, thirty-one in all",
        "An Achromatopsia theme, plus a contrast pass on every theme",
        "Your theme persists across the app and website",
        "Buy a card from the home screen by tapping its price",
        "Fixed importing double-faced cards",
        "Light-mode polish across every theme",
        "Oracle tags: community-maintained tags for what cards do",
        "Card roles on every card, with the oracle tags underneath",
        "Choose oracle tags for your deck's strategy, or pick an archetype to seed them",
        "In-app guides for deck tags, card roles and oracle tags",
        "Deck color identity shows as mana pips next to each deck's name",
        "Every mana pip tints its outline and glyph to its own color in any theme",
        "Deck view reorganized into collapsible Profile, Budget and Tags sections",
        "Deck lands moved to the Mana section, shown against your land target",
        "Shared deck pages show card roles and the full deck price",
        "Centered hybrid mana symbols, clearer section labels and smoother card-detail reveals",
    ],
};
