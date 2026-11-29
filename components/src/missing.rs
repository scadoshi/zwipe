//! The deck page's view of what the user's collection is missing: the Collection row under Show
//! (the missing copies, their price, Only missing and Buy missing), each missing row's
//! `Missing N` tag, and the store dialog both open, the one the group carts use.
//!
//! The host works out the copies short with [`zwipe_ui::deck_cards::missing`] and provides
//! [`MissingCopies`] while the deck shows its main board; a row reads it and tags itself.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::buy::{self, BuyLink};
use zwipe_ui::deck_cards::missing::{
    self, BUY_MISSING, BUY_MISSING_BODY, BUY_MISSING_CARD, COLLECTION, Missing, ONLY_MISSING,
};

use crate::icons::DockIcon;
use crate::{CART, Chip, StoreDialog};

/// The copies short of each of the deck's cards, by oracle id, and what a row's `Missing N`
/// tag does: buys the card's missing copies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MissingCopies {
    /// Copies short, by oracle id; a card it lacks isn't missing.
    pub short: ReadSignal<HashMap<Uuid, u32>>,
    /// Buys `copies` of the card.
    pub on_buy: Callback<(Card, u32)>,
}

/// The copies of `card` the collection is short, where the screen provides [`MissingCopies`];
/// 0 elsewhere.
#[must_use]
pub fn missing_copies(card: &Card) -> u32 {
    let Some(oracle) = card.scryfall_data.oracle_id else {
        return 0;
    };
    try_consume_context::<MissingCopies>()
        .and_then(|MissingCopies { short, .. }| short.read().get(&oracle).copied())
        .unwrap_or(0)
}

/// The missing cards' store dialog: whether it shows, and what it offers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MissingBuy {
    /// Whether the dialog shows.
    pub open: Signal<bool>,
    /// Its title, body and store links.
    pub offer: Signal<Option<(String, String, Vec<BuyLink>)>>,
}

impl MissingBuy {
    /// Opens the dialog on every missing card, each with its copies short.
    pub fn offer_all(self, missing: &Missing) {
        self.show(
            BUY_MISSING.to_owned(),
            BUY_MISSING_BODY.to_owned(),
            buy::cards_links(missing.store_cards()),
        );
    }

    /// Opens the dialog on `copies` of `card`.
    pub fn offer_card(self, card: &Card, copies: u32) {
        let data = &card.scryfall_data;
        self.show(
            BUY_MISSING_CARD.to_owned(),
            missing::missing_card_body(&data.name, copies),
            buy::cards_links([(
                i32::try_from(copies).unwrap_or(i32::MAX),
                data.name.as_str(),
                data.tcgplayer_id,
            )]),
        );
    }

    fn show(self, title: String, body: String, links: Vec<BuyLink>) {
        let Self {
            mut open,
            mut offer,
        } = self;
        offer.set(Some((title, body, links)));
        open.set(true);
    }
}

/// The missing cards' store dialog, closed until a Buy missing or a row's tag opens it.
#[must_use]
pub fn use_missing_buy() -> MissingBuy {
    MissingBuy {
        open: use_signal(|| false),
        offer: use_signal(|| None),
    }
}

/// The store dialog for what was asked; nothing before any ask.
#[component]
pub fn MissingBuyDialog(missing_buy: MissingBuy) -> Element {
    let Some((title, body, links)) = (missing_buy.offer)() else {
        return rsx! {};
    };
    rsx! {
        StoreDialog { open: missing_buy.open, title, body, links }
    }
}

/// The Collection row under Show: `Missing N` for the `copies` short, their `price`, the Only
/// missing chip (on while `only_missing`, grayed out with nothing missing), whose tap fires
/// `on_toggle`, and Buy missing, which fires `on_buy`.
#[component]
pub fn CollectionRow(
    copies: u32,
    #[props(default)] price: Option<String>,
    only_missing: bool,
    on_toggle: Callback<()>,
    on_buy: Callback<()>,
) -> Element {
    rsx! {
        div { class: "chip-row collection-row", "data-settle": "",
            span { class: "stat-chip stat-chip-p1 chip-row-label", {COLLECTION} }
            span { class: "card-row-stat collection-row-count", {missing::missing_label(copies)} }
            if let Some(price) = price {
                span { class: "card-row-price collection-row-price", "{price}" }
            }
            Chip {
                selected: only_missing,
                disabled: copies == 0,
                onclick: move |_| on_toggle.call(()),
                {ONLY_MISSING}
            }
            Chip {
                selected: false,
                disabled: copies == 0,
                onclick: move |_| on_buy.call(()),
                span { class: "collection-row-cart", DockIcon { path: CART } }
                {BUY_MISSING}
            }
        }
    }
}
