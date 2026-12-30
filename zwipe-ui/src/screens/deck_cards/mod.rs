//! The deck cards view: one deck's cards in groups, with the featured strip, Quick add, quantities, board moves, printings, MVP stars, Undo and Reset filter.
//!
//! The client keeps a [`State`] while the screen is up and sends [`Action::Load`] with the deck's id and its remembered filter when it opens. The filter and group pass and the featured strip come from [`crate::deck_cards`], the land and budget toasts from [`crate::deck_signals`]. The card filter belongs to the client: the shared filter sheet edits it, and the client hands it in with [`Action::Filter`] each time the filter is applied, which is when the model asks for [`Effect::Refilter`] and when the sheet applies. The undo log belongs to the client too: the model records entries with [`Effect::RecordUndo`], and the client pops the newest and hands it in with [`Action::Undo`]. Which row is expanded, the image preview, the detail pane, drag to move, row art, whether the filter or printing sheet is up and the rows' drawing stay in the client.

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::mem;
use std::time::Duration;

use chrono::{DateTime, Utc};
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::card::search_card::cards::Cards;
use zwipe_core::domain::card::search_card::group_cards::GroupByOption;
use zwipe_core::domain::deck::validate_deck::{DeckCommandZone, validate_deck};
use zwipe_core::domain::deck::{
    Board, Deck, DeckCard, DeckEntry, DeckProfile, Quantity, TargetKind, deck_metrics,
};
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::deck::HttpUpdateDeckProfile;
use zwipe_core::http::contracts::deck_card::{HttpCreateDeckCard, HttpPatchDeckCard};

use crate::card::default_printing;
use crate::deck::command_zone::Slot;
use crate::deck::copies;
use crate::deck_cards::closed_search::ClosedSearch;
use crate::deck_cards::keys::{RowInfo, RowKind};
use crate::deck_cards::{self, Boards, Display, Logged, Write, Zone};
use crate::deck_signals::{self, Crossing, Level};
use crate::filter::draft;
use crate::generation::{Generation, Ticket};
use crate::screens::printing_sheet;
use crate::stores::undo::{UndoAction, create_board_field};
use crate::toast::{Line, Toast, ToastKind, keep_one};
use crate::{send_to, timing};

/// The screen's title.
pub const TITLE: &str = "Cards";

/// The line in place of a deck that failed to load, on its Cards, its Profile and the web's deck page.
pub const LOAD_FAILED: &str = "Couldn't load this deck";

/// The hint's title.
pub const HINT_TITLE: &str = "Browsing your deck";

/// The Quick add row's label.
pub const QUICK_ADD: &str = "Quick add";

/// The Quick add input's placeholder.
pub const QUICK_ADD_PLACEHOLDER: &str = "Search a card to add";

/// The one result chip while a search waits or is out.
pub const SEARCHING: &str = "Searching…";

/// The one result chip when the search found nothing.
pub const NO_RESULTS: &str = "No results";

/// The Group by row's label.
pub const GROUP_BY: &str = "Group";

/// The Boards row's label.
pub const BOARDS: &str = "Boards";

/// The Show row's label.
pub const SHOW: &str = "Show";

/// The Show chip for the tokens section.
pub const TOKENS: &str = "Tokens";

/// The Show chip for the command zone's pinned groups.
pub const COMMAND_ZONE: &str = "Command zone";

/// The Show chip for row art, which the client keeps.
pub const ART: &str = "Art";

/// The featured strip's role for a starred card.
pub const MVP: &str = "MVP";

/// The line under the chip rows when the main board shows nothing.
pub const NO_CARDS: &str = "No cards";

/// The Back button, to where the user came from.
pub const BACK: &str = "Back";

/// The button that opens Add cards.
pub const ADD: &str = "Add";

/// The button that opens Remove cards.
pub const REMOVE: &str = "Remove";

/// The button that opens the filter sheet.
pub const FILTER: &str = "Filter";

/// The button that walks the undo log back, shown while it holds an entry.
pub const UNDO: &str = "Undo";

/// The button that clears the filter, shown while one is on.
pub const RESET_FILTER: &str = "Reset filter";

/// The words for a filter that is on. A remembered filter is not toasted when the deck loads; the dock shows it.
pub const FILTER_ACTIVE: &str = "Filter is active";

/// The toast for an undo entry the deck has moved past.
pub const ALREADY_CHANGED: &str = "Already changed";

/// The toast when an undo would star a fourth MVP, in the server's words.
pub const MVP_CAP_REACHED: &str = "This deck already has 3 MVPs";

/// The collapse key of the tokens section.
pub const TOKENS_KEY: &str = "Tokens";

/// The collapse key of the lands section.
pub const LANDS_KEY: &str = "Lands";

/// The collapse key of the maybeboard section.
pub const MAYBEBOARD_KEY: &str = "Maybeboard";

/// The collapse key of the sideboard section.
pub const SIDEBOARD_KEY: &str = "Sideboard";

/// The Boards chips in the order they draw.
pub const BOARD_CHIPS: [Board; 3] = [Board::Deck, Board::Maybeboard, Board::Sideboard];

/// A Boards chip's words.
#[must_use]
pub fn board_label(board: Board) -> &'static str {
    match board {
        Board::Deck => "Main",
        Board::Maybeboard => "Maybe",
        Board::Sideboard => "Side",
    }
}

/// The toast after Quick add adds `name`.
#[must_use]
pub fn added(name: &str) -> String {
    format!("Added {name}")
}

/// The toast after a move to the mainboard, from any screen.
pub const MOVED_TO_MAINBOARD: &str = "Moved to mainboard";

/// The toast after a row's move to `board`, which takes all its copies: "Moved 8 Mountain to the
/// maybeboard". The words are the copy's (mainboard), not the board's wire name (deck).
#[must_use]
pub fn moved_to(copies: i32, card_name: &str, board: Board) -> String {
    let to = match board {
        Board::Deck => "mainboard",
        Board::Maybeboard => "maybeboard",
        Board::Sideboard => "sideboard",
    };
    format!("Moved {copies} {card_name} to the {to}")
}

/// The error after the server refuses a row's move to `board`: "Couldn't move Mountain to the
/// maybeboard".
#[must_use]
pub fn move_failed(card_name: &str, board: Board) -> String {
    let to = match board {
        Board::Deck => "mainboard",
        Board::Maybeboard => "maybeboard",
        Board::Sideboard => "sideboard",
    };
    format!("Couldn't move {card_name} to the {to}")
}

/// The error after the server refuses a star (`on`) or its removal: "Couldn't star Sol Ring".
#[must_use]
pub fn star_failed(card_name: &str, on: bool) -> String {
    let verb = if on { "star" } else { "unstar" };
    format!("Couldn't {verb} {card_name}")
}

/// The error after the server refuses a flag (`on`) or its removal: "Couldn't flag Sol Ring".
#[must_use]
pub fn flag_failed(card_name: &str, on: bool) -> String {
    let verb = if on { "flag" } else { "unflag" };
    format!("Couldn't {verb} {card_name}")
}

/// The error after the server refuses a change to a row's copies: "Couldn't change Sol Ring's
/// copies".
#[must_use]
pub fn copies_failed(card_name: &str) -> String {
    format!("Couldn't change {card_name}'s copies")
}

/// A card group's header: `label` and its copy count, or the count alone for a color group, whose pips stand in for the label.
#[must_use]
pub fn group_title(label: &str, copies: i32) -> String {
    if label.is_empty() {
        format!("({copies})")
    } else {
        format!("{label} ({copies})")
    }
}

/// The lands section's header, counting copies.
#[must_use]
pub fn lands_title(copies: i32) -> String {
    format!("Lands ({copies})")
}

/// The tokens section's header, counting tokens.
#[must_use]
pub fn tokens_title(count: usize) -> String {
    format!("Tokens ({count})")
}

/// The maybeboard section's header, counting copies.
#[must_use]
pub fn maybeboard_title(copies: i32) -> String {
    format!("Maybeboard ({copies})")
}

/// The sideboard section's header, counting copies.
#[must_use]
pub fn sideboard_title(copies: i32) -> String {
    format!("Sideboard ({copies})")
}

/// One stack of the Stacks view: a section of the List with its rows as the stack's cards.
#[derive(Debug, Clone, PartialEq)]
pub struct StackGroup {
    /// The fold key the List's section uses, so a fold carries between the views.
    pub key: String,
    /// The header, as the List's section reads it.
    pub title: String,
    /// Pips in place of the header, for a color group.
    pub pips: Option<Vec<zwipe_core::domain::card::scryfall_data::colors::Color>>,
    /// The cards, top to bottom, each with its copies and what its details offer.
    pub rows: Vec<RowInfo>,
}

/// The Quick add search for `query`: cards whose name holds the trimmed query, synergy off, skipped cards included, the closest names first and the most played first within each (`CardSortKey::BestMatch`), [`timing::QUICK_ADD_LIMIT`] at most. The server leaves out cards already in the deck.
#[must_use]
pub fn quick_add_query(query: &str) -> CardQueryBuilder {
    let mut builder = CardQueryBuilder::with_name_contains(query.trim());
    builder
        .set_synergy(false)
        .set_include_skipped(true)
        .set_sort(CardSortKey::BestMatch)
        .set_limit(timing::QUICK_ADD_LIMIT);
    builder
}

/// [`quick_add_query`] for `deck`: within the deck's [`identity_limit`](crate::add::identity_limit) when it has one, so Quick add offers only cards the deck can hold, as Add does.
#[must_use]
pub fn quick_add_query_for(query: &str, deck: Option<&Deck>) -> CardQueryBuilder {
    let mut builder = quick_add_query(query);
    if let Some(colors) = deck.and_then(crate::add::identity_limit) {
        builder.set_color_identity_within(colors);
    }
    builder
}

/// The Quick add chip when the search names a card the deck already holds: "Sol Ring is already in this deck".
#[must_use]
pub fn already_in_deck(card_name: &str) -> String {
    format!("{card_name} is already in this deck")
}

/// The name of the deck's card a Quick add search for `query` means, when the server found nothing new: one named exactly that in any case, else one whose name starts with it, else one whose name holds it. `None` for a blank query or no such card. The server leaves the deck's own cards out of the search, so this says why it came back empty.
#[must_use]
pub fn in_deck<'a>(query: &str, entries: &'a [DeckEntry]) -> Option<&'a str> {
    let wanted = query.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    let names = || entries.iter().map(|e| e.card.scryfall_data.name.as_str());
    names()
        .find(|name| name.to_lowercase() == wanted)
        .or_else(|| names().find(|name| name.to_lowercase().starts_with(&wanted)))
        .or_else(|| names().find(|name| name.to_lowercase().contains(&wanted)))
}

/// The deck's card a Quick add search for `query` names in full, in any case. The server leaves the deck's own cards out of the search, so its matches are other cards whose names hold this one ("Mountain Valley" for "Mountain"): the pane says the deck has the named card, and Enter picks none of the others.
#[must_use]
pub fn named_in_deck<'a>(query: &str, entries: &'a [DeckEntry]) -> Option<&'a str> {
    let wanted = query.trim().to_lowercase();
    entries
        .iter()
        .map(|e| e.card.scryfall_data.name.as_str())
        .find(|name| name.to_lowercase() == wanted)
}

/// The command zone slots a profile names, each with its card's printing: commander, signature spell, partner, background.
#[must_use]
pub fn zone_requests(profile: &DeckProfile) -> Vec<(Slot, Uuid)> {
    [
        (Slot::Commander, profile.commander_id),
        (Slot::SignatureSpell, profile.signature_spell_id),
        (Slot::Partner, profile.partner_commander_id),
        (Slot::Background, profile.background_id),
    ]
    .into_iter()
    .filter_map(|(slot, id)| id.map(|id| (slot, id)))
    .collect()
}

/// Whether a page holds the featured cards' place with shapes. Once the deck is in, `featured` is
/// how many cards it features. Until then the profile says whether there is a command zone card,
/// and before the profile a deck is taken to have one, as most do.
#[must_use]
pub fn holds_featured(profile: Option<&DeckProfile>, featured: Option<usize>) -> bool {
    featured.map_or_else(
        || profile.is_none_or(|profile| !zone_requests(profile).is_empty()),
        |count| count > 0,
    )
}

/// Whether the Show row's shapes hold the Command zone chip's place while the deck loads: its
/// `profile` says the format has a command zone, or that the zone holds a card anyway, as
/// [`Zone::offers_chip`] says once the zone is in. Before the profile a deck is taken to have one,
/// as most do.
#[must_use]
pub fn holds_zone_chip(profile: Option<&DeckProfile>) -> bool {
    profile.is_none_or(|profile| {
        profile.format.is_some_and(|format| format.has_commander())
            || !zone_requests(profile).is_empty()
    })
}

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Destination {
    /// Wherever the user came from, from Back.
    Previous,
    /// Add cards for this deck.
    AddCards(Uuid),
    /// Remove cards for this deck.
    RemoveCards(Uuid),
    /// The deck list, in place of a screen whose deck is gone.
    DeckList,
}

/// Which write a request is, for the client's telemetry name and its reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    /// A quantity burst's write.
    ChangeQuantity,
    /// An undone quantity change's write, which goes out as a burst does.
    UndoQuantity,
    /// A row's move to another board.
    MoveBoard,
    /// A star or unstar.
    ToggleMvp,
    /// A flag or unflag.
    ToggleFlag,
    /// A printing picked from the printing sheet.
    ChangePrinting,
    /// The reversing call of an Undo.
    Undo,
    /// A Quick add result's add, reported under the Quick add component.
    QuickAddCard,
}

impl Op {
    /// The telemetry name the client reports a failure under.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::ChangeQuantity | Self::UndoQuantity => "change_quantity",
            Self::MoveBoard => "move_board",
            Self::ToggleMvp => "toggle_mvp",
            Self::ToggleFlag => "toggle_flag",
            Self::ChangePrinting => "change_printing",
            Self::Undo => "undo",
            Self::QuickAddCard => "quick_add_card",
        }
    }
}

/// What floats over the Quick add input while the query is long enough to search.
#[derive(Debug, Clone, PartialEq)]
pub enum QuickAddResults {
    /// The search waits out its debounce or is out: one [`SEARCHING`] chip.
    Searching,
    /// The search found nothing: one [`NO_RESULTS`] chip.
    Empty,
    /// The search found nothing new, and this card of the deck answers it: one [`already_in_deck`] chip, in place of [`NO_RESULTS`].
    InDeck(String),
    /// The cards found, in the search's order, each a chip.
    Found(Vec<Card>),
}

/// What a row draws from its entry: copies, board and star.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Row {
    /// Its copies.
    pub quantity: i32,
    /// Its board.
    pub board: Board,
    /// Whether it is starred.
    pub mvp: bool,
}

/// What a user does on the deck cards view, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Opens the screen for `deck_id` under the filter the client remembered for it, fetching the deck and its tokens.
    Load {
        /// The deck to show.
        deck_id: Uuid,
        /// The filter the client holds for this deck's cards.
        filter: Box<CardQueryBuilder>,
    },
    /// Back to the screen: the view comes back as [`State::place`] gave it when the screen went, over the deck as it loads.
    Return(Box<Place>),
    /// The profile arrived partway through the [`Effect::FetchDeck`] holding `ticket`, for the header.
    ProfileLoaded {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// The deck's profile.
        profile: Box<DeckProfile>,
    },
    /// The [`Effect::FetchDeck`] holding `ticket` finished. The deck brings its profile, for a load with no [`Action::ProfileLoaded`] before it.
    Loaded {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// The deck.
        deck: Box<Deck>,
        /// The deck's command zone, from [`Zone::of_deck`].
        zone: Box<Zone>,
    },
    /// The deck's tokens arrived for the [`Effect::FetchTokens`] holding `ticket`. A failed fetch hands back an empty list.
    TokensLoaded {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// The tokens the deck's cards make.
        tokens: Vec<Card>,
    },
    /// The request holding `ticket` failed. The client has already reported it, and raised its error toast unless the request was quiet or the page says it.
    Failed {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// The request holding `ticket` found no deck: the server no longer has it. The client has already reported it and raised its toast.
    Gone {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
    /// The client's filter as it stands after an apply or an [`Effect::Refilter`]; the main board's groups follow it.
    Filter(Box<CardQueryBuilder>),
    /// Picks how the main board groups.
    PickGroupBy(GroupByOption),
    /// Turns a Boards chip on or off; turning the last one off turns Main back on.
    ToggleBoard(Board),
    /// Turns the tokens section on or off.
    ToggleTokens,
    /// Turns the command zone's pinned groups on or off.
    ToggleCommandZone,
    /// Narrows the list to the flagged cards, or widens it back.
    ToggleFlaggedOnly,
    /// Opens or collapses the section with this key.
    ToggleSection(String),
    /// The fold-all button: collapses every section under `keys`, or opens every one when `collapsed` is false.
    SetSections {
        /// The sections on screen.
        keys: Vec<String>,
        /// Whether they end up collapsed.
        collapsed: bool,
    },
    /// The Quick add input reads `query`. A trimmed query of [`timing::QUICK_ADD_MIN_CHARS`] characters or more waits out the debounce and searches; a shorter one closes the results.
    Type(String),
    /// The Quick add clear button: empties the input and the results.
    ClearQuickAdd,
    /// Back over the results: closes them and keeps the text, as the web's Escape does. The next edit opens them again.
    CloseQuickAdd,
    /// The debounce holding `ticket` is over.
    Debounced {
        /// The ticket from the [`Effect::Debounce`] this answers.
        ticket: Ticket,
    },
    /// The Quick add search holding `ticket` found these cards.
    Searched {
        /// The ticket from the [`Effect::SearchCards`] this answers.
        ticket: Ticket,
        /// The cards found.
        cards: Vec<Card>,
    },
    /// Adds a Quick add result to the main board. It clears the search and closes the results at once, and joins the deck when the server confirms.
    AddCard(Box<Card>),
    /// The [`Effect::FetchPrintings`] holding `ticket` brought the card's printings.
    PrintingsLoaded {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// Every printing of the card.
        printings: Vec<Card>,
    },
    /// The [`Effect::CreateCard`] holding `ticket` created this deck card.
    Created {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// The deck card the server created.
        deck_card: Box<DeckCard>,
    },
    /// The [`Effect::PatchCard`] holding `ticket` went through.
    Patched {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// The deck card as the server holds it.
        deck_card: Box<DeckCard>,
    },
    /// The [`Effect::DeleteCard`] holding `ticket` went through.
    Deleted {
        /// The ticket from the effect this answers.
        ticket: Ticket,
    },
    /// The [`Effect::UndoSend`] holding `ticket` found the card moved or gone, and left it.
    UndoLeftAlone {
        /// The ticket from the effect this answers.
        ticket: Ticket,
    },
    /// The [`Effect::PatchProfile`] holding `ticket` went through.
    ProfilePatched {
        /// The ticket from the effect this answers.
        ticket: Ticket,
    },
    /// A row's quantity tap: `delta` copies on the card with this printing id. The row changes at once; the server hears the burst's net once taps stop for [`timing::QUANTITY_FLUSH`].
    ChangeQuantity {
        /// The card's printing id.
        card_id: Uuid,
        /// The copies to add, negative to take away.
        delta: i32,
    },
    /// Moves a row to another board.
    MoveTo {
        /// The card's printing id.
        card_id: Uuid,
        /// The board it moves to.
        board: Board,
    },
    /// Stars or unstars a row. `now` is the optimistic star time until the server's lands.
    ToggleMvp {
        /// The card's printing id.
        card_id: Uuid,
        /// The time now.
        now: DateTime<Utc>,
    },
    /// Flags or unflags a row.
    ToggleFlag {
        /// The card's printing id.
        card_id: Uuid,
    },
    /// A row's printings button: the printing sheet opens on `card`, in the command zone `slot` or, with `None`, as a deck card.
    OpenPrintings {
        /// The card whose printings to list.
        card: Box<Card>,
        /// The command zone slot the card sits in, if any.
        slot: Option<Slot>,
    },
    /// The printing sheet saved this printing for the card it was opened on.
    PickPrinting(Box<Card>),
    /// The printing sheet saved this copy, a printing in a finish, for the deck card it was opened
    /// on; a command zone card takes the printing alone.
    PickCopy(Box<Card>, CardFinish),
    /// The client popped this entry off the deck's undo log; Undo reverses it, or says [`ALREADY_CHANGED`] when the deck has moved past it.
    Undo(Box<UndoAction>),
    /// Clears the filter.
    ResetFilter,
    /// Goes back to where the user came from.
    Back,
    /// Opens Add cards.
    OpenAdd,
    /// Opens Remove cards.
    OpenRemove,
    /// The screen is going away: every burst still waiting writes at once.
    Leave,
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone)]
pub enum Effect {
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Fetches the deck, whose reply holds its profile and command zone cards; answers with [`Action::Loaded`] or [`Action::Failed`].
    FetchDeck {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck to fetch.
        deck_id: Uuid,
    },
    /// Fetches the deck's tokens quietly; answers with [`Action::TokensLoaded`], with an empty list on failure.
    FetchTokens {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
    },
    /// Waits `wait`, then answers with [`Action::Debounced`] carrying `ticket`.
    Debounce {
        /// The ticket to hand back.
        ticket: Ticket,
        /// How long to wait.
        wait: Duration,
    },
    /// Records a search for usage, then searches the deck's cards quietly; answers with [`Action::Searched`] or [`Action::Failed`].
    SearchCards {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck searched for.
        deck_id: Uuid,
        /// The search, from [`quick_add_query`].
        query: Box<CardQuery>,
    },
    /// Fetches every printing of the card `oracle_id` names, for Quick add to land the cheapest regular one; answers with [`Action::PrintingsLoaded`] or [`Action::Failed`].
    FetchPrintings {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The card's oracle id.
        oracle_id: Uuid,
    },
    /// Creates a deck card; answers with [`Action::Created`] or [`Action::Failed`].
    CreateCard {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's oracle id, which its writes go out in order by; `None` if it has none.
        card: Option<Uuid>,
        /// The request.
        request: Box<HttpCreateDeckCard>,
        /// Which write this is.
        op: Op,
    },
    /// Patches a deck card; answers with [`Action::Patched`] or [`Action::Failed`].
    PatchCard {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing id.
        card_id: Uuid,
        /// The card's oracle id, which its writes go out in order by; `None` for a printing change.
        card: Option<Uuid>,
        /// The request.
        request: Box<HttpPatchDeckCard>,
        /// Which write this is.
        op: Op,
    },
    /// Takes back what a Send to added to another deck: reads the card's row there, then lowers
    /// it by `copies` or deletes it ([`send_to::send_undo`]); answers with [`Action::Deleted`],
    /// [`Action::UndoLeftAlone`] when the row moved boards or left, or [`Action::Failed`].
    UndoSend {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck the card went to.
        deck_id: Uuid,
        /// The card's printing id.
        card_id: Uuid,
        /// The board it went to.
        board: Board,
        /// The copies it sent.
        copies: i32,
    },
    /// Deletes a deck card; answers with [`Action::Deleted`] or [`Action::Failed`].
    DeleteCard {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing id.
        card_id: Uuid,
        /// The card's oracle id, which its writes go out in order by; `None` if the row is gone.
        card: Option<Uuid>,
        /// Which write this is.
        op: Op,
    },
    /// Patches the deck's profile; answers with [`Action::ProfilePatched`] or [`Action::Failed`].
    PatchProfile {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The request.
        request: Box<HttpUpdateDeckProfile>,
        /// Which write this is.
        op: Op,
    },
    /// Writes a burst the screen leaves behind, detached from the screen: a [`Write::Delete`] deletes the card, a [`Write::Set`] patches its quantity; answers with [`Action::Deleted`], [`Action::Patched`] or [`Action::Failed`]. Reported as `flush_quantity`.
    Flush {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck.
        deck_id: Uuid,
        /// The card's printing id.
        card_id: Uuid,
        /// The card's oracle id, which its writes go out in order by; `None` if the row is gone.
        card: Option<Uuid>,
        /// What to write.
        write: Write,
        /// Which write this is.
        op: Op,
    },
    /// Records a deliberate removal for suggestions: the deck and the removed card's oracle id.
    RecordRemoval {
        /// The deck.
        deck_id: Uuid,
        /// The removed card's oracle id, if it had one.
        oracle_id: Option<Uuid>,
    },
    /// Takes back a removal an undo reversed, pending or already flushed: the deck and the card's oracle id.
    TakeBackRemoval {
        /// The deck.
        deck_id: Uuid,
        /// The card's oracle id, if it had one.
        oracle_id: Option<Uuid>,
    },
    /// Pushes this entry onto the deck's undo log.
    RecordUndo(Box<UndoAction>),
    /// A row's printing changed from `old_id` to `new_id`; the client moves what it keys by the old id (the open details, the reveal) to the new one, so the drawer stays on the card.
    PrintingSwapped {
        /// The printing before.
        old_id: Uuid,
        /// The printing now.
        new_id: Uuid,
    },
    /// Takes the newest [`UndoAction::Removed`] entry for this card off the undo log, after its delete failed.
    ForgetRemoval {
        /// The card's printing id.
        card_id: Uuid,
    },
    /// Takes the newest [`UndoAction::QuantityChanged`] entry for this card with this `net` and `baseline` off the undo log: a burst's entry that a later tap replaces, or whose write failed.
    ForgetQuantityChange {
        /// The card's printing id.
        card_id: Uuid,
        /// The entry's net change in copies.
        net: i32,
        /// The entry's copies before the burst.
        baseline: i32,
    },
    /// Clears the client's filter.
    ClearFilter,
    /// Bumps the client's filter counter: the filter sheet's sections reset their typed searches, and the client hands the filter back in with [`Action::Filter`].
    Refilter,
    /// Collapses the expanded row.
    Collapse,
    /// Opens the printing sheet on [`State::printing`].
    OpenPrintings,
    /// Goes to this screen.
    Navigate(Destination),
    /// Goes to this screen in place of the current one, so Back skips a screen with nothing left to show.
    Replace(Destination),
    /// Raises this toast.
    Toast(Toast),
}

impl Effect {
    /// Whether the client must still perform this once the page has gone: a change on its way to
    /// the server and the undo entries it settles. What the page draws, reads or says stops with
    /// it.
    #[must_use]
    pub fn outlives_screen(&self) -> bool {
        match self {
            Self::CreateCard { .. }
            | Self::PatchCard { .. }
            | Self::DeleteCard { .. }
            | Self::UndoSend { .. }
            | Self::PatchProfile { .. }
            | Self::Flush { .. }
            | Self::RecordRemoval { .. }
            | Self::TakeBackRemoval { .. }
            | Self::ForgetRemoval { .. }
            | Self::ForgetQuantityChange { .. }
            | Self::FetchPrintings { .. }
            | Self::RecordUndo(_) => true,
            Self::OfferHint(_)
            | Self::FetchDeck { .. }
            | Self::FetchTokens { .. }
            | Self::Debounce { .. }
            | Self::SearchCards { .. }
            | Self::PrintingSwapped { .. }
            | Self::ClearFilter
            | Self::Refilter
            | Self::Collapse
            | Self::OpenPrintings
            | Self::Navigate(_)
            | Self::Replace(_)
            | Self::Toast(_) => false,
        }
    }
}

/// Which of an action's effects raise a toast, for [`keep_one`].
fn toast_line(effect: &Effect) -> Option<Line<'_>> {
    if let Effect::Toast(toast) = effect {
        Some(Line::Toast(toast))
    } else {
        None
    }
}

/// A burst of quantity taps on one card, waiting out its debounce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Burst {
    card_id: Uuid,
    /// The card's oracle id, kept for the write in case the burst takes the row off.
    card: Option<Uuid>,
    /// The copies before the burst: the delete threshold and the rollback target.
    baseline: i32,
    /// The taps' net change.
    delta: i32,
    /// The newest tap's debounce.
    ticket: Ticket,
    /// The burst's entry on the undo log, put there as its recorded taps change the row, so Undo reaches the burst before its write does. `None` for an undo's own taps, or once Undo took the entry or the taps cancelled out.
    logged: Option<Logged>,
    /// Which write this is: [`Op::UndoQuantity`] when its newest tap is an undo's.
    op: Op,
}

/// The effect that takes `logged`, `card_id`'s burst entry, off the undo log.
fn forget(logged: Logged, card_id: Uuid) -> Effect {
    Effect::ForgetQuantityChange {
        card_id,
        net: logged.net,
        baseline: logged.baseline,
    }
}

impl Burst {
    /// The burst's absolute target, `None` when it leaves `i32`.
    fn target(&self) -> Option<i32> {
        self.baseline.checked_add(self.delta)
    }
}

/// A request waiting for its reply.
#[derive(Debug, Clone, PartialEq)]
enum Pending {
    Deck,
    Tokens,
    Search,
    QuickAdd {
        card: Box<Card>,
        /// The result picked, whose printing `card` may have replaced.
        picked: Uuid,
    },
    /// A burst's delete. `removed` is the row it took off, to put back on failure.
    Delete {
        card_id: Uuid,
        removed: Option<Box<DeckEntry>>,
        baseline: i32,
    },
    /// A burst's quantity write. `logged` is the burst's undo entry, taken back off if the write fails.
    Quantity {
        card_id: Uuid,
        baseline: i32,
        logged: Option<Logged>,
    },
    Move {
        card_id: Uuid,
        from: Board,
        /// Its star time before the move, put back if the server refuses it.
        mvp_at: Option<DateTime<Utc>>,
        /// Undo's follow-up once the move lands.
        then: Box<AfterMove>,
    },
    Mvp {
        card_id: Uuid,
        before: Option<DateTime<Utc>>,
        record: bool,
        /// Undo's toast, raised once the server takes the patch.
        toast: Option<String>,
    },
    Flag {
        card_id: Uuid,
        before: bool,
        record: bool,
        /// Undo's toast, raised once the server takes the patch.
        toast: Option<String>,
    },
    Printing {
        old: Box<Card>,
        old_finish: CardFinish,
        new: Box<Card>,
        finish: CardFinish,
    },
    ZonePrinting {
        slot: Slot,
        old: Box<Card>,
        new: Box<Card>,
    },
    /// A Quick add pick waiting on its printings.
    QuickAddPrintings(Box<Card>),
    /// Undo's re-create of a removed card. `flagged` is the removed row's flag, which the create can't carry: a flagged row is flagged again by a patch once it lands.
    Recreate {
        card_id: Uuid,
        flagged: bool,
    },
    /// An undo call whose reply changes nothing.
    Quiet,
}

/// The Quick add input and its search.
#[derive(Debug, Default, Clone, PartialEq)]
struct QuickAdd {
    query: String,
    /// The edit whose debounce or search may still land.
    waiting: Option<Ticket>,
    searching: bool,
    open: bool,
    results: Vec<Card>,
    /// What the last pick closed, until its add lands or the box is typed in.
    closed: Option<ClosedSearch>,
}

/// The ticket of the first write among `effects`.
fn first_write(effects: &[Effect]) -> Option<Ticket> {
    effects.iter().find_map(|e| {
        if let Effect::PatchCard { ticket, .. }
        | Effect::DeleteCard { ticket, .. }
        | Effect::UndoSend { ticket, .. }
        | Effect::CreateCard { ticket, .. }
        | Effect::PatchProfile { ticket, .. }
        | Effect::Flush { ticket, .. } = e
        {
            Some(*ticket)
        } else {
            None
        }
    })
}

/// An undo on its way to the server.
#[derive(Debug, Clone, PartialEq)]
struct Undoing {
    /// The write (or the debounce before it) the undo waits on.
    ticket: Ticket,
    /// The entry, to put back on the log if the write fails.
    action: UndoAction,
    /// The undo's toast, raised when the write lands; a move and a star raise their own.
    toast: Option<String>,
}

/// What a move does once the server has taken it: a recorded move's undo entry and its toast, or
/// an undo's move back's toast and star.
#[derive(Debug, Clone, Default, PartialEq)]
struct AfterMove {
    /// The toast, raised only when the move lands.
    toast: Option<String>,
    /// The undo entry a recorded move leaves, recorded only when the move lands, so a refused
    /// move leaves nothing to undo.
    undo: Option<Box<UndoAction>>,
    /// The star to put back, in a write of its own, so a refused star can't take the move with it.
    restar: Option<DateTime<Utc>>,
    /// Whether the star stays off because the deck already has its three MVPs.
    capped: bool,
}

/// The Show chips' toggles: the tokens section, the command zone's pinned groups, and the list
/// narrowed to the flagged cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shown {
    tokens: bool,
    command_zone: bool,
    flagged_only: bool,
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            tokens: false,
            command_zone: true,
            flagged_only: false,
        }
    }
}

impl Shown {
    fn toggle_tokens(&mut self) -> Vec<Effect> {
        self.tokens = !self.tokens;
        Vec::new()
    }

    fn toggle_command_zone(&mut self) -> Vec<Effect> {
        self.command_zone = !self.command_zone;
        Vec::new()
    }

    fn toggle_flagged_only(&mut self) -> Vec<Effect> {
        self.flagged_only = !self.flagged_only;
        vec![Effect::Collapse, Effect::Refilter]
    }
}

/// The view the user set on the deck cards view: the grouping, the boards and toggles shown, the folded groups and the card the printing sheet is on. The client keeps it as the screen goes, so Back to a card, a set or a search finds the deck as it was left.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    group_by: GroupByOption,
    boards: Boards,
    shown: Shown,
    collapsed: HashSet<String>,
    printing: Option<(Card, Option<Slot>)>,
}

/// The deck cards view for one visit. Starts loading with no deck; send [`Action::Load`] to start the fetches.
///
/// Every request and debounce takes a fresh [`Ticket`] from one [`Generation`] and waits in a list keyed by it, so each reply finds its own request, and a reply after a newer [`Action::Load`] changes nothing. The deck's entries are the source of truth for every list; edits change them at once and roll back when the server refuses. The main board's groups follow the filter last handed in with [`Action::Filter`]; the maybeboard, sideboard and tokens take the client's filter as it stands, as the sections did when they read it while drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    deck_id: Option<Uuid>,
    loaded: bool,
    /// The deck's fetch failed, until the next [`Action::Load`].
    load_failed: bool,
    profile: Option<DeckProfile>,
    /// Every entry but the command zone's, on every board.
    entries: Vec<DeckEntry>,
    zone: Zone,
    /// The cards the filter sheet picks its values from, as the deck loaded.
    filter_cards: Vec<Card>,
    tokens: Option<Vec<Card>>,
    filter: CardQueryBuilder,
    group_by: GroupByOption,
    boards: Boards,
    shown: Shown,
    collapsed: HashSet<String>,
    quick: QuickAdd,
    bursts: Vec<Burst>,
    /// Each undo still on its way, by the ticket of the write it waits on: a failed write puts the entry back on the log, so an undo that never reached the server can be tried again.
    undoing: Vec<Undoing>,
    /// Rows a burst deleted at once, until the burst writes.
    removed_rows: Vec<DeckEntry>,
    printing: Option<(Card, Option<Slot>)>,
    waiting: Vec<(Ticket, Pending)>,
    hint: HintOffer,
    tickets: Generation,
}

/// Whether the visit has offered the one-time hint yet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum HintOffer {
    #[default]
    Waiting,
    Offered,
}

impl State {
    /// The deck as edited here, once it has loaded: the profile with its main board count and
    /// the command zone's printings as they stand, every entry but the command zone's with their
    /// quantities, boards and stars as they stand, the command zone's cards at those printings, and
    /// the warnings its format raises over them. A screen that holds the
    /// deck too (the Profile under these Cards) takes it from here.
    #[must_use]
    pub fn deck(&self) -> Option<Deck> {
        if !self.loaded {
            return None;
        }
        let mut profile = self.profile.clone()?;
        profile.card_count = self
            .entries
            .iter()
            .filter(|e| e.deck_card.board == Board::Deck)
            .map(|e| i64::from(*e.deck_card.quantity))
            .fold(0, i64::saturating_add);
        let id = |card: Option<&Card>| card.map(|c| c.scryfall_data.id);
        profile.commander_id = id(self.zone.commander.as_ref());
        profile.partner_commander_id = id(self.zone.partner.as_ref());
        profile.background_id = id(self.zone.background.as_ref());
        profile.signature_spell_id = id(self.zone.signature.as_ref());
        let zone = DeckCommandZone {
            commander: self.zone.commander.as_ref(),
            partner_commander: self.zone.partner.as_ref(),
            background: self.zone.background.as_ref(),
            signature_spell: self.zone.signature.as_ref(),
        };
        let warnings = validate_deck(&profile, &self.entries, &zone);
        Some(Deck {
            deck_profile: profile,
            entries: self.entries.clone(),
            warnings,
            command_zone_cards: self.zone.to_cards(),
        })
    }

    /// Whether a change made here isn't saved yet: taps waiting to be sent, or a request that
    /// changes the deck. A deck read meanwhile can be older than it.
    #[must_use]
    pub fn changes_out(&self) -> bool {
        !self.bursts.is_empty()
            || self
                .waiting
                .iter()
                .any(|(_, p)| !matches!(p, Pending::Deck | Pending::Tokens | Pending::Search))
    }
}

impl Default for State {
    fn default() -> Self {
        Self {
            deck_id: None,
            loaded: false,
            load_failed: false,
            profile: None,
            entries: Vec::new(),
            zone: Zone::default(),
            filter_cards: Vec::new(),
            tokens: None,
            filter: CardQueryBuilder::default(),
            group_by: GroupByOption::CardType,
            boards: Boards::default(),
            shown: Shown::default(),
            collapsed: HashSet::new(),
            quick: QuickAdd::default(),
            bursts: Vec::new(),
            undoing: Vec::new(),
            removed_rows: Vec::new(),
            printing: None,
            waiting: Vec::new(),
            hint: HintOffer::Waiting,
            tickets: Generation::default(),
        }
    }
}

impl State {
    /// The screen as it first draws: loading, grouped by card type, Main on, the command zone shown and the tokens hidden.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// The hint is offered once per visit, the first time the deck holds a card. A reply whose request is no longer waiting changes nothing.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        // A write that went through settles the undo it was for, and raises its toast.
        let mut landed = None;
        if let Action::Created { ticket, .. }
        | Action::Patched { ticket, .. }
        | Action::Deleted { ticket }
        | Action::ProfilePatched { ticket } = &action
        {
            landed = self.undo_landed(*ticket);
        }
        let mut effects = self.apply(action);
        effects.extend(landed);
        if self.hint == HintOffer::Waiting && !self.entries.is_empty() {
            self.hint = HintOffer::Offered;
            effects.push(Effect::OfferHint(OneTimeHint::DeckCards));
        }
        // Flagged turns itself off once the last flag goes. It waits for the deck, since a kept Flagged on a return meets an empty list until the deck lands.
        if self.loaded
            && self.shown.flagged_only
            && !deck_cards::flagged_only_stays(true, deck_cards::flagged_ids(&self.entries).len())
        {
            self.shown.flagged_only = false;
            effects.splice(0..0, [Effect::Collapse, Effect::Refilter]);
        }
        keep_one(&mut effects, toast_line);
        effects
    }

    fn apply(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load { deck_id, filter } => self.load(deck_id, *filter),
            Action::Return(place) => self.returned(*place),
            Action::ProfileLoaded { ticket, profile } => {
                if self.is_waiting(ticket) {
                    self.profile = Some(*profile);
                }
                Vec::new()
            }
            Action::Loaded { ticket, deck, zone } => self.loaded(ticket, *deck, *zone),
            Action::TokensLoaded { ticket, tokens } => self.tokens_loaded(ticket, tokens),
            Action::Failed { ticket } => self.failed(ticket),
            Action::Gone { ticket } => self.gone(ticket),
            Action::Filter(filter) => {
                self.filter = *filter;
                Vec::new()
            }
            Action::PickGroupBy(option) => {
                self.group_by = option;
                vec![Effect::Collapse]
            }
            Action::ToggleBoard(board) => {
                self.boards.toggle(board);
                vec![Effect::Collapse, Effect::Refilter]
            }
            Action::ToggleTokens => self.shown.toggle_tokens(),
            Action::ToggleCommandZone => self.shown.toggle_command_zone(),
            Action::ToggleFlaggedOnly => self.shown.toggle_flagged_only(),
            Action::ToggleSection(key) => {
                if !self.collapsed.remove(&key) {
                    self.collapsed.insert(key);
                }
                Vec::new()
            }
            Action::SetSections { keys, collapsed } => self.set_sections(keys, collapsed),
            Action::Type(query) => self.type_query(query),
            Action::ClearQuickAdd => {
                self.quick.results.clear();
                self.type_query(String::new())
            }
            Action::CloseQuickAdd => {
                self.quick.waiting = None;
                self.quick.searching = false;
                self.quick.open = false;
                Vec::new()
            }
            Action::Debounced { ticket } => self.debounced(ticket),
            Action::Searched { ticket, cards } => {
                if self.settle(ticket).is_some() && self.quick.waiting == Some(ticket) {
                    self.quick.waiting = None;
                    self.quick.searching = false;
                    self.quick.results = cards;
                    self.quick.open = true;
                }
                Vec::new()
            }
            Action::AddCard(card) => self.add_card(*card),
            Action::PrintingsLoaded { ticket, printings } => {
                self.quick_printings(ticket, &printings)
            }
            Action::Created { ticket, deck_card } => self.created(ticket, *deck_card),
            Action::Patched { ticket, deck_card } => self.patched(ticket, &deck_card),
            Action::Deleted { ticket } => {
                let _ = self.settle(ticket);
                Vec::new()
            }
            Action::UndoLeftAlone { ticket } => self.undo_left_alone(ticket),
            Action::ProfilePatched { ticket } => self.profile_patched(ticket),
            Action::ChangeQuantity { card_id, delta } => self.tap(card_id, delta, true),
            Action::MoveTo { card_id, board } => {
                self.move_to(card_id, board, true, AfterMove::default())
            }
            Action::ToggleMvp { card_id, now } => self.toggle_mvp(card_id, now),
            Action::ToggleFlag { card_id } => self.toggle_flag(card_id),
            Action::OpenPrintings { card, slot } => {
                self.printing = Some((*card, slot));
                vec![Effect::OpenPrintings]
            }
            Action::PickPrinting(card) => self.pick_printing(*card, None),
            Action::PickCopy(card, finish) => self.pick_printing(*card, Some(finish)),
            Action::Undo(entry) => self.undo(*entry),
            Action::ResetFilter => {
                self.filter = draft::plain_reset(&self.filter);
                vec![Effect::ClearFilter, Effect::Collapse, Effect::Refilter]
            }
            Action::Back => vec![Effect::Navigate(Destination::Previous)],
            Action::OpenAdd => self
                .deck_id
                .map(|id| Effect::Navigate(Destination::AddCards(id)))
                .into_iter()
                .collect(),
            Action::OpenRemove => self
                .deck_id
                .map(|id| Effect::Navigate(Destination::RemoveCards(id)))
                .into_iter()
                .collect(),
            Action::Leave => self.leave(),
        }
    }

    /// Collapses or opens every section under `keys`.
    fn set_sections(&mut self, keys: Vec<String>, collapsed: bool) -> Vec<Effect> {
        if collapsed {
            self.collapsed.extend(keys);
        } else {
            for key in &keys {
                self.collapsed.remove(key);
            }
        }
        Vec::new()
    }

    fn returned(&mut self, place: Place) -> Vec<Effect> {
        let Place {
            group_by,
            boards,
            shown,
            collapsed,
            printing,
        } = place;
        self.group_by = group_by;
        self.boards = boards;
        self.shown = shown;
        self.collapsed = collapsed;
        self.printing = printing;
        Vec::new()
    }

    fn load(&mut self, deck_id: Uuid, filter: CardQueryBuilder) -> Vec<Effect> {
        let tickets = self.tickets;
        let hint = self.hint;
        *self = Self {
            deck_id: Some(deck_id),
            filter,
            hint,
            tickets,
            ..Self::default()
        };
        let deck = self.request(Pending::Deck);
        let tokens = self.request(Pending::Tokens);
        vec![
            Effect::FetchDeck {
                ticket: deck,
                deck_id,
            },
            Effect::FetchTokens {
                ticket: tokens,
                deck_id,
            },
        ]
    }

    fn loaded(&mut self, ticket: Ticket, deck: Deck, zone: Zone) -> Vec<Effect> {
        if self.settle(ticket).is_none() {
            return Vec::new();
        }
        let mut entries = deck.entries;
        for (_, card) in zone.cards() {
            if let Some(oracle_id) = card.scryfall_data.oracle_id {
                entries.retain(|e| e.card.scryfall_data.oracle_id != Some(oracle_id));
            }
        }
        // The head and the rows wait for the profile, so the deck's own stands in for one that never came.
        self.profile.get_or_insert(deck.deck_profile);
        self.zone = zone;
        self.filter_cards = entries.iter().map(|e| e.card.clone()).collect();
        self.entries = entries;
        self.loaded = true;
        // A remembered filter lands quietly: the dock's filter shows it is on.
        vec![Effect::Refilter]
    }

    fn gone(&mut self, ticket: Ticket) -> Vec<Effect> {
        let mut effects = self.failed(ticket);
        effects.push(Effect::Replace(Destination::DeckList));
        effects
    }

    fn failed(&mut self, ticket: Ticket) -> Vec<Effect> {
        // An undo whose write failed goes back on the log, to try again.
        let retry = self
            .undoing
            .iter()
            .position(|u| u.ticket == ticket)
            .map(|at| Effect::RecordUndo(Box::new(self.undoing.remove(at).action)));
        let mut effects = self.failed_write(ticket);
        effects.extend(retry);
        effects
    }

    /// The undo the write holding `ticket` was for is done with: its toast, if it waited for one.
    fn undo_landed(&mut self, ticket: Ticket) -> Option<Effect> {
        let at = self.undoing.iter().position(|u| u.ticket == ticket)?;
        let toast = self.undoing.remove(at).toast?;
        Some(Effect::Toast(Toast::quick(ToastKind::Info, toast)))
    }

    /// Reverts what the write holding `ticket` changed at once, now the server has refused it.
    fn failed_write(&mut self, ticket: Ticket) -> Vec<Effect> {
        let Some(pending) = self.settle(ticket) else {
            return Vec::new();
        };
        match pending {
            Pending::Tokens => {
                self.tokens = Some(Vec::new());
                Vec::new()
            }
            Pending::QuickAddPrintings(card) => {
                let picked = card.scryfall_data.id;
                self.create_card(*card, picked)
            }
            Pending::QuickAdd { picked, .. } => {
                if let Some((query, results)) = ClosedSearch::reopen(&mut self.quick.closed, picked)
                {
                    self.quick.query = query;
                    self.quick.results = results;
                    self.quick.open = true;
                }
                Vec::new()
            }
            Pending::Search => {
                if self.quick.waiting == Some(ticket) {
                    self.quick.waiting = None;
                    self.quick.searching = false;
                    self.quick.open = false;
                }
                Vec::new()
            }
            Pending::Delete {
                card_id,
                removed,
                baseline,
            } => {
                let Some(removed) = removed else {
                    return Vec::new();
                };
                if !self.has_entry(card_id) {
                    let mut restored = *removed;
                    if let Ok(quantity) = Quantity::new(baseline) {
                        restored.deck_card.quantity = quantity;
                    }
                    self.entries.push(restored);
                }
                vec![Effect::ForgetRemoval { card_id }, Effect::Refilter]
            }
            Pending::Quantity {
                card_id,
                baseline,
                logged,
            } => {
                if let Some(entry) = self.entry_mut(card_id)
                    && let Ok(quantity) = Quantity::new(baseline)
                {
                    entry.deck_card.quantity = quantity;
                }
                logged
                    .map(|logged| forget(logged, card_id))
                    .into_iter()
                    .chain([Effect::Refilter])
                    .collect()
            }
            Pending::Move {
                card_id,
                from,
                mvp_at,
                ..
            } => {
                if let Some(entry) = self.entry_mut(card_id) {
                    entry.deck_card.board = from;
                    entry.deck_card.mvp_at = mvp_at;
                }
                vec![Effect::Refilter]
            }
            Pending::Mvp {
                card_id, before, ..
            } => {
                if let Some(entry) = self.entry_mut(card_id) {
                    entry.deck_card.mvp_at = before;
                }
                vec![Effect::Refilter]
            }
            Pending::Flag {
                card_id, before, ..
            } => {
                if let Some(entry) = self.entry_mut(card_id) {
                    entry.deck_card.flagged = before;
                }
                vec![Effect::Refilter]
            }
            Pending::Recreate { card_id, .. } => {
                self.entries.retain(|e| e.card.scryfall_data.id != card_id);
                vec![Effect::Refilter]
            }
            Pending::Deck => {
                self.load_failed = true;
                Vec::new()
            }
            Pending::Printing { .. } | Pending::ZonePrinting { .. } | Pending::Quiet => Vec::new(),
        }
    }

    fn type_query(&mut self, query: String) -> Vec<Effect> {
        let long_enough = timing::quick_add_searches(&query);
        self.quick.query = query;
        self.quick.closed = None;
        let ticket = self.tickets.next_ticket();
        if !long_enough {
            self.quick.waiting = None;
            self.quick.open = false;
            self.quick.searching = false;
            return Vec::new();
        }
        self.quick.waiting = Some(ticket);
        self.quick.searching = true;
        self.quick.open = true;
        vec![Effect::Debounce {
            ticket,
            wait: timing::QUICK_ADD_DEBOUNCE,
        }]
    }

    fn debounced(&mut self, ticket: Ticket) -> Vec<Effect> {
        if let Some(at) = self.bursts.iter().position(|b| b.ticket == ticket) {
            let burst = self.bursts.remove(at);
            let effects = self.write_burst(burst);
            // An undo waiting on this debounce now waits on its write, or is done if there is none.
            let mut effects = effects;
            match first_write(&effects) {
                Some(write) => self.undo_awaits(ticket, write),
                None => effects.extend(self.undo_landed(ticket)),
            }
            return effects;
        }
        if self.quick.waiting != Some(ticket) {
            return Vec::new();
        }
        let (Some(deck_id), Ok(query)) = (
            self.deck_id,
            quick_add_query_for(&self.quick.query, self.deck().as_ref()).build(),
        ) else {
            self.quick.waiting = None;
            self.quick.searching = false;
            self.quick.open = false;
            return Vec::new();
        };
        self.waiting.push((ticket, Pending::Search));
        vec![Effect::SearchCards {
            ticket,
            deck_id,
            query: Box::new(query),
        }]
    }

    /// Empties Quick add's search and closes its results.
    fn close_quick_add(&mut self) {
        self.quick.query.clear();
        self.quick.results.clear();
        self.quick.waiting = None;
        self.quick.searching = false;
        self.quick.open = false;
    }

    /// The deck's tokens landed.
    fn tokens_loaded(&mut self, ticket: Ticket, tokens: Vec<Card>) -> Vec<Effect> {
        if self.settle(ticket).is_some() {
            self.tokens = Some(tokens);
        }
        Vec::new()
    }

    /// A Quick add pick: the results close, to open again if the server refuses the add, and the card's printings load so the add lands its cheapest regular printing.
    fn add_card(&mut self, card: Card) -> Vec<Effect> {
        if self.deck_id.is_none() {
            return Vec::new();
        }
        let picked = card.scryfall_data.id;
        let closed = ClosedSearch::new(
            &card,
            mem::take(&mut self.quick.query),
            mem::take(&mut self.quick.results),
        );
        self.close_quick_add();
        self.quick.closed = Some(closed);
        let Some(oracle_id) = card.scryfall_data.oracle_id else {
            return self.create_card(card, picked);
        };
        let ticket = self.request(Pending::QuickAddPrintings(Box::new(card)));
        vec![Effect::FetchPrintings { ticket, oracle_id }]
    }

    /// The picked card's printings landed: the add takes the cheapest regular one, or the pick when none qualifies.
    fn quick_printings(&mut self, ticket: Ticket, printings: &[Card]) -> Vec<Effect> {
        let Some(Pending::QuickAddPrintings(picked)) = self.settle(ticket) else {
            return Vec::new();
        };
        let picked_id = picked.scryfall_data.id;
        let chosen = default_printing::cheapest_regular(printings)
            .cloned()
            .unwrap_or(*picked);
        self.create_card(chosen, picked_id)
    }

    /// Creates `card` on the main board at one copy, for the pick of the result `picked`.
    fn create_card(&mut self, card: Card, picked: Uuid) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let request = HttpCreateDeckCard::new(&card.scryfall_data, 1, None);
        let oracle_id = card.scryfall_data.oracle_id;
        let ticket = self.request(Pending::QuickAdd {
            card: Box::new(card),
            picked,
        });
        vec![Effect::CreateCard {
            ticket,
            deck_id,
            card: oracle_id,
            request: Box::new(request),
            op: Op::QuickAddCard,
        }]
    }

    fn created(&mut self, ticket: Ticket, deck_card: DeckCard) -> Vec<Effect> {
        match self.settle(ticket) {
            Some(Pending::QuickAdd { card, .. }) => {
                let card_id = card.scryfall_data.id;
                let card_name = card.scryfall_data.name.clone();
                self.entries.push(DeckEntry {
                    card: *card,
                    deck_card,
                });
                vec![
                    Effect::Refilter,
                    Effect::RecordUndo(Box::new(UndoAction::Added {
                        card_id,
                        card_name: card_name.clone(),
                    })),
                    Effect::Toast(Toast::quick(ToastKind::Info, added(&card_name))),
                ]
            }
            Some(Pending::Recreate { card_id, flagged }) => {
                let Some(entry) = self.entry_mut(card_id) else {
                    return Vec::new();
                };
                let deck_id = deck_card.deck_id;
                let oracle_id = deck_card.oracle_id;
                let reflag = crate::deck_cards::needs_reflag(flagged, &deck_card);
                entry.deck_card = deck_card;
                if !reflag {
                    return Vec::new();
                }
                entry.deck_card.flagged = true;
                let ticket = self.request(Pending::Flag {
                    card_id,
                    before: false,
                    record: false,
                    toast: None,
                });
                vec![
                    Effect::Refilter,
                    Effect::PatchCard {
                        ticket,
                        deck_id,
                        card_id,
                        card: Some(oracle_id),
                        request: Box::new(HttpPatchDeckCard::with_flagged(true)),
                        op: Op::Undo,
                    },
                ]
            }
            _ => Vec::new(),
        }
    }

    fn patched(&mut self, ticket: Ticket, deck_card: &DeckCard) -> Vec<Effect> {
        match self.settle(ticket) {
            Some(Pending::Mvp {
                card_id,
                before,
                record,
                toast,
            }) => {
                let Some(entry) = self.entry_mut(card_id) else {
                    return Vec::new();
                };
                entry.deck_card.mvp_at = deck_card.mvp_at;
                let card_name = entry.card.scryfall_data.name.clone();
                let undo = record.then(|| {
                    Effect::RecordUndo(Box::new(UndoAction::MvpToggled {
                        card_id,
                        card_name,
                        before,
                    }))
                });
                let toast = toast.map(|text| Effect::Toast(Toast::quick(ToastKind::Info, text)));
                undo.into_iter().chain(toast).collect()
            }
            Some(Pending::Flag {
                card_id,
                before,
                record,
                toast,
            }) => self.flag_landed(card_id, deck_card.flagged, (before, record), toast),
            // The move's reply carries the star as the server left it; an undo's move back then raises its toast and puts the star back.
            Some(Pending::Move { card_id, then, .. }) => {
                if let Some(entry) = self.entry_mut(card_id) {
                    entry.deck_card.mvp_at = deck_card.mvp_at;
                }
                let AfterMove {
                    toast,
                    undo,
                    restar,
                    capped,
                } = *then;
                let mut effects: Vec<Effect> = undo.map(Effect::RecordUndo).into_iter().collect();
                effects
                    .extend(toast.map(|text| Effect::Toast(Toast::quick(ToastKind::Info, text))));
                if capped {
                    effects.push(Effect::Toast(Toast::quick(
                        ToastKind::Info,
                        MVP_CAP_REACHED,
                    )));
                }
                if restar.is_some() {
                    effects.extend(self.set_mvp(card_id, restar, Op::Undo, None));
                }
                effects
            }
            Some(Pending::Printing {
                old,
                old_finish,
                new,
                finish,
            }) => {
                let old_id = old.scryfall_data.id;
                let new_id = new.scryfall_data.id;
                if let Some(entry) = self.entry_mut(old_id) {
                    entry.card = (*new).clone();
                    entry.deck_card.scryfall_data_id = new_id;
                    entry.deck_card.finish = finish;
                }
                self.printing = Some((*new, None));
                vec![
                    Effect::PrintingSwapped { old_id, new_id },
                    Effect::RecordUndo(Box::new(UndoAction::PrintingChanged {
                        old_card: old,
                        old_finish,
                        new_id,
                    })),
                    Effect::Refilter,
                    Effect::Toast(Toast::quick(ToastKind::Info, printing_sheet::SAVED)),
                ]
            }
            _ => Vec::new(),
        }
    }

    fn profile_patched(&mut self, ticket: Ticket) -> Vec<Effect> {
        let Some(Pending::ZonePrinting { slot, old, new }) = self.settle(ticket) else {
            return Vec::new();
        };
        let new_id = new.scryfall_data.id;
        *self.zone.slot_mut(slot) = Some((*new).clone());
        self.printing = Some((*new, Some(slot)));
        vec![
            Effect::RecordUndo(Box::new(UndoAction::CommandZonePrintingChanged {
                slot,
                old_card: old,
                new_id,
            })),
            Effect::Refilter,
            Effect::Toast(Toast::quick(ToastKind::Info, printing_sheet::SAVED)),
        ]
    }

    /// Undo took `entry`, `card_id`'s burst entry, off the log: the burst holding it, open or on its way to the server, no longer has an entry to take back.
    fn unlog(&mut self, card_id: Uuid, entry: Logged) {
        let taken = Some(entry);
        for burst in &mut self.bursts {
            if burst.card_id == card_id && burst.logged == taken {
                burst.logged = None;
            }
        }
        for (_, pending) in &mut self.waiting {
            if let Pending::Quantity {
                card_id: id,
                logged,
                ..
            } = pending
                && *id == card_id
                && *logged == taken
            {
                *logged = None;
            }
        }
    }

    /// A quantity tap: the row changes at once, the tap goes on the undo log as its burst's entry, and the card's burst re-arms its debounce. `record` is false for undo's inverse tap, which records no entry.
    fn tap(&mut self, card_id: Uuid, delta: i32, record: bool) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let current = self.quantity(card_id);
        let card = self.oracle_id(card_id);
        let burst_at = self.bursts.iter().position(|b| b.card_id == card_id);
        let net = burst_at
            .and_then(|at| self.bursts.get(at))
            .map_or(0, |b| b.delta);
        let (Some(target), Some(folded)) = (current.checked_add(delta), net.checked_add(delta))
        else {
            tracing::warn!(%card_id, current, delta, "quantity tap leaves i32, dropped");
            return Vec::new();
        };
        // A card holds at most `Quantity::MAX` copies: past it, `+` and its key do nothing. At
        // the deck's card limit the key still sends, and the server refuses it.
        if delta > 0 && target > Quantity::MAX {
            return Vec::new();
        }
        let before_lands = deck_signals::land_count(&self.entries);
        let before_price = self.total_price();
        let mut effects = Vec::new();
        let open_logged = burst_at
            .and_then(|at| self.bursts.get(at))
            .and_then(|b| b.logged);
        // A recorded tap replaces its burst's entry: a removal's entry stands for the whole
        // burst, and any other tap folds into one entry for the burst.
        let mut logged = open_logged;
        if record && let Some(old) = open_logged {
            effects.push(forget(old, card_id));
            logged = None;
        }

        if target < 1 {
            let removed = self.entry(card_id).cloned();
            effects.push(Effect::RecordRemoval {
                deck_id,
                oracle_id: removed
                    .as_ref()
                    .and_then(|e| e.card.scryfall_data.oracle_id),
            });
            if let Some(entry) = removed {
                self.removed_rows
                    .retain(|e| e.card.scryfall_data.id != card_id);
                self.removed_rows.push(entry.clone());
                if record {
                    let baseline = burst_at
                        .and_then(|at| self.bursts.get(at))
                        .map_or(current, |b| b.baseline);
                    effects.push(Effect::RecordUndo(Box::new(UndoAction::Removed {
                        entry: Box::new(entry),
                        baseline,
                    })));
                }
            }
            self.entries.retain(|e| e.card.scryfall_data.id != card_id);
            effects.push(Effect::Refilter);
            effects.extend(self.crossings(before_lands, before_price));
        } else {
            if let Some(entry) = self.entry_mut(card_id)
                && let Ok(quantity) = Quantity::new(target)
            {
                entry.deck_card.quantity = quantity;
            }
            if record {
                logged = Logged::after_tap(open_logged, current, delta);
                if let Some(entry) = logged {
                    let name = self
                        .entry(card_id)
                        .map_or_default(|e| e.card.scryfall_data.name.clone());
                    effects.push(Effect::RecordUndo(Box::new(entry.entry(card_id, &name))));
                }
            }
            effects.push(Effect::Refilter);
            effects.extend(self.crossings(before_lands, before_price));
        }

        let ticket = self.tickets.next_ticket();
        let op = if record {
            Op::ChangeQuantity
        } else {
            Op::UndoQuantity
        };
        if let Some(burst) = burst_at.and_then(|at| self.bursts.get_mut(at)) {
            burst.op = op;
            burst.delta = folded;
            burst.ticket = ticket;
            burst.logged = logged;
        } else {
            self.bursts.push(Burst {
                card_id,
                card,
                baseline: current,
                delta: folded,
                ticket,
                logged,
                op,
            });
        }
        effects.push(Effect::Debounce {
            ticket,
            wait: timing::QUANTITY_FLUSH,
        });
        effects
    }

    /// The land and budget toasts for a change from `before_lands` and `before_price` to the deck as it stands.
    fn crossings(&self, before_lands: i32, before_price: f64) -> Vec<Effect> {
        let target = self
            .profile
            .as_ref()
            .and_then(|p| p.own_target(TargetKind::Lands))
            .map(i32::from);
        let budget = self.profile.as_ref().and_then(|p| p.price_target);
        let lands = deck_signals::land_crossing(
            target,
            before_lands,
            deck_signals::land_count(&self.entries),
            Crossing::Both,
        );
        let price = deck_signals::budget_crossing(
            budget,
            self.currency(),
            before_price,
            self.total_price(),
        );
        [lands, price]
            .into_iter()
            .flatten()
            .map(|(level, text)| {
                let kind = match level {
                    Level::Info => ToastKind::Info,
                    Level::Warning => ToastKind::Warning,
                };
                Effect::Toast(Toast::normal(kind, text))
            })
            .collect()
    }

    fn total_price(&self) -> f64 {
        deck_metrics::deck_price(&self.entries, &self.zone.to_cards(), self.currency())
    }

    /// The write a burst makes once its debounce is over.
    fn write_burst(&mut self, burst: Burst) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some((ticket, write)) = self.request_burst(burst) else {
            return Vec::new();
        };
        let Burst {
            card_id, card, op, ..
        } = burst;
        match write {
            Write::Nothing => Vec::new(),
            Write::Delete => vec![Effect::DeleteCard {
                ticket,
                deck_id,
                card_id,
                card,
                op,
            }],
            Write::Set(target) => vec![Effect::PatchCard {
                ticket,
                deck_id,
                card_id,
                card,
                request: Box::new(HttpPatchDeckCard::new(Some(target), None)),
                op,
            }],
        }
    }

    /// Takes a ticket for `burst`'s write, holding what a refusal puts back. `None` when its taps
    /// cancelled out.
    fn request_burst(&mut self, burst: Burst) -> Option<(Ticket, Write)> {
        let removed = self
            .removed_rows
            .iter()
            .position(|e| e.card.scryfall_data.id == burst.card_id)
            .map(|at| self.removed_rows.remove(at));
        if burst.delta == 0 {
            return None;
        }
        let target = burst.target()?;
        let Burst {
            card_id, baseline, ..
        } = burst;
        Some(if target < 1 {
            let pending = Pending::Delete {
                card_id,
                removed: removed.map(Box::new),
                baseline,
            };
            (self.request(pending), Write::Delete)
        } else {
            let pending = Pending::Quantity {
                card_id,
                baseline,
                logged: burst.logged,
            };
            (self.request(pending), Write::Set(target))
        })
    }

    /// Has the undo waiting on the debounce `from` wait on its write `to`.
    fn undo_awaits(&mut self, from: Ticket, to: Ticket) {
        if let Some(undo) = self.undoing.iter_mut().find(|u| u.ticket == from) {
            undo.ticket = to;
        }
    }

    fn leave(&mut self) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let bursts = mem::take(&mut self.bursts);
        bursts
            .into_iter()
            .filter_map(|b| {
                let (ticket, write) = self.request_burst(b)?;
                self.undo_awaits(b.ticket, ticket);
                Some(Effect::Flush {
                    ticket,
                    deck_id,
                    card_id: b.card_id,
                    card: b.card,
                    write,
                    op: b.op,
                })
            })
            .collect()
    }

    /// A move to `board`. `record` is false for undo's move back, which records no entry and raises no toast of its own.
    /// A move to `board`. Off the main board a card loses its star, as the server drops it, and the undo entry keeps the star time. `record` is false for undo's move back, which records no entry and raises nothing until the server takes the move; `then` is what it does then.
    fn move_to(
        &mut self,
        card_id: Uuid,
        board: Board,
        record: bool,
        then: AfterMove,
    ) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let (from, card_name, copies, mvp_at) =
            self.entry(card_id)
                .map_or((Board::Deck, String::new(), 0, None), |e| {
                    (
                        e.deck_card.board,
                        e.card.scryfall_data.name.clone(),
                        *e.deck_card.quantity,
                        e.deck_card.mvp_at,
                    )
                });
        let unstars = board != Board::Deck;
        let mut then = then;
        if record {
            then.toast = Some(moved_to(copies, &card_name, board));
            then.undo = Some(Box::new(UndoAction::MovedBoard {
                card_id,
                card_name,
                from,
                starred: mvp_at.filter(|_| unstars),
            }));
        }
        let mut effects = Vec::new();
        if let Some(entry) = self.entry_mut(card_id) {
            entry.deck_card.board = board;
            if unstars {
                entry.deck_card.mvp_at = None;
            }
        }
        effects.push(Effect::Refilter);
        let ticket = self.request(Pending::Move {
            card_id,
            from,
            mvp_at,
            then: Box::new(then),
        });
        let request = HttpPatchDeckCard::new(None, Some(board.display_name().to_owned()));
        effects.push(Effect::PatchCard {
            ticket,
            deck_id,
            card_id,
            card: self.oracle_id(card_id),
            request: Box::new(request),
            op: Op::MoveBoard,
        });
        effects
    }

    fn toggle_mvp(&mut self, card_id: Uuid, now: DateTime<Utc>) -> Vec<Effect> {
        let star = self
            .entry(card_id)
            .is_some_and(|e| e.deck_card.mvp_at.is_none());
        self.set_mvp(card_id, star.then_some(now), Op::ToggleMvp, None)
    }

    /// Sets the row's star time to `mvp_at` at once and patches the star to match. A toggle (`op` [`Op::ToggleMvp`]) records undo when the server takes it; undo's own patch does not, and raises `toast` then instead, so a refusal shows alone.
    fn set_mvp(
        &mut self,
        card_id: Uuid,
        mvp_at: Option<DateTime<Utc>>,
        op: Op,
        toast: Option<String>,
    ) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let before = self.entry(card_id).and_then(|e| e.deck_card.mvp_at);
        if let Some(entry) = self.entry_mut(card_id) {
            entry.deck_card.mvp_at = mvp_at;
        }
        let ticket = self.request(Pending::Mvp {
            card_id,
            before,
            record: op == Op::ToggleMvp,
            toast,
        });
        vec![
            Effect::Refilter,
            Effect::PatchCard {
                ticket,
                deck_id,
                card_id,
                card: self.oracle_id(card_id),
                request: Box::new(HttpPatchDeckCard::with_mvp(mvp_at.is_some())),
                op,
            },
        ]
    }

    /// Takes the server's flag for `card_id`, records undo when `(before, record)` asks, and raises
    /// undo's `toast` when it is one.
    fn flag_landed(
        &mut self,
        card_id: Uuid,
        flagged: bool,
        (before, record): (bool, bool),
        toast: Option<String>,
    ) -> Vec<Effect> {
        let Some(entry) = self.entry_mut(card_id) else {
            return Vec::new();
        };
        entry.deck_card.flagged = flagged;
        let card_name = entry.card.scryfall_data.name.clone();
        let undo = record.then(|| {
            Effect::RecordUndo(Box::new(UndoAction::FlagToggled {
                card_id,
                card_name,
                before,
            }))
        });
        let toast = toast.map(|text| Effect::Toast(Toast::quick(ToastKind::Info, text)));
        undo.into_iter()
            .chain(toast)
            .chain([Effect::Refilter])
            .collect()
    }

    fn toggle_flag(&mut self, card_id: Uuid) -> Vec<Effect> {
        let flag = self.entry(card_id).is_some_and(|e| !e.deck_card.flagged);
        self.set_flag(card_id, flag, Op::ToggleFlag, None)
    }

    /// Sets the row's flag to `flagged` at once and patches it to match. A toggle (`op`
    /// [`Op::ToggleFlag`]) records undo when the server takes it; undo's own patch does not, and
    /// raises `toast` then instead.
    fn set_flag(
        &mut self,
        card_id: Uuid,
        flagged: bool,
        op: Op,
        toast: Option<String>,
    ) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        let Some(entry) = self.entry_mut(card_id) else {
            return Vec::new();
        };
        let before = entry.deck_card.flagged;
        entry.deck_card.flagged = flagged;
        let ticket = self.request(Pending::Flag {
            card_id,
            before,
            record: op == Op::ToggleFlag,
            toast,
        });
        vec![
            Effect::Refilter,
            Effect::PatchCard {
                ticket,
                deck_id,
                card_id,
                card: self.oracle_id(card_id),
                request: Box::new(HttpPatchDeckCard::with_flagged(flagged)),
                op,
            },
        ]
    }

    /// Saves the printing sheet's pick: `new` for the card it opened on, as a copy in `finish`
    /// where the sheet picked one (the finish the entry has otherwise, or the printing's default
    /// where it isn't sold in it).
    fn pick_printing(&mut self, new: Card, finish: Option<CardFinish>) -> Vec<Effect> {
        let (Some(deck_id), Some((old, slot))) = (self.deck_id, self.printing.clone()) else {
            return Vec::new();
        };
        let new_id = new.scryfall_data.id;
        if let Some(slot) = slot {
            let ticket = self.request(Pending::ZonePrinting {
                slot,
                old: Box::new(old),
                new: Box::new(new),
            });
            vec![Effect::PatchProfile {
                ticket,
                deck_id,
                request: Box::new(slot.update_request(Some(new_id))),
                op: Op::ChangePrinting,
            }]
        } else {
            let card_id = old.scryfall_data.id;
            let old_finish = deck_cards::copy_finish(&self.entries, &old)
                .unwrap_or_else(|| CardFinish::default_for(&old.scryfall_data));
            let finish =
                CardFinish::or_default_for(finish.or(Some(old_finish)), &new.scryfall_data);
            if card_id == new_id && finish == old_finish {
                return Vec::new();
            }
            let ticket = self.request(Pending::Printing {
                old: Box::new(old),
                old_finish,
                new: Box::new(new),
                finish,
            });
            vec![Effect::PatchCard {
                ticket,
                deck_id,
                card_id,
                card: None,
                request: Box::new(deck_cards::copy_patch(card_id, new_id, finish)),
                op: Op::ChangePrinting,
            }]
        }
    }

    /// Puts the deck card on printing `new_id` back to `old_card` in `old_finish`, on screen and
    /// on the server.
    fn undo_printing(
        &mut self,
        deck_id: Uuid,
        old_card: Card,
        old_finish: CardFinish,
        new_id: Uuid,
    ) -> Vec<Effect> {
        let old_id = old_card.scryfall_data.id;
        if let Some(entry) = self.entry_mut(new_id) {
            entry.card = old_card;
            entry.deck_card.scryfall_data_id = old_id;
            entry.deck_card.finish = old_finish;
        }
        let ticket = self.request(Pending::Quiet);
        vec![
            Effect::PrintingSwapped {
                old_id: new_id,
                new_id: old_id,
            },
            Effect::Refilter,
            Effect::PatchCard {
                ticket,
                deck_id,
                card_id: new_id,
                card: None,
                request: Box::new(deck_cards::copy_patch(new_id, old_id, old_finish)),
                op: Op::Undo,
            },
        ]
    }

    /// Why `action` can't be undone, as its toast: the deck moved past it, or it would star a fourth MVP.
    fn undo_refusal(&self, action: &UndoAction) -> Option<&'static str> {
        let stale = deck_cards::is_stale(action, &self.entries, &self.zone)
            || matches!(action, UndoAction::QuantityChanged { net, .. } if net.checked_neg().is_none());
        if stale {
            return Some(ALREADY_CHANGED);
        }
        let restar = matches!(
            action,
            UndoAction::MvpToggled {
                before: Some(_),
                ..
            }
        );
        (restar && deck_cards::mvp_count(&self.entries) >= deck_cards::MAX_MVPS)
            .then_some(MVP_CAP_REACHED)
    }

    /// Reverses a popped undo entry. A stale entry is consumed with [`ALREADY_CHANGED`] instead of a doomed request.
    fn undo(&mut self, action: UndoAction) -> Vec<Effect> {
        // A move and a star raise their toast as their own writes land.
        let toast = (!matches!(
            action,
            UndoAction::MovedBoard { .. }
                | UndoAction::MvpToggled { .. }
                | UndoAction::FlagToggled { .. }
        ))
        .then(|| deck_cards::undo_message(&action));
        let effects = self.undo_writes(action.clone());
        // The write (or the debounce before it) the undo waits on; an entry refused before any write is spent.
        if let Some(ticket) = first_write(&effects).or_else(|| {
            effects.iter().find_map(|e| {
                if let Effect::Debounce { ticket, .. } = e {
                    Some(*ticket)
                } else {
                    None
                }
            })
        }) {
            self.undoing.push(Undoing {
                ticket,
                action,
                toast,
            });
        }
        effects
    }

    /// The writes and the instant changes that reverse `action`.
    fn undo_writes(&mut self, action: UndoAction) -> Vec<Effect> {
        let Some(deck_id) = self.deck_id else {
            return Vec::new();
        };
        if let Some(why) = self.undo_refusal(&action) {
            return vec![Effect::Toast(Toast::quick(ToastKind::Info, why))];
        }
        let message = deck_cards::undo_message(&action);
        match action {
            UndoAction::Added { card_id, .. } => {
                let card = self.oracle_id(card_id);
                self.entries.retain(|e| e.card.scryfall_data.id != card_id);
                let ticket = self.request(Pending::Quiet);
                vec![
                    Effect::Refilter,
                    Effect::DeleteCard {
                        ticket,
                        deck_id,
                        card_id,
                        card,
                        op: Op::Undo,
                    },
                ]
            }
            UndoAction::Removed { entry, baseline } => {
                let take_back = Effect::TakeBackRemoval {
                    deck_id,
                    oracle_id: entry.card.scryfall_data.oracle_id,
                };
                vec![
                    Effect::Refilter,
                    take_back,
                    self.re_add(deck_id, *entry, baseline),
                ]
            }
            UndoAction::QuantityChanged {
                card_id,
                net,
                baseline,
                ..
            } => {
                self.unlog(card_id, Logged { net, baseline });
                net.checked_neg()
                    .map_or_default(|inverse| self.tap(card_id, inverse, false))
            }
            UndoAction::MovedBoard {
                card_id,
                from,
                starred,
                ..
            } => {
                // Back on the main board the star follows in a write of its own once the move lands, unless the deck already has its three MVPs.
                let wants_star = starred.filter(|_| from == Board::Deck);
                let capped = wants_star.is_some()
                    && deck_cards::mvp_count(&self.entries) >= deck_cards::MAX_MVPS;
                let then = AfterMove {
                    toast: Some(message),
                    undo: None,
                    restar: wants_star.filter(|_| !capped),
                    capped,
                };
                self.move_to(card_id, from, false, then)
            }
            UndoAction::MvpToggled {
                card_id, before, ..
            } => self.set_mvp(card_id, before, Op::Undo, Some(message)),
            UndoAction::FlagToggled {
                card_id, before, ..
            } => self.set_flag(card_id, before, Op::Undo, Some(message)),
            UndoAction::PrintingChanged {
                old_card,
                old_finish,
                new_id,
            } => self.undo_printing(deck_id, *old_card, old_finish, new_id),
            UndoAction::SentTo {
                card_id,
                deck_id: target,
                board,
                copies,
                ..
            } => vec![self.undo_send(target, card_id, board, copies)],
            UndoAction::CommandZonePrintingChanged { slot, old_card, .. } => {
                let request = slot.update_request(Some(old_card.scryfall_data.id));
                *self.zone.slot_mut(slot) = Some(*old_card);
                let ticket = self.request(Pending::Quiet);
                vec![
                    Effect::Refilter,
                    Effect::PatchProfile {
                        ticket,
                        deck_id,
                        request: Box::new(request),
                        op: Op::Undo,
                    },
                ]
            }
        }
    }

    /// Settles a Send to's undo that found the card moved on in the deck it went to, naming that
    /// deck ([`send_to::left_alone`]), with nothing to retry.
    fn undo_left_alone(&mut self, ticket: Ticket) -> Vec<Effect> {
        let _ = self.settle(ticket);
        let deck = self
            .undoing
            .iter()
            .find(|u| u.ticket == ticket)
            .and_then(|u| {
                if let UndoAction::SentTo { deck_name, .. } = &u.action {
                    Some(deck_name.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default();
        self.undoing.retain(|u| u.ticket != ticket);
        vec![Effect::Toast(Toast::quick(
            ToastKind::Info,
            send_to::left_alone(&deck),
        ))]
    }

    /// Undo's take-back of the `copies` a Send to put on `board` in the deck `target`, which
    /// leaves this deck as it is.
    fn undo_send(&mut self, target: Uuid, card_id: Uuid, board: Board, copies: i32) -> Effect {
        let ticket = self.request(Pending::Quiet);
        Effect::UndoSend {
            ticket,
            deck_id: target,
            card_id,
            board,
            copies,
        }
    }

    /// Undo's re-add of a removed row at `baseline` copies: the row comes back at once and leaves again if the server refuses.
    fn re_add(&mut self, deck_id: Uuid, entry: DeckEntry, baseline: i32) -> Effect {
        let card_id = entry.card.scryfall_data.id;
        let request = HttpCreateDeckCard::new(
            &entry.card.scryfall_data,
            baseline,
            create_board_field(entry.deck_card.board),
        )
        .with_mvp_at(entry.deck_card.mvp_at)
        .with_finish(Some(
            entry.deck_card.shown_finish(&entry.card.scryfall_data),
        ));
        let flagged = entry.deck_card.flagged;
        let oracle_id = entry.deck_card.oracle_id;
        let mut restored = entry;
        if let Ok(quantity) = Quantity::new(baseline) {
            restored.deck_card.quantity = quantity;
        }
        self.entries.push(restored);
        let ticket = self.request(Pending::Recreate { card_id, flagged });
        Effect::CreateCard {
            ticket,
            deck_id,
            card: Some(oracle_id),
            request: Box::new(request),
            op: Op::Undo,
        }
    }

    /// The oracle id of the row on printing `card_id`, the same on every printing of the card.
    fn oracle_id(&self, card_id: Uuid) -> Option<Uuid> {
        self.entry(card_id).map(|e| e.deck_card.oracle_id)
    }

    /// Takes a ticket for `pending` and puts it on the waiting list.
    fn request(&mut self, pending: Pending) -> Ticket {
        let ticket = self.tickets.next_ticket();
        self.waiting.push((ticket, pending));
        ticket
    }

    fn is_waiting(&self, ticket: Ticket) -> bool {
        self.waiting.iter().any(|(t, _)| *t == ticket)
    }

    /// Takes the request holding `ticket` off the waiting list, if it is there.
    fn settle(&mut self, ticket: Ticket) -> Option<Pending> {
        let at = self.waiting.iter().position(|(t, _)| *t == ticket)?;
        Some(self.waiting.remove(at).1)
    }

    fn entry(&self, card_id: Uuid) -> Option<&DeckEntry> {
        self.entries
            .iter()
            .find(|e| e.card.scryfall_data.id == card_id)
    }

    fn entry_mut(&mut self, card_id: Uuid) -> Option<&mut DeckEntry> {
        self.entries
            .iter_mut()
            .find(|e| e.card.scryfall_data.id == card_id)
    }

    fn has_entry(&self, card_id: Uuid) -> bool {
        self.entry(card_id).is_some()
    }

    /// The deck being shown, once [`Action::Load`] has named it.
    #[must_use]
    pub fn deck_id(&self) -> Option<Uuid> {
        self.deck_id
    }

    /// Whether the deck has loaded. Until then the controls and the list draw as skeletons, unless [`Self::load_failed`].
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Whether the deck's fetch failed, so [`LOAD_FAILED`] and Retry stand in for the skeletons. Retry sends [`Action::Load`] again.
    #[must_use]
    pub fn load_failed(&self) -> bool {
        self.load_failed
    }

    /// The deck's profile, for the header, once it has arrived.
    #[must_use]
    pub fn profile(&self) -> Option<&DeckProfile> {
        self.profile.as_ref()
    }

    /// The currency the deck's budget and the rows' prices use: the budget's, else US dollars.
    #[must_use]
    pub fn currency(&self) -> PriceCurrency {
        self.profile
            .as_ref()
            .and_then(|p| p.price_target_currency)
            .unwrap_or(PriceCurrency::Usd)
    }

    /// The cards the filter sheet picks its values from, as the deck loaded.
    #[must_use]
    pub fn filter_cards(&self) -> &[Card] {
        &self.filter_cards
    }

    /// The featured strip: the command zone with its roles, then the main board's MVPs, oldest star first.
    #[must_use]
    pub fn featured(&self) -> Vec<(Card, &'static str)> {
        let format = self.profile.as_ref().and_then(|p| p.format);
        let mut featured: Vec<(Card, &'static str)> = self
            .zone
            .cards()
            .into_iter()
            .map(|(slot, card)| (card.clone(), slot.label(format)))
            .collect();
        let mut mvps: Vec<&DeckEntry> = self
            .entries
            .iter()
            .filter(|e| e.deck_card.mvp_at.is_some() && e.deck_card.board == Board::Deck)
            .collect();
        mvps.sort_by_key(|e| e.deck_card.mvp_at);
        featured.extend(mvps.into_iter().map(|e| (e.card.clone(), MVP)));
        featured
    }

    /// How the main board groups.
    #[must_use]
    pub fn group_by(&self) -> GroupByOption {
        self.group_by
    }

    /// Which boards list.
    #[must_use]
    pub fn boards(&self) -> Boards {
        self.boards
    }

    /// Whether a Boards chip is on.
    #[must_use]
    pub fn board_on(&self, board: Board) -> bool {
        match board {
            Board::Deck => self.boards.main,
            Board::Maybeboard => self.boards.maybe,
            Board::Sideboard => self.boards.side,
        }
    }

    /// Whether a Boards chip can be tapped: Main always, the others while their board holds a card or the chip is on, so a chip never sticks on with its board empty.
    #[must_use]
    pub fn board_enabled(&self, board: Board) -> bool {
        board == Board::Deck
            || self.board_on(board)
            || self.entries.iter().any(|e| e.deck_card.board == board)
    }

    /// Whether the tokens section shows: on, and the list not narrowed to the flagged cards.
    #[must_use]
    pub fn show_tokens(&self) -> bool {
        self.shown.tokens && !self.shown.flagged_only
    }

    /// Whether the list is narrowed to the flagged cards.
    #[must_use]
    pub fn flagged_only(&self) -> bool {
        self.shown.flagged_only
    }

    /// The flagged cards' printing ids.
    #[must_use]
    pub fn flagged_ids(&self) -> HashSet<Uuid> {
        deck_cards::flagged_ids(&self.entries)
    }

    /// The deck's total toward its card limit: every copy on every board, plus each filled
    /// command zone slot.
    #[must_use]
    pub fn deck_total(&self) -> i64 {
        copies::deck_total(&self.entries, self.zone.filled())
    }

    /// Whether the command zone's pinned groups show.
    #[must_use]
    pub fn show_command_zone(&self) -> bool {
        self.shown.command_zone
    }

    /// Whether the Show row offers the Command zone chip: the deck's format has a command zone, or
    /// the zone holds a card anyway. See [`Zone::offers_chip`].
    #[must_use]
    pub fn offers_command_zone(&self) -> bool {
        self.zone
            .offers_chip(self.profile.as_ref().and_then(|p| p.format))
    }

    /// Whether the section with this key is collapsed.
    #[must_use]
    pub fn is_collapsed(&self, key: &str) -> bool {
        self.collapsed.contains(key)
    }

    /// The view as it stands, for the client to keep as the screen goes and hand back with [`Action::Return`].
    #[must_use]
    pub fn place(&self) -> Place {
        Place {
            group_by: self.group_by,
            boards: self.boards,
            shown: self.shown,
            collapsed: self.collapsed.clone(),
            printing: self.printing.clone(),
        }
    }

    /// The keys of the collapsed sections.
    #[must_use]
    pub fn collapsed(&self) -> &HashSet<String> {
        &self.collapsed
    }

    /// The Stacks view's stacks for `display`, the List's sections in its order and under its fold
    /// keys: the command zone, the main board's groups and lands, then the maybeboard, sideboard
    /// and tokens in the order of their chips, each left out where the List leaves it out. `live`
    /// sorts the tokens as [`State::tokens`] does.
    #[must_use]
    pub fn stack_groups(&self, display: &Display, live: &CardQueryBuilder) -> Vec<StackGroup> {
        let mut out: Vec<StackGroup> = Vec::new();
        if self.shown.command_zone {
            out.extend(self.zone_stacks(display));
        }
        if self.board_on(Board::Deck) {
            out.extend(self.main_stacks(display));
        }
        out.extend(self.board_stacks(display));
        out.extend(self.token_stack(live));
        out
    }

    /// The tokens' stack, while they show and there are any.
    fn token_stack(&self, live: &CardQueryBuilder) -> Option<StackGroup> {
        let tokens = self
            .tokens(live)
            .filter(|t| self.shown.tokens && !self.shown.flagged_only && !t.is_empty())?;
        Some(StackGroup {
            key: TOKENS_KEY.to_owned(),
            title: tokens_title(tokens.len()),
            pips: None,
            rows: tokens
                .into_iter()
                .map(|card| RowInfo {
                    card,
                    qty: 1,
                    kind: RowKind::Token,
                })
                .collect(),
        })
    }

    /// The maybeboard's and sideboard's stacks, each while its board shows and holds a card.
    fn board_stacks(&self, display: &Display) -> Vec<StackGroup> {
        [
            (Board::Maybeboard, MAYBEBOARD_KEY, &display.maybe),
            (Board::Sideboard, SIDEBOARD_KEY, &display.side),
        ]
        .into_iter()
        .filter(|(board, _, entries)| self.board_on(*board) && !entries.is_empty())
        .map(|(board, key, entries)| StackGroup {
            key: key.to_owned(),
            title: match board {
                Board::Sideboard => sideboard_title(copies::of_entries(entries)),
                Board::Deck | Board::Maybeboard => maybeboard_title(copies::of_entries(entries)),
            },
            pips: None,
            rows: entries
                .iter()
                .map(|entry| RowInfo {
                    card: entry.card.clone(),
                    qty: *entry.deck_card.quantity,
                    kind: RowKind::Board(board),
                })
                .collect(),
        })
        .collect()
    }

    /// The command zone's stacks: the commander with its partner, the background and the
    /// signature spell, each with a card in it.
    fn zone_stacks(&self, display: &Display) -> Vec<StackGroup> {
        let format = self.profile().and_then(|p| p.format);
        let has_partner = display.zone.iter().any(|(slot, _)| *slot == Slot::Partner);
        [
            (Slot::Commander, &[Slot::Commander, Slot::Partner][..]),
            (Slot::Background, &[Slot::Background][..]),
            (Slot::SignatureSpell, &[Slot::SignatureSpell][..]),
        ]
        .into_iter()
        .filter_map(|(slot, slots)| {
            let rows: Vec<RowInfo> = display
                .zone
                .iter()
                .filter(|(held, _)| slots.contains(held))
                .map(|(held, card)| RowInfo {
                    card: card.clone(),
                    qty: 1,
                    kind: RowKind::Zone(*held),
                })
                .collect();
            let copies = i32::try_from(rows.len()).unwrap_or(i32::MAX);
            (!rows.is_empty()).then(|| StackGroup {
                key: slot.group_key().to_owned(),
                title: group_title(slot.group_header(format, has_partner), copies),
                pips: None,
                rows,
            })
        })
        .collect()
    }

    /// The main board's stacks: its groups, then its lands when it has any.
    fn main_stacks(&self, display: &Display) -> Vec<StackGroup> {
        let main_row = |card: &Card| {
            let row = self.row(card.scryfall_data.id);
            RowInfo {
                card: card.clone(),
                qty: row.map_or(1, |r| r.quantity),
                kind: RowKind::Main {
                    mvp: row.is_some_and(|r| r.mvp),
                },
            }
        };
        let mut out: Vec<StackGroup> = display
            .groups
            .iter()
            .map(|group| StackGroup {
                key: group.key.clone(),
                title: group_title(&group.label, self.copies(&group.cards)),
                pips: group.pips.clone(),
                rows: group.cards.iter().map(main_row).collect(),
            })
            .collect();
        if !display.lands.is_empty() {
            out.push(StackGroup {
                key: LANDS_KEY.to_owned(),
                title: lands_title(self.copies(&display.lands)),
                pips: None,
                rows: display.lands.iter().map(main_row).collect(),
            });
        }
        out
    }

    /// Whether every section under `keys` is collapsed, for the fold-all button's state. False with no keys.
    #[must_use]
    pub fn all_collapsed(&self, keys: &[String]) -> bool {
        !keys.is_empty() && keys.iter().all(|k| self.collapsed.contains(k))
    }

    /// The lists after the filter and group pass. The main board's groups and lands and the command zone follow the applied filter; the maybeboard and sideboard follow `live`, the client's filter as it stands. Narrowed to the flagged cards, the lists hold only those and the command zone is empty.
    #[must_use]
    pub fn display(&self, live: &CardQueryBuilder) -> Display {
        let entries = deck_cards::shown_flagged(&self.entries, self.shown.flagged_only);
        let zone = if self.shown.flagged_only {
            Zone::default()
        } else {
            self.zone.clone()
        };
        let mut display = deck_cards::pass(&entries, &zone, &self.filter, self.group_by);
        if *live != self.filter {
            let boards = deck_cards::pass(&entries, &Zone::default(), live, self.group_by);
            display.maybe = boards.maybe;
            display.side = boards.side;
        }
        display
    }

    /// The deck's tokens sorted as `live` sorts, Name when unsorted; `None` until they arrive.
    #[must_use]
    pub fn tokens(&self, live: &CardQueryBuilder) -> Option<Vec<Card>> {
        self.tokens.as_ref().map(|tokens| {
            Cards::from(tokens.clone())
                .sorted(live.sort().unwrap_or(CardSortKey::Name), live.direction())
                .into()
        })
    }

    /// What the row for this printing id draws, from the first entry holding it.
    #[must_use]
    pub fn row(&self, card_id: Uuid) -> Option<Row> {
        self.entry(card_id).map(|e| Row {
            quantity: *e.deck_card.quantity,
            board: e.deck_card.board,
            mvp: e.deck_card.mvp_at.is_some(),
        })
    }

    /// The copies of this printing in the deck, one when it has no entry.
    #[must_use]
    pub fn quantity(&self, card_id: Uuid) -> i32 {
        self.row(card_id).map_or(1, |r| r.quantity)
    }

    /// The copies across `cards`, each counted as [`State::quantity`] counts it, for a section's header.
    #[must_use]
    pub fn copies(&self, cards: &[Card]) -> i32 {
        cards.iter().fold(0, |total, c| {
            total.saturating_add(self.quantity(c.scryfall_data.id))
        })
    }

    /// Whether [`NO_CARDS`] shows: the deck has loaded and either Main is on with the main board
    /// showing nothing, or the boards and filter leave nothing to list at all.
    #[must_use]
    pub fn no_cards(&self, display: &Display) -> bool {
        let no_main = display.groups.is_empty() && display.lands.is_empty();
        let nothing = no_main
            && display.maybe.is_empty()
            && display.side.is_empty()
            && display.zone.is_empty();
        self.loaded && ((self.boards.main && no_main) || nothing)
    }

    /// The Quick add input's text.
    #[must_use]
    pub fn quick_query(&self) -> &str {
        &self.quick.query
    }

    /// What floats over the Quick add input, or `None` while it is closed.
    #[must_use]
    pub fn quick_add(&self) -> Option<QuickAddResults> {
        if !self.quick.open {
            return None;
        }
        Some(if self.quick.searching {
            QuickAddResults::Searching
        } else if self.quick.results.is_empty() {
            in_deck(&self.quick.query, &self.entries).map_or(QuickAddResults::Empty, |name| {
                QuickAddResults::InDeck(name.to_owned())
            })
        } else {
            QuickAddResults::Found(self.quick.results.clone())
        })
    }

    /// The deck's card the Quick add query names in full, said over the matches. See [`named_in_deck`].
    #[must_use]
    pub fn quick_add_named(&self) -> Option<&str> {
        named_in_deck(&self.quick.query, &self.entries)
    }

    /// The deck's entries, as the screen holds them.
    #[must_use]
    pub fn entries(&self) -> &[DeckEntry] {
        &self.entries
    }

    /// The card the printing sheet was last opened on, or moved to by a save.
    #[must_use]
    pub fn printing(&self) -> Option<&Card> {
        self.printing.as_ref().map(|(card, _)| card)
    }

    /// The finish of the deck card the printing sheet is open on, which the sheet picks a copy
    /// for; `None` for a command zone card, which takes a printing alone, and with no sheet open.
    #[must_use]
    pub fn printing_finish(&self) -> Option<CardFinish> {
        let (card, None) = self.printing.as_ref()? else {
            return None;
        };
        deck_cards::copy_finish(&self.entries, card)
    }
}
