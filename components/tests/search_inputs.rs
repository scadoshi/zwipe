//! A picker's search is the filter's compact input, the same height, padding, text size, radius
//! and border as Name contains, an empty box named by the Search label on its row.

use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

fn picker() -> Element {
    let query = use_signal(String::new);
    rsx! { components::PickerSearch { id: "send-to-search", name: "Search decks", query } }
}

#[test]
fn a_picker_s_search_is_the_filter_s_compact_input() {
    let html = render(picker);
    assert!(html.contains(r#"class="input input-compact""#), "{html}");
}

#[test]
fn a_picker_s_search_is_an_empty_box_after_its_label() {
    let html = render(picker);
    let label = html.find(r#"<label class="chip-row-label" for="send-to-search">Search</label>"#);
    let input = html.find(r#"class="input input-compact""#);
    assert!(
        label.is_some_and(|l| input.is_some_and(|i| l < i)),
        "{html}"
    );
    assert!(
        html.contains(r#"aria-label="Search decks""#),
        "a screen reader hears what it searches: {html}"
    );
    assert!(!html.contains("placeholder"), "{html}");
    assert!(!html.contains("<svg"), "no glass in the box: {html}");
}
