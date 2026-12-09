//! The `?` hints: the one root host that draws the open topic's dialog.
//!
//! A `?` posts its [`HintTopic`] into a root `Signal<Option<HintTopic>>`, and
//! [`HintHost`] draws it as a dialog with one `Got it` button. One hint shows
//! at a time; none is recorded, so a `?` opens its hint every time. The
//! topics and their copy are zwipe-ui's.

use components::hint::HintBody;
use components::{AlertDialog, DialogAction};
use dioxus::prelude::*;
use zwipe_ui::hint::GOT_IT;
pub use zwipe_ui::hint::HintTopic;

/// Draws the posted topic as a dialog and clears the channel when it
/// closes. Mount once at the root, beside the router, under the context that
/// holds the `Signal<Option<HintTopic>>`.
#[component]
pub fn HintHost() -> Element {
    let mut hint: Signal<Option<HintTopic>> = use_context();
    let mut open = use_signal(|| false);
    use_effect(move || {
        if hint().is_some() {
            open.set(true);
        }
    });
    use_effect(move || {
        if !open() {
            hint.set(None);
        }
    });
    let topic = hint();
    rsx! {
        AlertDialog {
            open,
            title: topic.map_or_default(HintTopic::title).to_string(),
            actions: vec![DialogAction::Dismiss(GOT_IT.into())],
            if let Some(topic) = topic {
                HintBody { blocks: topic.blocks() }
            }
        }
    }
}
