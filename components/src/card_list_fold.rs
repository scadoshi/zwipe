//! A list of card rows that folds under a group head, as the deck page's groups do: the
//! heading, then its `?`, its actions and its more options menu, over the rows.

use dioxus::prelude::*;

use crate::{CardRowGhost, DeckFoldGhost, GroupFold, MoreMenuGhost};

/// A card list (Suggested commanders, Staples, Most skipped, the Commander maybeboard) as a
/// [`GroupFold`]: an `h2` of `title`, then `hint`, `actions` and `menu`, over `children`. Starts
/// open unless `opens` is false, or holds its state in `open` when the parent hands one in, so
/// what the parent draws outside the list can follow the fold. `class` joins the list's classes.
#[component]
pub fn CardListFold(
    #[props(into)] title: String,
    /// The title's `?`, after the heading.
    #[props(default)]
    hint: Option<Element>,
    /// The header's buttons (Swipe), at its end.
    #[props(default)]
    actions: Option<Element>,
    /// The list's [`crate::MoreMenu`], right after `actions`: what the header keeps off the page
    /// at rest, such as the list's clear.
    #[props(default)]
    menu: Option<Element>,
    /// Whether the list is open, when the parent keeps it.
    #[props(default)]
    open: Option<Signal<bool>>,
    #[props(default = true)] opens: bool,
    #[props(default)] class: &'static str,
    children: Element,
) -> Element {
    let own = use_signal(|| opens);
    let mut open = open.unwrap_or(own);
    let accessory = (hint.is_some() || actions.is_some() || menu.is_some())
        .then(|| rsx! { {hint} {actions} {menu} });
    rsx! {
        GroupFold {
            title,
            open: open(),
            on_toggle: move |()| open.toggle(),
            accessory,
            class: joined("row-enter maybeboard-list card-list-fold", class),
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
/// `?` when `hint`, the header's `action` button and, when `menu`, its more options button in
/// their own boxes, drawn invisible, then, unless `shut`, `children` (its controls' ghosts, or
/// the whole ghost body) and `rows` ghost rows, so the list lands at its size. `class` joins the
/// list's classes.
#[component]
pub fn CardListFoldGhost(
    chars: usize,
    #[props(default)] action: Option<&'static str>,
    #[props(default)] menu: bool,
    #[props(default)] hint: bool,
    #[props(default)] rows: usize,
    #[props(default)] shut: bool,
    #[props(default)] class: &'static str,
    children: Element,
) -> Element {
    rsx! {
        DeckFoldGhost {
            chars,
            class: joined("row-enter maybeboard-list card-list-fold", class),
            folded: shut,
            hint: false,
            accessory: (hint || action.is_some() || menu).then(|| rsx! {
                if hint {
                    span { class: "info-button ghost-box", "?" }
                }
                if let Some(action) = action {
                    span { class: "btn-action ghost-box", {action} }
                }
                if menu {
                    MoreMenuGhost {}
                }
            }),
            if !shut {
                {children}
                for i in 0..rows {
                    CardRowGhost { key: "{i}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MoreMenu, MoreMenuItem};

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
        assert!(!open.contains("folded"), "{open}");
        let shut = render(|| rsx! { CardListFold { title: "Oracle tags", opens: false, "rows" } });
        assert!(shut.contains("deck-fold folded row-enter"), "{shut}");
    }

    #[test]
    fn the_head_ends_on_the_dots_after_swipe_with_no_red_control_at_rest() {
        let html = render(|| {
            rsx! {
                CardListFold {
                    title: "Maybeboard",
                    actions: rsx! { button { "Swipe" } },
                    menu: rsx! {
                        MoreMenu {
                            id: "demo-more",
                            items: vec![MoreMenuItem::danger("Clear maybeboard", Callback::new(|()| {}))],
                        }
                    },
                    "rows"
                }
            }
        });
        let head = html
            .split_once(r#"<div class="deck-fold-body""#)
            .map_or("", |(head, _)| head);
        let swipe = head.find(">Swipe<").unwrap_or(usize::MAX);
        let dots = head
            .find(r#"class="btn-action btn-icon more-menu-button""#)
            .unwrap_or(usize::MAX);
        assert!(swipe < dots && dots < usize::MAX, "{head}");
        assert!(head.contains(r#"aria-label="More options""#), "{head}");
        // The clear waits in the shut menu, which draws nothing until it opens.
        let (at_rest, menu) = head.split_once("more-menu-popout").unwrap_or((head, ""));
        assert!(menu.contains(r#"aria-hidden="true""#), "{menu}");
        assert!(menu.contains(">Clear maybeboard</button>"), "{menu}");
        for red in ["danger", "fold-clear", "Clear maybeboard"] {
            assert!(!at_rest.contains(red), "{red} at rest: {at_rest}");
        }
    }

    #[test]
    fn a_ghost_ends_its_head_on_the_dots_box() {
        let html =
            render(|| rsx! { CardListFoldGhost { chars: 5, action: "Swipe", menu: true, "body" } });
        let swipe = html
            .find(r#"<span class="btn-action ghost-box">"#)
            .unwrap_or(usize::MAX);
        let dots = html
            .find(r#"<span class="btn-action btn-icon more-menu-button ghost-box">"#)
            .unwrap_or(usize::MAX);
        assert!(swipe < dots && dots < usize::MAX, "{html}");
        assert!(!html.contains("fold-clear"), "{html}");
    }

    #[test]
    fn a_shut_ghost_draws_no_rows() {
        let shut = render(|| rsx! { CardListFoldGhost { chars: 5, rows: 3, shut: true, "body" } });
        assert!(
            !shut.contains(">body<") && shut.contains("deck-fold folded"),
            "{shut}"
        );
        let open = render(|| rsx! { CardListFoldGhost { chars: 5, rows: 3, "body" } });
        assert!(
            open.contains(">body<") && !open.contains("folded"),
            "{open}"
        );
    }
}
