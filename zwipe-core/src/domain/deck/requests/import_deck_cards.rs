//! Deck card import operation.
//!
//! Parses plain-text decklists (`[qty] [card name] [(SET) number]` per line),
//! resolves card names and named printings against the database, and
//! bulk-inserts matched cards.
//! Supports `// Sideboard` and `// Maybeboard` section headers, and MTGA's bare
//! ones: `Deck`, `Commander`, `Companion`, `Sideboard`, and `About` with the
//! deck's name under it.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::card::card_finish::CardFinish;
use crate::domain::deck::{Board, Format, ImportMode};
use crate::domain::user::models::username::ZERO_WIDTH;

/// Most copies one import line may ask for. Far above any real deck, low
/// enough that summing every line of a request-sized body stays inside `i32`.
pub const MAX_IMPORT_LINE_QUANTITY: i32 = 9_999;

/// Most card lines one import may hold. A deck holds at most 500 cards, so
/// a real list never comes close; past it the import fails rather than
/// resolving every line.
pub const MAX_IMPORT_LINES: usize = 1_000;

/// An import with more than [`MAX_IMPORT_LINES`] card lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("too many card lines, the limit is {MAX_IMPORT_LINES}")]
pub struct TooManyImportLines;

/// A parsed line from import text.
#[derive(Debug, Clone)]
pub struct ImportLine {
    /// Number of copies.
    pub quantity: i32,
    /// Card name (as entered by the user).
    pub card_name: String,
    /// The line's other possible name, for when no card is called `card_name`: parentheses can
    /// be part of a name, a set code or a note, and the text alone can't always say which. `None`
    /// when the line reads only one way.
    pub other_name: Option<String>,
    /// The printing the line names after the card name, if any.
    pub printing: Option<NamedPrinting>,
    /// The finish the line marks, if any: Moxfield's and Archidekt's `*F*` for foil and `*E*`
    /// for etched.
    pub finish: Option<CardFinish>,
    /// Which board this card belongs to.
    pub board: Board,
}

/// The printing an import line names after the card name, as Moxfield,
/// Archidekt and MTGA write it: `(ISD) 78`. The import uses that printing when
/// the database has it for the named card, and the card's default printing
/// otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NamedPrinting {
    /// The set code, lowercased (`isd`), matching Scryfall's `set`.
    pub set_code: String,
    /// The collector number, when the line gives one. Can hold non-digits
    /// (`78a`, `★12`).
    pub collector_number: Option<String>,
}

/// Validated import request.
#[derive(Debug, Clone)]
pub struct ImportDeckCards {
    /// Requesting user (for authorization).
    pub user_id: Uuid,
    /// Deck to import into.
    pub deck_id: Uuid,
    /// Parsed import lines.
    pub lines: Vec<ImportLine>,
    /// Lines refused at parse time (a quantity over
    /// [`MAX_IMPORT_LINE_QUANTITY`]), each with its line number in the reason.
    pub rejected: Vec<UnresolvedCard>,
    /// Whether the requesting user's email is verified.
    pub email_verified: bool,
    /// Add on top of each board, or replace each board present in the import.
    pub mode: ImportMode,
}

impl ImportDeckCards {
    /// Parses plain text into an import request.
    ///
    /// Format: `[qty] [card name]` per line.
    /// Quantity defaults to 1 if the first word is not a number.
    /// Zero-width characters at either end of a line, such as a file's
    /// byte-order mark, are dropped with the whitespace.
    /// Empty and whitespace-only lines are skipped. A line asking for more than
    /// [`MAX_IMPORT_LINE_QUANTITY`] copies lands in `rejected` with its line
    /// number instead of `lines`.
    /// A line that starts with `SB:` goes to the sideboard.
    /// When `board_override` is `Some`, every imported line is placed on that
    /// board and section headers in the text are ignored.
    /// With [`ImportMode::Replace`], each board present in the import is
    /// replaced (cards on it not in the import are removed).
    ///
    /// # Errors
    ///
    /// Returns [`TooManyImportLines`] once the text passes
    /// [`MAX_IMPORT_LINES`] card lines. Blank lines and section headers don't
    /// count; a line refused for its quantity does.
    pub fn parse(
        user_id: Uuid,
        deck_id: Uuid,
        text: &str,
        email_verified: bool,
        board_override: Option<Board>,
        mode: ImportMode,
    ) -> Result<Self, TooManyImportLines> {
        let mut current_board = board_override.unwrap_or(Board::Deck);
        let mut lines = Vec::new();
        let mut rejected = Vec::new();
        let mut card_lines: usize = 0;

        let mut text_lines = text.lines().enumerate().peekable();
        while let Some((index, line)) = text_lines.next() {
            let trimmed = trim_line(line);
            if trimmed.is_empty() {
                continue;
            }

            match read_heading(trimmed) {
                Some(Heading::Board(board)) => {
                    current_board = board_override.unwrap_or(board);
                    continue;
                }
                Some(Heading::About) => {
                    text_lines.next_if(|(_, next)| is_deck_name(trim_line(next)));
                    continue;
                }
                Some(Heading::Comment) => continue,
                None => {}
            }
            // An empty comment is passed over only when the board is already chosen.
            if board_override.is_some() && trimmed.starts_with("//") {
                continue;
            }

            // An `SB:` line names its own board and leaves the lines after it on theirs.
            let (trimmed, board) = match after_sideboard_mark(trimmed) {
                Some(card) => (card, board_override.unwrap_or(Board::Sideboard)),
                None => (trimmed, current_board),
            };

            card_lines = card_lines.saturating_add(1);
            if card_lines > MAX_IMPORT_LINES {
                return Err(TooManyImportLines);
            }

            let (quantity, rest) = match trimmed.split_once(char::is_whitespace) {
                Some((first, rest)) => {
                    // Handle "4" or "4x" quantity prefix. A leading `+` is part
                    // of the name ("+2 Mace"), though `i32` parsing accepts it.
                    let stripped = first.strip_suffix('x').unwrap_or(first);
                    match stripped.parse::<i32>() {
                        Ok(qty) if !stripped.starts_with('+') => (qty, rest.trim()),
                        _ => (1, trimmed),
                    }
                }
                None => (1, trimmed),
            };
            let card_name = strip_trailing_metadata(rest);
            let other_name = other_reading(rest, &card_name);
            let printing = named_printing(rest);
            let finish = marked_finish(rest);
            if card_name.is_empty() || quantity < 1 {
                continue;
            }
            if quantity > MAX_IMPORT_LINE_QUANTITY {
                let line_number = index.saturating_add(1);
                rejected.push(UnresolvedCard {
                    name: card_name,
                    reason: format!(
                        "line {line_number}: quantity is over the {MAX_IMPORT_LINE_QUANTITY} limit"
                    ),
                });
                continue;
            }
            lines.push(ImportLine {
                quantity,
                card_name,
                other_name,
                printing,
                finish,
                board,
            });
        }
        Ok(Self {
            user_id,
            deck_id,
            lines,
            rejected,
            email_verified,
            mode,
        })
    }
}

/// A line of the text without the whitespace and zero-width characters at its ends.
fn trim_line(line: &str) -> &str {
    line.trim_matches(|c: char| c.is_whitespace() || ZERO_WIDTH.contains(&c))
}

/// A line that says something about the list instead of naming a card.
enum Heading {
    /// The cards under it go on this board.
    Board(Board),
    /// MTGA's `About`, with the deck's name on the line under it.
    About,
    /// Any other `//` line.
    Comment,
}

/// Reads a trimmed line as a heading, or `None` when it is a card line. Letter case and a
/// closing colon don't matter.
fn read_heading(line: &str) -> Option<Heading> {
    if let Some(comment) = line.strip_prefix("//") {
        return match without_colon(comment).to_lowercase().as_str() {
            "" => None,
            "sideboard" => Some(Heading::Board(Board::Sideboard)),
            "maybeboard" => Some(Heading::Board(Board::Maybeboard)),
            "deck" => Some(Heading::Board(Board::Deck)),
            _ => Some(Heading::Comment),
        };
    }
    match without_colon(line).to_lowercase().as_str() {
        "deck" | "mainboard" | "commander" | "companion" => Some(Heading::Board(Board::Deck)),
        "sideboard" => Some(Heading::Board(Board::Sideboard)),
        "maybeboard" => Some(Heading::Board(Board::Maybeboard)),
        "about" => Some(Heading::About),
        _ => None,
    }
}

/// The board a list's line sends the cards under it to, when the line is a heading such as
/// `Sideboard` or `// Maybeboard`, or `None` for any other line.
#[must_use]
pub fn heading_board(line: &str) -> Option<Board> {
    if let Some(Heading::Board(board)) = read_heading(trim_line(line)) {
        Some(board)
    } else {
        None
    }
}

/// The card a trimmed line holds after an `SB:` in front, the mark some lists put on each
/// sideboard card in place of a heading, or `None` without one. Letter case doesn't matter.
#[must_use]
pub fn after_sideboard_mark(line: &str) -> Option<&str> {
    let (mark, card) = line.split_once(':')?;
    mark.eq_ignore_ascii_case("sb").then(|| card.trim_start())
}

/// Whether a trimmed line is MTGA's `Name` followed by the deck's name, which may be missing.
fn is_deck_name(line: &str) -> bool {
    line.split_whitespace()
        .next()
        .is_some_and(|word| word.eq_ignore_ascii_case("name"))
}

/// A section header's words, trimmed, without the colon some lists end one with.
fn without_colon(header: &str) -> &str {
    let header = header.trim();
    header.strip_suffix(':').unwrap_or(header).trim_end()
}

/// A pair of parentheses on an import line, split at its edges.
struct Parens<'line> {
    /// Everything before the opening parenthesis.
    before: &'line str,
    /// What the parentheses hold, trimmed.
    inside: &'line str,
    /// Everything after the closing parenthesis.
    after: &'line str,
}

impl Parens<'_> {
    /// Whether they hold what could be a set code: letters and digits alone.
    fn could_be_set(&self) -> bool {
        !self.inside.is_empty() && self.inside.chars().all(|c| c.is_ascii_alphanumeric())
    }

    /// The word after them, unless it is a `*F*` marker.
    fn number(&self) -> Option<&str> {
        self.after
            .split_whitespace()
            .next()
            .filter(|word| !word.starts_with('*'))
    }
}

/// The part of a line before its `[Tag]`s, whose own text can hold parentheses.
fn before_tags(s: &str) -> &str {
    s.split_once('[').map_or(s, |(head, _)| head)
}

/// The parentheses in `head` that name a set: the last ones that could and have a collector
/// number after them, else the first ones that could. The number tells `(UST) 57` from the name's
/// own `(Used)` in `"Hazmat Suit (Used) (UST) 57"`.
fn set_parens(head: &str) -> Option<Parens<'_>> {
    let candidates: Vec<Parens<'_>> = head
        .match_indices('(')
        .filter_map(|(open, _)| {
            let (before, rest) = head.split_at_checked(open)?;
            let (inside, after) = rest.strip_prefix('(')?.split_once(')')?;
            Some(Parens {
                before,
                inside: inside.trim(),
                after,
            })
        })
        .filter(Parens::could_be_set)
        .collect();
    let numbered = candidates.iter().rposition(|parens| {
        parens
            .number()
            .is_some_and(|word| word.contains(|c: char| c.is_ascii_digit()))
    });
    candidates.into_iter().nth(numbered.unwrap_or(0))
}

/// Strips trailing metadata from a card name, keeping parentheses that can't be a set code.
///
/// Handles formats like:
/// - Moxfield: `"Aether Hub"` (no metadata)
/// - Archidekt: `"Aether Hub (drc) 145 [Land]"` → `"Aether Hub"`
/// - Archidekt foil: `"Dr. Madison Li (pip) 531 *F* [Draw]"` → `"Dr. Madison Li"`
/// - A bare marked line: `"Sol Ring *F*"` → `"Sol Ring"`
/// - A name with its own: `"B.F.M. (Big Furry Monster) (ugl) 28"` → `"B.F.M. (Big Furry Monster)"`
///
/// Empty for a line that opens with a parenthesis: a note, since no card's name does.
fn strip_trailing_metadata(s: &str) -> String {
    let head = before_tags(s);
    if head.trim_start().starts_with('(') {
        return String::new();
    }
    let name = set_parens(head).map_or(head, |set| set.before);
    name.match_indices('*')
        .find_map(|(star, _)| {
            let before = name.get(..star)?;
            before.ends_with(char::is_whitespace).then_some(before)
        })
        .unwrap_or(name)
        .trim()
        .to_string()
}

/// The other name a line could mean beside `card_name`: the text before its first parenthesis
/// (`"Sol Ring (Extended Art)"` -> `"Sol Ring"`), or, when that is `card_name` already, the text
/// through the parentheses read as a set (`"Hazmat Suit (Used)"`).
fn other_reading(s: &str, card_name: &str) -> Option<String> {
    let head = before_tags(s);
    let short = head.split_once('(')?.0.trim();
    let other = if short == card_name {
        let set = set_parens(head)?;
        format!("{}({})", set.before, set.inside)
    } else {
        short.to_string()
    };
    (!other.is_empty()).then_some(other)
}

/// The printing named after a card name: the set code in parentheses, then
/// the collector number when the next word is one (not a `*F*` foil marker or
/// a `[Tag]`).
///
/// - `"Aether Hub (drc) 145 [Land]"` -> `drc`, `145`
/// - `"Sol Ring (C21)"` -> `c21`, no number
/// - `"Aether Hub [Land]"` -> `None`
fn named_printing(s: &str) -> Option<NamedPrinting> {
    let set = set_parens(before_tags(s))?;
    Some(NamedPrinting {
        set_code: set.inside.to_ascii_lowercase(),
        collector_number: set.number().map(str::to_string),
    })
}

/// The finish a line marks after the card name: `*F*` for foil, `*E*` for etched, as Moxfield
/// and Archidekt write them (either case). `None` for an unmarked line, a nonfoil copy.
fn marked_finish(s: &str) -> Option<CardFinish> {
    s.split_whitespace().find_map(|word| match word {
        "*F*" | "*f*" => Some(CardFinish::Foil),
        "*E*" | "*e*" => Some(CardFinish::Etched),
        _ => None,
    })
}

/// The front face of a double-faced card's canonical name (`"A // B"` -> `"A"`),
/// or `None` for a single-faced name. Import indexes a card under both its full
/// name and this front face, so a decklist entry that names only the front
/// still resolves.
#[must_use]
pub fn dfc_front_face(name: &str) -> Option<&str> {
    name.split_once(" // ").map(|(front, _)| front.trim())
}

/// The front face of a user-entered card name: everything before the first
/// slash, trimmed. Collapses `"A // B"`, `"A / B"`, and `"A"` to the same key so
/// all three resolve to the double-faced card. Returns the whole trimmed name
/// when there's no slash.
#[must_use]
pub fn entry_front_face(name: &str) -> &str {
    match name.split_once('/') {
        Some((front, _)) => front.trim(),
        None => name.trim(),
    }
}

/// The spelling of a card name that import matches by: lowercase, curly quotes made straight, and
/// each run of whitespace, no-break spaces included, made one space.
///
/// ```
/// use zwipe_core::domain::deck::requests::import_deck_cards::name_key;
///
/// assert_eq!(name_key("Urza\u{2019}s\u{a0} Saga"), "urza's saga");
/// ```
#[must_use]
pub fn name_key(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['\u{2018}', '\u{2019}'], "'")
        .replace(['\u{201c}', '\u{201d}'], "\"")
        .to_lowercase()
}

/// A successfully imported card.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedCard {
    /// Card name that was resolved.
    pub name: String,
    /// Number of copies imported.
    pub quantity: i32,
}

/// A card name that couldn't be resolved.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnresolvedCard {
    /// The card name from the import text.
    pub name: String,
    /// Why it couldn't be resolved.
    pub reason: String,
}

/// Import operation result.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportDeckCardsResult {
    /// Cards that were successfully imported, sorted by name.
    pub imported: Vec<ImportedCard>,
    /// Card names that couldn't be resolved.
    pub unresolved: Vec<UnresolvedCard>,
    /// The format an Archidekt import set on a deck that had none. `None`
    /// when it set nothing, from a text import, and from older servers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format_set: Option<Format>,
    /// The cards an Archidekt import set as the deck's commander, partner or
    /// background where those were empty, commander first. Empty when it set
    /// none, from a text import, and from older servers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commanders_set: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_text(text: &str) -> Result<ImportDeckCards, TooManyImportLines> {
        ImportDeckCards::parse(
            Uuid::nil(),
            Uuid::nil(),
            text,
            /* email_verified */ false,
            None,
            ImportMode::Add,
        )
    }

    fn parse_lines(text: &str) -> Vec<ImportLine> {
        parse_text(text).unwrap().lines
    }

    #[test]
    fn zero_width_characters_around_a_line_are_not_part_of_it() {
        for zero_width in ZERO_WIDTH {
            let text = format!(
                "{zero_width}1 Sol Ring\n{zero_width}Sideboard{zero_width}\n2 Island {zero_width}\n{zero_width}\n"
            );
            let lines = parse_lines(&text);
            let read: Vec<(i32, &str, Board)> = lines
                .iter()
                .map(|line| (line.quantity, line.card_name.as_str(), line.board))
                .collect();
            assert_eq!(
                read,
                [
                    (1, "Sol Ring", Board::Deck),
                    (2, "Island", Board::Sideboard)
                ],
                "{zero_width:?}"
            );
        }
    }

    #[test]
    fn a_section_header_may_end_in_a_colon() {
        let text = "1 Sol Ring\nSideboard:\n1 Island\n// Maybeboard:\n1 Forest\n//Deck :\n1 Swamp\nSIDEBOARD :\n1 Plains\n";
        let lines = parse_lines(text);
        let read: Vec<(&str, Board)> = lines
            .iter()
            .map(|line| (line.card_name.as_str(), line.board))
            .collect();
        assert_eq!(
            read,
            [
                ("Sol Ring", Board::Deck),
                ("Island", Board::Sideboard),
                ("Forest", Board::Maybeboard),
                ("Swamp", Board::Deck),
                ("Plains", Board::Sideboard)
            ]
        );
    }

    #[test]
    fn a_line_marked_sb_goes_to_the_sideboard_and_the_next_stays_where_it_was() {
        let text = "2 Sol Ring\nSB: 1 Pithing Needle (MID) 257\nsb:3x Duress\n1 Island\nSB:";
        let got: Vec<_> = parse_lines(text)
            .into_iter()
            .map(|line| (line.quantity, line.card_name, line.board))
            .collect();
        let want = [
            (2, "Sol Ring", Board::Deck),
            (1, "Pithing Needle", Board::Sideboard),
            (3, "Duress", Board::Sideboard),
            (1, "Island", Board::Deck),
        ];
        assert_eq!(
            got,
            want.map(|(quantity, name, board)| (quantity, name.to_owned(), board)),
        );
    }

    #[test]
    fn card_lines_past_the_limit_fail_the_import() {
        let lines = |n: usize| "1 Island\n".repeat(n);
        let at_limit = parse_text(&lines(MAX_IMPORT_LINES)).unwrap();
        assert_eq!(at_limit.lines.len(), MAX_IMPORT_LINES);
        assert!(parse_text(&lines(MAX_IMPORT_LINES + 1)).is_err());
    }

    #[test]
    fn headers_and_blank_lines_do_not_count_toward_the_limit() {
        let text = format!(
            "// Deck\n\n{}// Sideboard\nSideboard\n\n",
            "1 Island\n".repeat(MAX_IMPORT_LINES)
        );
        assert_eq!(parse_text(&text).unwrap().lines.len(), MAX_IMPORT_LINES);
    }

    #[test]
    fn rejected_lines_count_toward_the_limit() {
        let text = format!("{}10000 Island\n", "1 Island\n".repeat(MAX_IMPORT_LINES));
        assert!(
            parse_text(&text).is_err(),
            "an over-quantity line is still a card line"
        );
    }

    /// Does an entry (as the user typed it) resolve to a card stored under
    /// `stored_name`? Mirrors the import: the card is indexed by its full name
    /// and front face; the entry is tried as-written then by its front face.
    fn resolves(entry: &str, stored_name: &str) -> bool {
        let index: Vec<String> = std::iter::once(stored_name.to_lowercase())
            .chain(dfc_front_face(stored_name).map(str::to_lowercase))
            .collect();
        let entry = entry.to_lowercase();
        let front = entry_front_face(&entry).to_lowercase();
        index.contains(&entry) || index.contains(&front)
    }

    #[test]
    fn dfc_front_face_extracts_only_double_faced() {
        assert_eq!(
            dfc_front_face("Boggart Trawler // Boggart Bog"),
            Some("Boggart Trawler")
        );
        assert_eq!(dfc_front_face("Lightning Bolt"), None);
    }

    #[test]
    fn entry_front_face_collapses_separators() {
        assert_eq!(
            entry_front_face("Boggart Trawler // Boggart Bog"),
            "Boggart Trawler"
        );
        assert_eq!(
            entry_front_face("Boggart Trawler / Boggart Bog"),
            "Boggart Trawler"
        );
        assert_eq!(entry_front_face("Boggart Trawler"), "Boggart Trawler");
        assert_eq!(entry_front_face("Lightning Bolt"), "Lightning Bolt");
    }

    #[test]
    fn double_faced_card_resolves_from_every_format() {
        let card = "Boggart Trawler // Boggart Bog";
        for entry in [
            "Boggart Trawler // Boggart Bog", // full name
            "Boggart Trawler / Boggart Bog",  // single-slash spelling
            "Boggart Trawler",                // front face only
            "boggart trawler",                // case-insensitive front
        ] {
            assert!(
                resolves(entry, card),
                "entry {entry:?} should resolve to {card:?}"
            );
        }
    }

    #[test]
    fn single_faced_card_still_resolves_exactly() {
        assert!(resolves("Lightning Bolt", "Lightning Bolt"));
        assert!(!resolves("Lightning", "Lightning Bolt"));
    }

    #[test]
    fn back_face_alone_does_not_resolve() {
        // Decklists name double-faced cards by the front (or full name); the back
        // face on its own is intentionally not a match.
        assert!(!resolves("Boggart Bog", "Boggart Trawler // Boggart Bog"));
    }

    #[test]
    fn moxfield_plain_format() {
        let lines = parse_lines("4 Lightning Bolt\n1 Island\nSol Ring");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].quantity, 4);
        assert_eq!(lines[0].card_name, "Lightning Bolt");
        assert_eq!(lines[1].quantity, 1);
        assert_eq!(lines[1].card_name, "Island");
        assert_eq!(lines[2].quantity, 1);
        assert_eq!(lines[2].card_name, "Sol Ring");
    }

    #[test]
    fn archidekt_format_with_set_and_tags() {
        let lines =
            parse_lines("1x Aether Hub (drc) 145 [Land]\n1x Dr. Madison Li (pip) 531 *F* [Draw]");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].quantity, 1);
        assert_eq!(lines[0].card_name, "Aether Hub");
        assert_eq!(lines[1].quantity, 1);
        assert_eq!(lines[1].card_name, "Dr. Madison Li");
    }

    #[test]
    fn a_named_printing_keeps_its_set_and_number() {
        let lines = parse_lines(
            "1 Delver of Secrets (ISD) 51\n1x Aether Hub (drc) 145 [Land]\n1 Sol Ring (C21)\n1 Dr. Madison Li (pip) 531 *F* [Draw]\n1 Opt",
        );
        let printings: Vec<Option<(&str, Option<&str>)>> = lines
            .iter()
            .map(|line| {
                line.printing
                    .as_ref()
                    .map(|p| (p.set_code.as_str(), p.collector_number.as_deref()))
            })
            .collect();
        assert_eq!(
            printings,
            vec![
                Some(("isd", Some("51"))),
                Some(("drc", Some("145"))),
                Some(("c21", None)),
                Some(("pip", Some("531"))),
                None,
            ]
        );
        assert_eq!(lines[0].card_name, "Delver of Secrets");
    }

    #[test]
    fn a_name_keeps_its_own_parentheses_and_loses_the_metadata() {
        for name in [
            "B.F.M. (Big Furry Monster)",
            "Erase (Not the Urza's Legacy One)",
            "Hazmat Suit (Used)",
        ] {
            for (suffix, finish) in [
                (" (UST) 57", None),
                (" (ust) 57 [Land]", None),
                (" (ust) 57 [Ramp (Fast)]", None),
                (" (UST) 57 *F*", Some(CardFinish::Foil)),
                (" (ust) 57 *E* [Draw]", Some(CardFinish::Etched)),
            ] {
                let text = format!("2x {name}{suffix}");
                let lines = parse_lines(&text);
                assert_eq!(lines[0].card_name, name, "{text:?}");
                assert_eq!(lines[0].quantity, 2, "{text:?}");
                assert_eq!(lines[0].finish, finish, "{text:?}");
                assert_eq!(
                    lines[0].printing,
                    Some(NamedPrinting {
                        set_code: "ust".to_owned(),
                        collector_number: Some("57".to_owned()),
                    }),
                    "{text:?}"
                );
            }
        }
        for suffix in ["", " *F*", " [Land]", " *F* [Land]"] {
            let text = format!("Erase (Not the Urza's Legacy One){suffix}");
            let lines = parse_lines(&text);
            assert_eq!(
                lines[0].card_name, "Erase (Not the Urza's Legacy One)",
                "{text:?}"
            );
            assert_eq!(lines[0].printing, None, "{text:?}");
        }
        assert!(parse_lines("(a note, no card)").is_empty());
    }

    #[test]
    fn a_tag_or_a_foil_marker_is_not_a_printing() {
        assert_eq!(named_printing("Aether Hub [Land]"), None);
        assert_eq!(named_printing("Opt (not a set) 5"), None);
        assert_eq!(
            named_printing("Opt (XLN) *F*"),
            Some(NamedPrinting {
                set_code: "xln".to_owned(),
                collector_number: None,
            })
        );
    }

    #[test]
    fn skips_empty_and_whitespace_lines() {
        let lines = parse_lines("\n  \n4 Lightning Bolt\n\n");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].card_name, "Lightning Bolt");
    }

    #[test]
    fn quantity_over_the_cap_is_rejected_with_its_line_number() {
        let lines = parse_lines("10000 Island\n9999 Island\n4 Lightning Bolt");
        let kept: Vec<(i32, &str)> = lines
            .iter()
            .map(|l| (l.quantity, l.card_name.as_str()))
            .collect();
        assert_eq!(kept, vec![(9999, "Island"), (4, "Lightning Bolt")]);

        let rejected = ImportDeckCards::parse(
            Uuid::nil(),
            Uuid::nil(),
            "4 Lightning Bolt\n10000 Island",
            /* email_verified */ false,
            None,
            ImportMode::Add,
        )
        .unwrap()
        .rejected;
        assert_eq!(rejected.len(), 1);
        assert_eq!(rejected[0].name, "Island");
        assert_eq!(
            rejected[0].reason,
            "line 2: quantity is over the 9999 limit"
        );
    }

    #[test]
    fn skips_zero_quantity() {
        let lines = parse_lines("0 Lightning Bolt");
        assert_eq!(lines.len(), 0);
    }

    #[test]
    fn a_line_s_foil_or_etched_marker_is_its_finish() {
        assert_eq!(
            marked_finish("Dr. Madison Li (pip) 531 *F* [Draw]"),
            Some(CardFinish::Foil)
        );
        assert_eq!(
            marked_finish("Sol Ring (CMM) 400 *E*"),
            Some(CardFinish::Etched)
        );
        assert_eq!(marked_finish("Opt (XLN) 65"), None);
        assert_eq!(marked_finish("Opt"), None);
    }

    #[test]
    fn multiple_sections() {
        let text = "1 Sol Ring\n// Sideboard\n1 Rest in Peace\n// Maybeboard\n1 Mana Crypt";
        let lines = parse_lines(text);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].board, Board::Deck);
        assert_eq!(lines[1].board, Board::Sideboard);
        assert_eq!(lines[2].board, Board::Maybeboard);
    }

    #[test]
    fn board_override_forces_all_lines() {
        let text = "1 Sol Ring\n// Sideboard\n1 Rest in Peace\n// Deck\n1 Lightning Bolt";
        let lines = ImportDeckCards::parse(
            Uuid::nil(),
            Uuid::nil(),
            text,
            /* email_verified */ false,
            Some(Board::Maybeboard),
            ImportMode::Add,
        )
        .unwrap()
        .lines;
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|l| l.board == Board::Maybeboard));
    }

    #[test]
    fn quantity_prefixes() {
        let quantities_and_names = |text: &str| -> Vec<(i32, String)> {
            parse_lines(text)
                .into_iter()
                .map(|l| (l.quantity, l.card_name))
                .collect()
        };
        assert_eq!(
            quantities_and_names("2 Sol Ring"),
            [(2, "Sol Ring".to_string())]
        );
        assert_eq!(
            quantities_and_names("2x Sol Ring"),
            [(2, "Sol Ring".to_string())]
        );
        assert_eq!(
            quantities_and_names("Sol Ring"),
            [(1, "Sol Ring".to_string())]
        );
        assert_eq!(quantities_and_names("-1 Sol Ring"), Vec::new());
    }

    #[test]
    fn card_name_starting_with_a_plus_sign() {
        let lines = parse_lines("+2 Mace");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].quantity, 1);
        assert_eq!(lines[0].card_name, "+2 Mace");
    }

    #[test]
    fn mtga_sideboard_header_without_slashes() {
        let lines = parse_lines("4 Lightning Bolt\n\n  sideboard \n2 Rest in Peace");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].board, Board::Deck);
        assert_eq!(lines[1].board, Board::Sideboard);
        assert_eq!(lines[1].card_name, "Rest in Peace");
    }

    #[test]
    fn mtga_sideboard_header_skipped_under_board_override() {
        let lines = ImportDeckCards::parse(
            Uuid::nil(),
            Uuid::nil(),
            "1 Sol Ring\nSideboard\n1 Rest in Peace",
            /* email_verified */ false,
            Some(Board::Maybeboard),
            ImportMode::Add,
        )
        .unwrap()
        .lines;
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| l.board == Board::Maybeboard));
    }

    /// The name and board of each card line read from `text`.
    fn names_and_boards(text: &str, board_override: Option<Board>) -> Vec<(String, Board)> {
        ImportDeckCards::parse(
            Uuid::nil(),
            Uuid::nil(),
            text,
            /* email_verified */ false,
            board_override,
            ImportMode::Add,
        )
        .unwrap()
        .lines
        .into_iter()
        .map(|line| (line.card_name, line.board))
        .collect()
    }

    #[test]
    fn a_bare_heading_names_the_board_for_the_lines_under_it() {
        let headings = [
            ("Deck", Board::Deck),
            ("Mainboard", Board::Deck),
            ("Commander", Board::Deck),
            ("Companion", Board::Deck),
            ("Maybeboard", Board::Maybeboard),
            ("Sideboard", Board::Sideboard),
        ];
        for (heading, board) in headings {
            // Every heading has to move the board, so it starts on another one.
            let (first, start) = match board {
                Board::Sideboard => ("// Maybeboard", Board::Maybeboard),
                Board::Deck | Board::Maybeboard => ("// Sideboard", Board::Sideboard),
            };
            for typed in [
                heading.to_owned(),
                heading.to_lowercase(),
                heading.to_uppercase(),
                format!("{heading}:"),
                format!("  {heading} :  "),
            ] {
                assert_eq!(
                    names_and_boards(&format!("{first}\n1 Opt\n{typed}\n1 Shock"), None),
                    [("Opt".to_owned(), start), ("Shock".to_owned(), board)],
                    "{typed:?}"
                );
            }
        }
    }

    #[test]
    fn a_heading_word_with_a_number_or_more_words_is_a_card_line() {
        for (typed, name) in [
            ("1 Companion", "Companion"),
            ("4x Deck", "Deck"),
            ("1 About", "About"),
            ("Commander Greven il-Vec", "Commander Greven il-Vec"),
            ("Companion of the Trials", "Companion of the Trials"),
            ("About Face", "About Face"),
        ] {
            assert_eq!(
                names_and_boards(&format!("Sideboard\n{typed}"), None),
                [(name.to_owned(), Board::Sideboard)],
                "{typed:?}"
            );
        }
    }

    #[test]
    fn bare_headings_are_passed_over_under_board_override() {
        let text = "About\nName Counters\n\nCommander\n1 Opt\n\nDeck\n1 Shock\n\nMaybeboard:\n1 Duress\n\nCompanion\nMainboard\n1 Naturalize";
        assert_eq!(
            names_and_boards(text, Some(Board::Sideboard)),
            ["Opt", "Shock", "Duress", "Naturalize"]
                .map(|name| (name.to_owned(), Board::Sideboard))
        );
    }

    #[test]
    fn about_passes_over_only_the_name_line_right_after_it() {
        let read = |text: &str| -> Vec<String> {
            names_and_boards(text, None)
                .into_iter()
                .map(|(name, _)| name)
                .collect()
        };
        assert_eq!(read("About\nName Counters\n\nDeck\n1 Opt"), ["Opt"]);
        assert_eq!(read("\u{feff}ABOUT:\r\n name Counters \r\n1 Opt"), ["Opt"]);
        assert_eq!(read("About\nName\n1 Opt"), ["Opt"], "a deck with no name");
        assert_eq!(read("About\n1 Name Dropping"), ["Name Dropping"]);
        assert_eq!(read("About\nNameless Race"), ["Nameless Race"]);
        assert_eq!(
            read("Name Dropping\nAbout\n1 Opt\nName Dropping"),
            ["Name Dropping", "Opt", "Name Dropping"]
        );
        assert_eq!(
            read("About\nName Counters\nName Dropping"),
            ["Name Dropping"],
            "only one line is the deck's name"
        );
    }

    #[test]
    fn bare_headings_do_not_count_toward_the_limit() {
        let text = format!(
            "About\nName Islands\n\nCommander\nCompanion\nDeck\n{}Mainboard\nMaybeboard\n",
            "1 Island\n".repeat(MAX_IMPORT_LINES)
        );
        assert_eq!(parse_text(&text).unwrap().lines.len(), MAX_IMPORT_LINES);
    }
}
