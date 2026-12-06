//! A panel of card rows that folds, as every card group does: the header's
//! disclosure arrow and title with its `?` after it, and the panel's own
//! actions at its end, over the rows.

use dioxus::prelude::*;

use crate::is_press;

/// A card list panel (Suggested commanders, Staples, Most skipped, the
/// Commander maybeboard): a header of the arrow, `title` and its `hint`, then
/// `actions` at its end, over `children`, which ease shut and open with the
/// `.collapsible` the card groups use. A click on the header folds it; a
/// click on `hint` or among `actions` does not. Starts open, or holds its
/// state in `open` when the parent hands one in, so what the parent draws
/// outside the panel can follow the fold.
#[component]
pub fn CardListFold(
    #[props(into)] title: String,
    /// The title's `?`, right after it.
    #[props(default)]
    hint: Option<Element>,
    /// The header's buttons (Swipe), at its end.
    #[props(default)]
    actions: Option<Element>,
    /// Whether the panel is open, when the parent keeps it.
    #[props(default)]
    open: Option<Signal<bool>>,
    children: Element,
) -> Element {
    let own = use_signal(|| true);
    let mut open = open.unwrap_or(own);
    rsx! {
        div { class: if open() { "maybeboard-list card-group row-enter" } else { "maybeboard-list card-group row-enter collapsed" },
            div {
                class: if open() { "card-group-header card-group-header-with-hint group-collapsible expanded" } else { "card-group-header card-group-header-with-hint group-collapsible" },
                onclick: move |_| open.toggle(),
                // The keyboard's toggle, beside the actions rather than
                // around them, so their own buttons stay separate.
                span {
                    class: "card-list-fold-title",
                    role: "button",
                    tabindex: "0",
                    "aria-expanded": "{open}",
                    onkeydown: move |evt: KeyboardEvent| {
                        if is_press(&evt) {
                            open.toggle();
                        }
                    },
                    span { class: "card-row-arrow", "\u{25b8}" }
                    span { "{title}" }
                }
                if let Some(hint) = hint {
                    span {
                        class: "card-list-fold-hint",
                        onclick: move |evt: MouseEvent| evt.stop_propagation(),
                        {hint}
                    }
                }
                if let Some(actions) = actions {
                    div {
                        class: "card-group-header-actions",
                        onclick: move |evt: MouseEvent| evt.stop_propagation(),
                        {actions}
                    }
                }
            }
            // A shut panel is inert, so Tab and screen readers pass over it.
            div {
                class: if open() { "collapsible open" } else { "collapsible" },
                inert: (!open()).then_some(true),
                div { class: "collapsible-inner", {children} }
            }
        }
    }
}

/// A [`CardListFold`]'s header while its list loads, open: the arrow, a title `chars` wide as a
/// ghost bar in its own line, the `?` when `hint` and `action`, the header's button where it has
/// one, in its own box, each drawn invisible, so the header lands at its size.
#[component]
pub fn CardListFoldHeaderGhost(
    chars: usize,
    #[props(default)] action: Option<&'static str>,
    #[props(default)] hint: bool,
) -> Element {
    rsx! {
        div { class: "card-group-header card-group-header-with-hint group-collapsible expanded",
            span { class: "card-list-fold-title",
                span { class: "card-row-arrow ghost-box", "\u{25b8}" }
                span {
                    span { class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                }
            }
            if hint {
                span { class: "card-list-fold-hint",
                    span { class: "info-button ghost-box", "?" }
                }
            }
            if let Some(action) = action {
                div { class: "card-group-header-actions",
                    span { class: "btn-action ghost-box", {action} }
                }
            }
        }
    }
}
