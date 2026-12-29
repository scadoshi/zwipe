//! Tune's popup rows and the end of Cuts: a row is a button with its kind's icon before its
//! label, only for the kinds with a screen, and the end lists the cards cut as the deck page's
//! own rows.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed parse fails the test"
)]

use components::tune::{CIRCLE_BACK, CutsEnd, SCISSORS, TunePopup, WARNING, kind_icon};
use components::{DeckRow, DialogHostView, icons, use_dialog_host, use_overlay_back_stack};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::Board;
use zwipe_ui::deck_cards::keys::{RowInfo, RowKind};
use zwipe_ui::screens::tune_cuts::{CutRow, Kind};

/// A real card as the API serves it, shared with zwipe-ui's tests.
const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

fn card() -> Card {
    serde_json::from_str(CARD_JSON).unwrap()
}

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

/// The end of Cuts with `rows`, `slots` and, when `adds`, the Adds button.
#[component]
fn End(rows: Vec<CutRow>, slots: Option<String>, adds: bool) -> Element {
    rsx! {
        CutsEnd {
            heading: "2 cut",
            rows,
            slots,
            currency: PriceCurrency::Usd,
            on_adds: adds.then(|| EventHandler::new(|()| {})),
            on_done: move |()| {},
        }
    }
}

fn cut_row() -> CutRow {
    CutRow::Card {
        card: Box::new(card()),
        copies: 1,
    }
}

#[test]
fn the_popup_has_one_row_for_each_built_kind_with_its_icon_before_its_label() {
    let html = render(|| {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let dialogs = use_dialog_host();
        use_context_provider(|| dialogs);
        let open = use_signal(|| true);
        rsx! {
            TunePopup { open, runs_left: 3, paused: false, on_pick: move |_| {} }
            DialogHostView {}
        }
    });
    assert_eq!(html.matches("btn tune-choice").count(), Kind::BUILT.len());
    let row = html.split("btn tune-choice").nth(1).unwrap_or_default();
    let row = row.split("</button>").next().unwrap_or_default();
    let icon = row.find(&format!(r#"<path d="{SCISSORS}""#));
    let label = row.find("Cuts");
    assert!(
        row.contains(r#"class="action-dock-icon""#)
            && icon.is_some_and(|i| label.is_some_and(|l| i < l)),
        "the scissors, then the word: {row}"
    );
    for word in ["Adds", "Skips", "Problems"] {
        assert!(!html.contains(word), "no dead {word} button: {html}");
    }
    assert!(html.contains("3 left today"), "{html}");
}

#[test]
fn each_kind_has_its_own_icon() {
    assert_eq!(kind_icon(Kind::Cuts), SCISSORS);
    assert_eq!(kind_icon(Kind::Adds), icons::PLUS);
    assert_eq!(kind_icon(Kind::Skips), CIRCLE_BACK);
    assert_eq!(kind_icon(Kind::Problems), WARNING);
}

#[test]
fn the_end_lists_each_cut_card_as_the_deck_pages_own_row() {
    let end = render(|| {
        rsx! {
            End { rows: vec![cut_row(), CutRow::Loading(Uuid::from_u128(4))], slots: Some("2 open slots".to_owned()), adds: false }
        }
    });
    let deck_page = render(|| {
        let selected: Signal<Option<Uuid>> = use_signal(|| None);
        let face = use_signal(|| 0_usize);
        let faces = use_signal(std::collections::HashMap::new);
        let show_art = use_signal(|| true);
        rsx! {
            DeckRow {
                row: RowInfo { card: card(), qty: 1, kind: RowKind::Main { mvp: false } },
                board: Board::Deck,
                currency: PriceCurrency::Usd,
                selected,
                face,
                faces,
                show_art: Some(show_art),
                actions: None,
            }
        }
    });
    assert!(deck_page.contains("web-deck-row"), "{deck_page}");
    // The row's reveal ids are drawn anew for each row, so the rows are compared up to the first.
    let row = deck_page.split("data-reveal").next().unwrap_or_default();
    assert!(
        row.contains("card-row-collapse"),
        "the row and its details: {row}"
    );
    assert!(end.contains(row), "the same row, not a copy: {end}");
    assert_eq!(
        end.matches("card-row-compact").count(),
        2,
        "one row a card: {end}"
    );
    assert!(
        end.contains(r#"<div class="card-row" aria-hidden="true">"#),
        "a ghost row for the card still loading: {end}"
    );
    let heading = end.find("<h2>2 cut</h2>");
    let list = end.find("cuts-end-list");
    let slots = end.find(r#"<p class="cuts-end-slots">2 open slots</p>"#);
    let done = end.find("Done");
    let in_order = [heading, list, slots, done]
        .windows(2)
        .all(|w| w[0].is_some() && w[0] < w[1]);
    assert!(in_order, "heading, list, slots line, Done: {end}");
    assert!(
        !end.contains("Adds"),
        "no Adds button until it is built: {end}"
    );
}

#[test]
fn nothing_cut_is_a_heading_and_done_with_no_list() {
    let html = render(|| {
        rsx! {
            CutsEnd {
                heading: "Nothing cut",
                rows: Vec::new(),
                slots: None,
                currency: PriceCurrency::Usd,
                on_adds: None,
                on_done: move |()| {},
            }
        }
    });
    assert!(html.contains("<h2>Nothing cut</h2>"), "{html}");
    assert!(!html.contains("cuts-end-list"), "no list: {html}");
    assert!(!html.contains("cuts-end-slots"), "no slots line: {html}");
    assert_eq!(html.matches("<button").count(), 1, "Done alone: {html}");
}

#[test]
fn adds_sits_before_done_once_it_is_offered() {
    let html = render(|| {
        rsx! {
            End { rows: vec![cut_row()], slots: Some("1 open slot".to_owned()), adds: true }
        }
    });
    let actions = html.split("cuts-end-actions").nth(1).unwrap_or_default();
    let adds = actions.find("Adds");
    let done = actions.find("Done");
    assert!(
        adds.is_some_and(|a| done.is_some_and(|d| a < d)),
        "{actions}"
    );
    assert!(
        actions.contains(&format!(r#"<path d="{}""#, icons::PLUS)),
        "its plus before the word: {actions}"
    );
}
