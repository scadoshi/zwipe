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

/// The block that draws the footer's strip under the scroll bar and ties a dock to its
/// footer's scroll.
const FOOTER_TIMELINE: &str = "@supports (animation-timeline: view()) {";

/// The cards the pointer passes through in keyboard mode, and everything inside them.
const KEYBOARD_CARDS: &str = concat!(
    ":root.keyboard-nav :is(.card-stack, .card-stack-slot, .card-row, .web-card-row, ",
    ".web-deck-row, .deck-head-card-image, .deck-featured-card, .floatable) *",
);

/// The bottom gap the swipe screens' docks keep, alone or in the bottom row.
const DOCK_GAP: &str = "calc(env(safe-area-inset-bottom, 0px) / 2 + var(--space-2));";

const WEB_ROWS: &[Row] = &[
    (
        FOLDED,
        ".web-shell:has(.web-cards-layer .more-menu.nav-dropdown-open) > .web-app-nav",
        Want::Has("pointer-events: none;"),
        "the header sits over a deck's Cards layer, so a press on it falls to that layer's open menu, which shuts",
    ),
    (
        WIDE,
        ".web-guides",
        Want::Has("max-width: calc(var(--reading-max) + 2 * var(--space-5));"),
        "Privacy, About and the guides read in the reading column on the title's edge",
    ),
    (
        "@media (max-width: 899px) {",
        ".web-card-page",
        Want::Lacks("justify-content"),
        "the phone card page never centers its column over the title",
    ),
    (
        WIDE,
        ".web-swipe-select > .page-header {",
        Want::Has("display: none;"),
        "the nav's back closes the swipe select overlay on a wide window",
    ),
    (
        WIDE,
        ".web-swipe-select-title {",
        Want::Lacks("display: none;"),
        "the swipe select overlay keeps its title and ? on a wide window",
    ),
    (
        NARROW,
        ".web-swipe-select-title {",
        Want::Has("display: none;"),
        "a phone names the swipe select overlay once, in its page header",
    ),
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
        "",
        ".web-shell > .web-app-nav",
        Want::Has("margin-right: var(--scrollbar-w, 0px);"),
        "S89: the header stops at the screens' scrollbar, where the content and footer end",
    ),
    (
        "@media (prefers-reduced-motion: reduce) {",
        ".maybeboard-list .card-list-ghosts ~ .web-card-row > .card-row",
        Want::Has("animation: card-list-ghosts-fade-in"),
        "reduced motion: Show more's rows fade in instead of easing",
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
        "@media (max-width: 59.99rem) {",
        ".sheet-form-drawer > .bottom-sheet.drawer-every-width .sheet-dock",
        Want::Has("position: absolute;"),
        "the narrow drawer's dock sits in its bottom right corner, under the content",
    ),
    (
        "",
        ".sheet-form-drawer > .bottom-sheet:not(.card-filter-sheet):has(> .sheet-dock) > .sheet-content::after",
        Want::Has("height: calc(5rem"),
        "a drawer's last row scrolls clear of its dock",
    ),
];

/// The swipe screens' sheet, whose swipe stack rules match the kit's screens sheet.
const SCREENS_ROWS: &[Row] = &[
    (
        WIDEST,
        ".deck-group > .deck-fold-body > .deck-fold-inner",
        Want::Has("align-items: start;"),
        "1d4c8e613: a one-line deck row beside a taller one keeps its height, no empty band",
    ),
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

/// The nav is the same on every screen: no rule in the web sheet hides the
/// link or icon square of the page on view, at any width.
#[test]
fn the_nav_never_hides_the_page_on_view() {
    let css = include_str!("../assets/web.css");
    let hiding: Vec<&str> = css
        .split('}')
        .filter_map(|rule| rule.rsplit_once('{'))
        .filter(|(selector, body)| {
            (selector.contains("aria-current") || selector.contains(".active"))
                && selector.contains("nav")
                && (body.contains("display: none") || body.contains("visibility: hidden"))
        })
        .map(|(selector, _)| selector.trim())
        .collect();
    assert!(
        hiding.is_empty(),
        "rules hide the current nav entry: {hiding:?}"
    );
}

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

/// A flex item with auto margins shrinks to its content, so a deck page below 900px without a
/// full width centered narrower than the Cards layer and moved the head as the two switched.
const DECK_PAGE_ROWS: &[Row] = &[(
    NARROW,
    ".web-page.deck-page-wide",
    Want::Has("width: 100%;"),
    "the deck page runs the screen's full width below 900px, so its head holds still across Cards and Profile",
)];

#[test]
fn the_deck_page_keeps_its_full_width_below_the_fold() {
    sheet_rows::check("web.css", include_str!("../assets/web.css"), DECK_PAGE_ROWS);
}

/// The kit lays a banner's × over its corner, clear of the words by the banner's right padding.
/// The new version notice ends in a button, which ran under it, so its × is a part of the row.
const NOTICE_ROWS: &[Row] = &[
    (
        "",
        ".new-build-notice .banner",
        Want::Has("flex-direction: row;"),
        "the notice's words, Reload and × are one row",
    ),
    (
        "",
        ".new-build-notice .banner .banner-dismiss",
        Want::Has("position: relative;"),
        "the × holds its own place in the row, never over Reload",
    ),
    (
        "",
        ".new-build-notice .banner .banner-dismiss",
        Want::Has("inset: 0;"),
        "the kit's corner offsets don't move the × out of its place",
    ),
];

#[test]
fn the_new_version_notice_s_close_never_lies_over_its_reload() {
    sheet_rows::check("web.css", include_str!("../assets/web.css"), NOTICE_ROWS);
}

/// The toasts and the new version notice share the bottom left corner. The notice stays where it
/// is and the toasts stand clear of its whole height: a compact row, its padding and a gap.
const NOTICE_TOAST_ROWS: &[Row] = &[
    (
        "",
        "body:has(.new-build-notice .banner) .toast-container",
        Want::Has("var(--corner-gap) + var(--chip-h) + 2 * var(--panel-pad) + var(--space-2)"),
        "a toast stands a gap above the notice, never over its words",
    ),
    (
        "",
        "body:has(.new-build-notice .banner) .toast-container",
        Want::Has("var(--toast-dock-clear, 0px) + var(--keyboard-inset, 0px)"),
        "it still rises over a dock and the keyboard",
    ),
];

#[test]
fn a_toast_stacks_above_the_new_version_notice() {
    sheet_rows::check(
        "web.css",
        include_str!("../assets/web.css"),
        NOTICE_TOAST_ROWS,
    );
}

/// The blocks where the page, not the header, holds each screen's title.
const TITLED: &str = "@media (min-width: 1240px) {";

/// Where each page starts.
const START_ROWS: &[Row] = &[
    (
        TITLED,
        ".web-page.deck-page-wide",
        Want::Has("padding-top: var(--web-own-title-top);"),
        "a deck's name stands as high as every other page's title",
    ),
    (
        WIDE,
        ".web-page.deck-page-wide",
        Want::Has("max-width: none;"),
        "the deck page runs the whole window, so more stacks fit",
    ),
    (
        TITLED,
        ".web-guides.guide-page",
        Want::Has("padding-top: calc(var(--web-own-title-top) - var(--space-1));"),
        "a guide's title stands as high as every other page's",
    ),
    (
        WIDE,
        ".web-main .settings-feed",
        Want::Has("max-width: calc(var(--reading-max) + 2 * var(--space-5));"),
        "Settings and Account take About's narrow width",
    ),
    (
        WIDE,
        ".web-main .deck-form .form-section",
        Want::Has("max-width: calc(var(--reading-max) + 2 * var(--space-5));"),
        "Create and Edit deck take About's narrow width",
    ),
];

#[test]
fn every_page_starts_in_the_same_place() {
    sheet_rows::check("web.css", include_str!("../assets/web.css"), START_ROWS);
}

/// Commanders between a phone and the wide layout.
const COMMANDERS_ROWS: &[Row] = &[(
    "@media (min-width: 480px) and (max-width: 899px) {",
    ".web-commanders",
    Want::Has("width: 100%;"),
    "the loading shapes and an empty Maybeboard are as wide as the rows",
)];

#[test]
fn commanders_is_as_wide_as_the_window_whatever_it_holds() {
    sheet_rows::check(
        "web.css",
        include_str!("../assets/web.css"),
        COMMANDERS_ROWS,
    );
}
