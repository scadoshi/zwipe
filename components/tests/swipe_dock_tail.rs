//! A swipe surface with a control of its own beside the swipes, such as the Oracle tag examples'
//! details eye, draws them as one dock: the swipes, then the control, with no rule between.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed runtime build fails the test"
)]

use components::swipe_stack::{Swipe, SwipeDock, use_swipe_control};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;

/// Renders `app` with its effects run.
fn render(app: fn() -> Element) -> String {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let _runtime = runtime.enter();
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    for _ in 0..4 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

fn with_tail() -> Element {
    let control = use_swipe_control();
    rsx! {
        SwipeDock {
            control,
            buttons: vec![(Swipe::Left, "Next"), (Swipe::Down, "Back one")],
            card_on_top: true,
            on_undo: |()| {},
            tail: rsx! {
                button { class: "action-dock-btn eye", "eye" }
            },
        }
    }
}

#[test]
fn a_tail_joins_the_swipes_dock_with_no_rule() {
    let html = render(with_tail);
    assert_eq!(
        html.matches("class=\"action-dock web-swipe-dock\"").count(),
        1,
        "{html}"
    );
    assert_eq!(
        html.matches("class=\"action-dock ").count(),
        1,
        "one dock: {html}"
    );
    assert!(!html.contains("action-dock-divider"), "no rule: {html}");
    let next = html.find("Back one").unwrap();
    let eye = html.find("action-dock-btn eye").unwrap();
    assert!(next < eye, "swipes, then the eye: {html}");
}
