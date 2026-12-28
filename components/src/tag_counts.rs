//! A deck's Oracle tags: a button per tag with the cards that carry it, the largest first. A
//! pressed tag opens its description under the buttons it is with, and the tags past the first
//! few fold behind Show more.

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::oracle_tag;

use crate::charts::ChartLabel;
use crate::fold::{FOLD_AT, Fold, SeeMore, fold_split};
use crate::kept::{KeptChips, use_kept_if};
use crate::role_tags::{OtagDef, open_reveal_under, reveal_into_view_js};

/// Whether `tag` is one of the `counts` behind the fold.
fn is_folded(counts: &[(String, usize)], tag: Option<&str>) -> bool {
    let (_, rest) = fold_split(counts, FOLD_AT);
    rest.is_some_and(|rest| rest.iter().any(|(slug, _)| Some(slug.as_str()) == tag))
}

/// The deck's Oracle tags as `(slug, cards)`; nothing without one. `describe_tag` and
/// `on_examples` go to the opened tag's [`OtagDef`].
#[component]
pub fn TagCounts(
    counts: Vec<(String, usize)>,
    /// "?" beside the label.
    #[props(default)]
    hint: Option<Element>,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
) -> Element {
    // A screen that provides [`KeptChips`] gets its open tag back on Back.
    let chips = try_use_context::<KeptChips>();
    let open_tag: Signal<Option<String>> =
        use_kept_if(chips.map(|c| c.slot("charts tag")), || None);
    // Starts open when the open tag sits behind it, so a tag kept for Back shows.
    let mut fold_open = use_signal(|| is_folded(&counts, open_tag.peek().as_deref()));
    let toggle_fold = use_callback(move |()| fold_open.toggle());
    if counts.is_empty() {
        return rsx! {};
    }
    let (first, rest) = fold_split(&counts, FOLD_AT);
    rsx! {
        div { class: "chart-block",
            ChartLabel { text: "Oracle tags", hint }
            TagGroup { tags: first.to_vec(), open_tag, describe_tag, on_examples }
            if let Some(rest) = rest {
                Fold { open: fold_open(),
                    div { class: "tag-counts-rest",
                        TagGroup { tags: rest.to_vec(), open_tag, describe_tag, on_examples }
                    }
                }
                SeeMore { open: fold_open(), on_toggle: toggle_fold }
            }
        }
    }
}

/// `tags` as buttons with the open one's description under them, so opening one moves none of
/// them. `open_tag` is shared by every group, one tag open at a time.
#[component]
fn TagGroup(
    tags: Vec<(String, usize)>,
    mut open_tag: Signal<Option<String>>,
    describe_tag: Option<Callback<String, Option<String>>>,
    on_examples: Option<Callback<String>>,
) -> Element {
    // Names the group, so an opened description scrolls into view within its scroller.
    let group = use_hook(Uuid::new_v4);
    // The last opened tag, kept through a close so its description eases out.
    let mut shown_tag: Signal<Option<String>> = use_signal(|| open_tag.peek().clone());
    let has = |slug: &String| tags.iter().any(|(tag, _)| tag == slug);
    let open = open_tag().filter(has);
    let shown = shown_tag().filter(has);
    let named = shown.is_some().then(|| group.to_string());
    rsx! {
        div { "data-reveal": named,
            div { class: "tag-counts",
                for (slug, count) in tags.iter().cloned() {
                    button {
                        key: "{slug}",
                        class: if open.as_ref() == Some(&slug) { "chip selected" } else { "chip" },
                        onclick: move |event: MouseEvent| {
                            event.stop_propagation();
                            if open_tag().as_ref() == Some(&slug) {
                                open_tag.set(None);
                            } else {
                                open_tag.set(Some(slug.clone()));
                                shown_tag.set(Some(slug.clone()));
                                document::eval(&reveal_into_view_js(&open_reveal_under(group)));
                            }
                        },
                        {oracle_tag::display_name(&slug)}
                        " "
                        span { class: "chip-count", "{count}" }
                    }
                }
            }
            div { class: if open.is_some() { "keyword-reveal open" } else { "keyword-reveal" },
                div { class: "keyword-reveal-inner",
                    if let Some(slug) = shown {
                        OtagDef { slug, describe_tag, on_examples }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten tags, two past the fold.
    fn counts() -> Vec<(String, usize)> {
        (1..=10)
            .rev()
            .zip(0..)
            .map(|(cards, n)| (format!("tag-{n}"), cards))
            .collect()
    }

    #[test]
    fn a_tag_reads_its_name_then_its_count_and_eight_show_before_the_fold() {
        let html = crate::test_render::render(|| rsx! { TagCounts { counts: counts() } });
        assert!(
            html.contains(r#">Tag 0 <span class="chip-count">10</span></button>"#),
            "{html}"
        );
        let (shown, folded) = html.split_once(r#"class="chart-fold""#).expect("a fold");
        assert_eq!(shown.matches(r#"class="chip""#).count(), 8, "{shown}");
        assert_eq!(folded.matches(r#"class="chip""#).count(), 2, "{folded}");
    }

    #[test]
    fn a_kept_tag_behind_the_fold_opens_it_and_one_above_it_or_none_leaves_it_shut() {
        assert!(is_folded(&counts(), Some("tag-9")));
        assert!(!is_folded(&counts(), Some("tag-1")));
        assert!(!is_folded(&counts(), None));
    }
}
