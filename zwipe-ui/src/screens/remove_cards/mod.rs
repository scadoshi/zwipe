//! Remove cards: swipe through one deck's cards to trim it.
//!
//! Left keeps the card and cycles past it, right removes every copy, up moves it between the main board and the maybeboard, and down undoes the last swipe. The Boards chips pick which board is trimmed, and the client's card filter narrows and sorts what shows. The stack cycles: a kept card comes round again, a removed or moved one leaves it.
//!
//! The model holds the deck's entries, the stack and its cursor, the board pick, the land and budget crossings and every toast. The undo log the deck cards view walks belongs to the client, so the model asks for an entry back with [`Effect::TakeUndo`] and records one with [`Effect::RecordUndo`]. Gestures, the card's exit and entrance motion, the filter sheet, the details and printings sheets stay in the client.

#[cfg(test)]
mod tests;

pub mod parked;

use std::mem;

use chrono::{DateTime, Utc};
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::card_sort_key::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::card::search_card::cards::Cards;
use zwipe_core::domain::deck::{
    Board, Deck, DeckCard, DeckEntry, DeckProfile, Quantity, TargetKind, deck_metrics,
};
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::deck_card::{HttpCreateDeckCard, HttpPatchDeckCard};

use crate::deck::drawer::{self, DeckDrawer, Verb};
use crate::deck_signals::{self, Crossing, Level};
use crate::generation::{Generation, Ticket};
use crate::stack::{CardStack, Direction, NO_CARDS_LEFT, RemoveAction, StackAction};
use crate::stores::undo::{self, UndoAction};
use crate::toast::{Line, Toast, ToastKind, keep_one};

/// The screen's title.
pub const TITLE: &str = "Remove";

/// The hint's title.
pub const HINT_TITLE: &str = "Swipe to trim";

/// The label in front of the board chips.
pub const BOARDS: &str = "Boards";

/// The Back button, to where the user came from.
pub const BACK: &str = "Back";

/// The button that opens the card filter.
pub const FILTER: &str = "Filter";

/// The button that brings the stack back to its first card.
pub const REFRESH: &str = "Refresh";

/// The toast for a left swipe.
pub const KEPT: &str = "Kept";

/// The toast for a right swipe.
pub const REMOVED: &str = "Removed from deck";

/// The toast for an up swipe that moves the card to the maybeboard.
pub const MOVED_TO_MAYBEBOARD: &str = "Moved to maybeboard";

/// The quiet chip's word once the server turns a move down: the swipe's own word gives way to it.
pub const NOT_MOVED: &str = "Not moved";

/// The quiet chip's word once the server turns a remove down: the swipe's own word gives way to it.
pub const NOT_REMOVED: &str = "Not removed";

/// The error toast once the server turns a remove of `card_name` down: "Couldn't remove Sol Ring".
#[must_use]
pub fn remove_failed(card_name: &str) -> String {
    format!("Couldn't remove {card_name}")
}

/// The toast for an up swipe that moves a maybeboard card to the mainboard.
pub use crate::screens::deck_cards::MOVED_TO_MAINBOARD;

/// The toast for an undo with no swipe to undo.
pub const NOTHING_TO_UNDO: &str = "Nothing to undo";

/// The toast for undoing a keep.
pub const UNDID_KEEP: &str = "Undid keep";

/// The toast once an undone remove lands.
pub const UNDID_REMOVE: &str = "Undid remove";

/// The toast once an undone move lands.
pub const UNDID_MOVE: &str = "Undid move";

/// The toast for undoing a swipe the deck cards view's Undo already reversed.
pub const ALREADY_CHANGED: &str = "Already changed";

/// The toast for Refresh.
pub const STACK_REFRESHED: &str = "Stack refreshed";

/// The line the empty card shows when the filter matches no card on the picked boards.
pub const NO_MATCHES: &str = "No cards match your filters";

/// The empty card's line when the picked board holds no card.
pub const NOTHING_ON_BOARD: &str = "Nothing on this board";

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// Wherever the user came from, from Back.
    Previous,
    /// The deck list, in place of a screen whose deck is gone.
    DeckList,
}

/// Which board the stack trims.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoardFilter {
    /// The main board, the pick on entry.
    #[default]
    Deck,
    /// The maybeboard.
    Maybeboard,
    /// The sideboard.
    Sideboard,
}

impl BoardFilter {
    /// The chips in the order they draw.
    pub const ALL: [Self; 3] = [Self::Deck, Self::Maybeboard, Self::Sideboard];

    /// The chip's words.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Deck => "Main",
            Self::Maybeboard => "Maybe",
            Self::Sideboard => "Side",
        }
    }

    /// Whether a card on `board` shows under this pick.
    #[must_use]
    pub fn holds(self, board: Board) -> bool {
        match self {
            Self::Deck => board.is_active(),
            Self::Maybeboard => board.is_maybeboard(),
            Self::Sideboard => board.is_sideboard(),
        }
    }

    /// The board whose cards show under this pick.
    #[must_use]
    pub fn board(self) -> Board {
        match self {
            Self::Deck => Board::Deck,
            Self::Maybeboard => Board::Maybeboard,
            Self::Sideboard => Board::Sideboard,
        }
    }
}

/// Where the screen stands, for the client to pick what it draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// The deck is still loading.
    Loading,
    /// The deck failed to load: [`crate::screens::deck_cards::LOAD_FAILED`] with a Retry in place of the pile, which sends [`Action::Retry`].
    Failed,
    /// The deck loaded and no card shows under the board and filter.
    Empty,
    /// Cards show: [`State::window`] and [`State::current`].
    Loaded,
}

/// The undo log entry an undo asks the client to take back, found by the swipe it reverses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UndoClaim {
    /// The entry recorded when this card was removed.
    Removed {
        /// The removed card's printing ID.
        card_id: Uuid,
    },
    /// The entry recorded when this card moved off `from`.
    MovedBoard {
        /// The moved card's printing ID.
        card_id: Uuid,
        /// The board it left.
        from: Board,
    },
    /// The entry recorded when one copy of this card was taken.
    TookOne {
        /// The card's printing ID.
        card_id: Uuid,
    },
}

impl UndoClaim {
    /// Whether `action` is the entry this claim takes, for [`crate::stores::undo::UndoStore::take_newest`].
    #[must_use]
    pub fn matches(&self, action: &UndoAction) -> bool {
        match (self, action) {
            (Self::Removed { card_id }, UndoAction::Removed { entry, .. }) => {
                entry.card.scryfall_data.id == *card_id
            }
            (
                Self::MovedBoard { card_id, from },
                UndoAction::MovedBoard {
                    card_id: moved,
                    from: left,
                    ..
                },
            ) => moved == card_id && left == from,
            (
                Self::TookOne { card_id },
                UndoAction::QuantityChanged {
                    card_id: changed,
                    net: -1,
                    ..
                },
            ) => changed == card_id,
            _ => false,
        }
    }
}

/// What a user does on Remove cards, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Opens the screen for `deck_id` with the filter the client restored, offering the hint once per visit.
    Load {
        /// The deck being trimmed.
        deck_id: Uuid,
        /// The card filter as the screen opens.
        filter: CardQueryBuilder,
    },
    /// Comes back to the place parked when this deck's Remove was left ([`State::parked`]): its
    /// board, the card it left on top and its swipes. Sent right after [`Action::Load`]; it waits
    /// for the deck.
    Resume(Box<parked::ParkedRemove>),
    /// The deck arrived for the fetch holding `ticket`.
    Loaded {
        /// The ticket from the [`Effect::FetchDeck`] this answers.
        ticket: Ticket,
        /// The deck.
        deck: Box<Deck>,
    },
    /// The request holding `ticket` failed. The client has already reported it and raised its error toast.
    Failed {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// The request holding `ticket` found no deck: the server no longer has it. The client has already reported it and raised its toast.
    Gone {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// The client's card filter was applied: the stack is built again from the first card.
    Filter(CardQueryBuilder),
    /// Picks the board to trim; the stack is built again from the first card.
    PickBoard(BoardFilter),
    /// Deals only the cards `only` names from the picked board, in that order, in place of the
    /// filter and its sort, with `top` under the cursor when the pile holds it. The swipes stay.
    Deal {
        /// The printing IDs to deal, in the order they show.
        only: Vec<Uuid>,
        /// The card to put on top.
        top: Option<Uuid>,
    },
    /// Keeps the card on top and cycles past it, as its left exit commits.
    Keep,
    /// Removes every copy of the card on top, as its right exit commits.
    Remove,
    /// Takes one copy of the card on top, as Cuts' right exit commits, its write left in
    /// [`State::take_copy_writes`]. The last copy is removed as [`Action::Remove`] removes it.
    RemoveOne,
    /// Moves the card on top between the main board and the maybeboard, as its up exit commits. A sideboard card goes to the maybeboard.
    Move,
    /// Undoes the newest swipe.
    Undo,
    /// The client took the entry an [`Effect::TakeUndo`] asked for, or found none.
    Taken {
        /// The ticket from the [`Effect::TakeUndo`] this answers.
        ticket: Ticket,
        /// The entry taken off the undo log.
        taken: Option<UndoAction>,
    },
    /// The request holding `ticket` went through: [`Effect::DeleteDeckCard`], a [`CopyWrite`], [`Effect::MoveDeckCard`] or [`Effect::RestoreBoard`].
    Landed {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// The [`Effect::RestoreDeckCard`] holding `ticket` put the card back.
    Restored {
        /// The ticket from the [`Effect::RestoreDeckCard`] this answers.
        ticket: Ticket,
        /// The deck card the server created.
        deck_card: Box<DeckCard>,
    },
    /// Brings the stack back to its first card and forgets the swipes; a Random sort deals again.
    Refresh,
    /// Fetches the deck again after its load failed.
    Retry,
    /// Goes back to where the user came from.
    Back,
    /// The connection is back: a resync that failed goes out again.
    Online,
    /// The deck was read ahead of a save still out, which is in: the deck is fetched again, and
    /// the pile keeps its place.
    Settled,
}

/// Which way a [`CopyWrite`] changes a card's count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CopyChange {
    /// A swipe took one copy.
    Take,
    /// An undo puts that copy back. A failure here is the undo's own: the client words it as one.
    PutBack,
}

/// A card's new count, for the client to send with [`quantity_request`], after any write of the
/// card still out, and answer with [`Action::Landed`] or [`Action::Failed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CopyWrite {
    /// The ticket to hand back with the reply.
    pub ticket: Ticket,
    /// The deck.
    pub deck_id: Uuid,
    /// The card's printing ID.
    pub card_id: Uuid,
    /// The copies the deck holds once it lands.
    pub quantity: i32,
    /// Which way the count goes.
    pub change: CopyChange,
}

impl CopyWrite {
    /// Whether the client must still send this once the screen has gone, as an undo under way is.
    #[must_use]
    pub fn outlives_screen(&self) -> bool {
        self.change == CopyChange::PutBack
    }
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Fetches the deck and answers with [`Action::Loaded`] or [`Action::Failed`].
    FetchDeck {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck to fetch.
        deck_id: Uuid,
    },
    /// Deletes every copy of the card and answers with [`Action::Landed`] or [`Action::Failed`].
    DeleteDeckCard {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing ID.
        card_id: Uuid,
    },
    /// Sends the card to `to` with [`board_request`] and answers with [`Action::Landed`] or [`Action::Failed`].
    MoveDeckCard {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing ID.
        card_id: Uuid,
        /// The board it goes to.
        to: Board,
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
    /// Undoes a remove: creates the card again with [`restore_request`] and answers with [`Action::Restored`] or [`Action::Failed`]. A failure here is the undo's own: the client words it as one.
    RestoreDeckCard {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card to put back.
        card: Box<Card>,
        /// The board it sat on.
        board: Board,
        /// The copies it had.
        quantity: i32,
        /// When it was starred as an MVP, if it was.
        mvp_at: Option<DateTime<Utc>>,
        /// The copy's finish.
        finish: CardFinish,
    },
    /// Stars the card again (`HttpPatchDeckCard::with_mvp(true)`) once an undo has moved it back to the main board, in a write of its own so a refused star can't take the move with it; answers with [`Action::Landed`] or [`Action::Failed`]. On a failure the client shows the server's word; the card stays back, unstarred.
    RestoreStar {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing ID.
        card_id: Uuid,
    },
    /// Flags the card again (`HttpPatchDeckCard::with_flagged(true)`) once an undo has put a flagged card back, since the create carries no flag; answers with [`Action::Landed`] or [`Action::Failed`]. On a failure the client shows the server's word; the card stays back, unflagged.
    RestoreFlag {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing ID.
        card_id: Uuid,
    },
    /// Undoes a move: sends the card back to `board` with [`board_request`] and answers with [`Action::Landed`] or [`Action::Failed`]. A failure here is the undo's own: the client words it as one.
    RestoreBoard {
        /// The ticket to hand back with the reply.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing ID.
        card_id: Uuid,
        /// The board it left.
        board: Board,
    },
    /// Drops the removals on the deck's undo log whose card is back in the deck, and all but
    /// each card's newest removal, as the rows say after a resync, a landed remove or a restore.
    PruneUndo {
        /// The deck whose log to prune.
        deck_id: Uuid,
        /// The cards in the deck.
        in_deck: Vec<Uuid>,
    },
    /// Pushes `action` onto the deck's undo log.
    RecordUndo {
        /// The deck whose log it joins.
        deck_id: Uuid,
        /// The entry.
        action: UndoAction,
    },
    /// Plays the top card's entrance from this side: an undo brought it back.
    Enter(Direction),
    /// Goes to this screen.
    Navigate(Destination),
    /// Goes to this screen in place of the current one, so Back skips a screen with nothing left to show.
    Replace(Destination),
    /// Raises this toast.
    Toast(Toast),
    /// Confirms what a swipe or its undo just did: this toast's words in the screen's chip.
    Confirm(Toast),
    /// Words for the screen's chip alone.
    Quiet(Toast),
}

/// Which of an action's effects raise a toast, for [`keep_one`].
fn toast_line(effect: &Effect) -> Option<Line<'_>> {
    match effect {
        Effect::Toast(toast) => Some(Line::Toast(toast)),
        Effect::Confirm(toast) => Some(Line::Confirm(toast)),
        Effect::OfferHint(_)
        | Effect::FetchDeck { .. }
        | Effect::DeleteDeckCard { .. }
        | Effect::MoveDeckCard { .. }
        | Effect::TakeUndo { .. }
        | Effect::RestoreDeckCard { .. }
        | Effect::RestoreStar { .. }
        | Effect::RestoreFlag { .. }
        | Effect::RestoreBoard { .. }
        | Effect::RecordUndo { .. }
        | Effect::PruneUndo { .. }
        | Effect::Enter(_)
        | Effect::Navigate(_)
        | Effect::Replace(_)
        | Effect::Quiet(_) => None,
    }
}

impl Effect {
    /// Whether the effect still runs once the screen has gone: what a landing write needs to
    /// settle with the undo log and the server. Everything the screen draws or fetches stops
    /// with it.
    #[must_use]
    pub fn outlives_screen(&self) -> bool {
        match self {
            Self::TakeUndo { .. }
            | Self::RestoreDeckCard { .. }
            | Self::RestoreBoard { .. }
            | Self::RestoreStar { .. }
            | Self::RestoreFlag { .. }
            | Self::RecordUndo { .. } => true,
            Self::PruneUndo { .. }
            | Self::OfferHint(_)
            | Self::FetchDeck { .. }
            | Self::DeleteDeckCard { .. }
            | Self::MoveDeckCard { .. }
            | Self::Enter(_)
            | Self::Navigate(_)
            | Self::Replace(_)
            | Self::Toast(_)
            | Self::Confirm(_)
            | Self::Quiet(_) => false,
        }
    }
}

/// The create request that puts `quantity` copies of `card` back on `board` in `finish`, starred
/// at `mvp_at` when it was an MVP.
#[must_use]
pub fn restore_request(
    card: &Card,
    board: Board,
    quantity: i32,
    mvp_at: Option<DateTime<Utc>>,
    finish: CardFinish,
) -> HttpCreateDeckCard {
    HttpCreateDeckCard::new(
        &card.scryfall_data,
        quantity,
        undo::create_board_field(board),
    )
    .with_mvp_at(mvp_at)
    .with_finish(Some(finish))
}

/// The update request that moves a card to `board`.
#[must_use]
pub fn board_request(board: Board) -> HttpPatchDeckCard {
    HttpPatchDeckCard::new(None, Some(board.display_name().to_owned()))
}

/// The update request that sets a card to `quantity` copies.
#[must_use]
pub fn quantity_request(quantity: i32) -> HttpPatchDeckCard {
    HttpPatchDeckCard::new(Some(quantity), None)
}

/// Whether the visit has offered the one-time hint yet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum HintOffer {
    #[default]
    Waiting,
    Offered,
}

/// Where the deck's fetch stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum Fetch {
    #[default]
    Loading,
    Failed,
    Loaded,
}

/// A request out, waiting for its reply.
#[derive(Debug, Clone, PartialEq)]
enum Pending {
    /// The deck's fetch.
    Load,
    /// The deck's fetch again after a failed write or a slow save, to rebuild the screen from the server, sent
    /// when `sent` writes had been answered. With `confirm`, one more fetch follows once it
    /// lands, since a write the client was told failed may still reach the server after this
    /// fetch reads.
    Resync { sent: u64, confirm: bool },
    /// A remove of `card_id`. The entry, when the deck held it, goes on the undo log once it lands. `undo` holds an undo asked for while the request was out: the card's restore goes out once the remove lands, so it never races the delete.
    Remove {
        card_id: Uuid,
        entry: Option<Box<DeckEntry>>,
        undo: Option<HeldUndo>,
        /// The entry, handed over by a restore, is flagged where the server's row is not.
        unsaved_flag: bool,
    },
    /// One copy of `card_id` taken off its row, which goes from `from` copies to `to`. The change goes on the undo log once it lands.
    TakeCopy {
        card_id: Uuid,
        card_name: String,
        from: Quantity,
        to: Quantity,
        /// Undo was pressed before it landed, so it leaves no entry on the undo log.
        undone: bool,
    },
    /// An undone [`Pending::TakeCopy`] raising the row from `from` copies back to `to`. `swipe` goes back in the history if it fails, and `taken` on the log.
    PutCopyBack {
        card_id: Uuid,
        from: Quantity,
        to: Quantity,
        swipe: RemoveAction,
        taken: Option<UndoAction>,
    },
    /// A move. The board it left, when the deck held it, goes on the undo log once it lands.
    Move {
        card_id: Uuid,
        card_name: String,
        from: Option<Board>,
        to: Board,
        /// Its star time, when the move took it off the main board.
        starred: Option<DateTime<Utc>>,
        /// Undo was pressed before it landed, so it leaves no entry on the undo log.
        undone: bool,
    },
    /// An undo waiting for the client to take its log entry.
    Claim(RemoveAction),
    /// An undone remove putting `held` back; its flag follows once the card is back. `taken` goes back on the log if it fails.
    UndoRemove {
        held: HeldUndo,
        taken: Option<UndoAction>,
    },
    /// An undone remove's flag going back on.
    Reflag { card_id: Uuid },
    /// An undone move. `swipe` goes back in the history if it fails, and `taken` on the log.
    UndoMove {
        card_id: Uuid,
        from: Board,
        swipe: RemoveAction,
        taken: Option<UndoAction>,
        /// The star to put back once the card is back on the main board.
        restar: Option<DateTime<Utc>>,
    },
    /// An undone move's star going back on, at its old time.
    Restar { card_id: Uuid, at: DateTime<Utc> },
}

/// What an undone remove puts back.
#[derive(Debug, Clone, PartialEq)]
struct HeldUndo {
    card: Box<Card>,
    board: Board,
    quantity: i32,
    mvp_at: Option<DateTime<Utc>>,
    flagged: bool,
    finish: CardFinish,
}

impl HeldUndo {
    /// The request that puts the card back in `deck_id`, answered with `ticket`.
    fn restore(&self, ticket: Ticket, deck_id: Uuid) -> Effect {
        Effect::RestoreDeckCard {
            ticket,
            deck_id,
            card: self.card.clone(),
            board: self.board,
            quantity: self.quantity,
            mvp_at: self.mvp_at,
            finish: self.finish,
        }
    }

    /// The swipe that took the card off, for the stack's history.
    fn into_action(self) -> RemoveAction {
        let Self {
            card,
            board,
            quantity,
            mvp_at,
            flagged,
            finish,
        } = self;
        RemoveAction::Remove {
            card,
            board,
            quantity,
            mvp_at,
            flagged,
            finish,
        }
    }

    /// The undo log entry for this card taken off `deck_id`: its row as the undo would have put
    /// it back.
    fn removed(&self, deck_id: Uuid) -> UndoAction {
        let mut entry = crate::add::entry(deck_id, (*self.card).clone(), self.board);
        let row = &mut entry.deck_card;
        if let Ok(quantity) = Quantity::new(self.quantity) {
            row.quantity = quantity;
        }
        row.mvp_at = self.mvp_at;
        row.flagged = self.flagged;
        row.finish = self.finish;
        UndoAction::Removed {
            baseline: self.quantity,
            entry: Box::new(entry),
        }
    }
}

/// Remove cards for one visit. Starts loading with no card; send [`Action::Load`] with the deck.
///
/// Every request takes a fresh [`Ticket`] from one [`Generation`] and waits in a list keyed by it, so each reply finds its own request. A new [`Action::Load`] empties the list, so a reply from before it changes nothing. Removes and moves change the stack and the entries at once; their replies only record the undo log entry.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    deck_id: Option<Uuid>,
    fetch: Fetch,
    filter: CardQueryBuilder,
    board: BoardFilter,
    /// The printings [`Action::Deal`] narrows the pile to, in the order they show.
    only: Option<Vec<Uuid>>,
    entries: Vec<DeckEntry>,
    command_zone_cards: Vec<Card>,
    /// The deck's profile, which the Deck drawer and the dock's count read.
    profile: Option<DeckProfile>,
    /// The deck's own land target; no land toast without one.
    land_target: Option<i32>,
    budget: Option<f64>,
    currency: PriceCurrency,
    stack: CardStack<RemoveAction>,
    /// The parked place to put on the stack once the deck is in.
    resume: Option<parked::ParkedRemove>,
    waiting: Vec<(Ticket, Pending)>,
    /// The count writes no one has taken to send yet.
    copy_writes: Vec<CopyWrite>,
    generation: Generation,
    hint: HintOffer,
    /// How many writes have been answered, so a resync read before the latest answer is
    /// known stale.
    answered: u64,
    /// Whether a resync failed and the next connection owes one.
    owed: bool,
    /// The cards whose removal this visit put on the undo log and no undo has taken back.
    logged: Vec<Uuid>,
    /// The card each keep in the history was of and the board it was made on, oldest first, so
    /// its undo brings that card back on top of its own pile.
    kept_on: Vec<(BoardFilter, Uuid)>,
    /// The cards undone and the board each went back to, oldest first, until they are swiped:
    /// each time that board is picked they come up on top.
    put_back: Vec<(Board, Uuid)>,
}

impl State {
    /// The screen as it first draws: loading, no card, the main board picked.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order. When a swipe empties the pile and the empty card has no line of its own, a toast says so in place of the swipe's own line.
    ///
    /// A reply whose request is no longer waiting changes nothing.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        let swiped = matches!(
            action,
            Action::Keep | Action::Remove | Action::RemoveOne | Action::Move
        );
        // A resync owed since one failed goes out again at the next swipe, undo or landed
        // write, as well as when the connection comes back.
        let retry = matches!(
            action,
            Action::Keep
                | Action::Remove
                | Action::RemoveOne
                | Action::Move
                | Action::Undo
                | Action::Landed { .. }
                | Action::Restored { .. }
        );
        let before = self.status();
        let mut effects = self.apply(action);
        if retry && self.owed {
            self.owed = false;
            effects.extend(self.resync(true));
        }
        if swiped
            && before != Status::Empty
            && self.status() == Status::Empty
            && self.empty_note().is_none()
        {
            // The run-out toast outranks the swipe's own confirmation in
            // `keep_one`, so the swipe says only that. An empty card that
            // carries a line says it already, and no toast repeats it.
            effects.push(Effect::Toast(Toast::quick(ToastKind::Info, NO_CARDS_LEFT)));
        }
        keep_one(&mut effects, toast_line);
        effects
    }

    fn apply(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load { deck_id, filter } => self.load(deck_id, filter),
            Action::Loaded { ticket, deck } => match self.take(ticket) {
                Some(Pending::Load) => {
                    self.land_deck(*deck);
                    Vec::new()
                }
                // A write answered since the fetch went out may be missing from what it read.
                Some(Pending::Resync { sent, confirm }) if sent != self.answered => {
                    self.resync(confirm)
                }
                Some(Pending::Resync { confirm, .. }) => {
                    let mut effects = self.resync_deck(*deck);
                    if confirm {
                        effects.extend(self.resync(false));
                    }
                    effects
                }
                _ => Vec::new(),
            },
            Action::Failed { ticket } => self.failed(ticket),
            Action::Gone { ticket } => self.gone(ticket),
            Action::Settled if self.fetch == Fetch::Loaded => self.resync(false),
            Action::Filter(filter) => {
                // A place parked under another filter is stale, even while the deck is still on
                // its way.
                if self.resume.as_ref().is_some_and(|p| p.filter != filter) {
                    self.resume = None;
                }
                // The same filter again leaves the pile as it is, so cards an undo put on top keep
                // their order.
                if filter != self.filter {
                    self.filter = filter;
                    self.forget_put_back();
                    self.rerun();
                }
                Vec::new()
            }
            Action::Resume(parked) => {
                self.board = parked.board;
                self.resume = Some(*parked);
                self.rerun();
                Vec::new()
            }
            Action::PickBoard(board) => {
                self.board = board;
                self.rerun();
                self.raise_put_back();
                Vec::new()
            }
            Action::Deal { only, top } => {
                self.only = Some(only);
                self.rerun();
                if let Some(top) = top {
                    self.stack.seek(top);
                }
                Vec::new()
            }
            Action::Keep => {
                self.swipe_put_back();
                self.keep()
            }
            Action::Remove => {
                self.swipe_put_back();
                self.remove()
            }
            Action::RemoveOne => {
                self.swipe_put_back();
                self.remove_one()
            }
            Action::Move => {
                self.swipe_put_back();
                self.move_board()
            }
            Action::Undo => self.undo(),
            Action::Taken { ticket, taken } => self.taken(ticket, taken),
            Action::Landed { ticket } => self.landed(ticket),
            Action::Restored { ticket, deck_card } => self.restored(ticket, *deck_card),
            Action::Refresh => {
                self.stack.rewind();
                self.kept_on.clear();
                self.forget_put_back();
                if self.filter.sort() == Some(CardSortKey::Random) {
                    self.rerun();
                }
                vec![Effect::Toast(Toast::quick(
                    ToastKind::Info,
                    STACK_REFRESHED,
                ))]
            }
            Action::Retry => self.retry(),
            Action::Back => vec![Effect::Navigate(Destination::Previous)],
            Action::Online if self.owed => {
                self.owed = false;
                self.resync(true)
            }
            Action::Online | Action::Settled => Vec::new(),
        }
    }

    /// Starts the visit for `deck_id`, keeping the generation so replies from an earlier visit stay stale.
    fn load(&mut self, deck_id: Uuid, filter: CardQueryBuilder) -> Vec<Effect> {
        let hint = self.hint;
        *self = Self {
            deck_id: Some(deck_id),
            filter,
            hint: HintOffer::Offered,
            generation: self.generation,
            ..Self::default()
        };
        let mut effects = Vec::new();
        if hint == HintOffer::Waiting {
            effects.push(Effect::OfferHint(OneTimeHint::RemoveDeckCards));
        }
        let ticket = self.wait(Pending::Load);
        effects.push(Effect::FetchDeck { ticket, deck_id });
        effects
    }

    /// Fetches the deck again if its load failed, keeping the board, the filter and the parked
    /// place. Does nothing otherwise.
    fn retry(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id.filter(|_| self.status() == Status::Failed) else {
            return Vec::new();
        };
        self.fetch = Fetch::Loading;
        let ticket = self.wait(Pending::Load);
        vec![Effect::FetchDeck { ticket, deck_id }]
    }

    /// Takes in the deck and builds the stack.
    fn land_deck(&mut self, deck: Deck) {
        self.take_deck(deck);
        self.fetch = Fetch::Loaded;
        self.rerun();
    }

    /// Takes in the deck's profile, command zone and rows.
    fn take_deck(&mut self, deck: Deck) {
        let profile = deck.deck_profile;
        self.land_target = profile.own_target(TargetKind::Lands).map(i32::from);
        self.budget = profile.price_target;
        self.currency = profile.price_target_currency.unwrap_or(PriceCurrency::Usd);
        self.command_zone_cards = deck.command_zone_cards;
        self.entries = deck.entries;
        self.profile = Some(profile);
    }

    /// Rebuilds the screen from the deck the server sent after a failed write: its rows with the
    /// writes still out applied over them; the stack holding the cards on the picked board that
    /// match, less those gone from the deck, plus any whose swipe failed, which come up next; the
    /// swipes the rows contradict dropped from the history; the cursor kept on its card.
    /// The removals on the undo log whose card the rows hold again are dropped.
    fn resync_deck(&mut self, deck: Deck) -> Vec<Effect> {
        self.take_deck(deck);
        self.reconcile();
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let entries = &self.entries;
        self.logged
            .retain(|id| !entries.iter().any(|e| e.card.scryfall_data.id == *id));
        vec![self.prune(deck_id)]
    }

    /// Fetches the deck to rebuild from, followed by a second fetch with `confirm`, unless a
    /// fetch for it is already out, which then takes on `confirm`.
    fn resync(&mut self, confirm: bool) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let out = self.waiting.iter_mut().find_map(|(_, p)| {
            if let Pending::Resync { confirm: out, .. } = p {
                Some(out)
            } else {
                None
            }
        });
        if let Some(out) = out {
            *out |= confirm;
            return Vec::new();
        }
        let ticket = self.wait(Pending::Resync {
            sent: self.answered,
            confirm,
        });
        vec![Effect::FetchDeck { ticket, deck_id }]
    }

    /// Brings the stack and its history in line with the rows, the writes still out applied
    /// over them, as [`Self::resync_deck`] says.
    fn reconcile(&mut self) {
        let top = self.stack.current_wrapping().map(|c| c.scryfall_data.id);
        let mut held = Vec::new();
        for (_, pending) in &self.waiting {
            if let Pending::Remove { card_id, undo, .. } = pending {
                self.entries.retain(|e| e.card.scryfall_data.id != *card_id);
                if undo.is_some() {
                    held.push(*card_id);
                }
            } else if let Pending::Move { card_id, to, .. } = pending
                && let Some(entry) = self
                    .entries
                    .iter_mut()
                    .find(|e| e.card.scryfall_data.id == *card_id)
            {
                entry.deck_card.board = *to;
            } else if let Pending::TakeCopy { card_id, to, .. }
            | Pending::PutCopyBack { card_id, to, .. } = pending
            {
                set_copies(&mut self.entries, *card_id, to);
            } else if let Pending::UndoRemove { held: undone, .. } = pending {
                held.push(undone.card.scryfall_data.id);
            }
        }
        let dealt = self.dealt();
        let has = |cards: &[Card], id: Uuid| cards.iter().any(|c| c.scryfall_data.id == id);
        let gone: Vec<Uuid> = self
            .stack
            .cards()
            .iter()
            .map(|c| c.scryfall_data.id)
            .filter(|id| !has(&dealt, *id) && !held.contains(id))
            .collect();
        for id in gone {
            self.stack.drop_card(id);
        }
        for card in dealt {
            if !has(self.stack.cards(), card.scryfall_data.id) {
                self.stack.advance_wrapping();
                self.stack.insert_current(card);
            }
        }
        let entries = &self.entries;
        let board = |id: Uuid| {
            entries
                .iter()
                .find(|e| e.card.scryfall_data.id == id)
                .map(|e| e.deck_card.board)
        };
        // A card's remove stands once, as its newest remove.
        let removes: Vec<Uuid> = self
            .stack
            .history()
            .iter()
            .filter_map(|a| match a {
                RemoveAction::Remove { card, .. } => Some(card.scryfall_data.id),
                RemoveAction::Keep
                | RemoveAction::RemoveOne { .. }
                | RemoveAction::MoveBoard { .. } => None,
            })
            .collect();
        let mut seen = 0_usize;
        self.stack.retain_history(|action| match action {
            RemoveAction::Keep => true,
            RemoveAction::Remove { card, .. } => {
                let id = card.scryfall_data.id;
                seen = seen.saturating_add(1);
                let newest = !removes.get(seen..).is_some_and(|later| later.contains(&id));
                newest && board(id).is_none()
            }
            // A copy taken stands while the row holds fewer than before the swipe.
            RemoveAction::RemoveOne { card, quantity, .. } => !entries.iter().any(|e| {
                e.card.scryfall_data.id == card.scryfall_data.id
                    && *e.deck_card.quantity >= *quantity
            }),
            RemoveAction::MoveBoard { card, to, .. } => board(card.scryfall_data.id) == Some(*to),
        });
        if let Some(id) = top {
            self.stack.seek(id);
        }
    }

    /// Settles a failed request.
    fn gone(&mut self, ticket: Ticket) -> Vec<Effect> {
        let mut effects = self.failed(ticket);
        effects.push(Effect::Replace(Destination::DeckList));
        effects
    }

    /// Settles a failed request. The screen is brought in line with the rows it holds at once,
    /// and since a failed write leaves the server's state in doubt, the deck is fetched again and
    /// the screen rebuilt from it ([`Self::resync_deck`]).
    fn failed(&mut self, ticket: Ticket) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let mut effects = match self.take(ticket) {
            None | Some(Pending::Claim(_)) => return Vec::new(),
            // With no answer from the server, the rows the screen holds are the best word until
            // the connection is back.
            Some(Pending::Resync { .. }) => {
                self.reconcile();
                self.owed = true;
                return Vec::new();
            }
            Some(Pending::Load) => {
                self.fetch = Fetch::Failed;
                return Vec::new();
            }
            // The delete failed, so the card never left the deck: its row is back at once, and an
            // undo held on it has nothing left to put back. With no undo held, the swipe leaves the
            // history, the card comes back on top for another try and the chip says so, as a
            // refused move does; a held undo already brought the card back.
            Some(Pending::Remove {
                card_id,
                entry,
                undo,
                unsaved_flag,
            }) => {
                let in_deck = entry.is_some();
                self.entries.extend(entry.map(|mut e| {
                    e.deck_card.flagged &= !unsaved_flag;
                    *e
                }));
                if undo.is_some() {
                    vec![Effect::Confirm(Toast::quick(
                        ToastKind::Success,
                        UNDID_REMOVE,
                    ))]
                } else if in_deck {
                    self.bring_back_swiped(card_id, |action| {
                        matches!(action, RemoveAction::Remove { .. })
                    });
                    vec![Effect::Quiet(Toast::quick(ToastKind::Error, NOT_REMOVED))]
                } else {
                    // A card a failed restore left out of the deck has nothing to come back to.
                    Vec::new()
                }
            }
            // The copy never left, so the row has it back and the card comes back on top for
            // another try. An undo already out has done both.
            Some(Pending::TakeCopy {
                card_id,
                from,
                undone,
                ..
            }) => {
                if !self.counting(card_id) {
                    set_copies(&mut self.entries, card_id, &from);
                }
                if undone {
                    Vec::new()
                } else {
                    self.bring_back_swiped(card_id, |action| {
                        matches!(action, RemoveAction::RemoveOne { .. })
                    });
                    vec![Effect::Quiet(Toast::quick(ToastKind::Error, NOT_REMOVED))]
                }
            }
            Some(Pending::PutCopyBack {
                card_id,
                from,
                swipe,
                taken,
                ..
            }) => self.undo_failed_copy(deck_id, card_id, &from, swipe, taken),
            // The restore failed, so the card stays off the deck and the stack, its swipe back in
            // the history and its undo back on the log, built from the row it would have put back
            // when none was taken.
            Some(Pending::UndoRemove { held, taken }) => {
                let card_id = held.card.scryfall_data.id;
                self.take_held_undo(card_id);
                self.stack.drop_card(card_id);
                let action = taken.unwrap_or_else(|| held.removed(deck_id));
                self.stack.record(held.into_action());
                self.record_removal(deck_id, action)
            }
            // The card stays where the move put it, so the swipe is back in the history to try
            // again, with its entry on the log.
            Some(Pending::UndoMove { swipe, taken, .. }) => {
                let action = taken.or_else(|| self.unlogged_move(&swipe));
                self.stack.record(swipe);
                action
                    .map(|action| Effect::RecordUndo { deck_id, action })
                    .into_iter()
                    .collect()
            }
            // The create carried no flag, so the row is unflagged, here or held by a remove of it.
            Some(Pending::Reflag { card_id }) => {
                self.unflag(card_id);
                Vec::new()
            }
            // The move never happened: the row goes back to its board with its star, the swipe
            // leaves the history and the card comes back to the stack.
            Some(Pending::Move {
                card_id,
                from,
                starred,
                ..
            }) => self.undo_failed_move(card_id, from, starred),
            Some(Pending::Restar { .. }) => Vec::new(),
        };
        self.reconcile();
        effects.extend(self.resync(true));
        effects
    }

    /// Unflags the row for `card_id`, whether the screen holds it or a remove of it holds it.
    fn unflag(&mut self, card_id: Uuid) {
        let held = self.waiting.iter_mut().filter_map(|(_, p)| {
            if let Pending::Remove {
                entry: Some(entry), ..
            } = p
            {
                Some(&mut **entry)
            } else {
                None
            }
        });
        for entry in self.entries.iter_mut().chain(held) {
            if entry.card.scryfall_data.id == card_id {
                entry.deck_card.flagged = false;
            }
        }
    }

    /// Puts back a move that never happened: the row returns to its board with its star, the
    /// swipe leaves the history and the card comes back to the stack.
    fn undo_failed_move(
        &mut self,
        card_id: Uuid,
        from: Option<Board>,
        starred: Option<DateTime<Utc>>,
    ) -> Vec<Effect> {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| e.card.scryfall_data.id == card_id)
        {
            if let Some(board) = from {
                entry.deck_card.board = board;
            }
            if starred.is_some() {
                entry.deck_card.mvp_at = starred;
            }
        }
        self.bring_back_swiped(card_id, |action| {
            matches!(action, RemoveAction::MoveBoard { .. })
        });
        vec![Effect::Quiet(Toast::quick(ToastKind::Error, NOT_MOVED))]
    }

    /// Takes the newest swipe of `card_id` that `is_swipe` names out of the history and puts the
    /// card back on top of the stack, for another try: the swipe's write never happened. The card
    /// comes back before the stack is brought in line with the rows, which then finds it there.
    fn bring_back_swiped(&mut self, card_id: Uuid, is_swipe: impl Fn(&RemoveAction) -> bool) {
        let mut dropped: Option<Card> = None;
        self.stack.retain_history(|action| {
            if dropped.is_none()
                && is_swipe(action)
                && let RemoveAction::Remove { card, .. }
                | RemoveAction::RemoveOne { card, .. }
                | RemoveAction::MoveBoard { card, .. } = action
                && card.scryfall_data.id == card_id
            {
                dropped = Some((**card).clone());
                return false;
            }
            true
        });
        if let Some(card) = dropped
            && !self
                .stack
                .cards()
                .iter()
                .any(|c| c.scryfall_data.id == card_id)
        {
            self.stack.insert_current(card);
        }
    }

    /// Builds the stack from the picked board, then the filter and its sort, the flagged cards dealt first, from the first card, or from a parked place's top card. The swipes stay for undo. Waits for the deck.
    fn rerun(&mut self) {
        if self.fetch != Fetch::Loaded {
            return;
        }
        let dealt = self.dealt();
        self.stack.replace(dealt);
        if let Some(parked) = self.resume.take() {
            self.kept_on.clone_from(&parked.kept);
            parked.resume(&mut self.stack);
        }
    }

    /// Shows a card an undo sends back to `board`: on top of the pile when that board is the one
    /// picked, entering from the side it left. Another board's pile keeps its top card and its
    /// place, and only drops the card if it held it, since the card is leaving; the card comes up
    /// on top once `board` is picked.
    fn send_back(&mut self, card: &Card, board: Board, from: Direction) -> Option<Effect> {
        let card_id = card.scryfall_data.id;
        self.note_put_back(board, card_id);
        if self.board.holds(board) {
            self.stack.insert_current(card.clone());
            return Some(Effect::Enter(from));
        }
        self.stack.drop_card(card_id);
        None
    }

    /// Notes that an undo sent `card_id` back to `board`, as the newest to do so.
    fn note_put_back(&mut self, board: Board, card_id: Uuid) {
        self.put_back.retain(|(_, id)| *id != card_id);
        self.put_back.push((board, card_id));
    }

    /// The top card is swiped again, so it no longer comes up first when its board is picked.
    fn swipe_put_back(&mut self) {
        if let Some(card_id) = self.stack.current_wrapping().map(|c| c.scryfall_data.id) {
            self.put_back.retain(|(_, id)| *id != card_id);
        }
    }

    /// The picked board's pile starts over from its first card, so none of its cards undone
    /// before come up ahead of it.
    fn forget_put_back(&mut self) {
        let picked = self.board;
        self.put_back.retain(|(board, _)| !picked.holds(*board));
    }

    /// Puts the cards undone onto the picked board on top of its fresh pile, the last undone
    /// first. A card the pile doesn't hold waits, since its undo may still be out.
    fn raise_put_back(&mut self) {
        for (board, card_id) in self.put_back.clone() {
            let mut dealt = self.stack.cards().iter();
            let card = dealt
                .find(|c| self.board.holds(board) && c.scryfall_data.id == card_id)
                .cloned();
            if let Some(card) = card {
                self.stack.drop_card(card_id);
                self.stack.insert_current(card);
            }
        }
    }

    /// Brings the pile in line with the row of a card whose undo just landed: a board picked while
    /// the undo was out was dealt without it, or with it still there. The card joins its own
    /// board's pile behind the top card. Does nothing while a newer swipe of the card is out.
    fn settle_on_pile(&mut self, card_id: Uuid) {
        let swiped = self.waiting.iter().any(|(_, pending)| {
            matches!(pending, Pending::Move { card_id: id, .. } | Pending::Remove { card_id: id, .. } | Pending::TakeCopy { card_id: id, .. } if *id == card_id)
        });
        if swiped {
            return;
        }
        let shown = self
            .entry(card_id)
            .is_some_and(|e| self.board.holds(e.deck_card.board));
        if !shown {
            self.stack.drop_card(card_id);
            return;
        }
        let is_it = |c: &Card| c.scryfall_data.id == card_id;
        if self.stack.cards().iter().any(is_it) {
            return;
        }
        if let Some(card) = self.dealt().into_iter().find(is_it) {
            let top = self.stack.current_wrapping().map(|c| c.scryfall_data.id);
            self.stack.advance_wrapping();
            self.stack.insert_current(card);
            self.put_back.retain(|(_, id)| *id != card_id);
            if let Some(top) = top {
                self.stack.seek(top);
            }
        }
    }

    /// The cards on the picked board that match the filter, in its sort, the flagged ones first.
    fn dealt(&self) -> Vec<Card> {
        let board = self.board;
        let on_board: Vec<Card> = self
            .entries
            .iter()
            .filter(|e| board.holds(e.deck_card.board))
            .filter(|e| !self.took_one(e.card.scryfall_data.id))
            .map(|e| e.card.clone())
            .collect();
        if let Some(only) = &self.only {
            let dealt = only.iter().filter_map(|id| {
                let mut cards = on_board.iter();
                cards.find(|c| c.scryfall_data.id == *id).cloned()
            });
            return dealt.collect();
        }
        let matching: Vec<Card> = if self.filter.is_empty() {
            on_board
        } else {
            match self.filter.build_owned_criteria() {
                Ok(criteria) => Cards::from(on_board).matching(&criteria).into(),
                Err(_) => on_board,
            }
        };
        let sorted: Vec<Card> = Cards::from(matching)
            .sorted(self.filter.sort(), self.filter.direction())
            .into();
        crate::deck_cards::flagged_first(sorted, &self.entries)
    }

    /// Keeps the top card and cycles past it.
    fn keep(&mut self) -> Vec<Effect> {
        let Some(card) = self.stack.current_wrapping() else {
            return Vec::new();
        };
        self.kept_on.push((self.board, card.scryfall_data.id));
        self.stack.record(RemoveAction::Keep);
        self.stack.advance_wrapping();
        vec![Effect::Confirm(Toast::quick(ToastKind::Info, KEPT))]
    }

    /// Removes every copy of the top card from the stack and the entries, and asks the server to.
    fn remove(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(card) = self.stack.current_wrapping().cloned() else {
            return Vec::new();
        };
        let card_id = card.scryfall_data.id;
        // An undo held on this card's own delete, still out: removing it
        // again drops the undo, so that delete stands and nothing new goes
        // out to race the restore.
        if let Some(held) = self.take_held_undo(card_id) {
            self.stack.record(held.into_action());
            self.stack.remove_current_wrapping();
            return vec![Effect::Confirm(Toast::quick(ToastKind::Success, REMOVED))];
        }
        let entry = self.entry(card_id).cloned();
        let (board, quantity, mvp_at, flagged, finish) = match (&entry, self.restoring(card_id)) {
            (Some(e), _) => {
                let d = &e.deck_card;
                let finish = d.shown_finish(&e.card.scryfall_data);
                (d.board, *d.quantity, d.mvp_at, d.flagged, finish)
            }
            (None, Some(h)) => (h.board, h.quantity, h.mvp_at, h.flagged, h.finish),
            (None, None) => {
                let finish = CardFinish::default_for(&card.scryfall_data);
                (Board::Deck, 1, None, false, finish)
            }
        };
        self.stack.record(RemoveAction::Remove {
            card: Box::new(card),
            board,
            quantity,
            mvp_at,
            flagged,
            finish,
        });
        let ticket = self.wait(Pending::Remove {
            card_id,
            entry: entry.map(Box::new),
            undo: None,
            unsaved_flag: false,
        });
        let mut effects = vec![
            Effect::DeleteDeckCard {
                ticket,
                deck_id,
                card_id,
            },
            Effect::Confirm(Toast::quick(ToastKind::Success, REMOVED)),
        ];
        let (lands, price) = (self.land_count(), self.price());
        self.entries.retain(|e| e.card.scryfall_data.id != card_id);
        self.stack.remove_current_wrapping();
        effects.extend(self.crossings(lands, price));
        effects
    }

    /// Takes one copy of the top card off its row, drops the card from the stack and asks the
    /// server for the lower count. A card the rows hold no second copy of goes as
    /// [`Self::remove`] takes it.
    fn remove_one(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(card) = self.stack.current_wrapping().cloned() else {
            return Vec::new();
        };
        let card_id = card.scryfall_data.id;
        let Some((board, from)) = self
            .entry(card_id)
            .map(|e| (e.deck_card.board, e.deck_card.quantity.clone()))
        else {
            return self.remove();
        };
        // A count of zero isn't a quantity: the last copy is a delete.
        let Ok(to) = Quantity::new(from.saturating_sub(1)) else {
            return self.remove();
        };
        let ticket = self.wait(Pending::TakeCopy {
            card_id,
            card_name: card.scryfall_data.name.clone(),
            from: from.clone(),
            to: to.clone(),
            undone: false,
        });
        self.stack.record(RemoveAction::RemoveOne {
            card: Box::new(card),
            board,
            quantity: *from,
        });
        let (lands, price) = (self.land_count(), self.price());
        set_copies(&mut self.entries, card_id, &to);
        self.stack.remove_current_wrapping();
        self.copy_writes.push(CopyWrite {
            ticket,
            deck_id,
            card_id,
            quantity: *to,
            change: CopyChange::Take,
        });
        let mut effects = vec![Effect::Confirm(Toast::quick(ToastKind::Success, REMOVED))];
        effects.extend(self.crossings(lands, price));
        effects
    }

    /// Hands over the count writes [`Action::RemoveOne`] and its undo asked for since the last
    /// call, oldest first.
    #[must_use = "the client sends the writes"]
    pub fn take_copy_writes(&mut self) -> Vec<CopyWrite> {
        mem::take(&mut self.copy_writes)
    }

    /// Puts back the copy `swipe` took. `taken` is its entry off the undo log, `None` when it had
    /// none; the row already at its old count then means the deck cards view's Undo got there
    /// first. The row takes the copy at once, so a swipe made before the reply counts from it.
    fn put_copy_back(
        &mut self,
        deck_id: Uuid,
        swipe: RemoveAction,
        taken: Option<UndoAction>,
    ) -> Vec<Effect> {
        let direction = swipe.exited();
        let RemoveAction::RemoveOne {
            card,
            board,
            quantity,
        } = &swipe
        else {
            return Vec::new();
        };
        let card_id = card.scryfall_data.id;
        let Some(from) = self.entry(card_id).map(|e| e.deck_card.quantity.clone()) else {
            return already_changed();
        };
        if taken.is_none() && *from >= *quantity {
            return already_changed();
        }
        // A row read before the cut landed still holds the copy, so the old count is the most
        // this puts back.
        let Ok(to) = Quantity::new(from.saturating_add(1).min(*quantity)) else {
            return Vec::new();
        };
        let enter = self.send_back(card, *board, direction);
        set_copies(&mut self.entries, card_id, &to);
        let ticket = self.wait(Pending::PutCopyBack {
            card_id,
            from,
            to: to.clone(),
            swipe,
            taken,
        });
        self.copy_writes.push(CopyWrite {
            ticket,
            deck_id,
            card_id,
            quantity: *to,
            change: CopyChange::PutBack,
        });
        enter.into_iter().collect()
    }

    /// Settles an undo of a copy taken that went through.
    fn copy_is_back(&mut self, card_id: Uuid) -> Vec<Effect> {
        self.settle_on_pile(card_id);
        let undid = Toast::quick(ToastKind::Success, UNDID_REMOVE);
        vec![Effect::Confirm(undid)]
    }

    /// Settles a refused undo of a copy taken: the row goes back to `from` copies and the swipe
    /// to the history, with its entry on the log. A card swiped again since keeps what that
    /// swipe made of it.
    fn undo_failed_copy(
        &mut self,
        deck_id: Uuid,
        card_id: Uuid,
        from: &Quantity,
        swipe: RemoveAction,
        taken: Option<UndoAction>,
    ) -> Vec<Effect> {
        if !self.counting(card_id) {
            set_copies(&mut self.entries, card_id, from);
        }
        let action = taken.or_else(|| self.unlogged_copy(&swipe));
        let swiped_again =
            self.took_one(card_id) || self.kept_on.iter().any(|(_, kept)| *kept == card_id);
        if !swiped_again {
            self.stack.drop_card(card_id);
            self.stack.record(swipe);
        }
        action
            .map(|action| Effect::RecordUndo { deck_id, action })
            .into_iter()
            .collect()
    }

    /// The undo log entry for the copy `swipe` took, once its undo failed with none taken off the
    /// log. A change still out goes back to logging itself as it lands.
    fn unlogged_copy(&mut self, swipe: &RemoveAction) -> Option<UndoAction> {
        if let Some(undone) = self.waiting_copy(swipe, /* undone */ true) {
            *undone = false;
            return None;
        }
        let RemoveAction::RemoveOne { card, quantity, .. } = swipe else {
            return None;
        };
        Some(took_one_entry(
            card.scryfall_data.id,
            card.scryfall_data.name.clone(),
            *quantity,
        ))
    }

    /// The undone mark of the newest count change still out that `swipe` made, when the mark
    /// reads `undone`.
    fn waiting_copy(&mut self, swipe: &RemoveAction, undone: bool) -> Option<&mut bool> {
        let RemoveAction::RemoveOne { card, .. } = swipe else {
            return None;
        };
        self.waiting.iter_mut().rev().find_map(|(_, p)| {
            if let Pending::TakeCopy {
                card_id,
                undone: mark,
                ..
            } = p
                && *card_id == card.scryfall_data.id
                && *mark == undone
            {
                Some(mark)
            } else {
                None
            }
        })
    }

    /// Whether a write of `card_id`'s count is still out, which then says what its row holds.
    fn counting(&self, card_id: Uuid) -> bool {
        self.waiting.iter().any(|(_, pending)| {
            matches!(pending, Pending::TakeCopy { card_id: id, .. } | Pending::PutCopyBack { card_id: id, .. } if *id == card_id)
        })
    }

    /// Whether a swipe took one copy of `card_id` and no undo has put it back: the deck still
    /// holds the card, and the pile doesn't deal it again.
    #[must_use]
    pub fn took_one(&self, card_id: Uuid) -> bool {
        let claimed = self.waiting.iter().filter_map(|(_, pending)| {
            if let Pending::Claim(swipe) = pending {
                Some(swipe)
            } else {
                None
            }
        });
        self.stack.history().iter().chain(claimed).any(|swipe| {
            matches!(swipe, RemoveAction::RemoveOne { card, .. } if card.scryfall_data.id == card_id)
        })
    }

    /// Moves the top card between the main board and the maybeboard, dropping it from the stack, and asks the server to.
    fn move_board(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(card) = self.stack.current_wrapping().cloned() else {
            return Vec::new();
        };
        let card_id = card.scryfall_data.id;
        let card_name = card.scryfall_data.name.clone();
        let held = self.entry(card_id).map(|e| e.deck_card.board);
        let from = held.unwrap_or_default();
        let to = if from.is_maybeboard() {
            Board::Deck
        } else {
            Board::Maybeboard
        };
        // Off the main board the server drops the star; its time goes with the move so undo can put it back.
        let starred = self
            .entry(card_id)
            .and_then(|e| e.deck_card.mvp_at)
            .filter(|_| to != Board::Deck);
        self.stack.record(RemoveAction::MoveBoard {
            card: Box::new(card),
            from,
            to,
            starred,
        });
        let ticket = self.wait(Pending::Move {
            card_id,
            card_name,
            from: held,
            to,
            starred,
            undone: false,
        });
        let message = if to.is_maybeboard() {
            MOVED_TO_MAYBEBOARD
        } else {
            MOVED_TO_MAINBOARD
        };
        let mut effects = vec![
            Effect::MoveDeckCard {
                ticket,
                deck_id,
                card_id,
                to,
            },
            Effect::Confirm(Toast::quick(ToastKind::Info, message)),
        ];
        let (lands, price) = (self.land_count(), self.price());
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| e.card.scryfall_data.id == card_id)
        {
            entry.deck_card.board = to;
            if to != Board::Deck {
                entry.deck_card.mvp_at = None;
            }
        }
        self.stack.remove_current_wrapping();
        effects.extend(self.crossings(lands, price));
        effects
    }

    /// Undoes the newest swipe. A keep's card is back on top at once; a remove or a move first asks the client for its undo log entry.
    fn undo(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(action) = self.stack.pop_action() else {
            return vec![Effect::Toast(Toast::normal(
                ToastKind::Info,
                NOTHING_TO_UNDO,
            ))];
        };
        if let RemoveAction::Remove { card, .. } = &action
            && self.held_remove(card.scryfall_data.id).is_some()
        {
            // The delete is still out: the card comes back now and its
            // restore waits for the delete to land.
            let entered = action.exited();
            let RemoveAction::Remove {
                card,
                board,
                quantity,
                mvp_at,
                flagged,
                finish,
            } = action
            else {
                return Vec::new();
            };
            let enter = self.send_back(&card, board, entered);
            if let Some(held) = self.held_remove(card.scryfall_data.id) {
                *held = Some(HeldUndo {
                    card,
                    board,
                    quantity,
                    mvp_at,
                    flagged,
                    finish,
                });
            }
            return enter.into_iter().collect();
        }
        if let Some(undone) = self.waiting_move(&action, /* undone */ false) {
            // The move is still out and has no entry on the log yet. An older move of the card
            // may have one, so nothing is claimed.
            *undone = true;
            return self.undo_move(deck_id, action, None);
        }
        if let Some(undone) = self.waiting_copy(&action, /* undone */ false) {
            // Writes of one card go out in order, so the undo follows the change it reverses.
            *undone = true;
            return self.put_copy_back(deck_id, action, None);
        }
        let claim = match &action {
            RemoveAction::Keep => {
                let undid = Effect::Confirm(Toast::quick(ToastKind::Info, UNDID_KEEP));
                return match self.kept_on.pop() {
                    Some((board, card_id)) if board != self.board => {
                        self.note_put_back(board.board(), card_id);
                        vec![undid]
                    }
                    // The filter may hide the card by now: the pile stays as it is.
                    Some((_, card_id)) if !self.stack.seek(card_id) => vec![undid],
                    Some((board, card_id)) => {
                        self.note_put_back(board.board(), card_id);
                        vec![Effect::Enter(action.exited()), undid]
                    }
                    None => Vec::new(),
                };
            }
            RemoveAction::Remove { card, .. } => UndoClaim::Removed {
                card_id: card.scryfall_data.id,
            },
            RemoveAction::RemoveOne { card, .. } => UndoClaim::TookOne {
                card_id: card.scryfall_data.id,
            },
            RemoveAction::MoveBoard { card, from, .. } => UndoClaim::MovedBoard {
                card_id: card.scryfall_data.id,
                from: *from,
            },
        };
        let ticket = self.wait(Pending::Claim(action));
        vec![Effect::TakeUndo {
            ticket,
            deck_id,
            claim,
        }]
    }

    /// Goes on with an undo once the client has taken its log entry. With no entry and the swipe already reversed, the deck cards view's Undo got there first and nothing is sent.
    fn taken(&mut self, ticket: Ticket, taken: Option<UndoAction>) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(Pending::Claim(action)) = self.take(ticket) else {
            return Vec::new();
        };
        // The undo of a remove claims that card's removal, so the visit's own is off the log.
        if let RemoveAction::Remove { card, .. } = &action {
            let card_id = card.scryfall_data.id;
            self.logged.retain(|id| *id != card_id);
        }
        let direction = action.exited();
        match action {
            RemoveAction::Keep => Vec::new(),
            RemoveAction::Remove {
                card,
                board,
                quantity,
                mvp_at,
                flagged,
                finish,
            } => {
                if taken.is_none() && self.entry(card.scryfall_data.id).is_some() {
                    return already_changed();
                }
                let enter = self.send_back(&card, board, direction);
                let held = HeldUndo {
                    card,
                    board,
                    quantity,
                    mvp_at,
                    flagged,
                    finish,
                };
                let ticket = self.wait(Pending::UndoRemove {
                    held: held.clone(),
                    taken,
                });
                enter
                    .into_iter()
                    .chain([held.restore(ticket, deck_id)])
                    .collect()
            }
            swipe @ RemoveAction::RemoveOne { .. } => self.put_copy_back(deck_id, swipe, taken),
            swipe @ RemoveAction::MoveBoard { .. } => self.undo_move(deck_id, swipe, taken),
        }
    }

    /// Sends the card of `swipe`, a move, back to the board it left. `taken` is the move's entry off the undo log, `None` when it had none; the move already reversed then means the deck cards view's Undo got there first.
    fn undo_move(
        &mut self,
        deck_id: Uuid,
        swipe: RemoveAction,
        taken: Option<UndoAction>,
    ) -> Vec<Effect> {
        let direction = swipe.exited();
        let RemoveAction::MoveBoard {
            card,
            from,
            starred,
            ..
        } = &swipe
        else {
            return Vec::new();
        };
        let (card_id, from) = (card.scryfall_data.id, *from);
        let back = self
            .entry(card_id)
            .is_some_and(|e| e.deck_card.board == from);
        if taken.is_none() && back {
            return already_changed();
        }
        let enter = self.send_back(card, from, direction);
        // Back on the main board its star follows once the move lands, unless the deck already has its three MVPs.
        let wants_star = starred.filter(|_| from == Board::Deck);
        let capped = wants_star.is_some()
            && crate::deck_cards::mvp_count(&self.entries) >= crate::deck_cards::MAX_MVPS;
        let ticket = self.wait(Pending::UndoMove {
            card_id,
            from,
            swipe,
            taken,
            restar: wants_star.filter(|_| !capped),
        });
        let capped_toast = capped.then(|| {
            Effect::Toast(Toast::quick(
                ToastKind::Info,
                crate::screens::deck_cards::MVP_CAP_REACHED,
            ))
        });
        enter
            .into_iter()
            .chain([Effect::RestoreBoard {
                ticket,
                deck_id,
                card_id,
                board: from,
            }])
            .chain(capped_toast)
            .collect()
    }

    /// The undone mark of the newest move still out that `swipe` made, when the mark reads `undone`. `None` for a swipe that isn't a move, or whose card the deck didn't hold.
    fn waiting_move(&mut self, swipe: &RemoveAction, undone: bool) -> Option<&mut bool> {
        let RemoveAction::MoveBoard { card, from, to, .. } = swipe else {
            return None;
        };
        self.waiting.iter_mut().rev().find_map(|(_, p)| {
            if let Pending::Move {
                card_id,
                from: Some(left),
                to: went,
                undone: mark,
                ..
            } = p
                && *card_id == card.scryfall_data.id
                && left == from
                && went == to
                && *mark == undone
            {
                Some(mark)
            } else {
                None
            }
        })
    }

    /// The undo log entry for the move `swipe` made, once its undo failed with none taken off the log. A move still out goes back to logging itself as it lands, and one that didn't hold has none.
    fn unlogged_move(&mut self, swipe: &RemoveAction) -> Option<UndoAction> {
        if let Some(undone) = self.waiting_move(swipe, /* undone */ true) {
            *undone = false;
            return None;
        }
        let RemoveAction::MoveBoard {
            card,
            from,
            to,
            starred,
        } = swipe
        else {
            return None;
        };
        let card_id = card.scryfall_data.id;
        self.entry(card_id)
            .filter(|e| e.deck_card.board == *to)
            .map(|_| UndoAction::MovedBoard {
                card_id,
                card_name: card.scryfall_data.name.clone(),
                from: *from,
                starred: *starred,
            })
    }

    /// Settles a request that went through with no body.
    fn landed(&mut self, ticket: Ticket) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        match self.take(ticket) {
            Some(Pending::Remove {
                undo: Some(held), ..
            }) => {
                let ticket = self.wait(Pending::UndoRemove {
                    held: held.clone(),
                    taken: None,
                });
                vec![held.restore(ticket, deck_id)]
            }
            Some(Pending::Remove {
                entry: Some(entry), ..
            }) => {
                let baseline = *entry.deck_card.quantity;
                self.record_removal(deck_id, UndoAction::Removed { entry, baseline })
            }
            Some(Pending::TakeCopy {
                card_id,
                card_name,
                from,
                undone: false,
                ..
            }) => vec![Effect::RecordUndo {
                deck_id,
                action: took_one_entry(card_id, card_name, *from),
            }],
            Some(Pending::PutCopyBack { card_id, .. }) => self.copy_is_back(card_id),
            Some(Pending::Move {
                card_id,
                card_name,
                from: Some(from),
                starred,
                undone: false,
                ..
            }) => vec![Effect::RecordUndo {
                deck_id,
                action: UndoAction::MovedBoard {
                    card_id,
                    card_name,
                    from,
                    starred,
                },
            }],
            Some(Pending::Restar { card_id, at }) => {
                if let Some(entry) = self
                    .entries
                    .iter_mut()
                    .find(|e| e.card.scryfall_data.id == card_id)
                {
                    entry.deck_card.mvp_at = Some(at);
                }
                Vec::new()
            }
            Some(Pending::Reflag { card_id }) => {
                if let Some(entry) = self
                    .entries
                    .iter_mut()
                    .find(|e| e.card.scryfall_data.id == card_id)
                {
                    entry.deck_card.flagged = true;
                }
                Vec::new()
            }
            Some(Pending::UndoMove {
                card_id,
                from,
                restar,
                ..
            }) => {
                if let Some(entry) = self
                    .entries
                    .iter_mut()
                    .find(|e| e.card.scryfall_data.id == card_id)
                {
                    entry.deck_card.board = from;
                }
                self.settle_on_pile(card_id);
                // The star follows in a write of its own, now the card is back.
                let star = restar.map(|at| {
                    let ticket = self.wait(Pending::Restar { card_id, at });
                    Effect::RestoreStar {
                        ticket,
                        deck_id,
                        card_id,
                    }
                });
                std::iter::once(Effect::Confirm(Toast::quick(
                    ToastKind::Success,
                    UNDID_MOVE,
                )))
                .chain(star)
                .collect()
            }
            _ => Vec::new(),
        }
    }

    /// Puts an undone remove's card back in the entries, flagged at once when it was, with the flag's own write to follow. A card removed again while its restore was out stays out: its row goes to that remove, for its undo entry, marked when the server's row lacks its flag.
    fn restored(&mut self, ticket: Ticket, mut deck_card: DeckCard) -> Vec<Effect> {
        let Some(Pending::UndoRemove { held, .. }) = self.take(ticket) else {
            return Vec::new();
        };
        let card_id = held.card.scryfall_data.id;
        let reflag = crate::deck_cards::needs_reflag(held.flagged, &deck_card);
        let deck_id = deck_card.deck_id;
        deck_card.flagged |= reflag;
        let entry = DeckEntry {
            card: *held.card,
            deck_card,
        };
        if let Some((slot, unsaved_flag)) = self.removing_without_row(card_id) {
            *slot = Some(Box::new(entry));
            *unsaved_flag = reflag;
            return Vec::new();
        }
        match self
            .entries
            .iter_mut()
            .find(|e| e.card.scryfall_data.id == card_id)
        {
            Some(row) => *row = entry,
            None => self.entries.push(entry),
        }
        self.settle_on_pile(card_id);
        let flag = reflag.then(|| {
            let ticket = self.wait(Pending::Reflag { card_id });
            Effect::RestoreFlag {
                ticket,
                deck_id,
                card_id,
            }
        });
        // The card is back, so a removal of it this visit logged comes off the log.
        let logged = self.logged.contains(&card_id);
        let prune = logged.then(|| {
            self.logged.retain(|id| *id != card_id);
            self.prune(deck_id)
        });
        std::iter::once(Effect::Confirm(Toast::quick(
            ToastKind::Success,
            UNDID_REMOVE,
        )))
        .chain(flag)
        .chain(prune)
        .collect()
    }

    /// Puts `action` on `deck_id`'s log. A card this visit already logged a removal of has its
    /// older removals pruned, so the log keeps one removal per card.
    fn record_removal(&mut self, deck_id: Uuid, action: UndoAction) -> Vec<Effect> {
        let UndoAction::Removed { entry, .. } = &action else {
            return vec![Effect::RecordUndo { deck_id, action }];
        };
        let card_id = entry.card.scryfall_data.id;
        let again = self.logged.contains(&card_id);
        if !again {
            self.logged.push(card_id);
        }
        let mut effects = vec![Effect::RecordUndo { deck_id, action }];
        if again {
            effects.push(self.prune(deck_id));
        }
        effects
    }

    /// Drops from `deck_id`'s log the removals of cards the rows hold, and all but each card's
    /// newest removal.
    fn prune(&self, deck_id: Uuid) -> Effect {
        Effect::PruneUndo {
            deck_id,
            in_deck: self
                .entries
                .iter()
                .map(|e| e.card.scryfall_data.id)
                .collect(),
        }
    }

    /// The land and budget toasts for the change from `lands` lands and a `price` total.
    fn crossings(&self, lands: i32, price: f64) -> Vec<Effect> {
        let land =
            deck_signals::land_crossing(self.land_target, lands, self.land_count(), Crossing::Down);
        let budget = deck_signals::budget_crossing(self.budget, self.currency, price, self.price());
        [land, budget]
            .into_iter()
            .flatten()
            .map(|(level, text)| Effect::Toast(Toast::normal(kind_of(level), text)))
            .collect()
    }

    /// Lands on the main board, counting copies.
    fn land_count(&self) -> i32 {
        deck_signals::land_count(&self.entries)
    }

    /// The main board and command zone's total in the budget's currency.
    fn price(&self) -> f64 {
        deck_metrics::deck_price(&self.entries, &self.command_zone_cards, self.currency)
    }

    /// What the Deck drawer shows; `None` before the deck is in.
    #[must_use]
    pub fn drawer(&self) -> Option<DeckDrawer> {
        let profile = self.profile.as_ref()?;
        Some(drawer::of_deck(
            Verb::RemoveFrom,
            profile,
            &self.entries,
            &self.command_zone_cards,
        ))
    }

    /// The deck's entry for the printing `card_id`.
    fn entry(&self, card_id: Uuid) -> Option<&DeckEntry> {
        self.entries
            .iter()
            .find(|e| e.card.scryfall_data.id == card_id)
    }

    /// Takes a fresh ticket for `pending` and puts it on the waiting list.
    fn wait(&mut self, pending: Pending) -> Ticket {
        let ticket = self.generation.next_ticket();
        self.waiting.push((ticket, pending));
        ticket
    }

    /// The held-undo slot of a remove of `card_id` still out with no undo held yet, if there is one.
    fn held_remove(&mut self, card_id: Uuid) -> Option<&mut Option<HeldUndo>> {
        self.waiting
            .iter_mut()
            .rev()
            .find_map(|(_, pending)| match pending {
                Pending::Remove {
                    card_id: id,
                    undo: undo @ None,
                    ..
                } if *id == card_id => Some(undo),
                Pending::Load
                | Pending::Resync { .. }
                | Pending::Remove { .. }
                | Pending::TakeCopy { .. }
                | Pending::PutCopyBack { .. }
                | Pending::Move { .. }
                | Pending::Claim(_)
                | Pending::UndoRemove { .. }
                | Pending::UndoMove { .. }
                | Pending::Restar { .. }
                | Pending::Reflag { .. } => None,
            })
    }

    /// The row an undone remove of `card_id` is putting back, while its restore is out.
    fn restoring(&self, card_id: Uuid) -> Option<&HeldUndo> {
        self.waiting.iter().rev().find_map(|(_, pending)| {
            if let Pending::UndoRemove { held, .. } = pending
                && held.card.scryfall_data.id == card_id
            {
                Some(held)
            } else {
                None
            }
        })
    }

    /// The row slot of a remove of `card_id` still out that went without one, and its mark for a
    /// flag the server's row lacks: the card was off the deck, its restore not yet answered.
    fn removing_without_row(
        &mut self,
        card_id: Uuid,
    ) -> Option<(&mut Option<Box<DeckEntry>>, &mut bool)> {
        self.waiting.iter_mut().rev().find_map(|(_, pending)| {
            if let Pending::Remove {
                card_id: id,
                entry: entry @ None,
                unsaved_flag,
                ..
            } = pending
                && *id == card_id
            {
                Some((entry, unsaved_flag))
            } else {
                None
            }
        })
    }

    /// Takes back the undo held on a remove of `card_id` still out, leaving that remove to land as a plain one.
    fn take_held_undo(&mut self, card_id: Uuid) -> Option<HeldUndo> {
        self.waiting
            .iter_mut()
            .rev()
            .find_map(|(_, pending)| match pending {
                Pending::Remove {
                    card_id: id,
                    undo: undo @ Some(_),
                    ..
                } if *id == card_id => undo.take(),
                Pending::Load
                | Pending::Resync { .. }
                | Pending::Remove { .. }
                | Pending::TakeCopy { .. }
                | Pending::PutCopyBack { .. }
                | Pending::Move { .. }
                | Pending::Claim(_)
                | Pending::UndoRemove { .. }
                | Pending::UndoMove { .. }
                | Pending::Restar { .. }
                | Pending::Reflag { .. } => None,
            })
    }

    /// Takes the request holding `ticket` off the waiting list, if it is there.
    fn take(&mut self, ticket: Ticket) -> Option<Pending> {
        let at = self.waiting.iter().position(|(t, _)| *t == ticket)?;
        let pending = self.waiting.remove(at).1;
        if !matches!(
            pending,
            Pending::Load | Pending::Resync { .. } | Pending::Claim(_)
        ) {
            self.answered = self.answered.wrapping_add(1);
        }
        Some(pending)
    }

    /// Where the screen stands.
    #[must_use]
    pub fn status(&self) -> Status {
        match self.fetch {
            Fetch::Loading => Status::Loading,
            Fetch::Failed => Status::Failed,
            Fetch::Loaded if self.stack.is_empty() => Status::Empty,
            Fetch::Loaded => Status::Loaded,
        }
    }

    /// The line the empty card shows in place of a card ([`filtered_empty_note`]): `None` while
    /// cards show.
    #[must_use]
    pub fn empty_note(&self) -> Option<&'static str> {
        let board = self.board;
        filtered_empty_note(
            self.status() == Status::Empty,
            &self.filter,
            self.entries.iter().any(|e| board.holds(e.deck_card.board)),
        )
    }

    /// The deck being trimmed, once [`Action::Load`] has named it.
    #[must_use]
    pub fn deck_id(&self) -> Option<Uuid> {
        self.deck_id
    }

    /// The picked board.
    #[must_use]
    pub fn board(&self) -> BoardFilter {
        self.board
    }

    /// The place to park as the screen goes, for [`Action::Resume`] on the way back: a place
    /// still waiting for the deck stays as it was.
    #[must_use]
    pub fn parked(&self) -> Option<parked::ParkedRemove> {
        self.resume.clone().or_else(|| {
            let place = parked::ParkedRemove::of(&self.stack, self.board, &self.filter)?;
            Some(
                place
                    .with_kept(&self.kept_on)
                    .with_unlanded(self.unlanded()),
            )
        })
    }

    /// The cards swiped off, or one copy of them, whose write the server hasn't answered, an undone one left out.
    fn unlanded(&self) -> Vec<Uuid> {
        let mut unlanded = Vec::new();
        for (_, pending) in &self.waiting {
            if let Pending::Remove {
                card_id,
                undo: None,
                ..
            }
            | Pending::TakeCopy {
                card_id,
                undone: false,
                ..
            } = pending
            {
                unlanded.push(*card_id);
            }
        }
        unlanded
    }

    /// Whether a write or an undo of `card_id` is still out, so the rows don't yet say where the
    /// card ends up.
    #[must_use]
    pub fn unsettled(&self, card_id: Uuid) -> bool {
        self.waiting.iter().any(|(_, pending)| match pending {
            Pending::Remove { card_id: id, .. }
            | Pending::TakeCopy { card_id: id, .. }
            | Pending::PutCopyBack { card_id: id, .. }
            | Pending::Move { card_id: id, .. }
            | Pending::UndoMove { card_id: id, .. }
            | Pending::Reflag { card_id: id }
            | Pending::Restar { card_id: id, .. } => *id == card_id,
            Pending::UndoRemove { held, .. } => held.card.scryfall_data.id == card_id,
            Pending::Claim(
                RemoveAction::Remove { card, .. }
                | RemoveAction::RemoveOne { card, .. }
                | RemoveAction::MoveBoard { card, .. },
            ) => card.scryfall_data.id == card_id,
            Pending::Claim(RemoveAction::Keep) | Pending::Load | Pending::Resync { .. } => false,
        })
    }

    /// The deck and oracle id of the card an undo just brought back from `side`, when it came
    /// back from a remove: the removal tally the client takes back, if it hasn't flushed yet.
    #[must_use]
    pub fn undone_removal(&self, side: Direction) -> Option<(Uuid, Option<Uuid>)> {
        if side != Direction::Right {
            return None;
        }
        Some((self.deck_id?, self.current()?.scryfall_data.oracle_id))
    }

    /// The card filter the stack was last built with.
    #[must_use]
    pub fn filter(&self) -> &CardQueryBuilder {
        &self.filter
    }

    /// The name of the card `card_id`: a row of the deck, or a card a swipe took off it whose
    /// write is still out, for an error toast that names it.
    #[must_use]
    pub fn card_name(&self, card_id: Uuid) -> Option<&str> {
        let swiped = self
            .stack
            .history()
            .iter()
            .rev()
            .find_map(|action| match action {
                RemoveAction::Remove { card, .. }
                | RemoveAction::RemoveOne { card, .. }
                | RemoveAction::MoveBoard { card, .. } => {
                    Some(&**card).filter(|c| c.scryfall_data.id == card_id)
                }
                RemoveAction::Keep => None,
            });
        self.entries
            .iter()
            .map(|e| &e.card)
            .find(|c| c.scryfall_data.id == card_id)
            .or(swiped)
            .map(|c| c.scryfall_data.name.as_str())
    }

    /// The deck's entries as the screen's swipes have left them.
    #[must_use]
    pub fn entries(&self) -> &[DeckEntry] {
        &self.entries
    }

    /// The deck's profile, once the deck is in.
    #[must_use]
    pub fn profile(&self) -> Option<&DeckProfile> {
        self.profile.as_ref()
    }

    /// The cards in the deck's command zone.
    #[must_use]
    pub fn command_zone(&self) -> &[Card] {
        &self.command_zone_cards
    }

    /// Whether the stack holds no card.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// Whether a swipe this visit can still be undone.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.stack.has_history()
    }

    /// How many swipes stand, an undone one no longer counted: this visit's, with those of a
    /// parked place, which count while it still waits for the deck.
    #[must_use]
    pub fn swipes(&self) -> usize {
        let waiting = self.resume.as_ref().map(|parked| parked.history.len());
        waiting.unwrap_or_else(|| self.stack.history().len())
    }

    /// The card the details sheet and the card info describe, wrapping round the stack; `None` only when it is empty.
    #[must_use]
    pub fn current(&self) -> Option<&Card> {
        self.stack.current_wrapping()
    }

    /// The card under [`Self::current`], wrapping round the stack, whose stats load ahead.
    #[must_use]
    pub fn next(&self) -> Option<&Card> {
        self.stack.next_wrapping()
    }

    /// The cards a swipe stack draws: up to [`crate::stack::STACK_DEPTH`] from the cursor, without wrapping.
    #[must_use]
    pub fn window(&self) -> &[Card] {
        self.stack.window()
    }

    /// The stack's cards in order.
    #[must_use]
    pub fn cards(&self) -> &[Card] {
        self.stack.cards()
    }

    /// The cursor.
    #[must_use]
    pub fn index(&self) -> usize {
        self.stack.index()
    }
}

/// The line an empty pile shows in place of a card: [`NOTHING_ON_BOARD`] when the picked board
/// holds no card, whatever the filter, else [`NO_MATCHES`] when `filter` narrows the pile and so
/// hides every card the board holds. A non-empty pile, or one a board with cards emptied with no
/// filter on, gets `None`.
#[must_use]
pub fn filtered_empty_note(
    pile_empty: bool,
    filter: &CardQueryBuilder,
    board_has_cards: bool,
) -> Option<&'static str> {
    if !pile_empty {
        return None;
    }
    if !board_has_cards {
        return Some(NOTHING_ON_BOARD);
    }
    (!filter.is_empty()).then_some(NO_MATCHES)
}

/// Sets the row of `card_id` to `copies`, when `entries` hold one.
fn set_copies(entries: &mut [DeckEntry], card_id: Uuid, copies: &Quantity) {
    let mut rows = entries.iter_mut();
    if let Some(row) = rows.find(|e| e.card.scryfall_data.id == card_id) {
        row.deck_card.quantity = copies.clone();
    }
}

/// The undo log entry for one copy taken of a card the deck held `baseline` of.
fn took_one_entry(card_id: Uuid, card_name: String, baseline: i32) -> UndoAction {
    UndoAction::QuantityChanged {
        card_id,
        card_name,
        net: -1,
        baseline,
    }
}

/// The toast for an undo the deck cards view's Undo already did.
fn already_changed() -> Vec<Effect> {
    vec![Effect::Toast(Toast::quick(
        ToastKind::Info,
        ALREADY_CHANGED,
    ))]
}

/// The toast kind for a deck signal's level.
fn kind_of(level: Level) -> ToastKind {
    match level {
        Level::Info => ToastKind::Info,
        Level::Warning => ToastKind::Warning,
    }
}
