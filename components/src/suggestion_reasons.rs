//! Why a commander was suggested, which the app and the web draw under a suggestion, and the two
//! contexts a screen provides so its tag reveals describe a tag and open its examples.

use dioxus::prelude::*;
use zwipe_core::http::contracts::suggestions::HttpSuggestionReasons;
use zwipe_ui::commander::deal;
use zwipe_ui::screens::playstyle::{self as model, SHARES_TAGS, WHY};

use crate::{CardRoleChips, Chip, FoldCaret};

/// Context: an oracle tag's description by slug, for the tag reveals. A screen that holds the
/// catalog provides it; elsewhere tags stay plain chips.
#[derive(Clone, Copy)]
#[expect(
    missing_debug_implementations,
    reason = "a context holding a callback, which has no Debug"
)]
pub struct OtagDescribe(pub Callback<String, Option<String>>);

/// Context: opens the example cards for a tag slug, from a reveal's Examples button. The screen
/// that owns the overlay provides it.
#[derive(Clone, Copy)]
#[expect(
    missing_debug_implementations,
    reason = "a context holding a callback, which has no Debug"
)]
pub struct OtagExamplesOpen(pub Callback<String>);

/// The "Why this commander?" block under a suggestion, folded under its chip in a list row and in
/// the swipe's card details alike, shut on mount: the shared oracle tags grouped by card role,
/// then one bullet per shared color. With neither it draws nothing, unless `popular`, which
/// words a suggestion that shares no tag as [`deal::POPULAR_REASON`]. A tapped tag reveals
/// through `describe_tag` and `on_examples`, else the [`OtagDescribe`] and [`OtagExamplesOpen`]
/// contexts.
#[component]
pub fn SuggestionReasons(
    reasons: HttpSuggestionReasons,
    deck_count: u32,
    #[props(default)] popular: bool,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
) -> Element {
    let mut reasons_open = use_signal(|| false);
    let context_describe = try_use_context::<OtagDescribe>().map(|d| d.0);
    let context_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let describe_tag = describe_tag.or(context_describe);
    let on_examples = on_examples.or(context_examples);
    let (tags, colors) = match model::reasons(&reasons, deck_count) {
        Some(model::Reasons { tags, colors }) => (tags, colors),
        None if popular => (None, Vec::new()),
        None => return rsx! {},
    };
    rsx! {
        div { class: "card-detail-footer",
            // A fold, not a filter: open turns the caret and keeps the chip's neutral fill, since
            // accent means something picked.
            Chip {
                selected: false,
                onclick: move |evt: MouseEvent| {
                    evt.stop_propagation();
                    reasons_open.toggle();
                },
                FoldCaret { class: if reasons_open() { "chip-fold-arrow expanded" } else { "chip-fold-arrow" } }
                {WHY}
            }
            // The bullets stay mounted and ease open and shut under the chip.
            div {
                class: if reasons_open() { "collapsible open" } else { "collapsible" },
                inert: (!reasons_open()).then_some(true),
                div { class: "collapsible-inner",
                    ul { class: "card-detail-bullets",
                        if let Some(tags) = tags {
                            li {
                                {SHARES_TAGS}
                                CardRoleChips {
                                    roles: tags.roles,
                                    tags_by_role: tags.by_role,
                                    other_tags: tags.other,
                                    describe_tag,
                                    on_examples,
                                    show_label: false,
                                }
                            }
                        } else if popular {
                            li { {deal::POPULAR_REASON} }
                        }
                        for line in colors {
                            li { key: "{line}", "{line}" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::http::contracts::suggestions::HttpSharedTag;

    use super::*;

    fn render(tags: bool, popular: bool) -> String {
        #[component]
        fn Reasons(tags: bool, popular: bool) -> Element {
            let reasons = HttpSuggestionReasons {
                tags: if tags {
                    vec![HttpSharedTag {
                        slug: "treasure".to_owned(),
                        role: Some("ramp".to_owned()),
                    }]
                } else {
                    Vec::new()
                },
                colors: Vec::new(),
            };
            rsx! { SuggestionReasons { reasons, deck_count: 2, popular } }
        }
        let mut dom = VirtualDom::new_with_props(Reasons, ReasonsProps { tags, popular });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn popular_with_no_reason_reads_popular_under_the_why_chip() {
        let html = render(false, true);
        assert!(html.contains(WHY), "{html}");
        assert!(html.contains(deal::POPULAR_REASON), "{html}");
    }

    #[test]
    fn no_reason_and_not_popular_draws_nothing() {
        assert_eq!(render(false, false), "");
    }

    #[test]
    fn shared_tags_read_as_shared_even_when_popular() {
        let html = render(true, true);
        assert!(html.contains(SHARES_TAGS), "{html}");
        assert!(!html.contains(deal::POPULAR_REASON), "{html}");
    }
}
