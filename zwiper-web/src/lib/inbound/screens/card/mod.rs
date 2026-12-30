//! The card screen at `/card/<slug>` and `/card/<slug>/<id>`, signed in or out, over the
//! [`card_lookup`] model.
//!
//! One card draws as a swipe screen does: on a wide window the card with its details always in
//! the docked panel beside it, and its stats in the column at the left from
//! [`STATS_COLUMN_PX`], folded at the end of the details narrower; on a phone the card alone,
//! the eye opening its details drawer. Send to, Share and (on phones) the eye are the floating
//! action dock, Create account in Send to's place signed out; `?` says what the dock's buttons
//! do. Several cards that share a name show as the deck page's Stacks grid, each a whole card that opens its
//! printing. `?open=send-to` opens Send to once the card shows: a signed-out Send to goes to
//! Login and comes back with it. A printing picked in Printings takes the card's place and goes
//! in the route as `?printing=<id>`, so a reload or a shared link shows it.

use components::hint::ContentHintDialog;
use components::icons::{DockIcon, SEND, ShareIcon};
use components::keys::use_page_keys_through;
use components::{
    CardColumn, CardDetailsPanel, CardDetailsPanelSkeleton, CardImageGhost, CardPageDockGhost,
    CardResultsGrid, CardStatsFolds, CardStatsGhost, DockEye, FlippableCardImage, HOVER_TILT_CLASS,
    MeldSource, MeldToggle, OpenFocus, SEND_TO_ACTION, STATS_COLUMN_PX, ScreenLoadFailed, SendTo,
    SheenMotion, StatsPlace, USER_PLUS, focus_card_search, prints_sideways, use_details_eye,
    use_hover_tilt, use_kept_scroll, use_min_width, use_wide,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::scryfall_data::image_uris::ImageSize;
use zwipe_ui::hint::card_page as hint_copy;
use zwipe_ui::screens::card_lookup::{self, Action, Ask, Destination, Effect, Open, State, Status};
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::telemetry::vocabulary::Screen;
use zwipe_ui::toast::copy_failed;

use crate::inbound::cards::card_info::{
    CardDetailsSheet, DETAILS_DRAWER_CLASS, THROUGH_DRAWER_KEYS,
};
use crate::inbound::cards::image_preview::ImagePreview;
use crate::inbound::cards::otag::{
    OtagDescribe, OtagExamplesHost, OtagExamplesOpen, use_otag_reveals,
};
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::send_to::{SendToHost, use_send_to};
use crate::inbound::chrome::shortcuts::{CardPageKey, ShortcutsScreen, card_page_key};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::session::return_to;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;
use crate::outbound::browser;

/// `/card/<slug>`: every card with the name.
#[component]
pub fn CardNamed(slug: String, open: Option<Ask>, printing: Option<Uuid>) -> Element {
    rsx! {
        CardScreen { key: "{slug}", open: Open::Named { slug }, ask: open, printing }
    }
}

/// `/card/<slug>/<id>`: one printing.
#[component]
pub fn CardPrinting(slug: String, id: Uuid, open: Option<Ask>, printing: Option<Uuid>) -> Element {
    rsx! {
        CardScreen { key: "{id}", open: Open::Printing { slug, id }, ask: open, printing }
    }
}

/// The route a model destination opens.
fn route_of(to: Destination) -> Route {
    let ask = |send: bool| send.then_some(Ask::SendTo);
    match to {
        Destination::Named {
            slug,
            send,
            printing,
        } => Route::CardNamed {
            slug: slug.to_string(),
            open: ask(send),
            printing,
        },
        Destination::Printing {
            slug,
            id,
            send,
            printing,
        } => Route::CardPrinting {
            slug,
            id,
            open: ask(send),
            printing,
        },
        Destination::Register => Route::Register {},
    }
}

/// What one card's page scrolls with, so Back to it finds it where it was.
const CARD_SCROLLERS: [&str; 1] = [".web-card-page"];

/// The card screen's model with the handles that perform its effects. Copy, so every handler and
/// task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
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
            Effect::Replace(to) | Effect::ShowPrinting(to) => {
                navigator.replace(route_of(to));
            }
            Effect::Navigate(to) => {
                navigator.push(route_of(to));
            }
            Effect::RememberReturn(to) => return_to::remember(&route_of(to)),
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
                let copied = browser::copy_to_clipboard(&text);
                spawn(async move {
                    let told = if copied.await { done } else { copy_failed() };
                    toast::raise(toasts, &told);
                });
            }
        }
    }
}

/// The card screen for `open`, opening Send to once the card shows when `ask` says so and
/// showing `printing` of the card in its place.
#[component]
fn CardScreen(open: Open, ask: Option<Ask>, printing: Option<Uuid>) -> Element {
    telemetry::use_telemetry_screen(Screen::Card);
    let client: Signal<ZwipeClient> = use_context();
    let session: Signal<Option<Session>> = use_context();
    let navigator = use_navigator();
    let toasts = use_toast();
    let send_to = use_send_to();
    let model = use_signal(State::new);
    let mut printings_open = use_signal(|| false);
    // The face the card shows, which the image, its docked details, `v` and `i` share; a new card
    // opens on its front.
    let mut face = use_signal(|| 0usize);
    let shown_card = use_memo(move || model.read().card().cloned());
    let listed = use_memo(move || shown_card.read().is_some());
    use_kept_scroll("card scroll", &CARD_SCROLLERS, listed.into());
    let shown_id = use_memo(move || shown_card.read().as_ref().map(|c| c.scryfall_data.id));
    use_effect(move || {
        let _ = shown_id();
        face.set(0);
    });
    // The card lifted up close by `i`.
    let lifted: Signal<Option<(ScryfallData, usize)>> = use_signal(|| None);
    // The card's details: the drawer the eye opens below the wide layout; on a wide window the
    // docked panel, always shown, as on the swipe screens.
    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details);
    use_hover_tilt();
    let docked = use_wide();
    let column = use_min_width(STATS_COLUMN_PX);
    let mut hint_open = use_signal(|| false);
    // The role tags' descriptions and their example cards.
    let examples = use_otag_reveals("card");
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let signed_in = move || session.read().as_ref().is_some_and(|s| !s.is_expired());

    let driver = Driver {
        model,
        client,
        navigator,
        toasts,
        send_to,
    };
    let dispatch = move |action: Action| driver.dispatch(action);

    // Loads on mount and again whenever the route opens another card in place.
    use_effect(use_reactive!(|(open, ask, printing)| {
        dispatch(Action::Load {
            open,
            send: ask == Some(Ask::SendTo),
            signed_in: signed_in(),
            printing,
        });
    }));

    let state = model.read();
    let status = state.status();
    let card = state.card().cloned();
    let cards = state.cards().to_vec();
    let message = state.message();
    let title = state.screen_title();
    drop(state);
    // Several cards draw their own heading. One card's name heads its docked details on a wide
    // window, so the page spends no row on a title there; narrower, the header bar carries it as
    // it does a section's title, a bar the name's length holding its place until the card arrives.
    let one = matches!(status, Status::One | Status::Loading);
    let titled = status == Status::Several || (docked() && one);
    // A missing card's title names no card, so it moves to the header on a phone as a 404's does.
    let named = (docked() || !one) && status != Status::NotFound;

    let body = match (status, card) {
        (Status::One, Some(card)) => {
            let sd = card.scryfall_data.clone();
            let halves = meld_halves(&sd);
            // The panels ease in; the card's column doesn't, or its place would empty between the
            // loading page's gray card and its own.
            rsx! {
                div { class: "screen-content web-cards-swipe web-card-page card-in",
                    CardPageKeys {
                        card: shown_card,
                        face,
                        lifted,
                        on_printings: move |()| printings_open.set(true),
                        on_send_to: move |()| dispatch(Action::SendTo { signed_in: signed_in() }),
                    }
                    ImagePreview { card: lifted }
                    CardColumn {
                        class: "web-cards-swipe-main",
                        sideways: prints_sideways(&sd),
                        FlippableCardImage {
                            sd,
                            face: Some(face),
                            size: ImageSize::Large,
                            sheen: SheenMotion::Drift,
                            class: HOVER_TILT_CLASS.to_owned(),
                        }
                        if let [first, second] = halves.as_slice() {
                            p { class: "card-meld-from",
                                "Melded from "
                                {half_link(first)}
                                " and "
                                {half_link(second)}
                            }
                        }
                    }
                    if column() {
                        div { class: "web-card-stats web-swipe-stats content-enter",
                            div { class: "web-card-stats-scroll scroll-fade-y",
                                CardStatsFolds { card: card.clone(), place: StatsPlace::Column }
                            }
                        }
                    }
                    if docked() {
                        div { class: "web-swipe-details content-enter",
                            CardDetailsPanel {
                                card: card.clone(),
                                face: Some(face),
                                send_to: false,
                                page_heading: true,
                                describe_tag,
                                on_examples,
                                on_printings: move |()| printings_open.set(true),
                                body_end: (!column()).then(|| rsx! {
                                    div { class: "card-details-stats",
                                        CardStatsFolds { card: card.clone() }
                                    }
                                }),
                            }
                        }
                    }
                }
                div { class: "action-dock action-dock-right",
                    if signed_in() {
                        button {
                            class: "action-dock-btn",
                            "aria-label": "Send to",
                            "data-action": SEND_TO_ACTION,
                            onclick: move |_| dispatch(Action::SendTo { signed_in: true }),
                            DockIcon { path: SEND }
                        }
                    } else {
                        button {
                            class: "action-dock-btn",
                            "aria-label": "Create account",
                            title: "Create account",
                            onclick: move |_| dispatch(Action::CreateAccount),
                            DockIcon { path: USER_PLUS }
                        }
                    }
                    button {
                        class: "action-dock-btn",
                        "aria-label": "Share",
                        onclick: move |_| dispatch(Action::Share),
                        ShareIcon {}
                    }
                    DockEye { eye, disabled: false }
                }
                if !docked() {
                    CardDetailsSheet {
                        open: show_details,
                        card: card.clone(),
                        face: Some(face()),
                        on_face_change: move |next| face.set(next),
                        on_printings: move |()| printings_open.set(true),
                        on_examples,
                        // The eye opens it alone, so the keyboard goes into it and back.
                        focus: OpenFocus::Sheet,
                    }
                }
                PrintingSheet {
                    card,
                    open: printings_open,
                    on_save: move |picked: Card| dispatch(Action::PickPrinting(Box::new(picked))),
                    // The pick only changes the page's link.
                    mode: PrintingsMode::Pick,
                }
            }
        }
        (Status::Several, _) => rsx! {
            div { class: "screen-content content-enter web-card-list",
                CardResultsGrid { title: title.clone(), cards, on_select: move |id: Uuid| dispatch(Action::Pick(id)) }
            }
        },
        (Status::NotFound, _) => rsx! {
            // A missing page's dead end under the frame's "Card not found".
            div { class: "screen-content",
                div { class: "web-dead-end content-enter",
                    p { class: "web-dead-end-line", {message.unwrap_or(card_lookup::NOT_FOUND)} }
                }
            }
        },
        (Status::Failed, _) => rsx! {
            div { class: "screen-content",
                ScreenLoadFailed {
                    message: "Couldn't load this card",
                    on_retry: move |()| dispatch(Action::Retry),
                }
            }
        },
        (Status::One | Status::Loading, _) => rsx! {
            div { class: "screen-content web-cards-swipe web-card-page",
                CardColumn { class: "web-cards-swipe-main", CardImageGhost {} }
                if column() {
                    div { class: "web-card-stats web-swipe-stats",
                        div { class: "web-card-stats-scroll scroll-fade-y", CardStatsGhost { leads: false } }
                    }
                }
                if docked() {
                    div { class: "web-swipe-details",
                        CardDetailsPanelSkeleton {
                            body_end: (!column()).then(|| rsx! {
                                div { class: "card-details-stats",
                                    CardStatsGhost { leads: false, place: StatsPlace::Details }
                                }
                            }),
                        }
                    }
                }
            }
            CardPageDockGhost {}
        },
    };

    rsx! {
        ScreenFrame {
            title,
            titled,
            named,
            title_ghost: status == Status::Loading,
            on_hint: move |()| hint_open.set(true),
            {body}
        }
        ContentHintDialog { open: hint_open, content: hint_copy::content(signed_in(), /* eye */ !docked()) }
        OtagExamplesHost { examples }
        if signed_in() {
            SendToHost { send_to }
        }
    }
}

/// The keys of a card page showing one card, while it is mounted: `p` opens its Printings,
/// Shift+P its Send to, `/` puts the cursor in the card search, `v` turns `card` to its next
/// `face`, or on a meld half toggles its Meld, `i` lifts the face shown up close into `lifted`, and
/// Shift+H lists them. The card's own reach it through its open details drawer too.
#[component]
fn CardPageKeys(
    card: Memo<Option<Card>>,
    face: Signal<usize>,
    lifted: Signal<Option<(ScryfallData, usize)>>,
    on_printings: EventHandler<()>,
    on_send_to: EventHandler<()>,
) -> Element {
    use_offer_shortcuts(ShortcutsScreen::CardPage);
    let (mut face, mut lifted) = (face, lifted);
    let melds = try_use_context::<MeldSource>();
    use_page_keys_through(
        DETAILS_DRAWER_CLASS,
        &THROUGH_DRAWER_KEYS,
        Callback::new(move |key: String| match card_page_key(&key) {
            Some(CardPageKey::Printings) => on_printings.call(()),
            Some(CardPageKey::SendTo) => on_send_to.call(()),
            Some(CardPageKey::Search) => focus_card_search(),
            Some(CardPageKey::Flip) => {
                let next = card
                    .peek()
                    .as_ref()
                    .and_then(|c| components::next_card_face(c, *face.peek()));
                if let Some(next) = next {
                    face.set(next);
                } else if let Some(sd) = card
                    .peek()
                    .as_ref()
                    .map(|c| &c.scryfall_data)
                    .filter(|sd| sd.meld().is_some())
                {
                    MeldToggle::of(sd, melds).toggle();
                }
            }
            Some(CardPageKey::Image) => {
                let shown = card.peek().as_ref().map(|c| c.scryfall_data.clone());
                if let Some(sd) = shown {
                    lifted.set(Some((sd, *face.peek())));
                }
            }
            None => {}
        }),
    );
    rsx! {}
}

/// The two halves a melded card is made from, by name, read from its `all_parts`; empty for any
/// other card.
fn meld_halves(sd: &ScryfallData) -> Vec<String> {
    let Some(parts) = sd.all_parts.as_deref() else {
        return Vec::new();
    };
    let melded = parts
        .iter()
        .any(|part| part.component == "meld_result" && part.name == sd.name);
    if !melded {
        return Vec::new();
    }
    parts
        .iter()
        .filter(|part| part.component == "meld_part")
        .map(|part| part.name.clone())
        .collect()
}

/// A link to the card page of the meld half named `name`.
fn half_link(name: &str) -> Element {
    let Some(slug) = zwipe_core::domain::card::slug::card_slug(name) else {
        return rsx! { "{name}" };
    };
    rsx! {
        Link {
            to: Route::CardNamed { slug: slug.to_string(), open: None, printing: None },
            "{name}"
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::str::FromStr;

    use dioxus::dioxus_core::NoOpMutations;
    use dioxus::document::{Document, Eval, NoOpDocument};

    use super::*;

    /// A page that keeps the scripts it is asked to run.
    #[derive(Clone, Default)]
    struct Page(Rc<RefCell<Vec<String>>>);

    impl Document for Page {
        fn eval(&self, js: String) -> Eval {
            self.0.borrow_mut().push(js.clone());
            NoOpDocument.eval(js)
        }
    }

    #[test]
    fn every_card_key_reaches_the_page_through_its_open_details_drawer() {
        fn app() -> Element {
            let _open = components::keys::use_shortcuts_root(None);
            rsx! {
                CardPageKeys {
                    card: use_memo(|| None),
                    face: use_signal(|| 0),
                    lifted: use_signal(|| None),
                    on_printings: |()| {},
                    on_send_to: |()| {},
                }
            }
        }
        let page = Page::default();
        let document: Rc<dyn Document> = Rc::new(page.clone());
        let mut dom = VirtualDom::new(app);
        dom.provide_root_context(document);
        dom.rebuild_in_place();
        for _ in 0..4 {
            dom.process_events();
            dom.render_immediate(&mut NoOpMutations);
        }

        let scripts = page.0.borrow();
        let keys = scripts
            .iter()
            .find(|js| js.contains("__zwipePageKeys.push("))
            .unwrap();
        assert!(
            keys.contains(".bottom-sheet.show:not(.card-details-drawer)"),
            "its own details drawer lets keys by: {keys}"
        );
        for key in zwipe_ui::shortcuts::CARD_READ_KEYS {
            assert!(keys.contains(&format!("'{key}'")), "{key}: {keys}");
        }
        assert!(
            !keys.contains("'/'"),
            "the card search stays under the drawer: {keys}"
        );
    }

    fn slug(name: &str) -> zwipe_core::domain::card::slug::CardSlug {
        zwipe_core::domain::card::slug::card_slug(name).unwrap()
    }

    #[test]
    fn a_name_without_an_ask_is_a_bare_card_link() {
        let route = route_of(Destination::Named {
            slug: slug("Sol Ring"),
            send: false,
            printing: None,
        });
        // The router prints an empty query as a bare `?`, as it does for every route.
        let printed = route.to_string();
        assert_eq!(
            printed.strip_suffix('?').unwrap_or(&printed),
            "/card/sol-ring"
        );
        assert_eq!(Route::from_str("/card/sol-ring").ok(), Some(route));
    }

    #[test]
    fn an_asked_for_send_to_rides_the_link_and_reads_back() {
        let id = Uuid::new_v4();
        for (route, path) in [
            (
                route_of(Destination::Named {
                    slug: slug("Sol Ring"),
                    send: true,
                    printing: None,
                }),
                "/card/sol-ring?open=send-to".to_owned(),
            ),
            (
                route_of(Destination::Printing {
                    slug: "sol-ring".to_owned(),
                    id,
                    send: true,
                    printing: None,
                }),
                format!("/card/sol-ring/{id}?open=send-to"),
            ),
        ] {
            // The router follows a query value with `&` when another may come after it.
            let printed = route.to_string();
            assert_eq!(printed.strip_suffix('&').unwrap_or(&printed), path);
            assert_eq!(Route::from_str(&path).ok(), Some(route), "{path}");
        }
    }

    #[test]
    fn an_unknown_open_value_opens_the_card_and_asks_for_nothing() {
        for path in ["/card/sol-ring?open=nope", "/card/sol-ring?open="] {
            assert_eq!(
                Route::from_str(path).ok(),
                Some(Route::CardNamed {
                    slug: "sol-ring".to_owned(),
                    open: None,
                    printing: None
                }),
                "{path}"
            );
        }
    }

    #[test]
    fn a_picked_printing_rides_the_link_and_reads_back() {
        let id = Uuid::new_v4();
        let route = route_of(Destination::Named {
            slug: slug("Sol Ring"),
            send: false,
            printing: Some(id),
        });
        let path = format!("/card/sol-ring?printing={id}");
        assert_eq!(route.to_string(), path);
        assert_eq!(Route::from_str(&path).ok(), Some(route));
        let both = format!("/card/sol-ring?open=send-to&printing={id}");
        assert_eq!(
            Route::from_str(&both).ok(),
            Some(Route::CardNamed {
                slug: "sol-ring".to_owned(),
                open: Some(Ask::SendTo),
                printing: Some(id),
            })
        );
    }

    #[test]
    fn a_printing_that_is_no_id_opens_the_card() {
        assert_eq!(
            Route::from_str("/card/sol-ring?printing=nope").ok(),
            Some(Route::CardNamed {
                slug: "sol-ring".to_owned(),
                open: None,
                printing: None,
            })
        );
    }
}
