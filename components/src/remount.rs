//! A fresh mount each time an id changes.

use dioxus::prelude::*;

/// Draws `children` mounted afresh each time `id` changes, so every component under it starts
/// over with new hooks: a screen per deck, a details panel per card. The same `id` keeps the
/// mount and hands it the new props.
///
/// A `key` counts only where it roots a dynamic slot, never on a component's whole render, so the
/// children sit in a list of one keyed by `id`.
#[component]
pub fn Remount(#[props(into)] id: String, children: Element) -> Element {
    rsx! {
        for id in [id] {
            Fragment { key: "{id}", {children.clone()} }
        }
    }
}
