//! A swipe screen's From row chips: the From label, then one choice chip per source, the picked one
//! filled. The web and the app draw it above the card on Add, Remove and the commander swipe.

use dioxus::prelude::*;
use zwipe_ui::screens::add_cards::FROM;

use crate::{Chip, ChipGhost};

/// From and a chip per label in `labels`, `picked` filled. A tap on another chip calls `on_pick`
/// with its index; the picked one does nothing. While `loading`, the chips are ghosts.
#[component]
pub fn FromChips(
    labels: Vec<&'static str>,
    picked: usize,
    on_pick: EventHandler<usize>,
    #[props(default)] loading: bool,
) -> Element {
    rsx! {
        span { class: "swipe-source-chips",
            span { class: "stat-chip stat-chip-p1 chip-row-label", "{FROM}" }
            for (at, label) in labels.into_iter().enumerate() {
                if loading {
                    ChipGhost { label: label.to_owned(), selected: at == picked }
                } else {
                    Chip {
                        selected: at == picked,
                        onclick: move |_| {
                            if at != picked {
                                on_pick.call(at);
                            }
                        },
                        "{label}"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::dioxus_core::NoOpMutations;

    use super::*;

    fn render(loading: bool) -> String {
        fn app(props: (bool,)) -> Element {
            rsx! {
                FromChips {
                    labels: vec!["Main", "Maybe", "Side"],
                    picked: 1,
                    on_pick: |_| {},
                    loading: props.0,
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(app, (loading,));
        dom.rebuild(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn every_source_shows_as_its_own_chip_with_the_picked_one_selected() {
        let html = render(false);
        let main = html.find(">Main<").expect("Main shows");
        let maybe = html.find(">Maybe<").expect("Maybe shows");
        let side = html.find(">Side<").expect("Side shows");
        assert!(
            html.find(">From<").is_some_and(|from| from < main),
            "From leads: {html}"
        );
        assert!(main < maybe && maybe < side, "in order: {html}");
        assert_eq!(html.matches("selected").count(), 1, "one picked: {html}");
    }

    #[test]
    fn a_loading_row_draws_ghosts_in_place_of_chips() {
        let html = render(true);
        assert_eq!(
            html.matches("ghost-box").count(),
            3,
            "each chip a ghost: {html}"
        );
    }
}
