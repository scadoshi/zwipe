//! A list of card rows that folds under a group head, as the deck page's groups do: the
//! heading, then its `?` and actions, over the rows.

use dioxus::prelude::*;

use crate::{CardGroup, CardRowGhost, GroupHeadGhost};

/// A card list (Suggested commanders, Staples, Most skipped, the Commander maybeboard) as a
/// [`CardGroup`]: an `h2` of `title`, then `hint` and `actions`, over `children`. Starts open,
/// or holds its state in `open` when the parent hands one in, so what the parent draws outside
/// the list can follow the fold.
#[component]
pub fn CardListFold(
    #[props(into)] title: String,
    /// The title's `?`, after the heading.
    #[props(default)]
    hint: Option<Element>,
    /// The header's buttons (Swipe), at its end.
    #[props(default)]
    actions: Option<Element>,
    /// Whether the list is open, when the parent keeps it.
    #[props(default)]
    open: Option<Signal<bool>>,
    children: Element,
) -> Element {
    let own = use_signal(|| true);
    let mut open = open.unwrap_or(own);
    let trailing = (hint.is_some() || actions.is_some()).then(|| {
        rsx! {
            div { class: "card-group-tail", {hint} {actions} }
        }
    });
    rsx! {
        CardGroup {
            title,
            expanded: open(),
            ontoggle: move |()| open.toggle(),
            trailing,
            class: "maybeboard-list card-list-fold",
            {children}
        }
    }
}

/// A [`CardListFold`] while its list loads, open: the arrow and a title `chars` wide as ghost
/// bars, the `?` when `hint` and the header's `action` button in their own boxes, drawn
/// invisible, then `children` (its controls' ghosts, or the whole ghost body) and `rows` ghost
/// rows, so the list lands at its size.
#[component]
pub fn CardListFoldGhost(
    chars: usize,
    #[props(default)] action: Option<&'static str>,
    #[props(default)] hint: bool,
    #[props(default)] rows: usize,
    children: Element,
) -> Element {
    rsx! {
        div { class: "card-group row-enter maybeboard-list card-list-fold",
            GroupHeadGhost {
                chars,
                tail: (hint || action.is_some()).then(|| rsx! {
                    div { class: "card-group-tail",
                        if hint {
                            span { class: "info-button ghost-box", "?" }
                        }
                        if let Some(action) = action {
                            span { class: "btn-action ghost-box", {action} }
                        }
                    }
                }),
            }
            div { class: "collapsible open",
                div { class: "collapsible-inner",
                    {children}
                    for i in 0..rows {
                        CardRowGhost { key: "{i}" }
                    }
                }
            }
        }
    }
}
