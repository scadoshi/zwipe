//! Reading a pasted card list into the rows an export would give: one `[qty] [card name]` per line,
//! read by the parser deck import uses, each line an [`ExportRow`] with no condition, language,
//! tags or price, nonfoil unless a `*F*` (foil) or `*E*` (etched) marker says otherwise. A `(SET) number` after the name names the printing. Names lose their
//! control characters and bidi or zero-width marks, as an export's cells do, and a name past the
//! cell cap or a list past the row cap turns the whole list down.

use zwipe_core::domain::collection::limits::{MAX_CELL_CHARS, MAX_ROWS};
use zwipe_core::domain::collection::{
    CollectionQuantity, CollectionSource, CollectionTags, Finish, ImportCollectionError,
    strip_unseen,
};
use zwipe_core::domain::deck::Board;
use zwipe_core::domain::deck::requests::import_deck_cards::{LineFinish, parse_import_lines};

use crate::domain::collection::models::export::{Export, ExportRow};

/// Reads `text`, a pasted list.
///
/// # Errors
///
/// Returns [`ImportCollectionError::ListEmpty`] for text with nothing on it,
/// [`ImportCollectionError::ListNoCards`] when no line names a card,
/// [`ImportCollectionError::ListTooLong`] past [`MAX_ROWS`] card lines, and
/// [`ImportCollectionError::ListNameTooLong`] for a line whose name passes [`MAX_CELL_CHARS`].
pub fn read(text: &str) -> Result<Export, ImportCollectionError> {
    if text.trim().is_empty() {
        return Err(ImportCollectionError::ListEmpty);
    }
    let lines = parse_import_lines(text, Some(Board::Deck), MAX_ROWS)
        .map_err(|_| ImportCollectionError::ListTooLong)?;
    let mut rows = Vec::with_capacity(lines.len());
    for line in lines {
        let number = u64::try_from(line.line).unwrap_or(u64::MAX);
        if line.card_name.chars().count() > MAX_CELL_CHARS {
            return Err(ImportCollectionError::ListNameTooLong { line: number });
        }
        let name = strip_unseen(&line.card_name);
        if name.trim().is_empty() {
            continue;
        }
        let (set_code, collector_number) = line
            .printing
            .map_or((None, None), |p| (Some(p.set_code), p.collector_number));
        rows.push(ExportRow {
            line: number,
            name: Some(name),
            scryfall_id: None,
            set_code,
            collector_number,
            quantity: CollectionQuantity::try_from(line.quantity).ok(),
            finish: match line.finish {
                LineFinish::Plain => Finish::Nonfoil,
                LineFinish::Foil => Finish::Foil,
                LineFinish::Etched => Finish::Etched,
            },
            condition: None,
            language: None,
            tags: CollectionTags::default(),
            purchase_price: None,
            purchase_currency: None,
            added_at: None,
        });
    }
    if rows.is_empty() {
        return Err(ImportCollectionError::ListNoCards);
    }
    Ok(Export {
        source: CollectionSource::List,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row as `(line, name, copies, set, number)`.
    type Read<'r> = (
        u64,
        Option<&'r str>,
        Option<i32>,
        Option<&'r str>,
        Option<&'r str>,
    );

    #[test]
    fn each_line_is_a_nonfoil_row_with_its_copies_and_line() {
        let read = read("4 Lightning Bolt\n\nSol Ring\n2x Llanowar Elves (M19) 314\n").unwrap();
        assert_eq!(read.source, CollectionSource::List);
        let got: Vec<Read<'_>> = read
            .rows
            .iter()
            .map(|r| {
                (
                    r.line,
                    r.name.as_deref(),
                    r.quantity.map(i32::from),
                    r.set_code.as_deref(),
                    r.collector_number.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (1, Some("Lightning Bolt"), Some(4), None, None),
                (3, Some("Sol Ring"), Some(1), None, None),
                (4, Some("Llanowar Elves"), Some(2), Some("m19"), Some("314")),
            ]
        );
        assert!(read.rows.iter().all(|r| r.finish == Finish::Nonfoil));
    }

    #[test]
    fn comments_and_section_headers_are_skipped_and_every_line_counts_alike() {
        let read =
            read("// Commander\n1 Atraxa, Praetors' Voice\nSideboard\n// Sideboard\n3 Island")
                .unwrap();
        let names: Vec<&str> = read.rows.iter().filter_map(|r| r.name.as_deref()).collect();
        assert_eq!(names, ["Atraxa, Praetors' Voice", "Island"]);
    }

    #[test]
    fn a_quantity_past_the_collection_s_cap_reads_as_out_of_range() {
        let read = read("10000 Island\n9999 Swamp").unwrap();
        let quantities: Vec<Option<i32>> = read
            .rows
            .iter()
            .map(|r| r.quantity.map(i32::from))
            .collect();
        assert_eq!(quantities, [None, Some(9_999)]);
    }

    #[test]
    fn a_foil_or_etched_marker_sets_the_finish() {
        let read = read("1 Sol Ring *F*\n1 Arcane Signet (CMM) 464 *E*\n1 Island").unwrap();
        let got: Vec<(Option<&str>, Finish)> = read
            .rows
            .iter()
            .map(|r| (r.name.as_deref(), r.finish))
            .collect();
        assert_eq!(
            got,
            [
                (Some("Sol Ring"), Finish::Foil),
                (Some("Arcane Signet"), Finish::Etched),
                (Some("Island"), Finish::Nonfoil),
            ]
        );
    }

    #[test]
    fn hidden_characters_come_off_a_name() {
        let read = read("1 Sol\u{200b} Ring\u{202e}").unwrap();
        assert_eq!(
            read.rows.first().and_then(|r| r.name.as_deref()),
            Some("Sol Ring")
        );
    }

    #[test]
    fn empty_text_and_text_with_no_card_are_turned_down() {
        assert_eq!(read("  \n\t\n"), Err(ImportCollectionError::ListEmpty));
        assert_eq!(
            read("// just a note\n"),
            Err(ImportCollectionError::ListNoCards)
        );
    }

    #[test]
    fn a_name_past_the_cell_cap_turns_the_list_down() {
        let long = format!("1 Sol Ring\n2 {}", "a".repeat(MAX_CELL_CHARS + 1));
        assert_eq!(
            read(&long),
            Err(ImportCollectionError::ListNameTooLong { line: 2 })
        );
    }

    #[test]
    fn more_lines_than_the_row_cap_turn_the_list_down() {
        let text = "1 Island\n".repeat(MAX_ROWS + 1);
        assert_eq!(read(&text), Err(ImportCollectionError::ListTooLong));
    }
}
