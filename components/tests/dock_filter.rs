//! The dock's filter button and its reset: the x is there only while a filter is on, left of the
//! funnel, a full dock button named for assistive tech, and both ghost in place while a pile loads.

use components::DockFilter;
use dioxus::prelude::*;

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn a_sort_alone_lights_the_dot_and_shows_no_reset() {
    let html = render(|| {
        rsx! {
            DockFilter { label: "Filter", dot: true, active: false, onclick: |()| {}, on_reset: |()| {} }
        }
    });
    assert!(html.contains("filter-dot"), "{html}");
    assert!(!html.contains("dock-reset"), "{html}");
}

#[test]
fn a_filter_shows_the_reset_before_the_funnel() {
    let html = render(|| {
        rsx! {
            DockFilter { label: "Filter", dot: true, active: true, onclick: |()| {}, on_reset: |()| {} }
        }
    });
    let reset = html.find(r#"aria-label="Reset filter""#);
    let funnel = html.find(r#"aria-label="Filter""#);
    assert!(reset.is_some() && reset < funnel, "{html}");
    assert_eq!(
        html.matches(r#"<button type="button" class="action-dock-btn"#)
            .count(),
        2,
        "both are dock buttons: {html}"
    );
    assert!(
        !html.contains("data-entering"),
        "a filter on from the start shows its reset at once: {html}"
    );
}

#[test]
fn a_loading_pile_ghosts_both_buttons_in_place() {
    let html = render(|| {
        rsx! {
            DockFilter { label: "Filter", dot: true, active: true, ghost: true, onclick: |()| {}, on_reset: |()| {} }
        }
    });
    assert_eq!(
        html.matches("action-dock-btn ghost-box").count(),
        2,
        "{html}"
    );
    assert!(
        html.contains("dock-reset"),
        "the reset keeps its slot: {html}"
    );
    assert!(!html.contains("<button"), "{html}");
}
