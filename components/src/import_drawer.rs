//! Import as a drawer over the deck page, the same on the web and in the app: From, Mode and
//! Board, the line saying what the import does, and the decklist or the link, with the check at
//! the drawer's bottom. After a run the results take the form's place: the count, then what was
//! set on the deck, what came in and what failed with its reason, and Back to the form holding
//! the failed lines. A Replace asks first in a dialog.
//!
//! The model is [`zwipe_ui::screens::deck_import`]; the host keeps its [`State`], performs its
//! effects with its own client, and opens its own hint.

use dioxus::prelude::*;
use orangui::{FieldLabel, TextInput};
use zwipe_ui::screens::deck_import::{
    self, Action, BACK, BOARD, Board, FAILED, FROM, IMPORTED, MODE, MODES, SET_ON_DECK, Source,
    State, TEXT_LABEL, TITLE, URL_LABEL, count_line, mode_label,
};

use crate::icons::CHECK;
use crate::typed_text::use_typed_text;
use crate::{
    AlertDialog, Button, ButtonVariant, DialogAction, DockAction, DrawerSheet, PickRow,
    use_overlay_back,
};

/// The decklist field's id, which the deck page's keys and the tests find it by.
const IMPORT_TEXT_ID: &str = "import-text";

/// The link field's id.
const IMPORT_URL_ID: &str = "import-url";

/// Import's drawer, shown while `open`, drawing `model`. The decklist is `text` and the link
/// `url`, typed into by the drawer and refilled by the host. Each pick, submit, edit and Back
/// goes to `on_action`; the `?` calls `on_hint`. `confirm` holds the board a Replace asks about
/// while its dialog is up; confirming sends [`Action::ConfirmReplace`]. Ctrl+Enter (Cmd+Enter on
/// a Mac) sends the import from either field.
#[component]
pub fn ImportDrawer(
    open: Signal<bool>,
    model: ReadSignal<State>,
    text: Signal<String>,
    url: Signal<String>,
    confirm: Signal<Option<Board>>,
    on_action: EventHandler<Action>,
    on_hint: EventHandler<()>,
) -> Element {
    let layer = use_overlay_back(open);
    let state = model.read();
    let source = state.source();
    let input = match source {
        Source::Text => text(),
        Source::Archidekt => url(),
    };
    let disabled = !state.can_submit(&input);
    let submit_label = state.submit_label();
    let done = state.result().is_some();
    drop(state);
    let submit = move || {
        let input = match model.peek().source() {
            Source::Text => text.peek().clone(),
            Source::Archidekt => url.peek().clone(),
        };
        on_action.call(Action::Submit { input });
    };
    let dock = (!done).then(|| {
        rsx! {
            DockAction { label: submit_label, icon: CHECK, disabled, onclick: move |()| submit() }
        }
    });
    let mut confirm_open = use_signal(|| false);
    // Each effect writes only on a change: a write wakes the other even when the value is the
    // same, and the two would run each other forever.
    use_effect(move || {
        let asking = confirm().is_some();
        if *confirm_open.peek() != asking {
            confirm_open.set(asking);
        }
    });
    use_effect(move || {
        if !confirm_open() && confirm.peek().is_some() {
            confirm.set(None);
        }
    });
    rsx! {
        DrawerSheet {
            open,
            layer: layer(),
            title: TITLE,
            on_close: move |()| open.set(false),
            on_hint,
            class: "import-drawer",
            dock,
            div {
                class: "import-body",
                onkeydown: move |event: Event<KeyboardData>| {
                    let chord = event.modifiers().ctrl() || event.modifiers().meta();
                    if event.key() == Key::Enter && chord && !disabled {
                        event.prevent_default();
                        submit();
                    }
                },
                if done {
                    ImportResults { model, on_action }
                } else {
                    ImportForm { model, text, url, on_action }
                }
            }
        }
        if let Some(board) = confirm() {
            AlertDialog {
                open: confirm_open,
                title: deck_import::replace_title(board),
                actions: vec![
                    DialogAction::Dismiss(deck_import::CANCEL.into()),
                    DialogAction::Confirm {
                        label: deck_import::REPLACE.into(),
                        danger: true,
                        on_confirm: Callback::new(move |()| on_action.call(Action::ConfirmReplace)),
                    },
                ],
                {deck_import::replace_body(board)}
            }
        }
    }
}

/// The picks, the line saying what the import does, and the active field with its label and,
/// under it, the format it takes. The link's error takes that line's place.
#[component]
fn ImportForm(
    model: ReadSignal<State>,
    text: Signal<String>,
    url: Signal<String>,
    on_action: EventHandler<Action>,
) -> Element {
    let state = model.read();
    let (source, mode, board) = (state.source(), state.mode(), state.board());
    let explainer = state.explainer();
    let error = state.field_error().map(str::to_owned);
    drop(state);
    let errored = error.is_some();
    rsx! {
        PickRow {
            label: FROM,
            choices: Source::ALL.map(|s| (s, s.label())).to_vec(),
            picked: source,
            on_pick: move |s| on_action.call(Action::PickSource(s)),
        }
        PickRow {
            label: MODE,
            choices: MODES.map(|m| (m, mode_label(m))).to_vec(),
            picked: mode,
            on_pick: move |m| on_action.call(Action::PickMode(m)),
        }
        PickRow {
            label: BOARD,
            choices: Board::ALL.map(|b| (b, b.label())).to_vec(),
            picked: board,
            on_pick: move |b| on_action.call(Action::PickBoard(b)),
        }
        p { class: "text-muted text-sm import-hint",
            "{explainer.before}"
            span { class: "hl-key", "{explainer.board}" }
            "{explainer.after}"
            if let Some(fills) = explainer.fills {
                " {fills}"
            }
        }
        if source == Source::Text {
            FieldLabel { label: TEXT_LABEL, for_id: IMPORT_TEXT_ID.to_owned() }
            DecklistBox { text }
        } else {
            // Enter in the link sends the import; the decklist's Enter is a new line.
            form {
                novalidate: true,
                onsubmit: move |event| {
                    event.prevent_default();
                    on_action.call(Action::Submit { input: url.peek().clone() });
                },
                TextInput {
                    value: url,
                    id: IMPORT_URL_ID.to_owned(),
                    label: URL_LABEL.to_owned(),
                    input_type: "url".to_owned(),
                    error,
                    filter: Callback::new(move |typed: String| {
                        if errored {
                            on_action.call(Action::Edited);
                        }
                        typed
                    }),
                }
            }
        }
    }
}

/// The box a decklist is pasted or typed into, holding `text`.
#[component]
fn DecklistBox(mut text: Signal<String>) -> Element {
    let typed = use_typed_text(move || text.read().clone());
    rsx! {
        textarea {
            id: IMPORT_TEXT_ID,
            class: "input import-text",
            "value": "{typed.opening}",
            autocapitalize: "none",
            autocorrect: "off",
            spellcheck: "false",
            "data-typed-box": "{typed.mark}",
            oninput: move |event| typed.typed(&event.value(), |kept| text.set(kept)),
        }
    }
}

/// The last run's results in the form's place: the count and Back, then each group that has
/// cards as an h3 over its read-only chips, a failed card red with its reason.
#[component]
fn ImportResults(model: ReadSignal<State>, on_action: EventHandler<Action>) -> Element {
    let state = model.read();
    let Some(result) = state.result() else {
        return rsx! {};
    };
    let set = deck_import::set_rows(result);
    let count = count_line(result);
    let imported: Vec<(String, i32)> = result
        .imported
        .iter()
        .map(|c| (c.name.clone(), c.quantity))
        .collect();
    let failed: Vec<(String, String)> = result
        .unresolved
        .iter()
        .map(|c| (c.name.clone(), c.reason.clone()))
        .collect();
    drop(state);
    rsx! {
        div { class: "import-count",
            p { "{count}" }
            Button {
                variant: ButtonVariant::Action,
                onclick: move |_| on_action.call(Action::Again),
                {BACK}
            }
        }
        if !set.is_empty() {
            h3 { {SET_ON_DECK} }
            div { class: "import-cards",
                for (value, tag) in set {
                    div { class: "chip-bubble",
                        span { "{value}" }
                        span { class: "text-muted", "{tag}" }
                    }
                }
            }
        }
        if !imported.is_empty() {
            h3 { {IMPORTED} }
            div { class: "import-cards",
                for (name, quantity) in imported {
                    div { class: "chip-bubble",
                        span { class: "text-muted", "{quantity}" }
                        span { "{name}" }
                    }
                }
            }
        }
        if !failed.is_empty() {
            h3 { {FAILED} }
            div { class: "import-cards",
                for (name, reason) in failed {
                    div { class: "chip-bubble-error",
                        span { "{name}" }
                        span { "{reason}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;
    use zwipe_core::domain::deck::{ImportDeckCardsResult, ImportedCard};
    use zwipe_ui::screens::deck_import::Effect;

    use super::*;

    /// An import that brought in three Forests.
    fn landed() -> State {
        let mut state = State::new();
        let _ = state.update(Action::Open(Uuid::nil()));
        let sent = state.update(Action::Submit {
            input: "3 Forest".to_owned(),
        });
        let Some(Effect::ImportDeckCards { ticket, .. }) = sent.into_iter().next() else {
            panic!("the import is sent");
        };
        let _ = state.update(Action::Imported {
            ticket,
            result: ImportDeckCardsResult {
                imported: vec![ImportedCard {
                    name: "Forest".to_owned(),
                    quantity: 3,
                }],
                ..ImportDeckCardsResult::default()
            },
        });
        state
    }

    #[test]
    fn an_imported_card_reads_count_first() {
        fn app() -> Element {
            let model = use_signal(landed);
            rsx! { ImportResults { model, on_action: |_| {} } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<span class="text-muted">3</span><span>Forest</span>"#),
            "{html}"
        );
    }
}
