//! The card search: the magnifying glass sits inside the box at its left edge, and shows alone
//! as one of the nav's icon buttons only where the box doesn't fit. Where the host's header
//! folds, the bar is the header's: the glass alone until a tap opens the box across the header.

use components::{CardSearchBar, HEADER_ALWAYS};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_ui::screens::card_search::{Action, Effect, Failure, State};

/// Renders `dom` once.
fn ssr(mut dom: VirtualDom) -> String {
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

/// Renders `app` once.
fn render(app: fn() -> Element) -> String {
    ssr(VirtualDom::new(app))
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
        let html = ssr(VirtualDom::new_with_props(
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
        ));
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

/// Renders the web nav's bar over `state`.
fn render_state(state: State) -> String {
    ssr(VirtualDom::new_with_props(
        |state: State| {
            let model = use_signal(|| state.clone());
            rsx! {
                CardSearchBar { model, on_action: move |_: Action| {}, input_id: "nav-card-search".to_owned() }
            }
        },
        state,
    ))
}

/// A bar whose lookup for `sol` failed, or `None` when the model's steps differ.
fn failed_sol() -> Option<State> {
    let mut state = State::new();
    let Some(Effect::Debounce { ticket, .. }) = state
        .update(Action::Type("sol".to_owned()))
        .first()
        .cloned()
    else {
        return None;
    };
    let Some(Effect::Lookup { ticket, .. }) =
        state.update(Action::Debounced(ticket)).first().cloned()
    else {
        return None;
    };
    state.update(Action::Failed {
        ticket,
        failure: Failure::Other,
    });
    Some(state)
}

#[test]
fn a_failed_search_is_a_muted_line_with_retry_the_one_button() {
    let html = render_state(failed_sol().expect("typing waits, then sends the lookup"));
    let (_, popout) = html
        .split_once(r#"<div class="card-search-results card-search-drop">"#)
        .unwrap_or_else(|| panic!("the failure drops under the box: {html}"));
    assert!(
        popout.starts_with(r#"<span class="card-search-line">"#),
        "the failure is plain text, not a chip: {popout}"
    );
    assert_eq!(popout.matches("<button").count(), 1, "{popout}");
    assert!(popout.contains(">Retry</button>"), "{popout}");
}

#[test]
fn clearing_empties_the_box_and_closes_the_popout() {
    let mut state = failed_sol().expect("typing waits, then sends the lookup");
    state.update(Action::Clear);
    let html = render_state(state);
    assert!(html.contains(r#"value="""#), "the box is empty: {html}");
    assert!(
        !html.contains("card-search-drop"),
        "nothing drops under an empty box: {html}"
    );
    assert!(
        !html.contains("input-clear-wrap has-text"),
        "the x goes with the text: {html}"
    );
}

#[test]
fn the_clear_button_sits_inside_the_slot_the_focus_keeper_watches() {
    let mut state = State::new();
    state.update(Action::Type("sol".to_owned()));
    let html = render_state(state);
    let (_, slot) = html
        .split_once(r#"<div class="card-search-slot""#)
        .unwrap_or_else(|| panic!("the slot: {html}"));
    assert!(
        slot.contains(r#"class="input-clear-btn""#),
        "the box's clear button renders inside .card-search-slot, where the mousedown keeper finds it: {html}"
    );
}
