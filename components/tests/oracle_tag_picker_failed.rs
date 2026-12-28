//! The Oracle tags picker with a tag list that could not load: the failure and Retry in the
//! list's place, and its loading shape only while the list is on its way.

use components::{DeckFormPickers, use_dialog_host, use_overlay_back_stack};
use dioxus::core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_ui::deck::pickers::Picker;
use zwipe_ui::screens::deck_form::{Action, Open, State};
use zwipe_ui::screens::oracle_tag_dictionary::LOAD_FAILED;

/// The open Oracle tags picker's page with no list, `failed` or still loading.
fn picker(failed: bool) -> String {
    let mut dom = VirtualDom::new_with_props(
        |failed: bool| {
            let stack = use_overlay_back_stack();
            use_context_provider(|| stack);
            let dialogs = use_dialog_host();
            use_context_provider(|| dialogs);
            let model = use_signal(|| {
                let mut state = State::new();
                let _ = state.update(Action::Load(Open::Create { seed: None }));
                let _ = state.update(Action::OpenPicker(Picker::OracleTags));
                state
            });
            let retry = use_callback(|(): ()| {});
            rsx! {
                DeckFormPickers {
                    model,
                    deck_tags: Some(Vec::new()),
                    oracle_tags: None,
                    on_action: |_| {},
                    on_dictionary: |()| {},
                    on_retry_oracle_tags: failed.then_some(retry),
                }
            }
        },
        failed,
    );
    dom.rebuild_in_place();
    for _ in 0..8 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom).replace("&#39;", "'")
}

#[test]
fn a_tag_list_that_could_not_load_says_so_once_with_retry_and_no_loading_shape() {
    let html = picker(/* failed */ true);
    assert_eq!(html.matches(LOAD_FAILED).count(), 1, "{html}");
    assert_eq!(html.matches(">Retry<").count(), 1, "{html}");
    assert!(!html.contains("tag-chip-ghost"), "{html}");
    assert!(html.contains(">Browse<"), "{html}");
}

#[test]
fn a_tag_list_on_its_way_keeps_its_loading_shape() {
    let html = picker(/* failed */ false);
    assert!(html.contains("tag-chip-ghost"), "{html}");
    assert!(!html.contains(LOAD_FAILED), "{html}");
}
