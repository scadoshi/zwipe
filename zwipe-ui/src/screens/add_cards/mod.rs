//! Add cards: swipe through cards to build one deck.
//!
//! Two sources feed the pile. Search serves the deck-aware card search a page at a time: right adds the card, left skips it for a week, up sends it to the maybeboard, and down undoes the last swipe. Maybeboard cycles through the deck's maybeboard: right moves the card to the deck and left cycles past it. Synergy narrows Search to the commander's pool. Each source keeps its own card filter.
//!
//! A holder with its own short list deals it with [`Action::Deal`] in place of [`Action::Load`]. The pile is then that list and nothing else: no search, no next page, no source and no Synergy. Right still adds the card, left passes it and writes no skip, and up does nothing.
//!
//! The model holds both stacks and their cursors, the deck as Add sees it, paging, the land and budget crossings, adds still in flight, and every toast but a request's failure. The card filter is the client's: the shared filter sheet edits it, and the client hands it in with [`Action::Filter`] when it is applied. The undo log the deck cards view walks also belongs to the client, so the model asks for an entry back with [`Effect::TakeUndo`] and records one with [`Effect::RecordUndo`]. Gestures, the card's exit and entrance motion, image loading, the filter sheet, the details and printings sheets stay in the client.

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::mem;

use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::card::search_card::cards::Cards;
use zwipe_core::domain::deck::{Board, Deck, DeckCard, DeckEntry, DeckProfile, Format};
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::deck::HttpDeckCardSearch;
use zwipe_core::http::contracts::deck_card::{HttpCreateDeckCard, HttpPatchDeckCard};
use zwipe_core::http::contracts::metrics::PileEndKind;

use crate::add::{self, AddDeck};
use crate::deck::drawer::DeckDrawer;
use crate::deck_signals::{self, Crossing, DeckFill, Level};
use crate::filter::seeded::Seeded;
use crate::filter::{self, AddContext};
use crate::generation::{Generation, Ticket};
use crate::hint::one_time::{DeckButton, SynergyButton};
use crate::hint::{KeyIcon, Span, icon_key};
use crate::screens::deck_cards;
use crate::stack::{
    AddAction, CARDS_WARNING_THRESHOLD, CardStack, Direction, MAX_CARDS_IN_STACK, MaybeboardAction,
    NO_CARDS_MATCH, STACK_WARNING_EVERY, StackAction,
};
use crate::stores::in_flight::{AddOutcome, InFlightAdds};
use crate::stores::parked::ParkedStack;
use crate::stores::undo::{self, UndoAction};
use crate::timing;
use crate::toast::{Line, Toast, ToastKind, keep_one};

/// The screen's title.
pub const TITLE: &str = "Add";

/// The pile's message, with a Retry, when the cards could not load.
pub const LOAD_FAILED: &str = "Couldn't load cards";

/// The hint's title.
pub const HINT_TITLE: &str = "Swipe to build";

/// The label in front of the source chips.
pub const FROM: &str = "From";

/// The chip that narrows Search to the commander's synergy pool.
pub const SYNERGY: &str = "Synergy";

/// The Back button, to where the user came from.
pub const BACK: &str = "Back";

/// The button that opens the filter sheet.
pub const FILTER: &str = "Filter";

/// The button that searches again, or reloads the maybeboard.
pub const REFRESH: &str = "Refresh";

/// The toast for a left swipe.
pub const SKIPPED: &str = "Skipped";

/// The toast for a right swipe on Search.
pub const ADDED_TO_DECK: &str = "Added to deck";

/// The toast for an up swipe on Search.
pub const ADDED_TO_MAYBEBOARD: &str = "Added to maybeboard";

/// The quiet chip's word once the server turns an add down: the swipe's own word gives way to it.
pub const NOT_ADDED: &str = "Not added";

/// The error toast once the server turns an add of `card_name` to `board` down: "Couldn't add
/// Sol Ring", or "Couldn't add Sol Ring to the maybeboard".
#[must_use]
pub fn add_failed(card_name: &str, board: Board) -> String {
    if board.is_maybeboard() {
        format!("Couldn't add {card_name} to the maybeboard")
    } else {
        format!("Couldn't add {card_name}")
    }
}

/// The quiet chip's word once the server turns a skip down: the card is back on top.
pub const NOT_SKIPPED: &str = "Not skipped";

/// The error toast once the server turns a skip of `card_name` down: "Couldn't skip Sol Ring".
#[must_use]
pub fn skip_failed(card_name: &str) -> String {
    format!("Couldn't skip {card_name}")
}

/// The error toast once an undo of a swipe on `card_name` fails with its screen gone: "Couldn't
/// undo Sol Ring".
#[must_use]
pub fn undo_failed(card_name: &str) -> String {
    format!("Couldn't undo {card_name}")
}

/// The toast for a right swipe on Maybeboard.
pub use crate::screens::deck_cards::MOVED_TO_MAINBOARD;

/// The quiet chip's word for a right swipe on Maybeboard: the card joined
/// the deck, as an add from Search does.
pub const MOVED_TO_MAINBOARD_CHIP: &str = "Added";

/// The toast for an undo with no swipe to undo.
pub const NOTHING_TO_UNDO: &str = "Nothing to undo";

/// The toast for an undo on the first card.
pub const NO_PREVIOUS_CARD: &str = "No previous card";

/// The toast for undoing a skip.
pub const UNDID_SKIP: &str = "Undid skip";

/// The toast for undoing an add.
pub const UNDID_ADD: &str = "Undid add";

/// The toast for undoing an up swipe on Search.
pub const UNDID_MAYBEBOARD: &str = "Undid maybeboard";

/// The toast once an undone move to the mainboard lands.
pub const UNDID_MOVE_TO_MAINBOARD: &str = "Undid move to mainboard";

/// The toast for undoing a move the deck cards view's Undo already reversed.
pub const ALREADY_CHANGED: &str = "Already changed";

/// The toast when paging stops at the stack's cap.
pub const STACK_LIMIT_REACHED: &str = "Stack limit reached. Start a new search";

/// The toast as the stack nears its cap.
pub const STACK_LIMIT_NEAR: &str = "Almost at the stack limit. Start a new search";

/// The toast when Search has nothing to serve without a filter.
pub const TRY_A_FILTER: &str = "Try a filter to start swiping";

/// The toast when the search falls back to the full pool while synergy warms up.
pub const SYNERGY_WARMING: &str = "Synergy isn't ready. Showing all cards";

/// The toast when the first card past the synergy pool reaches the top.
pub const SYNERGY_SPENT: &str = "No synergy picks left. Showing cards like your deck";

/// The toast for Refresh on Search with a filter that can't search.
pub const FILTER_EMPTY: &str = "Filter is empty";

/// The toast for Refresh on Maybeboard.
pub const MAYBEBOARD_REFRESHED: &str = "Maybeboard refreshed";

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// Wherever the user came from, from Back.
    Previous,
    /// The deck list, in place of a screen whose deck is gone.
    DeckList,
}

/// Which pile the screen swipes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// The deck-aware card search, the pick on entry.
    #[default]
    Search,
    /// The deck's maybeboard.
    Maybeboard,
}

impl Source {
    /// The chips in the order they draw.
    pub const ALL: [Self; 2] = [Self::Search, Self::Maybeboard];

    /// The chip's words.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Search => "Search",
            Self::Maybeboard => "Maybe",
        }
    }

    /// What the pile's ghost says once it has no cards left: for Search, the filter and refresh
    /// buttons, as their icons, and what each does; for the maybeboard, that it is empty.
    #[must_use]
    pub fn end_note(self) -> Vec<Span> {
        match self {
            Self::Search => vec![
                Span::Text("No cards left. Change the ".to_owned()),
                icon_key(KeyIcon::Funnel),
                Span::Text(" filter or ".to_owned()),
                icon_key(KeyIcon::Refresh),
                Span::Text(" to refresh.".to_owned()),
            ],
            Self::Maybeboard => vec![Span::Text("No cards left in the Maybeboard.".to_owned())],
        }
    }
}

/// What the maybeboard pile's ghost says: [`Source::end_note`] once a loaded deck's maybeboard
/// has nothing to deal and no `ghost_note` (an empty filter match) explains it, nothing otherwise.
/// The model's [`State::end_spans`] and a client that keeps its own maybeboard stack both read it.
#[must_use]
pub fn maybeboard_end(
    deck: Option<&AddDeck>,
    stack: &CardStack<MaybeboardAction>,
    ghost_note: Option<&str>,
) -> Vec<Span> {
    if deck.is_some() && stack.is_empty() && ghost_note.is_none() {
        Source::Maybeboard.end_note()
    } else {
        Vec::new()
    }
}

/// What the pile area draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pile {
    /// Cards to swipe: [`State::window`] and [`State::current`].
    Cards,
    /// A loading skeleton: a search or the next page is on its way.
    Loading,
    /// The cursor sits past the last card; a down pull on the skeleton undoes.
    End,
    /// Nothing served, or the next page failed past the last card: [`State::load_failure`] with a Retry when a load failed, else a still skeleton.
    Empty,
}

/// The undo log entry an undo asks the client to take back, found by the swipe it reverses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UndoClaim {
    /// The entry recorded when this card was added, to the deck or the maybeboard.
    Added {
        /// The added card's printing ID.
        card_id: Uuid,
    },
    /// The entry recorded when this card moved off `from`.
    MovedBoard {
        /// The moved card's printing ID.
        card_id: Uuid,
        /// The board it left.
        from: Board,
    },
}

impl UndoClaim {
    /// Whether `action` is the entry this claim takes, for [`crate::stores::undo::UndoStore::take_newest`].
    #[must_use]
    pub fn matches(&self, action: &UndoAction) -> bool {
        match (self, action) {
            (Self::Added { card_id }, UndoAction::Added { card_id: added, .. }) => added == card_id,
            (
                Self::MovedBoard { card_id, from },
                UndoAction::MovedBoard {
                    card_id: moved,
                    from: left,
                    ..
                },
            ) => moved == card_id && left == from,
            _ => false,
        }
    }
}

/// What a user does on Add cards, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Opens the screen for `deck_id`, offering the hint once per visit. `filter` is the Search filter the client remembered for this deck, and `parked` the stack it parked here last, which resumes when its filter still matches.
    Load {
        /// The deck being built.
        deck_id: Uuid,
        /// The remembered Search filter, if any.
        filter: Option<CardQueryBuilder>,
        /// The stack parked for this deck, if any.
        parked: Option<Box<ParkedStack>>,
    },
    /// Deals the pile exactly `cards`, in order, for `deck_id`, in place of a search. The first deal for a deck starts the visit and fetches the deck, offering no hint; a later one asks the client for nothing. Dealing again keeps every swiped card and the cards still ahead that `cards` names where they are, takes out the unswiped ones it no longer names, and puts the new ones after them. A printing shows once.
    ///
    /// Until the next [`Action::Load`], right adds the card as it does on Search, left passes it and its undo brings it back with no [`Effect::SkipCard`] or [`Effect::UnskipCard`], up does nothing, the last card is the pile's end, and [`Action::Filter`], [`Action::PickSource`], [`Action::ToggleSynergy`] and [`Action::Refresh`] do nothing.
    Deal {
        /// The deck being built.
        deck_id: Uuid,
        /// The cards to swipe, in the order they show.
        cards: Vec<Card>,
    },
    /// The deck arrived for the [`Effect::FetchDeck`] or [`Effect::RefreshMaybeboard`] holding `ticket`.
    DeckLoaded {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// The deck.
        deck: Box<Deck>,
    },
    /// A page arrived for the [`Effect::Search`] or [`Effect::LoadMore`] holding `ticket`.
    Searched {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// The page.
        page: HttpDeckCardSearch,
    },
    /// The [`Effect::AddCard`] holding `ticket` created the card.
    Added {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// The deck card the server created.
        deck_card: Box<DeckCard>,
    },
    /// The [`Effect::PromoteCard`], [`Effect::UndoAdd`] or [`Effect::UndoPromote`] holding `ticket` went through.
    Landed {
        /// The ticket from the effect this answers.
        ticket: Ticket,
    },
    /// The server took back the change an [`Effect::UnskipCard`] or [`Effect::DeleteUndoneAdd`] sent.
    Reversed(Reversal),
    /// The server refused it, so the swipe stands.
    ReversalRefused(Reversal),
    /// The client took the entry an [`Effect::TakeUndo`] asked for, or found none.
    Taken {
        /// The ticket from the [`Effect::TakeUndo`] this answers.
        ticket: Ticket,
        /// The entry taken off the undo log.
        taken: Option<UndoAction>,
    },
    /// The undo holding `ticket` never went out: the session could not refresh. The client has already reported it and raised its error toast.
    NotSent {
        /// The ticket from the [`Effect::UndoAdd`] or [`Effect::UndoPromote`] this answers.
        ticket: Ticket,
    },
    /// The request holding `ticket` failed. The client has already reported it and raised its error toast.
    Failed {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// The [`Effect::AddCard`] holding `ticket` was refused because the deck already holds the
    /// card. The client has raised its error toast.
    AlreadyIn {
        /// The ticket from the effect this answers.
        ticket: Ticket,
    },
    /// The request holding `ticket` found no deck: the server no longer has it. The client has already reported it and raised its toast.
    Gone {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// The client's card filter, as it stands after an apply or an [`Effect::Rerun`]: Search starts over with it and Maybeboard filters again.
    Filter(CardQueryBuilder),
    /// Picks the source, with the filter the client remembered for it on this deck, if any.
    PickSource {
        /// The source to swipe.
        source: Source,
        /// The source's remembered filter.
        remembered: Option<CardQueryBuilder>,
    },
    /// Turns Synergy on or off.
    ToggleSynergy,
    /// The top card's exit to this side committed.
    Swipe(Direction),
    /// Undoes the newest swipe, from a down swipe or a down pull on the end skeleton.
    Undo,
    /// The printings sheet picked another printing of the Search card on top.
    SwapPrinting(Box<Card>),
    /// Searches again from the top, or reloads the maybeboard.
    Refresh,
    /// The top card of the pile [`State::revealing`] holds behind the ghost is on screen: its image arrived, failed or has no art, or the client stopped waiting for it.
    TopShown {
        /// The ticket from [`State::revealing`].
        ticket: Ticket,
    },
    /// Tries a failed load again, from Retry or the connection coming back: the deck's first fetch, the search from the top and the next page, whichever failed. Does nothing when none did.
    Retry,
    /// Goes back to where the user came from.
    Back,
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Fetches the deck quietly, since the screen works without it, and answers with [`Action::DeckLoaded`] or [`Action::Failed`].
    FetchDeck {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck to fetch.
        deck_id: Uuid,
    },
    /// Fetches the deck again for its maybeboard and answers with [`Action::DeckLoaded`] or [`Action::Failed`].
    RefreshMaybeboard {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck to fetch.
        deck_id: Uuid,
    },
    /// Records a search, flushes buffered usage so synergy ordering sees it, then searches and answers with [`Action::Searched`] or [`Action::Failed`].
    Search {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck searched for.
        deck_id: Uuid,
        /// The query.
        query: CardQuery,
    },
    /// Records a search, then fetches the next page and answers with [`Action::Searched`] or [`Action::Failed`].
    LoadMore {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck searched for.
        deck_id: Uuid,
        /// The query.
        query: CardQuery,
    },
    /// Posts a skip quietly and answers with [`Action::Landed`], or with [`Action::Failed`] after
    /// an error toast naming the card ([`skip_failed`]).
    SkipCard {
        /// The reply's ticket.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The skipped card's oracle ID.
        oracle_id: Uuid,
        /// The skipped card's name, for the toast if the skip fails.
        card_name: String,
    },
    /// Deletes a skip and answers with [`Action::Reversed`] or [`Action::ReversalRefused`].
    UnskipCard {
        /// The deck.
        deck_id: Uuid,
        /// The card's oracle ID.
        oracle_id: Uuid,
    },
    /// Creates one copy of the card on `board` with [`add_request`] and answers with [`Action::Added`] or [`Action::Failed`].
    AddCard {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card.
        card: Box<Card>,
        /// The main deck or the maybeboard.
        board: Board,
    },
    /// Deletes a card whose add the user undid while it was in flight and answers with [`Action::Reversed`] or [`Action::ReversalRefused`].
    DeleteUndoneAdd {
        /// The deck.
        deck_id: Uuid,
        /// The card's printing ID.
        card_id: Uuid,
    },
    /// Moves a maybeboard card to the deck with [`board_request`] and answers with [`Action::Landed`] or [`Action::Failed`].
    PromoteCard {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing ID.
        card_id: Uuid,
    },
    /// Takes the newest undo log entry `claim` matches off the deck's log and answers at once with [`Action::Taken`].
    TakeUndo {
        /// The ticket to hand back with the answer.
        ticket: Ticket,
        /// The deck whose log to search.
        deck_id: Uuid,
        /// Which entry to take.
        claim: UndoClaim,
    },
    /// Undoes an add to `board`: refreshes the session, deletes the card and answers with [`Action::Landed`], [`Action::NotSent`] when the session can't refresh, or [`Action::Failed`]. A failure here is the undo's own: the client words it as one.
    UndoAdd {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing ID.
        card_id: Uuid,
        /// The board it was added to.
        board: Board,
    },
    /// Undoes a move to the deck: refreshes the session, sends the card back to the maybeboard with [`board_request`] and answers like [`Effect::UndoAdd`].
    UndoPromote {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing ID.
        card_id: Uuid,
    },
    /// Pushes `action` onto the deck's undo log.
    RecordUndo {
        /// The deck whose log it joins.
        deck_id: Uuid,
        /// The entry.
        action: UndoAction,
    },
    /// Plays the top card's entrance on `pile` from this side: an undo brought it back.
    Enter {
        /// The pile whose top card enters.
        pile: Source,
        /// The side it enters from.
        from: Direction,
    },
    /// Cancels any entrance primed on this pile.
    StopEnter(Source),
    /// Writes this filter into the client's filter, which the sheet edits.
    SetFilter(CardQueryBuilder),
    /// Bumps the client's filter counter, which resets the sheet's sections; the client answers with [`Action::Filter`] holding its filter.
    Rerun,
    /// Remembers `filter` for `source` on this deck.
    ParkFilter {
        /// The source the filter belongs to.
        source: Source,
        /// The filter.
        filter: CardQueryBuilder,
    },
    /// Lets fresh results ease in again, even images seen before.
    EaseImages,
    /// Records how the pile ran out.
    PileEnd {
        /// The deck.
        deck_id: Uuid,
        /// How it ran out.
        kind: PileEndKind,
        /// Whether synergy was on.
        synergy: bool,
    },
    /// Goes to this screen.
    Navigate(Destination),
    /// Goes to this screen in place of the current one, so Back skips a screen with nothing left to show.
    Replace(Destination),
    /// Raises this toast.
    Toast(Toast),
    /// Confirms what a swipe or its undo just did: this toast's words in the screen's chip.
    Confirm(Toast),
    /// A confirmation whose toast gave way to another one the same action raised: its words go
    /// in the screen's chip.
    Quiet(Toast),
}

impl Effect {
    /// Whether the effect still runs once the screen has gone: what a landing write needs to
    /// settle with the undo log and the server. Everything the screen draws or fetches stops
    /// with it.
    #[must_use]
    pub fn outlives_screen(&self) -> bool {
        match self {
            Self::RecordUndo { .. }
            | Self::TakeUndo { .. }
            | Self::DeleteUndoneAdd { .. }
            | Self::UndoAdd { .. }
            | Self::UndoPromote { .. } => true,
            Self::OfferHint(_)
            | Self::FetchDeck { .. }
            | Self::RefreshMaybeboard { .. }
            | Self::Search { .. }
            | Self::LoadMore { .. }
            | Self::SkipCard { .. }
            | Self::UnskipCard { .. }
            | Self::AddCard { .. }
            | Self::PromoteCard { .. }
            | Self::Enter { .. }
            | Self::StopEnter(_)
            | Self::SetFilter(_)
            | Self::Rerun
            | Self::ParkFilter { .. }
            | Self::EaseImages
            | Self::PileEnd { .. }
            | Self::Navigate(_)
            | Self::Replace(_)
            | Self::Toast(_)
            | Self::Confirm(_)
            | Self::Quiet(_) => false,
        }
    }
}

/// Which of an action's effects raise a toast, for [`keep_one`].
fn toast_line(effect: &Effect) -> Option<Line<'_>> {
    match effect {
        Effect::Toast(toast) => Some(Line::Toast(toast)),
        Effect::Confirm(toast) => Some(Line::Confirm(toast)),
        Effect::OfferHint(_)
        | Effect::FetchDeck { .. }
        | Effect::RefreshMaybeboard { .. }
        | Effect::Search { .. }
        | Effect::LoadMore { .. }
        | Effect::SkipCard { .. }
        | Effect::UnskipCard { .. }
        | Effect::AddCard { .. }
        | Effect::DeleteUndoneAdd { .. }
        | Effect::PromoteCard { .. }
        | Effect::TakeUndo { .. }
        | Effect::UndoAdd { .. }
        | Effect::UndoPromote { .. }
        | Effect::RecordUndo { .. }
        | Effect::Enter { .. }
        | Effect::StopEnter(_)
        | Effect::SetFilter(_)
        | Effect::Rerun
        | Effect::ParkFilter { .. }
        | Effect::EaseImages
        | Effect::PileEnd { .. }
        | Effect::Navigate(_)
        | Effect::Replace(_)
        | Effect::Quiet(_) => None,
    }
}

/// Turns each confirmation into [`Effect::Quiet`] when the same action also raises a toast,
/// which [`keep_one`] would keep over it: the chip still says what the swipe did.
fn quiet_beaten_confirms(effects: &mut [Effect]) {
    if !effects.iter().any(|e| matches!(e, Effect::Toast(_))) {
        return;
    }
    for effect in effects.iter_mut() {
        if let Effect::Confirm(toast) = effect {
            *effect = Effect::Quiet(toast.clone());
        }
    }
}

/// The create request that adds one copy of `card` to `board`.
#[must_use]
pub fn add_request(card: &Card, board: Board) -> HttpCreateDeckCard {
    HttpCreateDeckCard::new(&card.scryfall_data, 1, undo::create_board_field(board))
}

/// The update request that moves a card to `board`.
#[must_use]
pub fn board_request(board: Board) -> HttpPatchDeckCard {
    HttpPatchDeckCard::new(None, Some(board.display_name().to_owned()))
}

/// How the screen stands on a deck that failed to load, from [`State::deck_failure`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeckFailure {
    /// The deck is in, or on its way.
    Settled,
    /// The pile or the Deck drawer says it with a Retry.
    OnScreen,
    /// Search is still out: its cards leave the failure unsaid, and its own failure says it.
    Waiting,
    /// Nothing on the screen says it.
    Unsaid,
}

/// Whether the visit has offered the one-time hint yet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum HintOffer {
    #[default]
    Waiting,
    Offered,
}

/// An undo sent without a ticket, by the card it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reversal {
    /// The delete of a skip, by the card's oracle ID.
    Skip(Uuid),
    /// The delete of an add undone while it was in flight, by the card's printing ID.
    Add(Uuid),
}

/// A request out, waiting for its reply.
#[derive(Debug, Clone, PartialEq)]
enum Pending {
    /// The deck's first fetch.
    Deck,
    /// Refresh's fetch of the deck for its maybeboard.
    Maybeboard,
    /// A search from the top; its ticket starts a new stack. `snapshot` is the filter as sent, recorded once it lands. A `refresh` leaves an empty reply to the ghost; any other search explains one.
    Search {
        snapshot: Box<CardQueryBuilder>,
        refresh: bool,
    },
    /// The next page of the stack the search holding `epoch` started.
    Page { epoch: Ticket, synergy: bool },
    /// An add to `board`. `held` holds the toasts of an add that fills the deck, raised once it
    /// lands, so a refused add shows only its failure. `ahead_of_delete` marks one that goes out
    /// before the delete of an earlier add of the card, undone while it was out. `standing` is the
    /// board of an earlier add whose undo was refused while this one was out, so the deck holds it.
    Add {
        card: Box<Card>,
        board: Board,
        held: Vec<Toast>,
        ahead_of_delete: bool,
        standing: Option<Board>,
    },
    /// A skip of a Search card.
    Skip { card: Box<Card> },
    /// An undone skip's delete.
    Unskip { card: Box<Card> },
    /// The delete of an add undone while it was out. `deck_card` is the row it made.
    DeleteUndone {
        card: Box<Card>,
        board: Board,
        deck_card: Box<DeckCard>,
    },
    /// A move from the maybeboard to the deck. `undone` holds the card once its undo was
    /// pressed while the move was out: the move's answer then moves it back, once. `held` holds
    /// the toasts of a move that fills the deck, raised once it lands.
    Promote {
        card: Box<Card>,
        undone: Option<Box<Card>>,
        held: Vec<Toast>,
    },
    /// An undone add waiting for the client to take its log entry.
    ClaimAdd { card: Box<Card>, board: Board },
    /// An undone add's delete. `taken` goes back on the log if it fails.
    UndoAdd {
        card: Box<Card>,
        board: Board,
        taken: Option<UndoAction>,
    },
    /// An undone move to the deck waiting for the client to take its log entry.
    ClaimPromote { card: Box<Card> },
    /// An undone move to the deck. `taken` goes back on the log if it fails.
    UndoPromote {
        card: Box<Card>,
        taken: Option<UndoAction>,
    },
}

impl Pending {
    /// Whether the request changes the deck or its skips, so its answer counts after the screen goes.
    fn is_write(&self) -> bool {
        match self {
            Self::Add { .. }
            | Self::Skip { .. }
            | Self::Unskip { .. }
            | Self::DeleteUndone { .. }
            | Self::Promote { .. }
            | Self::UndoAdd { .. }
            | Self::UndoPromote { .. } => true,
            Self::Deck
            | Self::Maybeboard
            | Self::Search { .. }
            | Self::Page { .. }
            | Self::ClaimAdd { .. }
            | Self::ClaimPromote { .. } => false,
        }
    }
}

/// Where the Search stack's fetching stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
struct Run {
    /// A search from the top is on its way.
    searching: bool,
    /// The next page is on its way.
    loading_more: bool,
    /// Paging found nothing new.
    exhausted: bool,
}

/// What Search's ghost asks for while it has nothing to show.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum Ask {
    /// Nothing: the ghost waits on a search, or a search said why it came back empty.
    #[default]
    Nothing,
    /// A filter: the deck is in and the filter gives Search nothing to serve.
    Filter,
}

/// Whether Search's filter has the deck's context yet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Seeding {
    /// It took the context as the deck landed, or the deck is still to come.
    #[default]
    Done,
    /// The deck landed while Maybe was picked, so it takes the context when the user goes back to Search.
    OnReturn,
}

/// What fills the Search pile.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum Feed {
    /// The deck's card search, a page at a time.
    #[default]
    Search,
    /// The list [`Action::Deal`] handed in.
    Dealt,
}

/// The loads that failed, which [`Action::Retry`] sends again.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Failed {
    /// The search from the top failed, so nothing is coming.
    search: bool,
    /// The next page failed, so the pile may hold more past its last card.
    page: bool,
    /// The deck's first fetch failed, so the deck context never came.
    deck: bool,
}

/// Add cards for one visit. Starts with no card and no deck; send [`Action::Load`] with the deck.
///
/// Every request takes a fresh [`Ticket`] from one [`Generation`] and waits in a list keyed by it, so each reply finds its own request. A search from the top marks its ticket as the stack's epoch; a reply to an older search, or a page of an older stack, changes nothing but the loading flag it held. A new [`Action::Load`] empties the list.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    deck_id: Option<Uuid>,
    /// The deck once its first fetch lands.
    deck: Option<AddDeck>,
    feed: Feed,
    source: Source,
    /// The live source's filter, as the client last handed it in or the model last set it.
    filter: CardQueryBuilder,
    /// Whether the Search filter on entry was remembered, which keeps its Synergy pick.
    remembered: bool,
    /// What Add last filled into the Search filter by itself, from this visit or the one that remembered the filter.
    seeded: Option<Seeded>,
    seeding: Seeding,
    stack: CardStack<AddAction>,
    maybeboard: CardStack<MaybeboardAction>,
    /// The filter the maybeboard pile stood under when Search was last picked over it. Coming back under the same one picks the pile up where it was left.
    left_maybeboard: Option<CardQueryBuilder>,
    /// The ticket of the search that started the stack.
    epoch: Option<Ticket>,
    /// The ticket of a search whose pile landed but whose top card is not on screen yet.
    revealing: Option<Ticket>,
    run: Run,
    /// What the Search ghost asks for: a filter once the deck is in and the filter serves nothing.
    ask: Ask,
    failed: Failed,
    /// The filter that produced the stack, which parking records.
    last_search: Option<CardQueryBuilder>,
    warming: bool,
    /// Printing IDs served after the synergy pool ran out.
    related: HashSet<Uuid>,
    related_announced: bool,
    in_flight: InFlightAdds,
    waiting: Vec<(Ticket, Pending)>,
    /// The writes an earlier visit left out, for the next [`Action::Load`] to wait on.
    left_out: Option<(Vec<(Ticket, Pending)>, InFlightAdds)>,
    generation: Generation,
    hint: HintOffer,
}

impl State {
    /// The screen as it first draws: no deck, no card, Search picked.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// [`new`](Self::new), with what Add had filled into the Search filter the client remembered, from [`seeded`](Self::seeded).
    #[must_use]
    pub fn remembering(seeded: Option<Seeded>) -> Self {
        Self {
            seeded,
            ..Self::default()
        }
    }

    /// Readies the model a visit left behind for the next one: the next [`Action::Load`] of the
    /// same deck keeps waiting on the adds, skips, moves and undos still out.
    pub fn come_back(&mut self) {
        let mut waiting = std::mem::take(&mut self.waiting);
        waiting.retain(|(_, pending)| pending.is_write());
        self.left_out = Some((waiting, std::mem::take(&mut self.in_flight)));
        self.hint = HintOffer::default();
    }

    /// The card of the write holding `ticket`, while it is out.
    #[must_use]
    pub fn card_out(&self, ticket: Ticket) -> Option<&Card> {
        let (_, pending) = self.waiting.iter().find(|(t, _)| *t == ticket)?;
        match pending {
            Pending::Add { card, .. }
            | Pending::Skip { card }
            | Pending::Unskip { card }
            | Pending::DeleteUndone { card, .. }
            | Pending::Promote { card, .. }
            | Pending::ClaimAdd { card, .. }
            | Pending::UndoAdd { card, .. }
            | Pending::ClaimPromote { card }
            | Pending::UndoPromote { card, .. } => Some(card),
            Pending::Deck | Pending::Maybeboard | Pending::Search { .. } | Pending::Page { .. } => {
                None
            }
        }
    }

    /// The cards whose add was undone while it is out, which a page that is closing takes back
    /// itself, since the add's answer won't find it. A card added again since isn't one.
    #[must_use]
    pub fn undone_adds_out(&self) -> Vec<Uuid> {
        let mut cards: Vec<Uuid> = self.in_flight.undone().collect();
        cards.sort_unstable();
        cards
    }

    /// The card of printing `card_id` in the Search pile.
    #[must_use]
    pub fn card_dealt(&self, card_id: Uuid) -> Option<&Card> {
        self.stack
            .cards()
            .iter()
            .find(|card| card.scryfall_data.id == card_id)
    }

    /// Applies `action` and returns what the client must do, in order. A pile that runs out says
    /// so on its ghost ([`State::end_spans`]), not with a toast.
    ///
    /// A reply whose request is no longer waiting changes nothing.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        let mut effects = match action {
            Action::Load {
                deck_id,
                filter,
                parked,
            } => self.load(deck_id, filter, parked),
            Action::Deal { deck_id, cards } => self.deal(deck_id, cards),
            // A dealt pile has no search to start over, no other source and no Synergy.
            Action::Filter(_)
            | Action::PickSource { .. }
            | Action::ToggleSynergy
            | Action::Refresh
                if self.feed == Feed::Dealt =>
            {
                Vec::new()
            }
            Action::DeckLoaded { ticket, deck } => self.deck_loaded(ticket, &deck),
            Action::Searched { ticket, page } => self.searched(ticket, page),
            Action::Added { ticket, deck_card } => self.added(ticket, *deck_card),
            Action::Landed { ticket } => self.landed(ticket),
            Action::Taken { ticket, taken } => self.taken(ticket, taken),
            Action::NotSent { ticket } => self.not_sent(ticket),
            Action::Failed { ticket } => self.failed(ticket),
            Action::AlreadyIn { ticket } => self.already_in(ticket),
            Action::Reversed(reversal) => {
                let _settled = self.take_reversal(reversal);
                Vec::new()
            }
            Action::ReversalRefused(reversal) => self.reversal_refused(reversal),
            Action::Gone { ticket } => self.gone(ticket),
            Action::Filter(filter) => {
                let prev = mem::replace(&mut self.filter, filter);
                if self.source == Source::Search
                    && let (Some(deck), Some(seeded)) = (&self.deck, &mut self.seeded)
                {
                    seeded.applied(&prev, &self.filter, &deck.context());
                }
                match self.source {
                    Source::Search => self.fresh_search(),
                    // The maybeboard filters on the device: nothing is searched, and nothing asks
                    // for a filter.
                    Source::Maybeboard => {
                        self.refilter_maybeboard();
                        Vec::new()
                    }
                }
            }
            Action::PickSource { source, remembered } => {
                self.revealing = None;
                self.pick_source(source, remembered)
            }
            Action::ToggleSynergy => {
                let on = !self.filter.synergy();
                self.filter.set_synergy(on);
                // The lit dock button says which, so no toast does.
                vec![Effect::SetFilter(self.filter.clone()), Effect::Rerun]
            }
            Action::Swipe(direction) => {
                self.revealing = None;
                self.swipe(direction)
            }
            Action::Undo => {
                self.revealing = None;
                match self.source {
                    Source::Search => self.undo_search(),
                    Source::Maybeboard => self.undo_maybeboard(),
                }
            }
            Action::SwapPrinting(card) => {
                self.stack.replace_current(*card);
                Vec::new()
            }
            Action::Refresh => self.refresh(),
            Action::TopShown { ticket } => {
                if self.revealing == Some(ticket) {
                    self.revealing = None;
                }
                Vec::new()
            }
            Action::Retry => self.retry(),
            Action::Back => vec![Effect::Navigate(Destination::Previous)],
        };
        effects.extend(self.announce_related());
        quiet_beaten_confirms(&mut effects);
        keep_one(&mut effects, toast_line);
        effects
    }

    /// Starts the visit for `deck_id`, keeping the generation so replies from an earlier visit stay stale. Resumes the parked stack when its filter still matches, else searches.
    fn load(
        &mut self,
        deck_id: Uuid,
        filter: Option<CardQueryBuilder>,
        parked: Option<Box<ParkedStack>>,
    ) -> Vec<Effect> {
        let hint = self.hint;
        let same_deck = self.deck_id.is_none_or(|id| id == deck_id);
        let seeded = self.seeded.take().filter(|_| same_deck && filter.is_some());
        let (waiting, in_flight) = self
            .left_out
            .take()
            .filter(|_| same_deck)
            .unwrap_or_default();
        *self = Self {
            deck_id: Some(deck_id),
            remembered: filter.is_some(),
            seeded,
            filter: filter.unwrap_or_default(),
            hint: HintOffer::Offered,
            generation: self.generation,
            waiting,
            in_flight,
            ..Self::default()
        };
        let mut effects = Vec::new();
        if hint == HintOffer::Waiting {
            effects.push(Effect::OfferHint(OneTimeHint::AddDeckCards));
        }
        let ticket = self.wait(Pending::Deck);
        effects.push(Effect::FetchDeck { ticket, deck_id });
        if let Some(parked) = parked
            && !parked.cards.is_empty()
            && add::normalized(&parked.filter) == add::normalized(&self.filter)
        {
            let ParkedStack {
                cards,
                index,
                history,
                filter,
                exhausted,
            } = *parked;
            self.run.exhausted = exhausted;
            self.last_search = Some(filter);
            self.stack.restore(cards, index, history);
            self.epoch = Some(self.generation.next_ticket());
            effects.push(Effect::StopEnter(Source::Search));
            // The next page a pile parked at its end was waiting for ended with the screen.
            if self.stack.current().is_none() && !self.run.exhausted {
                effects.extend(self.load_more());
            }
            return effects;
        }
        effects.extend(self.fresh_search());
        effects
    }

    /// Deals `cards` as the whole pile, starting a dealt visit for `deck_id` when this is not one already. The generation stays, so replies from an earlier visit stay stale.
    fn deal(&mut self, deck_id: Uuid, cards: Vec<Card>) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.feed != Feed::Dealt || self.deck_id != Some(deck_id) {
            let same_deck = self.deck_id.is_none_or(|id| id == deck_id);
            let (waiting, in_flight) = self
                .left_out
                .take()
                .filter(|_| same_deck)
                .unwrap_or_default();
            *self = Self {
                deck_id: Some(deck_id),
                feed: Feed::Dealt,
                hint: self.hint,
                generation: self.generation,
                waiting,
                in_flight,
                ..Self::default()
            };
            let ticket = self.wait(Pending::Deck);
            effects.push(Effect::FetchDeck { ticket, deck_id });
        }
        let listed: HashSet<Uuid> = cards.iter().map(|card| card.scryfall_data.id).collect();
        self.stack
            .retain_ahead(|card| listed.contains(&card.scryfall_data.id));
        let mut held: HashSet<Uuid> = (self.stack.cards().iter())
            .map(|card| card.scryfall_data.id)
            .collect();
        let new: Vec<Card> = cards
            .into_iter()
            .filter(|card| held.insert(card.scryfall_data.id))
            .collect();
        self.stack.append(new);
        effects
    }

    /// Fills `deck`'s context into the Search filter. Returns whether that moved a remembered filter off what the deck was when it was remembered.
    fn seed_search(&mut self, deck: &AddDeck) -> bool {
        let Some(last) = &self.seeded else {
            deck.seed(&mut self.filter, self.remembered);
            self.seeded = Some(Seeded::first(deck.context()));
            return false;
        };
        let before = self.filter.clone();
        self.seeded = Some(deck.reseed(&mut self.filter, last));
        before != self.filter
    }

    /// Drops the skips from Search's undo, for a deck that changed since: a skipped card may not
    /// suit it. The adds stay, since those cards are in the deck.
    fn forget_skips(&mut self) {
        self.stack
            .retain_swiped(|_, action| !matches!(action, AddAction::Skip));
    }

    /// Takes the cards the deck holds off the rest of the pile, but for one whose add or undo is
    /// still out: its answer settles it. Returns whether that emptied the pile.
    fn drop_held(&mut self) -> bool {
        let Some(deck) = &self.deck else {
            return false;
        };
        let had_card = self.stack.current().is_some();
        let waiting = &self.waiting;
        self.stack.retain_ahead(|card| {
            !deck.holds(card)
                || waiting.iter().any(|(_, pending)| {
                    matches!(
                        pending,
                        Pending::Add { card: out, .. }
                            | Pending::ClaimAdd { card: out, .. }
                            | Pending::UndoAdd { card: out, .. }
                            if out.scryfall_data.id == card.scryfall_data.id
                    )
                })
        });
        had_card && self.stack.current().is_none()
    }

    /// Takes in a fetched deck: the first fills the deck context into the filter and serves an empty stack, or starts the stack over when the deck changed under a remembered filter; a refresh reloads the maybeboard.
    fn deck_loaded(&mut self, ticket: Ticket, deck: &Deck) -> Vec<Effect> {
        match self.take(ticket) {
            // A dealt pile is its list whatever the deck holds: no filter is seeded and no swipe is dropped.
            Some(Pending::Deck) if self.feed == Feed::Dealt => {
                self.failed.deck = false;
                self.deck = Some(AddDeck::from_deck(deck));
                Vec::new()
            }
            Some(Pending::Deck) => {
                self.failed.deck = false;
                let add_deck = AddDeck::from_deck(deck);
                let mut deck_moved = false;
                // Maybe filters the deck's own cards, so the context waits for Search.
                self.seeding = match self.source {
                    Source::Search => {
                        deck_moved = self.seed_search(&add_deck);
                        Seeding::Done
                    }
                    Source::Maybeboard => Seeding::OnReturn,
                };
                // A resumed stack drops the adds taken back elsewhere, such as the deck cards view's Undo.
                // One still out isn't in the deck yet; its answer settles it.
                let waiting = &self.waiting;
                self.stack.retain_swiped(|card, action| match action {
                    AddAction::Skip => true,
                    AddAction::Add | AddAction::Maybe => {
                        add_deck.holds(card)
                            || waiting.iter().any(|(_, pending)| {
                                matches!(pending, Pending::Add { card: out, .. }
                                    if out.scryfall_data.id == card.scryfall_data.id)
                            })
                    }
                });
                if deck_moved {
                    self.forget_skips();
                }
                self.deck = Some(add_deck);
                let emptied = self.drop_held();
                let mut effects = vec![Effect::SetFilter(self.filter.clone())];
                if self.seeding == Seeding::OnReturn
                    || deck_moved
                    || emptied
                    || !self.stack.has_served()
                {
                    effects.push(Effect::Rerun);
                }
                effects
            }
            Some(Pending::Maybeboard) => {
                if let Some(add_deck) = &mut self.deck {
                    add_deck.maybeboard = AddDeck::from_deck(deck).maybeboard;
                }
                self.maybeboard.rewind();
                vec![
                    Effect::StopEnter(Source::Maybeboard),
                    Effect::Rerun,
                    quick(ToastKind::Info, MAYBEBOARD_REFRESHED),
                ]
            }
            _ => Vec::new(),
        }
    }

    /// Starts a new stack from the top with the live filter, the swiped cards kept behind it for undo. On Search, once the deck is in, a filter Add would not serve asks for one instead.
    fn fresh_search(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let ticket = self.generation.next_ticket();
        self.epoch = Some(ticket);
        self.revealing = None;
        self.run.searching = false;
        self.failed.search = false;
        self.failed.page = false;
        self.stack.clear_ahead();
        self.last_search = None;
        self.run.exhausted = false;
        self.ask = Ask::Nothing;
        let mut effects = vec![Effect::StopEnter(Source::Search), Effect::EaseImages];
        // Until the deck is in, a remembered filter is judged by the deck it was remembered from.
        let context = match &self.deck {
            Some(add_deck) => Some(add_deck.context()),
            None => self.seeded.as_ref().map(|seeded| seeded.context.clone()),
        };
        if self.source == Source::Search
            && context.is_some_and(|context| !context.serves(&self.filter))
        {
            if self.deck.is_some() {
                self.ask = Ask::Filter;
            }
            return effects;
        }
        let Ok(query) = add::normalized(&self.filter).build() else {
            // Nothing to search on, as with no deck format and no filter:
            // once the deck is in, the ghost says so, with no toast to repeat it.
            if self.deck.is_some() {
                self.ask = Ask::Filter;
            }
            return effects;
        };
        self.run.searching = true;
        self.waiting.push((
            ticket,
            Pending::Search {
                snapshot: Box::new(self.filter.clone()),
                refresh: false,
            },
        ));
        effects.push(Effect::Search {
            ticket,
            deck_id,
            query,
        });
        effects
    }

    /// The deck's format, once the deck is in.
    fn deck_format(&self) -> Option<Format> {
        self.deck.as_ref().and_then(|deck| deck.format)
    }

    /// Takes in a page: a search's starts the stack, a load-more's tops it up.
    fn searched(&mut self, ticket: Ticket, page: HttpDeckCardSearch) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        match self.take(ticket) {
            Some(Pending::Search { snapshot, refresh }) => {
                if self.epoch != Some(ticket) {
                    return Vec::new();
                }
                // Only a search that asked for synergy can be waiting on it.
                let warned = self.warm(snapshot.synergy() && !page.synergy_applied);
                self.related = add::related_ids(&page);
                self.related_announced = false;
                let served: Vec<Card> = page.cards.into_iter().filter(|c| !self.holds(c)).collect();
                let mut effects = Vec::new();
                // A refresh shows in the stack itself, so only an empty search explains itself.
                if !refresh && served.is_empty() {
                    let synergy = snapshot.synergy();
                    // The ghost card says No cards match, so no toast repeats it.
                    effects.push(Effect::PileEnd {
                        deck_id,
                        kind: PileEndKind::Empty,
                        synergy,
                    });
                }
                self.stack.replace_ahead(served);
                // The ghost stays over the new pile until its top card is on screen.
                self.revealing = self.stack.current().map(|_| ticket);
                self.last_search = Some(*snapshot);
                self.run.searching = false;
                effects.extend(warned);
                effects
            }
            Some(Pending::Page { epoch, synergy }) => {
                self.run.loading_more = false;
                if self.epoch != Some(epoch) {
                    return Vec::new();
                }
                let warned = self.warm(synergy && !page.synergy_applied);
                self.related.extend(add::related_ids(&page));
                let stacked: HashSet<Uuid> = self
                    .stack
                    .cards()
                    .iter()
                    .map(|c| c.card_profile.scryfall_data_id)
                    .collect();
                let fresh: Vec<Card> = page
                    .cards
                    .into_iter()
                    .filter(|c| {
                        !stacked.contains(&c.card_profile.scryfall_data_id) && !self.holds(c)
                    })
                    .collect();
                let mut effects = Vec::new();
                if fresh.is_empty() {
                    self.run.exhausted = true;
                    effects.push(Effect::PileEnd {
                        deck_id,
                        kind: PileEndKind::Empty,
                        synergy,
                    });
                } else {
                    self.stack.append(fresh);
                }
                effects.extend(warned);
                effects
            }
            _ => Vec::new(),
        }
    }

    /// Notes whether synergy is warming, with a toast when it starts.
    fn warm(&mut self, warming: bool) -> Option<Effect> {
        let started = warming && !self.warming;
        self.warming = warming;
        started.then(|| Effect::Toast(Toast::normal(ToastKind::Info, SYNERGY_WARMING)))
    }

    /// Settles an add: one undone in flight is deleted now, else the deck holds it and the undo log records it.
    fn added(&mut self, ticket: Ticket, deck_card: DeckCard) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(Pending::Add {
            card, board, held, ..
        }) = self.take(ticket)
        else {
            return Vec::new();
        };
        let card_id = card.scryfall_data.id;
        if self.in_flight.finish(card_id) == AddOutcome::Undo {
            // The card's writes go in order, so an add made again since goes before this delete.
            for (_, pending) in &mut self.waiting {
                if let Pending::Add {
                    card: out,
                    ahead_of_delete,
                    ..
                } = pending
                    && out.scryfall_data.id == card_id
                {
                    *ahead_of_delete = true;
                }
            }
            // Only its answer is waited on, and that finds it by card.
            let _ticket = self.wait(Pending::DeleteUndone {
                card,
                board,
                deck_card: Box::new(deck_card),
            });
            return vec![Effect::DeleteUndoneAdd { deck_id, card_id }];
        }
        let card_name = card.scryfall_data.name.clone();
        if let Some(add_deck) = &mut self.deck {
            if let Some(oracle_id) = card.scryfall_data.oracle_id {
                add_deck.in_deck.insert(oracle_id);
            }
            if board.is_maybeboard() {
                add_deck.maybeboard.push(DeckEntry {
                    card: *card,
                    deck_card,
                });
            }
        }
        std::iter::once(Effect::RecordUndo {
            deck_id,
            action: UndoAction::Added { card_id, card_name },
        })
        .chain(held.into_iter().map(Effect::Toast))
        .collect()
    }

    /// Puts `card` back on the maybeboard this screen keeps of the deck, off the deck and out of its count.
    fn back_on_maybeboard(&mut self, card: Card) {
        if let Some(add_deck) = &mut self.deck {
            if let Some(oracle_id) = card.scryfall_data.oracle_id {
                add_deck.in_deck.remove(&oracle_id);
            }
            add_deck.count_move_out(card);
        }
    }

    /// Settles a request that went through with no body.
    fn landed(&mut self, ticket: Ticket) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        match self.take(ticket) {
            Some(Pending::Promote {
                card,
                undone: None,
                held,
            }) => std::iter::once(Effect::RecordUndo {
                deck_id,
                action: UndoAction::MovedBoard {
                    card_id: card.scryfall_data.id,
                    card_name: card.scryfall_data.name,
                    from: Board::Maybeboard,
                    starred: None,
                },
            })
            .chain(held.into_iter().map(Effect::Toast))
            .collect(),
            // Undone while it was out: the move stood, so the one move back goes now, and
            // nothing is logged for an undo already made.
            Some(Pending::Promote {
                undone: Some(card), ..
            }) => {
                let card_id = card.scryfall_data.id;
                let taken = Some(UndoAction::MovedBoard {
                    card_id,
                    card_name: card.scryfall_data.name.clone(),
                    from: Board::Maybeboard,
                    starred: None,
                });
                let ticket = self.wait(Pending::UndoPromote { card, taken });
                vec![Effect::UndoPromote {
                    ticket,
                    deck_id,
                    card_id,
                }]
            }
            Some(Pending::UndoAdd { card, board, .. }) => {
                let card_id = card.scryfall_data.id;
                if let Some(add_deck) = &mut self.deck
                    && let Some(oracle_id) = card.scryfall_data.oracle_id
                {
                    add_deck.in_deck.remove(&oracle_id);
                }
                if board.is_maybeboard() {
                    if let Some(add_deck) = &mut self.deck {
                        let before = add_deck.maybeboard.len();
                        add_deck
                            .maybeboard
                            .retain(|e| e.card.scryfall_data.id != card_id);
                        // Promoted since: the delete took it off the main deck.
                        if add_deck.maybeboard.len() == before {
                            add_deck.count_out(&card);
                        }
                    }
                    // Off the deck, its move there is no longer the maybeboard pile's to undo.
                    self.drop_promote(card_id);
                    vec![confirm(ToastKind::Success, UNDID_MAYBEBOARD)]
                } else {
                    self.rewind_counts(&card);
                    vec![confirm(ToastKind::Success, UNDID_ADD)]
                }
            }
            Some(Pending::UndoPromote { card, .. }) => {
                self.back_on_maybeboard(*card);
                vec![confirm(ToastKind::Success, UNDID_MOVE_TO_MAINBOARD)]
            }
            _ => Vec::new(),
        }
    }

    /// Goes on with an undo once the client has taken its log entry. With no entry and the change already reversed, the deck cards view's Undo got there first and nothing is sent.
    fn taken(&mut self, ticket: Ticket, taken: Option<UndoAction>) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        match self.take(ticket) {
            Some(Pending::ClaimAdd { card, board }) => {
                if taken.is_none() && !self.holds(&card) {
                    return vec![confirm(ToastKind::Success, undid_add(board))];
                }
                let card_id = card.scryfall_data.id;
                let ticket = self.wait(Pending::UndoAdd { card, board, taken });
                vec![Effect::UndoAdd {
                    ticket,
                    deck_id,
                    card_id,
                    board,
                }]
            }
            Some(Pending::ClaimPromote { card }) => {
                let card_id = card.scryfall_data.id;
                let back = self.deck.as_ref().is_some_and(|d| {
                    d.maybeboard
                        .iter()
                        .any(|e| e.card.scryfall_data.id == card_id)
                });
                if taken.is_none() && back {
                    return vec![
                        Effect::StopEnter(Source::Maybeboard),
                        quick(ToastKind::Info, ALREADY_CHANGED),
                    ];
                }
                self.maybeboard.insert_current((*card).clone());
                let ticket = self.wait(Pending::UndoPromote { card, taken });
                vec![Effect::UndoPromote {
                    ticket,
                    deck_id,
                    card_id,
                }]
            }
            _ => Vec::new(),
        }
    }

    /// Settles an undo whose call never went out: a Search undo steps forward again, and the taken entry goes back on the log.
    fn not_sent(&mut self, ticket: Ticket) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        match self.take(ticket) {
            Some(Pending::UndoAdd { card, board, taken }) => {
                self.undo_refused(deck_id, *card, swiped_to(board), taken)
            }
            Some(Pending::UndoPromote { card, taken }) => {
                self.undo_promote_refused(deck_id, card, taken)
            }
            Some(other) => {
                self.waiting.push((ticket, other));
                self.failed(ticket)
            }
            None => Vec::new(),
        }
    }

    /// Settles a failed request.
    fn gone(&mut self, ticket: Ticket) -> Vec<Effect> {
        let mut effects = self.failed(ticket);
        effects.push(Effect::Replace(Destination::DeckList));
        effects
    }

    /// Drops an add of `card_id` from the swipes. Returns whether there was one.
    fn drop_add(&mut self, card_id: Uuid) -> bool {
        let mut dropped = false;
        self.stack.retain_swiped(|swiped, action| {
            let failed = !dropped
                && swiped.scryfall_data.id == card_id
                && matches!(action, AddAction::Add | AddAction::Maybe);
            dropped |= failed;
            !failed
        });
        dropped
    }

    /// Settles an add the server refused because the deck holds the card: it leaves the pile,
    /// it is counted once, and there is nothing of this visit's to undo. A card whose delete is on
    /// its way won't be there for long, so its add settles as any refused one does.
    fn already_in(&mut self, ticket: Ticket) -> Vec<Effect> {
        let leaving = self.waiting.iter().any(|(at, pending)| {
            *at == ticket
                && matches!(
                    pending,
                    Pending::Add {
                        ahead_of_delete: true,
                        ..
                    }
                )
        });
        if leaving {
            return self.failed(ticket);
        }
        let Some(Pending::Add {
            card,
            board,
            standing,
            ..
        }) = self.take(ticket)
        else {
            return Vec::new();
        };
        if let Some(standing) = standing {
            return self.stands(*card, board, standing);
        }
        let card_id = card.scryfall_data.id;
        let undone = self.in_flight.finish(card_id) == AddOutcome::Undo;
        if let (Some(deck), Some(oracle_id)) = (&mut self.deck, card.scryfall_data.oracle_id) {
            deck.in_deck.insert(oracle_id);
        }
        if !board.is_maybeboard()
            && let Some(deck) = &mut self.deck
        {
            deck.count_held(*card);
        }
        let mut effects = Vec::new();
        let emptied = if undone {
            // The undo put it back on the pile.
            self.drop_held()
        } else {
            let dropped = self.drop_add(card_id);
            effects.push(Effect::Quiet(Toast::quick(ToastKind::Error, NOT_ADDED)));
            dropped && !self.stack.has_served() && !self.run.searching
        };
        if emptied {
            effects.push(Effect::Rerun);
        }
        effects
    }

    /// Settles an add of `card` to `board` that made nothing, when an earlier add of it is still on
    /// `standing`: one copy counts, and its swipe is there to undo.
    fn stands(&mut self, card: Card, board: Board, standing: Board) -> Vec<Effect> {
        let card_id = card.scryfall_data.id;
        let undone = self.in_flight.finish(card_id) == AddOutcome::Undo;
        if let Some(deck) = &mut self.deck {
            deck.count_held(card.clone());
        }
        let moved = board != standing;
        if moved {
            self.drop_add(card_id);
        }
        self.stack.put_back_swipe(card, swiped_to(standing));
        if moved && !undone {
            vec![Effect::Quiet(Toast::quick(ToastKind::Error, NOT_ADDED))]
        } else {
            Vec::new()
        }
    }

    fn failed(&mut self, ticket: Ticket) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        match self.take(ticket) {
            Some(Pending::Deck) => {
                self.failed.deck = true;
                Vec::new()
            }
            Some(Pending::Search { .. }) => {
                if self.epoch == Some(ticket) {
                    self.run.searching = false;
                    self.failed.search = true;
                }
                Vec::new()
            }
            Some(Pending::Page { epoch, .. }) => {
                self.run.loading_more = false;
                if self.epoch == Some(epoch) {
                    self.failed.page = !self.run.exhausted;
                }
                Vec::new()
            }
            Some(Pending::Add {
                card,
                board,
                standing: Some(standing),
                ..
            }) => self.stands(*card, board, standing),
            Some(Pending::Add { card, board, .. }) => {
                let card_id = card.scryfall_data.id;
                // Undone while it was out: the undo already took the swipe and its counts back.
                if self.in_flight.finish(card_id) == AddOutcome::Undo {
                    return Vec::new();
                }
                if !board.is_maybeboard() {
                    self.rewind_counts(&card);
                }
                // The card comes back on top, for another try.
                if self.drop_add(card_id) {
                    self.stack.insert_current(*card);
                }
                vec![Effect::Quiet(Toast::quick(ToastKind::Error, NOT_ADDED))]
            }
            Some(Pending::Skip { card }) => {
                let card_id = card.scryfall_data.id;
                let mut dropped = false;
                self.stack.retain_swiped(|swiped, action| {
                    let failed = !dropped
                        && swiped.scryfall_data.id == card_id
                        && matches!(action, AddAction::Skip);
                    dropped |= failed;
                    !failed
                });
                // The card comes back on top, as a failed add's does. Undone while it was out, it
                // is back already and nothing is said.
                if !dropped {
                    // No skip was made, so a refused delete of it puts none back.
                    if let Some(oracle_id) = card.scryfall_data.oracle_id {
                        let _moot = self.take_reversal(Reversal::Skip(oracle_id));
                    }
                    return Vec::new();
                }
                self.stack.insert_current(*card);
                vec![Effect::Quiet(Toast::quick(ToastKind::Error, NOT_SKIPPED))]
            }
            Some(Pending::Promote {
                undone: Some(card), ..
            }) => self.undone_promote_refused(*card),
            // The move never happened: the swipe leaves the history and the card comes back on
            // top, for another try, unless a Refresh already dealt it.
            Some(Pending::Promote {
                card, undone: None, ..
            }) => {
                let card_id = card.scryfall_data.id;
                self.drop_promote(card_id);
                let dealt = self
                    .maybeboard
                    .cards()
                    .iter()
                    .any(|c| c.scryfall_data.id == card_id);
                if !dealt {
                    self.maybeboard.insert_current((*card).clone());
                }
                self.back_on_maybeboard(*card);
                vec![Effect::Quiet(Toast::quick(ToastKind::Error, NOT_ADDED))]
            }
            Some(Pending::UndoAdd { card, board, taken }) => {
                self.undo_refused(deck_id, *card, swiped_to(board), taken)
            }
            Some(Pending::UndoPromote { card, taken }) => {
                self.undo_promote_refused(deck_id, card, taken)
            }
            _ => Vec::new(),
        }
    }

    /// Settles a refused undo of a Search swipe: the change stands, so the swipe goes back behind
    /// the pile, for another Undo, and its entry back on the log. A card swiped again since keeps
    /// its newer swipe, and the add that made it learns the deck holds the card.
    fn undo_refused(
        &mut self,
        deck_id: Uuid,
        card: Card,
        action: AddAction,
        taken: Option<UndoAction>,
    ) -> Vec<Effect> {
        let on = match action {
            AddAction::Add => Some(Board::Deck),
            AddAction::Maybe => Some(Board::Maybeboard),
            AddAction::Skip => None,
        };
        if on.is_some() {
            for (_, pending) in &mut self.waiting {
                if let Pending::Add {
                    card: out,
                    ahead_of_delete,
                    standing,
                    ..
                } = pending
                    && out.scryfall_data.id == card.scryfall_data.id
                {
                    *ahead_of_delete = false;
                    *standing = on;
                }
            }
        }
        // An add made again since counted a second copy.
        if on == Some(Board::Deck)
            && let Some(deck) = &mut self.deck
        {
            deck.count_held(card.clone());
        }
        self.stack.put_back_swipe(card, action);
        let mut effects = vec![Effect::StopEnter(Source::Search)];
        effects.extend(taken.map(|action| Effect::RecordUndo { deck_id, action }));
        effects
    }

    /// Settles a refused undo of a move to the deck, as [`undo_refused`](Self::undo_refused) does
    /// for Search: the card leaves the maybeboard pile again.
    fn undo_promote_refused(
        &mut self,
        deck_id: Uuid,
        card: Box<Card>,
        taken: Option<UndoAction>,
    ) -> Vec<Effect> {
        self.maybeboard.drop_card(card.scryfall_data.id);
        // Moved again since, it still has the one swipe.
        self.drop_promote(card.scryfall_data.id);
        self.maybeboard.record(MaybeboardAction::Promote { card });
        let mut effects = vec![Effect::StopEnter(Source::Maybeboard)];
        effects.extend(taken.map(|action| Effect::RecordUndo { deck_id, action }));
        effects
    }

    /// Takes the oldest request `reversal` answers off the waiting list; a card's writes answer in
    /// the order they were made.
    fn take_reversal(&mut self, reversal: Reversal) -> Option<Pending> {
        let at = self
            .waiting
            .iter()
            .position(|(_, pending)| match (pending, reversal) {
                (Pending::Unskip { card }, Reversal::Skip(oracle_id)) => {
                    card.scryfall_data.oracle_id == Some(oracle_id)
                }
                (Pending::DeleteUndone { card, .. }, Reversal::Add(card_id)) => {
                    card.scryfall_data.id == card_id
                }
                _ => false,
            })?;
        Some(self.waiting.remove(at).1)
    }

    /// Settles a refused delete of a skip, or of an add undone while it was out: the server still
    /// has the change, so the swipe, the counts and the log do too.
    fn reversal_refused(&mut self, reversal: Reversal) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        match self.take_reversal(reversal) {
            Some(Pending::Unskip { card }) => {
                self.undo_refused(deck_id, *card, AddAction::Skip, None)
            }
            Some(Pending::DeleteUndone {
                card,
                board,
                deck_card,
            }) => {
                if let Some(add_deck) = &mut self.deck {
                    if let Some(oracle_id) = card.scryfall_data.oracle_id {
                        add_deck.in_deck.insert(oracle_id);
                    }
                    let card_id = card.scryfall_data.id;
                    let pile = if board.is_maybeboard() {
                        &mut add_deck.maybeboard
                    } else {
                        &mut add_deck.main
                    };
                    // An add made again since, or a fresh deck, has counted it already.
                    if pile.iter().all(|e| e.card.scryfall_data.id != card_id) {
                        pile.push(DeckEntry {
                            card: (*card).clone(),
                            deck_card: *deck_card,
                        });
                    }
                }
                let taken = Some(UndoAction::Added {
                    card_id: card.scryfall_data.id,
                    card_name: card.scryfall_data.name.clone(),
                });
                self.undo_refused(deck_id, *card, swiped_to(board), taken)
            }
            _ => Vec::new(),
        }
    }

    /// Drops the move of the card `card_id` to the deck from the maybeboard pile's history.
    fn drop_promote(&mut self, card_id: Uuid) {
        self.maybeboard.retain_history(|action| {
            !matches!(action, MaybeboardAction::Promote { card } if card.scryfall_data.id == card_id)
        });
    }

    /// Settles a refused move of `card` to the deck, undone while it was out. The card is on the
    /// maybeboard still, where the undo already shows it, so nothing is sent. The chip says so,
    /// unless the card has been swiped to the deck again since.
    fn undone_promote_refused(&mut self, card: Card) -> Vec<Effect> {
        let card_id = card.scryfall_data.id;
        let again = self.waiting.iter().any(|(_, pending)| {
            matches!(pending, Pending::Promote { card, .. } if card.scryfall_data.id == card_id)
        });
        self.back_on_maybeboard(card);
        if again {
            return Vec::new();
        }
        vec![Effect::Quiet(Toast::quick(ToastKind::Error, NOT_ADDED))]
    }

    /// Switches source: remembers the leaving filter and takes the entering one, or its default. Each pile keeps its swipes for undo.
    fn pick_source(&mut self, source: Source, remembered: Option<CardQueryBuilder>) -> Vec<Effect> {
        if source == self.source {
            return Vec::new();
        }
        let leaving = mem::take(&mut self.filter);
        if self.source == Source::Maybeboard {
            self.left_maybeboard = Some(leaving.clone());
        }
        self.filter = match source {
            Source::Search => remembered.unwrap_or_else(|| self.context().fresh_search()),
            Source::Maybeboard => remembered.unwrap_or_default(),
        };
        if source == Source::Search
            && mem::take(&mut self.seeding) == Seeding::OnReturn
            && let Some(deck) = self.deck.take()
        {
            if self.seed_search(&deck) {
                self.forget_skips();
            }
            self.deck = Some(deck);
        }
        let effects = vec![
            Effect::ParkFilter {
                source: self.source,
                filter: leaving,
            },
            Effect::SetFilter(self.filter.clone()),
            Effect::StopEnter(Source::Maybeboard),
            Effect::Rerun,
        ];
        self.source = source;
        effects
    }

    /// Builds the maybeboard stack from the deck's maybeboard, then the filter and its sort, from the first card, or from where the pile was left when the user comes back to it from Search. The swipes stay for undo.
    fn refilter_maybeboard(&mut self) {
        let cards: Vec<Card> = self
            .deck
            .as_ref()
            .map_or_default(|d| d.maybeboard.iter().map(|e| e.card.clone()).collect());
        let matching: Vec<Card> = if self.filter.is_empty() {
            cards
        } else {
            match self.filter.build_owned_criteria() {
                Ok(criteria) => Cards::from(cards).matching(&criteria).into(),
                Err(_) => cards,
            }
        };
        let sorted: Vec<Card> = Cards::from(matching)
            .sorted(self.filter.sort(), self.filter.direction())
            .into();
        let left = self.left_maybeboard.take();
        if left.as_ref() == Some(&self.filter) {
            self.maybeboard.renew(sorted);
        } else {
            self.maybeboard.replace(sorted);
        }
    }

    /// Commits the top card's exit to `side`.
    fn swipe(&mut self, side: Direction) -> Vec<Effect> {
        if self.feed == Feed::Dealt {
            return match side {
                Direction::Left => self.pass(),
                Direction::Right => self.add(Board::Deck),
                // A dealt pile takes no up swipe (see [`State::takes_up`]).
                Direction::Up => Vec::new(),
            };
        }
        match (self.source, side) {
            (Source::Search, Direction::Left) => self.skip(),
            (Source::Search, Direction::Right) => self.add(Board::Deck),
            (Source::Search, Direction::Up) => self.add(Board::Maybeboard),
            (Source::Maybeboard, Direction::Left) => {
                if self.maybeboard.current_wrapping().is_none() {
                    return Vec::new();
                }
                self.maybeboard.record(MaybeboardAction::Skip);
                self.maybeboard.advance_wrapping();
                vec![confirm(ToastKind::Info, SKIPPED)]
            }
            (Source::Maybeboard, Direction::Right) => self.promote(),
            // The maybeboard pile takes no up swipe (see [`State::takes_up`]): its cards are on the
            // maybeboard already.
            (Source::Maybeboard, Direction::Up) => Vec::new(),
        }
    }

    /// Skips the Search card on top for a week.
    fn skip(&mut self) -> Vec<Effect> {
        let (Some(deck_id), Some(card)) = (self.deck_id, self.stack.current().cloned()) else {
            return Vec::new();
        };
        let mut effects = Vec::new();
        if let Some(oracle_id) = card.scryfall_data.oracle_id {
            let card_name = card.scryfall_data.name.clone();
            let ticket = self.wait(Pending::Skip {
                card: Box::new(card),
            });
            effects.push(Effect::SkipCard {
                ticket,
                deck_id,
                oracle_id,
                card_name,
            });
        }
        self.stack.record(AddAction::Skip);
        effects.push(confirm(ToastKind::Info, SKIPPED));
        effects.extend(self.advance());
        effects
    }

    /// Moves past the dealt card on top, writing no skip to the deck.
    fn pass(&mut self) -> Vec<Effect> {
        if self.stack.current().is_none() {
            return Vec::new();
        }
        self.stack.record(AddAction::Skip);
        let mut effects = vec![confirm(ToastKind::Info, SKIPPED)];
        effects.extend(self.advance());
        effects
    }

    /// Adds the Search card on top to `board`, counting a main board add toward the land target and the budget.
    fn add(&mut self, board: Board) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(card) = self.stack.current().cloned() else {
            return Vec::new();
        };
        self.stack.record(if board.is_maybeboard() {
            AddAction::Maybe
        } else {
            AddAction::Add
        });
        self.in_flight.begin(card.scryfall_data.id);
        let (full, crossed) = if board.is_maybeboard() {
            (None, Vec::new())
        } else {
            self.counting(|deck| deck.count_in(card.clone()))
        };
        let (held, now) = held_and_now(full, crossed);
        let quiet = !held.is_empty();
        let ticket = self.wait(Pending::Add {
            card: Box::new(card.clone()),
            board,
            held,
            ahead_of_delete: false,
            standing: None,
        });
        let mut effects = vec![Effect::AddCard {
            ticket,
            deck_id,
            card: Box::new(card.clone()),
            board,
        }];
        let said = if board.is_maybeboard() {
            Toast::quick(ToastKind::Info, ADDED_TO_MAYBEBOARD)
        } else {
            Toast::quick(ToastKind::Success, ADDED_TO_DECK)
        };
        effects.push(if quiet {
            Effect::Quiet(said)
        } else {
            Effect::Confirm(said)
        });
        effects.extend(now.into_iter().map(Effect::Toast));
        effects.extend(self.advance());
        effects
    }

    /// Puts a card on the main board with `put`, which returns the deck full warning, and returns that toast and the land target and budget toasts it crossed. The price only runs with a budget set.
    fn counting(
        &mut self,
        put: impl FnOnce(&mut AddDeck) -> Option<(Level, String)>,
    ) -> (Option<Toast>, Vec<Toast>) {
        let Some(add_deck) = &mut self.deck else {
            return (None, Vec::new());
        };
        let (lands, price) = (add_deck.land_count(), add_deck.total_price());
        let full = put(add_deck).map(|(level, text)| Toast::normal(kind_of(level), text));
        let mut signals = Vec::new();
        signals.extend(deck_signals::land_crossing(
            add_deck.land_target,
            lands,
            add_deck.land_count(),
            Crossing::Up,
        ));
        if add_deck.budget.is_some_and(|b| b > 0.0) {
            signals.extend(deck_signals::budget_crossing(
                add_deck.budget,
                add_deck.currency,
                price,
                add_deck.total_price(),
            ));
        }
        let crossed = signals
            .into_iter()
            .map(|(level, text)| Toast::normal(kind_of(level), text))
            .collect();
        (full, crossed)
    }

    /// Lowers the card count, the land count and the running price for an undone main board add.
    fn rewind_counts(&mut self, card: &Card) {
        if let Some(add_deck) = &mut self.deck {
            add_deck.count_out(card);
        }
    }

    /// Moves the Search cursor past the committed card, warning near the cap or fetching the next page.
    fn advance(&mut self) -> Vec<Effect> {
        let total = self.stack.len();
        // A dealt pile ends at its last card: there is no page to fetch and no cap to near.
        if !self.stack.advance() || self.feed == Feed::Dealt {
            return Vec::new();
        }
        let mut effects = Vec::new();
        if (CARDS_WARNING_THRESHOLD..MAX_CARDS_IN_STACK).contains(&total)
            && total.is_multiple_of(STACK_WARNING_EVERY)
        {
            effects.push(quick(ToastKind::Info, STACK_LIMIT_NEAR));
        }
        let index = self.stack.index();
        let spent = index >= total && self.run.exhausted;
        if !spent
            && total > 0
            && index
                .checked_add(1)
                .is_some_and(|seen| seen >= total.saturating_sub(timing::LOAD_MORE_AT))
        {
            effects.extend(self.load_more());
        }
        effects
    }

    /// Fetches the next page, unless the stack is at its cap or a page is already on its way.
    fn load_more(&mut self) -> Vec<Effect> {
        let (Some(deck_id), Some(epoch)) = (self.deck_id, self.epoch) else {
            return Vec::new();
        };
        if self.stack.len() >= MAX_CARDS_IN_STACK {
            return vec![Effect::Toast(Toast::normal(
                ToastKind::Warning,
                STACK_LIMIT_REACHED,
            ))];
        }
        if self.run.loading_more {
            return Vec::new();
        }
        let normalized = add::normalized(&self.filter);
        let Ok(query) = normalized.build() else {
            return Vec::new();
        };
        self.run.loading_more = true;
        self.failed.page = false;
        let ticket = self.wait(Pending::Page {
            epoch,
            synergy: normalized.synergy(),
        });
        vec![Effect::LoadMore {
            ticket,
            deck_id,
            query,
        }]
    }

    /// Moves the maybeboard card on top to the deck, dropping it from the stack and the maybeboard at once.
    fn promote(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(card) = self.maybeboard.current_wrapping().cloned() else {
            return Vec::new();
        };
        let card_id = card.scryfall_data.id;
        let (full, crossed) = self.counting(|deck| deck.count_move_in(&card));
        if let Some(add_deck) = &mut self.deck
            && let Some(oracle_id) = card.scryfall_data.oracle_id
        {
            add_deck.in_deck.insert(oracle_id);
        }
        let card = Box::new(card);
        self.maybeboard
            .record(MaybeboardAction::Promote { card: card.clone() });
        self.maybeboard.remove_current_wrapping();
        let (held, now) = held_and_now(full, crossed);
        let quiet = !held.is_empty();
        let ticket = self.wait(Pending::Promote {
            card,
            undone: None,
            held,
        });
        let said =
            Toast::quick(ToastKind::Success, MOVED_TO_MAINBOARD).with_chip(MOVED_TO_MAINBOARD_CHIP);
        let mut effects = vec![
            Effect::PromoteCard {
                ticket,
                deck_id,
                card_id,
            },
            // A move that fills the deck says so once it lands, in place of its confirmation.
            if quiet {
                Effect::Quiet(said)
            } else {
                Effect::Confirm(said)
            },
        ];
        effects.extend(now.into_iter().map(Effect::Toast));
        effects
    }

    /// Undoes the newest Search swipe: steps back onto its card, then reverses it. An add still in flight is parked for its reply to delete; a landed one first asks the client for its undo log entry.
    fn undo_search(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(action) = self.stack.pop_action() else {
            return vec![Effect::Toast(Toast::normal(
                ToastKind::Info,
                NOTHING_TO_UNDO,
            ))];
        };
        if !self.stack.step_back(&action) {
            self.stack.record(action);
            return vec![Effect::Toast(Toast::normal(
                ToastKind::Warning,
                NO_PREVIOUS_CARD,
            ))];
        }
        let Some(card) = self.stack.current().cloned() else {
            self.stack.unwind_undo(action);
            return vec![Effect::StopEnter(Source::Search)];
        };
        let mut effects = vec![Effect::Enter {
            pile: Source::Search,
            from: action.exited(),
        }];
        let board = match action {
            AddAction::Skip => {
                // A pass on a dealt pile wrote no skip to take back.
                if self.feed != Feed::Dealt
                    && let Some(oracle_id) = card.scryfall_data.oracle_id
                {
                    // Only its answer is waited on, and that finds it by card.
                    let _ticket = self.wait(Pending::Unskip {
                        card: Box::new(card),
                    });
                    effects.push(Effect::UnskipCard { deck_id, oracle_id });
                }
                effects.push(confirm(ToastKind::Info, UNDID_SKIP));
                return effects;
            }
            AddAction::Add => Board::Deck,
            AddAction::Maybe => Board::Maybeboard,
        };
        let card_id = card.scryfall_data.id;
        if self.in_flight.undo(card_id) {
            if !board.is_maybeboard() {
                self.rewind_counts(&card);
            }
            effects.push(confirm(ToastKind::Success, undid_add(board)));
            return effects;
        }
        let ticket = self.wait(Pending::ClaimAdd {
            card: Box::new(card),
            board,
        });
        effects.push(Effect::TakeUndo {
            ticket,
            deck_id,
            claim: UndoClaim::Added { card_id },
        });
        effects
    }

    /// Undoes the newest maybeboard swipe: a skip steps back at once; a move to the deck first asks the client for its undo log entry.
    fn undo_maybeboard(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(action) = self.maybeboard.pop_action() else {
            return vec![Effect::Toast(Toast::normal(
                ToastKind::Info,
                NOTHING_TO_UNDO,
            ))];
        };
        let enter = Effect::Enter {
            pile: Source::Maybeboard,
            from: action.exited(),
        };
        match action {
            MaybeboardAction::Skip => {
                if !self.maybeboard.retreat_wrapping() {
                    return vec![enter, Effect::StopEnter(Source::Maybeboard)];
                }
                vec![enter, confirm(ToastKind::Info, UNDID_SKIP)]
            }
            MaybeboardAction::Promote { card } => {
                let card_id = card.scryfall_data.id;
                // Its move is still out: the card comes back now, and the move's answer
                // moves it back on the server, once, or finds nothing to undo.
                if let Some(undone) = self.waiting.iter_mut().find_map(|(_, pending)| {
                    if let Pending::Promote {
                        card: out,
                        undone: undone @ None,
                        ..
                    } = pending
                        && out.scryfall_data.id == card_id
                    {
                        Some(undone)
                    } else {
                        None
                    }
                }) {
                    *undone = Some(card.clone());
                    self.maybeboard.insert_current(*card);
                    return vec![enter];
                }
                let ticket = self.wait(Pending::ClaimPromote { card });
                vec![
                    enter,
                    Effect::TakeUndo {
                        ticket,
                        deck_id,
                        claim: UndoClaim::MovedBoard {
                            card_id,
                            from: Board::Maybeboard,
                        },
                    },
                ]
            }
        }
    }

    /// Fetches the deck again if its first fetch failed, searches again if the search from the top failed, and asks for the next page again if it failed. The deck's reply reruns the search itself when the stack is empty.
    fn retry(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let mut effects = Vec::new();
        if self.failed.deck {
            self.failed.deck = false;
            let ticket = self.wait(Pending::Deck);
            effects.push(Effect::FetchDeck { ticket, deck_id });
        }
        if self.failed.search {
            effects.extend(self.fresh_search());
        }
        if self.failed.page {
            effects.extend(self.load_more());
        }
        effects
    }

    /// Whether the pile shows [`Self::load_failure`] with a Retry in place of its ghost.
    #[must_use]
    pub fn load_failed(&self) -> bool {
        self.load_failure().is_some()
    }

    /// The line the live pile shows with a Retry when it has no card and none is coming: [`LOAD_FAILED`] when Search's search from the top failed or its next page did past the last card, or [`deck_cards::LOAD_FAILED`] when only the deck did, which holds Maybe's cards and the filter Search starts from.
    #[must_use]
    pub fn load_failure(&self) -> Option<&'static str> {
        if self.ends_on_failure() {
            return Some(LOAD_FAILED);
        }
        let nothing_coming = match self.source {
            Source::Search => !self.stack.has_served() && !self.run.searching,
            Source::Maybeboard => self.maybeboard.is_empty(),
        };
        if !nothing_coming {
            return None;
        }
        if self.source == Source::Search && self.failed.search {
            return Some(LOAD_FAILED);
        }
        self.deck_failed().then_some(deck_cards::LOAD_FAILED)
    }

    /// Whether Search is past its last card because the next page failed.
    fn ends_on_failure(&self) -> bool {
        self.source == Source::Search
            && self.failed.page
            && !self.run.searching
            && self.stack.has_served()
            && self.stack.current().is_none()
    }

    /// Whether the deck failed to load. The Deck drawer shows [`deck_cards::LOAD_FAILED`] with a Retry, and Search deals on without it.
    #[must_use]
    pub fn deck_failed(&self) -> bool {
        self.failed.deck && self.deck.is_none()
    }

    /// Whether the screen says the deck failed to load, for a client that toasts it where nothing
    /// does. `drawer_shows` is whether the Deck drawer or its panel is on screen.
    #[must_use]
    pub fn deck_failure(&self, drawer_shows: bool) -> DeckFailure {
        if !self.deck_failed() {
            DeckFailure::Settled
        } else if drawer_shows || self.load_failed() {
            DeckFailure::OnScreen
        } else if self.source == Source::Search && self.run.searching {
            DeckFailure::Waiting
        } else {
            DeckFailure::Unsaid
        }
    }

    /// Whether the deck is still on its way, which holds the From row and the docks as shapes.
    #[must_use]
    pub fn deck_loading(&self) -> bool {
        self.deck.is_none() && !self.failed.deck
    }

    /// Searches again from the top on Search, or reloads the maybeboard.
    fn refresh(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        if self.source == Source::Maybeboard {
            let ticket = self.wait(Pending::Maybeboard);
            return vec![Effect::RefreshMaybeboard { ticket, deck_id }];
        }
        let Ok(query) = add::normalized(&self.filter).build() else {
            return vec![quick(ToastKind::Warning, FILTER_EMPTY)];
        };
        let ticket = self.wait(Pending::Search {
            snapshot: Box::new(self.filter.clone()),
            refresh: true,
        });
        self.epoch = Some(ticket);
        self.revealing = None;
        self.stack.reset();
        self.last_search = None;
        self.ask = Ask::Nothing;
        self.run.exhausted = false;
        self.run.searching = true;
        self.failed.search = false;
        self.failed.page = false;
        vec![
            Effect::StopEnter(Source::Search),
            Effect::EaseImages,
            Effect::Search {
                ticket,
                deck_id,
                query,
            },
        ]
    }

    /// Says the synergy pool is spent the first time a card past it reaches the top of the Search stack, once per stack.
    fn announce_related(&mut self) -> Vec<Effect> {
        let (Some(deck_id), Some(card)) = (self.deck_id, self.stack.current()) else {
            return Vec::new();
        };
        if self.related_announced || !self.related.contains(&card.card_profile.scryfall_data_id) {
            return Vec::new();
        }
        self.related_announced = true;
        vec![
            Effect::Toast(Toast::normal(ToastKind::Info, SYNERGY_SPENT)),
            Effect::PileEnd {
                deck_id,
                kind: PileEndKind::SynergyExhausted,
                synergy: true,
            },
        ]
    }

    /// Whether the deck holds a card with this oracle ID; nothing before the deck is in.
    fn holds(&self, card: &Card) -> bool {
        self.deck.as_ref().is_some_and(|d| d.holds(card))
    }

    /// Takes a fresh ticket for `pending` and puts it on the waiting list.
    fn wait(&mut self, pending: Pending) -> Ticket {
        let ticket = self.generation.next_ticket();
        self.waiting.push((ticket, pending));
        ticket
    }

    /// Takes the request holding `ticket` off the waiting list, if it is there.
    fn take(&mut self, ticket: Ticket) -> Option<Pending> {
        let at = self.waiting.iter().position(|(t, _)| *t == ticket)?;
        Some(self.waiting.remove(at).1)
    }

    /// The deck being built, once [`Action::Load`] has named it.
    #[must_use]
    pub fn deck_id(&self) -> Option<Uuid> {
        self.deck_id
    }

    /// What Add last filled into the Search filter by itself, to remember beside the filter and hand back to [`remembering`](Self::remembering). `None` until a deck has loaded.
    #[must_use]
    pub fn seeded(&self) -> Option<&Seeded> {
        self.seeded.as_ref()
    }

    /// Whether the deck has loaded.
    #[must_use]
    pub fn is_deck_loaded(&self) -> bool {
        self.deck.is_some()
    }

    /// The picked source.
    #[must_use]
    pub fn source(&self) -> Source {
        self.source
    }

    /// The live source's filter as the model last saw it.
    #[must_use]
    pub fn filter(&self) -> &CardQueryBuilder {
        &self.filter
    }

    /// The deck's count against its format's fixed size, which the dock shows. `None` before the deck loads or when its format has no fixed size.
    #[must_use]
    pub fn fill(&self) -> Option<DeckFill> {
        self.deck.as_ref().and_then(AddDeck::fill)
    }

    /// What the dock's Deck button shows, which the hint names. The count until the deck is in.
    #[must_use]
    pub fn deck_button(&self) -> DeckButton {
        if self.is_deck_loaded() && self.fill().is_none() {
            DeckButton::Chart
        } else {
            DeckButton::Count
        }
    }

    /// Whether the dock has a Synergy button for the hint to explain. A deck on its way holds the
    /// button's place, so an open hint keeps its line as the deck lands.
    #[must_use]
    pub fn synergy_button(&self) -> SynergyButton {
        if self.shows_synergy() || (self.source == Source::Search && self.deck_loading()) {
            SynergyButton::Shown
        } else {
            SynergyButton::Absent
        }
    }

    /// The main board's entries, then the maybeboard's, as the screen's swipes have left them;
    /// none before the deck is in.
    pub fn entries(&self) -> impl Iterator<Item = &DeckEntry> {
        self.deck
            .iter()
            .flat_map(|deck| deck.main.iter().chain(&deck.maybeboard))
    }

    /// The deck's profile, once the deck is in.
    #[must_use]
    pub fn profile(&self) -> Option<&DeckProfile> {
        self.deck.as_ref().map(|deck| &deck.profile)
    }

    /// The cards in the deck's command zone; none before the deck is in.
    #[must_use]
    pub fn command_zone(&self) -> &[Card] {
        self.deck.as_ref().map_or(&[], |deck| &deck.command_zone)
    }

    /// What the Deck drawer shows; `None` before the deck is in.
    #[must_use]
    pub fn drawer(&self) -> Option<DeckDrawer> {
        self.deck.as_ref().map(AddDeck::drawer)
    }

    /// The deck facts the Search filter is built from; empty before the deck is in.
    #[must_use]
    pub fn context(&self) -> AddContext {
        self.deck.as_ref().map_or_default(AddDeck::context)
    }

    /// The deck facts that tell the user's part of the client's Search `filter` from Add's, for the filter sheet's Reset too.
    #[must_use]
    pub fn filter_context(&self, filter: &CardQueryBuilder) -> AddContext {
        let judged = |seeded: &Seeded| seeded.judging(self.context(), filter);
        self.seeded.as_ref().map_or_else(|| self.context(), judged)
    }

    /// Whether the Synergy chip shows: on Search, for a deck with a commander.
    #[must_use]
    pub fn shows_synergy(&self) -> bool {
        self.source == Source::Search
            && self.feed == Feed::Search
            && self.deck.as_ref().is_some_and(|d| d.has_commander)
    }

    /// Whether the Filter key shows its dot for the client's `filter`. Deck context, synergy and the automatic land exclusion don't count on Search; Maybeboard starts blank, so all of it counts.
    #[must_use]
    pub fn shows_dot(&self, filter: &CardQueryBuilder) -> bool {
        match self.source {
            Source::Search => self.filter_context(filter).shows_dot(filter),
            Source::Maybeboard => filter::shows_dot(filter),
        }
    }

    /// Whether the user has a filter on in the client's `filter`, not counting a sort. `false` until the deck is in, since only the deck tells its own defaults from the user's picks.
    #[must_use]
    pub fn filter_on(&self, filter: &CardQueryBuilder) -> bool {
        self.is_deck_loaded()
            && match self.source {
                Source::Search => self.filter_context(filter).filter_on(filter),
                Source::Maybeboard => !filter.is_empty(),
            }
    }

    /// Whether the filter sheet refuses to apply an empty filter: only Search needs one, since Maybeboard filters on the device.
    #[must_use]
    pub fn validates_apply(&self) -> bool {
        self.source == Source::Search
    }

    /// The deck's format for the filter sheet on Search, where "Is legal in"
    /// holding only it is the default; `None` on Maybeboard, which filters
    /// the deck's own cards.
    #[must_use]
    pub fn sheet_deck_format(&self) -> Option<Format> {
        match self.source {
            Source::Search => self.deck_format(),
            Source::Maybeboard => None,
        }
    }

    /// The note the ghost card carries: [`TRY_A_FILTER`] when the deck is in and the filter gives
    /// Search nothing to serve, so the ghost never reads as loading; [`NO_CARDS_MATCH`] when a
    /// search came back empty or a maybeboard holds cards none of which match. `None` while cards
    /// show, while a search runs and for an empty maybeboard.
    #[must_use]
    pub fn ghost_note(&self) -> Option<&'static str> {
        if self.pile() != Pile::Empty || self.ends_on_failure() {
            return None;
        }
        if self.source == Source::Search && self.ask == Ask::Filter {
            return Some(TRY_A_FILTER);
        }
        let matched_none = match self.source {
            Source::Search => self.last_search.is_some(),
            Source::Maybeboard => {
                !self.filter.is_empty()
                    && self.deck.as_ref().is_some_and(|d| !d.maybeboard.is_empty())
            }
        };
        matched_none.then_some(NO_CARDS_MATCH)
    }

    /// What the ghost says where the pile has run out ([`Source::end_note`]): Search past its last card,
    /// or a loaded deck's maybeboard with nothing to deal and no filter to blame. Empty otherwise.
    #[must_use]
    pub fn end_spans(&self) -> Vec<Span> {
        match self.source {
            Source::Search if self.pile() == Pile::End => Source::Search.end_note(),
            Source::Search => Vec::new(),
            Source::Maybeboard => {
                maybeboard_end(self.deck.as_ref(), &self.maybeboard, self.ghost_note())
            }
        }
    }

    /// The line under [`Self::ghost_note`] after an empty search with Synergy on, from
    /// [`add::synergy_note`].
    #[must_use]
    pub fn ghost_synergy_note(&self) -> Option<&'static str> {
        if self.source != Source::Search || self.ghost_note() != Some(NO_CARDS_MATCH) {
            return None;
        }
        let synergy = self
            .last_search
            .as_ref()
            .is_some_and(CardQueryBuilder::synergy);
        add::synergy_note(synergy, self.warming)
    }

    /// What the pile area draws.
    #[must_use]
    pub fn pile(&self) -> Pile {
        match self.source {
            Source::Search if self.revealing.is_some() => Pile::Loading,
            Source::Search if self.feed == Feed::Dealt => {
                if self.stack.current().is_some() {
                    Pile::Cards
                } else if self.stack.is_empty() {
                    Pile::Empty
                } else {
                    Pile::End
                }
            }
            Source::Search if self.stack.current().is_some() => Pile::Cards,
            Source::Search if self.stack.has_served() => {
                if self.run.loading_more {
                    Pile::Loading
                } else if self.ends_on_failure() {
                    Pile::Empty
                } else {
                    Pile::End
                }
            }
            Source::Search if self.run.searching => Pile::Loading,
            Source::Maybeboard if !self.maybeboard.is_empty() => Pile::Cards,
            Source::Search | Source::Maybeboard => Pile::Empty,
        }
    }

    /// The cards the swipe stack draws: up to [`crate::stack::STACK_DEPTH`] from the cursor.
    #[must_use]
    pub fn window(&self) -> &[Card] {
        match self.source {
            Source::Search => self.stack.window(),
            Source::Maybeboard => self.maybeboard.window(),
        }
    }

    /// The card on top of the live pile, which the card info and the details sheet describe. `None` while [`Self::revealing`] holds the ghost over it.
    #[must_use]
    pub fn current(&self) -> Option<&Card> {
        match self.source {
            Source::Search => self.printing_card(),
            Source::Maybeboard => self.maybeboard.current_wrapping(),
        }
    }

    /// The card under [`Self::current`], whose stats load ahead. `None` while [`Self::revealing`]
    /// holds the ghost over the pile.
    #[must_use]
    pub fn next(&self) -> Option<&Card> {
        match self.source {
            Source::Search => self.stack.next().filter(|_| self.revealing.is_none()),
            Source::Maybeboard => self.maybeboard.next_wrapping(),
        }
    }

    /// Whether the live pile takes an up swipe, which its dock, keys and shortcuts sheet offer: Search
    /// sends the card to the maybeboard; the maybeboard pile's cards are there already.
    #[must_use]
    pub fn takes_up(&self) -> bool {
        self.source == Source::Search && self.feed == Feed::Search
    }

    /// Whether the pile is a list [`Action::Deal`] handed in, which draws no source row and no Synergy chip.
    #[must_use]
    pub fn is_dealt(&self) -> bool {
        self.feed == Feed::Dealt
    }

    /// How many swipes on the live pile stand: each swipe adds one and each undo, or a refused add coming back, takes one away. A holder that deals the pile counts its decided cards with it.
    #[must_use]
    pub fn swipes(&self) -> usize {
        match self.source {
            Source::Search => self.stack.history().len(),
            Source::Maybeboard => self.maybeboard.history().len(),
        }
    }

    /// The Search pile's standing swipes, oldest first, each with its card. One comes back as the
    /// newest when the server refuses its undo.
    pub fn swiped(&self) -> impl Iterator<Item = (&Card, AddAction)> {
        let swiped = self.stack.swiped();
        swiped.map(|(card, action)| (card, *action))
    }

    /// The Search pile's newest standing swipe and its card, which the next [`Action::Undo`] takes back: [`AddAction::Add`] for a card added, [`AddAction::Skip`] for one skipped or, on a dealt pile, passed.
    #[must_use]
    pub fn last_swipe(&self) -> Option<(&Card, AddAction)> {
        let action = self.stack.history().last().copied()?;
        let at = self.stack.index().checked_sub(1)?;
        Some((self.stack.cards().get(at)?, action))
    }

    /// Whether the live pile has a swipe to undo, which lights the dock's Undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        match self.source {
            Source::Search => self.stack.has_history(),
            Source::Maybeboard => self.maybeboard.has_history(),
        }
    }

    /// The Search card on top, which the printings sheet re-skins. `None` while [`Self::revealing`] holds the ghost over it.
    #[must_use]
    pub fn printing_card(&self) -> Option<&Card> {
        self.stack.current().filter(|_| self.revealing.is_none())
    }

    /// The ticket of a Search pile that landed while its top card is not on screen yet. The pile reads [`Pile::Loading`] meanwhile: the client draws [`Self::window`] hidden under the ghost, so its images load, and sends [`Action::TopShown`] with this ticket once the top card's image arrives, fails or has no art, or after [`crate::timing::PILE_REVEAL_FALLBACK`].
    #[must_use]
    pub fn revealing(&self) -> Option<Ticket> {
        self.revealing
    }

    /// The Search stack to park on leave: a served stack with the filter that produced it.
    #[must_use]
    pub fn parked(&self) -> Option<ParkedStack> {
        let filter = self.last_search.clone()?;
        if !self.stack.has_served() {
            return None;
        }
        let (cards, index, history) = self.stack.park_state();
        Some(ParkedStack {
            cards,
            index,
            history,
            filter,
            exhausted: self.run.exhausted,
        })
    }
}

/// The Search swipe that adds to `board`.
fn swiped_to(board: Board) -> AddAction {
    if board.is_maybeboard() {
        AddAction::Maybe
    } else {
        AddAction::Add
    }
}

/// A quick toast.
fn quick(kind: ToastKind, text: &str) -> Effect {
    Effect::Toast(Toast::quick(kind, text))
}

/// A swipe's confirmation, in a quick toast's words and kind.
fn confirm(kind: ToastKind, text: &str) -> Effect {
    Effect::Confirm(Toast::quick(kind, text))
}

/// Splits a main board add's toasts into the ones held for its reply and the ones raised now. An add
/// that fills the deck may be one the server refuses for its card limit, so it holds them all: a
/// refused add then shows only its failure.
fn held_and_now(full: Option<Toast>, crossed: Vec<Toast>) -> (Vec<Toast>, Vec<Toast>) {
    match full {
        Some(full) => (std::iter::once(full).chain(crossed).collect(), Vec::new()),
        None => (Vec::new(), crossed),
    }
}

/// The toast for an undone add to `board`.
fn undid_add(board: Board) -> &'static str {
    if board.is_maybeboard() {
        UNDID_MAYBEBOARD
    } else {
        UNDID_ADD
    }
}

/// The toast kind for a deck signal's level.
fn kind_of(level: Level) -> ToastKind {
    match level {
        Level::Info => ToastKind::Info,
        Level::Warning => ToastKind::Warning,
    }
}
