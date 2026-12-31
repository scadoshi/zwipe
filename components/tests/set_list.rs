//! The Sets page's controls: the search, then on its row the Year button that opens the Year
//! popout and a chip with an × per picked year (or All years with none picked), the popout's
//! year chips, and the set rows with their fact chips. Its ghost draws the same shapes with no
//! words.

use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_ui::screens::set_list::{Body, Listing, Row, Year, YearChoice};

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

fn choice(heading: &str, picked: bool) -> YearChoice {
    YearChoice {
        heading: heading.to_owned(),
        picked,
    }
}

fn listing(picked: &[&str], open: bool) -> Element {
    let years_open = use_signal(|| open);
    let search = use_signal(String::new);
    let body = Body::Years(Listing {
        years: vec![Year {
            heading: "2026".to_owned(),
            expanded: true,
            rows: Vec::new(),
        }],
        picked: picked.iter().map(|&year| year.to_owned()).collect(),
        choices: ["2027", "2026", "2025"]
            .iter()
            .map(|&year| choice(year, picked.contains(&year)))
            .collect(),
        searching: false,
    });
    rsx! {
        components::SetList { body, class: "", years_open, search, on_action: |_| {} }
    }
}

/// Whether `first` shows in `html` ahead of `then`, both there.
fn ahead(html: &str, first: &str, then: &str) -> bool {
    matches!((html.find(first), html.find(then)), (Some(a), Some(b)) if a < b)
}

#[test]
fn the_year_chips_follow_the_search() {
    let html = render(|| listing(&["2026"], false));
    let row = html
        .split_once(r#"<div class="guide-filter set-filter">"#)
        .map_or("", |(_, rest)| rest);
    assert!(
        row.contains(r#"class="guide-search-input""#),
        "Guides' field: {html}"
    );
    assert!(
        ahead(
            row,
            r#"for="set-search">Search</label>"#,
            r#"id="set-search""#
        ),
        "the label names the box: {row}"
    );
    assert!(!row.contains("placeholder"), "{row}");
    assert!(ahead(row, r#"id="set-search""#, "set-year-open"), "{row}");
    assert!(ahead(row, "set-year-open", "Remove 2026"), "{row}");
    assert!(
        !html.contains(r#"class="chip-row""#),
        "no row of its own under the search: {html}"
    );
}

#[test]
fn each_picked_year_is_a_chip_with_an_x() {
    let html = render(|| listing(&["2027", "2026"], false));
    assert!(html.contains(r#"aria-label="Remove 2027""#), "{html}");
    assert!(html.contains(r#"aria-label="Remove 2026""#), "{html}");
    assert!(!html.contains("Remove 2025"), "{html}");
}

#[test]
fn nothing_picked_reads_all_years() {
    let html = render(|| listing(&[], false));
    assert!(
        html.contains(r#"<span class="set-year-all">All years</span>"#),
        "{html}"
    );
    assert!(!html.contains("chip-remove"), "{html}");
}

#[test]
fn the_year_button_opens_the_popout_of_every_year_out_of_itself() {
    let html = render(|| listing(&["2026"], false));
    assert!(
        html.contains(r#"<button type="button" class="tag-chip set-year-open""#),
        "the Year button: {html}"
    );
    assert!(
        ahead(
            &html,
            "set-year-open",
            "M4 4.2H20Q20.8 4.2 20.8 5Q20.8 5.28 20.62 5.5L14.8 12.78V19Q14.8 19.62 14.19 19.78L10.19 20.78Q9.81 20.87 9.56 20.73Q9.32 20.58 9.22 20.19Q9.2 20.1 9.2 20V12.78L3.38 5.5Q3.13 5.19 3.16 4.91Q3.19 4.63 3.5 4.38Q3.72 4.2 4 4.2Z"
        ),
        "the Filter button's funnel sits in it: {html}"
    );
    assert!(html.contains(r#"data-action="set-year""#), "{html}");
    assert!(html.contains(r#"aria-expanded="false""#), "{html}");
    assert!(
        html.contains(r#"id="set-year-popout" class="popout set-year-popout""#),
        "the popout stays mounted, hidden, to run back in: {html}"
    );
    assert!(html.contains(r#"aria-hidden="true""#), "{html}");
    assert!(!html.contains("bottom-sheet"), "no drawer: {html}");
}

#[test]
fn the_year_controls_share_the_search_s_row() {
    let html = render(|| listing(&["2026"], false));
    let row = html
        .split_once(r#"<div class="guide-filter set-filter">"#)
        .map_or("", |(_, rest)| rest);
    assert!(
        ahead(row, r#"id="set-search""#, r#"class="set-controls""#),
        "{row}"
    );
    let controls = html
        .split_once(r#"class="set-controls""#)
        .map_or("", |(_, rest)| rest);
    assert!(
        ahead(controls, "set-year-open", "Remove 2026"),
        "{controls}"
    );
}

#[test]
fn the_open_popout_holds_all_years_then_every_year_picked_or_not() {
    let html = render(|| listing(&["2026"], true));
    assert!(html.contains(r#"aria-expanded="true""#), "{html}");
    assert!(
        ahead(
            &html,
            r#"<h2 class="hint-title">Year</h2>"#,
            "set-year-close"
        ),
        "the head: the title, then the plain x: {html}"
    );
    let choices = html
        .split_once("set-year-choices")
        .map_or("", |(_, rest)| rest);
    assert!(ahead(choices, ">All years<", ">2027<"), "{choices}");
    assert!(
        choices.contains(r#"class="chip selected">2026<"#),
        "the picked year shows picked: {choices}"
    );
    assert!(
        choices.contains(r#"class="chip">2027<"#),
        "a year not picked shows unpicked: {choices}"
    );
    assert!(
        choices.contains(r#"class="chip">All years<"#),
        "All years is unpicked while a year is: {choices}"
    );
}

#[test]
fn the_open_popout_draws_its_closers_and_the_year_button_stays_lit() {
    let html = render(|| listing(&["2026"], true));
    assert!(
        html.contains(r#"<button type="button" class="tag-chip set-year-open picked""#),
        "the Year button stays shown, lit: {html}"
    );
    assert!(
        html.contains(r#"class="nav-dropdown-backdrop set-year-backdrop""#),
        "a click away closes it: {html}"
    );
    assert!(
        html.contains(r#"class="hint-close set-year-close" aria-label="Close""#),
        "its plain x closes it: {html}"
    );
    assert!(
        html.contains(r#"role="dialog" aria-label="Year" aria-hidden="false""#),
        "{html}"
    );
    let closed = render(|| listing(&["2026"], false));
    assert!(!closed.contains("set-year-backdrop"), "{closed}");
    assert!(!closed.contains("set-year-open picked"), "{closed}");
}

#[test]
fn the_ghost_draws_the_controls_and_one_year_as_shapes_with_no_words() {
    fn ghost() -> Element {
        let years_open = use_signal(|| false);
        let search = use_signal(String::new);
        rsx! {
            components::SetList { body: Body::Loading, class: "", years_open, search, on_action: |_| {} }
        }
    }
    let html = render(ghost);
    assert!(
        html.contains(r#"class="guide-filter set-filter""#),
        "{html}"
    );
    assert_eq!(html.matches("tag-chip-ghost").count(), 4, "{html}");
    assert_eq!(html.matches(r#"class="set-row""#).count(), 6, "{html}");
    assert_eq!(
        html.matches(r#"class="stat-chip stat-chip-muted ghost-box""#)
            .count(),
        18,
        "each ghost row's facts are empty chips: {html}"
    );
    assert!(ahead(&html, "set-filter", "tag-chip-ghost"), "{html}");
    // The Search label's ghost holds its word only to take the label's width; the box hides it.
    let label = r#"<span class="chip-row-label ghost-box">Search</span>"#;
    assert!(html.contains(label), "the label as a shape: {html}");
    let text = html
        .replacen(label, "", 1)
        .split('>')
        .filter_map(|part| part.split('<').next())
        .collect::<String>();
    assert!(text.trim().is_empty(), "the ghost shows no words: {text}");
}

#[test]
fn a_year_is_a_section_of_filled_rows_with_no_deck_row_classes() {
    fn open() -> Element {
        let years_open = use_signal(|| false);
        let search = use_signal(String::new);
        let body = Body::Years(Listing {
            years: vec![Year {
                heading: "2026".to_owned(),
                expanded: true,
                rows: vec![Row {
                    code: "dft".to_owned(),
                    name: "Aetherdrift".to_owned(),
                    code_label: "DFT".to_owned(),
                    date: Some("Feb 14, 2026".to_owned()),
                    count: "276 cards".to_owned(),
                    icon_svg_uri: String::new(),
                    previewing: false,
                }],
            }],
            picked: Vec::new(),
            choices: Vec::new(),
            searching: false,
        });
        rsx! {
            components::SetList { body, class: "", years_open, search, on_action: |_| {} }
        }
    }
    let html = render(open);
    assert!(
        html.contains(r#"<div class="deck-fold set-year row-enter""#),
        "{html}"
    );
    assert!(
        ahead(&html, ">2026</span>", "<h3>Aetherdrift</h3>"),
        "{html}"
    );
    assert!(ahead(&html, ">DFT<", ">Feb 14, 2026<"), "{html}");
    assert!(ahead(&html, ">Feb 14, 2026<", ">276 cards<"), "{html}");
    assert!(
        html.contains(r#"<span class="stat-chip stat-chip-muted">DFT</span>"#),
        "the facts are filled read-only chips: {html}"
    );
    for gone in ["deck-row", "deck-list-stack", "deck-group"] {
        assert!(!html.contains(gone), "{gone} is gone: {html}");
    }
}

#[test]
fn with_an_href_a_row_is_a_link_to_its_set_and_without_one_a_button() {
    fn rows(linked: bool) -> Element {
        let years_open = use_signal(|| false);
        let search = use_signal(String::new);
        let body = Body::Years(Listing {
            years: vec![Year {
                heading: "2026".to_owned(),
                expanded: true,
                rows: vec![Row {
                    code: "dft".to_owned(),
                    name: "Aetherdrift".to_owned(),
                    code_label: "DFT".to_owned(),
                    date: None,
                    count: "276 cards".to_owned(),
                    icon_svg_uri: String::new(),
                    previewing: true,
                }],
            }],
            picked: Vec::new(),
            choices: Vec::new(),
            searching: false,
        });
        let href = linked.then(|| Callback::new(|code: String| format!("/sets/{code}")));
        rsx! {
            components::SetList { body, class: "", years_open, search, on_action: |_| {}, href }
        }
    }
    let linked = render(|| rows(true));
    assert!(
        linked.contains(r#"<a class="card-row set-row" href="/sets/dft""#),
        "{linked}"
    );
    assert!(
        !linked.contains(r#"<div class="card-row set-row""#),
        "{linked}"
    );
    assert!(
        linked.contains(r#"<span class="stat-chip">Previews</span>"#),
        "Previews is an info chip: {linked}"
    );
    assert!(ahead(&linked, ">Previews<", ">DFT<"), "{linked}");
    let plain = render(|| rows(false));
    assert!(
        plain.contains(r#"<div class="card-row set-row""#),
        "{plain}"
    );
    assert!(!plain.contains("href="), "{plain}");
}
