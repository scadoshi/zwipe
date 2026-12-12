//! A section that never folds: Home's section head (an `h2` and its `?`) over a body that is
//! always shown. The body sits in an open fold's body blocks, so card rows, charts and tables
//! read and enter as they do under a fold's head.

use dioxus::prelude::*;

/// A section titled `title`: the `h2`, then `hint` (its `?`), over `children`. `class` joins the
/// section's classes.
#[component]
pub fn PlainSection(
    #[props(into)] title: String,
    /// The title's `?`, right after the heading.
    #[props(default)]
    hint: Option<Element>,
    #[props(default)] class: &'static str,
    children: Element,
) -> Element {
    rsx! {
        section { class: joined(class),
            div { class: "home-section-head",
                h2 { class: "group-heading", {title} }
                {hint}
            }
            div { class: "deck-fold-body",
                div { class: "deck-fold-inner", {children} }
            }
        }
    }
}

/// A [`PlainSection`] while it loads: a title `chars` wide as a ghost bar and, when `hint`, the
/// `?` in its own box, over `children`, the body's ghosts. A ghost's title has no words yet, so
/// it is no heading.
#[component]
pub fn PlainSectionGhost(
    chars: usize,
    #[props(default)] hint: bool,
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
