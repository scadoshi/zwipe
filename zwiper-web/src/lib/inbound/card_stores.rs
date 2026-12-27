//! The stores the card screens share for the visit, zwipe-ui's, held in
//! root signals: each screen's filter per deck, Add's parked stacks, Remove's parked places, the
//! per-deck undo log and a count of the commander maybeboard writes
//! that landed.
//!
//! They live in the root because work outlives the screen that started it:
//! an add's answer lands after Add is gone and still records its undo entry.
//! The filters are saved for the tab's session ([`ViewMemory`]), so a reload finds each as it was left, and signing out forgets
//! them. The rest is not saved; a reload forgets it, as an app restart does.

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::screens::remove_cards::parked::RemoveParking;
use zwipe_ui::stores::filters::FilterStore;
use zwipe_ui::stores::parked::AddStackCache;
use zwipe_ui::stores::undo::UndoStore;

use crate::inbound::root_signal::use_root_signal;
use crate::outbound::storage::SessionStorage;
use crate::outbound::view_memory::{self, SeededKey, ViewMemory};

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
        filters: use_root_signal(remembered_filters),
        stacks: use_root_signal(AddStackCache::default),
        remove_parking: use_root_signal(RemoveParking::default),
        undo: use_root_signal(UndoStore::default),
        maybeboard_writes: use_root_signal(|| 0),
    };
    use_context_provider(|| stores);
    remember_filters(stores.filters);
}

/// The filters the tab's session holds, from before a reload.
fn remembered_filters() -> FilterStore {
    let mut store = FilterStore::default();
    for (rest, filter) in
        ViewMemory::browser().load_all::<CardQueryBuilder>(view_memory::FILTER_PREFIX)
    {
        if let Some((scope, deck_id)) = view_memory::parse_filter_slot(&rest) {
            store.park(scope, deck_id, filter);
        }
    }
    for (rest, key) in ViewMemory::browser().load_all::<SeededKey>(view_memory::SEEDED_PREFIX) {
        if let Ok(deck_id) = Uuid::parse_str(&rest) {
            store.park_seeded(deck_id, view_memory::seeded_from_key(key));
        }
    }
    store
}

/// Saves the filters as they change for the tab's session; once the session ends, forgets them, here and in the tab.
fn remember_filters(mut filters: Signal<FilterStore>) {
    let session = try_use_context::<Signal<Option<Session>>>();
    use_effect(move || {
        let memory = ViewMemory::browser();
        if session.is_some_and(|session| session.read().is_none()) {
            memory.clear();
            filters.set(FilterStore::default());
            return;
        }
        for (scope, deck_id, filter) in filters.read().entries() {
            memory.save(&view_memory::filter_slot(scope, deck_id), filter);
        }
        for (deck_id, seeded) in filters.read().all_seeded() {
            memory.save(
                &ViewMemory::<SessionStorage>::slot(view_memory::SEEDED_PREFIX, Some(deck_id)),
                &view_memory::seeded_key(seeded),
            );
        }
    });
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
