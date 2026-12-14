//! Send to shows in a card's details panel wherever the panel shows on a page that offers it:
//! the drawers and the wide panes beside Add, Remove, the swipe screens and the Oracle tag
//! examples, all one shared panel. A page that doesn't provide Send to, as zwipe.net doesn't,
//! shows none, and neither does one whose user is signed out.

#![expect(
    clippy::unwrap_used,
    reason = "a test: the shared fixture card parses, and a panic is the failure report"
)]

use components::{CardDetailsPanel, SendTo};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;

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

#[test]
fn a_wide_pane_s_panel_offers_send_to_where_the_page_does() {
    let html = render(|| {
        use_context_provider(|| SendTo {
            open: Signal::new(false),
            card: Signal::new(None),
            picked: Signal::new(false),
            signed_in: Signal::new(true).into(),
        });
        rsx! { CardDetailsPanel { card: card() } }
    });
    assert!(
        html.contains(r#"data-action="send-to""#),
        "the panel offers Send to: {html}"
    );
}

#[test]
fn a_page_without_send_to_shows_none() {
    let html = render(|| rsx! { CardDetailsPanel { card: card() } });
    assert!(!html.contains(r#"data-action="send-to""#), "{html}");
}

#[test]
fn a_signed_out_page_shows_no_send_to() {
    let html = render(|| {
        use_context_provider(|| SendTo {
            open: Signal::new(false),
            card: Signal::new(None),
            picked: Signal::new(false),
            signed_in: Signal::new(false).into(),
        });
        rsx! { CardDetailsPanel { card: card() } }
    });
    assert!(!html.contains(r#"data-action="send-to""#), "{html}");
}

#[test]
fn send_to_sits_with_the_icons_ahead_of_printings() {
    let html = render(|| {
        use_context_provider(|| SendTo {
            open: Signal::new(false),
            card: Signal::new(None),
            picked: Signal::new(false),
            signed_in: Signal::new(true).into(),
        });
        rsx! { CardDetailsPanel { card: card(), on_printings: move |()| {} } }
    });
    let send = html.find(r#"data-action="send-to""#);
    let printings = html.find(">Printings<");
    assert!(
        send.is_some_and(|s| printings.is_some_and(|p| s < p)),
        "the paper plane comes before Printings: {html}"
    );
}
