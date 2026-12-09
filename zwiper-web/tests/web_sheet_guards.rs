//! Declarations in the web app's sheet, its swipe screens' sheet and the kit sheets it leans on
//! that guard a fixed bug or an accessibility rule. Each sheet has one table of rows, and one
//! test checks every row of it.

#[path = "../../components/tests/support/sheet_rows.rs"]
mod sheet_rows;

use sheet_rows::{Row, Want};

/// The wide layout's blocks.
const WIDE: &str = "@media (min-width: 900px) {";

/// The blocks for the widest window, where the deck grid takes two columns.
const WIDEST: &str = "@media (min-width: 1400px) {";

/// Every block below the fold, where the header floats over the scrolling screens.
const FOLDED: &str = "@media (max-width: 1239px) {";

/// The phone layout's blocks, where the columns stack.
const NARROW: &str = "@media (max-width: 899px) {";

/// Every `@media` block.
const ANY_MEDIA: &str = "@media (";

/// The block that draws the footer's strip under the scroll bar and ties a dock to its
/// footer's scroll.
const FOOTER_TIMELINE: &str = "@supports (animation-timeline: view()) {";

/// The cards the pointer passes through in keyboard mode, and everything inside them.
const KEYBOARD_CARDS: &str = concat!(
    ":root.keyboard-nav :is(.card-stack, .card-stack-slot, .card-row, .web-card-row, ",
    ".web-deck-row, .deck-head-card-image, .deck-featured-card, .floatable) *",
);

/// The panel lift's shadow selector, which leaves a popout's card alone.
const LIFT_SHADOW: &str = concat!(
    ".web-main :is(.panel-card, .home-flavor, .web-form-panel, .web-section, .settings-list, ",
    ".deck-fold, .card-group:not(.deck-group)):hover:not(:is(.screen .screen, .bottom-sheet, ",
    ".alert-dialog, .web-swipe-details, .web-examples-details, .popout) *)",
);

/// The panel lift's rise selector, which leaves a popout's card alone.
const LIFT_RISE: &str = concat!(
    ".web-main :is(.panel-card, .home-flavor, .web-form-panel, .web-section, .settings-list, ",
    ".deck-fold, .card-group:not(.deck-group)):hover:not(:is(.screen .screen, .bottom-sheet, ",
    ".alert-dialog, .web-swipe-details, .web-examples-details, .popout) *)",
    ":not(:has(.card-row, .bottom-sheet, .screen, .image-preview-container, .action-dock, ",
    ".heat-grid, .grid-cells, .swipe-bottom-row)):not(:has(:is(.panel-card, .home-flavor, ",
    ".web-form-panel, .web-section, .settings-list, .deck-fold, .card-group):hover))",
);

/// The bottom gap the swipe screens' docks keep, alone or in the bottom row.
const DOCK_GAP: &str = "calc(env(safe-area-inset-bottom, 0px) / 2 + var(--space-2));";

const WEB_ROWS: &[Row] = &[
    (
        WIDE,
        ".web-examples-body",
        Want::Has("padding-right: calc(var(--web-dock-panel-width) + 2rem);"),
        "ui-port: the card centers in the room the always-open details drawer leaves",
    ),
    (
        WIDE,
        ".web-swipe-select-body",
        Want::Has("padding-right: calc(var(--web-dock-panel-width) + 2rem);"),
        "ui-port: the card centers in the room the always-open details drawer leaves",
    ),
    (
        WIDE,
        ".screen-content.card-swipe.web-swipe-select-body",
        Want::Has("overflow: visible;"),
        "9914b0135 (351): a skipped or picked commander flies past the body's edge",
    ),
    (
        "",
        ".swipe-select-screen.web-swipe-select",
        Want::Has("overflow-x: hidden;"),
        "9914b0135 (351): the screen clips the flying card at the window",
    ),
    (
        "",
        ".swipe-select-screen.web-swipe-select",
        Want::Has("overflow-y: auto;"),
        "9914b0135 (351): and still scrolls down to its footer",
    ),
    (
        "",
        ".alert-dialog-description > .password-input-wrapper",
        Want::Has("max-width: var(--web-field-max);"),
        "acf550f79 (502): Delete account's password field takes a field's width, not the dialog's",
    ),
    (
        "",
        ":root",
        Want::Has("--sheet-drawer-floor: var(--web-footer-lift, 0px);"),
        "aeda394a4 (316): a drawer stops at the footer's top instead of covering it",
    ),
    (
        "",
        ".web-scroll-screen:has(.under-layer) > .web-site-footer",
        Want::Has("visibility: hidden;"),
        "5c6f8b522 (697): a covered screen's footer never drives the footer lift",
    ),
    (
        FOOTER_TIMELINE,
        ".web-main::before",
        Want::Has("top: 100vh;"),
        "f5850d5ff: the footer's paint reaches the window's edge under the scroll bar",
    ),
    (
        FOOTER_TIMELINE,
        ".web-main::before",
        Want::Has("background-color: var(--bg-primary);"),
        "f5850d5ff: in the footer's fill",
    ),
    (
        FOOTER_TIMELINE,
        ".web-main::before",
        Want::Has("animation-timeline: --site-footer;"),
        "f5850d5ff: rising with the footer",
    ),
    (
        "",
        LIFT_SHADOW,
        Want::Has("box-shadow: var(--shadow-md);"),
        "c7a3d7d6a: a popout's card never lifts under hover out from under the popout's border",
    ),
    (
        "",
        LIFT_RISE,
        Want::Has("transform: translateY(-3px);"),
        "c7a3d7d6a: nor rises",
    ),
    (
        "@media (prefers-reduced-motion: reduce) {",
        ".maybeboard-list .card-list-ghosts ~ .web-card-row > .card-row",
        Want::Has("animation: card-list-ghosts-fade-in"),
        "reduced motion: Show more's rows fade in instead of easing",
    ),
    (
        WIDEST,
        ".deck-group > .collapsible > .collapsible-inner",
        Want::Has("align-items: start;"),
        "1d4c8e613: a one-line deck row beside a taller one keeps its height, no empty band",
    ),
    (
        WIDE,
        ".web-deck-list",
        Want::Has("padding: 0 var(--space-5) var(--space-6);"),
        "74b72e036: Decks starts under the nav where every screen does",
    ),
    (
        WIDE,
        ".web-maybeboard",
        Want::Has("padding: 0 0 var(--space-6);"),
        "74b72e036: the Maybeboard starts under the nav where every screen does",
    ),
    (
        "",
        ".web-dock-pair",
        Want::Has("right: var(--pair-gap);"),
        "a283d6592 (690): the lone dock pair sits the bottom row's gap off the right edge",
    ),
    (
        "",
        ".web-dock-pair",
        Want::Has(DOCK_GAP),
        "a283d6592 (690): the bottom row's gap",
    ),
    (
        ANY_MEDIA,
        ".web-dock-pair",
        Want::Lacks("\n        right:"),
        "a283d6592 (690): no width moves the pair off that edge",
    ),
    (
        "",
        ":root.keyboard-nav *",
        Want::Has("cursor: none !important;"),
        "1c6119687: keyboard mode hides the pointer, so a page scrolling under it lifts nothing",
    ),
    (
        "",
        KEYBOARD_CARDS,
        Want::Has("pointer-events: none !important;"),
        "1c6119687: and the cards let it through until the mouse moves",
    ),
    (
        "",
        ".web-card-stats > *",
        Want::Has("flex-shrink: 0"),
        "1c90f1495: the stats column scrolls, so a fold's last row is never clipped",
    ),
    (
        "",
        ".web-cards-layer",
        Want::Has("timeline-scope: --site-footer;"),
        "5c6f8b522 (697): the Cards layer's dock rises over its own footer, not the Profile's",
    ),
    (
        FOOTER_TIMELINE,
        ".web-cards-layer > .action-dock",
        Want::Has("animation-timeline: --site-footer;"),
        "5c6f8b522 (697): the dock follows the layer's footer",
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
        NARROW,
        ".web-commanders-suggested",
        Want::Has("margin-top: var(--panel-gap);"),
        "dc3aac16a: stacked, Suggested's Show row no longer sits on the Danger zone",
    ),
    (
        FOLDED,
        ".web-scroll-screen",
        Want::Has("scroll-padding-top: calc(var(--app-nav-h) + var(--space-2));"),
        "bfa005f90: a card the cursor scrolls to lands below the floating header",
    ),
    (
        FOLDED,
        ".web-cards-layer",
        Want::Has("padding-top: var(--app-nav-h);"),
        "bfa005f90: the Cards layer keeps the same header height above its content",
    ),
];

/// The kit's screens sheet, whose bottom row the lone dock pair lines up with.
const BASE_ROWS: &[Row] = &[
    (
        "",
        ".swipe-bottom-row",
        Want::Has(DOCK_GAP),
        "a283d6592 (690): the row's gap is the lone pair's",
    ),
    (
        "",
        ".swipe-bottom-row",
        Want::Has("padding: 0 var(--row-gap) 0 var(--space-4);"),
        "a283d6592 (690): the row's dock ends that gap off the right edge",
    ),
];

/// The kit's drawer sheet.
const FILTER_ROWS: &[Row] = &[
    (
        "",
        ".sheet-form-drawer > .bottom-sheet.drawer-every-width",
        Want::Has("+ var(--sheet-drawer-floor, 0px)), 1px);"),
        "aeda394a4 (316): the narrow drawer rises with the footer in view",
    ),
    (
        "",
        ".sheet-form-drawer > .bottom-sheet.drawer-every-width",
        Want::Has("max-height: calc(100dvh - var(--drawer-top) - var(--drawer-bottom));"),
        "aeda394a4 (316): its height stops at the footer's top",
    ),
];

/// The swipe screens' sheet, whose swipe stack rules match the kit's screens sheet.
const SCREENS_ROWS: &[Row] = &[
    (
        "",
        ".swipe-stack.ghost-held > .swipe-stack-card:not(.top, .swipe-stack-exiting, .swipe-stack-ghost-card)",
        Want::Has("visibility: hidden;"),
        "8f9429328 (347): the hold under a ghost spares the card flying off, which stays visible",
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

#[test]
fn the_web_sheets_keep_their_guarded_rules() {
    sheet_rows::check("web.css", include_str!("../assets/web.css"), WEB_ROWS);
    sheet_rows::check(
        "base.css",
        include_str!("../../components/assets/screens/base.css"),
        BASE_ROWS,
    );
    sheet_rows::check(
        "filter.css",
        include_str!("../../components/assets/filter.css"),
        FILTER_ROWS,
    );
    sheet_rows::check(
        "07-screens.css",
        include_str!("../assets/sheets/07-screens.css"),
        SCREENS_ROWS,
    );
}
