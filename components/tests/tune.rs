//! Tune's popup rows: a row is a button with its kind's icon before its label, only for the
//! kinds with a screen.

use components::tune::{CIRCLE_BACK, SCISSORS, TunePopup, WARNING, kind_icon};
use components::{DialogHostView, icons, use_dialog_host, use_overlay_back_stack};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_ui::screens::tune_cuts::Kind;

/// Renders `app` once its effects have run.
fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    for _ in 0..4 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(&dom)
}

#[test]
fn the_popup_has_one_row_for_each_built_kind_with_its_icon_before_its_label() {
    let html = render(|| {
        let stack = use_overlay_back_stack();
        use_context_provider(|| stack);
        let dialogs = use_dialog_host();
        use_context_provider(|| dialogs);
        let open = use_signal(|| true);
        rsx! {
            TunePopup { open, runs_left: 3, paused: false, on_pick: move |_| {} }
            DialogHostView {}
        }
    });
    assert_eq!(html.matches("btn tune-choice").count(), Kind::BUILT.len());
    let row = html.split("btn tune-choice").nth(1).unwrap_or_default();
    let row = row.split("</button>").next().unwrap_or_default();
    let icon = row.find(&format!(r#"<path d="{SCISSORS}""#));
    let label = row.find("Cuts");
    assert!(
        row.contains(r#"class="action-dock-icon""#)
            && icon.is_some_and(|i| label.is_some_and(|l| i < l)),
        "the scissors, then the word: {row}"
    );
    for word in ["Adds", "Skips", "Problems"] {
        assert!(!html.contains(word), "no dead {word} button: {html}");
    }
    assert!(html.contains("3 left today"), "{html}");
}

#[test]
fn each_kind_has_its_own_icon() {
    assert_eq!(kind_icon(Kind::Cuts), SCISSORS);
    assert_eq!(kind_icon(Kind::Adds), icons::PLUS);
    assert_eq!(kind_icon(Kind::Skips), CIRCLE_BACK);
    assert_eq!(kind_icon(Kind::Problems), WARNING);
}
