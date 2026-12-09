//! What a swipe dock and a card row draw while they load: the dock holds a slot for each button
//! and the count it will gain, so it lands at its width, and a row's pips are ghost boxes.

use components::{CardRowGhost, DockButtonGhost, DockCount, DockCountGhost};
use dioxus::prelude::*;
use zwipe_core::domain::deck::Format;
use zwipe_ui::deck_signals::DeckFill;

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn the_count_ghost_is_the_divider_and_a_bar_in_the_count_s_box() {
    let html = render(|| rsx! { DockCountGhost {} });
    assert_eq!(
        html,
        r#"<span class="action-dock-divider" aria-hidden="true"></span><span class="dock-count dock-count-ghost" aria-hidden="true"><span class="skeleton-bar"></span></span>"#
    );
}

#[test]
fn a_button_ghost_is_a_dock_button_s_box_with_its_icon_hidden() {
    let html = render(|| rsx! { DockButtonGhost {} });
    assert!(
        html.starts_with(r#"<span class="action-dock-btn ghost-box" aria-hidden="true">"#),
        "{html}"
    );
}

#[test]
fn a_ghost_row_s_pips_are_ghost_boxes() {
    let html = render(|| rsx! { CardRowGhost {} });
    assert!(
        html.contains(r#"<span class="card-row-colors ghost-box">"#),
        "{html}"
    );
}

#[test]
fn a_pressable_count_is_a_dock_button_lit_while_its_drawer_is_open() {
    let html = render(|| {
        let fill = DeckFill::new(Some(Format::Commander), 47).unwrap();
        rsx! { DockCount { fill, open: true, on_press: |()| {} } }
    });
    assert!(html.contains("<button"), "{html}");
    assert!(html.contains("action-dock-on"), "{html}");
    assert!(html.contains(">47/100<"), "{html}");
}
