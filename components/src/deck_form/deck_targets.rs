//! The Card targets drawer on the deck page: the form's own drawer over a saved deck, whose Save
//! writes the deck.

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::deck::DeckProfile;
use zwipe_ui::deck::targets::TargetBar;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::deck_form::{Action, State, TargetsUpdate};

use super::card_targets::CardTargetsDrawer;
use super::pickers::DiscardAsk;

/// One save for the host to send. It answers with [`TargetsEditor::saved`] or
/// [`TargetsEditor::failed`].
#[derive(Debug, Clone)]
pub struct TargetsSave {
    /// The deck's id.
    pub deck_id: Uuid,
    /// The changed targets.
    pub update: TargetsUpdate,
    /// The drawer to answer.
    pub editor: TargetsEditor,
}

/// The drawer's state and the host's way to save. Copy it into handlers freely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetsEditor {
    model: Signal<State>,
    deck_id: Signal<Uuid>,
    on_save: Callback<TargetsSave>,
}

/// The [`TargetsEditor`] for a [`DeckTargetsDrawer`], saving through `on_save`.
pub fn use_targets_editor(on_save: Callback<TargetsSave>) -> TargetsEditor {
    TargetsEditor {
        model: use_signal(State::new),
        deck_id: use_signal(Uuid::nil),
        on_save,
    }
}

impl TargetsEditor {
    /// Opens the drawer on `profile`'s targets.
    pub fn open(mut self, profile: &DeckProfile) {
        self.deck_id.set(profile.id);
        self.model.set(State::on_targets(profile));
    }

    /// The save holding `ticket` went through: the drawer closes.
    pub fn saved(self, ticket: Ticket) {
        self.dispatch(Action::Updated { ticket });
    }

    /// The save holding `ticket` failed and the host has said so: the drawer stays with its picks.
    pub fn failed(self, ticket: Ticket) {
        self.dispatch(Action::Failed { ticket });
    }

    fn dispatch(mut self, action: Action) {
        let update = self.model.write().update_targets(action);
        if let Some(update) = update {
            let deck_id = *self.deck_id.peek();
            self.on_save.call(TargetsSave {
                deck_id,
                update,
                editor: self,
            });
        }
    }
}

/// The drawer over the page, and its discard question. `bars` holds the deck's counts.
#[component]
pub fn DeckTargetsDrawer(editor: TargetsEditor, bars: Vec<TargetBar>) -> Element {
    let on_action = move |action| editor.dispatch(action);
    rsx! {
        CardTargetsDrawer { model: editor.model, bars, on_action }
        DiscardAsk { model: editor.model, on_action }
    }
}
