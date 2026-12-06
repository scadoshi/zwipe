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
    DeckRowHost, DeckStackDrawer, MeldSource, MeldToggle, SendTo, StackDetails, next_card_face,
    use_stack_details,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_ui::deck_cards::keys::{RowInfo, RowKind};
use zwipe_ui::deck_cards::stacks::Reveal;

use crate::inbound::cards::card_row::{CardOverlays, CardOverlaysHost, use_card_overlays};
use crate::inbound::cards::row_keys::{ROW_KEYS, keyed_card};
use crate::inbound::cards::stack_view::use_stack_details_sync;
use crate::inbound::chrome::shortcuts::{
    CardGridKey, STACK_DETAILS_CLASS, ShortcutsScreen, card_grid_key,
};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::router::Route;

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
    let CardGrid {
        cards,
        mut faces,
        details,
        overlays: CardOverlays {
            mut preview,
            mut printing,
        },
        send_to,
    } = grid;
    use_card_grid_cursor(Some(details));
    use_hook(move || {
        if let Some(id) = cursor_at {
            place_cursor(id);
        }
    });
    use_offer_shortcuts(screen);
    let session: Signal<Option<Session>> = use_context();
    let navigator = use_navigator();
    let melds = try_use_context::<MeldSource>();
    use_page_keys_through(
        STACK_DETAILS_CLASS,
        &ROW_KEYS,
        Callback::new(move |key: String| {
            let Some(pressed) = card_grid_key(&key) else {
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
                    CardGridKey::Details => details.click(id),
                    CardGridKey::Printings => printing.set(Some(card)),
                    CardGridKey::Image => preview.set(Some((card.scryfall_data, face))),
                    CardGridKey::SendTo => {
                        if session.peek().as_ref().is_some_and(|s| !s.is_expired()) {
                            send_to.open_for(card);
                        } else {
                            navigator.push(Route::Login {});
                        }
                    }
                    CardGridKey::Flip => {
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

#[cfg(test)]
mod tests {
    /// The grid's source, for the wiring it shares with the deck page.
    const SOURCE: &str = include_str!("card_grid.rs");

    #[test]
    fn d_opens_the_deck_page_s_stacks_drawer_that_the_cursor_keys_pass_through() {
        assert!(
            SOURCE.contains("DeckStackDrawer {"),
            "the Stacks drawer, not a copy"
        );
        assert!(
            SOURCE.contains("use_card_grid_cursor(Some(details));"),
            "the drawer follows the cursor"
        );
        assert!(
            SOURCE.contains("STACK_DETAILS_CLASS,\n        &ROW_KEYS,"),
            "the card keys reach the page through the drawer, as on the deck page"
        );
        assert!(
            SOURCE.contains("CardGridKey::Details => details.click(id),"),
            "d opens the card's details, or closes them where they are open"
        );
    }

    #[test]
    fn i_lifts_the_card_in_the_face_it_shows() {
        assert!(SOURCE.contains("CardOverlaysHost { overlays }"));
        assert!(
            SOURCE.contains("CardGridKey::Image => preview.set(Some((card.scryfall_data, face))),")
        );
    }
}
