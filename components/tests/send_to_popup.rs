//! Send to is a small choice, so it opens as a popup by its button in the kit's nav dropdown
//! look at every width, not as a drawer or a screen over the page. While the decks load it draws
//! ghost chips in the deck chips' place, and its filter field shows only past ten decks.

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
fn send_to_opens_as_a_popup_not_a_drawer() {
    let html = render(|| {
        let open = use_signal(|| true);
        rsx! {
            SendToPopup { open, decks: Some(decks(3)), current: None, on_send: move |_| {} }
        }
    });
    assert!(
        html.contains("send-to nav-dropdown-open"),
        "open in the dropdown's state: {html}"
    );
    assert!(
        html.contains("nav-dropdown-content send-to-popup"),
        "the dropdown's panel: {html}"
    );
    assert!(
        html.contains("nav-dropdown-backdrop"),
        "a click-away layer: {html}"
    );
    assert!(!html.contains("bottom-sheet"), "no drawer: {html}");
    assert!(
        !html.contains("picker-screen"),
        "no screen over the page: {html}"
    );
    assert_eq!(
        html.matches("picker-choice").count(),
        3,
        "each deck a chip: {html}"
    );
    assert!(
        html.contains(r#"<span class="stat-chip stat-chip-p1 chip-row-label">Send to</span>"#),
        "the title is a label chip: {html}"
    );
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
        html.matches("chip send-to-ghost").count(),
        zwipe_ui::send_to::FIRST_GHOSTS,
        "before any load, the first guess: {html}"
    );
    assert!(!html.contains("picker-choice"), "{html}");
}

#[test]
fn the_filter_shows_only_past_ten_decks() {
    let few = render(|| {
        let open = use_signal(|| true);
        rsx! {
            SendToPopup { open, decks: Some(decks(FILTER_PAST)), current: None, on_send: move |_| {} }
        }
    });
    assert!(!few.contains("send-to-search"), "{few}");
    let many = render(|| {
        let open = use_signal(|| true);
        rsx! {
            SendToPopup { open, decks: Some(decks(FILTER_PAST + 5)), current: None, on_send: move |_| {} }
        }
    });
    assert!(many.contains(r#"id="send-to-search""#), "{many}");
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
