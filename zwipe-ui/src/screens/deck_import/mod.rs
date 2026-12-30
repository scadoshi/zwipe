//! Import: a pasted decklist or an Archidekt link into one board of a deck, adding to it or replacing it, with what came in and what did not.
//!
//! A drawer over the deck page. The client keeps a [`State`] for the page and sends [`Action::Open`] with the deck's id each time the drawer opens, and [`Action::Shut`] when it shuts. The model holds the From, Mode and Board picks, the import in flight, its result and an error the link field shows. The text being typed stays in the client, in its text area or input, and comes in on [`Action::Submit`]; [`Effect::Refill`] hands the client what the field holds next.
//!
//! After a run the results take the form's place, with no toast: [`count_line`], then what was set, what came in and what failed. [`Action::Again`] goes back to the form holding only the failed lines.

#[cfg(test)]
mod tests;

use std::{mem, slice};

use uuid::Uuid;
use zwipe_core::domain::deck::requests::import_deck_cards::{self, ImportDeckCards};
use zwipe_core::domain::deck::{self, ImportDeckCardsResult, ImportMode, UnresolvedCard};
use zwipe_core::domain::user::hints::OneTimeHint;

use crate::generation::{Generation, Ticket};

/// The screen's title.
pub const TITLE: &str = "Import";

/// The label on the chip row that picks the [`Source`].
pub const FROM: &str = "From";

/// The label on the chip row that picks the [`ImportMode`].
pub const MODE: &str = "Mode";

/// The label on the chip row that picks the [`Board`].
pub const BOARD: &str = "Board";

/// The explainer's words before the board in [`ImportMode::Add`].
pub const ADD_BEFORE: &str = "Adds to the ";

/// The explainer's words after the board in [`ImportMode::Add`].
pub const ADD_AFTER: &str = ". Cards already there take the new quantity.";

/// The explainer's words before the board in [`ImportMode::Replace`].
pub const REPLACE_BEFORE: &str = "Replaces every card on the ";

/// The explainer's words after the board in [`ImportMode::Replace`].
pub const REPLACE_AFTER: &str = ".";

/// The explainer's line while the source is [`Source::Archidekt`]: what else the import sets, and when.
pub const ARCHIDEKT_FILLS: &str = "Also sets the format and commander if the deck has none.";

/// The label over what an Archidekt import set on the deck.
pub const SET_ON_DECK: &str = "Set on the deck";

/// A [`set_rows`] row's tag for the format.
pub const SET_FORMAT: &str = "format";

/// A [`set_rows`] row's tag for a commander, partner or background.
pub const SET_COMMAND_ZONE: &str = "command zone";

/// What an import set on the deck, one row each: the format, then the command zone cards, commander first. Each is the value with its tag, [`SET_FORMAT`] or [`SET_COMMAND_ZONE`]. Empty when it set nothing.
#[must_use]
pub fn set_rows(result: &ImportDeckCardsResult) -> Vec<(String, &'static str)> {
    result
        .format_set
        .iter()
        .map(|f| (f.display_name().to_owned(), SET_FORMAT))
        .chain(
            result
                .commanders_set
                .iter()
                .map(|name| (name.clone(), SET_COMMAND_ZONE)),
        )
        .collect()
}

/// The label over the decklist box, for [`Source::Text`].
pub const TEXT_LABEL: &str = "Paste decklist";

/// The label over the link input, for [`Source::Archidekt`].
pub const URL_LABEL: &str = "Paste an Archidekt deck URL";

/// The label over the cards that came in.
pub const IMPORTED: &str = "Imported";

/// The label over the lines that did not resolve.
pub const FAILED: &str = "Failed";

/// The results' way back to the form, which then holds only the lines that failed.
pub const BACK: &str = "Back";

/// The submit button in [`ImportMode::Add`].
pub const IMPORT: &str = "Import";

/// The submit button in [`ImportMode::Replace`].
pub const REPLACE: &str = "Replace";

/// The confirm dialog's Cancel, which keeps the board as it is.
pub const CANCEL: &str = "Cancel";

/// The confirm dialog's title before a [`ImportMode::Replace`] import that clears `boards`.
#[must_use]
pub fn replace_title(boards: impl AsRef<[Board]>) -> String {
    format!("Replace the {}?", board_words(boards.as_ref()))
}

/// The confirm dialog's line before a [`ImportMode::Replace`] import that clears `boards`. The
/// import also clears the deck's undo history, so nothing brings the old cards back.
#[must_use]
pub fn replace_body(boards: impl AsRef<[Board]>) -> String {
    format!(
        "Every card on the {} comes off. You can't undo this.",
        board_words(boards.as_ref())
    )
}

/// The names of `boards` in a sentence: "mainboard", "mainboard and sideboard".
fn board_words(boards: &[Board]) -> String {
    let words: Vec<&str> = boards.iter().map(|board| board.word()).collect();
    match words.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => words.concat(),
    }
}

/// The boards a replace into `picked` clears: every board the lines of `text` land on, since a
/// list's own headings and `SB:` marks sort its cards while Main is picked. `picked` alone when
/// no line says more.
fn cleared_boards(picked: Board, text: &str) -> Vec<Board> {
    // The ids play no part in reading the lines.
    let id = Uuid::nil();
    let lines = match picked {
        Board::Main => ImportDeckCards::parse(id, id, text, true, None, ImportMode::Replace)
            .map_or_default(|import| import.lines),
        Board::Maybe | Board::Side => Vec::new(),
    };
    let named: Vec<Board> = Board::ALL
        .into_iter()
        .filter(|board| lines.iter().any(|line| Board::from(line.board) == *board))
        .collect();
    if named.is_empty() {
        vec![picked]
    } else {
        named
    }
}

/// The submit button while an import is out.
pub const IMPORTING: &str = "Importing…";

/// The line over the results: how many cards came in and how many failed.
#[must_use]
pub fn count_line(result: &ImportDeckCardsResult) -> String {
    let (imported, failed) = (result.imported.len(), result.unresolved.len());
    let plural = |n: usize| if n == 1 { "card" } else { "cards" };
    match (imported, failed) {
        (0, 0) => "No cards found".to_owned(),
        (0, n) => format!("{n} {} failed", plural(n)),
        (n, 0) => format!("Imported {n} {}", plural(n)),
        (n, m) => format!("Imported {n}, {m} failed"),
    }
}

/// The lines of `sent` that name a card in `failed`, in their order: each kept as typed, so its
/// count and printing come back with it. A line names a card when, past a leading count (`2` or
/// `2x`), it starts with the card's name, ignoring case, followed by its end, a space or a `(`.
/// The heading a kept line stood under comes back over it wherever the board changes, starting
/// from the mainboard, so a corrected card goes where the list had it.
fn failed_lines(sent: &str, failed: &[UnresolvedCard]) -> String {
    let names: Vec<String> = failed.iter().map(|c| c.name.to_lowercase()).collect();
    let names_a_failed = |line: &str| {
        let body = line.trim_start();
        let body = import_deck_cards::after_sideboard_mark(body).unwrap_or(body);
        let body = body
            .split_once(' ')
            .filter(|(count, _)| {
                let digits = count.strip_suffix(['x', 'X']).unwrap_or(count);
                !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
            })
            .map_or(body, |(_, rest)| rest.trim_start())
            .to_lowercase();
        names.iter().any(|name| {
            body.strip_prefix(name.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '(']))
        })
    };
    let mut kept: Vec<&str> = Vec::new();
    let mut kept_board = deck::Board::Deck;
    let mut heading: Option<(&str, deck::Board)> = None;
    for line in sent.lines() {
        if let Some(board) = import_deck_cards::heading_board(line) {
            heading = Some((line, board));
        } else if names_a_failed(line) {
            if let Some((words, board)) = heading.take_if(|(_, board)| *board != kept_board) {
                kept.push(words);
                kept_board = board;
            }
            kept.push(line);
        }
    }
    kept.join("\n")
}

/// Where the cards come from.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// A pasted decklist.
    #[default]
    Text,
    /// An Archidekt deck link.
    Archidekt,
}

impl Source {
    /// Every source, in chip order.
    pub const ALL: [Self; 2] = [Self::Text, Self::Archidekt];

    /// The chip's words.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Archidekt => "Archidekt",
        }
    }
}

/// Every mode, in chip order.
pub const MODES: [ImportMode; 2] = [ImportMode::Add, ImportMode::Replace];

/// The Mode chip's words for `mode`.
#[must_use]
pub fn mode_label(mode: ImportMode) -> &'static str {
    match mode {
        ImportMode::Add => "Add",
        ImportMode::Replace => "Replace",
    }
}

/// The board the cards go to.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Board {
    /// The main deck. Sends no board, so a pasted list's section headers still sort its cards.
    #[default]
    Main,
    /// The maybeboard.
    Maybe,
    /// The sideboard.
    Side,
}

impl Board {
    /// Every board, in chip order.
    pub const ALL: [Self; 3] = [Self::Main, Self::Maybe, Self::Side];

    /// The chip's words.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Main => "Main",
            Self::Maybe => "Maybe",
            Self::Side => "Side",
        }
    }

    /// The board sent with the import: none for [`Board::Main`].
    #[must_use]
    pub fn wire(self) -> Option<&'static str> {
        match self {
            Self::Main => None,
            Self::Maybe => Some("maybeboard"),
            Self::Side => Some("sideboard"),
        }
    }

    /// The board's name in the explainer line.
    #[must_use]
    pub fn word(self) -> &'static str {
        self.wire().unwrap_or("mainboard")
    }
}

impl From<deck::Board> for Board {
    fn from(board: deck::Board) -> Self {
        match board {
            deck::Board::Deck => Self::Main,
            deck::Board::Maybeboard => Self::Maybe,
            deck::Board::Sideboard => Self::Side,
        }
    }
}

/// One board where a list of them is asked for.
impl AsRef<[Self]> for Board {
    fn as_ref(&self) -> &[Self] {
        slice::from_ref(self)
    }
}

/// The line under the chips: [`before`](Self::before), the board highlighted, then [`after`](Self::after).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Explainer {
    /// The words before the board.
    pub before: &'static str,
    /// The board's name, drawn highlighted.
    pub board: &'static str,
    /// The words after the board.
    pub after: &'static str,
    /// What else the import sets, [`ARCHIDEKT_FILLS`] for an Archidekt link, `None` for a decklist.
    pub fills: Option<&'static str>,
}

/// What a user does on Import, and each reply the client hands back.
#[derive(Debug, Clone)]
pub enum Action {
    /// Opens the screen for this deck, on Add whatever was picked before: offers the hint once per visit.
    Open(Uuid),
    /// Picks where the cards come from. The client keeps the text and the link it holds for each.
    PickSource(Source),
    /// Picks whether the import adds or replaces.
    PickMode(ImportMode),
    /// Picks the board the cards go to.
    PickBoard(Board),
    /// Sends the import. Does nothing while one is out, before [`Action::Open`], or when `input` trims to nothing. In [`ImportMode::Replace`] it asks first, with [`Effect::ConfirmReplace`], and holds `input` for [`Action::ConfirmReplace`].
    Submit {
        /// The active input as typed: the decklist for [`Source::Text`], the link for [`Source::Archidekt`].
        input: String,
    },
    /// The user confirmed the replace: sends the import held since [`Action::Submit`]. A dialog closed without it sends nothing, and the next [`Action::Submit`] holds its own input.
    ConfirmReplace,
    /// The import holding `ticket` went through.
    Imported {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// What came in and what did not.
        result: ImportDeckCardsResult,
    },
    /// The import holding `ticket` failed. The client has already reported it, and raised its error toast unless the link field shows it as `on_field`.
    Failed {
        /// The ticket from the effect this answers.
        ticket: Ticket,
        /// The words the link field shows under it, for a link Archidekt can't import.
        on_field: Option<String>,
    },
    /// The answer to the import holding `ticket` was lost, so its cards may be in the deck. The client has already reported it and raised its error toast.
    Lost {
        /// The ticket from the effect this answers.
        ticket: Ticket,
    },
    /// The drawer shut. An import still out keeps going, and its result waits for the next [`Action::Open`].
    Shut,
    /// The user changed the active input: the field's error goes.
    Edited,
    /// Goes back from the results to the form, holding only the lines that failed, on Text and Add so a second run never replaces what came in.
    Again,
    /// The request holding `ticket` found no deck: the server no longer has it. The client has already reported it and raised its toast.
    Gone {
        /// The ticket from the request this answers.
        ticket: Ticket,
    },
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Effect {
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Imports a pasted decklist; answers with [`Action::Imported`] or [`Action::Failed`] carrying `ticket`.
    ImportDeckCards {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck the cards go into.
        deck_id: Uuid,
        /// The decklist as typed.
        text: String,
        /// The board to send, from [`Board::wire`].
        board: Option<&'static str>,
        /// Whether the import adds or replaces.
        mode: ImportMode,
    },
    /// Imports an Archidekt deck; answers with [`Action::Imported`] or [`Action::Failed`] carrying `ticket`.
    ImportArchidektDeck {
        /// The ticket to hand back.
        ticket: Ticket,
        /// The deck the cards go into.
        deck_id: Uuid,
        /// The link as typed.
        url: String,
        /// The board to send, from [`Board::wire`].
        board: Option<&'static str>,
        /// Whether the import adds or replaces.
        mode: ImportMode,
    },
    /// Asks the user to confirm a replace: the client opens a dialog with [`replace_title`] and [`replace_body`] for [`State::cleared`], this picked board or the ones the list names, and answers with [`Action::ConfirmReplace`] if the user goes ahead.
    ConfirmReplace(Board),
    /// Clears this deck's undo history and reloads the deck, after an import that changed the deck or may have.
    ClearUndo(Uuid),
    /// Puts these words in the decklist field and empties the link field.
    Refill(String),
    /// Closes the drawer and leaves for the deck list: the deck is gone.
    DeckGone,
}

/// Where the import stands.
#[derive(Debug, Default, Clone)]
enum Phase {
    /// Nothing sent yet, or the last import failed.
    #[default]
    Idle,
    /// An import is out.
    Importing,
    /// The last import went through with this result.
    Done(ImportDeckCardsResult),
}

/// Whether the visit has offered the one-time hint yet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
enum HintOffer {
    #[default]
    Waiting,
    Offered,
}

/// Import for one visit. Starts on Text, Add and Main with nothing sent; send [`Action::Open`] when the screen opens.
///
/// Not `PartialEq`: the result it holds is zwipe-core's `ImportDeckCardsResult`, which has none.
#[derive(Debug, Default, Clone)]
pub struct State {
    deck_id: Option<Uuid>,
    source: Source,
    mode: ImportMode,
    board: Board,
    phase: Phase,
    hint: HintOffer,
    tickets: Generation,
    /// The input a replace waits to send until the user confirms it.
    held: Option<String>,
    /// The boards the last replace that asked would clear.
    cleared: Vec<Board>,
    /// The source and input the last import sent, which [`Action::Again`] takes its failed lines from. The pick may have moved on since.
    sent: Option<(Source, String)>,
    /// What the link field shows under it.
    field_error: Option<String>,
    /// Whether the drawer is open.
    shown: bool,
    /// Whether the last result landed while the drawer was shut and hasn't shown yet.
    unseen: bool,
}

impl State {
    /// The drawer as it first draws: Text, Add and Main picked, nothing sent.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// A reply whose ticket a newer import has replaced changes nothing. The hint is offered once, on the first [`Action::Open`]. Opening again after a run starts over on the form with the fields empty and the picks kept, unless its result landed while the drawer was shut: that one shows first.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Open(deck_id) => {
                self.deck_id = Some(deck_id);
                // Replace wipes a board, so it is never the pick a drawer opens on.
                self.mode = ImportMode::Add;
                self.shown = true;
                let unseen = mem::take(&mut self.unseen);
                let mut effects = Vec::new();
                if self.result().is_some() && !unseen {
                    self.phase = Phase::Idle;
                    effects.push(Effect::Refill(String::new()));
                }
                if self.hint == HintOffer::Waiting {
                    self.hint = HintOffer::Offered;
                    effects.push(Effect::OfferHint(OneTimeHint::Import));
                }
                return effects;
            }
            Action::PickSource(source) => {
                self.source = source;
                self.field_error = None;
            }
            Action::PickMode(mode) => self.mode = mode,
            Action::PickBoard(board) => self.board = board,
            Action::Submit { input } => {
                if self.mode.is_replace() && self.deck_id.is_some() && self.can_submit(&input) {
                    self.cleared = match self.source {
                        Source::Text => cleared_boards(self.board, &input),
                        Source::Archidekt => vec![self.board],
                    };
                    self.held = Some(input);
                    return vec![Effect::ConfirmReplace(self.board)];
                }
                return self.submit(input).into_iter().collect();
            }
            Action::ConfirmReplace => {
                return self
                    .held
                    .take()
                    .and_then(|input| self.submit(input))
                    .into_iter()
                    .collect();
            }
            Action::Imported { ticket, result } => return self.imported(ticket, result),
            Action::Failed { ticket, on_field } => {
                if self.lands(ticket) {
                    self.phase = Phase::Idle;
                    self.field_error = on_field;
                }
            }
            Action::Gone { ticket } => {
                if self.lands(ticket) {
                    self.phase = Phase::Idle;
                }
                return vec![Effect::DeckGone];
            }
            Action::Lost { ticket } => return self.lost(ticket).into_iter().collect(),
            Action::Shut => self.shown = false,
            Action::Edited => self.field_error = None,
            Action::Again => return self.again().into_iter().collect(),
        }
        Vec::new()
    }

    /// Starts the import, clearing the last result, unless [`Self::can_submit`] says no.
    fn submit(&mut self, input: String) -> Option<Effect> {
        let deck_id = self.deck_id?;
        if !self.can_submit(&input) {
            return None;
        }
        self.phase = Phase::Importing;
        self.field_error = None;
        self.sent = Some((self.source, input.clone()));
        let ticket = self.tickets.next_ticket();
        let (board, mode) = (self.board.wire(), self.mode);
        Some(match self.source {
            Source::Text => Effect::ImportDeckCards {
                ticket,
                deck_id,
                text: input,
                board,
                mode,
            },
            Source::Archidekt => Effect::ImportArchidektDeck {
                ticket,
                deck_id,
                url: input,
                board,
                mode,
            },
        })
    }

    /// Shows `result` in the form's place and clears the undo history when it changed the deck: cards came in, or it set the format or the command zone.
    fn imported(&mut self, ticket: Ticket, result: ImportDeckCardsResult) -> Vec<Effect> {
        if !self.lands(ticket) {
            return Vec::new();
        }
        let changed = !result.imported.is_empty()
            || result.format_set.is_some()
            || !result.commanders_set.is_empty();
        let clear = self.deck_id.filter(|_| changed).map(Effect::ClearUndo);
        self.phase = Phase::Done(result);
        self.unseen = !self.shown;
        clear.into_iter().collect()
    }

    /// Frees the form and clears the undo history, since the cards may be in the deck.
    fn lost(&mut self, ticket: Ticket) -> Option<Effect> {
        if !self.lands(ticket) {
            return None;
        }
        self.phase = Phase::Idle;
        self.deck_id.map(Effect::ClearUndo)
    }

    /// Back from the results to the form, on Text and Add, the field holding the lines that
    /// failed: the decklist's own lines, or for a link each failed card's name.
    fn again(&mut self) -> Option<Effect> {
        let Phase::Done(result) = &self.phase else {
            return None;
        };
        let lines = match &self.sent {
            Some((Source::Text, sent)) => failed_lines(sent, &result.unresolved),
            Some((Source::Archidekt, _)) | None => result
                .unresolved
                .iter()
                .map(|c| format!("1 {}", c.name))
                .collect::<Vec<_>>()
                .join("\n"),
        };
        self.phase = Phase::Idle;
        self.source = Source::Text;
        self.mode = ImportMode::Add;
        Some(Effect::Refill(lines))
    }

    /// Whether a reply holding `ticket` answers the import still out.
    fn lands(&self, ticket: Ticket) -> bool {
        matches!(self.phase, Phase::Importing) && self.tickets.is_current(ticket)
    }

    /// The deck, once [`Action::Open`] has named it.
    #[must_use]
    pub fn deck_id(&self) -> Option<Uuid> {
        self.deck_id
    }

    /// The picked source.
    #[must_use]
    pub fn source(&self) -> Source {
        self.source
    }

    /// The picked mode.
    #[must_use]
    pub fn mode(&self) -> ImportMode {
        self.mode
    }

    /// The picked board.
    #[must_use]
    pub fn board(&self) -> Board {
        self.board
    }

    /// The boards the replace being confirmed clears, which its dialog names. They stay until
    /// the next one asks, so the words hold while the dialog closes.
    #[must_use]
    pub fn cleared(&self) -> &[Board] {
        &self.cleared
    }

    /// Whether an import is out.
    #[must_use]
    pub fn importing(&self) -> bool {
        matches!(self.phase, Phase::Importing)
    }

    /// The last import's result, which the drawer shows in the form's place, until [`Action::Again`] or the next [`Action::Open`]. A failed import leaves none.
    #[must_use]
    pub fn result(&self) -> Option<&ImportDeckCardsResult> {
        match &self.phase {
            Phase::Done(result) => Some(result),
            Phase::Idle | Phase::Importing => None,
        }
    }

    /// What the link field shows under it: why Archidekt couldn't import the link.
    #[must_use]
    pub fn field_error(&self) -> Option<&str> {
        self.field_error.as_deref()
    }

    /// Whether the submit button takes a press with `input` as the active input: no import out, and something left once trimmed.
    #[must_use]
    pub fn can_submit(&self, input: &str) -> bool {
        !self.importing() && !input.trim().is_empty()
    }

    /// The submit button's words.
    #[must_use]
    pub fn submit_label(&self) -> &'static str {
        if self.importing() {
            IMPORTING
        } else if self.mode.is_replace() {
            REPLACE
        } else {
            IMPORT
        }
    }

    /// The line under the chips for the picked mode and board.
    #[must_use]
    pub fn explainer(&self) -> Explainer {
        let (before, after) = if self.mode.is_replace() {
            (REPLACE_BEFORE, REPLACE_AFTER)
        } else {
            (ADD_BEFORE, ADD_AFTER)
        };
        Explainer {
            before,
            board: self.board.word(),
            after,
            fills: (self.source == Source::Archidekt).then_some(ARCHIDEKT_FILLS),
        }
    }
}
