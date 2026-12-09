//! The card search: the magnifying glass sits inside the box at its left edge, and shows alone
//! as one of the nav's icon buttons only where the box doesn't fit. Where the host's header
//! folds, the bar is the header's: the glass alone until a tap opens the box across the header.

use components::{CardSearchBar, HEADER_ALWAYS};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_ui::screens::card_search::{Action, State};

/// Renders `app` once.
fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

#[test]
fn the_box_holds_the_glass_and_a_lone_glass_button_waits_for_a_narrow_nav() {
    let html = render(|| {
        let model = use_signal(State::new);
        rsx! {
            CardSearchBar { model, on_action: move |_: Action| {}, input_id: "nav-card-search".to_owned() }
        }
    });
    assert!(
        html.contains(
            r#"<label class="btn-action nav-icon card-search-label" for="nav-card-search""#
        ),
        "the lone glass is a nav icon button for the box: {html}"
    );
    let (_, field) = html
        .split_once(r#"<div class="card-search-field">"#)
        .unwrap_or_else(|| panic!("the field: {html}"));
    let (before_box, _) = field
        .split_once(r#"id="nav-card-search""#)
        .unwrap_or_else(|| panic!("the box: {html}"));
    assert!(
        before_box.contains(r#"<svg class="card-search-glass""#),
        "the box draws its glass inside, before the text: {html}"
    );
    assert!(
        !html.contains("card-search-header"),
        "a wide nav's bar is not the header's: {html}"
    );
}

#[test]
fn the_app_s_bar_is_always_the_header_s() {
    let html = render(|| {
        let model = use_signal(State::new);
        rsx! {
            CardSearchBar {
                model,
                on_action: move |_: Action| {},
                input_id: "header-card-search".to_owned(),
                header_media: HEADER_ALWAYS.to_owned(),
            }
        }
    });
    assert!(
        html.contains(r#"class="card-search card-search-nav card-search-header""#),
        "{html}"
    );
    assert!(
        html.contains(r#"<label class="app-nav-back card-search-label""#),
        "in the header the glass is a button like the back arrow beside it: {html}"
    );
    assert!(
        html.contains(r#"<svg class="app-nav-back-icon""#),
        "with the back arrow's glyph size: {html}"
    );
}

#[test]
fn a_host_can_dress_the_glass_as_its_own_nav_icons() {
    for header_media in [String::new(), HEADER_ALWAYS.to_owned()] {
        let html = {
            let mut dom = VirtualDom::new_with_props(
                |media: String| {
                    let model = use_signal(State::new);
                    rsx! {
                        CardSearchBar {
                            model,
                            on_action: move |_: Action| {},
                            input_id: "nav-card-search".to_owned(),
                            header_media: media,
                            glass_class: "nav-cta nav-cta-icon",
                        }
                    }
                },
                header_media,
            );
            dom.rebuild_in_place();
            dom.render_immediate(&mut NoOpMutations);
            dioxus_ssr::render(&dom)
        };
        assert!(
            html.contains(r#"<label class="nav-cta nav-cta-icon card-search-label""#),
            "{html}"
        );
        assert!(html.contains(r#"<svg class="action-dock-icon""#), "{html}");
    }
}

#[test]
fn the_box_takes_at_most_the_model_s_query_length() {
    let html = render(|| {
        let model = use_signal(State::new);
        rsx! {
            CardSearchBar { model, on_action: move |_: Action| {}, input_id: "nav-card-search".to_owned() }
        }
    });
    let expected = format!(
        r#"maxlength="{}""#,
        zwipe_ui::screens::card_search::MAX_QUERY_CHARS
    );
    assert!(html.contains(&expected), "{expected} on the box: {html}");
}
