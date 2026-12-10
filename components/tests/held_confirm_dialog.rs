//! A held confirmation opens with its confirm button disabled and counting, and Cancel free.

use components::{DialogHostView, HeldConfirmDialog, use_dialog_host, use_overlay_back_stack};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use zwipe_ui::screens::commander_maybeboard::{CANCEL, CLEAR_MAYBEBOARD, CLEAR_TITLE, clear_body};

/// Mounts `app`, lets its effects run, and renders it, inside a runtime the hold's timer is made
/// in. Nothing drives the runtime, so no second passes.
fn render(app: fn() -> Element) -> std::io::Result<String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?;
    let _entered = runtime.enter();
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    for _ in 0..8 {
        dom.process_events();
        dom.render_immediate(&mut NoOpMutations);
    }
    Ok(dioxus_ssr::render(&dom))
}

fn open_clear_maybeboard() -> Element {
    let stack = use_overlay_back_stack();
    use_context_provider(|| stack);
    let dialogs = use_dialog_host();
    use_context_provider(|| dialogs);
    let open = use_signal(|| true);
    rsx! {
        HeldConfirmDialog {
            open,
            title: CLEAR_TITLE,
            cancel: CANCEL,
            confirm: CLEAR_MAYBEBOARD,
            on_confirm: |()| {},
            {clear_body(7)}
        }
        DialogHostView {}
    }
}

/// The opening `<button>` tag of the button whose text is `text`, or nothing when no button reads so.
fn button<'html>(html: &'html str, text: &str) -> &'html str {
    html.split_once(&format!(">{text}</button>"))
        .and_then(|(before, _)| before.rfind("<button").and_then(|at| before.get(at..)))
        .unwrap_or_default()
}

#[test]
fn clear_maybeboard_opens_disabled_at_three_with_cancel_free() -> std::io::Result<()> {
    let html = render(open_clear_maybeboard)?;
    let clear = button(&html, "Clear maybeboard (3)");
    assert!(
        clear.contains(r#"class="alert-dialog-action-danger""#),
        "the confirm reads its count: {html}"
    );
    assert!(clear.contains("disabled"), "{clear}");
    let cancel = button(&html, "Cancel");
    assert!(cancel.contains(r#"class="alert-dialog-cancel""#), "{html}");
    assert!(!cancel.contains("disabled"), "{cancel}");
    assert!(html.contains("All 7 commanders"), "{html}");
    Ok(())
}
