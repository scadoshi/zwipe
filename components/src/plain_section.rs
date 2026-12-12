//! A section that never folds: Home's section head (an `h2`, its `?` and its buttons) over a body that is
//! always shown. The body sits in an open fold's body blocks, so card rows, charts and tables
//! read and enter as they do under a fold's head.

use dioxus::prelude::*;

/// A section titled `title`: the `h2`, then `hint` (its `?`) and `actions`, over `children`.
/// `class` joins the section's classes.
#[component]
pub fn PlainSection(
    #[props(into)] title: String,
    /// The title's `?`, right after the heading.
    #[props(default)]
    hint: Option<Element>,
    /// The section's buttons (Swipe, its more options menu), after the `?`.
    #[props(default)]
    actions: Option<Element>,
    #[props(default)] class: &'static str,
    children: Element,
) -> Element {
    rsx! {
        section { class: joined(class),
            div { class: "home-section-head",
                h2 { class: "group-heading", {title} }
                {hint}
                {actions}
            }
            div { class: "deck-fold-body",
                div { class: "deck-fold-inner", {children} }
            }
        }
    }
}

/// A [`PlainSection`] while it loads: a title `chars` wide as a ghost bar and, when `hint`, the
/// `?` in its own box, then the `action` button and, when `menu`, the more options button in
/// theirs, over `children`, the body's ghosts. A ghost's title has no words yet, so it is no
/// heading.
#[component]
pub fn PlainSectionGhost(
    chars: usize,
    #[props(default)] hint: bool,
    #[props(default)] action: Option<&'static str>,
    #[props(default)] menu: bool,
    #[props(default)] class: &'static str,
    children: Element,
) -> Element {
    rsx! {
        section { class: joined(class), "aria-hidden": "true",
            div { class: "home-section-head",
                div { class: "group-heading",
                    span {
                        class: "skeleton-bar ghost-text",
                        style: "width: {chars}ch; align-self: center;",
                    }
                    // Holds the title's text line.
                    span { "\u{200b}" }
                }
                if hint {
                    // The head pushes a ghost box to its end; the `?` keeps the real one's place
                    // right after the title.
                    span { class: "info-button ghost-box", style: "margin-left: var(--space-2);", "?" }
                }
                // The buttons sit right after the title, as the real ones do, rather than at the
                // head's end.
                if let Some(action) = action {
                    span { class: "btn-action ghost-box", style: "margin-left: 0;", {action} }
                }
                if menu {
                    span { class: "btn-action btn-icon more-menu-button ghost-box", style: "margin-left: 0;" }
                }
            }
            div { class: "deck-fold-body",
                div { class: "deck-fold-inner", {children} }
            }
        }
    }
}

/// The section's classes: an open fold's, so its body shows what spills past its edge, then
/// `extra` when given.
fn joined(extra: &str) -> String {
    if extra.is_empty() {
        "deck-fold".to_owned()
    } else {
        format!("deck-fold {extra}")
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
    fn a_section_is_a_plain_heading_over_its_body() {
        let html = render(|| {
            rsx! {
                PlainSection { title: "Colors", hint: rsx! { button { "?" } }, class: "row-enter", "body" }
            }
        });
        assert!(
            html.contains(r#"<section class="deck-fold row-enter">"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<h2 class="group-heading">Colors</h2>"#),
            "{html}"
        );
        assert!(html.contains(">body<"), "{html}");
        for fold in [
            "folded",
            "role=\"button\"",
            "aria-expanded",
            "deck-fold-toggle",
        ] {
            assert!(!html.contains(fold), "{fold}: {html}");
        }
    }

    #[test]
    fn the_head_runs_title_hint_swipe_then_the_dots_with_no_red_control_at_rest() {
        let html = render(|| {
            rsx! {
                PlainSection {
                    title: "Suggested",
                    hint: rsx! { button { class: "info-button", "?" } },
                    actions: rsx! {
                        button { "Swipe" }
                        MoreMenu {
                            id: "demo-more",
                            items: vec![MoreMenuItem::danger("Clear skips", Callback::new(|()| {}))],
                        }
                    },
                    "rows"
                }
            }
        });
        let head = html
            .split_once(r#"<div class="deck-fold-body""#)
            .map_or("", |(head, _)| head);
        let title = head
            .find(r#"<h2 class="group-heading">"#)
            .unwrap_or(usize::MAX);
        let hint = head.find(r#"class="info-button""#).unwrap_or(usize::MAX);
        let swipe = head.find(">Swipe<").unwrap_or(usize::MAX);
        let dots = head
            .find(r#"class="btn-action btn-icon more-menu-button""#)
            .unwrap_or(usize::MAX);
        assert!(
            title < hint && hint < swipe && swipe < dots && dots < usize::MAX,
            "{head}"
        );
        let (at_rest, _menu) = head.split_once("more-menu-popout").unwrap_or((head, ""));
        for red in ["danger", "Clear skips"] {
            assert!(!at_rest.contains(red), "{red} at rest: {at_rest}");
        }
    }

    #[test]
    fn a_ghost_runs_its_title_hint_swipe_and_dots_boxes_in_order() {
        let html = render(|| {
            rsx! { PlainSectionGhost { chars: 9, hint: true, action: "Swipe", menu: true, "body" } }
        });
        let title = html.find("width: 9ch").unwrap_or(usize::MAX);
        let hint = html.find("info-button ghost-box").unwrap_or(usize::MAX);
        let swipe = html
            .find(r#"<span class="btn-action ghost-box""#)
            .unwrap_or(usize::MAX);
        let dots = html
            .find(r#"<span class="btn-action btn-icon more-menu-button ghost-box""#)
            .unwrap_or(usize::MAX);
        assert!(
            title < hint && hint < swipe && swipe < dots && dots < usize::MAX,
            "{html}"
        );
    }

    #[test]
    fn a_ghost_has_no_heading_and_no_words() {
        let html = render(|| rsx! { PlainSectionGhost { chars: 6, hint: true, "body" } });
        assert!(!html.contains("<h2"), "{html}");
        assert!(html.contains("info-button ghost-box"), "{html}");
        assert!(
            html.contains(">body<") && !html.contains("folded"),
            "{html}"
        );
    }
}
