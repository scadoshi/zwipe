//! What a swipe dock and a card row draw while they load: the dock holds a slot for each button and the count it will gain, so it lands at its width, and a row's pips show as faint fills with no symbol.

use components::{CardRowGhost, DockButtonGhost, DockCountGhost};
use dioxus::prelude::*;

const SCREENS_CSS: &str = include_str!("../assets/screens/components.css");
const BASE_CSS: &str = include_str!("../assets/screens/base.css");

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

/// The body of the rule whose selector is exactly `selector`.
fn rule<'a>(css: &'a str, selector: &str) -> Option<&'a str> {
    css.split(&format!("\n{selector} {{"))
        .nth(1)
        .and_then(|rest| rest.split('}').next())
}

#[test]
fn the_count_ghost_is_the_divider_and_a_bar_in_the_count_s_box() {
    let html = render(|| rsx! { DockCountGhost {} });
    assert_eq!(
        html,
        r#"<span class="action-dock-divider" aria-hidden="true"></span><span class="dock-count dock-count-ghost" aria-hidden="true"><span class="skeleton-bar"></span></span>"#
    );
    let bar =
        rule(BASE_CSS, ".dock-count-ghost > .skeleton-bar").expect("the count ghost's bar rule");
    assert!(bar.contains("width: 6ch;"), "as wide as 00/100: {bar}");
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
fn a_ghost_row_s_pips_keep_a_faint_fill_and_draw_no_symbol() {
    let html = render(|| rsx! { CardRowGhost {} });
    assert!(
        html.contains(r#"<span class="card-row-colors ghost-box">"#),
        "{html}"
    );
    let pip = rule(SCREENS_CSS, ".ghost-box > i.ms.ms-cost").expect("the ghost pip rule");
    for line in [
        "color: transparent;",
        "border-color: transparent;",
        "box-shadow: none;",
    ] {
        assert!(pip.contains(line), "{line} in {pip}");
    }
}
