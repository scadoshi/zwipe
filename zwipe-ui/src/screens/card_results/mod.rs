//! The card search's results page, `/search?q=<text>`: every card the lookup matches for the
//! text, drawn in the card page's several-cards grid, and a swipe mode that browses the same
//! cards one at a time.
//!
//! Enter in the card search opens it with several matches. It looks the text up on load, the
//! same lookup the bar sends but paged, [`LOOKUP_PAGE`] cards at a time, and an answer with a
//! single card opens that card's page in its place, so a link to a text only one card matches
//! lands on the card. Scrolling to the end of the list, or the keyboard cursor's End, asks for the
//! next page ([`Action::LoadMore`]) until a short page ends it. Text no card could have matches
//! nothing without asking, and no text at all asks for some.
//!
//! Swipe mode is a set's swipe mode over the results ([`BrowsePile`]): a card picked in the grid
//! opens it on that card, every card before it a step back, a left swipe moves on and a down
//! swipe steps back one, paging on as it nears the end; the address's card resumes it on a reload
//! or a link ([`Action::ResumeSwipe`]); Back to the grid finds the cursor on the last card shown
//! ([`State::seen`]); Send to sends the card on screen, asking a signed-out visitor to log in.
//! Whether swipe mode is up belongs to the route.
//!
//! The model holds the text and what came back; the client sends the lookup, with the session's
//! token when one is held, and draws the grid and the pile.

#[cfg(test)]
mod tests;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::models::lookup::{LOOKUP_PAGE, MAX_LOOKUP_OFFSET};
use zwipe_core::http::contracts::card::HttpCardLookup;

use crate::generation::{Generation, Ticket};
use crate::screens::card_search::{self, destination, name_lookup};
pub use crate::screens::card_search::{Destination, Failure};
use crate::stack::Direction;
use crate::stack::browse::{BackOne, BrowsePile, Pile};
use crate::toast::Toast;

/// The line when no card matches.
pub const NO_MATCH: &str = card_search::NO_MATCH;
/// The line while too many lookups wait, beside Retry.
pub const RATE_LIMITED: &str = "Too many searches, try again in a moment";
/// The line when the lookup failed, beside Retry.
pub const FAILED: &str = "Couldn't search";
/// The page's title for a text, in the header, the nav and the tab.
pub const SCREEN_TITLE: &str = "Search";
/// The page's title with no text, which has no results to claim.
pub const NO_QUERY_TITLE: &str = "Card search";
/// The line with no text, asking for one.
pub const NO_QUERY: &str = "Search for a card by name";
/// The line when a next page failed, beside Retry, at the grid's end and past the last card swipe
/// mode shows.
pub const MORE_FAILED: &str = "Couldn't load more results";

/// What the page shows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// The lookup is out, or a single match is opening its card.
    #[default]
    Loading,
    /// The matches, in [`State::cards`].
    Several,
    /// No text to look up.
    NoQuery,
    /// No card matches.
    NoMatch,
    /// Too many lookups; [`Action::Retry`] asks again.
    RateLimited,
    /// The lookup failed; [`Action::Retry`] asks again.
    Failed,
}

/// Every load, tap and reply the page takes.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The route's text, on mount and whenever the route changes it.
    Load(String),
    /// Back on the page for results it kept ([`State::kept`]): its loaded pages show again with
    /// nothing looked up, and the next page follows on from them.
    Resume(Kept),
    /// The lookup answered.
    Loaded {
        /// The [`Effect::Lookup`] ticket.
        ticket: Ticket,
        /// The cards it found.
        cards: Vec<Card>,
    },
    /// The lookup failed.
    Failed {
        /// The [`Effect::Lookup`] ticket.
        ticket: Ticket,
        /// Why.
        failure: Failure,
    },
    /// Retry after a failure.
    Retry,
    /// The list scrolled to its end, or the keyboard cursor's End: the next page, while the
    /// lookup may have more and no next page is out.
    LoadMore,
    /// A card tapped in the grid, or Enter on the cursor's, by its printing id: swipe mode opens
    /// on it, with every card before it a step back.
    Pick(Uuid),
    /// Swipe mode's card from the address, by its printing id, on a reload or a link: the cursor
    /// goes to it with every card before it a step back, paging on until it loads.
    ResumeSwipe(Uuid),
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

/// What an action asks the client to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Sends the lookup; answers with [`Action::Loaded`] or [`Action::Failed`] carrying `ticket`.
    Lookup {
        /// The ticket to hand back.
        ticket: Ticket,
        /// What to look up.
        lookup: HttpCardLookup,
    },
    /// Opens a card in place of this page, so Back skips the page.
    Replace(Destination),
    /// Opens a card.
    Navigate(Destination),
    /// Opens swipe mode on the card picked.
    OpenSwipe,
    /// Opens the login page, for Send to signed out.
    LogIn,
    /// Opens Send to for this card.
    OpenSendTo(Box<Card>),
    /// Plays the top card's entrance from this side: a step back brought it back.
    Enter(Direction),
    /// Raises this toast.
    Toast(Toast),
}

/// The results a page showed for one text, kept so Back from a card opens on them as they were:
/// every page loaded, whether the lookup had more, and the card swipe mode was on.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    query: String,
    cards: Vec<Card>,
    exhausted: bool,
    on_screen: Option<Uuid>,
}

impl Kept {
    /// The text the results matched.
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The card swipe mode was on, or the last card once it was past the end; the first card if
    /// swipe mode never opened. [`Action::ResumeSwipe`] after [`Action::Resume`] goes back to it.
    #[must_use]
    pub fn on_screen(&self) -> Option<Uuid> {
        self.on_screen
    }
}

/// The page for one text.
#[derive(Debug, Clone, Default)]
pub struct State {
    query: String,
    status: Status,
    pile: BrowsePile,
    tickets: Generation,
    /// Whether the last page was short, so the lookup has no more.
    exhausted: bool,
    /// The ticket of the next page out, if one is.
    more: Option<Ticket>,
    /// Where the newest next page's cards start, which deal in; `None` on a first page.
    dealt_from: Option<usize>,
    /// The last next page failed; Retry asks for it again.
    page_failed: bool,
}

impl State {
    /// A page that hasn't loaded.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The text, trimmed.
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// What the page shows.
    #[must_use]
    pub fn status(&self) -> Status {
        self.status
    }

    /// The matches while [`Status::Several`] shows, every page dealt so far.
    #[must_use]
    pub fn cards(&self) -> &[Card] {
        if self.status == Status::Several {
            self.pile.cards()
        } else {
            &[]
        }
    }

    /// The page's title: [`NO_QUERY_TITLE`] with no text, else [`SCREEN_TITLE`].
    #[must_use]
    pub fn title(&self) -> &'static str {
        if self.status == Status::NoQuery {
            NO_QUERY_TITLE
        } else {
            SCREEN_TITLE
        }
    }

    /// The line at the top of the results saying what was searched.
    #[must_use]
    pub fn summary(&self) -> String {
        format!("Cards matching “{}”", self.query)
    }

    /// Takes one action and answers with what the client should do.
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load(text) => {
                text.trim().clone_into(&mut self.query);
                self.pile = BrowsePile::new();
                self.more = None;
                self.exhausted = false;
                self.dealt_from = None;
                self.page_failed = false;
                self.lookup()
            }
            Action::Loaded { ticket, cards } if self.more == Some(ticket) => {
                self.more = None;
                self.dealt_from = Some(self.pile.len());
                self.exhausted = is_last_page(cards.len());
                let fresh: Vec<Card> = cards
                    .into_iter()
                    .filter(|card| {
                        !self
                            .pile
                            .cards()
                            .iter()
                            .any(|held| held.scryfall_data.id == card.scryfall_data.id)
                    })
                    .collect();
                self.pile.append(fresh);
                self.resume_waiting()
            }
            Action::Loaded { ticket, cards } => {
                if !self.is_answer(ticket) {
                    return Vec::new();
                }
                self.exhausted = is_last_page(cards.len());
                if let [only] = cards.as_slice() {
                    return vec![Effect::Replace(destination(only))];
                }
                self.status = if cards.is_empty() {
                    Status::NoMatch
                } else {
                    Status::Several
                };
                // The pile is empty here; appending keeps the address's card waiting.
                self.pile.append(cards);
                self.resume_waiting()
            }
            Action::Failed { ticket, .. } if self.more == Some(ticket) => {
                self.more = None;
                self.page_failed = true;
                Vec::new()
            }
            Action::LoadMore => self.load_more(),
            Action::Resume(kept) => {
                let _ = self.tickets.next_ticket();
                self.query = kept.query;
                self.pile = BrowsePile::from_cards(kept.cards);
                self.exhausted = kept.exhausted;
                self.page_failed = false;
                self.more = None;
                self.dealt_from = None;
                self.status = Status::Several;
                Vec::new()
            }
            Action::Failed { ticket, failure } => {
                if self.is_answer(ticket) {
                    self.status = match failure {
                        Failure::RateLimited { .. } => Status::RateLimited,
                        Failure::Other => Status::Failed,
                    };
                }
                Vec::new()
            }
            Action::Retry => match self.status {
                Status::Failed | Status::RateLimited => self.lookup(),
                Status::Several if self.page_failed => self.load_more(),
                Status::Loading | Status::Several | Status::NoQuery | Status::NoMatch => Vec::new(),
            },
            Action::Pick(id) => {
                if self.status == Status::Several && self.pile.place(id) {
                    vec![Effect::OpenSwipe]
                } else {
                    Vec::new()
                }
            }
            Action::ResumeSwipe(_) | Action::Next | Action::BackOne | Action::SendTo { .. } => {
                self.browse(&action)
            }
        }
    }

    /// Takes one of swipe mode's actions.
    fn browse(&mut self, action: &Action) -> Vec<Effect> {
        match action {
            Action::ResumeSwipe(id) => {
                if self.pile.wait_for(*id) || self.status != Status::Several {
                    return Vec::new();
                }
                self.resume_waiting()
            }
            Action::Next => {
                if self.pile.advance() {
                    self.load_more()
                } else {
                    Vec::new()
                }
            }
            Action::BackOne => match self.pile.back_one() {
                BackOne::Entered(side) => vec![Effect::Enter(side)],
                // Back one is disabled on the first card; a key there does nothing.
                BackOne::AtFirst | BackOne::Nothing => Vec::new(),
            },
            Action::SendTo { signed_in } => match self.pile.current() {
                None => Vec::new(),
                Some(_) if !*signed_in => vec![Effect::LogIn],
                Some(card) => vec![Effect::OpenSendTo(Box::new(card.clone()))],
            },
            Action::Load(_)
            | Action::Resume(_)
            | Action::Loaded { .. }
            | Action::Failed { .. }
            | Action::Retry
            | Action::LoadMore
            | Action::Pick(_) => Vec::new(),
        }
    }

    /// Whether `ticket`'s reply is the one the page waits for.
    fn is_answer(&self, ticket: Ticket) -> bool {
        self.tickets.is_current(ticket) && self.status == Status::Loading
    }

    /// Sends the lookup for the text under a new ticket, or shows no match for text no card
    /// could have, or the prompt for no text at all.
    fn lookup(&mut self) -> Vec<Effect> {
        let ticket = self.tickets.next_ticket();
        if self.query.is_empty() {
            self.status = Status::NoQuery;
            return Vec::new();
        }
        let Some(lookup) = name_lookup(&self.query) else {
            self.status = Status::NoMatch;
            return Vec::new();
        };
        self.status = Status::Loading;
        vec![Effect::Lookup {
            ticket,
            lookup: lookup.paged(0),
        }]
    }

    /// Places the address's card if the results hold it, else asks for the next page; the
    /// results' end without it gives up and stays put.
    fn resume_waiting(&mut self) -> Vec<Effect> {
        if self.pile.place_waiting() {
            return Vec::new();
        }
        let more = self.load_more();
        if more.is_empty() && self.more.is_none() {
            self.pile.give_up();
        }
        more
    }

    /// Asks for the next page, from as many cards as the list holds, while it may have more and
    /// none is out.
    fn load_more(&mut self) -> Vec<Effect> {
        if !self.has_more() || self.more.is_some() {
            return Vec::new();
        }
        self.page_failed = false;
        let Some(lookup) = name_lookup(&self.query) else {
            return Vec::new();
        };
        let Ok(offset) = u32::try_from(self.pile.len()) else {
            self.exhausted = true;
            return Vec::new();
        };
        if offset > MAX_LOOKUP_OFFSET {
            self.exhausted = true;
            return Vec::new();
        }
        let ticket = self.tickets.next_ticket();
        self.more = Some(ticket);
        vec![Effect::Lookup {
            ticket,
            lookup: lookup.paged(offset),
        }]
    }

    /// Whether the list may hold more past what it shows: it shows matches and the last page was
    /// full.
    #[must_use]
    pub fn has_more(&self) -> bool {
        self.status == Status::Several && !self.exhausted
    }

    /// Where the newest next page's cards start in [`State::cards`], so they deal in as they
    /// land; `None` while the cards are a first page.
    #[must_use]
    pub fn dealt_from(&self) -> Option<usize> {
        self.dealt_from
    }

    /// The results to keep for Back from a card, while they show.
    #[must_use]
    pub fn kept(&self) -> Option<Kept> {
        (self.status == Status::Several).then(|| Kept {
            query: self.query.clone(),
            cards: self.pile.cards().to_vec(),
            exhausted: self.exhausted,
            on_screen: self
                .pile
                .current()
                .or_else(|| self.pile.cards().last())
                .map(|card| card.scryfall_data.id),
        })
    }

    /// What swipe mode shows.
    #[must_use]
    pub fn pile(&self) -> Pile {
        self.pile.pile(
            self.status == Status::Loading || self.more.is_some(),
            matches!(self.status, Status::Failed | Status::RateLimited) || self.page_failed,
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

    /// The cards a swipe stack draws from the one on screen.
    #[must_use]
    pub fn window(&self) -> &[Card] {
        self.pile.window()
    }

    /// The last card swipe mode showed, for the grid's cursor; `None` until a pick opens it.
    #[must_use]
    pub fn seen(&self) -> Option<&Card> {
        self.pile.seen()
    }

    /// Whether the address's card is still on its way, so the address keeps naming it.
    #[must_use]
    pub fn resuming(&self) -> bool {
        self.pile.resuming()
    }

    /// Whether Back one has a card to step back to.
    #[must_use]
    pub fn can_back_one(&self) -> bool {
        self.pile.can_back_one()
    }

    /// The line in swipe mode when no card shows at all.
    #[must_use]
    pub fn message(&self) -> Option<&'static str> {
        match self.status {
            Status::NoQuery => Some(NO_QUERY),
            Status::NoMatch => Some(NO_MATCH),
            Status::RateLimited => Some(RATE_LIMITED),
            Status::Failed => Some(FAILED),
            Status::Loading | Status::Several => None,
        }
    }

    /// Whether a next page is out.
    #[must_use]
    pub fn loading_more(&self) -> bool {
        self.more.is_some()
    }

    /// Whether the next page failed, so the grid ends on [`MORE_FAILED`] with Retry.
    #[must_use]
    pub fn page_failed(&self) -> bool {
        self.page_failed
    }
}

/// Whether a page of `got` cards was the lookup's last: shorter than a page.
fn is_last_page(got: usize) -> bool {
    u32::try_from(got).is_ok_and(|got| got < LOOKUP_PAGE)
}
