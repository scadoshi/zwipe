//! A pressed Reset filter x fades but holds its slot open for the double-click window, so the
//! presses after the first land on it and do nothing, instead of on the button that slides over.

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "a test: a missing button fails it, and it adds up small counts and times"
)]

#[path = "support/click.rs"]
mod click;

use std::time::Duration;

use click::click;
use components::DockFilter;
use dioxus::dioxus_core::{AttributeValue, ElementId, Mutation, Mutations, NoOpMutations};
use dioxus::prelude::*;
use tokio::time;

/// Whether the host's filter is on.
static ACTIVE: GlobalSignal<bool> = Signal::global(|| true);
/// Whether the host's pile is loading.
static LOADING: GlobalSignal<bool> = Signal::global(|| false);
/// How many times the host was asked to clear its filter.
static RESETS: GlobalSignal<usize> = Signal::global(|| 0);

/// A swipe screen's dock: a reset clears the filter and loads the pile again.
fn dock() -> Element {
    rsx! {
        DockFilter {
            label: "Filter",
            dot: ACTIVE(),
            active: ACTIVE(),
            ghost: LOADING(),
            onclick: |()| {},
            on_reset: |()| {
                *RESETS.write() += 1;
                *ACTIVE.write() = false;
                *LOADING.write() = true;
            },
        }
    }
}

/// The dock on the page with its filter on, and the x's element.
fn mount() -> (VirtualDom, ElementId) {
    let mut dom = VirtualDom::new(dock);
    let mut edits = Mutations::default();
    dom.rebuild(&mut edits);
    let reset = edits.edits.iter().find_map(|edit| {
        if let Mutation::SetAttribute {
            name: "aria-label",
            value: AttributeValue::Text(label),
            id,
            ..
        } = edit
            && label == "Reset filter"
        {
            Some(*id)
        } else {
            None
        }
    });
    (dom, reset.unwrap())
}

/// Runs the dock's timers for `ms` milliseconds, drawing as they fire.
async fn run(dom: &mut VirtualDom, ms: u64) {
    let end = time::Instant::now() + Duration::from_millis(ms);
    while time::timeout_at(end, dom.wait_for_work()).await.is_ok() {
        dom.render_immediate(&mut NoOpMutations);
    }
}

/// The attributes on the x's slot after its class, or `gone` once the slot is gone.
fn slot(dom: &VirtualDom) -> String {
    let html = dioxus_ssr::render(dom);
    html.split_once(r#"<div class="dock-reset""#)
        .and_then(|(_, rest)| rest.split_once('>'))
        .map_or_else(|| "gone".to_owned(), |(tag, _)| tag.to_owned())
}

#[tokio::test]
async fn presses_after_the_first_do_nothing_and_keep_the_slot_open() {
    let (mut dom, reset) = mount();
    for _ in 0..4 {
        click(&mut dom, reset);
        assert!(slot(&dom).contains("data-pressed"), "{}", slot(&dom));
        assert!(
            !slot(&dom).contains("inert") && !slot(&dom).contains("data-leaving"),
            "the slot still takes presses: {}",
            slot(&dom)
        );
        assert!(
            dioxus_ssr::render(&dom).contains(r#"aria-label="Reset filter""#),
            "the x stays a button while the pile loads"
        );
        run(&mut dom, 300).await;
    }
    assert_eq!(dom.in_runtime(|| *RESETS.peek()), 1);

    run(&mut dom, 300).await;
    assert!(
        slot(&dom).contains("data-leaving"),
        "the slot closes after the hold: {}",
        slot(&dom)
    );
    run(&mut dom, 400).await;
    assert_eq!(slot(&dom), "gone");
}

#[tokio::test]
async fn a_filter_back_on_in_the_hold_brings_the_x_straight_back() {
    let (mut dom, reset) = mount();
    click(&mut dom, reset);
    dom.in_runtime(|| {
        *ACTIVE.write() = true;
        *LOADING.write() = false;
    });
    run(&mut dom, 50).await;
    assert_eq!(slot(&dom), "", "a plain slot, not faded or closing");
    run(&mut dom, 700).await;
    assert_eq!(slot(&dom), "", "the hold's end leaves it alone");
    click(&mut dom, reset);
    assert_eq!(dom.in_runtime(|| *RESETS.peek()), 2, "and it resets again");
}

#[tokio::test]
async fn a_filter_cleared_elsewhere_closes_the_slot_at_once() {
    let (mut dom, _) = mount();
    dom.in_runtime(|| *ACTIVE.write() = false);
    run(&mut dom, 50).await;
    assert!(slot(&dom).contains("data-leaving"), "{}", slot(&dom));
    assert_eq!(dom.in_runtime(|| *RESETS.peek()), 0);
}
