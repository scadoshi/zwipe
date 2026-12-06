//! The 1.28 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_28_0: Release = Release {
    version: Version::new(1, 28, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 5),
    entries: &[
        "A card's Image button lifts it to the middle of the screen, where dragging tilts it and a double-faced card turns over",
        "Double tap a swipe card, or press I on the web, to lift it up close",
        "A swipe card's details have an Image button too",
        "Flick a lifted card to toss it away, tumbling over to show its back",
        "A lifted card dims the whole screen, header included, and the page behind no longer scrolls",
        "Drag a lifted card to turn it all the way round, and flick it any way, even up, to toss it on from where you let go",
    ],
};
