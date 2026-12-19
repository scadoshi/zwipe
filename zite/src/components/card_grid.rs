//! A set's grid of cards the keyboard walks, as the web app's set page keys it.
//!
//! The deck page's cursor walks the grid as laid out ([`use_card_grid_cursor`]) and Enter opens
//! the cursor's card. The card keys act on the cursor's card, else the hovered one, else the one
//! whose details are open: `d` opens or closes its details in the deck page's Stacks drawer
//! ([`DeckStackDrawer`]), a side drawer with no scrim that the cursor keys pass through and that
//! swaps to each card the cursor lands on; `i` lifts its image, `p` opens its Printings and `v`
//! turns it. zwipe.net has no decks to send a card to, so there is no Send to.

use std::collections::HashMap;

use components::deck_cursor::{self, place_cursor, use_card_grid_cursor};
use components::keys::{
    STACK_DETAILS_CLASS, ShortcutsList, use_offer_shortcuts, use_page_keys_through,
};
use components::{
    DeckRowHost, DeckStackDrawer, MeldSource, MeldToggle, PrintingSheet, StackDetails,
    next_card_face, use_stack_details, use_stack_details_sync,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_ui::deck_cards::keys::{RowInfo, RowKind};
use zwipe_ui::deck_cards::spot::Spot;
use zwipe_ui::deck_cards::stacks::Reveal;
use zwipe_ui::shortcuts::{self, CardKey, SEND_TO_ROW, SheetGroup};

use crate::components::ImagePreview;
use crate::components::card_sources::use_printings_source;

/// The keys that still reach the grid while a card's details drawer is open.
const THROUGH_DRAWER_KEYS: [&str; 7] = ["p", "i", "I", "v", "V", "d", "D"];

/// What a card key does to the card the keys act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GridKey {
    /// `p`: the card's Printings.
    Printings,
    /// `d`: open or close its details.
    Details,
    /// `i`: lift its image.
    Image,
    /// `v`: its other face, or a meld half's Meld.
    Flip,
}

/// The grid key `key` (a `KeyboardEvent.key`) stands for; `d` and `v` as every screen reads them.
fn grid_key(key: &str) -> Option<GridKey> {
    match shortcuts::card_key(key) {
        Some(CardKey::Details) => return Some(GridKey::Details),
        Some(CardKey::Flip) => return Some(GridKey::Flip),
        Some(CardKey::Filter | CardKey::FilterByName) | None => {}
    }
    match key {
        shortcuts::PRINTINGS_KEY => Some(GridKey::Printings),
        "i" | "I" => Some(GridKey::Image),
        _ => None,
    }
}

/// Sends the keyboard cursor's card when a key moved last, else the card under the mouse, else the
/// stack card whose drawer is open, as its `data-row`, else an empty string.
const KEY_CARD_JS: &str = "const keyed = __KEYED__; const under = document.querySelectorAll('[data-row]:hover'); const open = document.querySelector('.bottom-sheet.show.__DRAWER__') && document.querySelector('.card-stack-slot.open[data-row]'); const card = keyed || (under.length ? under[under.length - 1] : open); dioxus.send(card ? card.getAttribute('data-row') + (card.hasAttribute('data-group') ? '@' + card.getAttribute('data-group') : '') : '');";

/// The card the keys act on in `cards`: the cursor's after a key, else the hovered one.
async fn keyed_card(cards: &[Card]) -> Option<Card> {
    let js = KEY_CARD_JS
        .replace("__DRAWER__", STACK_DETAILS_CLASS)
        .replace("__KEYED__", &deck_cursor::keyed_js());
    let found = document::eval(&js).recv::<String>().await.ok()?;
    let (id, _) = deck_cursor::card_and_spot(&found)?;
    cards.iter().find(|c| c.scryfall_data.id == id).cloned()
}

/// A page's card grid: its cards, the face each shows, the open card's details, the lifted image
/// and the Printings sheet's card. Copy; made by [`use_card_grid`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CardGrid {
    /// The cards the grid shows, in order.
    cards: Memo<Vec<Card>>,
    /// The face each card shows, which `v` and the details drawer's Flip turn.
    faces: Signal<HashMap<Uuid, usize>>,
    /// The open card's details, in the deck page's Stacks drawer.
    details: StackDetails,
    /// The card lifted up close, and the face it opens on.
    preview: Signal<Option<(ScryfallData, usize)>>,
    /// The card whose Printings sheet is open.
    printing: Signal<Option<Card>>,
}

impl CardGrid {
    /// The face each card shows, for the grid to draw.
    pub(crate) fn faces(self) -> HashMap<Uuid, usize> {
        self.faces.read().clone()
    }
}

/// The [`CardGrid`] over `cards`. Mount [`CardGridKeys`] while the grid shows and
/// [`CardGridHost`] beside it.
pub(crate) fn use_card_grid(cards: Memo<Vec<Card>>) -> CardGrid {
    let reveal = use_signal(Reveal::default);
    let details_open = use_signal(|| false);
    let details = use_stack_details(reveal, details_open);
    let listed = use_memo(move || Some(cards.read().iter().map(|c| c.scryfall_data.id).collect()));
    use_stack_details_sync(reveal, details_open, listed);
    CardGrid {
        cards,
        faces: use_signal(HashMap::new),
        details,
        preview: use_signal(|| None),
        printing: use_signal(|| None),
    }
}

/// `groups` without Send to's row, which zwipe.net has no decks for.
pub(crate) fn without_send_to(mut groups: Vec<SheetGroup>) -> Vec<SheetGroup> {
    for group in &mut groups {
        group.rows.retain(|row| *row != SEND_TO_ROW);
    }
    groups.retain(|group| !group.rows.is_empty());
    groups
}

/// The groups the shortcuts sheet lists on a set's grid: the web set page's, less Send to.
pub(crate) fn set_cards_shortcuts() -> ShortcutsList {
    ShortcutsList {
        groups: without_send_to(shortcuts::set_cards_groups()),
        note: None,
        claims_steps: true,
    }
}

/// The grid's keys while it shows: the cursor over it, which the details drawer follows, and the
/// card keys, offered on Shift+H as [`set_cards_shortcuts`] lists them. The card keys reach the
/// page through the drawer; every other key goes to `on_page_key`. With `cursor_at` the cursor
/// starts on that card, as Back to the grid finds the card last seen.
#[component]
pub(crate) fn CardGridKeys(
    grid: CardGrid,
    on_page_key: Callback<String>,
    #[props(default)] cursor_at: Option<Uuid>,
) -> Element {
    let CardGrid {
        cards,
        mut faces,
        details,
        mut preview,
        mut printing,
    } = grid;
    use_card_grid_cursor(Some(details));
    use_hook(move || {
        if let Some(id) = cursor_at {
            place_cursor(id);
        }
    });
    use_offer_shortcuts(set_cards_shortcuts());
    let melds = try_use_context::<MeldSource>();
    use_page_keys_through(
        STACK_DETAILS_CLASS,
        &THROUGH_DRAWER_KEYS,
        Callback::new(move |key: String| {
            let Some(pressed) = grid_key(&key) else {
                on_page_key.call(key);
                return;
            };
            spawn(async move {
                let cards = cards.peek().clone();
                let open = details
                    .reveal
                    .peek()
                    .open()
                    .filter(|_| *details.details_open.peek())
                    .and_then(|id| cards.iter().find(|c| c.scryfall_data.id == id).cloned());
                let Some(card) = keyed_card(&cards).await.or(open) else {
                    return;
                };
                let id = card.scryfall_data.id;
                let face = faces.peek().get(&id).copied().unwrap_or(0);
                match pressed {
                    GridKey::Details => details.click(Spot::new("", id)),
                    GridKey::Printings => printing.set(Some(card)),
                    GridKey::Image => preview.set(Some((card.scryfall_data, face))),
                    GridKey::Flip => {
                        if let Some(next) = next_card_face(&card, face) {
                            faces.write().insert(id, next);
                        } else if card.scryfall_data.meld().is_some() {
                            MeldToggle::of(&card.scryfall_data, melds).toggle();
                        }
                    }
                }
            });
        }),
    );
    rsx! {}
}

/// The grid's open card's details in the deck page's Stacks drawer (no scrim, and the cursor keys
/// pass through it), its lifted image and its Printings, to look at only.
#[component]
pub(crate) fn CardGridHost(grid: CardGrid) -> Element {
    use_printings_source();
    let CardGrid {
        cards,
        faces,
        details,
        mut preview,
        mut printing,
    } = grid;
    let mut printing_open = use_signal(|| false);
    use_effect(move || printing_open.set(printing().is_some()));
    use_effect(move || {
        if !printing_open() && printing.peek().is_some() {
            printing.set(None);
        }
    });
    let rows: Vec<RowInfo> = cards
        .read()
        .iter()
        .map(|card| RowInfo {
            card: card.clone(),
            qty: 1,
            kind: RowKind::Main { mvp: false },
        })
        .collect();
    let host = DeckRowHost {
        on_image: Some(Callback::new(move |shown: (ScryfallData, usize)| {
            preview.set(Some(shown));
        })),
        on_printing: None,
        on_view_printing: Some(Callback::new(move |card: Card| printing.set(Some(card)))),
        describe_tag: None,
        on_examples: None,
    };
    rsx! {
        DeckStackDrawer {
            rows,
            boards: HashMap::new(),
            details,
            faces,
            actions: None,
            host,
        }
        ImagePreview { card: preview }
        if let Some(card) = printing() {
            PrintingSheet {
                key: "{card.scryfall_data.id}",
                face: Some(faces.peek().get(&card.scryfall_data.id).copied().unwrap_or(0)),
                card,
                open: printing_open,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_keys_are_the_web_s_less_send_to() {
        assert_eq!(grid_key("p"), Some(GridKey::Printings));
        assert_eq!(grid_key("i"), Some(GridKey::Image));
        assert_eq!(grid_key("d"), Some(GridKey::Details));
        assert_eq!(grid_key("v"), Some(GridKey::Flip));
        assert_eq!(grid_key("P"), None, "no Send to on zwipe.net");
        assert_eq!(grid_key("f"), None, "the page's own");
    }

    #[test]
    fn the_sheet_lists_no_send_to() {
        let list = set_cards_shortcuts();
        let rows = shortcuts::rows_of(&list.groups);
        assert!(!rows.contains(&SEND_TO_ROW), "{rows:?}");
        assert!(
            rows.iter().any(|row| row.0 == [shortcuts::PRINTINGS_KEY]),
            "{rows:?}"
        );
    }
}
