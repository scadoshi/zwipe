//! The search glass is a heavier, rounder lens: a 6.5 lens centered at 10.5 on the 24 box and
//! its handle to 20, drawn as one heavy filled shape with round ends, so it reads at 17px. Every
//! glass is the card search bar's, in the nav, the phone header and zwipe.net.

use components::CardSearchBar;
use dioxus::prelude::*;
use zwipe_ui::screens::card_search::{Action, State};

#[test]
fn the_glass_is_one_filled_shape() {
    fn app() -> Element {
        let model = use_signal(State::new);
        rsx! {
            CardSearchBar { model, on_action: move |_: Action| {}, input_id: "nav-card-search".to_owned() }
        }
    }
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let (_, path) = html
        .split_once("<path ")
        .unwrap_or_else(|| panic!("the glass's path: {html}"));
    let (path, _) = path
        .split_once('>')
        .unwrap_or_else(|| panic!("its tag: {html}"));
    let want = format!(r#"d="{}""#, components::SEARCH_ICON);
    assert!(path.contains(&want), "{want} on the glass's path: {path}");
    assert!(!path.contains("stroke"), "the glass is filled: {path}");
}
