//! The 1.23 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_23_2: Release = Release {
    version: Version::new(1, 23, 2),
    date: NaiveDate::from_ymd_opt(2026, 11, 18),
    entries: &[
        "A shared deck's card prices and group totals follow the deck's own currency",
        "Starring or unstarring a card in Stacks no longer flies it in from the top of the page",
        "A leaving toast no longer draws over a newer one in front of it",
        "Remove says Nothing on this board when the picked board is empty",
        "A card leaving the deck page's head fades out under the nav, not over it",
        "A card's + stops at 99 copies",
        "A card's + stops once the deck reaches its card limit, the commander counted",
        "Undoing a remove brings the card back with its flag",
        "On the web, Enter in any form field submits the form or shows what's missing",
        "On the web, Esc goes back only from Add, Remove and Edit deck",
        "Every search field has its Search chip on its left, on the same line",
        "Send to's boards row starts with a Send to chip",
        "The Getting started guide links the guides it mentions",
        "On the web, Enter with nothing focused submits Create deck and Edit deck",
        "On the web, choosing Stay after Back on Edit deck puts its tab title back",
        "Enter in an empty theme search closes Themes without changing the theme",
        "On the web and zwipe.net, letters typed right after t land in the theme search",
        "On the web, commander suggestions no longer cover their field's label",
        "On the web, no hover preview shows while a deck row is open",
        "Remove deals your kept cards again once its pile runs out",
        "On the web, Clear is off on an empty Commander maybeboard",
        "On the web, / and the letter keys work in the Oracle tags dictionary when it opens over another sheet",
        "An Oracle tag's Examples shows Next and Back over the deck form",
        "Enter in the filter's number boxes applies the filter",
        "Cloning a deck with a long name cuts the copy's name to fit",
        "Home's tag turns Live again after switching back to Everybody",
        "The filter's Reset keeps your price currency",
        "The filter's toasts say cleared, applied or already at default to match what changed",
        "On the web, Esc on a hint over a sheet closes only the hint",
        "A lone toast no longer blocks the buttons under it",
        "Closing a toast leaves the others where they were",
    ],
};

pub(crate) const V1_23_1: Release = Release {
    version: Version::new(1, 23, 1),
    date: NaiveDate::from_ymd_opt(2026, 11, 17),
    entries: &[
        "Toasts sit as far from the side as from the bottom",
        "Stacked toasts line up behind the newest",
        "Exceptions no longer shows a line under it while Universes Beyond shows",
        "On the web, / and ' never open the browser's find bar outside a text field",
        "On the web at phone width, Themes from the menu opens fully on screen",
        "Activity's heatmap opens with no month name cut at its left edge",
        "On the web, Shift+H on the Commander maybeboard lists its filter and Quick add keys",
        "On the web, the Decks loading ghost no longer runs under the footer",
        "A shared deck prices its header and link preview in the deck's own currency",
        "At phone width, the open menu has a rule under its header",
        "At phone width, the open menu's bottom row no longer sits on its edge",
        "Remove shows No cards match your filters when a filter matches nothing",
    ],
};

pub(crate) const V1_23_0: Release = Release {
    version: Version::new(1, 23, 0),
    date: NaiveDate::from_ymd_opt(2026, 11, 17),
    entries: &[
        "Theme search, which finds a theme by name or color",
        "On the web, t opens Themes ready to type",
        "On the web, q opens Quick add",
        "On the web, / opens Filter at its name field",
        "On the web, Enter in a filter's text field applies the filter",
        "Toasts rise from the bottom edge and drift up as they fade out",
        "On the web, Esc goes back when nothing is open",
        "On the web, Esc in a field only leaves the field",
    ],
};
