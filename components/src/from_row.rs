//! A swipe screen's From row, in flow above the card: the From label, a choice chip per source
//! with the picked one filled, then the last swipe's words at the row's right end. The web and the
//! app draw it on Add, Remove and the commander swipe. Where one line is too narrow the words wrap
//! under the chips. A screen with nothing to pick from takes the same line as a [`LastRow`].

use dioxus::prelude::*;
use zwipe_ui::screens::add_cards::{FROM, Source};
use zwipe_ui::screens::remove_cards::BoardFilter;

use crate::{Chip, ChipGhost, ConfirmWords};

/// A pile a From row picks between.
pub trait FromSource: Copy + PartialEq + 'static {
    /// Every source, in the row's order.
    fn choices() -> &'static [Self];
    /// The source's chip label.
    fn chip(self) -> &'static str;
}

impl FromSource for Source {
    fn choices() -> &'static [Self] {
        &Self::ALL
    }

    fn chip(self) -> &'static str {
        self.label()
    }
}

impl FromSource for BoardFilter {
    fn choices() -> &'static [Self] {
        &Self::ALL
    }

    fn chip(self) -> &'static str {
        self.label()
    }
}

/// What a tap on `tapped` picks: it, unless it is already `picked`.
fn pick<T: FromSource>(picked: T, tapped: T) -> Option<T> {
    (tapped != picked).then_some(tapped)
}

/// From and a chip per source, `picked` filled, then `said`, the last swipe's words (none at the
/// pile's end). A tap on another chip calls `on_pick` with its source. While `loading`, From and
/// the chips are ghosts.
#[component]
pub fn FromRow<T: FromSource>(
    picked: T,
    on_pick: EventHandler<T>,
    said: Option<(u32, String)>,
    at_end: bool,
    #[props(default)] loading: bool,
) -> Element {
    rsx! {
        div { class: "swipe-source-row",
            span { class: "swipe-source-chips",
                span {
                    class: if loading { "chip-row-label ghost-box" } else { "chip-row-label" },
                    "{FROM}"
                }
                for &source in T::choices() {
                    if loading {
                        ChipGhost { label: source.chip(), selected: source == picked }
                    } else {
                        Chip {
                            selected: source == picked,
                            onclick: move |_| {
                                if let Some(source) = pick(picked, source) {
                                    on_pick.call(source);
                                }
                            },
                            "{source.chip()}"
                        }
                    }
                }
            }
            ConfirmWords { said, at_end }
        }
    }
}

/// The top row of a swipe screen with no sources to pick from: the same line a [`FromRow`] takes,
/// holding only `said`, the last swipe's words, at its right end (their place kept unseen until
/// there are some), so the card under it starts where it does under a From row.
#[component]
pub fn LastRow(said: Option<(u32, String)>, #[props(default)] at_end: bool) -> Element {
    rsx! {
        div { class: "swipe-source-row",
            ConfirmWords { said, at_end }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::dioxus_core::NoOpMutations;

    use super::*;

    fn render(loading: bool, said: Option<(u32, String)>) -> String {
        fn app(props: (bool, Option<(u32, String)>)) -> Element {
            rsx! {
                FromRow {
                    picked: BoardFilter::Maybeboard,
                    on_pick: |_| {},
                    said: props.1,
                    at_end: false,
                    loading: props.0,
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(app, (loading, said));
        dom.rebuild(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn every_source_shows_as_its_own_chip_with_the_picked_one_selected() {
        let html = render(false, None);
        let labels: Vec<usize> = BoardFilter::ALL
            .iter()
            .map(|b| html.find(&format!(">{}<", b.label())).expect("each shows"))
            .collect();
        assert!(
            html.find(">From<")
                .is_some_and(|from| Some(&from) < labels.first()),
            "From leads: {html}"
        );
        assert!(labels.is_sorted(), "in order: {html}");
        assert_eq!(
            html.matches(r#"class="chip selected""#).count(),
            1,
            "one picked: {html}"
        );
    }

    #[test]
    fn a_loading_row_draws_ghosts_in_place_of_from_and_the_chips() {
        let html = render(true, None);
        assert_eq!(
            html.matches("ghost-box").count(),
            BoardFilter::ALL.len() + 1,
            "From and each chip a ghost: {html}"
        );
        assert!(
            html.contains(r#"class="chip-row-label ghost-box""#),
            "{html}"
        );
    }

    #[test]
    fn the_last_swipe_s_words_end_the_row() {
        let html = render(false, Some((1, "Added".to_owned())));
        let chips = html.find("swipe-source-chips").expect("chips");
        let words = html.find(">Added<").expect("the word shows");
        assert!(chips < words, "{html}");
    }

    #[test]
    fn a_tap_picks_another_source_and_the_picked_one_does_nothing() {
        assert_eq!(
            pick(Source::Search, Source::Maybeboard),
            Some(Source::Maybeboard)
        );
        assert_eq!(pick(Source::Search, Source::Search), None);
        assert_eq!(
            pick(BoardFilter::Deck, BoardFilter::Sideboard),
            Some(BoardFilter::Sideboard)
        );
    }
}
