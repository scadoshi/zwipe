//! The 1.22 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_22_0: Release = Release {
    version: Version::new(1, 22, 0),
    date: NaiveDate::from_ymd_opt(2026, 11, 17),
    entries: &[
        "Send to, a new action that adds a card to another of your decks",
        "Flag, a mark on your deck's cards that Remove deals first",
        "A starred card shows its star on its stack card",
        "A stack card's badges ease in and out",
        "A card's count and flag pop when they change",
        "Warnings lists a deck's unpriced cards in place of the count on Budget",
    ],
};
