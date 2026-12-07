//! A pile of cards to browse one at a time, opened on a card picked from a grid of the same cards: a set's swipe mode and the card search results' both run on it.
//!
//! The pile is the grid's cards in the grid's order. Picking a card puts the cursor on it with every card before it a step back ([`BrowsePile::place`]); a left swipe moves to the next card and a down swipe steps back one. A card named by the address, on a reload or a link, waits ([`BrowsePile::wait_for`]) until a page holds it. Back to the grid finds its cursor on the last card the pile showed ([`BrowsePile::seen`]). The pile holds no paging: its screen pages, and asks the pile whether few cards are left ahead.

use uuid::Uuid;
use zwipe_core::domain::card::Card;

use super::{CardStack, Direction, StackAction};
use crate::deck;
use crate::timing::LOAD_MORE_AT;

/// The line past the pile's last card.
pub const END: &str = "No cards left. Swipe down to go back.";

/// The toast for stepping back from the first card.
pub const AT_FIRST: &str = "Already at the first card";

/// The swipe dock's left button: the next card.
pub const NEXT: &str = "Next";

/// The swipe dock's down button, and the end panel's chip: the card before.
pub const BACK_ONE: &str = "Back one";

/// What a browse pile shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pile {
    /// A page is out with no card to show: the card ghost.
    Loading,
    /// A card is up: [`BrowsePile::current`].
    Showing,
    /// Past the last card with nothing more coming: [`END`].
    End,
    /// No card at all: the screen's own line.
    Empty,
    /// Past the last card shown while the next page failed: the screen's line with Retry.
    Failed,
}

/// A step forward through the pile. Its card leaves to the left, so a step back brings it in from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Next;

impl StackAction for Next {
    fn exited(&self) -> Direction {
        Direction::Left
    }
}

/// What a step back did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackOne {
    /// The card before came back, entering from this side.
    Entered(Direction),
    /// The cursor is on the first card: [`AT_FIRST`].
    AtFirst,
    /// Nothing to step back to.
    Nothing,
}

/// The cards, the cursor through them, and the address's card while it waits.
#[derive(Debug, Clone, Default)]
pub struct BrowsePile {
    pile: CardStack<Next>,
    /// The pile opened on a card since its cards loaded.
    swiped: bool,
    /// The address's card, until a page holds it.
    resume: Option<Uuid>,
}

impl BrowsePile {
    /// An empty pile.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A pile of `cards` with the cursor at the first, opened on none.
    #[must_use]
    pub fn from_cards(cards: Vec<Card>) -> Self {
        let mut pile = Self::new();
        pile.append(cards);
        pile
    }

    /// Drops the cards and the cursor for a new search, keeping the address's card waiting for its pages.
    pub fn reset(&mut self) {
        *self = Self {
            resume: self.resume,
            ..Self::default()
        };
    }

    /// Adds a page's cards at the end.
    pub fn append(&mut self, cards: Vec<Card>) {
        self.pile.append(cards);
    }

    /// Every card, in the grid's order.
    #[must_use]
    pub fn cards(&self) -> &[Card] {
        self.pile.cards()
    }

    /// How many cards the pile holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pile.len()
    }

    /// Whether the pile holds no card.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pile.is_empty()
    }

    /// Puts the cursor on card `id`, every card before it a step back, and opens the pile; `false`, changing nothing, for a card the pile doesn't hold.
    pub fn place(&mut self, id: Uuid) -> bool {
        let (cards, _, _) = self.pile.park_state();
        let Some(at) = cards.iter().position(|card| card.scryfall_data.id == id) else {
            return false;
        };
        self.pile.restore(cards, at, vec![Next; at]);
        self.swiped = true;
        true
    }

    /// Waits for the address's card `id`: placed now if the pile holds it (`true`), else kept for [`BrowsePile::place_waiting`] once a page lands. A card already on screen changes nothing.
    pub fn wait_for(&mut self, id: Uuid) -> bool {
        if self
            .current()
            .is_some_and(|card| card.scryfall_data.id == id)
        {
            return true;
        }
        self.resume = Some(id);
        self.place_waiting()
    }

    /// Places the address's card if the pile holds it now, ending the wait; `true` once it is placed or nothing waits.
    pub fn place_waiting(&mut self) -> bool {
        let Some(id) = self.resume else {
            return true;
        };
        if self.place(id) {
            self.resume = None;
            return true;
        }
        false
    }

    /// Stops waiting for the address's card, as when the screen's cards end without it.
    pub fn give_up(&mut self) {
        self.resume = None;
    }

    /// Whether the address's card is still on its way, so the address keeps naming it.
    #[must_use]
    pub fn resuming(&self) -> bool {
        self.resume.is_some()
    }

    /// Moves past the card on screen; `true` when few cards are left ahead, so the screen asks for its next page.
    pub fn advance(&mut self) -> bool {
        if self.current().is_none() {
            return false;
        }
        let total = self.pile.len();
        self.pile.record(Next);
        self.pile.advance();
        let seen = self.pile.index().saturating_add(1);
        seen >= total.saturating_sub(LOAD_MORE_AT)
    }

    /// Steps back one card.
    pub fn back_one(&mut self) -> BackOne {
        let Some(action) = self.pile.pop_action() else {
            return BackOne::AtFirst;
        };
        if !self.pile.step_back(&action) {
            self.pile.record(action);
            return BackOne::Nothing;
        }
        self.pile.cancel_entering();
        BackOne::Entered(action.exited())
    }

    /// What the pile shows, given whether its screen is loading cards and whether its next page failed.
    #[must_use]
    pub fn pile(&self, loading: bool, page_failed: bool) -> Pile {
        if self.current().is_some() {
            Pile::Showing
        } else if loading {
            Pile::Loading
        } else if self.pile.is_empty() {
            Pile::Empty
        } else if page_failed {
            Pile::Failed
        } else {
            Pile::End
        }
    }

    /// The card on screen.
    #[must_use]
    pub fn current(&self) -> Option<&Card> {
        self.pile.current()
    }

    /// The last card the pile showed, for the grid's cursor: the card on screen, else past the end the last card; `None` until a pick opens the pile.
    #[must_use]
    pub fn seen(&self) -> Option<&Card> {
        if !self.swiped {
            return None;
        }
        self.current().or_else(|| self.pile.cards().last())
    }

    /// The cards a swipe stack draws: up to [`super::STACK_DEPTH`] from the one on screen.
    #[must_use]
    pub fn window(&self) -> &[Card] {
        self.pile.window()
    }

    /// Whether Back one has a card to step back to: the pile holds any. A pile with none has nothing to go back to, while the first card answers that it is the first.
    #[must_use]
    pub fn can_back_one(&self) -> bool {
        !self.pile.is_empty()
    }

    /// Whether Create deck shows for the card on screen: it can lead a Commander deck.
    #[must_use]
    pub fn offers_create(&self) -> bool {
        self.current().is_some_and(deck::can_lead)
    }
}
