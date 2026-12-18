//! A card role's oracle tags as chips, each tappable for its description and
//! Examples button eased open beneath them. Shared by the role charts that
//! reveal tags under a tapped role: the Playstyle screen's Card roles, the
//! deck view's Roles chart and the shared deck page's.

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::oracle_tag;

use crate::kept::use_kept_if;

/// An oracle tag's description with its Examples button.
///
/// `describe_tag` resolves the description; a missing callback, or one that
/// returns `None`, reads "No description yet". The Examples button shows only
/// with `on_examples` set, which the app passes and the site does not.
#[component]
pub fn OtagDef(
    slug: String,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
) -> Element {
    let def = describe_tag
        .and_then(|cb| cb.call(slug.clone()))
        .unwrap_or_else(|| "No description yet".to_string());
    rsx! {
        div { class: "otag-def",
            p { class: "otag-def-text", "{def}" }
            if let Some(handler) = on_examples {
                button {
                    class: "otag-examples-btn",
                    onclick: move |evt| {
                        evt.stop_propagation();
                        handler.call(slug.clone());
                    },
                    "Examples"
                }
            }
        }
    }
}

/// What a role with no oracle tags behind it opens, in the gray bubble a tag's description
/// opens in: one line, `scope` naming where it has none (" on this card", or "" for a chart
/// over many cards).
#[component]
pub fn NoRoleTags(
    #[props(default)] scope: &'static str,
) -> Element {
    rsx! {
        div { class: "otag-reveal-block",
            div { class: "otag-def",
                p { class: "otag-def-text", "No Oracle tags for this role{scope}" }
            }
        }
    }
}

/// A tapped role's oracle tags as chips, each tappable for its [`OtagDef`]
/// eased open beneath them, one at a time, the "Why this commander?" chips'
/// reveal. A role with no tags opens a [`NoRoleTags`] note instead.
#[component]
pub fn RoleTags(
    tags: Vec<String>,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
    /// The slot that keeps the open tag for Back ([`KeptChips`](crate::KeptChips)); none starts it closed every visit.
    #[props(default)]
    kept: Option<String>,
) -> Element {
    if tags.is_empty() {
        return rsx! {
            NoRoleTags {}
        };
    }
    let mut open_tag: Signal<Option<String>> = use_kept_if(kept, || None);
    // Names the block, so an opened description scrolls into view within its scroller.
    let block = use_hook(Uuid::new_v4);
    // The last opened tag, kept through a close so its description eases out.
    let mut shown_tag: Signal<Option<String>> = use_signal(|| open_tag.peek().clone());
    let open = open_tag().filter(|slug| tags.contains(slug));
    let shown = shown_tag().filter(|slug| tags.contains(slug));
    let reveal_class = if open.is_some() {
        "keyword-reveal open"
    } else {
        "keyword-reveal"
    };
    rsx! {
        div { class: "otag-reveal-block", "data-reveal": "{block}",
            div { class: "card-detail-meta card-detail-otags",
                for tag in tags.iter().cloned() {
                    {
                        let slug = tag.clone();
                        rsx! {
                            button {
                                key: "{tag}",
                                class: if open.as_deref() == Some(tag.as_str()) { "chip selected" } else { "chip" },
                                onclick: move |evt| {
                                    evt.stop_propagation();
                                    if open_tag().as_deref() == Some(slug.as_str()) {
                                        open_tag.set(None);
                                    } else {
                                        open_tag.set(Some(slug.clone()));
                                        shown_tag.set(Some(slug.clone()));
                                        document::eval(&reveal_into_view_js(&open_reveal_under(block)));
                                    }
                                },
                                {oracle_tag::display_name(&tag)}
                            }
                        }
                    }
                }
            }
            div { class: "{reveal_class}",
                div { class: "keyword-reveal-inner",
                    if let Some(slug) = shown {
                        OtagDef { slug, describe_tag, on_examples }
                    }
                }
            }
        }
    }
}

/// How long a tag's description takes to ease open, in milliseconds, a frame over the
/// `keyword-reveal` transition.
const REVEAL_OPEN_MS: u32 = 300;

/// The open reveal under the element named `block` by its `data-reveal`.
pub(crate) fn open_reveal_under(block: Uuid) -> String {
    format!("[data-reveal=\"{block}\"] .keyword-reveal.open")
}

/// Scrolls the first open reveal matching `reveal` into view within its scroller once it has
/// eased open, so what it opened (a description's Examples button, a role's tags) never sits
/// below the fold of the drawer or page it opened in.
pub(crate) fn reveal_into_view_js(reveal: &str) -> String {
    format!(
        "setTimeout(() => {{ const r = document.querySelector('{reveal}'); if (r) r.scrollIntoView({{ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }}); }}, {REVEAL_OPEN_MS});"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opened_description_scrolls_into_view_after_it_eases_open() {
        let js = reveal_into_view_js(&open_reveal_under(Uuid::nil()));
        assert!(
            js.contains(&format!(
                "[data-reveal=\"{}\"] .keyword-reveal.open",
                Uuid::nil()
            )),
            "{js}"
        );
        assert!(js.contains("block: 'nearest'"), "{js}");
        assert!(js.contains(&format!("}}, {REVEAL_OPEN_MS});")), "{js}");
    }
}
