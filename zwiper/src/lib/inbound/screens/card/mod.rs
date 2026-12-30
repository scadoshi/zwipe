//! The card page in the app at `/card/<slug>` and `/card/<slug>/<id>`, over the shared
//! `card_lookup` model: the web's card page at phone width. One card shows alone, filling the
//! screen, with Send to, Share and the eye in the action dock; the eye opens its details drawer,
//! as on the swipe screens, with Printings and its stats folded at the end.
//! Several cards that share a name show in the results grid, each opening its printing. Share
//! copies the card's link. A printing picked in Printings takes the card's place, for Send to
//! and Share too, and Back to the page finds it still picked.

pub mod search;

use std::collections::HashMap;

use components::hint::ContentHintDialog;
use components::icons::{DockIcon, EyeIcon, SEND, ShareIcon};
use components::{
    CardColumn, CardImageGhost, CardPageDockGhost, CardResultsGrid, FlippableCardImage,
    SEND_TO_ACTION, ScreenLoadFailed, ScreenTitle, SendTo, SheenMotion, Toasts, prints_sideways,
    share_face, use_screen_hint, use_shared_face, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::scryfall_data::image_uris::ImageSize;
use zwipe_ui::hint::card_page as hint_copy;
use zwipe_ui::screens::card_lookup::{self, Action, Destination, Effect, Open, State, Status};
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::toast;

use crate::inbound::components::navigation::return_to;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::vocabulary::screen;
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::components::card_info::CardDetailsSheet;
use crate::inbound::screens::deck::card::components::printing_sheet::PrintingSheet;
use crate::inbound::screens::oracle_tag_examples::OracleTagExamples;
use crate::outbound::clipboard;

/// `/card/<slug>`: every card with the name.
#[component]
pub fn CardNamed(slug: String) -> Element {
    rsx! {
        CardScreen { key: "{slug}", open: Open::Named { slug } }
    }
}

/// `/card/<slug>/<id>`: one printing.
#[component]
pub fn CardPrinting(slug: String, id: Uuid) -> Element {
    rsx! {
        CardScreen { key: "{id}", open: Open::Printing { slug, id } }
    }
}

/// The route a model destination opens: Login and Register for Send to signed out.
fn route_of(to: Destination) -> Router {
    match to {
        Destination::Named { slug, .. } => Router::CardNamed {
            slug: slug.to_string(),
        },
        Destination::Printing { slug, id, .. } => Router::CardPrinting { slug, id },
        Destination::Register => Router::Register {},
    }
}

/// The picked printing a model destination names.
fn printing_of(to: &Destination) -> Option<Uuid> {
    match to {
        Destination::Named { printing, .. } | Destination::Printing { printing, .. } => *printing,
        Destination::Register => None,
    }
}

/// The page's model with the handles that perform its effects. Copy, so every handler and
/// task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    /// The printing picked over the card, kept for Back.
    picked: Signal<Option<Uuid>>,
    client: Signal<ZwipeClient>,
    navigator: Navigator,
    toasts: Toasts,
    send_to: SendTo,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns, a fetch's reply included.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Performs one of the model's effects.
    fn perform(self, effect: Effect) {
        let Self {
            client,
            navigator,
            toasts,
            send_to,
            ..
        } = self;
        match effect {
            Effect::FetchNamed { ticket, slug } => {
                spawn(async move {
                    let http = client.peek().clone();
                    let reply = match http.fetch_named_cards(&slug).await {
                        Ok(cards) => Action::Named { ticket, cards },
                        Err(_) => Action::Failed { ticket },
                    };
                    self.dispatch(reply);
                });
            }
            Effect::FetchCard { ticket, id } => {
                spawn(async move {
                    let http = client.peek().clone();
                    let reply = match http.fetch_card(id).await {
                        Ok(card) => Action::Printing {
                            ticket,
                            card: Box::new(card),
                        },
                        Err(ClientError::NotFound(_)) => Action::Missing { ticket },
                        Err(_) => Action::Failed { ticket },
                    };
                    self.dispatch(reply);
                });
            }
            Effect::Replace(to) => {
                navigator.replace(route_of(to));
            }
            Effect::Navigate(to) => {
                navigator.push(route_of(to));
            }
            Effect::RememberReturn(to) => return_to::remember(route_of(to)),
            // The app's card routes carry no printing, so the pick is kept beside them.
            Effect::ShowPrinting(to) => {
                let mut picked = self.picked;
                picked.set(printing_of(&to));
            }
            Effect::OpenSendTo { card, picked } => send_to.open_with(*card, picked),
            Effect::FetchPrinting { ticket, id } => {
                spawn(async move {
                    let http = client.peek().clone();
                    let reply = match http.fetch_card(id).await {
                        Ok(card) => Action::PrintingPicked {
                            ticket,
                            card: Box::new(card),
                        },
                        Err(ClientError::NotFound(_)) => Action::PrintingUnknown { ticket },
                        Err(_) => Action::PrintingFailed { ticket },
                    };
                    self.dispatch(reply);
                });
            }
            Effect::Copy { text, done } => {
                let copied = clipboard::copy(&text);
                spawn(async move {
                    let told = if copied.await {
                        done
                    } else {
                        toast::copy_failed()
                    };
                    ui_toast::raise(toasts, told);
                });
            }
        }
    }
}

/// The card page for `open`.
#[component]
fn CardScreen(open: Open) -> Element {
    let navigator = use_navigator();
    let driver = Driver {
        model: use_signal(State::new),
        picked: components::use_kept("card printing", || None),
        client: use_context(),
        navigator,
        toasts: use_toast(),
        send_to: use_context(),
    };
    let dispatch = move |action: Action| driver.dispatch(action);
    let session: Signal<Option<Session>> = use_context();
    let signed_in = move || session.peek().as_ref().is_some_and(|s| !s.is_expired());
    let mut printings_open = use_signal(|| false);
    // The card's details drawer, which the eye in the dock opens, as on the swipe screens.
    let mut show_details = use_signal(|| false);
    // The face the card shows, shared by its image and its details drawer, so the drawer opens on
    // the face flipped to under the card and its Flip turns the image.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let mut hint_open = use_signal(|| false);
    // Several cards' `?`, after the heading they draw.
    use_screen_hint(hint_open);
    // The role tags' example cards, which a tag in the drawer opens.
    let mut otag_examples_open = components::use_kept("otag-examples open", || false);
    let mut otag_examples_slug = components::use_kept("otag-examples slug", String::new);
    let open_examples = use_callback(move |slug: String| {
        otag_examples_slug.set(slug);
        otag_examples_open.set(true);
    });

    // Loads on mount and again whenever the route opens another card in place.
    use_effect(use_reactive!(|open| {
        dispatch(Action::Load {
            open,
            send: false,
            signed_in: signed_in(),
            printing: *driver.picked.peek(),
        });
    }));

    let state = driver.model.read();
    let status = state.status();
    let card = state.card().cloned();
    let cards = state.cards().to_vec();
    let message = state.message();
    let title = state.screen_title();
    drop(state);

    let on_hint = (status == Status::One).then_some(Callback::new(move |()| hint_open.set(true)));
    // Several cards draw their own heading and a dead end opens with the title on the page. One
    // card's name goes in the header bar, as a section's title does, a bar the name's length
    // holding its place until the card arrives.
    let heading = rsx! {
        ScreenTitle { title: title.clone(), on_hint }
    };
    let header_title = matches!(status, Status::One | Status::Loading).then(|| title.clone());
    // Read, not peeked, so a log out on this page takes Send to off the dock at once.
    let shows_send_to = session.read().as_ref().is_some_and(|s| !s.is_expired());
    let body = match (status, card) {
        (Status::One, Some(card)) => {
            let sd = card.scryfall_data.clone();
            rsx! {
                CardColumn {
                    class: "screen-content card-page",
                    sideways: prints_sideways(&sd),
                    CardPageImage { key: "{sd.id}", sd, faces }
                }
                div { class: "action-dock action-dock-right",
                    // Signed out there are no decks to send to, so the dock leaves Send to out.
                    if shows_send_to {
                        button {
                            class: "action-dock-btn",
                            "aria-label": "Send to",
                            "data-action": SEND_TO_ACTION,
                            onclick: move |_| dispatch(Action::SendTo { signed_in: true }),
                            DockIcon { path: SEND }
                        }
                    }
                    button {
                        class: "action-dock-btn",
                        "aria-label": "Share",
                        onclick: move |_| dispatch(Action::Share),
                        ShareIcon {}
                    }
                    button {
                        class: "action-dock-btn",
                        "aria-label": "Card details",
                        onclick: move |_| show_details.toggle(),
                        EyeIcon {}
                    }
                }
                CardDetailsSheet {
                    open: show_details,
                    card: card.clone(),
                    faces: Some(faces),
                    on_printings: move |()| printings_open.set(true),
                    on_examples: open_examples,
                }
                PrintingSheet {
                    card,
                    open: printings_open,
                    host_screen: screen::CARD,
                    on_save: move |picked: Card| dispatch(Action::PickPrinting(Box::new(picked))),
                    // The pick only changes the screen's printing.
                    mode: PrintingsMode::Pick,
                }
            }
        }
        (Status::Several, _) => rsx! {
            div { class: "screen-content content-enter card-page-list",
                CardResultsGrid {
                    title,
                    cards,
                    on_select: move |id: Uuid| dispatch(Action::Pick(id)),
                }
            }
        },
        (Status::NotFound, _) => rsx! {
            div { class: "screen-content card-page-list",
                {heading}
                // A line under the "Card not found" heading, as the set page's missing set reads.
                p { class: "card-page-message set-note", {message.unwrap_or(card_lookup::NOT_FOUND)} }
            }
        },
        (Status::Failed, _) => rsx! {
            div { class: "screen-content",
                {heading}
                ScreenLoadFailed {
                    message: "Couldn't load this card",
                    on_retry: move |()| dispatch(Action::Retry),
                }
            }
        },
        (Status::One | Status::Loading, _) => rsx! {
            CardColumn { class: "screen-content card-page", CardImageGhost {} }
            CardPageDockGhost {}
        },
    };

    rsx! {
        div { class: "screen",
            ScreenHeader {
                back: move |()| navigator.go_back(),
                title: header_title,
                title_ghost: status == Status::Loading,
                on_hint,
            }
            {body}
        }
        ContentHintDialog { open: hint_open, content: hint_copy::content(true, /* eye */ true) }
        if otag_examples_open() {
            OracleTagExamples { open: otag_examples_open, slug: otag_examples_slug() }
        }
    }
}

/// The card page's image, on the face `faces` holds for it, writing its flips back there.
#[component]
fn CardPageImage(sd: ScryfallData, faces: Signal<HashMap<Uuid, usize>>) -> Element {
    let id = sd.id;
    let face = use_shared_face(Some(faces), id);
    rsx! {
        FlippableCardImage {
            sd,
            size: ImageSize::Large,
            sheen: SheenMotion::Drift,
            face,
            on_face_change: share_face(Some(faces), id),
        }
    }
}
