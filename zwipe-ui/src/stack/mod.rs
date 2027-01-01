//! The swipe stacks the Add and Remove screens share, ported from the app's `CardStack` and its action models.
//!
//! Two cursor disciplines share [`CardStack`]. A linear stack (Add's search source) walks forward through a paged list and keeps swiped cards behind the cursor, so undo steps back onto the card it undoes. A cycling stack (Add's maybeboard source, Remove) wraps around a fixed list and drops cards from it, so its actions carry the card for undo to put back.

pub mod browse;
pub mod double_tap;
pub mod throws;

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::mem;

use chrono::{DateTime, Utc};
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::deck::Board;

/// Most cards a search stack holds before the user must refresh.
pub const MAX_CARDS_IN_STACK: usize = 500;

/// From this many cards, a toast warns of the cap every [`STACK_WARNING_EVERY`] cards.
pub const CARDS_WARNING_THRESHOLD: usize = 400;

/// How often the cap warning repeats once past [`CARDS_WARNING_THRESHOLD`].
pub const STACK_WARNING_EVERY: usize = 100;

/// The toast when a swipe stack runs out under the user's swipes, on every swipe screen. It is a
/// toast, not a swipe's confirmation, so it shows whatever the confirmation setting is, and it
/// takes the place of the last swipe's own line.
pub const NO_CARDS_LEFT: &str = "No cards left";

/// The note an Add stack's ghost card carries when the filter matches no card, so the empty pile
/// says why it is empty after the toast has gone.
pub const NO_CARDS_MATCH: &str = "No cards match your filters";

/// The cards a swipe surface shows at once, the top one taking input.
pub const STACK_DEPTH: usize = 10;

/// Whether a swipe stack whose top card is `top` still draws its ghost
/// under that card and keeps the cards under it hidden: until the top's id
/// is in `shown` (cards whose image has loaded and decoded, failed, or that
/// have no art), and while it is `painting` (its image came in while it was
/// the top, and has yet to have [`crate::timing::TOP_PAINT_GRACE`] to
/// paint). A card that loaded under the top shows at once when it comes up,
/// so a swipe never holds the ghost.
#[must_use]
pub fn ghost_held<S: BuildHasher>(
    top: Option<Uuid>,
    shown: &HashSet<Uuid, S>,
    painting: Option<Uuid>,
) -> bool {
    top.is_some_and(|id| !shown.contains(&id) || painting == Some(id))
}

/// A swipe direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Left.
    Left,
    /// Right.
    Right,
    /// Up.
    Up,
}

/// What every stack action shares: the side its card left by, so undo can bring it back from there.
pub trait StackAction {
    /// The side the card left by.
    fn exited(&self) -> Direction;
}

/// A swipe on Add's search stack. It carries no card: the card stays behind the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddAction {
    /// Left: skipped for a week.
    Skip,
    /// Right: added to the deck.
    Add,
    /// Up: added to the maybeboard.
    Maybe,
}

impl StackAction for AddAction {
    fn exited(&self) -> Direction {
        match self {
            Self::Skip => Direction::Left,
            Self::Add => Direction::Right,
            Self::Maybe => Direction::Up,
        }
    }
}

/// A swipe on Add's maybeboard stack.
#[derive(Debug, Clone, PartialEq)]
pub enum MaybeboardAction {
    /// Left: cycled past.
    Skip,
    /// Right: promoted to the deck, which drops it from the stack.
    Promote {
        /// The promoted card, for undo to put back.
        card: Box<Card>,
    },
}

impl StackAction for MaybeboardAction {
    fn exited(&self) -> Direction {
        match self {
            Self::Skip => Direction::Left,
            Self::Promote { .. } => Direction::Right,
        }
    }
}

/// A swipe on the Remove stack.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoveAction {
    /// Left: kept, cycled past; the card stays in the deck.
    Keep,
    /// Right: every copy removed from the deck.
    Remove {
        /// The removed card, for undo to put back.
        card: Box<Card>,
        /// The board it sat on, so undo puts it back there.
        board: Board,
        /// The copies the deck held, so undo restores all of them.
        quantity: i32,
        /// When it was starred as an MVP, so undo restores the star.
        mvp_at: Option<DateTime<Utc>>,
        /// Whether it was flagged, so undo restores the flag.
        flagged: bool,
        /// The copy's finish, so undo puts back the same copy.
        finish: CardFinish,
    },
    /// Right where a swipe takes one copy: the deck keeps the rest.
    RemoveOne {
        /// The card, for undo to show again.
        card: Box<Card>,
        /// The board it sits on.
        board: Board,
        /// The copies the deck held before the swipe.
        quantity: i32,
    },
    /// Up: moved between the main board and the maybeboard.
    MoveBoard {
        /// The moved card.
        card: Box<Card>,
        /// The board it left.
        from: Board,
        /// The board it went to.
        to: Board,
        /// Its star time when the move took it off the main board, which drops the star, so undo stars it again.
        starred: Option<DateTime<Utc>>,
    },
}

impl StackAction for RemoveAction {
    fn exited(&self) -> Direction {
        match self {
            Self::Keep => Direction::Left,
            Self::Remove { .. } | Self::RemoveOne { .. } => Direction::Right,
            Self::MoveBoard { .. } => Direction::Up,
        }
    }
}

/// A swipeable stack: its cards, the cursor, the undo history, and the side the top card is coming back from after an undo.
#[derive(Debug, Clone, PartialEq)]
pub struct CardStack<A> {
    cards: Vec<Card>,
    index: usize,
    history: Vec<A>,
    entering: Option<Direction>,
    /// How many of the first cards were swiped under an earlier search and
    /// kept by [`CardStack::replace_ahead`] for undo to reach.
    kept: usize,
}

impl<A> Default for CardStack<A> {
    fn default() -> Self {
        Self {
            cards: Vec::new(),
            index: 0,
            history: Vec::new(),
            entering: None,
            kept: 0,
        }
    }
}

impl<A> CardStack<A> {
    /// The stack's cards.
    #[must_use]
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    /// How many cards the stack holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.cards.len()
    }

    /// Whether the stack holds no cards.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// The cursor.
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    /// Whether there is a swipe to undo.
    #[must_use]
    pub fn has_history(&self) -> bool {
        !self.history.is_empty()
    }

    /// The swipes so far, oldest first.
    #[must_use]
    pub fn history(&self) -> &[A] {
        &self.history
    }

    /// The side the top card is coming back from after an undo, until the next swipe or key.
    #[must_use]
    pub fn entering(&self) -> Option<Direction> {
        self.entering
    }

    /// Up to [`STACK_DEPTH`] cards from the cursor.
    #[must_use]
    pub fn window(&self) -> &[Card] {
        let end = self.index.saturating_add(STACK_DEPTH).min(self.cards.len());
        self.cards.get(self.index..end).unwrap_or_default()
    }

    /// The card under the cursor on a linear stack; `None` once the cursor is past the end.
    #[must_use]
    pub fn current(&self) -> Option<&Card> {
        self.cards.get(self.index)
    }

    /// The card under the cursor on a cycling stack, wrapping around; `None` only when empty.
    #[must_use]
    pub fn current_wrapping(&self) -> Option<&Card> {
        self.cards.get(self.index.checked_rem(self.cards.len())?)
    }

    /// The card under the top one on a linear stack.
    #[must_use]
    pub fn next(&self) -> Option<&Card> {
        self.cards.get(self.index.checked_add(1)?)
    }

    /// The card under the top one on a cycling stack, wrapping around; `None` with fewer than two cards, since the top card would sit under itself.
    #[must_use]
    pub fn next_wrapping(&self) -> Option<&Card> {
        if self.cards.len() < 2 {
            return None;
        }
        let at = self.index.checked_add(1)?.checked_rem(self.cards.len())?;
        self.cards.get(at)
    }

    /// Swaps in new cards and moves the cursor to the first. History stays.
    pub fn replace(&mut self, cards: Vec<Card>) {
        self.cards = cards;
        self.index = 0;
        self.kept = 0;
    }

    /// Takes in the pile as it now stands, in the order it had, with cards new to it last. The cursor stays on its card, or goes to the next one still there, and the history stays, so a cycling stack picks up where it was left.
    pub fn renew(&mut self, mut cards: Vec<Card>) {
        let places: HashMap<Uuid, usize> = self
            .cards
            .iter()
            .enumerate()
            .map(|(at, c)| (c.scryfall_data.id, at))
            .collect();
        cards.sort_by_key(|c| {
            places
                .get(&c.scryfall_data.id)
                .copied()
                .unwrap_or(usize::MAX)
        });
        let index = self
            .cards
            .iter()
            .cycle()
            .skip(self.index)
            .take(self.cards.len())
            .find_map(|old| {
                cards
                    .iter()
                    .position(|c| c.scryfall_data.id == old.scryfall_data.id)
            })
            .unwrap_or_default();
        self.replace(cards);
        self.index = index;
        self.entering = None;
    }

    /// Swaps the cards ahead of the cursor for new ones and moves the cursor to the first of them. The swiped cards stay behind it with the history, so undo still reaches them; a new card already among them is dropped.
    pub fn replace_ahead(&mut self, cards: Vec<Card>) {
        self.cards.truncate(self.index);
        self.kept = self.cards.len();
        let swiped: HashSet<Uuid> = self.cards.iter().map(|c| c.scryfall_data.id).collect();
        self.cards.extend(
            cards
                .into_iter()
                .filter(|c| !swiped.contains(&c.scryfall_data.id)),
        );
        self.entering = None;
    }

    /// Drops the cards ahead of the cursor, keeping the swiped ones and the history for undo.
    pub fn clear_ahead(&mut self) {
        self.replace_ahead(Vec::new());
    }

    /// Whether the live search put any card on the stack, as against cards kept from an earlier one by [`CardStack::replace_ahead`].
    #[must_use]
    pub fn has_served(&self) -> bool {
        self.cards.len() > self.kept
    }

    /// Drops each card ahead of the cursor that `keep` turns down. The swiped cards, the cursor and the history stay.
    pub fn retain_ahead(&mut self, mut keep: impl FnMut(&Card) -> bool) {
        let swiped = self.index;
        let mut at = 0usize;
        self.cards.retain(|card| {
            let ahead = at >= swiped;
            at = at.saturating_add(1);
            !ahead || keep(card)
        });
        self.kept = self.kept.min(self.cards.len());
    }

    /// Appends a page of cards.
    pub fn append(&mut self, more: Vec<Card>) {
        self.cards.extend(more);
    }

    /// Moves the cursor to the first card and drops the history; the cards stay.
    pub fn rewind(&mut self) {
        self.index = 0;
        self.history.clear();
        self.entering = None;
    }

    /// Drops everything.
    pub fn reset(&mut self) {
        self.cards.clear();
        self.index = 0;
        self.history.clear();
        self.entering = None;
        self.kept = 0;
    }

    /// The cards, cursor and history, for parking.
    #[must_use]
    pub fn park_state(&self) -> (Vec<Card>, usize, Vec<A>)
    where
        A: Clone,
    {
        (self.cards.clone(), self.index, self.history.clone())
    }

    /// Restores a parked stack, the cursor kept within the cards.
    pub fn restore(&mut self, cards: Vec<Card>, index: usize, history: Vec<A>) {
        self.index = index.min(cards.len());
        self.cards = cards;
        self.history = history;
        self.entering = None;
        self.kept = 0;
    }

    /// Moves the cursor onto the card `id`, keeping the history. Returns false, the cursor
    /// unmoved, when the stack doesn't hold it.
    pub fn seek(&mut self, id: Uuid) -> bool {
        let Some(at) = self.cards.iter().position(|c| c.scryfall_data.id == id) else {
            return false;
        };
        self.index = at;
        self.entering = None;
        true
    }

    /// Drops the card under a cycling stack's cursor so the next one slides in, wrapping to the
    /// first card when it was the last, as [`CardStack::advance_wrapping`] does. Does nothing past
    /// the end.
    pub fn remove_current_wrapping(&mut self) {
        if self.index < self.cards.len() {
            self.cards.remove(self.index);
        }
        if self.index >= self.cards.len() {
            self.index = 0;
        }
    }

    /// Drops the card `id` wherever it sits, the cursor staying on the card it was on, or on
    /// the next when it was on this one.
    pub fn drop_card(&mut self, id: Uuid) {
        let Some(at) = self.cards.iter().position(|c| c.scryfall_data.id == id) else {
            return;
        };
        self.cards.remove(at);
        if at < self.index {
            self.index = self.index.saturating_sub(1);
        }
        if self.index >= self.cards.len() {
            self.index = 0;
        }
    }

    /// Puts a card back under the cursor, the undo of [`CardStack::remove_current_wrapping`].
    pub fn insert_current(&mut self, card: Card) {
        let at = self.index.min(self.cards.len());
        self.cards.insert(at, card);
    }

    /// Swaps the card under the cursor for another, such as a chosen printing. Does nothing past the end.
    pub fn replace_current(&mut self, card: Card) {
        if let Some(slot) = self.cards.get_mut(self.index) {
            *slot = card;
        }
    }

    /// Moves a linear stack's cursor forward; it may land one past the end. Returns false when it already was there.
    pub fn advance(&mut self) -> bool {
        let next = self.index.saturating_add(1);
        if next <= self.cards.len() {
            self.index = next;
            true
        } else {
            false
        }
    }

    /// Moves a cycling stack's cursor forward, wrapping to the first card.
    pub fn advance_wrapping(&mut self) {
        if let Some(next) = self.index.saturating_add(1).checked_rem(self.cards.len()) {
            self.index = next;
        }
    }

    /// Moves a cycling stack's cursor back, wrapping to the last card. Returns false when the stack is empty.
    pub fn retreat_wrapping(&mut self) -> bool {
        let len = self.cards.len();
        if len == 0 {
            return false;
        }
        self.index = match self.index.checked_sub(1) {
            Some(previous) => previous.min(len.saturating_sub(1)),
            None => len.saturating_sub(1),
        };
        true
    }

    /// A linear stack's standing swipes, oldest first, each with its card.
    pub fn swiped(&self) -> impl Iterator<Item = (&Card, &A)> {
        let first = self.index.saturating_sub(self.history.len());
        self.cards.iter().skip(first).zip(&self.history)
    }

    /// Drops from a linear stack each swiped card, with its history entry, that `keep` turns down, so undo steps past it. The newest swipes sit just behind the cursor, one card each.
    pub fn retain_swiped(&mut self, mut keep: impl FnMut(&Card, &A) -> bool) {
        let Some(first) = self.index.checked_sub(self.history.len()) else {
            return;
        };
        let swiped = self.cards.drain(first..self.index).collect::<Vec<Card>>();
        let history = mem::take(&mut self.history);
        let (mut cards, mut actions) = (Vec::new(), Vec::new());
        for (at, (card, action)) in (first..).zip(swiped.into_iter().zip(history)) {
            if keep(&card, &action) {
                cards.push(card);
                actions.push(action);
            } else if at < self.kept {
                self.kept = self.kept.saturating_sub(1);
            }
        }
        self.index = first.saturating_add(cards.len());
        self.cards.splice(first..first, cards);
        self.history = actions;
    }

    /// Drops each swipe from the history that `keep` turns down, the cards staying where they are.
    pub fn retain_history(&mut self, keep: impl FnMut(&A) -> bool) {
        self.history.retain(keep);
    }

    /// Records a committed swipe for undo.
    pub fn record(&mut self, action: A) {
        self.history.push(action);
    }

    /// The newest swipe, taken off the history.
    pub fn pop_action(&mut self) -> Option<A> {
        self.history.pop()
    }

    /// Reverses a [`CardStack::step_back`] after its undo failed: records the action again and moves the cursor forward.
    pub fn unwind_undo(&mut self, action: A) {
        self.history.push(action);
        self.index = self.index.saturating_add(1);
        self.entering = None;
    }

    /// Puts a swipe back after its undo was refused, wherever the pile stands since: `card` goes
    /// just behind the cursor of a linear stack as its newest swipe. A card swiped again since
    /// stays as it is.
    pub fn put_back_swipe(&mut self, card: Card, action: A) {
        let id = card.scryfall_data.id;
        let first = self.index.saturating_sub(self.history.len());
        let at = self.cards.iter().position(|c| c.scryfall_data.id == id);
        if at.is_some_and(|at| (first..self.index).contains(&at)) {
            return;
        }
        if at == Some(self.index) {
            self.entering = None;
        }
        if let Some(at) = at {
            self.cards.remove(at);
            if at < self.index {
                self.index = self.index.saturating_sub(1);
            }
        }
        let behind = self.index.min(self.cards.len());
        self.cards.insert(behind, card);
        self.index = behind.saturating_add(1);
        self.history.push(action);
    }

    /// Marks the next card as entering from `direction`, for the client's motion.
    pub fn prime_entering(&mut self, direction: Direction) {
        self.entering = Some(direction);
    }

    /// Clears the entering mark.
    pub fn cancel_entering(&mut self) {
        self.entering = None;
    }
}

impl<A: StackAction> CardStack<A> {
    /// Steps a linear stack's cursor back onto the card `action` swiped and marks it as coming back from the side it left. Returns false at the first card.
    pub fn step_back(&mut self, action: &A) -> bool {
        let Some(previous) = self.index.checked_sub(1) else {
            return false;
        };
        self.index = previous;
        self.entering = Some(action.exited());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::card;

    #[test]
    fn the_ghost_holds_until_the_top_card_shows_and_has_had_time_to_paint() {
        let (top, under) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mut shown = HashSet::new();
        assert!(ghost_held(Some(top), &shown, None), "nothing shown yet");
        shown.insert(under);
        assert!(
            ghost_held(Some(top), &shown, None),
            "a card under the top showing does not release it"
        );
        shown.insert(top);
        assert!(
            ghost_held(Some(top), &shown, Some(top)),
            "came in while on top: held while it paints"
        );
        assert!(!ghost_held(Some(top), &shown, None), "shown and painted");
        assert!(!ghost_held(None, &shown, None), "no top, no ghost");
    }

    #[test]
    fn a_card_that_loaded_under_the_top_shows_at_once_when_it_comes_up() {
        // Every swipe makes the card under the top the new top. It loaded
        // there, so the stack must not hold its ghost (and hide the card
        // flying off) while it waits again.
        let (gone, next) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let shown: HashSet<Uuid> = [gone, next].into_iter().collect();
        assert!(
            !ghost_held(Some(next), &shown, None),
            "the new top shows at once"
        );
        assert!(
            !ghost_held(Some(next), &shown, Some(gone)),
            "the old top still painting does not hold the new one"
        );
    }

    fn stack(names: &[&str]) -> CardStack<AddAction> {
        let mut stack = CardStack::default();
        stack.replace(names.iter().map(|n| card(n)).collect());
        stack
    }

    fn name(card: Option<&Card>) -> Option<&str> {
        card.map(|c| c.scryfall_data.name.as_str())
    }

    #[test]
    fn replacing_ahead_keeps_the_swiped_cards_for_undo() {
        let mut stack = stack(&["A", "B"]);
        assert!(stack.advance());
        stack.record(AddAction::Skip);
        let a = stack.cards()[0].clone();
        stack.replace_ahead(vec![card("C"), a]);
        assert_eq!(name(stack.current()), Some("C"));
        assert_eq!(stack.len(), 2, "B dropped, the swiped A not dealt twice");
        assert!(stack.has_served());
        let action = stack.pop_action().unwrap();
        assert!(stack.step_back(&action));
        assert_eq!(name(stack.current()), Some("A"));
    }

    #[test]
    fn clearing_ahead_leaves_nothing_served() {
        let mut stack = stack(&["A", "B"]);
        assert!(stack.advance());
        stack.clear_ahead();
        assert!(!stack.has_served());
        assert!(!stack.is_empty());
        stack.reset();
        stack.replace(vec![card("C")]);
        assert!(stack.has_served());
    }

    #[test]
    fn a_linear_stack_walks_one_past_the_end_and_steps_back() {
        let mut stack = stack(&["A", "B"]);
        assert!(stack.advance());
        stack.record(AddAction::Add);
        assert!(stack.advance());
        stack.record(AddAction::Skip);
        assert_eq!(stack.current(), None, "one past the end");
        assert!(!stack.advance(), "no further");

        let action = stack.pop_action().unwrap();
        assert!(stack.step_back(&action));
        assert_eq!(name(stack.current()), Some("B"));
        assert_eq!(stack.entering(), Some(Direction::Left));

        stack.unwind_undo(action);
        assert_eq!(stack.current(), None, "a failed undo goes forward again");
        assert_eq!(stack.history(), [AddAction::Add, AddAction::Skip]);
        assert_eq!(stack.entering(), None);
    }

    #[test]
    fn step_back_refuses_at_the_first_card() {
        let mut stack = stack(&["A"]);
        assert!(!stack.step_back(&AddAction::Add));
        assert_eq!(stack.index(), 0);
    }

    #[test]
    fn a_cycling_stack_wraps_both_ways() {
        let mut stack: CardStack<RemoveAction> = CardStack::default();
        stack.replace(vec![card("A"), card("B"), card("C")]);
        stack.advance_wrapping();
        stack.advance_wrapping();
        stack.advance_wrapping();
        assert_eq!(name(stack.current_wrapping()), Some("A"));
        assert!(stack.retreat_wrapping());
        assert_eq!(name(stack.current_wrapping()), Some("C"));
        assert!(!CardStack::<RemoveAction>::default().retreat_wrapping());
    }

    #[test]
    fn removing_and_reinserting_keeps_the_cursor() {
        let mut stack: CardStack<RemoveAction> = CardStack::default();
        stack.replace(vec![card("A"), card("B")]);
        let a = stack.current_wrapping().unwrap().clone();
        stack.remove_current_wrapping();
        assert_eq!(name(stack.current_wrapping()), Some("B"));
        stack.insert_current(a);
        assert_eq!(name(stack.current_wrapping()), Some("A"));
        stack.replace_current(card("Z"));
        assert_eq!(name(stack.current_wrapping()), Some("Z"));
    }

    #[test]
    fn dropping_a_card_by_id_keeps_the_cursor_on_its_card() {
        let mut stack: CardStack<RemoveAction> = CardStack::default();
        stack.replace(vec![card("A"), card("B"), card("C")]);
        stack.advance_wrapping();
        let a = stack.cards()[0].scryfall_data.id;
        stack.drop_card(a);
        assert_eq!(
            name(stack.current_wrapping()),
            Some("B"),
            "a card before it"
        );
        let b = stack.cards()[0].scryfall_data.id;
        stack.drop_card(b);
        assert_eq!(
            name(stack.current_wrapping()),
            Some("C"),
            "the card under it"
        );
        stack.drop_card(Uuid::nil());
        assert_eq!(stack.len(), 1, "a card it doesn't hold");
    }

    #[test]
    fn removing_the_last_card_wraps_to_the_first() {
        let mut stack: CardStack<RemoveAction> = CardStack::default();
        stack.replace(vec![card("A"), card("B")]);
        stack.advance_wrapping();
        stack.remove_current_wrapping();
        assert_eq!(stack.index(), 0);
        assert_eq!(
            name(stack.window().first()),
            Some("A"),
            "the window draws it"
        );
        stack.remove_current_wrapping();
        assert!(stack.is_empty());
        assert_eq!(stack.index(), 0);
        assert_eq!(stack.window().len(), 0, "nothing to draw");
    }

    #[test]
    fn the_window_is_ten_deep_from_the_cursor() {
        let names: Vec<String> = (0..15).map(|i| i.to_string()).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut stack = stack(&refs);
        assert_eq!(stack.window().len(), STACK_DEPTH);
        for _ in 0..12 {
            stack.advance();
        }
        assert_eq!(stack.window().len(), 3);
    }

    #[test]
    fn restore_clamps_the_cursor_and_rewind_keeps_cards() {
        let mut stack: CardStack<AddAction> = CardStack::default();
        stack.restore(vec![card("A")], 9, vec![AddAction::Skip]);
        assert_eq!(stack.index(), 1);
        stack.rewind();
        assert_eq!(
            (stack.index(), stack.len(), stack.history().len()),
            (0, 1, 0)
        );
        stack.reset();
        assert!(stack.is_empty());
    }

    #[test]
    fn the_card_under_the_top_wraps_only_on_a_cycling_stack() {
        let mut stack = stack(&["A", "B"]);
        assert_eq!(name(stack.next()), Some("B"));
        assert_eq!(name(stack.next_wrapping()), Some("B"));
        stack.advance();
        assert_eq!(stack.next(), None);
        assert_eq!(name(stack.next_wrapping()), Some("A"));
        let lone = self::stack(&["A"]);
        assert_eq!(
            lone.next_wrapping(),
            None,
            "a lone card is not under itself"
        );
    }

    #[test]
    fn each_action_names_its_exit_side() {
        assert_eq!(AddAction::Maybe.exited(), Direction::Up);
        assert_eq!(MaybeboardAction::Skip.exited(), Direction::Left);
        assert_eq!(RemoveAction::Keep.exited(), Direction::Left);
    }

    #[test]
    fn retreat_after_removing_the_last_card_lands_in_range() {
        let mut stack = stack(&["a", "b", "c"]);
        stack.restore(stack.cards().to_vec(), 2, Vec::new());
        stack.remove_current_wrapping();
        assert_eq!(stack.index(), 0, "the removal wraps to the first card");
        assert!(stack.retreat_wrapping());
        assert_eq!(name(stack.current()), Some("b"));
        let mut past: CardStack<AddAction> = CardStack::default();
        past.restore(vec![card("a"), card("b")], 5, Vec::new());
        assert!(past.retreat_wrapping());
        assert_eq!(
            name(past.current()),
            Some("b"),
            "a cursor past the end lands on the last"
        );
        let mut empty: CardStack<AddAction> = CardStack::default();
        assert!(!empty.retreat_wrapping());
    }
}
