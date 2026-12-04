//! The 1.18 releases, newest first.

use chrono::NaiveDate;

use crate::content::changelog::Release;
use crate::version::Version;

pub(crate) const V1_18_17: Release = Release {
    version: Version::new(1, 18, 17),
    date: NaiveDate::from_ymd_opt(2026, 11, 11),
    entries: &[
        "Add says it couldn't load cards and offers Retry when a search never answers",
        "Format, Deck tags and Oracle tags show more chips, with a hint box that hugs its text until you pick and, on the web, chips that scroll under the checkmark",
        "Printings tries a failed card image again once the connection is back",
        "A failure that repeats shows one error toast instead of a stack, and on the web Printings keeps Couldn't load printings and Retry clear of the toast",
        "Tapping a link or button on zwipe.net no longer flashes a blue highlight",
        "Links on zwipe.net and app.zwipe.net are the accent color with no underline, brightening slightly under a mouse",
        "Meld, a button on a meld card and in its details that shows the card it melds into",
        "Keyboard shortcuts on the web, with the arrows or hjkl to swipe and Shift+H to list them",
        "On a narrower web window, Add and Remove show the last swipe's chip at the top left under the nav",
        "A swiped card flies off again on Add, and the card's ghost sits exactly under it",
    ],
};

pub(crate) const V1_18_16: Release = Release {
    version: Version::new(1, 18, 16),
    date: NaiveDate::from_ymd_opt(2026, 11, 9),
    entries: &[
        "Account's refresh buttons have a name for screen readers",
        "Decks shows each deck's name and tags together beside its art",
        "Account shows a pending email change right after you log in, and closing a hint no longer hides it",
        "Add no longer flashes another card before a new pile's top card shows",
        "The changelog shows which release is on the web and which is in the app stores",
        "Printings shows each card's outline while its image loads",
        "Card details' border shows on every edge and reads on dark themes",
        "Account's Pending row has Cancel, which drops a pending email change",
        "Expanded and hovered card rows keep their mana pips' outlines sharp",
        "On the web every button, link, field and row answers the mouse, disabled ones aside",
        "A failed request always says something went wrong instead of showing an empty error",
        "Distributions, Mana and Draw odds leave room above and below their charts",
        "Undoing a remove brings the card back with its MVP star",
        "Printings says when it couldn't load and has Retry, instead of sitting empty on a slow network",
        "The deck page on the web shows the deck's name over its chips",
        "Changelog releases look the same on the site and in the app, with the tag at the right end and no fill on hover",
        "Links inside text on the web answer the mouse too",
    ],
};

pub(crate) const V1_18_15: Release = Release {
    version: Version::new(1, 18, 15),
    date: NaiveDate::from_ymd_opt(2026, 11, 9),
    entries: &[
        "Decks shows each deck's total price after its card count",
        "On iPhone the open menu no longer flickers when the theme changes",
        "A pending email has Resend and refresh buttons, so a lost link can be sent again",
        "Side drawers on the web stop above the footer instead of covering it",
        "A pending email's link expiry on the web is a tag, as in the app",
    ],
};

pub(crate) const V1_18_14: Release = Release {
    version: Version::new(1, 18, 14),
    date: NaiveDate::from_ymd_opt(2026, 11, 8),
    entries: &[
        "The web app no longer flashes unstyled on a hard refresh",
        "The web header folds behind the menu below 1110px wide instead of wrapping",
        "Toasts on the web rest just above the footer",
        "A toast over an open sheet on the web stays at the sheet's foot",
        "Back from a deck on the web returns to the screen that opened it",
        "Browser Back closes an open sheet before asking to leave",
        "Leave without saving? on the web keeps working after a visit to About",
        "Opening a web app link while logged out takes you there after you log in",
        "The web app's changelog shows a new release right after it ships",
        "Decks on the web folds deck tags behind Tags at every width",
        "On a wide window Home's stat chips sit right under the counters",
        "The title tag on the web's swipe screens has the same outline as the other label tags",
        "Changelog releases fold open and shut from their header, with Collapse all",
        "A shared deck link previews as a picture of the deck in its owner's theme",
        "Shared deck links show their preview on X and other apps that unfurl links",
        "zwipe.net's About shows the web app in its architecture",
        "Keyboard: every control is reachable with Tab and opens with Enter or Space",
        "Keyboard: zwipe.net has a skip link, a focus ring in every theme and a menu that Escape closes",
        "Screen readers: labels and headings name what's on screen, in order",
    ],
};

pub(crate) const V1_18_13: Release = Release {
    version: Version::new(1, 18, 13),
    date: NaiveDate::from_ymd_opt(2026, 11, 8),
    entries: &[
        "Sort on Decks, by name, size, format, price or last changed",
        "Home's Decks panel has a Create deck button beside All decks",
        "Long deck names wrap beside the art on Decks",
        "A folded group on Decks lights its whole border on hover",
        "Deck totals say how many cards have no price",
        "Sorting by price puts cards with no price last",
        "Partner search and the Partner pile offer only partners your commander can pair with",
        "Picking a commander with Partner with fills in its partner",
        "An Archidekt import fills in an empty deck's format and commander",
        "Import's Imported and Failed lists scroll in a window of their own",
        "Deck name, username and email fields check what you type as you type",
        "Save stays off while a field shows an error",
        "Quick add lists an exact name match first",
        "Quick add on the web lists its results under the box and closes them on a pick",
        "Typeahead results stand out from the panel behind them",
        "Every panel and section title has the same style",
        "Playstyle's Top color and Top colors rows count decks and say so",
        "Playstyle ranks only Oracle tags that appear in two or more decks",
    ],
};

pub(crate) const V1_18_12: Release = Release {
    version: Version::new(1, 18, 12),
    date: NaiveDate::from_ymd_opt(2026, 11, 8),
    entries: &[
        "Buttons, links and menu items read clearly in every light theme",
        "Coming back to the app refreshes your session, Home's figures and your settings",
        "Your latest Light or Dark choice stays put after the app opens, with no flip back",
        "The counters on Home and Log in read Live only while their copy is under five minutes old, otherwise as of its time",
        "The Pips setting's options read Themed and Classic",
        "You stay logged in on up to ten devices and browsers at once, up from five",
        "A setting changed just before the app closed is saved the next time it opens, not lost",
        "Logging out ends only that device's session",
        "The app downloads compressed data, so screens load faster on a slow connection",
        "A used or expired password reset link says so as soon as it opens",
        "Password managers fill in Log in, Create account and the password reset form",
    ],
};

pub(crate) const V1_18_11: Release = Release {
    version: Version::new(1, 18, 11),
    date: NaiveDate::from_ymd_opt(2026, 11, 8),
    entries: &[
        "Quick add on a deck's cards and on the Commander maybeboard clears with the same × as the filter's fields",
        "About's changelog shows five releases at a time, with Show more for the rest",
        "Add says Synergy on or Synergy off when you tap the bolt",
        "A swipe card's shadow shows all the way around, no longer cut off at its top and bottom",
        "Loading placeholders match the screen they stand in for, with every chip drawn empty",
        "A deck with one card type draws its Types chart as a single bar under the type's full name",
        "Every list of cards folds from its header, the Commander group and Suggested commanders included",
        "Swipe screens confirm each swipe in a quiet chip at the top left, with a Swipe confirmations setting for toasts or nothing instead",
        "On a wide window the deck page's card count, price and charts follow each card you add, remove, move or undo, with no reload",
        "Closing the Format, Deck tags or Oracle tags picker with changed picks asks Keep editing or Discard first",
        "Closing the Format, Deck tags or Oracle tags picker empties its search",
        "Undo on Add still steps back after you change the filter",
        "A card you add or move to the maybeboard and then undo comes back in Add",
        "A changed Config setting counts as a filter on its own, with No cards match when nothing fits",
        "A format picked in Is legal in beside the deck's own counts as a filter on Add",
        "Stack refreshed shows only when the refresh worked",
        "An empty swipe pile says it's empty in place of a blank card",
        "On a wide window Add's card stays clear of the card details panel",
        "Add on the web shows Couldn't load cards with Retry when it can't reach the server",
    ],
};

pub(crate) const V1_18_10: Release = Release {
    version: Version::new(1, 18, 10),
    date: NaiveDate::from_ymd_opt(2026, 11, 8),
    entries: &[
        "Keywords, card roles and Oracle tags use the app's regular chips, each group named by a label chip",
        "The error under a field on the deck, Log in and account forms starts with a capital letter",
        "Empty lists and empty Activity panels say so in a centered gray chip",
        "The card filter's Oracle tags hint explains include, exclude and the Dictionary",
        "The Format, Deck tags and Oracle tags pickers' ? hints match the website's",
        "The deck page's tag hints and the Oathbreaker field's hint are written for where they open, and other hints read tighter",
        "Enter closes a picker's ? hint on the web, and the hint no longer reopens on the next Enter",
        "Toasts, hints and errors use one name each for Oracle tags, the mainboard, Log in and Create account",
        "Charts name each card role in full, and a bad email address, deck name or failed undo says so in plain words",
        "Import errors you can fix read in plain words",
        "An email field says whether the address is missing or not valid",
        "Delete deck's dialog names the deck",
        "A one-card deck reads 1 card",
    ],
};

pub(crate) const V1_18_9: Release = Release {
    version: Version::new(1, 18, 9),
    date: NaiveDate::from_ymd_opt(2026, 11, 8),
    entries: &[
        "A deck's commander and MVPs show their names in chips beside their role",
        "Card details slide in from the right as a panel titled with the card and its cost, the prices included",
        "Card rows match the card details, with their colors, price and P/T in the row",
        "An expanded card shows its own details first, with what the screen adds to it in its own section at the bottom",
        "A card's price and the deck's total follow the printing you chose, with no price when that printing has none",
        "Hovering a card row shows one preview at a time, gone once the pointer leaves the row",
        "A card's P/T reads as clearly as its price in every light theme",
        "Card details while swiping float in from the right as one card, clear of the header and the dock",
        "Printings show as a cover flow, the neighbors at the sides, stepped by the arrows or a swipe",
    ],
};

pub(crate) const V1_18_8: Release = Release {
    version: Version::new(1, 18, 8),
    date: NaiveDate::from_ymd_opt(2026, 11, 5),
    entries: &[
        "Commander maybeboard and Playstyle put Swipe in their list's header, float Filter at the bottom right, and keep Clear in a Danger zone panel",
        "Could not load lines are muted chips, the same as other empty results",
        "The privacy policy no longer repeats the Fan Content notice",
        "Error messages start with a capital letter",
        "Playstyle's Oracle tags table shows long tags in full",
        "Playstyle with no decks says No playstyle yet",
    ],
};

pub(crate) const V1_18_7: Release = Release {
    version: Version::new(1, 18, 7),
    date: NaiveDate::from_ymd_opt(2026, 11, 5),
    entries: &[
        "zwipe.net's theme menu stays open after a pick",
        "zwipe.net's nav shows the stores as Apple and Play icons and its footer holds Contribute",
        "Hints and the guides on zwipe.net show an icon button as the icon itself instead of naming it in words",
        "zwipe.net's shared deck page shows the featured cards under the deck name, the cards in groups and the stats folded",
        "zwipe.net's theme picker opens as a drawer at the side on a wide window",
        "zwipe.net's changelog shows each release in a panel of its own",
        "zwipe.net's menu shows every link down to the bottom of the window, with no scrollbar",
        "zwipe.net's changelog shows five releases at a time, the rest behind Show more",
    ],
};

pub(crate) const V1_18_6: Release = Release {
    version: Version::new(1, 18, 6),
    date: NaiveDate::from_ymd_opt(2026, 11, 5),
    entries: &[
        "Signed out, the main menu's palette and sun or moon change the theme on this device until you log in",
        "The Themes sheet saves a theme as you tap it and stays open, with no checkmark",
        "The App icon and Universes Beyond sheets save from the dock's checkmark, with no footer",
        "Config is now called Settings",
        "The Natural setting for mana symbols is now called Classic",
        "Light themes keep disabled chips, empty heatmap days and empty notes readable",
        "Settings' Theme row shows the palette in the theme's accent",
        "Settings' Change button for Theme carries the palette",
        "The Themes sheet groups its themes under chips",
    ],
};

pub(crate) const V1_18_5: Release = Release {
    version: Version::new(1, 18, 5),
    date: NaiveDate::from_ymd_opt(2026, 11, 5),
    entries: &[
        "Account ends with a Danger zone panel for Log out and Delete account",
        "Account's Change username, email and password sheets save from a checkmark at the bottom right",
        "Change password has a Forgot? button in its header that emails you a reset link",
        "The password reset screen is titled Forgot password, as the menu names it",
        "Login, Create profile and Forgot password hold their fields in a panel headed with the screen's name, the featured flavor card under it",
        "Log in, Create profile and Send are full-width buttons under their forms, with chips to the other sign-in screens beneath",
        "Create profile and Forgot password return you to Log in once they succeed, with your username filled in",
        "Login opens scrolled to the top",
        "Change username and Change email refuse your current username or email",
        "The email change link's expiry shows as a chip",
    ],
};

pub(crate) const V1_18_4: Release = Release {
    version: Version::new(1, 18, 4),
    date: NaiveDate::from_ymd_opt(2026, 11, 5),
    entries: &[
        "Create and Edit deck, the pickers and the filter and printing sheets save from a checkmark at the bottom right",
        "Create deck and Edit deck group their fields in Profile, Budget and Tags panels",
        "The tag pickers and the dictionary scroll to the screen's edge, with Search as a chip over the field",
        "The deck form's and the filter's fields clear from a × beside the box, which makes room for it as you type",
        "The Commander hint says a lit Filter keeps search to cards that can lead the format, and off lets any card lead",
        "The filter's Config clear puts every toggle back to its default, so the section reads as unset",
        "The land target stops at 0",
        "The filter sheet resets from an eraser",
        "Import calls the lines it could not add Failed",
        "Import and Export hold the decklist and Import's results in titled panels",
    ],
};

pub(crate) const V1_18_3: Release = Release {
    version: Version::new(1, 18, 3),
    date: NaiveDate::from_ymd_opt(2026, 11, 5),
    entries: &[
        "Add, Remove, swipe select and Oracle tag examples float their filter, refresh and card details as icons at the bottom right",
        "Swipe screens give the card more room: the pile chips sit at the bottom beside the icons, and only the card's prices show under it",
        "Card details from the eye include the release date and artist",
        "Synergy on Add is a lightning bolt beside the filter",
        "Add switches between Search and Maybe with one chip after From",
        "Add deck cards, Remove deck cards and Deck cards are titled Add, Remove and Cards",
        "The card details sheet shows the details on the sheet itself, with no panel under them",
        "The card details sheet's Flip and Printings are icons in its dock at the bottom right",
        "When a swipe pile runs out, a toast says so",
    ],
};

pub(crate) const V1_18_2: Release = Release {
    version: Version::new(1, 18, 2),
    date: NaiveDate::from_ymd_opt(2026, 11, 5),
    entries: &[
        "The deck's card list has a floating bar of icons for add, remove, filter and undo; an x on the filter resets it",
        "Card rows show the whole name, with power and toughness, price and colors beside it or wrapped underneath",
        "The color map is gone: Home, Playstyle and a deck's Mana section show colors as bars with mana pips",
        "Distributions shows the top five card roles and a new oracle tags chart, the rest behind See more",
        "Draw odds shows its top five groups, the rest behind See more",
        "Draw odds names the opening hand turn 0",
        "A fold-all button after the Show chips shuts every card group, and opens them again",
        "A deck's Colors chart counts a multicolor card under each of its colors",
        "Mana cost fulfillment shows each color's pip, with its bar in that color",
    ],
};

pub(crate) const V1_18_1: Release = Release {
    version: Version::new(1, 18, 1),
    date: NaiveDate::from_ymd_opt(2026, 11, 5),
    entries: &[
        "Decks creates a deck from a + at the bottom right",
        "The deck view's actions sit on the page: Edit, Clone and Share as icons by the profile, the store links in Budget, and Import, Export, Clear skips and Delete in Data and Danger zone panels at the bottom",
        "Home shows your three latest decks as tiles with a button to all of them",
        "Decks lists your decks one to a row with each deck's art beside its name, with Group by folding them under chips",
        "Decks spaces every row evenly, from the chip rows to the decks",
        "The last deck in a group keeps its bottom border",
        "Back after deleting a deck returns to Decks, not the deleted deck",
        "A one-card deck shows 1 card in the deck list",
    ],
};

pub(crate) const V1_18_0: Release = Release {
    version: Version::new(1, 18, 0),
    date: NaiveDate::from_ymd_opt(2026, 11, 5),
    entries: &[
        "Main menu behind a hamburger in every screen's header: the deck screens as a list, then Home, Account, Settings, About, a palette for the theme and a sun or moon for Dark/Light as icons, with Help & feedback and Log out",
        "Back is an arrow at the top left of every screen",
        "The header slides away as you scroll down, its title and buttons fading into it, and comes back as you scroll up",
        "No screen has a bottom bar; what each screen does floats as icons at its bottom right",
        "Sheets close from an x in their corner or a drag down",
        "Floating buttons rise above the keyboard",
        "About, a new screen in the main menu with the version, links, credits and the changelog, each release in a panel of its own",
        "About and the privacy policy open from the main menu signed out",
        "The main menu and the sheets drop the grid of squares behind their contents",
    ],
};
