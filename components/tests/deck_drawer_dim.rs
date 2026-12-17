//! The deck page's card details drawer is a browse drawer wherever it opens from: a stack, a
//! featured card in the deck head or a row, in List as in Stacks. On a wide window its backdrop
//! neither dims nor blurs the page and lets every click through, so the page stays live beside
//! it. On a phone it covers most of the screen, so it dims, blurs and is modal like the other
//! drawers.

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

/// The kit's rule for a backdrop that never dims, wherever it is indented.
const UNDIMMED: &str = ".sheet-backdrop.sheet-dim-never.show {";

/// The kit's wide window, from which a browse drawer leaves the page undimmed.
const WIDE: &str = "@media (min-width: 60rem) {";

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
fn the_details_drawer_draws_a_never_dim_backdrop_and_is_modal_on_a_phone() {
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
    // Off the browser the window reads as a phone, where the drawer covers the page.
    assert!(
        html.contains(r#"aria-modal="true""#),
        "modal on a phone: {html}"
    );
}

#[test]
fn the_undimmed_backdrop_lets_clicks_through_on_a_wide_window() {
    let css = components::COMPONENTS_CSS;
    let at = css
        .find(UNDIMMED)
        .unwrap_or_else(|| panic!("no rule {UNDIMMED}"));
    let before = css.get(..at).unwrap_or_default();
    let opened = before.rfind("@media");
    let closed = before.rfind("\n}\n");
    assert!(
        opened > closed && opened == before.rfind(WIDE),
        "the rule sits inside {WIDE}"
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
