//! The card keys of a screen of card rows with no editing (Playstyle's
//! lists, Activity's Most skipped, the Commander maybeboard): `p` opens the card's Printings, `i` its
//! image, `v` flips it (or toggles a meld half's Meld) and `d` opens or
//! closes its details, each as its own button or a click on it does. The
//! card is the one under the cursor, else the one whose details are open.
//! Shift+H lists them ([`ShortcutsScreen::CardRows`]), with the cursor's keys for the screen's
//! [`ListLayout`], or a screen's own sheet where it has keys of its own (the Commander
//! maybeboard's [`ShortcutsScreen::CommanderMaybeboard`]).

use components::keys::use_page_keys_through;
use components::{MeldSource, MeldToggle};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::shortcuts::ListLayout;

use crate::inbound::cards::card_row::CardOverlays;
use crate::inbound::cards::stack_view::{RowFaces, StackDetails};
use crate::inbound::chrome::shortcuts::{self, CardKey, STACK_DETAILS_CLASS, ShortcutsScreen};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;

/// Every key [`row_key`] answers, as `KeyboardEvent.key`: the keys that still reach the screen
/// while a stack card's details drawer is open.
pub(crate) const ROW_KEYS: [&str; 8] = ["p", "P", "i", "I", "v", "V", "d", "D"];

/// A key a card row screen answers for the card under the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowKey {
    /// `p`: the card's Printings.
    Printings,
    /// Shift+P: Send to, for the card.
    SendTo,
    /// `i`: the card's image.
    Image,
    /// `v`: the card's other face, or a meld half's Meld.
    Flip,
    /// `d`: open or close its details.
    Details,
}

/// The row key `key` (a `KeyboardEvent.key`) stands for; `v` and `d` as every screen reads them
/// ([`shortcuts::card_key`]).
#[must_use]
pub(crate) fn row_key(key: &str) -> Option<RowKey> {
    match shortcuts::card_key(key) {
        Some(CardKey::Flip) => return Some(RowKey::Flip),
        Some(CardKey::Details) => return Some(RowKey::Details),
        Some(CardKey::Filter | CardKey::FilterByName) | None => {}
    }
    match key {
        "p" => Some(RowKey::Printings),
        shortcuts::SEND_TO_KEY => Some(RowKey::SendTo),
        "i" | "I" => Some(RowKey::Image),
        _ => None,
    }
}

/// Sends the keyboard cursor's card when a key moved last ([`components::deck_cursor`]), else the
/// card under the mouse, else the stack card whose drawer is open, as `stack:<id>` or
/// `row:<id>`, else an empty string.
const KEY_CARD_JS: &str = "const keyed = __KEYED__; const under = document.querySelectorAll('[data-row]:hover'); const open = document.querySelector('.bottom-sheet.show.__DRAWER__') && document.querySelector('.card-stack-slot.open[data-row]'); const card = keyed || (under.length ? under[under.length - 1] : open); dioxus.send(card ? (card.classList.contains('card-stack-slot') ? 'stack:' : 'row:') + card.getAttribute('data-row') : '');";

/// [`KEY_CARD_JS`] with the drawer's class and the cursor's card filled in.
pub(crate) fn key_card_js() -> String {
    KEY_CARD_JS
        .replace("__DRAWER__", STACK_DETAILS_CLASS)
        .replace("__KEYED__", &components::deck_cursor::keyed_js())
}

/// Answers [`ROW_KEYS`] on a screen listing `cards` as rows (expanding `expanded_card`), as
/// stacks, or both in different sections, and offers the screen's shortcuts on Shift+H. A key
/// acts on the card under the cursor, a stack card or a row, else on the open stack card, else
/// on the expanded row; after a key, the keyboard cursor's card comes first. The image and
/// Printings open in the screen's [`CardOverlays`], faces turn in its [`RowFaces`] and the
/// stacks' details move in its [`StackDetails`], each where the screen provides it. The sheet
/// lists the cursor's keys for lists laid out as `layout`.
pub(crate) fn use_card_row_keys(
    cards: Memo<Vec<Card>>,
    expanded_card: Signal<Option<Uuid>>,
    layout: ListLayout,
) {
    use_card_row_keys_and(
        cards,
        expanded_card,
        ShortcutsScreen::CardRows(layout),
        None,
    );
}

/// [`use_card_row_keys`] on a screen with keys of its own, which Shift+H lists as `sheet`: a key
/// that is not a card key goes to `screen_keys`, since only the newest page key listener hears
/// the keys.
pub(crate) fn use_card_row_keys_and(
    cards: Memo<Vec<Card>>,
    expanded_card: Signal<Option<Uuid>>,
    sheet: ShortcutsScreen,
    screen_keys: Option<Callback<String>>,
) {
    let rows = use_memo(move || {
        cards()
            .into_iter()
            .map(|card| (card.scryfall_data.id, card))
            .collect::<Vec<_>>()
    });
    use_keyed_row_keys(rows, expanded_card, sheet, screen_keys);
}

/// [`use_card_row_keys_and`] on a screen whose rows are keyed apart from their cards (one
/// printing in several rows): `rows` holds each row's key and its card, `expanded_card` holds a
/// row key, and each row's `data-row` is its key.
pub(crate) fn use_keyed_row_keys(
    rows: Memo<Vec<(Uuid, Card)>>,
    expanded_card: Signal<Option<Uuid>>,
    sheet: ShortcutsScreen,
    screen_keys: Option<Callback<String>>,
) {
    let overlays = try_use_context::<CardOverlays>();
    let details = try_use_context::<StackDetails>();
    let faces = try_use_context::<RowFaces>();
    let melds = try_use_context::<MeldSource>();
    let send_to = try_use_context::<components::SendTo>();
    use_offer_shortcuts(sheet);
    use_page_keys_through(
        STACK_DETAILS_CLASS,
        &ROW_KEYS,
        Callback::new(move |key: String| {
            let Some(pressed) = row_key(&key) else {
                if let Some(screen_keys) = screen_keys {
                    screen_keys.call(key);
                }
                return;
            };
            spawn(async move {
                let mut found = document::eval(&key_card_js());
                let hovered = found.recv::<String>().await.ok().and_then(|found| {
                    let (kind, id) = found.split_once(':')?;
                    Some((kind == "stack", Uuid::try_parse(id).ok()?))
                });
                let open_stack = details
                    .and_then(|d| d.reveal.peek().open())
                    .map(|id| (true, id));
                let open_row = (*expanded_card.peek()).map(|id| (false, id));
                let Some((stacks, id)) = hovered.or(open_stack).or(open_row) else {
                    return;
                };
                let Some(card) = card_for(&rows.peek(), id) else {
                    return;
                };
                let face = faces.map_or(0, |f| f.of(id));
                match pressed {
                    RowKey::Printings => {
                        if let Some(CardOverlays { mut printing, .. }) = overlays {
                            printing.set(Some(card));
                        }
                    }
                    RowKey::SendTo => {
                        if let Some(send_to) = send_to {
                            send_to.open_for(card);
                        }
                    }
                    RowKey::Image => {
                        if let Some(CardOverlays { mut preview, .. }) = overlays {
                            preview.set(Some((card.scryfall_data, face)));
                        }
                    }
                    RowKey::Flip => {
                        if let Some(next) = components::next_card_face(&card, face) {
                            if let Some(faces) = faces {
                                faces.set(id, next);
                            }
                        } else if card.scryfall_data.meld().is_some() {
                            MeldToggle::of(&card.scryfall_data, melds).toggle();
                        }
                    }
                    RowKey::Details => match details {
                        Some(details) if stacks => details.click(id),
                        _ => {
                            let mut expanded = expanded_card;
                            let next = (*expanded.peek() != Some(id)).then_some(id);
                            expanded.set(next);
                        }
                    },
                }
            });
        }),
    );
}

/// The card of the row keyed `id` in `rows`, each a row's key and its card.
fn card_for(rows: &[(Uuid, Card)], id: Uuid) -> Option<Card> {
    rows.iter()
        .find(|(key, _)| *key == id)
        .map(|(_, c)| c.clone())
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_card_key_acts_on_the_cursor_card_after_a_key() {
        let js = key_card_js();
        assert!(
            js.contains("const card = keyed || (under.length ? under[under.length - 1] : open);"),
            "the cursor's card first, then the hovered one, then the open stack: {js}"
        );
        assert!(js.contains("window.__zwipeDeckInput === 'key'"), "{js}");
    }

    use super::*;

    #[test]
    fn every_row_key_is_listed_for_the_drawer() {
        for byte in b' '..=b'~' {
            let key = char::from(byte).to_string();
            assert_eq!(
                row_key(&key).is_some(),
                ROW_KEYS.contains(&key.as_str()),
                "{key}"
            );
        }
    }

    #[test]
    fn v_and_d_read_as_on_every_screen() {
        for byte in b' '..=b'~' {
            let key = char::from(byte).to_string();
            assert_eq!(
                row_key(&key) == Some(RowKey::Flip),
                shortcuts::card_key(&key) == Some(CardKey::Flip),
                "{key}"
            );
            assert_eq!(
                row_key(&key) == Some(RowKey::Details),
                shortcuts::card_key(&key) == Some(CardKey::Details),
                "{key}"
            );
        }
    }

    #[test]
    fn the_keys_are_p_i_v_and_d_and_nothing_that_edits() {
        assert_eq!(row_key("p"), Some(RowKey::Printings));
        assert_eq!(row_key("P"), Some(RowKey::SendTo));
        assert_eq!(row_key("I"), Some(RowKey::Image));
        for key in ["f", "m", "s", "S", "-", "+", "u", "/", "Enter"] {
            assert_eq!(row_key(key), None, "{key}");
        }
    }

    #[test]
    fn the_shortcuts_sheet_lists_the_row_keys() {
        for layout in [ListLayout::One, ListLayout::SideBySide] {
            let listed: Vec<&str> = shortcuts::sheet_rows(&ShortcutsScreen::CardRows(layout))
                .into_iter()
                .flat_map(|(keys, _)| keys.iter().copied())
                .collect();
            for key in ["p", "i", "v", "d", "Shift+H"] {
                assert!(listed.contains(&key), "{layout:?} {key}");
            }
            assert!(!listed.contains(&"f"), "these screens have no filter");
        }
    }

    /// A list holding one printing in two rows (a collection's foil and nonfoil) keys them
    /// apart; a key acts on the row its key names, not on the first row of that printing.
    #[test]
    fn a_key_finds_the_row_its_key_names() {
        let card: Card = serde_json::from_str(include_str!(
            "../../../../../zwipe-ui/src/test_support/card.json"
        ))
        .unwrap();
        let mut foil = card.clone();
        foil.scryfall_data.name = "the foil row".to_owned();
        let (plain_key, foil_key) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let rows = vec![(plain_key, card.clone()), (foil_key, foil)];
        assert_eq!(
            card_for(&rows, foil_key).map(|c| c.scryfall_data.name),
            Some("the foil row".to_owned())
        );
        assert_eq!(
            card_for(&rows, card.scryfall_data.id),
            None,
            "a keyed row isn't found by its printing"
        );
    }
}
