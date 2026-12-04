//! The 1.19 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_19_12: Release = Release {
    version: Version::new(1, 19, 12),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "A featured card's details no longer lift the same card in Stacks",
        "On the web, the signed-out nav offers Log in and Create account, with Forgot password on the Log in screen",
        "On the web at phone width, Printings takes the arrow keys and Enter as soon as it opens",
        "On the web at phone width, the filter's title bar pulls it down to close, as Printings' does",
        "On the web, Change username, Change email and Change password put the cursor in their first field as they open",
        "Screen readers announce an open sheet as a dialog named by its title",
        "In Stacks, a tapped card eases open and the revealed card drifts in softly, on the web and in the app",
    ],
};

pub(crate) const V1_19_11: Release = Release {
    version: Version::new(1, 19, 11),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "On a phone, a deck's featured card opens its details on the first tap, and the strip no longer cuts off a card's shadow",
        "A warning's Fix to on a deck's profile can be undone from its cards, on the web and in the app",
        "Picking a printing keeps the card's details open on that card",
        "Moving a card to the maybeboard or sideboard says how many copies moved",
        "Quick add lands a card's cheapest regular printing instead of its newest",
        "Quick add says when the card you search for is already in the deck, and lists the closest names first",
        "The featured cards and the cards under them ease into place when a star adds or takes one",
    ],
};

pub(crate) const V1_19_10: Release = Release {
    version: Version::new(1, 19, 10),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "A deck's featured cards open their details and take the card keys as the same cards in the list do, on the web and in the app",
        "A new username can't be one of Zwipe's own names or one that differs from another account's only in case",
        "The sheet you opened last sits on top of the others, and on a wide window Themes and the filter leave the page undimmed",
        "zwipe.net answers a page that isn't there with Page not found and a not-found status, so search engines leave it out",
        "On zwipe.net, Esc closes the featured card's art as a click does",
        "On a phone or a narrow window, the web's deck cards get the View chip and Stacks as the app has them, and each List group shows its price and cart",
        "Undo on a deck's cards puts back a star or an unstar, on the web and in the app",
    ],
};

pub(crate) const V1_19_9: Release = Release {
    version: Version::new(1, 19, 9),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "Printings loads as one fan of card ghosts, with ghosts of its chips, on the web and in the app",
        "Printings runs its cards out to the sheet's edges with no fade, its arrows over the cards, on the web and in the app",
        "On the web's deck page, a featured card lifts and sways gently under the mouse",
        "zwipe.net's changelog moves to About, linked beside Privacy policy and in the footer instead of the top nav",
        "A shared deck's link opens on app.zwipe.net, signed in or not, with its preview in chats as before",
        "In Stacks, the card you reveal lifts and sways gently instead of taking an outline, on the web and in the app",
        "In a deck's Stacks, an Oracle tag in the open card's drawer offers its Examples, as in the List",
    ],
};

pub(crate) const V1_19_8: Release = Release {
    version: Version::new(1, 19, 8),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "In the app, each card group in a deck's List has its price and a cart that buys its cards, as its stack does",
        "On the web's deck page, each column of Stacks runs on its own, every stack right under the one above it",
        "zwipe.net's shared deck is the web app's deck page, read only",
        "The preview cards for zwipe.net and app.zwipe.net links no longer underline Magic: The Gathering",
        "On a phone, zwipe.net's shared deck page shows its profile or its cards, under a Profile and Cards switch",
        "A card's Image, Flip, Meld and Star buttons and the Printings Select are icons, the star filling in gold when the card is starred",
        "A Stacks group header wraps a long name instead of cutting it short, with the cart right after the price, on the web and in the app",
        "On zwipe.net's shared deck, the owner's name is a chip beside the deck's name",
        "A starred card's mark and its MVP chips share the star's gold",
        "In light themes, a chip that can't be used right now fades as it does in dark themes",
    ],
};

pub(crate) const V1_19_7: Release = Release {
    version: Version::new(1, 19, 7),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "On the web, cards, decks and guides ease into place when a fold, a Show or Sort chip, a filter, a row's action or Undo moves them, instead of jumping",
        "The nav bar, a field's label and the Draw odds bars no longer jump when they change",
        "On the web, Home pairs Decks and Colors under the hero, with Featured flavor on its own row",
        "On a phone, a deck's Edit, Clone and Share sit in the dock beside Cards",
        "zwipe.net's videos and guide screenshots hold their place as a pulsing placeholder while they load, then fade in",
        "On the web, Home's Colors panel runs as tall as Decks beside it",
        "zwipe.net draws its logos in the same font as the app, so they look the same",
    ],
};

pub(crate) const V1_19_6: Release = Release {
    version: Version::new(1, 19, 6),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "On the web, the Commander maybeboard takes p, i, v and d on a card, as Playstyle and Activity do",
        "The Commander maybeboard sorts by Newest saved, Name, Mana value or Color, and remembers the order",
        "The web's Home and its other few-panel pages sit in the same 1400px column as zwipe.net",
        "On the web, Import runs the full width of its page, as Export does",
        "On the web, Home's tagline and the Privacy policy's text run the full width of their panels",
        "Back closes an open card image before leaving the screen",
        "On the web, the deck page's List opens rows, folds and toggles Art without lag in Firefox",
    ],
};

pub(crate) const V1_19_5: Release = Release {
    version: Version::new(1, 19, 5),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "On the web's deck page, Quick add ends where the widest chip row under it does",
        "Home's counters on the web have an Activity button, as in the app",
        "The Z in the web's nav is the same size as on zwipe.net",
        "Opening a card's row, or folding all, on the web's deck page List answers about twice as fast",
        "On the web's deck page, cards ease in, out and into new groups when a board is shown or hidden or the grouping changes",
        "On the web's deck page, switching to Stacks deals the cards in",
        "A card whose image is missing or fails to load shows its name, text and chips in the card's own shape, everywhere a card image shows",
        "The app's deck cards screen has a List and Stacks switch, Stacks showing two stacks side by side, a first tap revealing a card and a second opening its details",
    ],
};

pub(crate) const V1_19_4: Release = Release {
    version: Version::new(1, 19, 4),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "Suggested commanders and the commander swipe on the web end with the site's footer, as Add does",
        "On the web, Playstyle and Activity take p, i, v and d on a card",
        "A staple's deck count on Playstyle opens to the decks that run it, each one tap from its deck",
        "On the web, an Oracle tag's examples take h, j, d and v, ? opens the hint of the open modal, and a card slides clear of its details where it fits",
        "On the web's deck page, Art grays out while Stacks is on, since stacks always show art",
        "Buying from TCGplayer adds each card in the printing you picked",
    ],
};

pub(crate) const V1_19_3: Release = Release {
    version: Version::new(1, 19, 3),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "The Share dialog's link is a colored chip that wraps only when the screen is too narrow for it",
        "Charts grow in when their page opens or their section expands",
        "Printings has no Select where there is nothing to save the pick to",
        "The web's large dialogs fade and rise in when they open",
        "Buying is one cart on the web and in the app, on the deck's dock and the featured card, opening TCGplayer or Card Kingdom",
    ],
};

pub(crate) const V1_19_2: Release = Release {
    version: Version::new(1, 19, 2),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "The deck page on the web deals its featured cards in, as a shared deck does",
        "Back returns to the screen you came from instead of looping between Create deck and Decks",
        "On the web, a cloned deck shows its own name as soon as it opens, and back and forward between two decks show the right one",
        "The Share dialog on the web shows the deck's own name in its link",
        "A melded card's list row shows the melded card in its thumbnail and hover preview",
        "Hovering a stack on the web's deck page no longer shifts its cards by a pixel",
    ],
};

pub(crate) const V1_19_1: Release = Release {
    version: Version::new(1, 19, 1),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "On the web, u and Ctrl+Z undo on the deck page and the swipe screens",
        "On the web's deck page, d opens or closes a card's details",
        "Flipping a card on the web's deck page turns its stack image and row preview too",
        "A meld card's open row in a deck's list has the Meld toggle its details drawer has",
        "On the web, f opens the filter on Commander maybeboard, and a meld card's Meld is one switch for its image, details, row and stack card",
        "Image in a stack card's details on the web's deck page",
    ],
};

pub(crate) const V1_19_0: Release = Release {
    version: Version::new(1, 19, 0),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "The deck page on the web can show its cards as stacks, one per group, beside the list",
        "The web's deck page runs the window's width, its list in two columns on a wide screen",
        "A cart on each card group of the web's deck page, in the list and in the stacks, buys that group's cards",
        "Keyboard shortcuts on the web's deck page for the hovered or open card, with Shift+H to list them",
        "A shared deck's link names its owner and the deck",
        "A shared deck shows who shared it under its name",
    ],
};
