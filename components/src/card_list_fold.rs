//! A list of card rows that folds under a group head, as the deck page's groups do: the
//! heading, then its `?` and actions, and the list's clear at the line's far end, over the rows.

use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};

use crate::{CardRowGhost, DeckFoldGhost, GroupFold};

/// A card list (Suggested commanders, Staples, Most skipped, the Commander maybeboard) as a
/// [`GroupFold`]: an `h2` of `title`, then `hint` and `actions`, and `end` at the far end of the
/// line, over `children`. Starts open unless `opens` is false, or holds its state in `open` when
/// the parent hands one in, so what the parent draws outside the list can follow the fold.
/// `class` joins the list's classes.
#[component]
pub fn CardListFold(
    #[props(into)] title: String,
    /// The title's `?`, after the heading.
    #[props(default)]
    hint: Option<Element>,
    /// The header's buttons (Swipe), at its end.
    #[props(default)]
    actions: Option<Element>,
    /// The list's [`FoldClear`], at the far end of the header's line, away from `actions`.
    #[props(default)]
    end: Option<Element>,
    /// Whether the list is open, when the parent keeps it.
    #[props(default)]
    open: Option<Signal<bool>>,
    #[props(default = true)] opens: bool,
    #[props(default)] class: &'static str,
    children: Element,
) -> Element {
    let own = use_signal(|| opens);
    let mut open = open.unwrap_or(own);
    let accessory = (hint.is_some() || actions.is_some() || end.is_some())
        .then(|| rsx! { {hint} {actions} {end} });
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

/// A list's clear button for its [`CardListFold`]'s `end`: `label`, the action's full name
/// (Clear maybeboard, Clear skips), in the error ink on a faint error tint. It calls `onclick`,
/// which opens the action's confirmation. `disabled` turns it off while there is nothing to
/// clear.
#[component]
pub fn FoldClear(
    label: &'static str,
    onclick: EventHandler<()>,
    #[props(default)] disabled: bool,
) -> Element {
    rsx! {
        Button {
            variant: ButtonVariant::Action,
            class: "fold-clear",
            disabled,
            onclick: move |_| onclick.call(()),
            {label}
        }
    }
}

/// A [`CardListFold`] while its list loads: the arrow and a title `chars` wide as ghost bars, the
/// `?` when `hint`, the header's `action` button and its `end` clear in their own boxes, drawn
/// invisible, then, unless `shut`, `children` (its controls' ghosts, or the whole ghost body) and
/// `rows` ghost rows, so the list lands at its size. `class` joins the list's classes.
#[component]
pub fn CardListFoldGhost(
    chars: usize,
    #[props(default)] action: Option<&'static str>,
    #[props(default)] end: Option<&'static str>,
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
            accessory: (hint || action.is_some() || end.is_some()).then(|| rsx! {
                if hint {
                    span { class: "info-button ghost-box", "?" }
                }
                if let Some(action) = action {
                    span { class: "btn-action ghost-box", {action} }
                }
                if let Some(end) = end {
                    span { class: "btn-action fold-clear ghost-box", {end} }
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
    fn the_clear_ends_the_head_after_swipe_under_its_full_name() {
        let html = render(|| {
            rsx! {
                CardListFold {
                    title: "Maybeboard",
                    actions: rsx! { button { "Swipe" } },
                    end: rsx! { FoldClear { label: "Clear maybeboard", onclick: |()| {}, disabled: true } },
                    "rows"
                }
            }
        });
        let swipe = html.find(">Swipe<").unwrap_or(usize::MAX);
        let clear = html
            .find(r#"<button class="btn-action fold-clear""#)
            .unwrap_or(usize::MAX);
        assert!(swipe < clear && clear < usize::MAX, "{html}");
        assert!(
            html.get(clear..)
                .is_some_and(|tail| tail.contains("disabled")),
            "{html}"
        );
        assert!(html.contains(">Clear maybeboard</button>"), "{html}");
        assert!(!html.contains("btn-action-danger"), "no filled red: {html}");
    }

    #[test]
    fn a_ghost_ends_its_head_on_the_clear_box() {
        let html = render(
            || rsx! { CardListFoldGhost { chars: 5, action: "Swipe", end: "Clear skips", "body" } },
        );
        let swipe = html
            .find(r#"<span class="btn-action ghost-box">"#)
            .unwrap_or(usize::MAX);
        let clear = html
            .find(r#"<span class="btn-action fold-clear ghost-box">"#)
            .unwrap_or(usize::MAX);
        assert!(swipe < clear && clear < usize::MAX, "{html}");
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
