//! Remove's place parked per deck, so coming back to a deck's Remove with the same filter finds
//! the card it left on top and its swipes still there to undo.
//!
//! The cards themselves are not kept: the deck is fetched again on the way back, and the stack is
//! dealt from it as on any visit. The park holds which card was on top, by the cards that were
//! still to come in the cycle, and the swipes.

use std::collections::HashSet;

use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;

use super::BoardFilter;
use crate::stack::{CardStack, RemoveAction};
use crate::stores::parked::{MAX_PARKED_DECKS, PARKED_BEHIND_CARDS};

/// One deck's parked Remove.
#[derive(Debug, Clone, PartialEq)]
pub struct ParkedRemove {
    /// The cards from the one on top round the cycle back to the one before it, by id.
    pub ahead: Vec<Uuid>,
    /// The swipes, oldest first, for undo.
    pub history: Vec<RemoveAction>,
    /// The board and the card of each keep in `history`, oldest first.
    pub kept: Vec<(BoardFilter, Uuid)>,
    /// The board picked.
    pub board: BoardFilter,
    /// The filter the stack was dealt under; another filter makes the park stale.
    pub filter: CardQueryBuilder,
    /// The last swipe's word in the screen's chip, which the client sets as it parks and shows
    /// again on the way back.
    pub last: Option<String>,
    /// The cards of the removes in `history` whose delete was still out as the place was read:
    /// the deck fetched on the way back may hold such a card though its remove stands.
    pub unlanded: Vec<Uuid>,
}

impl ParkedRemove {
    /// The place `stack` is at, dealt from `board` under `filter`. `None` when there is nothing to
    /// come back to: no swipe and the first card on top.
    #[must_use]
    pub fn of(
        stack: &CardStack<RemoveAction>,
        board: BoardFilter,
        filter: &CardQueryBuilder,
    ) -> Option<Self> {
        let (cards, index, mut history) = stack.park_state();
        if history.is_empty() && index == 0 {
            return None;
        }
        let at = index.min(cards.len());
        let (before, from) = cards.split_at(at);
        let ahead = from
            .iter()
            .chain(before)
            .map(|c| c.scryfall_data.id)
            .collect();
        let excess = history.len().saturating_sub(PARKED_BEHIND_CARDS);
        history.drain(..excess);
        Some(Self {
            ahead,
            history,
            kept: Vec::new(),
            board,
            filter: filter.clone(),
            last: None,
            unlanded: Vec::new(),
        })
    }

    /// The place with `unlanded`, the cards whose delete is still out.
    #[must_use]
    pub fn with_unlanded(mut self, unlanded: Vec<Uuid>) -> Self {
        self.unlanded = unlanded;
        self
    }

    /// The place with the board and card of each keep still in its history, the newest of `kept`.
    #[must_use]
    pub fn with_kept(mut self, kept: &[(BoardFilter, Uuid)]) -> Self {
        let keeps = self
            .history
            .iter()
            .filter(|action| matches!(action, RemoveAction::Keep))
            .count();
        let excess = kept.len().saturating_sub(keeps);
        self.kept = kept.iter().skip(excess).copied().collect();
        self
    }

    /// Puts the parked place on `stack`, freshly dealt: its swipes back for undo and the top card
    /// on the first of `ahead` still dealt, so a card gone from the deck since is passed over.
    pub fn resume(self, stack: &mut CardStack<RemoveAction>) {
        let cards = stack.cards().to_vec();
        let dealt: HashSet<Uuid> = cards.iter().map(|c| c.scryfall_data.id).collect();
        let top = self.ahead.iter().find(|id| dealt.contains(id));
        let index = top
            .and_then(|id| cards.iter().position(|c| c.scryfall_data.id == *id))
            .unwrap_or_default();
        stack.restore(cards, index, self.history);
    }
}

/// Parked Removes, most recently used first.
#[derive(Debug, Default)]
pub struct RemoveParking {
    entries: Vec<(Uuid, ParkedRemove)>,
}

impl RemoveParking {
    /// Parks `deck_id`'s place, or forgets it when `parked` is `None`, and drops the oldest past
    /// [`MAX_PARKED_DECKS`].
    pub fn park(&mut self, deck_id: Uuid, parked: Option<ParkedRemove>) {
        self.entries.retain(|(id, _)| *id != deck_id);
        if let Some(parked) = parked {
            self.entries.insert(0, (deck_id, parked));
            self.entries.truncate(MAX_PARKED_DECKS);
        }
    }

    /// Takes `deck_id`'s place out, when it was parked under `filter`.
    pub fn take(&mut self, deck_id: Uuid, filter: &CardQueryBuilder) -> Option<ParkedRemove> {
        let at = self.entries.iter().position(|(id, _)| *id == deck_id)?;
        let (_, parked) = self.entries.remove(at);
        (parked.filter == *filter).then_some(parked)
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::Card;

    use super::*;
    use crate::test_support::card;

    fn cards(names: &[&str]) -> Vec<Card> {
        names.iter().map(|n| card(n)).collect()
    }

    fn dealt(cards: &[Card]) -> CardStack<RemoveAction> {
        let mut stack = CardStack::default();
        stack.replace(cards.to_vec());
        stack
    }

    /// `cards` without the one named `name`.
    fn without(cards: &[Card], name: &str) -> Vec<Card> {
        cards
            .iter()
            .filter(|c| c.scryfall_data.name != name)
            .cloned()
            .collect()
    }

    fn top(stack: &CardStack<RemoveAction>) -> String {
        stack
            .current_wrapping()
            .map_or_default(|c| c.scryfall_data.name.clone())
    }

    /// Two keeps, leave, come back: the third card is on top and both keeps undo.
    #[test]
    fn coming_back_finds_the_card_left_on_top_and_its_swipes() {
        let deck_cards = cards(&["a", "b", "c", "d"]);
        let mut stack = dealt(&deck_cards);
        for _ in 0..2 {
            stack.record(RemoveAction::Keep);
            stack.advance_wrapping();
        }
        let filter = CardQueryBuilder::default();
        let mut parking = RemoveParking::default();
        let deck = Uuid::new_v4();
        parking.park(deck, ParkedRemove::of(&stack, BoardFilter::Deck, &filter));

        let mut back = dealt(&deck_cards);
        let parked = parking.take(deck, &filter).unwrap();
        assert_eq!(parked.board, BoardFilter::Deck);
        parked.resume(&mut back);
        assert_eq!(top(&back), "c");
        assert!(back.has_history());
        assert_eq!(back.pop_action(), Some(RemoveAction::Keep));
        assert!(back.retreat_wrapping());
        assert_eq!(top(&back), "b", "the undo steps back onto the kept card");
        assert!(parking.take(deck, &filter).is_none(), "taking removes it");
    }

    /// The card left on top went from the deck meanwhile: the next one in the cycle is on top.
    #[test]
    fn a_top_card_gone_since_passes_to_the_next() {
        let deck_cards = cards(&["a", "b", "c", "d"]);
        let mut stack = dealt(&deck_cards);
        stack.record(RemoveAction::Keep);
        stack.advance_wrapping();
        stack.record(RemoveAction::Keep);
        stack.advance_wrapping();
        stack.record(RemoveAction::Keep);
        stack.advance_wrapping();
        let parked =
            ParkedRemove::of(&stack, BoardFilter::Deck, &CardQueryBuilder::default()).unwrap();
        assert_eq!(parked.ahead.len(), 4, "round the cycle");

        let mut back = dealt(&without(&deck_cards, "d"));
        parked.resume(&mut back);
        assert_eq!(top(&back), "a", "past d, the cycle comes round to a");
    }

    /// Nothing swiped and the first card on top: nothing to park, and an old park goes.
    #[test]
    fn an_untouched_stack_parks_nothing() {
        let filter = CardQueryBuilder::default();
        let stack = dealt(&cards(&["a", "b"]));
        assert!(ParkedRemove::of(&stack, BoardFilter::Deck, &filter).is_none());

        let mut swiped = dealt(&cards(&["a", "b"]));
        swiped.record(RemoveAction::Keep);
        swiped.advance_wrapping();
        let mut parking = RemoveParking::default();
        let deck = Uuid::new_v4();
        parking.park(
            deck,
            ParkedRemove::of(&swiped, BoardFilter::Sideboard, &filter),
        );
        parking.park(deck, ParkedRemove::of(&stack, BoardFilter::Deck, &filter));
        assert!(parking.take(deck, &filter).is_none());
    }

    /// Another filter since: the park is stale and goes.
    #[test]
    fn another_filter_finds_no_park() {
        let mut stack = dealt(&cards(&["a", "b"]));
        stack.record(RemoveAction::Keep);
        stack.advance_wrapping();
        let mut parking = RemoveParking::default();
        let deck = Uuid::new_v4();
        parking.park(
            deck,
            ParkedRemove::of(&stack, BoardFilter::Deck, &CardQueryBuilder::default()),
        );
        let mut other = CardQueryBuilder::default();
        other.set_name_contains("bolt");
        assert!(parking.take(deck, &other).is_none());
        assert!(
            parking.take(deck, &CardQueryBuilder::default()).is_none(),
            "a stale park is dropped"
        );
    }

    /// Past fifty swipes only the newest fifty undo after coming back.
    #[test]
    fn the_undo_depth_is_fifty() {
        let mut stack = dealt(&cards(&["a", "b"]));
        for _ in 0..70 {
            stack.record(RemoveAction::Keep);
            stack.advance_wrapping();
        }
        let parked =
            ParkedRemove::of(&stack, BoardFilter::Deck, &CardQueryBuilder::default()).unwrap();
        assert_eq!(parked.history.len(), PARKED_BEHIND_CARDS);
    }

    /// The chip's last word rides with the place, and a place read off a stack starts with none.
    #[test]
    fn the_last_word_comes_back_with_the_place() {
        let mut stack = dealt(&cards(&["a", "b"]));
        stack.record(RemoveAction::Keep);
        stack.advance_wrapping();
        let filter = CardQueryBuilder::default();
        let mut place = ParkedRemove::of(&stack, BoardFilter::Deck, &filter).unwrap();
        assert_eq!(place.last, None);
        place.last = Some("Kept".into());
        let mut parking = RemoveParking::default();
        let deck = Uuid::new_v4();
        parking.park(deck, Some(place));
        assert_eq!(
            parking.take(deck, &filter).and_then(|p| p.last),
            Some("Kept".into())
        );
    }
}
