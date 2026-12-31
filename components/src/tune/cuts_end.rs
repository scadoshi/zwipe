//! The end of Cuts, in the card's place: how many cards were cut and which.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::Board;
use zwipe_ui::deck_cards::keys::{RowInfo, RowKind};
use zwipe_ui::screens::tune_cuts::{self, CutRow, Kind};

use crate::icons::DockIcon;
use crate::tune::kind_icon;
use crate::{CardRowGhost, DeckRow};

/// The end of Cuts: `heading` ("3 cut"), then the cards cut as the deck page's own list rows,
/// in the order given, a ghost row for one still loading. A press on a row opens its details
/// in place, as on the deck page; the rows carry no edits. Under the list `slots` says how
/// many slots the deck has open, when it has any. Done calls `on_done`. With `on_adds`, an
/// Adds button sits before Done and calls it, and with `on_cuts` a Cuts button does.
#[component]
pub fn CutsEnd(
    heading: String,
    rows: Vec<CutRow>,
    slots: Option<String>,
    currency: PriceCurrency,
    on_adds: Option<EventHandler<()>>,
    #[props(default)] on_cuts: Option<EventHandler<()>>,
    on_done: EventHandler<()>,
) -> Element {
    let selected: Signal<Option<Uuid>> = use_signal(|| None);
    let face = use_signal(|| 0_usize);
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let show_art = use_signal(|| true);
    rsx! {
        div { class: "cuts-stop cuts-end",
            h2 { "{heading}" }
            if !rows.is_empty() {
                div { class: "cuts-end-list",
                    for row in rows {
                        match row {
                            CutRow::Card { card, copies } => rsx! {
                                DeckRow {
                                    key: "{card.scryfall_data.id}",
                                    row: RowInfo {
                                        card: *card,
                                        qty: copies,
                                        kind: RowKind::Main { mvp: false },
                                    },
                                    board: Board::Deck,
                                    currency,
                                    selected,
                                    face,
                                    faces,
                                    show_art: Some(show_art),
                                    actions: None,
                                }
                            },
                            CutRow::Loading(id) => rsx! {
                                CardRowGhost { key: "{id}" }
                            },
                        }
                    }
                }
            }
            if let Some(slots) = slots {
                p { class: "cuts-end-slots", "{slots}" }
            }
            div { class: "cuts-end-actions",
                if let Some(on_adds) = on_adds {
                    button {
                        r#type: "button",
                        class: "btn",
                        onclick: move |_| on_adds.call(()),
                        DockIcon { path: kind_icon(Kind::Adds) }
                        {Kind::Adds.label()}
                    }
                }
                if let Some(on_cuts) = on_cuts {
                    button {
                        r#type: "button",
                        class: "btn",
                        onclick: move |_| on_cuts.call(()),
                        DockIcon { path: kind_icon(Kind::Cuts) }
                        {Kind::Cuts.label()}
                    }
                }
                button {
                    r#type: "button",
                    class: "btn",
                    onclick: move |_| on_done.call(()),
                    {tune_cuts::DONE}
                }
            }
        }
    }
}
