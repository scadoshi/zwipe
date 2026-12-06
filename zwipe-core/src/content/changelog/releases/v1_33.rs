//! The 1.33 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_33_0: Release = Release {
    version: Version::new(1, 33, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 6),
    entries: &[
        "Sets: search by set name or code, pick any years as chips from a Year popout, and the page opens on the newest year",
        "Long mouse drags and fast flicks swipe cards on wide screens",
        "The wide deck page shows the deck's Profile as its first panel",
        "Swipe screens show their title in its color, with From and every source on top",
        "Edit deck: Budget and Tags sit as close under their titles as Profile",
        "On wide card and swipe screens the stats column scrolls edge to edge, from the header to the footer",
        "Send to adds a card's usual finish; pick foil or etched in Printings",
        "The Year popout grows out of its chip without the chip showing through",
        "Wide deck page: the deck's dock sits left, the cards dock right",
        "The wide stats column scrolls without a scroll bar",
        "Sets: the search sits on one row with the year chips, as on Guides",
        "Keyboard jumps to the top of a list land fully in view, clear of a sticky search bar or header",
        "Swipe screens: the title sits with the From row at every wide width",
    ],
};
