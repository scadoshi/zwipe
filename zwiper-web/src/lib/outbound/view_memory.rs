//! What a card screen shows, kept per deck for the tab's session: the deck page's View, Group, Boards, filter and sort, and the
//! filters Add and Remove narrow with. Back, a revisit and a reload all find them as they were left; signing out forgets them.
//!
//! Everything lives under one `sessionStorage` key as a map from a slot name (the screen, then the deck) to that value's JSON,
//! so signing out removes the one key, and a value another build wrote in a shape this one cannot read costs only that value.

use std::collections::BTreeMap;

use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;
use zwipe_core::domain::card::scryfall_data::colors::Colors;
use zwipe_core::domain::card::search_card::group_cards::GroupByOption;
use zwipe_core::domain::deck::Format;
use zwipe_ui::deck_cards::Boards;
use zwipe_ui::filter::AddContext;
use zwipe_ui::filter::seeded::{LandExclude, Seeded};
use zwipe_ui::stores::filters::FilterScope;

use crate::outbound::storage::{SessionStorage, Storage};

/// The storage key the whole map lives under.
const KEY: &str = "zwiper-web.view-memory";

/// Saves and loads view state in `S`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ViewMemory<S> {
    storage: S,
}

impl ViewMemory<SessionStorage> {
    /// The memory over the browser's `sessionStorage`.
    pub fn browser() -> Self {
        Self::new(SessionStorage)
    }
}

impl<S: Storage> ViewMemory<S> {
    /// The memory over `storage`.
    pub fn new(storage: S) -> Self {
        Self { storage }
    }

    /// The slot for `screen`, for `deck` when the screen is one deck's.
    #[must_use]
    pub fn slot(screen: &str, deck: Option<Uuid>) -> String {
        match deck {
            Some(deck) => format!("{screen} {deck}"),
            None => screen.to_owned(),
        }
    }

    /// The value last saved under `slot`, or `None` when there is none or it is unreadable.
    pub fn load<T: DeserializeOwned>(&self, slot: &str) -> Option<T> {
        serde_json::from_str(self.entries().get(slot)?).ok()
    }

    /// Every slot saved under `prefix`, as the rest of its name and its value, the ones unreadable as `T` left out.
    pub fn load_all<T: DeserializeOwned>(&self, prefix: &str) -> Vec<(String, T)> {
        self.entries()
            .iter()
            .filter_map(|(slot, json)| {
                let rest = slot.strip_prefix(prefix)?.strip_prefix(' ')?;
                Some((rest.to_owned(), serde_json::from_str(json).ok()?))
            })
            .collect()
    }

    /// Saves `value` under `slot`, logging a failure; a lost write only means the next visit starts from the defaults.
    pub fn save<T: Serialize>(&self, slot: &str, value: &T) {
        let Ok(json) = serde_json::to_string(value) else {
            return;
        };
        let mut entries = self.entries();
        if entries.get(slot) == Some(&json) {
            return;
        }
        entries.insert(slot.to_owned(), json);
        self.write(&entries);
    }

    /// Forgets everything, as signing out does.
    pub fn clear(&self) {
        if let Err(e) = self.storage.remove(KEY) {
            tracing::debug!("view memory not cleared: {e}");
        }
    }

    fn entries(&self) -> BTreeMap<String, String> {
        self.storage
            .read(KEY)
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    fn write(&self, entries: &BTreeMap<String, String>) {
        let Ok(raw) = serde_json::to_string(entries) else {
            return;
        };
        if let Err(e) = self.storage.write(KEY, &raw) {
            tracing::debug!("view not remembered: {e}");
        }
    }
}

/// The slot a filter is kept under: its screen's name, then the deck.
#[must_use]
pub fn filter_slot(scope: FilterScope, deck: Uuid) -> String {
    ViewMemory::<SessionStorage>::slot(&format!("filter {}", scope_name(scope)), Some(deck))
}

/// The prefix of every filter slot.
pub const FILTER_PREFIX: &str = "filter";

/// The screen a slot's name stands for, from its name after [`FILTER_PREFIX`]: `"cards <deck>"`.
#[must_use]
pub fn parse_filter_slot(rest: &str) -> Option<(FilterScope, Uuid)> {
    let (name, deck) = rest.rsplit_once(' ')?;
    let scope = [
        FilterScope::Cards,
        FilterScope::Remove,
        FilterScope::AddSearch,
        FilterScope::AddMaybeboard,
    ]
    .into_iter()
    .find(|scope| scope_name(*scope) == name)?;
    Some((scope, Uuid::parse_str(deck).ok()?))
}

fn scope_name(scope: FilterScope) -> &'static str {
    match scope {
        FilterScope::Cards => "cards",
        FilterScope::Remove => "remove",
        FilterScope::AddSearch => "add-search",
        FilterScope::AddMaybeboard => "add-maybeboard",
    }
}

/// The prefix of every slot holding what Add filled into a deck's Search filter by itself; the deck follows.
pub const SEEDED_PREFIX: &str = "add-seeded";

/// What Add filled in as saved: the deck's format, commander colors, whether it had a commander and whether its lands were at the target, then whose the Land exclude was (`Some(true)` for Add's, `Some(false)` for one the user took out).
pub type SeededKey = (Option<Format>, Option<Colors>, bool, bool, Option<bool>);

/// What Add filled in, as saved.
#[must_use]
pub fn seeded_key(seeded: &Seeded) -> SeededKey {
    let Seeded { context, lands } = seeded.clone();
    let lands = match lands {
        LandExclude::NotOurs => None,
        LandExclude::Ours => Some(true),
        LandExclude::TakenOut => Some(false),
    };
    (
        context.format,
        context.colors,
        context.has_commander,
        context.lands_at_target,
        lands,
    )
}

/// What Add filled in, from what was saved as `key`.
#[must_use]
pub fn seeded_from_key(
    (format, colors, has_commander, lands_at_target, lands): SeededKey,
) -> Seeded {
    Seeded {
        context: AddContext {
            format,
            colors,
            has_commander,
            lands_at_target,
        },
        lands: match lands {
            None => LandExclude::NotOurs,
            Some(true) => LandExclude::Ours,
            Some(false) => LandExclude::TakenOut,
        },
    }
}

/// A grouping as saved: its label, which the picker shows too.
#[must_use]
pub fn group_key(group: GroupByOption) -> String {
    group.to_string()
}

/// The grouping saved as `key`.
#[must_use]
pub fn group_from_key(key: &str) -> Option<GroupByOption> {
    GroupByOption::all()
        .into_iter()
        .find(|group| group_key(*group) == key)
}

/// The boards as saved: main, maybe, side.
#[must_use]
pub fn boards_key(boards: Boards) -> (bool, bool, bool) {
    (boards.main, boards.maybe, boards.side)
}

/// The boards saved as `key`.
#[must_use]
pub fn boards_from_key((main, maybe, side): (bool, bool, bool)) -> Boards {
    Boards { main, maybe, side }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;

    use super::*;
    use crate::outbound::storage::MemoryStorage;

    #[test]
    fn a_saved_value_loads_back_for_its_own_deck_only() {
        let memory = ViewMemory::new(MemoryStorage::default());
        let (deck, other) = (Uuid::new_v4(), Uuid::new_v4());
        let slot = ViewMemory::<MemoryStorage>::slot("deck group", Some(deck));
        assert_eq!(memory.load::<String>(&slot), None, "never saved");
        memory.save(&slot, &"Mana value".to_owned());
        assert_eq!(memory.load::<String>(&slot).as_deref(), Some("Mana value"));
        let elsewhere = ViewMemory::<MemoryStorage>::slot("deck group", Some(other));
        assert_eq!(memory.load::<String>(&elsewhere), None, "another deck");
    }

    #[test]
    fn a_slot_names_its_screen_then_its_deck() {
        let deck = Uuid::nil();
        assert_eq!(
            ViewMemory::<MemoryStorage>::slot("deck group", Some(deck)),
            format!("deck group {deck}")
        );
        assert_eq!(
            ViewMemory::<MemoryStorage>::slot("commanders filter", None),
            "commanders filter"
        );
    }

    #[test]
    fn clearing_forgets_every_slot() {
        let memory = ViewMemory::new(MemoryStorage::default());
        memory.save("a", &1_u32);
        memory.save("b", &2_u32);
        memory.clear();
        assert_eq!(memory.load::<u32>("a"), None);
        assert_eq!(memory.load::<u32>("b"), None);
    }

    #[test]
    fn a_value_that_will_not_parse_costs_only_itself() {
        let storage = MemoryStorage::default();
        storage
            .write(KEY, r#"{"a":"not a number","b":"7"}"#)
            .expect("memory takes writes");
        let memory = ViewMemory::new(storage);
        assert_eq!(memory.load::<u32>("a"), None);
        assert_eq!(memory.load::<u32>("b"), Some(7));
    }

    #[test]
    fn a_map_that_will_not_parse_reads_as_empty() {
        let storage = MemoryStorage::default();
        storage.write(KEY, "[1, 2").expect("memory takes writes");
        let memory = ViewMemory::new(storage);
        assert_eq!(memory.load::<u32>("a"), None);
        memory.save("a", &3_u32);
        assert_eq!(
            memory.load::<u32>("a"),
            Some(3),
            "a save starts the map over"
        );
    }

    #[test]
    fn the_map_keeps_the_key_it_has_always_had() {
        assert_eq!(KEY, "zwiper-web.view-memory");
    }

    #[test]
    fn every_group_and_the_boards_round_trip() {
        for group in GroupByOption::all() {
            assert_eq!(group_from_key(&group_key(group)), Some(group));
        }
        assert_eq!(group_from_key("nonsense"), None);
        let boards = Boards {
            main: false,
            maybe: true,
            side: true,
        };
        assert_eq!(boards_from_key(boards_key(boards)), boards);
    }

    #[test]
    fn what_add_filled_in_round_trips_through_its_slot() {
        use zwipe_core::domain::card::scryfall_data::colors::Color;

        let memory = ViewMemory::new(MemoryStorage::default());
        let deck = Uuid::new_v4();
        let slot = ViewMemory::<MemoryStorage>::slot(SEEDED_PREFIX, Some(deck));
        for lands in [
            LandExclude::NotOurs,
            LandExclude::Ours,
            LandExclude::TakenOut,
        ] {
            let seeded = Seeded {
                context: AddContext {
                    format: Some(Format::Commander),
                    colors: Some(Colors::from(vec![Color::Blue, Color::Green])),
                    has_commander: true,
                    lands_at_target: true,
                },
                lands,
            };
            memory.save(&slot, &seeded_key(&seeded));
            let all = memory.load_all::<SeededKey>(SEEDED_PREFIX);
            let (rest, key) = all.first().expect("the slot loads").clone();
            assert_eq!(rest, deck.to_string());
            assert_eq!(seeded_from_key(key), seeded);
        }
        assert!(
            memory
                .load_all::<CardQueryBuilder>(FILTER_PREFIX)
                .is_empty(),
            "it is no filter"
        );
    }

    #[test]
    fn a_filter_slot_names_its_screen_and_deck_and_parses_back() {
        let deck = Uuid::new_v4();
        for scope in [
            FilterScope::Cards,
            FilterScope::Remove,
            FilterScope::AddSearch,
            FilterScope::AddMaybeboard,
        ] {
            let slot = filter_slot(scope, deck);
            let rest = slot
                .strip_prefix(FILTER_PREFIX)
                .and_then(|rest| rest.strip_prefix(' '))
                .expect("every filter slot starts with the prefix");
            assert_eq!(parse_filter_slot(rest), Some((scope, deck)));
        }
        assert_eq!(parse_filter_slot("cards not-a-deck"), None);
        assert_eq!(parse_filter_slot("elsewhere"), None);
    }

    #[test]
    fn filters_load_all_under_their_prefix() {
        let memory = ViewMemory::new(MemoryStorage::default());
        let deck = Uuid::new_v4();
        memory.save(
            &filter_slot(FilterScope::Cards, deck),
            &CardQueryBuilder::with_name_contains("bolt"),
        );
        memory.save("deck group x", &"Type".to_owned());
        let all = memory.load_all::<CardQueryBuilder>(FILTER_PREFIX);
        assert_eq!(all.len(), 1, "the group slot is not a filter");
        let (rest, filter) = &all[0];
        assert_eq!(parse_filter_slot(rest), Some((FilterScope::Cards, deck)));
        assert_eq!(filter.name_contains(), Some("bolt"));
    }
}
