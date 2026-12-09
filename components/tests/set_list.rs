//! The Sets page's controls: the search on its line, then the Year button that opens the Year
//! drawer and a chip with an × per picked year (or All years with none picked), the drawer's
//! year chips, and the set rows. Its ghost draws the same shapes with no words.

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
fn the_year_button_opens_the_drawer_of_every_year() {
    let html = render(|| listing(&["2026"], false));
    assert!(
        html.contains(r#"<button type="button" class="tag-chip set-year-open""#),
        "the Year button: {html}"
    );
    assert!(
        ahead(&html, "set-year-open", "M4 5h16l-6 7.5V19l-4 1v-7.5z"),
        "the Filter button's funnel sits in it: {html}"
    );
    assert!(html.contains(r#"aria-expanded="false""#), "{html}");
    assert!(
        !html.contains("set-year-choices"),
        "a closed drawer mounts nothing: {html}"
    );
    assert!(!html.contains("popout"), "no popout: {html}");
}

#[test]
fn the_search_has_its_line_and_the_year_controls_the_next() {
    let html = render(|| listing(&["2026"], false));
    assert!(
        ahead(&html, r#"id="set-search""#, r#"class="set-controls""#),
        "{html}"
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
fn the_open_drawer_holds_all_years_then_every_year_picked_or_not() {
    let html = render(|| listing(&["2026"], true));
    assert!(html.contains(r#"aria-expanded="true""#), "{html}");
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
    assert!(ahead(&html, "set-filter", "tag-chip-ghost"), "{html}");
    let text = html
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
    for gone in ["deck-row", "deck-list-stack", "deck-group", "stat-chip"] {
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
    assert!(ahead(&linked, ">Previews<", ">DFT<"), "{linked}");
    let plain = render(|| rows(false));
    assert!(
        plain.contains(r#"<div class="card-row set-row""#),
        "{plain}"
    );
    assert!(!plain.contains("href="), "{plain}");
}
