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

/// The narrow Home panel's container query.
const NARROW_PANEL: &str = "@container (max-width: 36rem) {";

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
        ".card-search-chip",
        Want::Has("animation: card-search-chip-in 0.25s ease-out backwards;"),
        "917e5bdc6: the entry lets go of its transform, so a hover lift shows",
    ),
    (
        "",
        ".card-search .card-search-input:focus",
        Want::Has("border-color: var(--accent-primary);"),
        "focus ring: a focused search box shows the input outline",
    ),
    (
        NARROW_PANEL,
        ".home-flavor.home-decks > .settings-list-header.home-decks-header-create",
        Want::Has("flex-wrap: wrap;"),
        "9355ca95c: a narrow Decks header wraps so its title never clips",
    ),
    (
        NARROW_PANEL,
        ".home-flavor.home-decks > .settings-list-header.home-decks-header-create",
        Want::Has("padding-right: var(--space-4);"),
        "9355ca95c: no room reserved for buttons that sit in the flow",
    ),
    (
        NARROW_PANEL,
        ".home-decks > .home-decks-header-create > .home-panel-header-action",
        Want::Has("position: static;"),
        "9355ca95c: the buttons sit in the flow",
    ),
    (
        NARROW_PANEL,
        ".home-decks > .home-decks-header-create > .home-panel-header-action",
        Want::Has("margin-left: auto;"),
        "9355ca95c: the buttons keep the right end",
    ),
    (
        "",
        ".deck-head-card-image:focus-visible img",
        Want::Has("outline: 2px solid var(--accent-primary);"),
        "focus ring: a featured card in the wide head rings its image",
    ),
    (
        "",
        ".deck-head-card-image:focus-visible img",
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
        "",
        ".home-panel-header-action",
        Want::Lacks("transform"),
        "4d0c8515c: a half-height translate smears the buttons' borders on a 1x screen",
    ),
    (
        "",
        ".home-panel-header-action",
        Want::Has("align-items: center;"),
        "4d0c8515c: the box spans the header and centers on whole pixels",
    ),
    (
        "",
        ".home-panel-header-action",
        Want::Has("top: 0;"),
        "4d0c8515c: the box spans the header",
    ),
    (
        "",
        ".home-panel-header-action",
        Want::Has("bottom: 0;"),
        "4d0c8515c: the box spans the header",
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
        ".tag-data-table tbody th::before",
        Want::Has("width: 6.25rem;"),
        "966dbd852: the tag column keeps a floor in a narrow panel",
    ),
    (
        "",
        ".tag-data-table tbody th .chip",
        Want::Has("overflow-wrap: anywhere;"),
        "966dbd852: only a word too long for the cell breaks, so the table never overflows",
    ),
    (
        PHONE_CARD_ACTIONS,
        ".card-action-btn",
        Want::Has("min-height: 2rem;"),
        "tap target: a phone's card action stands 2rem high",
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
        Want::Has("inset: calc(-1 * var(--space-1) - 1px);"),
        "tap target: each action reaches half the gap past its edges",
    ),
    (
        PHONE_CARD_ACTIONS,
        ".card-action-row",
        Want::Has("gap: var(--space-2);"),
        "tap target: two 4px reaches meet in an 8px gap",
    ),
    (
        PHONE_CARD_ACTIONS,
        ".card-action-row:last-child",
        Want::Has("margin-bottom: var(--space-1);"),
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
        Want::Has("color: var(--ink-color-star, var(--color-star));"),
        "text contrast: the pressed star reads in the star's ink",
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
        REDUCED,
        ".flippable-card-wrapper img.card-image-ghost",
        Want::Has("animation: none;"),
        "reduced motion: a loading image's ghost holds still",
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
        COARSE,
        ".input-compact",
        Want::Has("font-size: 1rem;"),
        "input zoom: a compact field reads at 16px on a touch screen",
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
        ".input-clear-wrap:has(> #quick-add, > #commander-maybeboard-search) > .input-clear-btn",
        Want::Has("width: var(--clear-size);"),
        "4f84a1c21: the x keeps its room, so Quick add holds its width when it appears",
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
        "",
        ".search-float-flow > .search-float-results",
        Want::Has("position: static;"),
        "e5e4275cc (589): the command zone's typeahead sits in the flow and covers no label",
    ),
    (
        "",
        ".search-float-anchor.search-float-flow",
        Want::Has("height: auto;"),
        "e5e4275cc (589): its anchor takes the results' height, pushing the rows below down",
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
];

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
        "",
        ".deck-featured-label > .card-flip-button",
        Want::Has("z-index: 1;"),
        "a phone's tap on a strip card's Flip opened the card: its tap box lay over the button",
    ),
    (
        "",
        ".settings-row-muted > :is(.settings-row-label, .settings-row-chips)",
        Want::Lacks("pointer-events"),
        "710f1eb65: a grayed row's ? still opens its hint",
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

#[test]
fn screens_b_css_guards() {
    sheet_rows::check(
        "screens/screens-b.css",
        include_str!("../assets/screens/screens-b.css"),
        SCREENS_B_ROWS,
    );
}

/// The reading column alone.
const TOKEN: &str = "max-width: var(--reading-max);";

/// The web app's wide block.
const WIDE: &str = "@media (min-width: 900px) {";

/// The shared reading column, with the side padding of a column on the page title's edge.
const COLUMN: &str = "max-width: calc(var(--reading-max) + 2 * var(--space-5));";

/// The privacy policy and About below the web's wide layout, and the app's privacy policy.
const APP_TEXT_ROWS: &[Row] = &[
    ("", ".privacy-content", Want::Has(TOKEN), "Privacy"),
    ("", ".changelog-screen", Want::Has(TOKEN), "About"),
];

/// The web app's text pages on a wide window: the privacy policy, About and the guides.
const WEB_TEXT_ROWS: &[Row] = &[
    (WIDE, ".privacy-content", Want::Has(COLUMN), "Privacy"),
    (WIDE, ".changelog-screen", Want::Has(COLUMN), "About"),
    (WIDE, ".web-guides", Want::Has(COLUMN), "the guides"),
];

/// zwipe.net's text pages: the feed pages, then the guides and the changelog.
const SITE_TEXT_ROWS: &[Row] = &[
    ("", ".feed", Want::Has(TOKEN), "feed pages"),
    (
        "",
        SITE_TEXT_PAGE,
        Want::Has(COLUMN),
        "guides and changelog",
    ),
];

/// zwipe.net's guide and changelog pages.
const SITE_TEXT_PAGE: &str = ".page:has(.guide-index-head, .guide-content, .changelog)";

/// The classes that set a text page's column.
const TEXT_PAGES: &[&str] = &[
    ".privacy-content",
    ".privacy-section",
    ".changelog-screen",
    ".changelog",
    ".web-guides",
    ".guide-content",
    ".feed",
];

/// Whether `selector` names `class` itself, not a longer class that starts with it.
fn names(selector: &str, class: &str) -> bool {
    selector.match_indices(class).any(|(at, _)| {
        let next = selector
            .get(at.saturating_add(class.len())..)
            .and_then(|r| r.chars().next());
        next.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-'))
    })
}

#[test]
fn every_text_page_reads_in_the_one_reading_column() {
    let web = include_str!("../../zwiper-web/assets/web.css");
    let site = include_str!("../../zite/assets/style.css");
    let sheets = [
        components::MAGIC_CSS,
        components::GUIDES_CSS,
        components::SCREENS_CSS,
        web,
        site,
    ];
    let defined: usize = sheets
        .iter()
        .map(|css| css.matches("--reading-max:").count())
        .sum();
    assert_eq!(defined, 1, "one reading column token");
    assert!(components::MAGIC_CSS.contains("    --reading-max: 60rem;\n"));
    sheet_rows::check("screens", components::SCREENS_CSS, APP_TEXT_ROWS);
    sheet_rows::check("web.css", web, WEB_TEXT_ROWS);
    sheet_rows::check("zite style.css", site, SITE_TEXT_ROWS);
    for (selector, body) in sheets
        .iter()
        .flat_map(|css| css.split('}'))
        .filter_map(|r| r.rsplit_once('{'))
    {
        if TEXT_PAGES.iter().any(|class| names(selector, class)) {
            for line in body.lines().filter(|line| line.contains("max-width")) {
                assert!(
                    line.contains("--reading-max"),
                    "`{}` sets its own width: {line}",
                    selector.trim()
                );
            }
        }
    }
}
