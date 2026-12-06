//! A details panel's ghost can end with what the loaded panel ends with: a swipe screen's stats,
//! ghost and folded shut as the loaded panel's are, so the panel keeps its height when the card
//! lands.

use components::{CardDetailsPanelSkeleton, CardStatsGhost, StatsPlace};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

/// Where `needle` first shows in `html`, or the end when it doesn't.
fn at(html: &str, needle: &str) -> usize {
    html.find(needle).unwrap_or(html.len())
}

#[test]
fn the_ghost_ends_its_body_with_the_host_s_end_before_the_foot() {
    let html = render(|| {
        rsx! {
            CardDetailsPanelSkeleton {
                body_end: rsx! { div { class: "card-details-stats", "end" } },
            }
        }
    });
    let end = at(
        &html,
        r#"<div class="card-details-body-end"><div class="card-details-stats">"#,
    );
    assert!(end < html.len(), "{html}");
    assert!(at(&html, "card-roles") < end, "after the tag rows: {html}");
    assert!(
        end < at(&html, "panel-actions"),
        "inside the body, above the foot: {html}"
    );
}

#[test]
fn without_an_end_the_ghost_draws_none() {
    let html = render(|| rsx! { CardDetailsPanelSkeleton {} });
    assert!(!html.contains("card-details-body-end"), "{html}");
}

#[test]
fn the_details_stats_ghost_is_shut_folds_the_column_s_is_open() {
    let details = render(|| rsx! { CardStatsGhost { leads: false, place: StatsPlace::Details } });
    assert_eq!(
        details.matches(r#"class="deck-fold folded""#).count(),
        2,
        "{details}"
    );
    assert!(
        details.contains("deck-fold-ghost"),
        "the titles ghost: {details}"
    );

    let column = render(|| rsx! { CardStatsGhost { leads: false } });
    assert!(!column.contains("deck-fold folded"), "{column}");
    assert_eq!(
        column.matches(r#"class="deck-fold""#).count(),
        2,
        "{column}"
    );
}

#[test]
fn a_card_that_leads_ghosts_as_a_commander_too() {
    let html = render(|| rsx! { CardStatsGhost { leads: true, place: StatsPlace::Details } });
    assert_eq!(
        html.matches(r#"class="deck-fold folded""#).count(),
        3,
        "{html}"
    );
}
