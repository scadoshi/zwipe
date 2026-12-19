//! A grid of cards the keyboard walks, as the card search's results and a set's cards show it.
//!
//! The deck page's cursor walks the grid as laid out ([`use_card_grid_cursor`]), Enter opens the
//! cursor's card, and the card keys act on it, else on the hovered card, else on the card whose
//! details are open: `d` opens or closes its details in the deck page's Stacks drawer
//! ([`DeckStackDrawer`]), a side drawer with no scrim that the cursor keys pass through and that
//! swaps to each card the cursor lands on; `i` lifts its image, `p` opens its Printings, Shift+P
//! its Send to and `v` turns it. Shift+H lists them with the page's own keys.

use std::collections::HashMap;

use components::deck_cursor::{place_cursor, use_card_grid_cursor};
use components::keys::use_page_keys_through;
use components::{
    DeckRowHost, DeckStackDrawer, MeldSource, SendTo, StackDetails, use_stack_details,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_ui::deck_cards::keys::{RowInfo, RowKind};
use zwipe_ui::deck_cards::spot::Spot;
use zwipe_ui::deck_cards::stacks::Reveal;
use zwipe_ui::shortcuts::{CARD_READ_KEYS, card_read_key};

use crate::inbound::cards::card_keys::CardKeys;
use crate::inbound::cards::card_row::{CardOverlays, CardOverlaysHost, use_card_overlays};
use crate::inbound::cards::row_keys::keyed_card;
use crate::inbound::cards::stack_view::use_stack_details_sync;
use crate::inbound::chrome::shortcuts::{STACK_DETAILS_CLASS, ShortcutsScreen};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;

/// A page's card grid: its cards, the face each shows, the open card's details, the lifted image
/// and Printings, and the Send to its Shift+P opens. Copy; made by [`use_card_grid`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardGrid {
    /// The cards the grid shows, in order.
    cards: Memo<Vec<Card>>,
    /// The face each card shows, which `v` and the details drawer's Flip turn.
    faces: Signal<HashMap<Uuid, usize>>,
    /// The open card's details, in the deck page's Stacks drawer.
    details: StackDetails,
    /// The lifted image and the Printings, to look at only.
    overlays: CardOverlays,
    /// The page's Send to.
    send_to: SendTo,
}

impl CardGrid {
    /// The face each card shows, for the grid to draw.
    pub fn faces(self) -> HashMap<Uuid, usize> {
        self.faces.read().clone()
    }

    /// The face each card shows, held, for a surface that turns its cards in place and writes
    /// its flips back.
    pub fn shared_faces(self) -> Signal<HashMap<Uuid, usize>> {
        self.faces
    }

    /// The face the card with Scryfall id `id` shows, without subscribing.
    pub(crate) fn face_of(self, id: Uuid) -> usize {
        self.faces.peek().get(&id).copied().unwrap_or(0)
    }

    /// While a card's details are open, swaps them to card `id`, as the details follow a cursor
    /// that moved to it. Closed details stay closed.
    pub(crate) fn follow(self, id: Uuid) {
        let StackDetails {
            reveal,
            details_open,
            ..
        } = self.details;
        let open = reveal.peek().open().filter(|_| *details_open.peek());
        if open.is_some_and(|open| open != id) {
            self.details.click(Spot::new("", id));
        }
    }

    /// Opens card `id`'s details, or leaves them be where they already show it, as a button
    /// that names the details opens them and never closes them.
    pub(crate) fn open_details(self, id: Uuid) {
        let StackDetails {
            reveal,
            details_open,
            ..
        } = self.details;
        let showing = reveal.peek().open().filter(|_| *details_open.peek());
        if showing != Some(id) {
            self.details.click(Spot::new("", id));
        }
    }
}

/// The [`CardGrid`] over `cards`, sending through `send_to`. Mount [`CardGridKeys`] while the
/// grid shows and [`CardGridHost`] beside the screen frame.
pub fn use_card_grid(cards: Memo<Vec<Card>>, send_to: SendTo) -> CardGrid {
    let reveal = use_signal(Reveal::default);
    let details_open = use_signal(|| false);
    let details = use_stack_details(reveal, details_open);
    let listed = use_memo(move || Some(cards.read().iter().map(|c| c.scryfall_data.id).collect()));
    use_stack_details_sync(reveal, details_open, listed);
    CardGrid {
        cards,
        faces: use_signal(HashMap::new),
        details,
        overlays: use_card_overlays(),
        send_to,
    }
}

/// Where the card keys land on `grid`: its Printings and lifted image, its faces, its details
/// drawer and its Send to, for [`CardGridKeys`] and for a screen whose own cursor walks the cards.
pub(crate) fn use_card_keys(grid: &CardGrid) -> CardKeys {
    let CardGrid {
        mut faces,
        details,
        overlays: CardOverlays {
            mut preview,
            mut printing,
        },
        send_to,
        ..
    } = *grid;
    CardKeys {
        printings: Callback::new(move |card| printing.set(Some(card))),
        image: Callback::new(move |shown| preview.set(Some(shown))),
        turn: Callback::new(move |(id, face)| {
            faces.write().insert(id, face);
        }),
        details: Callback::new(move |id| details.click(Spot::new("", id))),
        send_to: Some(send_to),
        melds: try_use_context::<MeldSource>(),
        navigator: use_navigator(),
    }
}

/// The grid's keys while it shows: the cursor over it, which the details drawer follows, and the
/// card keys, offered on Shift+H as `screen` lists them. The card keys reach the page through the
/// drawer, as on the deck page; every other key goes to `on_page_key`. With `cursor_at` the cursor
/// starts on that card, as Back to the grid finds the card last seen.
#[component]
pub fn CardGridKeys(
    grid: CardGrid,
    screen: ShortcutsScreen,
    on_page_key: Callback<String>,
    #[props(default)] cursor_at: Option<Uuid>,
) -> Element {
    let CardGrid { cards, details, .. } = grid;
    use_card_grid_cursor(Some(details));
    use_hook(move || {
        if let Some(id) = cursor_at {
            place_cursor(id);
        }
    });
    use_offer_shortcuts(screen);
    let keys = use_card_keys(&grid);
    use_page_keys_through(
        STACK_DETAILS_CLASS,
        &CARD_READ_KEYS,
        Callback::new(move |key: String| {
            let Some(pressed) = card_read_key(&key) else {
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
                let face = grid.face_of(card.scryfall_data.id);
                keys.press(pressed, card, face);
            });
        }),
    );
    rsx! {}
}

/// The grid's open card's details, the deck page's Stacks drawer (no scrim, and the cursor keys
/// pass through it), and its lifted image and Printings.
#[component]
pub fn CardGridHost(grid: CardGrid) -> Element {
    let CardGrid {
        cards,
        faces,
        details,
        overlays,
        ..
    } = grid;
    let CardOverlays {
        mut preview,
        mut printing,
    } = overlays;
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
        CardOverlaysHost { overlays }
    }
}
