//! The 1.20 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_20_5: Release = Release {
    version: Version::new(1, 20, 5),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "On the web and zwipe.net, t opens Themes on every screen, where the arrow keys and h, j, k and l move through the themes and Enter picks one",
        "On the web and zwipe.net, gg and Shift+G glide to the top or bottom, and j and k scroll a short step where the screen doesn't use them, at any window width",
        "Inside a sheet, gg and Shift+G go to its first or last item",
        "Shift+H opens the keyboard shortcuts on every screen, in two columns on a wide window",
        "On the web, Esc closes only the sheet on top",
        "Cloning a deck on the web selects the copy's name, so typing replaces it",
        "On the web, the deck page's shortcuts list Home and End, and / for Quick add",
        "On the web, the Decks list's loading view fills a wide window",
    ],
};

pub(crate) const V1_20_4: Release = Release {
    version: Version::new(1, 20, 4),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "The web app loads faster the first time after an update, its download a third smaller, and later visits reuse what the browser already has",
        "A shared deck's link preview credits the art with the artist tag Printings shows",
        "On the web, Enter runs an open sheet's main action, or closes the sheet when nothing changed",
        "On the web, a dialog opens with the cursor in its first field or on its main button, and hands focus back when it closes",
        "Printings names the card at its top, and on a phone shows each printing's set, number and place as well as its artist, on the web and in the app",
        "A filter section opens with its choices appearing whole and in place, so a quick tap lands where you aimed, on the web and in the app",
        "On the web, a page left open says when a new version is out, with a Reload button",
    ],
};

pub(crate) const V1_20_3: Release = Release {
    version: Version::new(1, 20, 3),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "Quick add offers the most played cards first among names that match as closely",
        "On the Remove screen, undoing a move to the maybeboard puts the card's MVP star back",
        "Undoing a move to the maybeboard or sideboard puts the card's MVP star back",
        "Undo on a deck's cards says what it undid only once the change is saved, on the web and in the app",
        "On the web, the Decks list opens and closes its Tags without the decks jittering",
        "On the web's deck page, holding a key to run down the cards swaps the details drawer at once instead of fading each card",
    ],
};

pub(crate) const V1_20_2: Release = Release {
    version: Version::new(1, 20, 2),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "On a phone, a deck's Profile and Cards come and go as screens do, each entering fresh with nothing showing beneath, on the web and in the app",
        "On phone web, a deck's Cards opened from a link show Cards in the header",
        "On a phone, a card's details drawer on a deck's Cards dims the page and closes on a tap outside, its x, or a drag to the right, on the web and in the app",
        "On a phone, a card's details drawer scrolls its own content with a vertical swipe, and an opened card role or tag scrolls into view",
        "A card's details drawer on a deck's Cards opens on the left when a right one would cover the card, and on a phone drags toward its side to close",
        "On a phone's web app, the featured cards are the app's: big, scrolling sideways, and nothing under them moves when one joins or leaves",
        "A List group's price and cart sit at the end of its title's line on a phone, on the web and in the app",
    ],
};

pub(crate) const V1_20_1: Release = Release {
    version: Version::new(1, 20, 1),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "On the web's deck page, the arrow keys or h, j, k and l move between cards and Enter opens one, in List and Stacks",
        "On the web's deck page, the arrow keys and h, j, k and l move between cards at any window width, a tablet's keyboard included",
        "On the web's deck page, the card keys act on the card the details drawer shows, wherever it opened from",
        "On the web, Esc closes Quick add's suggestions and leaves the box, so the card keys work again",
        "On the web, Back closes the open sheets one at a time before it leaves the page, on a phone too",
        "On the web, Caps Lock no longer changes what a letter shortcut does",
        "On the web, an Oracle tag's Examples keep Next, Back one and the details eye on one bar",
        "On the web's deck page, a featured card's details leave the page undimmed in List as in Stacks",
        "On the web, the Commander maybeboard, Activity and Playstyle take the arrow keys or h, j, k and l to move between cards, with the card's image following, and Enter opens one",
    ],
};

pub(crate) const V1_20_0: Release = Release {
    version: Version::new(1, 20, 0),
    date: NaiveDate::from_ymd_opt(2026, 11, 13),
    entries: &[
        "A deck opens on its Profile with Cards in the dock, which opens the cards over it and closes with Back, for your decks and shared ones, on the web and in the app",
        "A deck's Cards slide in over its Profile and slide back out, and an edit made there shows on the Profile right away, on the web and in the app",
        "A shared deck on a phone opens on the same Profile as your own decks, and every shared deck shows its warnings and offers Export",
        "On a phone, a deck's Cards open and close at once over the grid tiles, on the web and in the app",
        "On a phone, the featured cards deal in each time you open a deck's Cards, without moving anything under them",
        "On phone web, scrolling a deck's Cards lets them fill the space the header leaves",
        "On a phone's web app, the menu opens over a deck's Cards",
        "On a phone's web app, the featured cards keep a gap above Quick add",
    ],
};
