//! The card screens: Add cards and Remove cards, the swipe surfaces, and
//! the deck cards view, the editor. They share zwipe-ui's stores through
//! [`CardStores`](crate::inbound::card_stores::CardStores).

pub mod add;
pub mod adds;
pub mod cuts;
pub(crate) mod editor;
mod pile;
pub(crate) mod quick_add;
pub mod remove;

use std::collections::HashMap;

use components::{
    CardDetailsPanel, CardDetailsPanelSkeleton, CardStatsFolds, CardStatsGhost, DeckDrawerBody,
    DeckDrawerGhost, LoadFailed, PanelSide, STATS_COLUMN_PX, StatsPlace, SwipePanel, TOAST_NORMAL,
    share_face, use_min_width, use_shared_face, use_wide,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, Toasts};
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::deck::drawer::DeckDrawer;
use zwipe_ui::deck_signals::Level;
use zwipe_ui::screens::deck_cards;
use zwipe_ui::toast::{Toast, ToastKind};

use crate::inbound::cards::otag::use_describe_tag;
use crate::inbound::cards::swipe_confirm::SwipeConfirm;

/// Raises a land or budget signal from zwipe-ui as the app's toast: info or
/// warning, up for the normal band.
fn signal_toast(toast: Toasts, signal: Option<(Level, String)>) {
    let Some((level, message)) = signal else {
        return;
    };
    let options = ToastOptions::default().duration(TOAST_NORMAL);
    match level {
        Level::Info => toast.info(message, options),
        Level::Warning => toast.warning(message, options),
    }
}

/// Confirms a swipe in the chip. Only a success toast's own chip word stands in for its text's.
fn confirm_out_loud(confirm: SwipeConfirm, said: &Toast) {
    let chip = match said.kind {
        ToastKind::Success => said.chip,
        ToastKind::Info | ToastKind::Warning | ToastKind::Error => None,
    };
    confirm.say_as(&said.text, chip);
}

/// The Deck drawer at the left, where it fits beside the card and its details: the deck's
/// targets, command zone and charts on the page itself, or their ghost until the deck is in.
/// `on_retry` is set when the deck failed to load and nothing else on the page says so: the panel
/// does, with a Retry that calls it. With `failed` alone the page says it, and the panel stands
/// empty, as the details do. `count` follows the deck's name in the title.
#[component]
fn SwipeDeckDrawer(
    drawer: ReadSignal<Option<DeckDrawer>>,
    #[props(default)] on_retry: Option<EventHandler<()>>,
    #[props(default)] failed: bool,
    #[props(default)] count: Option<String>,
) -> Element {
    rsx! {
        SwipePanel { side: PanelSide::Left,
            if let Some(drawer) = drawer() {
                DeckDrawerBody { drawer, count }
            } else if let Some(on_retry) = on_retry {
                LoadFailed { message: deck_cards::LOAD_FAILED, on_retry }
            } else if !failed {
                DeckDrawerGhost {}
            }
        }
    }
}

/// Whether the Deck drawer stands at the left as the page's column, from [`STATS_COLUMN_PX`],
/// and the open state of the drawer the dock opens narrower.
fn use_deck_drawer_place() -> (bool, Signal<bool>) {
    let column = use_min_width(STATS_COLUMN_PX);
    let open = use_signal(|| false);
    (column(), open)
}

/// The top card's details beside it on a wide window, what the phone keeps
/// behind the eye button, or their ghost while the cards load. With
/// `on_printings` the pane offers Printings, as the drawer does, and with `on_image` an Image
/// button that lifts the top card off the stack. `faces`,
/// when the screen keeps each card's face there, is the face the pane shows
/// and the one its Flip turns. `next`, the card under it, has its stats fetched too.
#[component]
fn SwipeDetails(
    card: Option<Card>,
    #[props(default)] next: Option<Card>,
    #[props(default)] loading: bool,
    #[props(default)] on_printings: Option<EventHandler<()>>,
    #[props(default)] on_image: Option<EventHandler<()>>,
    #[props(default)] faces: Option<Signal<HashMap<Uuid, usize>>>,
) -> Element {
    let describe_tag = use_describe_tag();
    rsx! {
        SwipePanel { side: PanelSide::Right,
            if let Some(card) = card {
                SwipeDetailsPanel {
                    key: "{card.scryfall_data.id}",
                    card,
                    next,
                    on_printings,
                    on_image,
                    faces,
                    describe_tag: Some(describe_tag),
                }
            } else if loading {
                SwipeDetailsGhost { leads: false }
            }
        }
    }
}

/// The ghost of a [`SwipeDetailsPanel`] while its card loads: where the pane docks beside the
/// card it ends with the stats' ghost, its folds shut as the loaded pane's are, As a commander too
/// when the card to come `leads`.
#[component]
pub(crate) fn SwipeDetailsGhost(leads: bool) -> Element {
    let docked = use_wide();
    rsx! {
        CardDetailsPanelSkeleton {
            body_end: docked().then(|| rsx! {
                div { class: "card-details-stats",
                    CardStatsGhost { leads, place: StatsPlace::Details }
                }
            }),
        }
    }
}

/// One card's details as a swipe screen's pane, keyed by the card so its face is that card's:
/// the face the screen shares in `faces`, which the pane's Flip turns, with `describe_tag`'s Oracle
/// tag descriptions and `body_end` (a commander suggestion's reasons) under the details. Where the
/// pane docks beside the card, the card's stats end it, every fold shut at first, with `next`'s
/// fetched too so the next swipe lands on loaded figures. `send_to` is off where the screen's dock
/// has Send to.
#[component]
pub(crate) fn SwipeDetailsPanel(
    card: Card,
    on_printings: Option<EventHandler<()>>,
    #[props(default)] on_image: Option<EventHandler<()>>,
    faces: Option<Signal<HashMap<Uuid, usize>>>,
    describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] body_end: Option<Element>,
    #[props(default)] next: Option<Card>,
    #[props(default = true)] send_to: bool,
) -> Element {
    let id = card.scryfall_data.id;
    let face = use_shared_face(faces, id);
    let docked = use_wide();
    let stats_card = card.clone();
    rsx! {
        CardDetailsPanel {
            card,
            describe_tag,
            on_printings,
            on_image,
            send_to,
            face,
            on_face_change: share_face(faces, id),
            body_end: rsx! {
                {body_end}
                if docked() {
                    div { class: "card-details-stats",
                        CardStatsFolds { card: stats_card, next }
                    }
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use dioxus::dioxus_core::NoOpMutations;
    use serde_json::{Value, json};

    use super::*;

    /// A transform card: the fixture with Delver of Secrets' two faces.
    fn delver() -> Card {
        let json = include_str!("../../../../../../../zwipe-ui/src/test_support/card.json");
        let mut card: Value = serde_json::from_str(json).expect("the fixture parses");
        let sd = card.get_mut("scryfall_data").expect("its data");
        sd["oracle_text"] = Value::Null;
        sd["card_faces"] = json!([
            { "object": "card_face", "name": "Delver of Secrets", "mana_cost": "{U}",
              "type_line": "Creature — Human Wizard", "oracle_text": "Upkeep." },
            { "object": "card_face", "name": "Insectile Aberration", "mana_cost": "",
              "type_line": "Creature — Human Insect", "oracle_text": "Flying" }
        ]);
        serde_json::from_value(card).expect("the two-faced card parses")
    }

    #[test]
    fn a_swipe_screen_s_pane_shows_the_face_the_screen_shares_with_its_reasons_under_it() {
        fn app() -> Element {
            let card = delver();
            let faces = use_signal(|| HashMap::from([(card.scryfall_data.id, 1_usize)]));
            rsx! {
                SwipeDetailsPanel {
                    card,
                    on_printings: None,
                    faces: Some(faces),
                    describe_tag: None,
                    body_end: rsx! { p { class: "reasons", "Why this commander" } },
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains("Creature — Human Insect"),
            "the shared back: {html}"
        );
        assert!(html.contains("Why this commander"), "the reasons: {html}");
    }
}
