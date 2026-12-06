//! A set's page, `/sets/<code>`: the set's cards in collector number order, in the card results grid, with the card filter and its sort on top, and a swipe mode that browses the same cards one at a time.
//!
//! The page opens on a set code. The client looks the code up in its set catalog and hands the set in with [`Action::Set`], since the card search's set filter matches the set's name. The page is open to everyone: the cards come from the public set search, held to that set, [`PAGE_SIZE`] at a time: scrolling to the end of the grid, or nearing the end of the swipe pile, asks for the next page until a short page ends it. The filter sheet's sort replaces collector number order while one is picked.
//!
//! Swipe mode is the same pile, opened by a card picked in the grid and on that card, every card before it a step back ([`Action::Pick`]): a left swipe moves to the next card and a down swipe steps back one, as in Oracle tag examples. Back to the grid finds the cursor on the last card swipe mode showed ([`State::seen`]). Send to sends the card on screen to a deck, asking a signed-out visitor to log in first; Create deck is the clients' own, offered for a card that can lead ([`State::offers_create`]). Whether swipe mode is up belongs to the route; the model keeps the cards and the cursor, so the grid and the pile never lose their place switching between them.

#[cfg(test)]
mod tests;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::card::set_catalog::CatalogSet;

use crate::deck;
use crate::generation::{Generation, Ticket};
use crate::stack::{self, CardStack, Direction, StackAction};
use crate::stores::catalog::Catalog;
use crate::timing::{LOAD_MORE_AT, PAGE_SIZE};
use crate::toast::{Toast, ToastKind};

/// The line when the catalog has no set with the page's code.
pub const UNKNOWN: &str = "No set with this code";

/// The line when the set's cards could not load, beside Retry.
pub const LOAD_FAILED: &str = "Couldn't load this set";

/// The line when a next page failed, beside Retry, under the cards already shown.
pub const MORE_FAILED: &str = "Couldn't load the rest of this set";

/// The line when the set has no cards yet.
pub const EMPTY: &str = "No cards in this set yet";

/// The line when the filter leaves no card.
pub const NO_MATCH: &str = stack::NO_CARDS_MATCH;

/// The line past the swipe pile's last card.
pub const END: &str = "No cards left. Swipe down to go back.";

/// The toast for stepping back from the first card.
pub const AT_FIRST: &str = "Already at the first card";

/// The swipe dock's left button: the next card.
pub const NEXT: &str = "Next";

/// The swipe dock's down button, and the end panel's chip: the card before.
pub const BACK_ONE: &str = "Back one";

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Destination {
    /// The set's swipe mode, on the card picked.
    Swipe,
    /// Log in, for Send to signed out.
    Login,
}

/// What the page shows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// Waiting on the catalog or the first page: the grid ghosts.
    #[default]
    Loading,
    /// The catalog has no set with the code: [`UNKNOWN`].
    Unknown,
    /// The catalog or the first page failed: [`LOAD_FAILED`] with Retry.
    Failed,
    /// No card: [`EMPTY`], or [`NO_MATCH`] under a filter.
    Empty,
    /// The cards, in [`State::cards`].
    Loaded,
}

/// What swipe mode shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pile {
    /// A page is out with no card to show: the card ghost.
    Loading,
    /// A card is up: [`State::current`].
    Showing,
    /// Past the last card with nothing more coming: [`END`].
    End,
    /// No card at all: [`State::message`].
    Empty,
    /// Past the last card shown while the next page failed: [`MORE_FAILED`] with Retry.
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

/// Every load, tap and reply the page takes.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The route's set code, on mount and whenever the route changes it. The same code again keeps what the page holds.
    Open(String),
    /// The client found the code in its catalog (`Some`), or the loaded catalog has no such set (`None`).
    Set(Option<Box<CatalogSet>>),
    /// The client's catalog failed with nothing cached.
    CatalogFailed,
    /// A page answered.
    Loaded {
        /// The [`Effect::SearchCards`] ticket.
        ticket: Ticket,
        /// The page's cards.
        cards: Vec<Card>,
    },
    /// A page failed. The client has already reported it.
    Failed {
        /// The [`Effect::SearchCards`] ticket.
        ticket: Ticket,
    },
    /// Retry after a failure.
    Retry,
    /// The grid scrolled to its end: the next page, while the set may have more.
    LoadMore,
    /// The card filter sheet applied this filter; its set filter, limit and offset are the page's own.
    Filter(Box<CardQueryBuilder>),
    /// A card tapped in the grid, or Enter on the cursor's, by its printing id: swipe mode opens on it, with every card before it a step back.
    Pick(Uuid),
    /// Swipe mode's card from the address, by its printing id, on a reload or a link: the cursor goes to it with every card before it a step back, paging on until it loads; nothing to navigate.
    Resume(Uuid),
    /// Moves past the card on screen, as its exit commits.
    Next,
    /// Steps back one card.
    BackOne,
    /// Send to on the card on screen.
    SendTo {
        /// Whether a session is held.
        signed_in: bool,
    },
}

/// What an action asks the client to do, in order.
#[derive(Debug, Clone)]
pub enum Effect {
    /// Fetches the set catalog unless it is fresh or a fetch is out; the client answers with [`Action::Set`] once it holds the catalog, or [`Action::CatalogFailed`].
    EnsureCatalog,
    /// Searches the set's cards through the public set search, signed in or out; answers with [`Action::Loaded`] or [`Action::Failed`] carrying the ticket.
    SearchCards {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The set's code, which the search is held to.
        code: String,
        /// One page of the set's cards.
        query: Box<CardQuery>,
    },
    /// Plays the top card's entrance from this side: a step back brought it back.
    Enter(Direction),
    /// Opens Send to for this card.
    OpenSendTo(Box<Card>),
    /// Goes to this screen.
    Navigate(Destination),
    /// Raises this toast.
    Toast(Toast),
}

/// The page for one set.
#[derive(Debug, Clone, Default)]
pub struct State {
    code: String,
    set: Option<CatalogSet>,
    status: Status,
    filter: CardQueryBuilder,
    pile: CardStack<Next>,
    tickets: Generation,
    /// Where the next page starts.
    offset: u32,
    /// The ticket of the page out, if one is.
    paging: Option<Ticket>,
    /// A short page came back or the offset ran out.
    exhausted: bool,
    /// A next page failed; Retry asks for it again.
    page_failed: bool,
    /// Where the newest next page's cards start in the grid, which deal in; `None` on a first page.
    dealt_from: Option<usize>,
    /// Swipe mode opened on these cards since they loaded.
    swiped: bool,
    /// The address's card, until the pages hold it.
    resume: Option<Uuid>,
}

impl State {
    /// A page that hasn't opened.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order. A reply whose ticket a newer search replaced changes nothing.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Open(code) => {
                if code.eq_ignore_ascii_case(&self.code) && self.status != Status::Failed {
                    return Vec::new();
                }
                *self = Self {
                    code,
                    tickets: self.tickets,
                    ..Self::default()
                };
                vec![Effect::EnsureCatalog]
            }
            Action::Set(found) => self.found(found),
            Action::CatalogFailed => {
                if self.set.is_none() && self.status == Status::Loading {
                    self.status = Status::Failed;
                }
                Vec::new()
            }
            Action::Loaded { ticket, cards } => {
                if self.paging != Some(ticket) {
                    return Vec::new();
                }
                self.land(cards);
                match self.resume {
                    Some(id) => self.resume_at(id),
                    None => Vec::new(),
                }
            }
            Action::Failed { ticket } => {
                if self.paging == Some(ticket) {
                    self.paging = None;
                    if self.pile.is_empty() {
                        self.status = Status::Failed;
                    } else {
                        self.page_failed = true;
                    }
                }
                Vec::new()
            }
            Action::Retry => match (self.status, &self.set) {
                (Status::Loaded, Some(_)) if self.page_failed => {
                    self.page_failed = false;
                    self.page().into_iter().collect()
                }
                (Status::Failed, Some(_)) => self.search(),
                (Status::Failed, None) => {
                    self.status = Status::Loading;
                    vec![Effect::EnsureCatalog]
                }
                _ => Vec::new(),
            },
            Action::LoadMore => self.page().into_iter().collect(),
            Action::Filter(filter) => {
                self.filter = *filter;
                self.resume = None;
                if self.set.is_some() {
                    self.search()
                } else {
                    Vec::new()
                }
            }
            Action::Pick(id) => {
                if self.place(id) {
                    vec![Effect::Navigate(Destination::Swipe)]
                } else {
                    Vec::new()
                }
            }
            Action::Resume(id) => {
                if self
                    .current()
                    .is_some_and(|card| card.scryfall_data.id == id)
                {
                    return Vec::new();
                }
                self.resume = Some(id);
                if self.status == Status::Loaded {
                    self.resume_at(id)
                } else {
                    Vec::new()
                }
            }
            Action::Next => self.next(),
            Action::BackOne => self.back_one(),
            Action::SendTo { signed_in } => match self.current() {
                None => Vec::new(),
                Some(_) if !signed_in => vec![Effect::Navigate(Destination::Login)],
                Some(card) => vec![Effect::OpenSendTo(Box::new(card.clone()))],
            },
        }
    }

    /// Takes the set the catalog found for the code, and searches it; `None` says the code is unknown.
    fn found(&mut self, found: Option<Box<CatalogSet>>) -> Vec<Effect> {
        if self.set.is_some() || self.status != Status::Loading {
            return Vec::new();
        }
        let Some(set) = found else {
            self.status = Status::Unknown;
            return Vec::new();
        };
        self.set = Some(*set);
        self.search()
    }

    /// Puts the pile's cursor on card `id`, every card before it a step back, in swipe mode; `false`, changing nothing, for a card the pile doesn't hold.
    fn place(&mut self, id: Uuid) -> bool {
        let (cards, _, _) = self.pile.park_state();
        let Some(at) = cards.iter().position(|card| card.scryfall_data.id == id) else {
            return false;
        };
        self.pile.restore(cards, at, vec![Next; at]);
        self.swiped = true;
        true
    }

    /// Places the address's card if a page holds it, else asks for the next page; the set's end without it gives up and stays put.
    fn resume_at(&mut self, id: Uuid) -> Vec<Effect> {
        if self.place(id) {
            self.resume = None;
            return Vec::new();
        }
        let more = self.page();
        if more.is_none() && self.paging.is_none() {
            self.resume = None;
        }
        more.into_iter().collect()
    }

    /// Starts the search over from the first page under the current filter.
    fn search(&mut self) -> Vec<Effect> {
        self.pile = CardStack::default();
        self.swiped = false;
        self.offset = 0;
        self.exhausted = false;
        self.page_failed = false;
        self.dealt_from = None;
        self.paging = None;
        self.status = Status::Loading;
        let ticket = self.tickets.next_ticket();
        self.ask(ticket).into_iter().collect()
    }

    /// The next page, unless one is out, the set has no more, the last one failed, or no first page has landed.
    fn page(&mut self) -> Option<Effect> {
        if self.status != Status::Loaded || self.page_failed {
            return None;
        }
        let ticket = self.tickets.current();
        self.ask(ticket)
    }

    /// Asks for the page at the offset under `ticket`.
    fn ask(&mut self, ticket: Ticket) -> Option<Effect> {
        if self.paging.is_some() || self.exhausted {
            return None;
        }
        let set = self.set.as_ref()?;
        let query = query_for(&self.filter, set, self.offset)?;
        self.paging = Some(ticket);
        Some(Effect::SearchCards {
            ticket,
            code: set.code.clone(),
            query: Box::new(query),
        })
    }

    /// Adds a page's cards and settles the page.
    fn land(&mut self, cards: Vec<Card>) {
        self.paging = None;
        let got = cards.len();
        let first = self.pile.is_empty();
        if u32::try_from(got).map_or(true, |n| n < PAGE_SIZE) {
            self.exhausted = true;
        }
        match u32::try_from(got)
            .ok()
            .and_then(|n| self.offset.checked_add(n))
        {
            Some(next) => self.offset = next,
            None => self.exhausted = true,
        }
        self.dealt_from = (!first).then(|| self.pile.len());
        self.pile.append(cards);
        self.status = if self.pile.is_empty() {
            Status::Empty
        } else {
            Status::Loaded
        };
    }

    /// Moves past the card on screen and asks for more when few are left ahead.
    fn next(&mut self) -> Vec<Effect> {
        if self.current().is_none() {
            return Vec::new();
        }
        let total = self.pile.len();
        self.pile.record(Next);
        self.pile.advance();
        let seen = self.pile.index().saturating_add(1);
        if seen >= total.saturating_sub(LOAD_MORE_AT) {
            self.page().into_iter().collect()
        } else {
            Vec::new()
        }
    }

    /// Steps back one card, or says the pile is at the first.
    fn back_one(&mut self) -> Vec<Effect> {
        let Some(action) = self.pile.pop_action() else {
            return vec![Effect::Toast(Toast::quick(ToastKind::Info, AT_FIRST))];
        };
        if !self.pile.step_back(&action) {
            self.pile.record(action);
            return Vec::new();
        }
        self.pile.cancel_entering();
        vec![Effect::Enter(action.exited())]
    }

    /// What the client's catalog says about the page's code while the page waits on it: [`Action::Set`] once the catalog has loaded, [`Action::CatalogFailed`] when it failed with nothing cached, else `None`. The client sends it whenever its catalog settles.
    #[must_use]
    pub fn lookup(&self, catalog: &Catalog) -> Option<Action> {
        if self.set.is_some() || self.status != Status::Loading {
            return None;
        }
        if catalog.set_catalog.ready().is_some() {
            let found = catalog.catalog_set(&self.code).cloned().map(Box::new);
            Some(Action::Set(found))
        } else if catalog.set_catalog.is_failed() {
            Some(Action::CatalogFailed)
        } else {
            None
        }
    }

    /// The set code the page opened on.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The set, once the catalog named it.
    #[must_use]
    pub fn set(&self) -> Option<&CatalogSet> {
        self.set.as_ref()
    }

    /// The page's title: the set's name, else its code uppercase.
    #[must_use]
    pub fn title(&self) -> String {
        self.set
            .as_ref()
            .map_or_else(|| self.code.to_uppercase(), |set| set.name.clone())
    }

    /// What the page shows.
    #[must_use]
    pub fn status(&self) -> Status {
        self.status
    }

    /// The line in place of the cards, if any.
    #[must_use]
    pub fn message(&self) -> Option<&'static str> {
        match self.status {
            Status::Unknown => Some(UNKNOWN),
            Status::Failed => Some(LOAD_FAILED),
            Status::Empty if !self.filter.is_empty() => Some(NO_MATCH),
            Status::Empty => Some(EMPTY),
            Status::Loading | Status::Loaded => None,
        }
    }

    /// Every card loaded so far, in the page's order.
    #[must_use]
    pub fn cards(&self) -> &[Card] {
        self.pile.cards()
    }

    /// The filter the sheet last applied.
    #[must_use]
    pub fn filter(&self) -> &CardQueryBuilder {
        &self.filter
    }

    /// Whether the set may have more cards than the grid holds and no page is out.
    #[must_use]
    pub fn has_more(&self) -> bool {
        self.status == Status::Loaded && !self.exhausted && !self.page_failed
    }

    /// Whether the next page failed, so the grid ends on [`MORE_FAILED`] with Retry.
    #[must_use]
    pub fn page_failed(&self) -> bool {
        self.page_failed
    }

    /// Whether a next page is out.
    #[must_use]
    pub fn loading_more(&self) -> bool {
        self.status == Status::Loaded && self.paging.is_some()
    }

    /// Where the newest next page starts in the grid, while it deals in.
    #[must_use]
    pub fn dealt_from(&self) -> Option<usize> {
        self.dealt_from
    }

    /// What swipe mode shows.
    #[must_use]
    pub fn pile(&self) -> Pile {
        if self.current().is_some() {
            Pile::Showing
        } else if self.status == Status::Loading || self.paging.is_some() {
            Pile::Loading
        } else if self.pile.is_empty() {
            Pile::Empty
        } else if self.page_failed {
            Pile::Failed
        } else {
            Pile::End
        }
    }

    /// The card on screen in swipe mode.
    #[must_use]
    pub fn current(&self) -> Option<&Card> {
        self.pile.current()
    }

    /// Whether the address's card is still on its way, so the address keeps naming it.
    #[must_use]
    pub fn resuming(&self) -> bool {
        self.resume.is_some()
    }

    /// The last card swipe mode showed, for the grid's cursor: the card on screen, else past the end the last card; `None` until a pick opens swipe mode.
    #[must_use]
    pub fn seen(&self) -> Option<&Card> {
        if !self.swiped {
            return None;
        }
        self.current().or_else(|| self.pile.cards().last())
    }

    /// The cards a swipe stack draws: up to [`stack::STACK_DEPTH`] from the one on screen.
    #[must_use]
    pub fn window(&self) -> &[Card] {
        self.pile.window()
    }

    /// Whether Back one has a card to step back to: the pile holds any. A set with none has nothing to go back to, while the first card answers that it is the first.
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

/// The search for one page of `set` from `offset` under `filter`: collector number order unless the filter picks a sort, [`PAGE_SIZE`] at a time. A digital set's search lets digital printings in, which every other search leaves out. `None` when the filter contradicts itself.
#[must_use]
pub fn query_for(filter: &CardQueryBuilder, set: &CatalogSet, offset: u32) -> Option<CardQuery> {
    let mut builder = filter.clone();
    if set.digital {
        builder.unset_digital();
    }
    builder
        .set_set_equals_any([set.name.as_str()])
        .set_limit(PAGE_SIZE)
        .set_offset(offset);
    if builder.sort().is_none() {
        builder.set_sort(CardSortKey::CollectorNumber);
    }
    builder.build().ok()
}
