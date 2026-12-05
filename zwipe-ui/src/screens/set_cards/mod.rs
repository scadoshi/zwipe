//! A set's page, `/sets/<code>`: the set's cards in collector number order, in the card results grid, with the card filter and its sort on top, and a swipe mode that browses the same cards one at a time.
//!
//! The page opens on a set code. The client looks the code up in its set catalog and hands the set in with [`Action::Set`], since the card search's set filter matches the set's name. The cards come from `search_cards` filtered to that set, [`PAGE_SIZE`] at a time: scrolling to the end of the grid, or nearing the end of the swipe pile, asks for the next page until a short page ends it. The filter sheet's sort replaces collector number order while one is picked.
//!
//! Swipe mode is the same pile: a left swipe moves to the next card and a down swipe steps back one, as in Oracle tag examples. Send to sends the card on screen to a deck, and Create deck starts a deck with it as commander when it can lead one. Both ask a signed-out visitor to log in first. Whether swipe mode is up belongs to the route; the model keeps the cards and the cursor, so the grid and the pile never lose their place switching between them.

#[cfg(test)]
mod tests;

use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::card::search_card::commander_eligibility::is_valid_commander;
use zwipe_core::domain::card::set_catalog::CatalogSet;
use zwipe_core::domain::card::{Card, slug};
use zwipe_core::domain::deck::Format;

use crate::deck;
use crate::generation::{Generation, Ticket};
use crate::stack::{self, CardStack, Direction, StackAction};
use crate::stores::catalog::Catalog;
use crate::timing::{LOAD_MORE_AT, PAGE_SIZE};
use crate::toast::{Toast, ToastKind};

/// The button that opens swipe mode, and swipe mode's title.
pub const SWIPE: &str = "Swipe";

/// The button that starts a deck with the card on screen as commander.
pub const CREATE_DECK: &str = "Create deck";

/// The line when the catalog has no set with the page's code.
pub const UNKNOWN: &str = "No set with this code";

/// The line when the set's cards could not load, beside Retry.
pub const LOAD_FAILED: &str = "Couldn't load this set";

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

/// The toast for Create deck on a card that can't lead a deck.
pub const CANT_LEAD: &str = "This card can't be a commander";

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Destination {
    /// One printing's card page.
    Printing {
        /// The card's name slug, or the fallback for a name with none.
        slug: String,
        /// The printing.
        id: Uuid,
    },
    /// The Create deck form, after [`Effect::SeedCommander`].
    CreateDeck,
    /// Log in, for Send to or Create deck signed out.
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
    /// A card tapped in the grid, by its printing id.
    Pick(Uuid),
    /// Swipe mode opens on the card with this printing id, or on the first card.
    StartSwipe(Option<Uuid>),
    /// Moves past the card on screen, as its exit commits.
    Next,
    /// Steps back one card.
    BackOne,
    /// Send to on the card on screen.
    SendTo {
        /// Whether a session is held.
        signed_in: bool,
    },
    /// Create deck on the card on screen.
    CreateDeck {
        /// Whether a session is held.
        signed_in: bool,
        /// Whether the account's email is verified.
        verified: bool,
        /// How many decks the client knows the user holds; 0 when it doesn't know.
        deck_count: usize,
    },
}

/// What an action asks the client to do, in order.
#[derive(Debug, Clone)]
pub enum Effect {
    /// Fetches the set catalog unless it is fresh or a fetch is out; the client answers with [`Action::Set`] once it holds the catalog, or [`Action::CatalogFailed`].
    EnsureCatalog,
    /// Searches cards; answers with [`Action::Loaded`] or [`Action::Failed`] carrying the ticket.
    SearchCards {
        /// The ticket to hand back.
        ticket: Ticket,
        /// One page of the set's cards.
        query: Box<CardQuery>,
    },
    /// Plays the top card's entrance from this side: a step back brought it back.
    Enter(Direction),
    /// Opens Send to for this card.
    OpenSendTo(Box<Card>),
    /// Hands this card to Create deck, which opens with it in the commander slot.
    SeedCommander(Box<Card>),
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
    /// Where the newest next page's cards start in the grid, which deal in; `None` on a first page.
    dealt_from: Option<usize>,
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
                if self.paging == Some(ticket) {
                    self.land(cards);
                }
                Vec::new()
            }
            Action::Failed { ticket } => {
                if self.paging == Some(ticket) {
                    self.paging = None;
                    if self.pile.is_empty() {
                        self.status = Status::Failed;
                    }
                }
                Vec::new()
            }
            Action::Retry => match (self.status, &self.set) {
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
                if self.set.is_some() {
                    self.search()
                } else {
                    Vec::new()
                }
            }
            Action::Pick(id) => self
                .pile
                .cards()
                .iter()
                .find(|card| card.scryfall_data.id == id)
                .map(|card| Effect::Navigate(printing(card)))
                .into_iter()
                .collect(),
            Action::StartSwipe(at) => {
                self.start_swipe(at);
                Vec::new()
            }
            Action::Next => self.next(),
            Action::BackOne => self.back_one(),
            Action::SendTo { signed_in } => match self.current() {
                None => Vec::new(),
                Some(_) if !signed_in => vec![Effect::Navigate(Destination::Login)],
                Some(card) => vec![Effect::OpenSendTo(Box::new(card.clone()))],
            },
            Action::CreateDeck {
                signed_in,
                verified,
                deck_count,
            } => self.create_deck(signed_in, verified, deck_count),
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

    /// Puts the pile's cursor on the card with the printing id `at`, or on the first card.
    fn start_swipe(&mut self, at: Option<Uuid>) {
        let index = at
            .and_then(|id| {
                self.pile
                    .cards()
                    .iter()
                    .position(|card| card.scryfall_data.id == id)
            })
            .unwrap_or(0);
        let (cards, _, _) = self.pile.park_state();
        self.pile.restore(cards, index, Vec::new());
    }

    /// Create deck on the card on screen: a toast for a card that can't lead, Login signed out, else the create gate.
    fn create_deck(&self, signed_in: bool, verified: bool, deck_count: usize) -> Vec<Effect> {
        let Some(card) = self.current() else {
            return Vec::new();
        };
        if !can_lead(card) {
            return vec![Effect::Toast(Toast::quick(ToastKind::Info, CANT_LEAD))];
        }
        if !signed_in {
            return vec![Effect::Navigate(Destination::Login)];
        }
        match deck::create_gate(verified, deck_count) {
            Ok(()) => vec![
                Effect::SeedCommander(Box::new(card.clone())),
                Effect::Navigate(Destination::CreateDeck),
            ],
            Err(warning) => vec![Effect::Toast(warning)],
        }
    }

    /// Starts the search over from the first page under the current filter.
    fn search(&mut self) -> Vec<Effect> {
        self.pile = CardStack::default();
        self.offset = 0;
        self.exhausted = false;
        self.dealt_from = None;
        self.paging = None;
        self.status = Status::Loading;
        let ticket = self.tickets.next_ticket();
        self.ask(ticket).into_iter().collect()
    }

    /// The next page, unless one is out, the set has no more, or no first page has landed.
    fn page(&mut self) -> Option<Effect> {
        if self.status != Status::Loaded {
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
        self.status == Status::Loaded && !self.exhausted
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
        } else {
            Pile::End
        }
    }

    /// The card on screen in swipe mode.
    #[must_use]
    pub fn current(&self) -> Option<&Card> {
        self.pile.current()
    }

    /// The cards a swipe stack draws: up to [`stack::STACK_DEPTH`] from the one on screen.
    #[must_use]
    pub fn window(&self) -> &[Card] {
        self.pile.window()
    }

    /// Whether Create deck shows for the card on screen: it can lead a Commander deck.
    #[must_use]
    pub fn offers_create(&self) -> bool {
        self.current().is_some_and(can_lead)
    }
}

/// Whether `card` can lead a Commander deck.
fn can_lead(card: &Card) -> bool {
    is_valid_commander(card, &Format::Commander)
}

/// The card page for `card`'s printing.
fn printing(card: &Card) -> Destination {
    let sd = &card.scryfall_data;
    Destination::Printing {
        slug: slug::card_slug(&sd.name).map_or_else(
            || slug::PRINTING_SLUG_FALLBACK.to_owned(),
            |s| s.as_str().to_owned(),
        ),
        id: sd.id,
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
