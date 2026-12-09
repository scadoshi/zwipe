//! A list of card rows that folds under a group head, as the deck page's groups do: the
//! heading, then its `?` and actions, over the rows.

use dioxus::prelude::*;

use crate::{CardGroup, CardRowGhost, GroupHeadGhost};

/// A card list (Suggested commanders, Staples, Most skipped, the Commander maybeboard) as a
/// [`CardGroup`]: an `h2` of `title`, then `hint` and `actions`, over `children`. Starts open
/// unless `opens` is false, or holds its state in `open` when the parent hands one in, so what
/// the parent draws outside the list can follow the fold. `class` joins the group's classes.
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
    #[props(default = true)] opens: bool,
    #[props(default)] class: &'static str,
    children: Element,
) -> Element {
    let own = use_signal(|| opens);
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
            class: joined("maybeboard-list card-list-fold", class),
            {children}
        }
    }
}

/// `base`, then `extra` when given.
fn joined(base: &str, extra: &str) -> String {
    if extra.is_empty() {
        base.to_owned()
    } else {
        format!("{base} {extra}")
    }
}

/// A [`CardListFold`] while its list loads: the arrow and a title `chars` wide as ghost bars, the
/// `?` when `hint` and the header's `action` button in their own boxes, drawn invisible, then,
/// unless `shut`, `children` (its controls' ghosts, or the whole ghost body) and `rows` ghost
/// rows, so the list lands at its size. `class` joins the group's classes.
#[component]
pub fn CardListFoldGhost(
    chars: usize,
    #[props(default)] action: Option<&'static str>,
    #[props(default)] hint: bool,
    #[props(default)] rows: usize,
    #[props(default)] shut: bool,
    #[props(default)] class: &'static str,
    children: Element,
) -> Element {
    rsx! {
        div { class: joined("card-group row-enter maybeboard-list card-list-fold", class),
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
            div { class: if shut { "collapsible" } else { "collapsible open" },
                div { class: "collapsible-inner",
                    if !shut {
                        {children}
                        for i in 0..rows {
                            CardRowGhost { key: "{i}" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_fold_opens_unless_told_and_takes_its_class() {
        let open = render(
            || rsx! { CardListFold { title: "Oracle tags", class: "activity-passes", "rows" } },
        );
        assert!(open.contains("card-list-fold activity-passes"), "{open}");
        assert!(!open.contains("collapsed"), "{open}");
        let shut = render(|| rsx! { CardListFold { title: "Oracle tags", opens: false, "rows" } });
        assert!(shut.contains("card-group row-enter collapsed"), "{shut}");
    }

    #[test]
    fn a_shut_ghost_draws_no_rows() {
        let shut = render(|| rsx! { CardListFoldGhost { chars: 5, rows: 3, shut: true, "body" } });
        assert!(!shut.contains("body"), "{shut}");
        assert!(!shut.contains("collapsible open"), "{shut}");
        let open = render(|| rsx! { CardListFoldGhost { chars: 5, rows: 3, "body" } });
        assert!(
            open.contains("body") && open.contains("collapsible open"),
            "{open}"
        );
    }
}
