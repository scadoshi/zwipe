//! The card screens: Add cards and Remove cards, the swipe surfaces, and
//! the deck cards view, the editor. They share zwipe-ui's stores through
//! [`CardStores`](crate::inbound::card_stores::CardStores).

pub mod add;
pub(crate) mod editor;
pub(crate) mod quick_add;
pub mod remove;

use std::collections::HashMap;
use std::future::Future;

use components::{
    CardDetailsPanel, CardDetailsPanelSkeleton, CardStatsFolds, CardStatsGhost, DeckDrawerBody,
    DeckDrawerGhost, STATS_COLUMN_PX, StatsPlace, TOAST_NORMAL, share_face, spawn_write,
    spawn_write_in_order, use_min_width, use_shared_face, use_wide,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, Toasts};
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_ui::deck::drawer::DeckDrawer;
use zwipe_ui::deck_signals::Level;
use zwipe_ui::toast::{Toast, ToastKind};

use crate::inbound::cards::otag::use_describe_tag;
use crate::inbound::cards::swipe_confirm::SwipeConfirm;
use crate::inbound::root_signal::use_root_signal;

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

/// Confirms a swipe as the user's setting says, in the tone of its toast's kind.
fn confirm_out_loud(confirm: SwipeConfirm, said: Toast) {
    match (said.kind, said.chip) {
        (ToastKind::Success, Some(chip)) => confirm.success_as(said.text, chip),
        (ToastKind::Success, None) => confirm.success(said.text),
        (ToastKind::Info | ToastKind::Warning | ToastKind::Error, _) => confirm.info(said.text),
    }
}

/// The writes a screen's model has out, and whether the screen has gone.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Writes {
    out: u32,
    gone: bool,
}

/// A swipe screen's model, kept in the root with the writes it has out, so a write that answers
/// after the screen goes still lands in the model; the last one to land drops both.
struct RootModel<S: 'static> {
    model: Signal<S>,
    writes: Signal<Writes>,
}

impl<S> Clone for RootModel<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> Copy for RootModel<S> {}

impl<S: 'static> RootModel<S> {
    /// The model from `init`, made once, in the root.
    fn use_new(init: impl FnOnce() -> S) -> Self {
        Self {
            model: use_root_signal(init),
            writes: use_root_signal(Writes::default),
        }
    }

    /// Runs `task`, keyed by card when it must reach the server after the card's earlier writes,
    /// counting it out until it ends.
    fn write(self, key: Option<Uuid>, task: impl Future<Output = ()> + 'static) {
        let mut writes = self.writes;
        {
            let mut held = writes.write();
            held.out = held.out.saturating_add(1);
        }
        let counted = async move {
            task.await;
            let spent = {
                let mut writes = self.writes;
                let mut held = writes.write();
                held.out = held.out.saturating_sub(1);
                held.gone && held.out == 0
            };
            if spent {
                self.release();
            }
        };
        match key {
            Some(key) => spawn_write_in_order(key, counted),
            None => spawn_write(counted),
        }
    }

    /// Marks the screen gone, dropping the model now if no write is out.
    fn leave(self) {
        let idle = {
            let mut writes = self.writes;
            let mut held = writes.write();
            held.gone = true;
            held.out == 0
        };
        if idle {
            self.release();
        }
    }

    /// Drops the model and its write count.
    fn release(self) {
        self.model.manually_drop();
        self.writes.manually_drop();
    }
}

/// The Deck drawer at the left, where it fits beside the card and its details: the deck's
/// targets, command zone and charts on the page itself, or their ghost until the deck is in.
#[component]
fn SwipeDeckDrawer(drawer: ReadSignal<Option<DeckDrawer>>) -> Element {
    rsx! {
        div { class: "web-deck-drawer",
            if let Some(drawer) = drawer() {
                DeckDrawerBody { drawer }
            } else {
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
        div { class: "web-swipe-details",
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
/// fetched too so the next swipe lands on loaded figures.
#[component]
pub(crate) fn SwipeDetailsPanel(
    card: Card,
    on_printings: Option<EventHandler<()>>,
    #[props(default)] on_image: Option<EventHandler<()>>,
    faces: Option<Signal<HashMap<Uuid, usize>>>,
    describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] body_end: Option<Element>,
    #[props(default)] next: Option<Card>,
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
