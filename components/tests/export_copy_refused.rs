//! Export's Copy shows its check only over a copy that landed: one the clipboard refused leaves the
//! button saying Copy.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a missing control fails the test"
)]

use components::ExportDrawer;
use dioxus::dioxus_core::{AttributeValue, ElementId, Mutation, Mutations};
use dioxus::prelude::*;
use zwipe_ui::screens::deck_export::{Board, COPIED, COPY, Status};

#[path = "support/click.rs"]
mod click;

use click::click;

/// A loaded deck's Export, whose clipboard answers each copy with `lands`.
#[component]
fn Export(lands: bool) -> Element {
    let mut refused = use_signal(|| false);
    rsx! {
        ExportDrawer {
            open: use_signal(|| true),
            status: Status::Loaded,
            text: Some("1 Sol Ring".to_owned()),
            on: [(Board::Deck, true), (Board::Maybe, false), (Board::Side, false)],
            on_toggle: |_| {},
            copy_refused: refused(),
            on_copy: move |()| refused.set(!lands),
            on_hint: |()| {},
        }
    }
}

/// What the Copy button is called after a press the clipboard answers with `lands`.
fn called_after_a_press(lands: bool) -> String {
    let mut dom = VirtualDom::new_with_props(Export, ExportProps { lands });
    let mut edits = Mutations::default();
    dom.rebuild(&mut edits);
    let copy = button(&edits);
    click(&mut dom, copy);
    let html = dioxus_ssr::render(&dom);
    [COPIED, COPY]
        .into_iter()
        .find(|name| html.contains(&format!("aria-label=\"{name}\"")))
        .unwrap()
        .to_owned()
}

/// The element drawn with Copy's name.
fn button(edits: &Mutations) -> ElementId {
    edits
        .edits
        .iter()
        .find_map(|edit| {
            let Mutation::SetAttribute {
                name: "aria-label",
                value: AttributeValue::Text(value),
                id,
                ..
            } = edit
            else {
                return None;
            };
            (value == COPY).then_some(*id)
        })
        .unwrap()
}

#[tokio::test]
async fn copy_shows_its_check_only_when_the_text_landed() {
    assert_eq!(called_after_a_press(true), COPIED);
    assert_eq!(called_after_a_press(false), COPY);
}
