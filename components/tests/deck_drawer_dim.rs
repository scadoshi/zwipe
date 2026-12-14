//! The deck page's card details drawer leaves the page live wherever it opens from: a stack, a
//! featured card in the deck head or a row, in List as in Stacks, at every width. It is a browse
//! drawer: its backdrop neither dims nor blurs the page, and lets every click through.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed read or render fails the test"
)]

use components::{CardDetailsSheet, DRAWER_CLASSES};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;

/// A real card as the API serves it, shared with zwipe-ui's tests.
const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

/// The kit's rule for a backdrop that never dims.
const UNDIMMED: &str = ".sheet-backdrop.sheet-dim-never,\n.sheet-backdrop.sheet-dim-never.show {";

/// Renders `app` once its effects have run, inside the runtime the kit's sheets time their
/// entrance on.
fn render(app: fn() -> Element) -> String {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let _runtime = runtime.enter();
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    for _ in 0..8 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

fn deck_drawer() -> Element {
    let open = use_signal(|| true);
    let card: Card = serde_json::from_str(CARD_JSON).unwrap();
    rsx! { CardDetailsSheet { open, card, class: DRAWER_CLASSES } }
}

#[test]
fn the_details_drawer_draws_an_undimmed_backdrop_and_holds_no_focus_trap() {
    let html = render(deck_drawer);
    let backdrop = html
        .split(r#"<div class="sheet-backdrop"#)
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| panic!("a backdrop: {html}"));
    assert!(
        backdrop.split(' ').any(|class| class == "sheet-dim-never"),
        "the backdrop never dims: {backdrop}"
    );
    assert!(
        html.contains("deck-stack-details"),
        "the deck page's drawer: {html}"
    );
    assert!(
        !html.contains(r#"aria-modal="true""#),
        "the page beside it stays in use: {html}"
    );
}

#[test]
fn the_undimmed_backdrop_lets_clicks_through_at_every_width() {
    let css = components::COMPONENTS_CSS;
    let at = css
        .find(UNDIMMED)
        .unwrap_or_else(|| panic!("no rule {UNDIMMED}"));
    let before = css.get(..at).unwrap_or_default();
    let opened = before.rfind("@media");
    let closed = before.rfind("\n}\n");
    assert!(
        opened.is_none() || opened < closed,
        "the rule sits outside any media query"
    );
    let body = css
        .get(at..)
        .and_then(|s| s.split('}').next())
        .unwrap_or_default();
    for want in [
        "background: transparent;",
        "backdrop-filter: none;",
        "pointer-events: none;",
    ] {
        assert!(body.contains(want), "{want}: {body}");
    }
    assert!(
        !components::DECK_PAGE_CSS.contains("body:has(.deck-stacks) .sheet-form-drawer"),
        "the drawer holds in List too, not only while Stacks shows"
    );
}
