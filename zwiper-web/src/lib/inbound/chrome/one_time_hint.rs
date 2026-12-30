//! One-time hints: a dialog that opens by itself the first time a user
//! reaches a screen, on any device, and never again.
//!
//! Whether a user has seen one lives on the server, in the user's
//! `hints_shown` map. The dialog opens at once and the hint is recorded with
//! `mark_hint_shown` in the background; a failed record only means it may
//! open once more later. A screen's header `?` reopens it on demand without
//! recording it again. Escape or a press made on a page before its hint opens
//! sends the hint away for that visit, unrecorded, so the next one opens it.
//! The hints are zwipe-core's and their copy zwipe-ui's.

use components::hint::{ContentHintDialog, guide_for_one_time, guide_for_swipe_select};
use components::use_wide;
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
pub use zwipe_core::domain::user::models::hints::OneTimeHint;
pub use zwipe_ui::hint::one_time::deck_page_hint;
use zwipe_ui::hint::{SwipeSelectMode, one_time};
use zwipe_ui::screens::add_cards::Source;

use crate::inbound::chrome::trail;
use crate::inbound::session::ensure_fresh::ensure_fresh;
use crate::outbound::session_store::SessionStore;

/// Opens the returned signal at mount, once per account, and records the
/// hint. For a hint gated on something that loads later, call
/// [`open_and_record_hint`] once the gate first passes instead.
pub fn use_one_time_hint(hint: OneTimeHint) -> Signal<bool> {
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let open = use_signal(|| false);
    use_hook(move || open_and_record_hint(hint, session, client, open));
    open
}

/// Whether the signed-in user has seen `hint`; with no one signed in, none is left to show.
pub fn has_seen(session: Signal<Option<Session>>, hint: OneTimeHint) -> bool {
    session
        .peek()
        .as_ref()
        .is_none_or(|s| s.user.has_seen_hint(hint.key()))
}

/// Whether `hint` is a page's own, opened as the page comes up. The others open from a press on
/// the page (a drawer, a setting), which is no sign the user wants them gone.
fn opens_with_page(hint: OneTimeHint) -> bool {
    match hint {
        OneTimeHint::FirstLogin
        | OneTimeHint::Profile
        | OneTimeHint::Config
        | OneTimeHint::DeckList
        | OneTimeHint::CreateDeck
        | OneTimeHint::EditDeck
        | OneTimeHint::FirstDeck
        | OneTimeHint::DeckCards
        | OneTimeHint::AddDeckCards
        | OneTimeHint::RemoveDeckCards
        | OneTimeHint::SuggestedCommanders
        | OneTimeHint::Activity
        | OneTimeHint::Commanders
        | OneTimeHint::SetList => true,
        OneTimeHint::UniversesBeyondExceptions
        | OneTimeHint::Filter
        | OneTimeHint::Import
        | OneTimeHint::Export
        | OneTimeHint::OracleTagDictionary
        | OneTimeHint::OtagExamples
        | OneTimeHint::CommanderMaybeboard
        | OneTimeHint::SwipeSelect => false,
    }
}

/// Follows Escape and presses for the whole window, so [`open_and_record_hint`] knows of one made
/// before a page's hint is there to take it. Call once, at the app root.
#[cfg(target_arch = "wasm32")]
pub fn follow_presses() {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    let Some(window) = web_sys::window() else {
        return;
    };
    let listener = Closure::<dyn Fn(web_sys::Event)>::new(|event: web_sys::Event| {
        match event.dyn_ref::<web_sys::KeyboardEvent>() {
            // A key held since the page before repeats here.
            Some(key) if key.key() == "Escape" && !key.repeat() => trail::escape_pressed(),
            Some(_) => {}
            None if event.type_() == "pointerdown" => trail::press_began(),
            None => trail::press_landed(),
        }
    });
    for event in ["keydown", "pointerdown", "click"] {
        // In the capture phase, so a control that keeps its press to itself is heard too.
        if let Err(e) = window.add_event_listener_with_callback_and_bool(
            event,
            listener.as_ref().unchecked_ref(),
            true,
        ) {
            tracing::warn!("hints can't follow {event}: {e:?}");
        }
    }
    listener.forget();
}

/// Off the browser there is no window to follow.
#[cfg(not(target_arch = "wasm32"))]
pub fn follow_presses() {}

/// Opens `open` and records `hint` as shown, unless there is no session, the user has seen it, or
/// it is a page's own and the user has already pressed Escape or the page since it came up: that
/// one isn't recorded, so it waits for the next visit. A caller with a gate guards it to run once.
pub fn open_and_record_hint(
    hint: OneTimeHint,
    mut session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    mut open: Signal<bool>,
) {
    let key = hint.key();
    if has_seen(session, hint) || (opens_with_page(hint) && trail::page_dismissed()) {
        return;
    }
    open.set(true);
    spawn(async move {
        let Ok(current) = ensure_fresh(session, client).await else {
            return;
        };
        let http = client.peek().clone();
        match http.mark_hint_shown(key, &current).await {
            Ok(user) => {
                let latest = session.peek().clone();
                if let Some(mut latest) = latest {
                    latest.user = user;
                    SessionStore::browser().infallible_save(&latest);
                    session.set(Some(latest));
                }
            }
            Err(e) => tracing::warn!("failed to record hint {key}: {e}"),
        }
    });
}

/// The dialog for every one-time hint but [`OneTimeHint::SwipeSelect`],
/// whose copy changes with its overlay: see [`SwipeSelectHint`].
#[component]
pub fn OneTimeHintDialog(hint: OneTimeHint, open: Signal<bool>) -> Element {
    // The session's account says whether its email is verified, which Home's welcome reads.
    let session: Signal<Option<Session>> = use_context();
    let verified = session
        .read()
        .as_ref()
        .is_some_and(|s| s.user.email_verified_at.is_some());
    let Some(content) = one_time::content_for_user(hint, verified) else {
        return rsx! {};
    };
    rsx! {
        ContentHintDialog { open, content, actions: guide_for_one_time(hint) }
    }
}

/// The first-deck hint for the deck page's layout: the wide page's dock or
/// the narrow stack's Profile card and `Cards` pill.
#[component]
pub fn FirstDeckHintDialog(open: Signal<bool>, wide: bool) -> Element {
    rsx! {
        ContentHintDialog {
            open,
            content: one_time::first_deck(one_time::DeckLayout::at(wide)),
            actions: guide_for_one_time(OneTimeHint::FirstDeck),
        }
    }
}

/// The Decks hint for where Create lives: the Create deck button beside the title while the page
/// draws it (`title_on_page`), the dock's `+` otherwise. It names the Tags chip while `tags` shows it.
#[component]
pub fn DeckListHintDialog(
    open: Signal<bool>,
    title_on_page: bool,
    tags: one_time::TagsChip,
) -> Element {
    let layout = one_time::DeckLayout::at(title_on_page);
    rsx! {
        ContentHintDialog {
            open,
            content: one_time::deck_list_with(layout, tags),
            actions: guide_for_one_time(OneTimeHint::DeckList),
        }
    }
}

/// The Add swipe hint for the pile `source` deals and the window: the narrow screen's dock holds
/// the eye and the Deck button, which shows `deck`, and the wide page shows the details and the deck
/// beside the card. It explains Synergy while `synergy` has the button.
#[component]
pub fn AddCardsHintDialog(
    open: Signal<bool>,
    source: Source,
    deck: one_time::DeckButton,
    synergy: one_time::SynergyButton,
) -> Element {
    let layout = one_time::DeckLayout::at(use_wide()());
    rsx! {
        ContentHintDialog {
            open,
            content: one_time::add_for_dock(source, layout, deck, synergy),
            actions: guide_for_one_time(OneTimeHint::AddDeckCards),
        }
    }
}

/// The `swipe_select` hint for the overlay's `mode`.
#[component]
pub fn SwipeSelectHint(open: Signal<bool>, mode: SwipeSelectMode) -> Element {
    let layout = one_time::DeckLayout::at(use_wide()());
    rsx! {
        ContentHintDialog {
            open,
            content: one_time::swipe_select(mode, layout),
            actions: guide_for_swipe_select(mode),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use dioxus::history::{History, MemoryHistory};
    use reqwest::Url;

    use super::*;
    use crate::inbound::chrome::trail::TrailHistory;
    use crate::test_fixtures::session;

    /// Offers `hint` on the page on screen, as a page does once its list is in, and says whether
    /// it opened.
    fn opens(hint: OneTimeHint) -> bool {
        #[component]
        fn Offer(hint: OneTimeHint) -> Element {
            let session = use_context_provider(|| Signal::new(Some(session())));
            let client = use_context_provider(|| {
                Signal::new(ZwipeClient::new(Url::parse("http://127.0.0.1:9").unwrap()))
            });
            let open = use_signal(|| false);
            use_hook(move || open_and_record_hint(hint, session, client, open));
            rsx! { "{open}" }
        }
        let mut dom = VirtualDom::new_with_props(Offer, OfferProps { hint });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom) == "true"
    }

    /// QW488: Escape, or a press beside it, made before a page's hint showed didn't stop it.
    #[test]
    fn escape_or_a_press_before_a_pages_hint_opens_keeps_it_for_the_next_visit() {
        let history = TrailHistory::new(Rc::new(MemoryHistory::with_initial_path("/")));
        let press = || {
            trail::press_began();
            trail::press_landed();
        };
        // Home's own presses, the one on the nav's Decks last.
        trail::escape_pressed();
        press();
        history.push("/decks".to_owned());
        assert!(opens(OneTimeHint::DeckList), "none was made on Decks");
        let dismissals: [fn(); 2] = [trail::escape_pressed, press];
        for dismiss in dismissals {
            history.push("/".to_owned());
            history.push("/decks".to_owned());
            dismiss();
            assert!(!opens(OneTimeHint::DeckList), "sent away");
            assert!(opens(OneTimeHint::Filter), "its press asked for it");
        }
        history.push("/".to_owned());
        history.push("/decks".to_owned());
        assert!(opens(OneTimeHint::DeckList), "the next visit");
    }

    #[test]
    fn a_press_begun_on_the_page_before_never_stops_a_hint() {
        let history = TrailHistory::new(Rc::new(MemoryHistory::with_initial_path("/")));
        trail::press_began();
        history.push("/decks".to_owned());
        trail::press_landed();
        assert!(opens(OneTimeHint::DeckList));
    }

    #[test]
    fn a_deck_visit_opens_one_hint_and_the_other_waits_for_the_next() {
        let mut shown = Vec::new();
        while let Some(hint) = deck_page_hint(true, |hint| shown.contains(&hint)) {
            shown.push(hint);
        }
        assert_eq!(
            shown,
            [OneTimeHint::DeckCards, OneTimeHint::FirstDeck],
            "one a visit, then none"
        );
    }

    #[test]
    fn a_deck_with_no_cards_keeps_the_cards_hint_for_later() {
        assert_eq!(
            deck_page_hint(false, |_| false),
            Some(OneTimeHint::FirstDeck)
        );
        assert_eq!(
            deck_page_hint(false, |hint| hint == OneTimeHint::FirstDeck),
            None
        );
    }
}
