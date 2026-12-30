//! Declarations in zwipe's shared sheets that guard a fixed bug or an accessibility rule: a
//! keyboard focus ring, a finger-sized tap box, 16px fields that stop iOS zooming, and layout or
//! paint rules that keep things from clipping, flashing, jumping or swallowing taps, text in the
//! star's ink, a stack card's badges that never overlap, and motion that stops under reduced
//! motion. Each sheet has one table of rows, and one test checks every row of it.

#[path = "support/sheet_rows.rs"]
mod sheet_rows;

use sheet_rows::{Row, Want};

/// The phone block holding a card's action buttons.
const PHONE_CARD_ACTIONS: &str = "@media (max-width: 899px) {\n    /* A card's actions on a phone";

/// The reduced-motion block.
const REDUCED: &str = "@media (prefers-reduced-motion: reduce) {";

/// The block where motion is welcome.
const MOTION_OK: &str = "@media (prefers-reduced-motion: no-preference) {";

/// The touch-screen block.
const COARSE: &str = "@media (pointer: coarse) {";

/// The selector that slides the page's docks away under an open form drawer.
const DRAWER_DOCKS: &str = "body:has(.sheet-form-drawer > .bottom-sheet.show) .action-dock:not(.sheet-dock, .web-printing-save, .printing-actions > *, .screen .screen *, .web-large-modal *)";

const MAGIC_ROWS: &[Row] = &[
    (
        "",
        ":root",
        Want::Has("--reading-max: 60rem;"),
        "one 60rem reading column for every text page",
    ),
    (
        "",
        ".card-search .card-search-input {",
        Want::Has("height: 2.25rem;"),
        "every search field is one compact 36px height, matching the nav icon squares",
    ),
    (
        "",
        "footer.site-footer {",
        Want::Has("border-top: 1px solid var(--border-primary);"),
        "the web, which loads the kit's app sheet and not its site sheet, draws the kit's line above the footer",
    ),
    (
        "",
        ".card-search .card-search-input:focus {",
        Want::Lacks("background"),
        "a focused field changes only its border, no fill",
    ),
    (
        "",
        ".card-search-field .card-search-input {",
        Want::Has("padding-left: var(--card-search-glass, 2.2rem);"),
        "the glass sits inside the box at its left edge, the text clear of it",
    ),
    (
        "@container card-search (min-width: 100px) {",
        ".card-search-nav:not(.card-search-header) > .card-search-label {",
        Want::Has("display: none;"),
        "where the box shows, no glass square stands beside it",
    ),
    (
        "",
        ".swipe-dock-pair",
        Want::Has("right: var(--pair-gap);"),
        "a283d6592 (690): the lone dock pair sits the bottom row's gap off the right edge",
    ),
    (
        "",
        ".swipe-dock-pair",
        Want::Has("calc(env(safe-area-inset-bottom, 0px) / 2 + var(--space-2));"),
        "a283d6592 (690): the bottom row's gap",
    ),
    (
        "@media (",
        ".swipe-dock-pair",
        Want::Lacks("\n        right:"),
        "a283d6592 (690): no width moves the pair off that edge",
    ),
    (
        "",
        ".card-search-nav.card-search-header",
        Want::Has("pointer-events: none;"),
        "180e5633c: the header's bar lets taps through where nothing of it shows",
    ),
    (
        "",
        ".card-search-header .card-search-slot:focus-within .card-search-drop",
        Want::Has("pointer-events: auto;"),
        "180e5633c: the result chips under an open header search take taps",
    ),
    (
        "",
        ".card-search .card-search-input:focus",
        Want::Has("border-color: var(--accent-primary);"),
        "focus ring: a focused search box shows the input outline",
    ),
    (
        "",
        ".home-hand",
        Want::Has("overflow-x: clip;"),
        "Home's hand never scrolls the page sideways",
    ),
    (
        "",
        ".home-hand",
        Want::Has("overflow-y: visible;"),
        "a lifted hand card and its chip are never clipped",
    ),
    (
        "",
        ".home-hand-link:focus-visible .home-hand-face",
        Want::Has("outline: 2px solid var(--accent-primary);"),
        "focus ring: a hand card in focus rings its face",
    ),
    (
        "",
        ".deck-head-card-image:focus-visible .flip-face",
        Want::Has("outline: 2px solid var(--accent-primary);"),
        "focus ring: a featured card in the wide head rings its image",
    ),
    (
        "",
        ".deck-head-card-image:focus-visible .flip-face",
        Want::Has("outline-offset: 2px;"),
        "focus ring: offset as a stack card's ring is",
    ),
    (
        "",
        ".card-flip-button",
        Want::Has("animation: flip-button-in 250ms ease;"),
        "de8b05f19: Flip and Meld fade in with the image, never over an empty card",
    ),
    (
        "@media (min-width: 60rem) {",
        DRAWER_DOCKS,
        Want::Has("visibility: hidden;"),
        "933005122, 4095acb85: an open drawer hides only the page's docks, sparing a nested \
         screen's, a large modal's and the Printings sheet's (the exceptions are the selector)",
    ),
    (
        "",
        ".cover-flow-ghost",
        Want::Has("will-change: opacity;"),
        "7e7f251ff: a printing's ghost keeps its layer, so arriving images never flash the page",
    ),
    (
        "",
        ".cover-flow-ghost:has(+ img.shown)",
        Want::Has("animation: none;"),
        "7e7f251ff: a ghost under a shown image holds still",
    ),
    (
        "",
        ".screen.profile-covered > :not(.app-cards-layer)",
        Want::Has("visibility: hidden !important;"),
        "93c372e82: a covered Profile hides its children, never the Cards layer inside it",
    ),
    (
        "",
        ".card-proxy .card-action-btn[data-action]",
        Want::Has("z-index: 1;"),
        "tap target: a stock card's Flip area sits over the text beside it",
    ),
    (
        "",
        ".card-proxy .card-action-btn[data-action]::after",
        Want::Has("inset: -0.75rem;"),
        "tap target: a stock card's Flip reaches past its shrunken icon, in rem",
    ),
    (
        "",
        ".card-row.expanded",
        Want::Has("will-change: transform;"),
        "a3d4118e3: an open row repaints whole in Android's WebView 133",
    ),
    (
        "",
        ".card-row",
        Want::Lacks("will-change"),
        "a3d4118e3: a closed row costs no layer of its own",
    ),
    (
        "",
        ":where(:has(> .tag-data-table))",
        Want::Has("container-type: inline-size;"),
        "966dbd852: the tag table sizes to its panel, never past it",
    ),
    (
        "",
        ".tag-data-table",
        Want::Has("table-layout: fixed;"),
        "two profile tables in panels of one width line their columns up",
    ),
    (
        "",
        ".tag-data-table tbody th > :is(.chip, .stat-chip)",
        Want::Has("max-width: 100%;"),
        "143255656: a name's chip stays inside its cell, so the table never overflows",
    ),
    (
        "",
        ".tag-data-table tbody th > :is(.chip, .stat-chip)",
        Want::Has("text-overflow: ellipsis;"),
        "143255656: a long name ends in an ellipsis on one line instead",
    ),
    (
        "",
        ":is(.detail-chip, .chip-note, .chip-xs, .tag-chip, .card-row-price, .card-row-stat, .card-action-btn, .card-flip-button, .badge-verified, .badge-unverified, .badge-expiry)",
        Want::Has("min-height: var(--chip-h);"),
        "every chip of the app's own stands the kit's chip height",
    ),
    (
        "",
        ":is(.tag-chip, .chip-xs, .card-action-btn, .card-flip-button, .card-filter-result, .otag-examples-btn, .app-nav-logout, .app-nav-back):where(button, a, label, [role=\"button\"]):where(:not(:active))",
        Want::Has("box-shadow: var(--shadow-control);"),
        "the app's own pressed chips and buttons cast the kit's control shadow; a span of the same class stays flat",
    ),
    (
        "",
        ".chip:has(i.ms.ms-cost):where(button, a, [role=\"button\"]):where(:not(:active))",
        Want::Has("box-shadow: inset 0 0 0 1.5px var(--pip-fill), var(--shadow-control);"),
        "a pressed pip chip keeps its colored ring over the control shadow",
    ),
    (
        "",
        ".card-flip-button",
        Want::Lacks("box-shadow"),
        "the flip button casts the shared control shadow, not one of its own",
    ),
    (
        "",
        ".card-row-collapse-inner",
        Want::Has("padding-bottom: var(--space-2);"),
        "a folded row's clip leaves room for its bottom buttons' shadow",
    ),
    (
        "",
        ".card-row-collapse-inner",
        Want::Has("margin-bottom: calc(-1 * var(--space-2));"),
        "the room for the shadow adds nothing to the row's height",
    ),
    (
        PHONE_CARD_ACTIONS,
        ".card-action-btn",
        Want::Lacks("height"),
        "a phone's card action stands a chip tall, as with a mouse; its reach is the tap target",
    ),
    (
        PHONE_CARD_ACTIONS,
        ".card-action-btn",
        Want::Has("position: relative;"),
        "tap target: the reach is placed from the button",
    ),
    (
        PHONE_CARD_ACTIONS,
        ".card-action-btn::before",
        Want::Has("inset: calc(-1 * var(--space-2) - 1px) calc(-1 * var(--space-1) - 1px);"),
        "tap target: each action reaches half of each gap past its edges",
    ),
    (
        PHONE_CARD_ACTIONS,
        ".card-action-row",
        Want::Has("gap: var(--space-4) var(--space-2);"),
        "tap target: two reaches meet in the 8px gap on a line and the 16px gap between lines",
    ),
    (
        PHONE_CARD_ACTIONS,
        ".card-action-row:last-child",
        Want::Has("margin-bottom: var(--space-2);"),
        "tap target: the bottom row's reach stays inside a clipping row",
    ),
    (
        COARSE,
        ".guide-search-input",
        Want::Has("font-size: 1rem;"),
        "input zoom: the guides' search reads at 16px on a touch screen",
    ),
    (
        REDUCED,
        ".card-stack.dealing .card-stack-card",
        Want::Has("animation: none;"),
        "reduced motion: a dealing stack shows its cards at once",
    ),
    (
        "",
        ".card-stack",
        Want::Lacks("will-change"),
        "8cce27fb3: a promoted stack at a fractional x is drawn a pixel off",
    ),
    (
        "",
        ".card-stack:hover",
        Want::Lacks("will-change"),
        "8cce27fb3: hovering a stack promotes nothing",
    ),
    (
        "",
        ".card-stack-slot",
        Want::Lacks("will-change"),
        "8cce27fb3: a stack's slots stay off their own layers",
    ),
    (
        "",
        ".card-stack-card",
        Want::Lacks("will-change"),
        "8cce27fb3: a stack's cards stay off their own layers",
    ),
    (
        "",
        r#".card-action-btn.card-action-icon[data-action="star"][aria-pressed="true"]"#,
        Want::Has("color: var(--on-accent-primary, var(--bg-primary));"),
        "text contrast: the pressed star reads in the accent's own ink",
    ),
    (
        "",
        ".card-row-mvp",
        Want::Has("color: var(--ink-color-star, var(--color-star));"),
        "text contrast: a starred row's mark reads in the star's ink",
    ),
    (
        "",
        ".stat-chip.deck-head-card-role-mvp",
        Want::Has("color: var(--ink-color-star, var(--color-star));"),
        "text contrast: the MVP chip reads in the star's ink",
    ),
    (
        "",
        ".card-stack-star",
        Want::Has("color: var(--ink-color-star, var(--color-star));"),
        "text contrast: a stack card's star badge reads in the star's ink",
    ),
    (
        "",
        ".card-stack-badges",
        Want::Has("position: absolute;"),
        "d03c55324: one holder places the badges at the top right",
    ),
    (
        "",
        ".card-stack-badges",
        Want::Has("display: flex;"),
        "d03c55324: the flag and the quantity sit side by side",
    ),
    (
        "",
        ".card-stack-qty",
        Want::Lacks("position: absolute"),
        "d03c55324: no badge places itself, so none lies over another",
    ),
    (
        "",
        ".card-stack-flag",
        Want::Lacks("position: absolute"),
        "d03c55324: no badge places itself, so none lies over another",
    ),
    (
        "",
        ".card-stack-star",
        Want::Lacks("position: absolute"),
        "d03c55324: no badge places itself, so none lies over another",
    ),
    (
        "",
        ".card-stack-flag > .action-dock-icon",
        Want::Has("width: 1em;"),
        "9cc00963b: the star badge's icon is the flag's size whatever fonts the device has",
    ),
    (
        "",
        ".card-stack-star > .action-dock-icon",
        Want::Has("width: 1em;"),
        "9cc00963b: the star badge's icon is the flag's size whatever fonts the device has",
    ),
    (
        "",
        ".card-stack-flag > .action-dock-icon",
        Want::Has("height: 1em;"),
        "9cc00963b: the star badge's icon is the flag's size whatever fonts the device has",
    ),
    (
        "",
        ".card-stack-star > .action-dock-icon",
        Want::Has("height: 1em;"),
        "9cc00963b: the star badge's icon is the flag's size whatever fonts the device has",
    ),
    (
        "",
        ".two-sided-face > *",
        Want::Has("-webkit-backface-visibility: hidden;"),
        "WebKit showed a printing's hidden face mirrored mid-turn: a face's child on its own layer hides its back itself",
    ),
    (
        "",
        ".flippable-card-wrapper :is(div.flip-face, .two-sided-face) > img.card-image-ghost + img.img-pending",
        Want::Has("position: absolute;"),
        "e909b8470: a loading image lies over its ghost, which holds the card's box",
    ),
    (
        "",
        ".flippable-card-wrapper :is(div.flip-face, .two-sided-face) > img.card-image-ghost.covered",
        Want::Has("position: absolute;"),
        "e909b8470: a loading image lies over its ghost, which holds the card's box",
    ),
    (
        "",
        ".flippable-card-wrapper :is(div.flip-face, .two-sided-face) > img.card-image-ghost + img.img-pending",
        Want::Has("inset: 0;"),
        "e909b8470: the image and the covered ghost fill the other's box",
    ),
    (
        "",
        ".flippable-card-wrapper :is(div.flip-face, .two-sided-face) > img.card-image-ghost.covered",
        Want::Has("inset: 0;"),
        "e909b8470: the image and the covered ghost fill the other's box",
    ),
    (
        "",
        ".flippable-card-wrapper :is(div.flip-face, .two-sided-face) > img.card-image-ghost + img.img-pending",
        Want::Has("width: 100%;"),
        "e909b8470: the image and the covered ghost fill the other's box",
    ),
    (
        "",
        ".flippable-card-wrapper :is(div.flip-face, .two-sided-face) > img.card-image-ghost.covered",
        Want::Has("width: 100%;"),
        "e909b8470: the image and the covered ghost fill the other's box",
    ),
    (
        "",
        ".flippable-card-wrapper :is(div.flip-face, .two-sided-face) > img.card-image-ghost + img.img-pending",
        Want::Has("height: 100%;"),
        "e909b8470: the image and the covered ghost fill the other's box",
    ),
    (
        "",
        ".flippable-card-wrapper :is(div.flip-face, .two-sided-face) > img.card-image-ghost.covered",
        Want::Has("height: 100%;"),
        "e909b8470: the image and the covered ghost fill the other's box",
    ),
    (
        "",
        ".flippable-card-wrapper :is(div.flip-face, .two-sided-face) > img.card-image-ghost + img.img-loaded",
        Want::Has("position: relative;"),
        "e909b8470: a loaded image paints over its ghost and takes the box",
    ),
    (
        "",
        ".swipe-stack-card .flippable-card-wrapper .flip-face img.card-image-ghost.covered",
        Want::Has("height: auto;"),
        "a swipe card's ghost keeps the image's box while the image eases in, though the face is shorter",
    ),
    (
        "",
        ".swipe-stack-card .flippable-card-wrapper .flip-face img.card-image-ghost.covered",
        Want::Has("margin-block: auto;"),
        "a swipe card's ghost keeps the image's box while the image eases in, though the face is shorter",
    ),
    (
        "",
        ":is(.web-commanders-list, .commanders-lists) .home-section-head:has(> .more-menu.nav-dropdown-open)",
        Want::Has("z-index: 240;"),
        "a sticky head keeps its menu's click-away layer inside it, so the head goes over the dock while the menu is open",
    ),
    (
        "",
        ".flippable-card-wrapper img.card-image-ghost.covered",
        Want::Has("card-image-ghost-gone 0s var(--image-ready-ms) forwards;"),
        "a covered ghost goes once its image has eased in: left there, its paused fade kept two layers a card, more than Android draws for a swipe pile",
    ),
    (
        "",
        ".flippable-card-wrapper img.card-image-ghost.covered",
        Want::Lacks("transition"),
        "QW428: a card its stack hides until its image is in has no shown ghost for a transition to start from, so the ghost went as the image began to ease in",
    ),
    (
        REDUCED,
        ".flippable-card-wrapper img.card-image-ghost.covered",
        Want::Has("visibility: hidden;"),
        "reduced motion: a covered ghost goes at once, as its image shows at once",
    ),
    (
        REDUCED,
        ".flippable-card-wrapper img.card-image-ghost",
        Want::Has("animation: none;"),
        "reduced motion: a loading image's ghost holds still",
    ),
    (
        MOTION_OK,
        ".deck-head-deal:not(.dealt) .deck-head-card::before",
        Want::Has("background-color: color-mix(in srgb, var(--text-primary) 10%, transparent);"),
        "a featured card's place keeps its gray until the card has dealt in, never empty while its image loads",
    ),
    (
        MOTION_OK,
        ".deck-head-deal:not(.dealt) .deck-head-card::before",
        Want::Has("aspect-ratio: 488 / 680;"),
        "a featured card's gray is the card's own box",
    ),
    (
        "",
        ".card-list-results > .card-list-dealt",
        Want::Has(
            "animation: card-list-fade var(--enter-duration) var(--ease-enter) calc(min(var(--deal-n), 15) * 30ms) backwards;",
        ),
        "reduced motion: a results page's next page only fades in",
    ),
    (
        MOTION_OK,
        ".card-list-results > .card-list-dealt",
        Want::Has("animation-name: card-list-deal;"),
        "reduced motion: the cards deal up only where motion is welcome",
    ),
];

const FILTER_ROWS: &[Row] = &[
    (
        "",
        ".match-btn",
        Want::Has("animation: search-float-in 0.25s ease-out backwards;"),
        "917e5bdc6: the entry lets go of its transform, so a hover lift shows",
    ),
    (
        "",
        ".chip-remove:focus-visible",
        Want::Has("outline: 2px solid var(--accent-primary);"),
        "focus ring: the unset x button rings on keyboard focus",
    ),
    (
        "",
        ".chip-remove:focus-visible",
        Want::Has("outline-offset: 2px;"),
        "focus ring",
    ),
    (
        "",
        ".clear-x:focus-visible",
        Want::Has("outline: 2px solid var(--accent-primary);"),
        "focus ring: a clear rings on keyboard focus",
    ),
    (
        "",
        ".clear-x:focus-visible",
        Want::Has("outline-offset: 2px;"),
        "focus ring",
    ),
    (
        "",
        ".accordion-trigger:focus-visible",
        Want::Has("outline: 2px solid var(--accent-primary);"),
        "focus ring: an accordion trigger rings on keyboard focus",
    ),
    (
        "",
        ".accordion-trigger:focus-visible",
        Want::Has("outline-offset: 2px;"),
        "focus ring",
    ),
    (
        "",
        ":not(.tag-chip) > .input-clear-btn.clear-x",
        Want::Has("width: var(--clear-size)"),
        "47228cd68: a label row's clear has a fixed width",
    ),
    (
        "",
        ".label-row > .clear-x",
        Want::Has("margin-right: calc(-1 * (var(--clear-size) + var(--space-1) + var(--space-1)))"),
        "47228cd68: and gives the row that width back, so the label never moves",
    ),
    (
        "",
        ".label-row > .label-chip-folded",
        Want::Has("max-width: 0"),
        "e89839e9a: a pick chip folds instead of jumping the label",
    ),
    (
        "",
        ".label-row > .label-chip",
        Want::Has("transition: all var(--enter-duration) var(--ease-enter)"),
        "e89839e9a: and eases open",
    ),
    (
        "",
        ":not(.tag-chip) > .input-clear-btn.clear-x",
        Want::Has("--clear-size: var(--button-h, 2.25rem);"),
        "Control corners: a label's clear is the standard button height",
    ),
    (
        "",
        ":not(.tag-chip) > .input-clear-btn.clear-x",
        Want::Lacks("--chip-radius"),
        "Control corners: so it keeps the standard corner, never one scaled down",
    ),
    (
        "@media (max-width: 59.99rem) {",
        ".sheet-form-drawer > .bottom-sheet.drawer-every-width *",
        Want::Has("touch-action: pan-y;"),
        "eec4e11be (466): a phone's drawer pulls from anywhere, its scrollers included",
    ),
    (
        "",
        ".bottom-sheet.drawer-edge-jump",
        Want::Has("transition: none !important;"),
        "ca11f33bf (481): a closed drawer changing edge jumps instead of sweeping the page",
    ),
];

const BASE_ROWS: &[Row] = &[
    (
        "@media (hover: hover) {\n    .tag-field:hover",
        ".tag-field:hover {",
        Want::Has("var(--gray-rest)"),
        "Edit and Create deck's Deck tags and Oracle tags boxes lighten under a mouse",
    ),
    (
        "",
        ".app-nav-logout {",
        Want::Has("background: none;"),
        "Log out is plain text, in the bar and the drawer",
    ),
    (
        "",
        ".screen",
        Want::Has("background-color: var(--bg-primary);"),
        "a screen stacked over another hides it with the page color",
    ),
    (
        "",
        ".card-page-image",
        Want::Has("margin-block: auto;"),
        "the card centers in the room under the title, never over it",
    ),
    (
        "",
        ":is(.card-page, .web-scroll-screen:has(> .web-card-page)) > .screen-title",
        Want::Has("min-height: var(--card-title-h);"),
        "a card's two-line name lands without moving the card",
    ),
    (
        COARSE,
        ":is(button, [role=\"button\"], .chip, .chip-xs, a.nav-cta, a.panel-action, a.nav-brand, \
         .card-search-label)::after",
        Want::Has("width: max(100%, 44px);"),
        "tap target: every button, chip and the card search's glass takes a 44px tap box",
    ),
    (
        COARSE,
        ":is(button, [role=\"button\"], .chip, .chip-xs, a.nav-cta, a.panel-action, a.nav-brand, \
         .card-search-label)::after",
        Want::Has("height: max(100%, 44px);"),
        "tap target: 44px tall",
    ),
    (
        "",
        ".dock-count-ghost > .skeleton-bar",
        Want::Has("width: 6ch;"),
        "aa224f7c3: the loading dock holds the count's width, so it lands at its size",
    ),
    (
        "",
        ".header-title-text",
        Want::Has("text-overflow: ellipsis;"),
        "a long section title in the header ends in an ellipsis and never pushes the buttons",
    ),
    (
        "",
        ".header-title > .info-button",
        Want::Has("flex: none;"),
        "the header title's ? keeps its size beside a long title",
    ),
    (
        "",
        ".nav-wrapper nav > .nav-persistent:has(> .header-title)",
        Want::Has("grid-column: 2;"),
        "the header title takes the middle column even where the left corner is empty",
    ),
];

/// The selector that leaves a swipe pile undrawn under a phone's Printings drawer at rest.
const PILE_UNDER_PRINTINGS: &str = "body:has(.bottom-sheet:is(.app-printing-sheet, .web-printing-sheet).show:not(.sheet-dragging-right, .sheet-dragging-left)) .swipe-stack";

const PILE_ROWS: &[Row] = &[
    (
        "@media (max-width: 59.99rem) {",
        PILE_UNDER_PRINTINGS,
        Want::Has("visibility: hidden;"),
        "QW496: a pile drawn under a phone's Printings left that drawer half drawn on Android",
    ),
    (
        "@media (max-width: 59.99rem) {",
        PILE_UNDER_PRINTINGS,
        Want::Has("transition: visibility 0s linear 240ms;"),
        "the pile stays while the drawer slides in, and is back in the first frame of a close",
    ),
];

#[test]
fn a_pile_is_not_drawn_under_a_phone_s_printings() {
    sheet_rows::check(
        "screens-a.css",
        include_str!("../assets/screens/screens-a.css"),
        PILE_ROWS,
    );
}

/// The selector that leaves the cards under a swipe pile's top one undrawn behind a phone's Card
/// details.
const CARDS_UNDER_DETAILS: &str = "body:has(.bottom-sheet.card-details-drawer.show) .swipe-stack-card:not(.top, .swipe-stack-exiting, .swipe-stack-ghost-card)";

const DETAILS_ROWS: &[Row] = &[
    (
        "@media (max-width: 59.99rem) {",
        CARDS_UNDER_DETAILS,
        Want::Has("visibility: hidden;"),
        "QW501: a whole pile drawn under Card details dropped pieces of the drawer on Android as \
         Printings left it",
    ),
    (
        "@media (max-width: 59.99rem) {",
        CARDS_UNDER_DETAILS,
        Want::Has("transition: visibility 0s linear 240ms;"),
        "the cards go once the drawer is in",
    ),
];

#[test]
fn only_the_top_card_is_drawn_under_a_phone_s_card_details() {
    sheet_rows::check(
        "screens-a.css",
        include_str!("../assets/screens/screens-a.css"),
        DETAILS_ROWS,
    );
}

const SCREENS_A_ROWS: &[Row] = &[
    (
        "",
        ".swipe-stack.ghost-held .card-flip-button",
        Want::Has("display: none;"),
        "de8b05f19: no Flip or Meld paints its layer over a held ghost or a hidden card",
    ),
    (
        "",
        ".swipe-reveal.revealing .card-flip-button",
        Want::Has("display: none;"),
        "de8b05f19: no Flip or Meld paints its layer over a held ghost or a hidden card",
    ),
    (
        "",
        ".swipe-reveal > .swipe-stack .card-flip-button",
        Want::Has("animation: none;"),
        "de8b05f19: where the stack shows images without a fade, its buttons show without one",
    ),
    (
        "",
        ".card-ghost-note",
        Want::Has("line-height: 1.6;"),
        "a89bb8782: a wrapped ghost note keeps its lines apart over the wrapper's line-height 0",
    ),
    (
        "",
        ".swipe-stack-card.top > *",
        Want::Has("pointer-events: auto;"),
        "0e10ef45d: only the card takes the pointer, so the gutters and the screen's left edge \
         stay the page's",
    ),
    (
        "",
        ".dynamic-swipe > .swipe-stack-card.top",
        Want::Lacks("touch-action"),
        "0e10ef45d: the card's box leaves the system's back swipe alone",
    ),
    (
        "",
        ".dynamic-swipe > .swipe-stack-card.top > *",
        Want::Has("touch-action: none;"),
        "0e10ef45d: a drag on the card itself is the swipe's",
    ),
];

const SCREENS_B_ROWS: &[Row] = &[
    (
        MOTION_OK,
        ".deck-featured.dealing .deck-featured-card::before",
        Want::Has("background-color: var(--border-muted);"),
        "a strip card's place keeps its gray until the card has landed, never empty between the loading strip and the deal",
    ),
    (
        MOTION_OK,
        ".deck-featured.dealing .deck-featured-card::before",
        Want::Has("aspect-ratio: 5 / 7;"),
        "a strip card's gray is the loading strip's own box",
    ),
    (
        "",
        ".changelog-screen",
        Want::Has("max-width: var(--reading-max);"),
        "Privacy and About read in the reading column",
    ),
    (
        "",
        ".deck-featured-label > .card-flip-button",
        Want::Has("z-index: 1;"),
        "a phone's tap on a strip card's Flip opened the card: its tap box lay over the button",
    ),
    (
        "",
        ".settings-row-muted > .settings-row-label",
        Want::Lacks("pointer-events"),
        "710f1eb65: a grayed row's ? still opens its hint",
    ),
    (
        "",
        ".settings-row-muted > .settings-row-chips",
        Want::Lacks("pointer-events"),
        "710f1eb65: a grayed row's chips are disabled buttons, so they refuse taps themselves and need no pointer-events block",
    ),
    (
        "",
        ".deck-featured-card:focus-visible .deck-featured-image",
        Want::Has("outline: 2px solid var(--accent-primary);"),
        "focus ring: a featured card in the phone strip rings its image",
    ),
    (
        "",
        ".deck-featured-card:focus-visible .deck-featured-image",
        Want::Has("outline-offset: 2px;"),
        "focus ring: offset as a stack card's ring is",
    ),
    (
        "",
        ".popout-source",
        Want::Has("transition: none;"),
        "e63be0437: the source chip hides at once instead of showing through the popout",
    ),
    (
        "",
        ".send-to-body > .panel-body",
        Want::Has("scrollbar-gutter: stable both-edges;"),
        "c7a3d7d6a: Send to's decks hold still when the scrollbar shows",
    ),
];

#[test]
fn magic_css_guards() {
    sheet_rows::check("magic.css", components::MAGIC_CSS, MAGIC_ROWS);
}

#[test]
fn filter_css_guards() {
    sheet_rows::check(
        "filter.css",
        include_str!("../assets/filter.css"),
        FILTER_ROWS,
    );
}

#[test]
fn base_css_guards() {
    sheet_rows::check(
        "screens/base.css",
        include_str!("../assets/screens/base.css"),
        BASE_ROWS,
    );
}

#[test]
fn screens_a_css_guards() {
    sheet_rows::check(
        "screens/screens-a.css",
        include_str!("../assets/screens/screens-a.css"),
        SCREENS_A_ROWS,
    );
}

/// Android's web view 113 mixes `currentColor` inside `color` to a clear color, so the text is
/// gone (QW497). Backgrounds, borders and shadows mix it as they should.
#[test]
fn no_text_color_is_mixed_from_current_color() {
    for (sheet, css) in [
        ("components", components::COMPONENTS_CSS),
        ("magic", components::MAGIC_CSS),
        ("app", components::APP_CSS),
        ("screens", components::SCREENS_CSS),
        ("filter", components::FILTER_CSS),
        ("deck page", components::DECK_PAGE_CSS),
    ] {
        for declaration in css.split([';', '{', '}']) {
            let (_, declaration) = declaration.rsplit_once("*/").unwrap_or(("", declaration));
            let Some(value) = declaration.trim().strip_prefix("color:") else {
                continue;
            };
            assert!(
                !(value.contains("color-mix") && value.contains("currentColor")),
                "{sheet}: `color:{value}` draws no text on an older Android web view"
            );
        }
    }
}

#[test]
fn screens_b_css_guards() {
    sheet_rows::check(
        "screens/screens-b.css",
        include_str!("../assets/screens/screens-b.css"),
        SCREENS_B_ROWS,
    );
}

/// While card results load, their one row of ghosts leaves a window's room under it.
const RESULTS_GHOST_ROWS: &[Row] = &[(
    "",
    ".deck-stacks.card-list-results.card-list-ghost:not(.card-list-ghost-counted)",
    Want::Has("margin-bottom: 100dvh;"),
    "the footer stays under the window while a set's cards or a search load, so the dock over it never jumps",
)];

#[test]
fn a_loading_grid_keeps_the_footer_under_the_window() {
    sheet_rows::check(
        "magic.css",
        include_str!("../assets/magic.css"),
        RESULTS_GHOST_ROWS,
    );
}

/// The rule, at every window width, that undoes the shared container on Activity's panels.
const ACTIVITY_PANELS: &str =
    "\n:is(.app-activity, .web-activity) :has(> .tag-data-table) {\n    container-type: normal;\n}";

/// The boxes round Activity's tables, as a selector names them.
const ACTIVITY_BOXES: [&str; 6] = [
    "tag-data-table)",
    "outcome-table)",
    ".activity-rates",
    ".web-column",
    ".web-activity",
    ".app-activity",
];

/// Safari's first layout gives a new size container no height, which pulls a page at its end up.
#[test]
fn activity_s_panels_are_never_size_containers() {
    let magic = include_str!("../assets/magic.css");
    assert!(
        magic.contains(ACTIVITY_PANELS),
        "magic.css: Activity's panels are containers at some width"
    );
    for (sheet, css) in [
        ("magic.css", magic),
        (
            "screens-b.css",
            include_str!("../assets/screens/screens-b.css"),
        ),
        ("web.css", include_str!("../../zwiper-web/assets/web.css")),
    ] {
        for (head, body) in css.split('}').filter_map(|rule| rule.rsplit_once('{')) {
            let selector = head.rsplit(['{', '/']).next().unwrap_or(head).trim();
            let sized = body
                .lines()
                .map(str::trim)
                .any(|line| line.starts_with("container") && line.contains("size"));
            let shared = selector == ":where(:has(> .tag-data-table))";
            assert!(
                !sized || shared || !ACTIVITY_BOXES.iter().any(|name| selector.contains(name)),
                "{sheet}: `{selector}` makes a box round Activity's tables a size container"
            );
        }
    }
}

/// A guide's topic tags.
const GUIDE_TAG_ROWS: &[Row] = &[
    (
        "",
        ":is(.guide-tags, .guide-title-tags) .tag {",
        Want::Has("--tone: var(--text-primary);"),
        "a guide's tags are plain gray chips",
    ),
    (
        "",
        ":is(.guide-tags, .guide-title-tags) .tag {",
        Want::Has("    color: var(--text-primary);"),
        "in the text color, on the tags that are links too",
    ),
];

#[test]
fn a_guide_s_tags_are_plain_gray() {
    sheet_rows::check(
        "guides.css",
        include_str!("../assets/guides.css"),
        GUIDE_TAG_ROWS,
    );
}

/// A set's and a search's cards, and Home's columns.
const EDGE_ROWS: &[Row] = &[
    (
        "",
        ".deck-stacks.card-list-results",
        Want::Has("justify-content: space-between;"),
        "the cards start under the title and end at the page's right edge",
    ),
    (
        "",
        ".deck-stacks.card-list-results",
        Want::Has("repeat(auto-fill,"),
        "a few results keep to the columns from the left",
    ),
    (
        "@media (min-width: 700px) {",
        ".home-page:has(> .home-head > .home-colors):has(> .home-split > .home-week) > :is(.home-head, .home-split)",
        Want::Has("grid-template-columns: subgrid;"),
        "Home's Playstyle and This week share one left edge",
    ),
];

#[test]
fn a_card_grid_and_home_s_columns_keep_the_page_s_edges() {
    sheet_rows::check("magic.css", include_str!("../assets/magic.css"), EDGE_ROWS);
}

/// Names in the text color.
const PLAIN_NAME_ROWS: &[Row] = &[(
    "",
    ".card-details-panel .panel-title",
    Want::Has("color: var(--text-primary);"),
    "a card page's name is a title",
)];

#[test]
fn a_card_s_name_is_in_the_text_color() {
    sheet_rows::check(
        "magic.css",
        include_str!("../assets/magic.css"),
        PLAIN_NAME_ROWS,
    );
}

/// A guide's text: its paragraphs stand apart.
const GUIDE_GAP_ROWS: &[Row] = &[(
    "",
    ".guide-content .guide-p + .guide-p",
    Want::Has("margin-top: var(--space-3);"),
    "two paragraphs in a row have 12px between them, as About's do",
)];

#[test]
fn a_guide_s_paragraphs_stand_apart() {
    sheet_rows::check(
        "guides.css",
        include_str!("../assets/guides.css"),
        GUIDE_GAP_ROWS,
    );
}

/// A guide's text, its related links and the index's summaries read at the body size.
const GUIDE_SIZE_ROWS: &[Row] = &[
    (
        "",
        ".guide-content .guide-p",
        Want::Has("font-size: 0.875rem;"),
        "a guide's paragraphs are 14px",
    ),
    (
        "",
        ".guide-content .guide-steps",
        Want::Has("font-size: 0.875rem;"),
        "a guide's steps are 14px",
    ),
    (
        "",
        ".guide-content .guide-bullets",
        Want::Has("font-size: 0.875rem;"),
        "a guide's bullets are 14px",
    ),
    (
        "",
        ".guide-content .guide-swipe",
        Want::Has("font-size: 0.875rem;"),
        "a guide's swipe lines are 14px",
    ),
    (
        "",
        ".guide-related-link",
        Want::Has("font-size: 0.875rem;"),
        "a guide's related links are 14px",
    ),
    (
        "",
        ".guide-card .card-summary",
        Want::Has("font-size: 0.875rem;"),
        "the index's summaries are 14px",
    ),
];

#[test]
fn a_guide_reads_at_the_body_size() {
    sheet_rows::check(
        "guides.css",
        include_str!("../assets/guides.css"),
        GUIDE_SIZE_ROWS,
    );
}

#[test]
fn a_guide_s_swipe_lines_keep_their_dots() {
    let sheet = include_str!("../assets/guides.css");
    assert!(
        !sheet.contains("list-style: none"),
        "every list in a guide has the round dots"
    );
}
