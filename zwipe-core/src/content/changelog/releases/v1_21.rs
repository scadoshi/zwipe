//! The 1.21 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_21_10: Release = Release {
    version: Version::new(1, 21, 10),
    date: NaiveDate::from_ymd_opt(2026, 11, 17),
    entries: &[
        "Undoing several swipes quickly no longer flickers through each card",
        "The changelog opens at once and still shows offline, on the web and in the app",
        "Stacks are faster on phones, and a raised card holds still",
        "Creating or changing a password shows which rule is missing as you type",
        "Add says Try a filter on its empty card when a deck with no format has no filter",
        "About shows your version beside Changelog, and a release live on the web and in the stores reads Web and Mobile",
        "On the web, j and k scroll a hint or the shortcuts sheet taller than the window",
        "On the web, the commander maybeboard shows a save or undo from Swipe select or Playstyle without a reload",
        "On the web, a, r and e on your deck page open Add cards, Remove cards and Edit deck",
        "Add's search with synergy on and a card type or rules text filter loads in under a second instead of failing",
    ],
};

pub(crate) const V1_21_9: Release = Release {
    version: Version::new(1, 21, 9),
    date: NaiveDate::from_ymd_opt(2026, 11, 15),
    entries: &[
        "On touch screens, a tapped button no longer stays highlighted",
        "Deck art and dock buttons follow the corner of what holds them, so the gap around them stays even, on the web and in the app",
        "Change buttons are a pencil icon and the light and dark toggle is a sun or moon, on the web and in the app",
        "Cards, docks and sheets cast shadows in three clear levels, so what sits above what reads at a glance, on the web and in the app",
        "Menus slide over the page instead of pushing it down, and dropdowns fade in from their button, on the web",
        "Spacing follows one scale, so buttons, chips and headers line up, on the web and in the app",
    ],
};

pub(crate) const V1_21_8: Release = Release {
    version: Version::new(1, 21, 8),
    date: NaiveDate::from_ymd_opt(2026, 11, 15),
    entries: &[
        "On the web's deck page, the keyboard cursor moves up from the cards into the featured cards with k or the up arrow, along them with h, l and the side arrows, and back down with j",
        "A deck's total price follows a commander's printing change at once, including to a printing with no price, on the web and in the app",
        "On the web's commander swipe screens, the Oracle tags dictionary opens over the Filter drawer, so its Use adds the tag to the filter and the drawer stays open",
        "Every flip control turns a card's image and its details together and eases between faces, on the swipe screens and the deck page, and a card with no image flips at once and takes a tap on its Flip, on the web and in the app",
        "On every swipe screen a card's Flip button waits for its image, and the card's ghost while it loads is the card's own size, on the commander swipes too, on the web and in the app",
        "On the commander swipes, undoing a swipe up brings the card back down from the top, and an empty pile says why inside a card-shaped ghost, on the web and in the app",
        "On a phone's browser, an opened card image fills the screen's width as it does in the app",
    ],
};

pub(crate) const V1_21_7: Release = Release {
    version: Version::new(1, 21, 7),
    date: NaiveDate::from_ymd_opt(2026, 11, 14),
    entries: &[
        "On the web's swipe screen, v and Flip turn the card's image and details together, and v switches a split, aftermath or adventure card's details to its other half",
        "Printings opens on the face its card shows, and a Flip or Meld button, or v on the web, turns every printing at once, on the web and in the app",
        "On the web's Playstyle, h, l and the left and right arrows move the keyboard cursor between Suggested commanders and Staples",
        "Flipping or melding a card eases its details to the other face instead of cutting, on the web and in the app",
        "On the web's Home, the Colors bars grow to fill the panel beside Decks on a wide screen",
        "On the web's deck page, gg and Shift+G let go of the card the keyboard cursor had raised",
        "Printings shows a printing's set, number, place, artist and prices as one row of chips, on the web and in the app",
        "On the web, moving the keyboard cursor while a card is open no longer leaves a half-faded card image behind",
        "Quick add and import skip a printing whose dollar price is under a tenth of its euro price when picking the cheapest one",
    ],
};

pub(crate) const V1_21_4: Release = Release {
    version: Version::new(1, 21, 4),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "The keyboard shortcuts sheet lists ? only on a page with a hint, on the web and on zwipe.net",
        "The web's keyboard shortcuts sheet drops the line above a deck's keys",
        "Home's welcome names Create deck as its button does, and leaves out verifying your email once it is verified, on the web and in the app",
        "Sheets and drawers take focus as they open, keep Tab inside, close on Esc and give focus back to what opened them, on the web and in the app",
    ],
};

pub(crate) const V1_21_3: Release = Release {
    version: Version::new(1, 21, 3),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "Account's Log out sits with your account details instead of in the Danger zone, on the web and in the app",
        "Sign-in forms and Account's Change sheets show each field's name once, on the web and in the app",
        "On the web, Delete account's password field is a normal width on a wide window",
        "The app loads a screen after it sits idle instead of saying it couldn't",
        "On the web, closing the new version notice no longer hides it for the next version",
        "On Home, a short deck name shows whole in its tile instead of ending in an ellipsis",
    ],
};

pub(crate) const V1_21_2: Release = Release {
    version: Version::new(1, 21, 2),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "Every sheet and drawer shows a drag handle, and on a wide window a drawer drags closed with the mouse, on the web and in the app",
        "A card's drawer that opens on the other side slides in from its own edge instead of sweeping across the page, on the web and in the app",
        "On the web and zwipe.net, a drawer no longer sticks mid-drag, and pulling down on an open sheet no longer reloads the page",
        "On a phone, a card's Image, Printings and other actions are bigger to tap, on the web and in the app",
        "On a phone's web app, typing in Quick add or another search no longer zooms the page",
        "On the web's Settings, Exceptions opens beside the page on a wide window, and its Change says why it's off",
        "On the web, Activity's heatmap fills its box from 640px wide instead of scrolling in a strip",
    ],
};

pub(crate) const V1_21_1: Release = Release {
    version: Version::new(1, 21, 1),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "The keyboard shortcuts sheet groups its keys under headings and closes with Got it",
        "On the web, closing a hint with Esc puts focus back on the card the keyboard cursor was on",
        "On the web's deck page in List, holding a key with a card open opens only the card you stop on",
        "On the web, gg and Shift+G scroll a deck's Cards when they are open, not the Profile under them",
        "On the web, Share's link is a Tab stop that selects itself for copying",
        "A hint taller than the screen scrolls instead of cutting off its text, on the web and in the app",
        "Home's ? opens its welcome again, now shorter, on the web and in the app",
    ],
};

pub(crate) const V1_21_0: Release = Release {
    version: Version::new(1, 21, 0),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "Quick add offers a very popular card first even when less played names start with what you typed",
        "Share puts Stop sharing first, apart from Copy link, on the web and in the app",
        "In a deck's Stacks, revealing a tucked card no longer takes a Back step, on the web and in the app",
        "Switching a deck's format away and back while editing keeps its command zone, on the web and in the app",
        "Edit deck opens with its saved commander already in place, on the web and in the app",
        "On a phone's web app, the deck form's pickers open as their own screen with a back arrow, as in the app",
        "On the web, Create deck shows its Create button from the start and says when the deck needs a name",
        "On the web's deck page, a featured card's drawer opens on the left when a right one would cover it",
        "A card taken out by a deck warning's Remove comes back with Undo, on the web and in the app",
    ],
};
