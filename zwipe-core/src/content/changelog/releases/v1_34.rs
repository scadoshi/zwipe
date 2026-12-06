//! The 1.34 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_34_0: Release = Release {
    version: Version::new(1, 34, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Dynamic swipes: carry a card and throw it, turning in your hand; Classic keeps the straight track (Config, Swipe style)",
        "Reduced motion always swipes Classic",
        "Loading screens ghost everything in place, the stats column included, so nothing jumps when it loads",
        "Holding a card while swiping no longer opens the image menu and stops your swipes",
        "Add's dock keeps its size while the deck loads",
        "The wide deck page's Profile panel ghosts while it loads, so the panels below stay put",
        "Card images hold their card-shaped space with a loading shimmer until the picture arrives",
        "Settings shows Retry when it can't load your settings",
        "A cancelled drag springs the card back instead of throwing it",
        "Dynamic focus: Printings and the featured strip follow your finger in Dynamic swipes",
        "Drag the featured strip with a mouse; a third card peeks to show there's more",
        "A drag on a printing or a deck card never picks or opens it",
        "A drag on a printing near its arrow no longer steps to the next printing",
        "Remove's card stays put as the Last chip changes",
        "Create deck's header returns to its place after the keyboard closes",
    ],
};
