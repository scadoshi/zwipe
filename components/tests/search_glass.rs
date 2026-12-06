//! The search glass is a heavier, rounder lens: a 6.5 lens centered at 10.5 on the 24 box and
//! its handle to 20, drawn at a 2.75 stroke with round caps and joins, so it reads at 17px. Every
//! glass is the card search bar's, in the nav, the phone header and zwipe.net.

use components::CardSearchBar;
use dioxus::prelude::*;
use zwipe_ui::screens::card_search::{Action, State};

#[test]
fn the_glass_is_a_smaller_lens_and_a_shorter_handle() {
    assert_eq!(
        components::SEARCH_ICON,
        "M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 1 0 0-13M20 20l-4.8-4.8"
    );
}

#[test]
fn the_glass_draws_heavier_than_the_other_icons_with_round_ends() {
    fn app() -> Element {
        let model = use_signal(State::new);
        rsx! {
            CardSearchBar { model, on_action: move |_: Action| {}, input_id: "nav-card-search".to_owned() }
        }
    }
    assert_eq!(components::SEARCH_STROKE, "2.75");
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let (_, path) = html
        .split_once("<path ")
        .unwrap_or_else(|| panic!("the glass's path: {html}"));
    let (path, _) = path
        .split_once('>')
        .unwrap_or_else(|| panic!("its tag: {html}"));
    for want in [
        format!(r#"d="{}""#, components::SEARCH_ICON),
        format!(r#"stroke-width="{}""#, components::SEARCH_STROKE),
        r#"stroke-linecap="round""#.to_owned(),
        r#"stroke-linejoin="round""#.to_owned(),
    ] {
        assert!(path.contains(&want), "{want} on the glass's path: {path}");
    }
}
