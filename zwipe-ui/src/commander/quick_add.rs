//! The Commanders Quick add: its query, the debounced search behind it, the results and the
//! highlighted one. Every client keeps one and performs what it asks for.

use std::collections::HashSet;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::deck::Format;

use crate::commander::maybeboard::{self, Step};
use crate::generation::Ticket;
use crate::timing;

/// The commander search behind the Quick add input, for `query`.
#[must_use]
pub fn search_query(query: &str) -> CardQueryBuilder {
    let mut builder = CardQueryBuilder::with_name_contains(query.trim());
    builder
        .set_is_commander_in_format(Format::Commander)
        .set_is_token(false)
        .set_sort(CardSortKey::BestMatch)
        .set_limit(timing::MAYBEBOARD_QUICK_ADD_LIMIT);
    builder
}

/// What floats under the Quick add input once the query is long enough to search.
#[derive(Debug, Clone, PartialEq)]
pub enum QuickAddResults {
    /// The search waits out its debounce or is out: ghost result chips.
    Searching,
    /// The search found nothing that isn't saved yet: one No results chip.
    Empty,
    /// The commanders that can still be added, in the search's order, each a chip.
    Found(Vec<Card>),
}

/// The Quick add input and its search. A reply lands only for the newest query edit's ticket.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct QuickAdd {
    query: String,
    /// The query edit whose debounce or search may still land.
    waiting: Option<Ticket>,
    /// A search for the current query waits out its debounce or is out.
    searching: bool,
    /// The last search's commanders, saved ones included.
    results: Vec<Card>,
    /// The results on their way to being saved, by oracle id: left out until the add fails.
    taken: HashSet<Uuid>,
    highlight: Option<usize>,
    /// Escape closed the pane; the next edit opens it again.
    closed: bool,
}

impl QuickAdd {
    /// The input reads `query`, the edit holding `ticket`. True when the query is long enough to
    /// search, so the client waits out [`timing::QUICK_ADD_DEBOUNCE`] and calls
    /// [`Self::debounced`]; a shorter one clears the results.
    pub fn type_query(&mut self, query: String, ticket: Ticket) -> bool {
        self.query = query;
        self.highlight = None;
        self.closed = false;
        let searches = self.searching_catalog();
        self.waiting = searches.then_some(ticket);
        self.searching = searches;
        if !searches {
            self.results.clear();
            self.taken.clear();
        }
        searches
    }

    /// The debounce for `ticket` is over: the search to send, or `None` when a newer edit
    /// replaced it or the query cannot build.
    pub fn debounced(&mut self, ticket: Ticket) -> Option<CardQuery> {
        if self.waiting != Some(ticket) {
            return None;
        }
        let query = search_query(&self.query).build().ok();
        if query.is_none() {
            self.settle(ticket);
        }
        query
    }

    /// The search holding `ticket` found `cards`.
    pub fn searched(&mut self, ticket: Ticket, cards: Vec<Card>) {
        if self.settle(ticket) {
            self.results = cards;
            self.taken.clear();
        }
    }

    /// The search holding `ticket` ended, found or failed; true when it was the newest.
    pub fn settle(&mut self, ticket: Ticket) -> bool {
        let newest = self.waiting == Some(ticket);
        if newest {
            self.waiting = None;
            self.searching = false;
        }
        newest
    }

    /// Moves the highlight one step among the results not in `saved`.
    pub fn step(&mut self, step: Step, saved: &HashSet<Uuid>) {
        self.highlight =
            maybeboard::step_highlight(self.highlight, self.addable(saved).len(), step);
    }

    /// The highlighted result's oracle id among those not in `saved`.
    #[must_use]
    pub fn highlighted(&self, saved: &HashSet<Uuid>) -> Option<Uuid> {
        let at = self.highlight?;
        self.addable(saved)
            .get(at)
            .and_then(|c| c.scryfall_data.oracle_id)
    }

    /// Takes the result with `oracle_id` out of the results, to be saved, and clears the
    /// highlight. [`Self::put_back`] returns it when the save fails.
    pub fn take(&mut self, oracle_id: Uuid) -> Option<Card> {
        let card = self
            .results
            .iter()
            .find(|c| c.scryfall_data.oracle_id == Some(oracle_id))?
            .clone();
        if !self.taken.insert(oracle_id) {
            return None;
        }
        self.highlight = None;
        Some(card)
    }

    /// Shows the result [`Self::take`] took in its old place, for another try, and clears the
    /// highlight. Does nothing once a newer search has replaced the results.
    pub fn put_back(&mut self, oracle_id: Uuid) {
        if self.taken.remove(&oracle_id) {
            self.highlight = None;
        }
    }

    /// Closes the pane and keeps the text, as Escape does; the next edit opens it again.
    pub fn close(&mut self) {
        self.closed = true;
        self.highlight = None;
    }

    /// The input's text.
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Whether the trimmed query is long enough to search.
    #[must_use]
    pub fn searching_catalog(&self) -> bool {
        self.query.trim().len() >= timing::QUICK_ADD_MIN_CHARS
    }

    /// What floats under the input, leaving out what is in `saved`, or `None` while the query is
    /// too short to search or the pane is closed.
    #[must_use]
    pub fn results(&self, saved: &HashSet<Uuid>) -> Option<QuickAddResults> {
        if self.closed || !self.searching_catalog() {
            return None;
        }
        if self.searching {
            return Some(QuickAddResults::Searching);
        }
        let found = self.addable(saved);
        Some(if found.is_empty() {
            QuickAddResults::Empty
        } else {
            QuickAddResults::Found(found)
        })
    }

    /// The highlighted result's place among [`QuickAddResults::Found`]'s, if any.
    #[must_use]
    pub fn highlight(&self) -> Option<usize> {
        self.highlight
    }

    /// The results that can still be added: an oracle id, not in `saved`, no add on its way.
    fn addable(&self, saved: &HashSet<Uuid>) -> Vec<Card> {
        self.results
            .iter()
            .filter(|c| maybeboard::is_addable(c.scryfall_data.oracle_id, saved))
            .filter(|c| {
                c.scryfall_data
                    .oracle_id
                    .is_none_or(|id| !self.taken.contains(&id))
            })
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generation::Generation;

    #[test]
    fn escape_closes_the_pane_and_keeps_the_text_until_the_next_edit() {
        let mut tickets = Generation::default();
        let mut quick = QuickAdd::default();
        let ticket = tickets.next_ticket();
        assert!(quick.type_query("atraxa".to_owned(), ticket));
        quick.searched(ticket, Vec::new());
        assert_eq!(quick.results(&HashSet::new()), Some(QuickAddResults::Empty));

        quick.close();
        assert_eq!(quick.results(&HashSet::new()), None);
        assert_eq!(quick.query(), "atraxa");

        assert!(quick.type_query("atraxa,".to_owned(), tickets.next_ticket()));
        assert_eq!(
            quick.results(&HashSet::new()),
            Some(QuickAddResults::Searching)
        );
    }
}
