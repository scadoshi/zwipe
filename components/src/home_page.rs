//! Home's page, which the app and the web draw alike: one header line holding the screen's title
//! (left to the header bar where that carries it), the counts under their Activity heading with its You | All pair and the Playstyle colors bar,
//! then the hand, then Recent decks with Explore beside it (under it on a phone), then the week
//! chart. Sections are a heading and space, never boxes. The layout is the `.home-page` rules in `magic.css`.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_ui::home::{Figures, Scope};
use zwipe_ui::screens::home::{
    self, DeckShape, Destination, Explore, Hand, HandCard, PlayStyle, Presence, RecentDecks,
    Sections, WeekView,
};
use zwipe_ui::shortcuts::CardReadKey;
use zwipe_ui::timing::HOME_HOLD;

use crate::sleep::sleep;
use crate::{
    HomeColors, HomeCounts, HomeExplore, HomeHand, HomeRecentDecks, HomeWeek, ScreenTitle,
    use_title_in_header,
};

/// Home's page from its model's parts, the screen's one `h1` included, so the host draws no title
/// of its own on the page; where the header bar carries the title
/// ([`TitleInHeader`](crate::TitleInHeader)) the line starts with the counts and the host puts the
/// title in the bar. `on_hint` is the title's "?". `href` gives a destination's address for each link
/// and `on_go` goes there; `on_scope` picks the counts' scope, `counts_failed` is what they say when they could not load, `on_retry_counts`, `on_retry_decks`,
/// `on_retry_play_style` and `on_retry_week` fetch a failed part again, `on_colors_info` opens the colors bar's
/// hint, `on_inspect` takes the hand card to lift and `on_card_key` the hand's card keys ([`HomeHand`]) with `faces` the face each hand card shows and `on_step` the card a hand key moved to, and `on_flavor_expired` fires
/// once when the featured card's countdown reaches zero.
///
/// `deck_ghosts` is how many rows Recent decks loads as and `deck_shapes` what they stand like
/// ([`HomeRecentDecks`]). `week_key` is whether the week chart loads with its key ([`HomeWeek`]).
///
/// `sections` says which of the counts, the colors bar and the week the user has anything for.
/// One they have nothing for is left out and what follows takes its place; while that is unknown
/// the hand and all under it stay hidden, so they are first seen where they stay. `hand_unplaced`
/// hides them too, while the hand's own size is unknown ([`home::State::hand_unplaced`]). Neither
/// hides them past [`HOME_HOLD`], so a request that never answers leaves the page in its loading
/// shapes, not blank.
#[component]
pub fn HomePage(
    figures: Figures,
    scope: Scope,
    hand: Hand,
    decks: RecentDecks,
    #[props(default = home::LATEST_DECKS)] deck_ghosts: usize,
    #[props(default)] deck_shapes: Vec<DeckShape>,
    explore: Explore,
    play_style: PlayStyle,
    week: WeekView,
    #[props(default = true)] week_key: bool,
    href: Callback<Destination, String>,
    on_hint: EventHandler,
    on_go: EventHandler<Destination>,
    on_scope: EventHandler<Scope>,
    on_retry_decks: EventHandler,
    on_retry_play_style: EventHandler,
    on_colors_info: EventHandler,
    on_inspect: EventHandler<HandCard>,
    on_flavor_expired: EventHandler,
    #[props(default)] counts_failed: Option<&'static str>,
    #[props(default)] on_retry_counts: Option<EventHandler>,
    #[props(default)] on_retry_week: Option<EventHandler>,
    #[props(default)] on_card_key: Option<EventHandler<(CardReadKey, HandCard)>>,
    #[props(default)] faces: Option<Signal<HashMap<Uuid, usize>>>,
    #[props(default)] on_step: Option<EventHandler<HandCard>>,
    #[props(default)] sections: Sections,
    #[props(default)] hand_unplaced: bool,
) -> Element {
    let in_header = use_title_in_header();
    // Until every section's word is in, all of them stand as loading, so they leave together.
    let mut overdue = use_signal(|| false);
    use_future(move || async move {
        sleep(HOME_HOLD).await;
        overdue.set(true);
    });
    let waiting = sections.waiting() || (hand_unplaced && !overdue());
    let has_activity = waiting || sections.activity != Presence::Nothing;
    let has_play_style = waiting || sections.play_style != Presence::Nothing;
    let play_style = if waiting && play_style == PlayStyle::Empty {
        PlayStyle::Loading
    } else {
        play_style
    };
    let new = sections.none() && !waiting;
    let class = if new {
        "home-page home-new"
    } else if waiting && !overdue() {
        "home-page home-waiting"
    } else {
        "home-page"
    };
    rsx! {
        div { class,
            if !(in_header && new) {
                div { class: "home-head",
                    div { class: "home-head-start",
                        if !in_header {
                            ScreenTitle { title: home::TITLE, on_hint: move |()| on_hint.call(()) }
                        }
                        if has_activity {
                            HomeCounts {
                                figures,
                                scope,
                                href,
                                on_go,
                                on_scope,
                                failed: counts_failed,
                                on_retry: on_retry_counts,
                            }
                        }
                    }
                    if has_play_style {
                        HomeColors {
                            play_style,
                            href,
                            on_go,
                            on_info: on_colors_info,
                            on_retry: on_retry_play_style,
                        }
                    }
                }
            }
            HomeHand { hand, href, on_go, on_inspect, on_flavor_expired, on_card_key, faces, on_step }
            div { class: "home-split",
                div { class: "home-split-main",
                    HomeRecentDecks {
                        decks,
                        ghosts: deck_ghosts,
                        shapes: deck_shapes,
                        href,
                        on_go,
                        on_retry: on_retry_decks,
                        plain: new,
                    }
                }
                if has_activity {
                    HomeWeek { week, ghost_key: week_key, on_retry: on_retry_week }
                }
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

    /// The page for `sections`, its title in the header bar when `in_header`.
    fn with(sections: Sections, in_header: bool) -> String {
        crate::test_render::render(move || {
            let held = use_signal(|| in_header);
            use_context_provider(|| crate::TitleInHeader(held.into()));
            rsx! {
                HomePage {
                    figures: Figures::ZERO,
                    scope: Scope::OnlyMe,
                    hand: Hand::Loading,
                    decks: RecentDecks::Empty,
                    explore: Explore { guide: None, whats_new: None },
                    play_style: PlayStyle::Empty,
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
                    sections,
                }
            }
        })
    }

    #[test]
    fn a_new_accounts_page_starts_with_the_hand_and_says_no_decks_in_plain_text() {
        let none = Sections {
            activity: Presence::Nothing,
            play_style: Presence::Nothing,
        };
        let html = with(none, /* in_header */ true);
        for left_out in [
            "home-head",
            "home-counts",
            "home-colors",
            "home-week",
            "chip-note",
        ] {
            assert!(!html.contains(left_out), "{left_out}: {html}");
        }
        assert!(html.contains("home-new"), "{html}");
        assert!(html.contains(home::NO_DECKS), "{html}");
        let wide = with(none, /* in_header */ false);
        assert_eq!(wide.matches("<h1").count(), 1, "{wide}");
        assert!(!wide.contains("home-counts"), "{wide}");
    }

    #[test]
    fn an_unknown_account_hides_the_hand_until_its_place_is_known() {
        let html = with(
            Sections {
                activity: Presence::Unknown,
                play_style: Presence::Nothing,
            },
            /* in_header */ true,
        );
        assert!(html.contains("home-colors"), "they leave together: {html}");
        assert!(!html.contains(home::NO_PLAY_STYLE), "{html}");
        assert!(html.contains("home-waiting"), "{html}");
        assert!(html.contains("home-counts"), "{html}");
    }

    #[test]
    fn each_section_goes_on_its_own() {
        let html = with(
            Sections {
                activity: Presence::Something,
                play_style: Presence::Nothing,
            },
            /* in_header */ true,
        );
        assert!(html.contains("home-counts"), "{html}");
        assert!(html.contains("home-week"), "{html}");
        assert!(!html.contains("home-colors"), "{html}");
        assert!(html.contains("chip-note"), "{html}");
        assert!(!html.contains("home-new"), "{html}");
    }

    #[test]
    fn a_hand_with_no_place_yet_keeps_a_new_accounts_page_waiting() {
        let page = |hand_unplaced| {
            crate::test_render::render(move || {
                rsx! {
                    HomePage {
                        figures: Figures::ZERO,
                        scope: Scope::OnlyMe,
                        hand: Hand::Loading,
                        decks: RecentDecks::Empty,
                        explore: Explore { guide: None, whats_new: None },
                        play_style: PlayStyle::Empty,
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
                        sections: Sections {
                            activity: Presence::Nothing,
                            play_style: Presence::Nothing,
                        },
                        hand_unplaced,
                    }
                }
            })
        };
        assert!(page(true).contains("home-page home-waiting"));
        assert!(page(false).contains("home-page home-new"));
    }

    /// Lets `dom`'s tasks run for `time` on the paused clock.
    async fn run_for(dom: &mut VirtualDom, time: std::time::Duration) {
        let mut over = std::pin::pin!(tokio::time::sleep(time));
        loop {
            tokio::select! {
                () = dom.wait_for_work() => {
                    dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
                }
                () = &mut over => return,
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_reply_that_never_comes_hides_the_page_only_so_long() {
        fn app(sections: Sections) -> Element {
            rsx! {
                HomePage {
                    figures: Figures::ZERO,
                    scope: Scope::OnlyMe,
                    hand: Hand::Loading,
                    decks: RecentDecks::Empty,
                    explore: Explore { guide: None, whats_new: None },
                    play_style: PlayStyle::Empty,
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
                    sections,
                    hand_unplaced: true,
                }
            }
        }
        for (presence, settled) in [
            (Presence::Nothing, "home-page home-new"),
            (Presence::Unknown, "\"home-page\""),
        ] {
            let sections = Sections {
                activity: presence,
                play_style: presence,
            };
            let mut dom = VirtualDom::new_with_props(app, sections);
            dom.rebuild_in_place();
            let moment = std::time::Duration::from_millis(50);
            run_for(&mut dom, HOME_HOLD.saturating_sub(moment)).await;
            assert!(dioxus_ssr::render(&dom).contains("home-waiting"));
            run_for(&mut dom, moment.saturating_mul(2)).await;
            let html = dioxus_ssr::render(&dom);
            assert!(!html.contains("home-waiting"), "{html}");
            assert!(html.contains(settled), "{html}");
        }
    }
}
