//! The 1.37 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_37_0: Release = Release {
    version: Version::new(1, 37, 0),
    date: NaiveDate::from_ymd_opt(2026, 12, 18),
    entries: &[
        "A new look across the web, the app and zwipe.net, with docks for actions and side drawers that open over the page",
        "Home ends with This week, a chart of your swipes each day set against last week",
        "The Home hand deals your most used card and the last card you added",
        "Import and Export open as side drawers over the deck page",
        "Matte Black, Miasma, Monokai Pro Ristretto, Nord and Vantablack have no light version, so they always show in dark",
        "Every guide's screenshots are retaken in the new look",
        "A shared deck link's preview shows the average mana value over a bigger mana curve, with the type chart beside it and the colors bar under them",
        "Links to zwipe.net show a new preview card with live stats",
        "Help's button reads Report an issue, for any problem with your account or the app",
        "Swipe dock buttons trace an outline as you drag and light up with a short pulse when the swipe goes",
        "Symbols in oracle text sit as far apart as the ones in a mana cost",
        "In a deck's Card roles chart, an opened role's Oracle tag chips take a faint tint of the role",
        "On zwipe.net, the home demo never scrolls the page while it plays, and settles into view when you stop near it",
    ],
};
