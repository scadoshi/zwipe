//! The clone deck dialog: a new name, then the clone.

use components::{ActionButton, AlertDialog, DialogAction};
use dioxus::prelude::*;
use zwipe_core::domain::deck::deck_name;
use zwipe_ui::screens::deck_view::{self, Dialog};

use crate::inbound::screens::deck::view::{CloneEnd, Driver};

/// Clone deck dialog: prompts for a new name, clones through the deck view's
/// model, and the model opens the new deck on success. A name the user
/// already has says so under the field until it changes.
#[component]
pub(crate) fn CloneDeckDialog(driver: Driver, default_name: String, open: Signal<bool>) -> Element {
    let mut new_name = use_signal(String::new);
    // The last name the server turned down as one of the user's own decks.
    let mut taken = use_signal(|| None::<String>);

    // Reseed the prefill with the latest source deck name whenever the dialog
    // reopens.
    use_effect(move || {
        // Opening and closing both start the form over.
        let _open = open();
        new_name.set(default_name.clone());
        taken.set(None);
    });

    let name_held = use_memo(move || !deck_view::can_clone(&new_name(), taken().as_deref()));

    let save = ActionButton::new(deck_view::CLONE_SAVE)
        .disabled(name_held)
        .busy(deck_view::CLONE_BUSY, move || {
            let name = new_name.peek().clone();
            async move {
                match driver.clone_deck(name.clone()).await {
                    CloneEnd::Cloned => true,
                    CloneEnd::NameTaken => {
                        taken.set(Some(name.trim().to_owned()));
                        false
                    }
                    CloneEnd::Failed => false,
                }
            }
        });

    rsx! {
        AlertDialog {
            open,
            title: Dialog::Clone.title().to_string(),
            actions: vec![DialogAction::Dismiss(deck_view::CANCEL.into()), save.into()],
            {deck_view::CLONE_BODY}
            CloneNameInput { name: new_name, taken }
        }
    }
}

/// The new name field and its line. Its own component so it reads the name
/// where the dialog host draws it.
#[component]
fn CloneNameInput(mut name: Signal<String>, taken: ReadSignal<Option<String>>) -> Element {
    let error = deck_view::clone_name_error(&name(), taken().as_deref());
    let error_shown = error.is_some();
    rsx! {
        input {
            r#type: "text",
            class: if error_shown { "input input-error" } else { "input" },
            placeholder: deck_view::CLONE_PLACEHOLDER,
            maxlength: deck_name::MAX_LENGTH.to_string(),
            value: "{name}",
            autocapitalize: "none",
            autocorrect: "off",
            spellcheck: "false",
            oninput: move |evt| name.set(evt.value()),
        }
        if let Some(error) = error {
            div { class: "message-error", "{error}" }
        }
    }
}
