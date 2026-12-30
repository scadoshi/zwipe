//! A set's page, `/sets/<code>`: the set's cards in collector number order, in the card results grid, with the card filter and its sort on top, and a swipe mode that browses the same cards one at a time.
//!
//! The page opens on a set code. The client looks the code up in its set catalog and hands the set in with [`Action::Set`], since the card search's set filter matches the set's name. The page is open to everyone: the cards come from the public set search, held to that set, [`PAGE_SIZE`] at a time: scrolling to the end of the grid, or nearing the end of the swipe pile, asks for the next page until a short page ends it. The filter sheet's sort replaces collector number order while one is picked.
//!
//! Swipe mode is the same pile, opened by a card picked in the grid and on that card, every card before it a step back ([`Action::Pick`]): a left swipe moves to the next card and a down swipe steps back one, as in Oracle tag examples. Back to the grid finds the cursor on the last card swipe mode showed ([`State::seen`]). Send to sends the card on screen to a deck, asking a signed-out visitor to log in first. Whether swipe mode is up belongs to the route; the model keeps the cards and the cursor, so the grid and the pile never lose their place switching between them.

#[cfg(test)]
mod tests;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::card::set_catalog::CatalogSet;

use crate::generation::{Generation, Ticket};
use crate::screens::set_list;
pub use crate::stack::browse::{AT_FIRST, BACK_ONE, END, NEXT, Pile};
use crate::stack::browse::{BackOne, BrowsePile};
use crate::stack::{self, Direction};
use crate::stores::catalog::Catalog;
use crate::timing::PAGE_SIZE;
use crate::toast::Toast;

/// The line when the catalog has no set with the page's code.
pub const UNKNOWN: &str = "No set with this code";

/// The page's title when the catalog has no set with its code.
pub const UNKNOWN_TITLE: &str = "Set not found";

/// The line when the set's cards could not load, beside Retry.
pub const LOAD_FAILED: &str = "Couldn't load this set";

/// The line when a next page failed, beside Retry, under the cards already shown.
pub const MORE_FAILED: &str = "Couldn't load the rest of this set";

/// The line when the set has no cards yet.
pub const EMPTY: &str = "No cards in this set yet";

/// The line when the filter leaves no card.
pub const NO_MATCH: &str = stack::NO_CARDS_MATCH;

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

/// Every load, tap and reply the page takes.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The route's set code, on mount and whenever the route changes it. The same code again keeps what the page holds.
    Open(String),
    /// The page is back on the set it kept. The request it was waiting for ended when it was left, so that page of cards is asked for again.
    Returned,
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
    pile: BrowsePile,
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
            Action::Returned => {
                if self.paging.take().is_none() {
                    return Vec::new();
                }
                let ticket = self.tickets.next_ticket();
                self.ask(ticket).into_iter().collect()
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
                self.resume_waiting()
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
                self.pile.give_up();
                if self.set.is_some() {
                    self.search()
                } else {
                    Vec::new()
                }
            }
            Action::Pick(id) => {
                if self.pile.place(id) {
                    vec![Effect::Navigate(Destination::Swipe)]
                } else {
                    Vec::new()
                }
            }
            Action::Resume(id) => {
                if self.pile.wait_for(id) || self.status != Status::Loaded {
                    return Vec::new();
                }
                self.resume_waiting()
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

    /// Places the address's card if a page holds it, else asks for the next page; the set's end without it gives up and stays put.
    fn resume_waiting(&mut self) -> Vec<Effect> {
        if self.pile.place_waiting() {
            return Vec::new();
        }
        let more = self.page();
        if more.is_none() && self.paging.is_none() {
            self.pile.give_up();
        }
        more.into_iter().collect()
    }

    /// Starts the search over from the first page under the current filter.
    fn search(&mut self) -> Vec<Effect> {
        self.pile.reset();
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
        if self.pile.advance() {
            self.page().into_iter().collect()
        } else {
            Vec::new()
        }
    }

    /// Steps back one card.
    fn back_one(&mut self) -> Vec<Effect> {
        match self.pile.back_one() {
            BackOne::Entered(side) => vec![Effect::Enter(side)],
            // Back one is disabled on the first card; a key there does nothing.
            BackOne::AtFirst | BackOne::Nothing => Vec::new(),
        }
    }

    /// What the client's catalog says about the page's code while the page waits on it: [`Action::Set`] once the catalog has loaded, [`Action::CatalogFailed`] when it failed with nothing cached and no fetch is out, else `None`. The client sends it whenever its catalog settles.
    #[must_use]
    pub fn lookup(&self, catalog: &Catalog) -> Option<Action> {
        if self.set.is_some() || self.status != Status::Loading {
            return None;
        }
        Some(match catalog.set_catalog.answer()? {
            Some(_) => Action::Set(catalog.catalog_set(&self.code).cloned().map(Box::new)),
            None => Action::CatalogFailed,
        })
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

    /// The page's title: the set's name, [`UNKNOWN_TITLE`] when the catalog has no such set, else
    /// its code uppercase. The page shows a shape in its place while [`Self::is_unnamed`].
    #[must_use]
    pub fn title(&self) -> String {
        match &self.set {
            Some(set) => set.name.clone(),
            None if self.status == Status::Unknown => UNKNOWN_TITLE.to_owned(),
            None => self.code.to_uppercase(),
        }
    }

    /// Whether the set's name is still on its way, so shapes hold the title's and the facts'
    /// places.
    #[must_use]
    pub fn is_unnamed(&self) -> bool {
        self.set.is_none() && self.status == Status::Loading
    }

    /// The set's facts as its row on the Sets page shows them, once the catalog has the set. Under
    /// a filter whose every page is in, the count says how many of the set's cards it leaves.
    #[must_use]
    pub fn facts(&self) -> Option<set_list::Row> {
        let mut row = self.set.as_ref().map(set_list::row)?;
        if let Some(set) = &self.set
            && !self.filter.is_empty()
            && self.exhausted
            && matches!(self.status, Status::Loaded | Status::Empty)
        {
            row.count = set_list::count_of(self.cards().len(), set.card_count);
        }
        Some(row)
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

    /// How many cards the first page holds, when the catalog's count for the set says so: its
    /// card ghosts lay out that many, so the page is as tall loading as loaded. `None` under a
    /// filter, which leaves an unknown share of them.
    #[must_use]
    pub fn first_page_count(&self) -> Option<usize> {
        let set = self.set.as_ref().filter(|_| self.filter.is_empty())?;
        usize::try_from(set.card_count.min(PAGE_SIZE)).ok()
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
        self.pile.pile(
            self.status == Status::Loading || self.paging.is_some(),
            self.status == Status::Failed || self.page_failed,
        )
    }

    /// The line beside Retry while [`Self::pile`] is [`Pile::Failed`].
    #[must_use]
    pub fn pile_failed(&self) -> &'static str {
        self.message().unwrap_or(MORE_FAILED)
    }

    /// The card on screen in swipe mode.
    #[must_use]
    pub fn current(&self) -> Option<&Card> {
        self.pile.current()
    }

    /// Whether the address's card is still on its way, so the address keeps naming it.
    #[must_use]
    pub fn resuming(&self) -> bool {
        self.pile.resuming()
    }

    /// The last card swipe mode showed, for the grid's cursor: the card on screen, else past the end the last card; `None` until a pick opens swipe mode.
    #[must_use]
    pub fn seen(&self) -> Option<&Card> {
        self.pile.seen()
    }

    /// The cards a swipe stack draws: up to [`stack::STACK_DEPTH`] from the one on screen.
    #[must_use]
    pub fn window(&self) -> &[Card] {
        self.pile.window()
    }

    /// Whether Back one has a card to step back to: a card was passed since the swipe opened.
    #[must_use]
    pub fn can_back_one(&self) -> bool {
        self.pile.can_back_one()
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
