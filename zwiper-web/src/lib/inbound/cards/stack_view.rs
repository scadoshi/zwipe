//! The Stacks view's shared pieces: the deck page's List | Stacks switch,
//! the stack's reveal and details drawer state, and the faces the rows and
//! stacks show.

use std::collections::HashMap;

use components::CardsViewSwitch as SharedCardsViewSwitch;
pub(crate) use components::{StackDetails, use_stack_details_sync};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_ui::deck_cards::stacks::{
    CardsView, DEAL_DURATION, DEAL_STAGGER_CAP, DealCue, deal_delay,
};

use crate::inbound::remembered::{deck_slot, use_remembered};
use crate::outbound::cards_view_store::CardsViewStore;
use crate::outbound::timer;

/// The face each card shows, by card id, the front where it has none: a
/// card screen provides it so its rows, its stack and the `v` key turn the
/// same face. A row with no face of its own here reads and writes this map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RowFaces(pub(crate) Signal<HashMap<Uuid, usize>>);

impl RowFaces {
    /// The face card `id` shows.
    pub(crate) fn of(self, id: Uuid) -> usize {
        self.0.read().get(&id).copied().unwrap_or(0)
    }

    /// Shows card `id` on `face`.
    pub(crate) fn set(self, id: Uuid, face: usize) {
        let Self(mut faces) = self;
        faces.write().insert(id, face);
    }
}

/// Provides the screen's [`RowFaces`].
pub(crate) fn use_row_faces() -> RowFaces {
    let faces = use_signal(HashMap::new);
    use_context_provider(|| RowFaces(faces))
}

/// The deck page's List | Stacks choice for `deck_id`, as last left in this tab; with none, the
/// choice last made on any deck, else the list.
pub(crate) fn use_cards_view(deck_id: Uuid) -> Signal<CardsView> {
    use_remembered(
        deck_slot("deck view", deck_id),
        || CardsViewStore::browser().load(),
        |view| view.key().to_owned(),
        |key| CardsView::from_key(&key),
    )
}

/// Whether the stacks deal their cards in: from entering Stacks in `view` once the cards are
/// `loaded`, and again each time `entries` changes (the Cards opening), for as long as the
/// longest stack takes.
pub(crate) fn use_stacks_dealing(
    view: Signal<CardsView>,
    loaded: bool,
    entries: u32,
) -> Signal<bool> {
    let mut deal_cue = use_signal(DealCue::default);
    let mut dealing = use_signal(|| false);
    let mut last_entries = use_signal(|| entries);
    use_effect(use_reactive!(|loaded, entries| {
        if *last_entries.peek() != entries {
            last_entries.set(entries);
            deal_cue.write().again();
        }
        if deal_cue.write().on(view(), loaded) {
            dealing.set(true);
            spawn(async move {
                timer::sleep(deal_delay(DEAL_STAGGER_CAP).saturating_add(DEAL_DURATION)).await;
                dealing.set(false);
            });
        }
    }));
    dealing
}

/// The View chip row: List and Stacks, the one in `view` selected. A tap
/// stores the choice and calls `on_change`.
#[component]
pub(crate) fn CardsViewSwitch(
    view: Signal<CardsView>,
    #[props(default)] on_change: Option<EventHandler<()>>,
) -> Element {
    rsx! {
        SharedCardsViewSwitch {
            view,
            on_change: move |choice: CardsView| {
                CardsViewStore::browser().save(choice);
                if let Some(handler) = on_change {
                    handler.call(());
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use components::DRAWER_CLASSES;

    use crate::inbound::chrome::shortcuts::STACK_DETAILS_CLASS;

    #[test]
    fn the_drawer_names_the_class_the_keys_pass_through() {
        let classes: Vec<&str> = DRAWER_CLASSES.split_whitespace().collect();
        assert!(classes.contains(&"card-details-drawer"));
        assert!(classes.contains(&STACK_DETAILS_CLASS));
    }
}
