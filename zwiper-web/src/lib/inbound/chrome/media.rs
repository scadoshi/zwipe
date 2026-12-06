//! Whether the window is at least a width, for the few places where a wide
//! window changes what a screen does and not only how it looks.

pub use components::{
    COMPUTER_QUERY, KIT_MODAL_PX, STATS_COLUMN_PX, WIDE_PX, use_computer, use_min_width, use_wide,
};

/// The widest window whose header folds behind the hamburger. The full bar
/// signed in, with the Sets pill and a screen's `?`, needs about 1215px on one
/// row; the fold leaves room past that for a classic 15px scrollbar, so the
/// bar never wraps or clips above it.
pub const NAV_FOLD_MAX_PX: u32 = 1239;

/// The narrowest window with the full header, one past [`NAV_FOLD_MAX_PX`]: from here up a swipe
/// screen shows its title, on the line over its card.
pub const FULL_NAV_PX: u32 = 1240;

/// The kit's nav fold rules under [`NAV_FOLD_MAX_PX`], mounted after its own
/// sheet so the header folds up to that width and not only to 60rem.
pub fn nav_fold_css() -> String {
    format!(
        "@media (max-width: {NAV_FOLD_MAX_PX}px) {{\n{}}}",
        components::NAV_FOLD_CSS
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_header_starts_one_past_the_fold() {
        assert_eq!(Some(FULL_NAV_PX), NAV_FOLD_MAX_PX.checked_add(1));
    }

    const WEB_CSS: &str = include_str!("../../../../assets/web.css");
    const HEADER_HIDE_JS: &str = include_str!("../../../../assets/header_hide.js");

    /// The query right before the first rule for `selector` in web.css.
    fn query_for(selector: &str) -> &'static str {
        let at = WEB_CSS
            .find(&format!("    {selector} {{"))
            .unwrap_or_else(|| panic!("no rule for {selector}"));
        let head = WEB_CSS.get(..at).unwrap();
        let query = head.rfind("@media").unwrap();
        let line = head.get(query..).unwrap();
        line.get(..line.find('{').unwrap()).unwrap().trim()
    }

    #[test]
    fn the_activity_heatmap_scales_to_its_column_once_a_year_nearly_fits() {
        // At 720 the column is 670px and the year's grid 726px: from 640px wide it scales to the
        // column rather than scrolling the last few weeks at a phone's cell size.
        assert_eq!(
            query_for(".web-activity-heat .heat-scroll"),
            "@media (min-width: 640px)"
        );
    }

    #[test]
    fn a_computer_is_a_hovering_precise_pointer_on_the_wide_layout() {
        assert_eq!(
            COMPUTER_QUERY,
            format!("(hover: hover) and (pointer: fine) and (min-width: {WIDE_PX}px)")
        );
    }

    /// The swipe screens' shared sheet, as the web links it.
    const SCREENS_CSS: &str = include_str!("../../../../assets/sheets/07-screens.css");

    #[test]
    fn a_card_flying_off_shows_while_the_stack_holds_its_ghost() {
        let rule = SCREENS_CSS
            .lines()
            .find(|line| line.starts_with(".swipe-stack.ghost-held > .swipe-stack-card"))
            .expect("the rule hiding the cards under a held top");
        assert!(
            rule.contains(".swipe-stack-exiting"),
            "the exiting card is exempt, or every fly-off is invisible: {rule}"
        );
    }

    #[test]
    fn the_swipe_chips_clear_the_folded_nav() {
        // From the wide layout's 900px up to the fold, the folded nav
        // overlays the swipe screen's top, so its chips drop by its height.
        let band = "@media (min-width: 900px) and (max-width: 1239px) {";
        let at = WEB_CSS.find(band).expect("a rule for the folded wide band");
        let rules = WEB_CSS.get(at..).unwrap();
        let rules = rules.get(..rules.find("\n}\n").unwrap()).unwrap();
        let chips = rules
            .find("    .web-cards-swipe .web-screen-chips {")
            .and_then(|i| rules.get(i..))
            .expect("the chips' rule in that band");
        let chips = chips.get(..chips.find('}').unwrap()).unwrap();
        assert!(
            chips.contains("calc(var(--web-nav-h, 2.75rem) + var(--space-4))"),
            "the nav's height plus the gap Add's From row keeps: {chips}"
        );
    }

    #[test]
    fn the_swipe_chips_sit_against_the_stats_column() {
        let selector = ".form-container > :is(.web-screen-chips, .swipe-source-row)";
        let row = rule_in(
            &format!("@media (min-width: {STATS_COLUMN_PX}px) {{\n    {selector} {{"),
            selector,
        );
        assert!(row.contains("position: fixed"), "{row}");
        assert!(
            row.contains("top: var(--web-dock-panel-top)"),
            "level with the column's top: {row}"
        );
        assert!(
            row.contains("left: calc(2rem + var(--web-dock-panel-width))"),
            "the column's 1rem inset, its width, then a gap as wide as the inset: {row}"
        );
    }

    #[test]
    fn the_stats_column_stands_at_the_left_from_its_breakpoint() {
        let column = rule_in(
            &format!("@media (min-width: {STATS_COLUMN_PX}px) {{"),
            ".web-card-stats.web-swipe-stats",
        );
        assert!(column.contains("position: fixed"), "{column}");
        assert!(
            column.contains("left: calc(1rem - var(--space-2))"),
            "{column}"
        );
        assert!(
            column.contains("width: calc(var(--web-dock-panel-width) + 2 * var(--space-2))"),
            "the details panel's width, with room for a lifted panel's outline: {column}"
        );
    }

    #[test]
    fn the_stats_column_scrolls_rather_than_squeezing_its_widgets() {
        let at = WEB_CSS
            .find("\n.web-card-stats > * {")
            .expect("a rule for the stats column's widgets");
        let rule = WEB_CSS.get(at..).unwrap();
        let rule = rule.get(..rule.find('}').unwrap()).unwrap();
        assert!(
            rule.contains("flex-shrink: 0"),
            "a capped column shrinks its folds, and they clip their last rows: {rule}"
        );
    }

    /// The body of `selector`'s rule inside the block that opens with `query`.
    fn rule_in(query: &str, selector: &str) -> &'static str {
        rule_of(WEB_CSS, query, selector)
    }

    /// The body of `selector`'s rule inside the block of `css` that opens with `query`.
    fn rule_of(css: &'static str, query: &str, selector: &str) -> &'static str {
        let at = css.find(query).unwrap_or_else(|| panic!("no {query}"));
        let block = css.get(at..).unwrap();
        let block = block.get(..block.find("\n}\n").unwrap()).unwrap();
        let rule = block
            .find(&format!("    {selector} {{"))
            .and_then(|i| block.get(i..))
            .unwrap_or_else(|| panic!("no {selector} in {query}"));
        rule.get(..rule.find('}').unwrap()).unwrap()
    }

    #[test]
    fn the_deck_page_runs_the_window_s_width_and_pairs_its_groups_from_1400() {
        let page = rule_in(
            "@media (min-width: 900px) {\n    .web-page.deck-page-wide {",
            ".web-page.deck-page-wide",
        );
        assert!(page.contains("max-width: none"), "{page}");
        let columns = rule_of(
            components::DECK_PAGE_CSS,
            "@media (min-width: 1400px) {\n    .deck-page-wide .deck-list-columns",
            ".deck-page-wide .deck-list-columns",
        );
        assert!(
            columns.contains("grid-template-columns: repeat(2, minmax(0, 1fr))"),
            "{columns}"
        );
        assert!(
            !WEB_CSS.contains("column-count")
                && !components::DECK_PAGE_CSS.contains("column-count"),
            "no CSS multi-column, which Firefox lays out again on every change"
        );
    }

    #[test]
    fn the_few_panel_pages_share_zwipe_net_s_1400px_column_and_text_fills_it() {
        const ZITE_CSS: &str = include_str!("../../../../../zite/assets/style.css");
        let root = WEB_CSS.get(..WEB_CSS.find("\n}\n").unwrap()).unwrap();
        assert!(root.contains("--web-page-max: 87.5rem;"), "{root}");
        assert!(
            ZITE_CSS.contains("--zite-page-max: 87.5rem;"),
            "zite's column moved"
        );
        let page = rule_in(
            "@media (min-width: 900px) {\n    /* Pinned to the top",
            ".web-page",
        );
        assert!(page.contains("max-width: var(--web-page-max)"), "{page}");
        // Home takes the shared column rather than a width of its own, and
        // no text in it or elsewhere stops at a character measure.
        assert!(!WEB_CSS.contains("70ch"), "text fills its panel");
        assert!(
            !WEB_CSS.contains(".web-page.web-home-page {"),
            "Home has no width of its own"
        );
        // Decks and Colors share a row at every wide width, with Featured
        // flavor on its own row under them.
        assert!(
            !WEB_CSS.contains(".web-home .web-home-page {\n        display: grid;"),
            "Home never puts its three panels in one row"
        );
    }

    #[test]
    fn home_s_colors_matches_decks_height_only_side_by_side() {
        let home = "@media (min-width: 900px) {\n    /* zite's page from the top";
        let row = rule_in(home, ".web-home-page > .web-columns");
        assert!(row.contains("align-items: stretch"), "{row}");
        let colors = rule_in(home, ".web-home-page .web-column > .home-colors");
        assert!(colors.contains("flex: 1 1 auto"), "{colors}");
        assert_eq!(
            query_for(".web-columns"),
            "@media (min-width: 900px)",
            "the shared row is side by side only from 900px"
        );
        let shared = WEB_CSS
            .find("    .web-columns {")
            .and_then(|at| WEB_CSS.get(at..))
            .unwrap();
        let shared = shared.get(..shared.find('}').unwrap()).unwrap();
        assert!(
            shared.contains("align-items: start"),
            "every other page's columns keep their natural heights: {shared}"
        );
    }

    #[test]
    fn import_fills_its_column_as_export_does() {
        let import = rule_in(
            "@media (min-width: 900px) {\n    /* Import and Export",
            ".web-import.screen-content",
        );
        assert!(
            import.contains("grid-template-columns: minmax(0, 1fr)"),
            "{import}"
        );
        let results = rule_in(
            "@media (min-width: 900px) {\n    /* Import and Export",
            ".web-import-results",
        );
        assert!(
            !results.contains("grid-column: 2"),
            "results sit under the input: {results}"
        );
    }

    #[test]
    fn the_header_folds_below_1240_and_never_wraps() {
        assert_eq!(NAV_FOLD_MAX_PX, 1239);
        assert!(nav_fold_css().starts_with("@media (max-width: 1239px) {"));
        assert!(nav_fold_css().contains(components::NAV_FOLD_CSS));
        for folded in [".web-nav-wide", ".web-nav-hint", ".web-shell"] {
            assert_eq!(query_for(folded), "@media (max-width: 1239px)", "{folded}");
        }
        assert_eq!(query_for(".web-nav-narrow"), "@media (min-width: 1240px)");
        assert!(HEADER_HIDE_JS.contains("matchMedia(\"(max-width: 1239px)\")"));
        assert!(
            !WEB_CSS.contains("and (max-width: 60rem)"),
            "no band where the bar is held open to wrap"
        );
    }
}
