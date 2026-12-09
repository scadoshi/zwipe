//! The card search's results and the card page's several cards: the heading over the grid is the
//! screen's h1, drawn as every screen's title, with the screen's `?` after it.

use components::{CardResultsGrid, ScreenHint};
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
fn the_heading_is_the_screen_s_title_with_its_question_mark() {
    let html = render(|| {
        let hint = use_signal(|| Some(Callback::new(|()| {})));
        use_context_provider(|| ScreenHint(hint.into()));
        rsx! { CardResultsGrid { title: "Cards matching “sonic”".to_owned(), cards: Vec::new(), on_select: |_| {} } }
    });
    let heading = html.find(r#"<h1 class="screen-title-text">Cards matching “sonic”</h1>"#);
    let hint = html.find(r#"class="info-button""#);
    assert!(
        heading.zip(hint).is_some_and(|(h, q)| h < q),
        "the heading is the screen's title, its ? after it: {html}"
    );
}

#[test]
fn without_a_heading_the_grid_draws_no_h1() {
    let html = render(|| {
        rsx! { CardResultsGrid { title: None, cards: Vec::new(), on_select: |_| {} } }
    });
    assert!(
        !html.contains("<h1"),
        "the screen's own title names it: {html}"
    );
}
