//! The card keys of a screen of card rows with no editing (Playstyle's
//! Staples, Activity's Most skipped, the Commander maybeboard): `p` opens the card's Printings, `i` its
//! image, `v` flips it (or toggles a meld half's Meld) and `d` opens or
//! closes its details, each as its own button or a click on it does. The
//! card is the one under the cursor, else the one whose details are open.
//! Shift+H lists them ([`ShortcutsScreen::CardRows`]), with the cursor's keys for the screen's
//! [`ListLayout`], or a screen's own sheet where it has keys of its own (the Commander
//! maybeboard's [`ShortcutsScreen::Commanders`]).

use components::MeldSource;
use components::keys::use_page_keys_through;
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::deck_cards::spot::Spot;
use zwipe_ui::shortcuts::{
    CARD_READ_KEYS, CARD_SEARCH_KEY, CardReadKey, ListLayout, card_read_key,
};

use crate::inbound::cards::card_keys::CardKeys;
use crate::inbound::cards::card_row::CardOverlays;
use crate::inbound::cards::stack_view::{RowFaces, StackDetails};
use crate::inbound::chrome::shortcuts::{STACK_DETAILS_CLASS, ShortcutsScreen};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;

/// Sends the keyboard cursor's card when a key moved last ([`components::deck_cursor`]), else the
/// card under the mouse, else the stack card whose drawer is open, as `stack:<id>` or
/// `row:<id>`, else an empty string.
const KEY_CARD_JS: &str = "const keyed = __KEYED__; const under = document.querySelectorAll('[data-row]:hover'); const open = document.querySelector('.bottom-sheet.show.__DRAWER__') && document.querySelector('.card-stack-slot.open[data-row]'); const card = keyed || (under.length ? under[under.length - 1] : open); dioxus.send(card ? (card.classList.contains('card-stack-slot') ? 'stack:' : 'row:') + card.getAttribute('data-row') + (card.hasAttribute('data-group') ? '@' + card.getAttribute('data-group') : '') : '');";

/// [`KEY_CARD_JS`] with the drawer's class and the cursor's card filled in.
pub(crate) fn key_card_js() -> String {
    KEY_CARD_JS
        .replace("__DRAWER__", STACK_DETAILS_CLASS)
        .replace("__KEYED__", &components::deck_cursor::keyed_js())
}

/// The card the keys act on in a grid of `cards`: the cursor's after a key, else the hovered one.
pub(crate) async fn keyed_card(cards: &[Card]) -> Option<Card> {
    let found = document::eval(&key_card_js()).recv::<String>().await.ok()?;
    let (_, name) = found.split_once(':')?;
    let (id, _) = components::deck_cursor::card_and_spot(name)?;
    cards.iter().find(|c| c.scryfall_data.id == id).cloned()
}

/// Answers [`CARD_READ_KEYS`] on a screen listing `cards` as rows (expanding `expanded_card`), as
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
    let overlays = try_use_context::<CardOverlays>();
    let details = try_use_context::<StackDetails>();
    let faces = try_use_context::<RowFaces>();
    let keys = CardKeys {
        printings: Callback::new(move |card: Card| {
            if let Some(CardOverlays { mut printing, .. }) = overlays {
                printing.set(Some(card));
            }
        }),
        image: Callback::new(move |shown| {
            if let Some(CardOverlays { mut preview, .. }) = overlays {
                preview.set(Some(shown));
            }
        }),
        turn: Callback::new(move |(id, face)| {
            if let Some(faces) = faces {
                faces.set(id, face);
            }
        }),
        // Details depend on where the card was found, so the key handler answers `d` itself.
        details: Callback::new(|_| {}),
        send_to: try_use_context::<components::SendTo>(),
        melds: try_use_context::<MeldSource>(),
        navigator: use_navigator(),
    };
    use_offer_shortcuts(sheet);
    use_page_keys_through(
        STACK_DETAILS_CLASS,
        &CARD_READ_KEYS,
        Callback::new(move |key: String| {
            let Some(pressed) = card_read_key(&key) else {
                match screen_keys {
                    Some(screen_keys) => screen_keys.call(key),
                    // This registration takes the keys from the bar's own `/` under it.
                    None if key == CARD_SEARCH_KEY => components::focus_card_search(),
                    None => {}
                }
                return;
            };
            spawn(async move {
                let mut found = document::eval(&key_card_js());
                let hovered = found.recv::<String>().await.ok().and_then(|found| {
                    let (kind, name) = found.split_once(':')?;
                    let (id, spot) = components::deck_cursor::card_and_spot(name)?;
                    Some((kind == "stack", id, spot))
                });
                let open_stack = details.and_then(|d| {
                    let reveal = *d.reveal.peek();
                    reveal.open().map(|id| (true, id, reveal.pinned()))
                });
                let open_row = (*expanded_card.peek()).map(|id| (false, id, None));
                let Some((stacks, id, spot)) = hovered.or(open_stack).or(open_row) else {
                    return;
                };
                let Some(card) = cards
                    .peek()
                    .iter()
                    .find(|c| c.scryfall_data.id == id)
                    .cloned()
                else {
                    return;
                };
                match (pressed, details) {
                    (CardReadKey::Details, Some(details)) if stacks => {
                        details.click(spot.unwrap_or_else(|| Spot::new("", id)));
                    }
                    (CardReadKey::Details, _) => {
                        let mut expanded = expanded_card;
                        let next = (*expanded.peek() != Some(id)).then_some(id);
                        expanded.set(next);
                    }
                    _ => keys.press(pressed, card, faces.map_or(0, |f| f.of(id))),
                }
            });
        }),
    );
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
    use crate::inbound::chrome::shortcuts;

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
}
