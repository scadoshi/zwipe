//! Send to chooses no finish: a finish is chosen only on Printings. Its popup shows the boards
//! and the decks with no finish chips, and its add names no finish, so the server stores the
//! printing's default (its nonfoil where it has one). A deck that already holds the card refuses
//! the add, so Send to never changes a copy's finish.

#![expect(
    clippy::unwrap_used,
    reason = "a test: the shared fixture card parses, and a panic is the failure report"
)]

use std::cell::RefCell;

use components::{SendTo, SendToPopup};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::Board;
use zwipe_core::http::contracts::deck_card::HttpCreateDeckCard;
use zwipe_ui::send_to::Target;

/// A real card, as the API serves it.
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

thread_local! {
    static SENT: RefCell<Option<HttpCreateDeckCard>> = const { RefCell::new(None) };
}

#[test]
fn the_add_names_no_finish() {
    render(|| {
        let send_to = SendTo {
            open: use_signal(|| false),
            card: use_signal(|| None),
            picked: use_signal(|| false),
            signed_in: use_signal(|| true).into(),
        };
        let sent = card();
        use_hook(|| send_to.open_with(sent.clone(), /* picked */ true));
        let request = send_to.request(&sent, Board::Deck);
        SENT.with(|s| *s.borrow_mut() = Some(request));
        rsx! {}
    });
    let request = SENT.with(|s| s.borrow_mut().take()).unwrap();
    assert_eq!(request.finish, None, "{request:?}");
    let body = serde_json::to_string(&request).unwrap();
    assert!(
        !body.contains("finish"),
        "the body leaves the finish out, as before the field existed: {body}"
    );
}

#[test]
fn the_popup_offers_boards_and_decks_but_no_finish() {
    let html = render(|| {
        let open = use_signal(|| true);
        let decks = vec![Target {
            id: uuid::Uuid::from_u128(1),
            name: "Krenko".to_owned(),
        }];
        rsx! {
            SendToPopup { open, decks: Some(decks), current: None, on_send: |_| {} }
        }
    });
    assert!(html.contains("Krenko"), "{html}");
    assert!(html.contains(">Main<"), "{html}");
    for finish in ["Nonfoil", "Foil", "Etched"] {
        assert!(!html.contains(finish), "no {finish} chip: {html}");
    }
}
