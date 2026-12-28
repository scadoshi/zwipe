//! Send to is a small choice, so it opens as a small kit panel out of its button at every width,
//! not as a drawer or a screen over the page: a panel head with a close button, the title and
//! the boards, then the decks as chips. While the decks load it draws ghost
//! chips in the deck chips' place. It has no filter field, however many decks there are.

use components::SendToPopup;
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_ui::send_to::{FILTER_PAST, Target};

/// Renders `app` once its effects have run.
fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    for _ in 0..4 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

/// `count` decks named `Deck 1` on.
fn decks(count: usize) -> Vec<Target> {
    (1..=count)
        .map(|n| Target {
            id: Uuid::from_u128(u128::try_from(n).unwrap_or_default()),
            name: format!("Deck {n}"),
        })
        .collect()
}

#[test]
fn send_to_opens_as_a_small_panel_not_a_drawer() {
    let html = render(|| {
        let open = use_signal(|| true);
        rsx! {
            SendToPopup { open, decks: Some(decks(3)), current: None, on_send: move |_| {} }
        }
    });
    assert!(html.contains("send-to nav-dropdown-open"), "open: {html}");
    assert!(
        html.contains("nav-dropdown-backdrop"),
        "a click-away layer: {html}"
    );
    assert!(
        html.contains(r#"class="panel-card send-to-body""#),
        "a kit panel: {html}"
    );
    assert!(!html.contains("<hr"), "no rule inside the panel: {html}");
    assert!(!html.contains("bottom-sheet"), "no drawer: {html}");
    assert!(
        !html.contains("picker-screen"),
        "no screen over the page: {html}"
    );
    let head = html
        .split(r#"class="send-to-head""#)
        .nth(1)
        .and_then(|rest| rest.split(r#"class="panel-body""#).next())
        .unwrap_or_default();
    let close = head.find(r#"aria-label="Close""#);
    let title = head.find(r#"<h2 class="panel-title">Send to</h2>"#);
    let boards = head.find("send-to-boards");
    assert!(
        close.is_some_and(|c| title.is_some_and(|t| boards.is_some_and(|b| c < t && t < b))),
        "the head runs close, title, boards: {head}"
    );
    let body = html
        .split(r#"class="panel-body""#)
        .nth(1)
        .unwrap_or_default();
    assert_eq!(body.matches("Deck ").count(), 3, "each deck a chip: {body}");
}

#[test]
fn a_closed_popup_stays_laid_out_without_its_click_away_layer() {
    let html = render(|| {
        let open = use_signal(|| false);
        rsx! {
            SendToPopup { open, decks: None, current: None, on_send: move |_| {} }
        }
    });
    assert!(!html.contains("nav-dropdown-open"), "{html}");
    assert!(
        html.contains("send-to-popup"),
        "mounted, so it can fade out: {html}"
    );
    assert!(!html.contains("nav-dropdown-backdrop"), "{html}");
}

#[test]
fn loading_draws_ghost_rows_in_place_of_the_decks() {
    let html = render(|| {
        let open = use_signal(|| true);
        rsx! {
            SendToPopup { open, decks: None, current: None, on_send: move |_| {} }
        }
    });
    assert!(html.contains(r#"aria-busy="true""#), "{html}");
    assert_eq!(
        html.matches("chip skeleton-bar skeleton-chip send-to-ghost")
            .count(),
        zwipe_ui::send_to::FIRST_GHOSTS,
        "before any load, the first guess: {html}"
    );
    assert!(!html.contains("Deck "), "{html}");
    assert!(
        !html.contains("send-to-ghost-bar"),
        "each ghost is an empty chip, nothing drawn inside: {html}"
    );
}

#[test]
fn there_is_no_filter_however_many_decks() {
    let html = render(|| {
        let open = use_signal(|| true);
        rsx! {
            SendToPopup { open, decks: Some(decks(FILTER_PAST + 5)), current: None, on_send: move |_| {} }
        }
    });
    assert!(!html.contains("<input"), "{html}");
    assert!(!html.contains("send-to-search"), "{html}");
}

#[test]
fn the_deck_the_user_is_on_is_left_out() {
    let html = render(|| {
        let open = use_signal(|| true);
        rsx! {
            SendToPopup {
                open,
                decks: Some(decks(2)),
                current: Some(Uuid::from_u128(1)),
                on_send: move |_| {},
            }
        }
    });
    assert!(!html.contains("Deck 1<"), "{html}");
    assert!(html.contains("Deck 2"), "{html}");
}

#[test]
fn decks_that_could_not_load_say_so_with_retry_in_place_of_the_ghosts() {
    let html = render(|| {
        let open = use_signal(|| true);
        rsx! {
            SendToPopup { open, decks: None, current: None, on_send: move |_| {}, failed: true }
        }
    });
    assert!(html.contains("load-failed"), "{html}");
    assert!(html.contains("Retry"), "{html}");
    assert!(!html.contains(r#"aria-busy="true""#), "{html}");
}

#[test]
fn decks_held_stay_listed_when_a_refresh_fails() {
    let html = render(|| {
        let open = use_signal(|| true);
        rsx! {
            SendToPopup { open, decks: Some(decks(2)), current: None, on_send: move |_| {}, failed: true }
        }
    });
    assert!(html.contains("Deck 2"), "{html}");
    assert!(!html.contains("load-failed"), "{html}");
}
