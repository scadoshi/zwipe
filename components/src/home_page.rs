//! Home's page, which the app and the web draw alike: one header line holding the screen's title
//! (left to the header bar where that carries it), the counts under their Activity heading with its You | All pair and the Playstyle colors bar,
//! then the hand, then Recent decks with Explore beside it (under it on a phone), then the week
//! chart. Sections are a heading and space, never boxes. The layout is the `.home-page` rules in `magic.css`.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_ui::home::{Figures, Scope};
use zwipe_ui::screens::home::{
    self, Destination, Explore, Hand, HandCard, PlayStyle, RecentDecks, WeekView,
};
use zwipe_ui::shortcuts::CardReadKey;

use crate::{
    HomeColors, HomeCounts, HomeExplore, HomeHand, HomeRecentDecks, HomeWeek, ScreenTitle,
    use_title_in_header,
};

/// Home's page from its model's parts, the screen's one `h1` included, so the host draws no title
/// of its own on the page; where the header bar carries the title
/// ([`TitleInHeader`](crate::TitleInHeader)) the line starts with the counts and the host puts the
/// title in the bar. `on_hint` is the title's "?". `href` gives a destination's address for each link
/// and `on_go` goes there; `on_scope` picks the counts' scope, `on_retry_decks` and
/// `on_retry_play_style` fetch a failed part again, `on_colors_info` opens the colors bar's
/// hint, `on_inspect` takes the hand card to lift and `on_card_key` the hand's card keys ([`HomeHand`]) with `faces` the face each hand card shows and `on_step` the card a hand key moved to, and `on_flavor_expired` fires
/// once when the featured card's countdown reaches zero.
#[component]
pub fn HomePage(
    figures: Figures,
    scope: Scope,
    hand: Hand,
    decks: RecentDecks,
    explore: Explore,
    play_style: PlayStyle,
    week: WeekView,
    href: Callback<Destination, String>,
    on_hint: EventHandler,
    on_go: EventHandler<Destination>,
    on_scope: EventHandler<Scope>,
    on_retry_decks: EventHandler,
    on_retry_play_style: EventHandler,
    on_colors_info: EventHandler,
    on_inspect: EventHandler<HandCard>,
    on_flavor_expired: EventHandler,
    #[props(default)] on_card_key: Option<EventHandler<(CardReadKey, HandCard)>>,
    #[props(default)] faces: Option<Signal<HashMap<Uuid, usize>>>,
    #[props(default)] on_step: Option<EventHandler<HandCard>>,
) -> Element {
    let in_header = use_title_in_header();
    rsx! {
        div { class: "home-page",
            div { class: "home-head",
                if !in_header {
                    ScreenTitle { title: home::TITLE, on_hint: move |()| on_hint.call(()) }
                }
                HomeCounts { figures, scope, href, on_go, on_scope }
                HomeColors {
                    play_style,
                    href,
                    on_go,
                    on_info: on_colors_info,
                    on_retry: on_retry_play_style,
                }
            }
            HomeHand { hand, href, on_go, on_inspect, on_flavor_expired, on_card_key, faces, on_step }
            div { class: "home-split",
                div { class: "home-split-main",
                    HomeRecentDecks { decks, href, on_go, on_retry: on_retry_decks }
                }
                HomeWeek { week }
                div { class: "home-split-side",
                    HomeExplore { explore, href, on_go }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(play_style: PlayStyle) -> String {
        crate::test_render::render(move || page(play_style))
    }

    fn page(play_style: PlayStyle) -> Element {
        rsx! {
            HomePage {
                figures: Figures::ZERO,
                scope: Scope::OnlyMe,
                hand: Hand::Loading,
                decks: RecentDecks::Loading,
                explore: Explore { guide: None, whats_new: None },
                play_style,
                week: WeekView::Loading,
                href: Callback::new(|d: Destination| format!("{d:?}")),
                on_hint: move |()| {},
                on_go: move |_| {},
                on_scope: move |_| {},
                on_retry_decks: move |()| {},
                on_retry_play_style: move |()| {},
                on_colors_info: move |()| {},
                on_inspect: move |_| {},
                on_flavor_expired: move |()| {},
            }
        }
    }

    #[test]
    fn where_the_header_carries_the_title_the_line_starts_with_the_counts() {
        let mut dom = VirtualDom::new(|| {
            let held = use_signal(|| true);
            use_context_provider(|| crate::TitleInHeader(held.into()));
            page(PlayStyle::Loading)
        });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(!html.contains("<h1"), "{html}");
        let head = html.find(r#"class="home-head""#);
        let counts = html.find(r#"class="home-counts""#);
        assert!(head.zip(counts).is_some_and(|(h, c)| h < c), "{html}");
    }

    #[test]
    fn the_header_line_holds_the_one_title_the_counts_and_the_colors_bar_in_order() {
        let html = render(PlayStyle::Loading);
        assert_eq!(html.matches("<h1").count(), 1, "{html}");
        let at = |needle: &str| {
            html.find(needle)
                .unwrap_or_else(|| panic!("{needle}: {html}"))
        };
        let head = at(r#"class="home-head""#);
        let title = at(r#"class="screen-title-text""#);
        let counts = at(r#"class="home-counts""#);
        let colors = at(r#"class="home-colors""#);
        let hand = at("home-hand ");
        assert!(
            head < title && title < counts && counts < colors && colors < hand,
            "{html}"
        );
    }

    #[test]
    fn the_week_chart_closes_the_page_under_recent_decks_and_explore() {
        let html = render(PlayStyle::Loading);
        let split = html.find(r#"class="home-split""#);
        let week = html.find(r#"class="home-week""#);
        assert!(split.zip(week).is_some_and(|(s, w)| s < w), "{html}");
    }
}
