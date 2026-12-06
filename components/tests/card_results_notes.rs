//! The card search's results and the card page's several cards: the heading over the grid sits
//! in the note chip every empty line uses.

use components::CardResultsGrid;
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;

/// Renders `app` once.
fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

#[test]
fn the_heading_sits_in_a_note_chip() {
    let html = render(|| {
        rsx! { CardResultsGrid { title: "Cards matching “sonic”".to_owned(), cards: Vec::new(), on_select: |_| {} } }
    });
    assert!(
        html.contains(r#"<span class="chip-note">Cards matching “sonic”</span>"#),
        "the heading is a note chip: {html}"
    );
}
