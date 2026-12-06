//! The stores the card screens share for the visit, zwipe-ui's, held in
//! root signals: each screen's filter per deck, Add's parked stacks, Remove's parked places, the
//! per-deck undo log, Remove's deletes still out and a count of the commander maybeboard writes
//! that landed.
//!
//! They live in the root because work outlives the screen that started it:
//! an add's answer lands after Add is gone and still records its undo entry.
//! Nothing here is saved; a reload forgets it, as an app restart does.

use chrono::{DateTime, Utc};
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::deck::Board;
use zwipe_ui::screens::remove_cards::parked::RemoveParking;
use zwipe_ui::stores::filters::FilterStore;
use zwipe_ui::stores::in_flight_removes::InFlightRemoves;
use zwipe_ui::stores::parked::AddStackCache;
use zwipe_ui::stores::undo::UndoStore;

use crate::inbound::root_signal::use_root_signal;

/// A removed card to put back as it was.
#[derive(Debug, Clone, PartialEq)]
pub struct Restore {
    /// The card.
    pub card: Card,
    /// The board it sat on.
    pub board: Board,
    /// The copies it had.
    pub quantity: i32,
    /// When it was starred, if it was.
    pub mvp_at: Option<DateTime<Utc>>,
    /// Whether it was flagged.
    pub flagged: bool,
    /// The copy's finish.
    pub finish: CardFinish,
}

/// The shared card stores. `Copy`; read with `stores.undo.read()`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardStores {
    /// Each card screen's filter per deck.
    pub filters: Signal<FilterStore>,
    /// Add's search stacks parked per deck.
    pub stacks: Signal<AddStackCache>,
    /// Remove's place parked per deck: the card left on top, the board and the swipes.
    pub remove_parking: Signal<RemoveParking>,
    /// The per-deck undo log.
    pub undo: Signal<UndoStore>,
    /// Remove's deletes that have not answered, and the restores undos parked on
    /// them, which go out once the delete lands even after Remove is gone.
    pub removes: Signal<InFlightRemoves<Restore>>,
    /// How many commander maybeboard saves and removes made off the maybeboard screen
    /// (Swipe select, Playstyle) have landed. The maybeboard screen reloads its list when it
    /// changes, so a save shows once the server has it, whichever screen made it.
    pub maybeboard_writes: Signal<u32>,
}

/// Provides [`CardStores`] to everything under the root, in signals the
/// root scope owns, since the root tasks the card screens start write them.
/// Call once, in the root.
pub fn use_card_stores() {
    let stores = CardStores {
        filters: use_root_signal(FilterStore::default),
        stacks: use_root_signal(AddStackCache::default),
        remove_parking: use_root_signal(RemoveParking::default),
        undo: use_root_signal(UndoStore::default),
        removes: use_root_signal(InFlightRemoves::default),
        maybeboard_writes: use_root_signal(|| 0),
    };
    use_context_provider(|| stores);
}

impl CardStores {
    /// Counts a commander maybeboard save or remove that landed, which reloads the
    /// maybeboard screen's list.
    pub fn maybeboard_written(self) {
        let mut writes = self.maybeboard_writes;
        let count = *writes.peek();
        writes.set(count.wrapping_add(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        /// How many times the stand-in maybeboard list loaded.
        static LOADS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    /// The root's stores over a stand-in maybeboard list and a screen that saves once.
    #[component]
    fn MaybeboardRoot() -> Element {
        use_card_stores();
        rsx! {
            MaybeboardList {}
            SavingScreen {}
        }
    }

    /// Loads the way the maybeboard screen does: its effect reads the write count.
    #[component]
    fn MaybeboardList() -> Element {
        let stores: CardStores = use_context();
        use_effect(move || {
            let _written = (stores.maybeboard_writes)();
            LOADS.with(|loads| loads.set(loads.get().saturating_add(1)));
        });
        rsx! {}
    }

    /// A screen whose maybeboard save lands once.
    #[component]
    fn SavingScreen() -> Element {
        let stores: CardStores = use_context();
        use_effect(move || stores.maybeboard_written());
        rsx! {}
    }

    #[test]
    fn a_maybeboard_write_that_lands_reloads_the_list() {
        LOADS.with(|loads| loads.set(0));
        let mut dom = VirtualDom::new(MaybeboardRoot);
        dom.rebuild_in_place();
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate(&mut dioxus::core::NoOpMutations);
        }
        assert_eq!(
            LOADS.with(std::cell::Cell::get),
            2,
            "the first load, then one more once the save landed"
        );
    }
}
