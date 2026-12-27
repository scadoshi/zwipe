//! Oracle-tag example cards: a deck-free swipe browse.
//!
//! Reached by tapping a row in the oracle-tag dictionary: serves real cards that
//! carry the tag so you can see what it catches, most-iconic first (EDHREC rank).
//! Read-only: there is no deck to collect into, so the gesture grammar is
//! reduced to navigation: swipe **left** for the next card, **down** to go back
//! one. Right/up are not among the stack's `allowed` directions, so those gestures return
//! the card to center instead of committing. The action dock carries the same
//! eye as the other swipe screens for full card details.
//!
//! Cards come from the plain (deck-agnostic) `search_cards` route with a single
//! `oracle_tags_contains_any` criterion. What the browse knows and does (the
//! cards, the cursor, paging) is `zwipe_ui::screens::oracle_tag_examples`; this
//! file draws it through the same `SwipeStack` as the add screen.

use std::collections::HashMap;

use components::icons::EyeIcon;
use components::swipe_stack::{Swipe, SwipeDock, use_swipe_control};
use components::{LoadFailed, Toasts, use_overlay_back, use_toast};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::{Card, oracle_tag};
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::screens::oracle_tag_examples::{
    self as model, Action, Destination, Effect, State, Status,
};
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::stack;

use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::interactions::swipe::SwipeStack;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::swipe_screen::SwipeScreenBody;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::{OracleTagScreen, Screen, screen};
use crate::inbound::components::ui_toast;
use crate::inbound::screens::deck::card::components::card_info::{CardDetailsSheet, CardSkeleton};
use crate::inbound::screens::deck::card::components::printing_sheet::PrintingSheet;

/// Pixels a downward pull on the end card travels to go back.
const BACK_PULL_PX: f64 = 60.0;

/// The examples' model with the handles that perform its effects. Copy, so
/// every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    open: Signal<bool>,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    hint_open: Signal<bool>,
    /// The top card's entrance, passed straight through as `SwipeStack`'s
    /// `entering` prop, which clears it once the card has come in.
    entering: Signal<Option<Direction>>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        match effect {
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(
                    hint.key(),
                    self.session,
                    self.client,
                    self.hint_open,
                );
            }
            Effect::SearchCards { ticket, query } => {
                let authed = self.authed;
                spawn(async move {
                    // The facade refreshes and reports; the browse says a failed
                    // page itself, with a Retry (a true auth failure also clears
                    // the session and the AuthGate redirects).
                    let reply = authed
                        .try_run_load("load_examples", /* shown */ false, |c, s| async move {
                            c.search_cards(&query, &s).await
                        })
                        .await;
                    self.dispatch(match reply {
                        Ok(cards) => Action::Loaded { ticket, cards },
                        Err(_) => Action::Failed { ticket },
                    });
                });
            }
            Effect::Enter(side) => {
                let mut entering = self.entering;
                entering.set(Some(match side {
                    stack::Direction::Left => Direction::Left,
                    stack::Direction::Right => Direction::Right,
                    stack::Direction::Up => Direction::Up,
                }));
            }
            Effect::Navigate(Destination::Previous) => {
                let mut open = self.open;
                open.set(false);
            }
            Effect::Toast(toast) => ui_toast::raise(self.toast, toast),
        }
    }
}

/// Deck-free swipe browse of the cards carrying a single oracle tag. An in-place
/// overlay (host renders it when `open`, mounting fresh per tag); back-swipe or the
/// Back button closes it.
#[component]
pub fn OracleTagExamples(open: Signal<bool>, slug: String) -> Element {
    // The header names the tag, as the web's does.
    let title = format!("{} examples", oracle_tag::display_name(&slug));
    let layer = use_overlay_back(open);
    let driver = Driver {
        model: use_signal(State::new),
        open,
        toast: use_toast(),
        authed: use_authed(Screen::OracleTag(OracleTagScreen::Examples)),
        session: use_context(),
        client: use_context(),
        // Swipe-navigation hint: auto-opens once per account, reopenable via the "?".
        hint_open: use_signal(|| false),
        entering: use_signal(|| None),
    };
    let mut examples_hint_open = driver.hint_open;

    let usage_buffer: Signal<UsageBuffer> = use_context();

    // Offers the hint and asks for the first page as the browse first draws,
    // counting one search; later pages count none. A different tag always
    // remounts (the dictionary sits between them), so loading once per mount
    // is enough.
    use_hook(move || {
        if driver.session.peek().is_some() {
            usage_buffer.peek().record_search();
        }
        driver.dispatch(Action::Load { slug });
    });

    // Gesture start point for the panel past the last card, which accepts a down-swipe
    // to step back into the pile (no card there, so no `SwipeStack`).
    let mut end_swipe_start: Signal<Option<(f64, f64)>> = use_signal(|| None);
    // Eyeball → card details sheet (same util as Add/Remove swipe screens).
    let show_details = use_signal(|| false);
    // The face each card shows, the front where it has none: its stack image and its drawer show
    // it, and either's Flip turns it.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    // The dock's Image button asks the stack to lift its top card.
    let lift_top = use_signal(|| false);
    // Printings browse from the details sheet. View-only: this browse is
    // deck-free, so switching printings changes nothing.
    let mut printing_open = use_signal(|| false);

    let (status, load_failed, window, current, has_history) = {
        let model = driver.model.read();
        (
            model.status(),
            model.load_failed(),
            model.window().to_vec(),
            model.current().cloned(),
            model.has_history(),
        )
    };

    let go_back = move || driver.dispatch(Action::BackOne);

    let no_card = current.is_none();
    let control = use_swipe_control();
    rsx! {
        div {
            class: "screen examples-overlay",
            style: layer().map(|z| format!("--overlay-z: {z};")),
            ScreenHeader {
                back: move |()| driver.dispatch(Action::Back),
                title,
                on_hint: move |()| examples_hint_open.set(true),
            }

            OneTimeHintDialog { open: examples_hint_open, hint: OneTimeHint::OtagExamples }

            SwipeScreenBody {
                // The examples say nothing after a swipe; their top row keeps the line anyway,
                // so the card stands where every swipe screen's does.
                top: rsx! {
                    components::LastRow { said: None }
                },
                card: rsx! {
                    match status {
                        Status::Showing => rsx! {
                            SwipeStack {
                                control: Some(control),
                                lift: Some(lift_top),
                                cards: window,
                                allowed: vec![Direction::Left, Direction::Down],
                                entering: driver.entering,
                                on_swipe_left: move |_card: Card| driver.dispatch(Action::Next),
                                // Right / up are inert in a read-only browse (also
                                // left out of `allowed`, so they never commit).
                                on_swipe_right: move |_card: Card| {},
                                on_swipe_up: move |_card: Card| {},
                                on_swipe_down: move |_card: Card| {
                                    go_back();
                                },
                                faces: Some(faces),
                            }

                        },
                        Status::Loading => rsx! {
                            CardSkeleton {}
                        },
                        // The first page failed, so there is no pile to step back into.
                        Status::Empty if load_failed => rsx! {
                            LoadFailed { message: model::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                        },
                        // Cursor past the last card. Still keep it down-swipeable
                        // so "back" leads into the pile, whether the pile ended or the
                        // next page failed.
                        Status::End | Status::Failed => rsx! {
                            div {
                                class: "flex-col flex-center",
                                style: "flex: 1; min-height: 0; width: 100%;",
                                ontouchstart: move |e: Event<TouchData>| {
                                    if let Some(t) = e.touches().into_iter().next() {
                                        let p = t.client_coordinates();
                                        end_swipe_start.set(Some((p.x, p.y)));
                                    }
                                },
                                ontouchend: move |e: Event<TouchData>| {
                                    let Some((sx, sy)) = end_swipe_start() else {
                                        return;
                                    };
                                    end_swipe_start.set(None);
                                    if let Some(t) = e.touches_changed().into_iter().next() {
                                        let p = t.client_coordinates();
                                        if p.y - sy >= BACK_PULL_PX && (p.y - sy).abs() > (p.x - sx).abs() {
                                            go_back();
                                        }
                                    }
                                },
                                onmousedown: move |e: Event<MouseData>| {
                                    let p = e.client_coordinates();
                                    end_swipe_start.set(Some((p.x, p.y)));
                                },
                                onmouseup: move |e: Event<MouseData>| {
                                    let Some((sx, sy)) = end_swipe_start() else {
                                        return;
                                    };
                                    end_swipe_start.set(None);
                                    let p = e.client_coordinates();
                                    if p.y - sy >= BACK_PULL_PX && (p.y - sy).abs() > (p.x - sx).abs() {
                                        go_back();
                                    }
                                },
                                if load_failed {
                                    LoadFailed { message: model::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                                } else {
                                    div { class: "dict-empty",
                                        span { class: "chip-note", {model::END} }
                                    }
                                }
                            }
                        },
                        Status::Empty => rsx! {
                            div { class: "dict-empty",
                                span { class: "chip-note", {model::EMPTY} }
                            }
                        },
                    }
                },
            }

            // Next and Back one, then card details, as the action dock.
            div { class: "swipe-bottom-row",
                SwipeDock {
                    control,
                    buttons: vec![(Swipe::Left, stack::browse::NEXT), (Swipe::Down, stack::browse::BACK_ONE)],
                    card_on_top: !no_card,
                    labeled: false,
                    on_undo: move |()| go_back(),
                    can_undo: has_history,
                    div { class: "action-dock",
                        button {
                            class: "action-dock-btn",
                            "aria-label": "Card details",
                            disabled: no_card,
                            onclick: move |_| {
                                let mut open = show_details;
                                open.toggle();
                            },
                            EyeIcon {}
                        }
                    }
                }
            }

            // Root-mounted so the sheets cover the footer, the printing sheet
            // after the details sheet so it draws over it. View-only printings
            // browse (deck-free, so it never mutates anything).
            if let Some(card) = current {
                CardDetailsSheet {
                    on_image: move |()| {
                        let mut lift = lift_top;
                        lift.set(true);
                    },
                    faces: Some(faces),
                    open: show_details,
                    card: card.clone(),
                    on_printings: move |()| printing_open.set(true),
                }
                PrintingSheet {
                    host_screen: screen::ORACLE_TAG_EXAMPLES,
                    mode: PrintingsMode::View,
                    card,
                    open: printing_open,
                }
            }
        }
    }
}
