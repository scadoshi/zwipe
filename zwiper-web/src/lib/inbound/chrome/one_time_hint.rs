//! One-time hints: a dialog that opens by itself the first time a user
//! reaches a screen, on any device, and never again.
//!
//! Whether a user has seen one lives on the server, in the user's
//! `hints_shown` map. The dialog opens at once and the hint is recorded with
//! `mark_hint_shown` in the background; a failed record only means it may
//! open once more later. A screen's header `?` reopens it on demand without
//! recording it again. The hints are zwipe-core's and their copy zwipe-ui's.

use components::hint::{ContentHintDialog, guide_for_one_time, guide_for_swipe_select};
use components::use_wide;
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
pub use zwipe_core::domain::user::models::hints::OneTimeHint;
use zwipe_ui::hint::{SwipeSelectMode, one_time};
use zwipe_ui::screens::add_cards::Source;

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

/// The one hint a visit to a deck's page opens once its deck is in: the cards' while the deck
/// `has_cards`, else the page's own welcome, each only if the user hasn't `seen` it. The other
/// waits for the next visit, so two never open at once.
pub fn deck_page_hint(has_cards: bool, seen: impl Fn(OneTimeHint) -> bool) -> Option<OneTimeHint> {
    let cards = has_cards.then_some(OneTimeHint::DeckCards);
    cards
        .into_iter()
        .chain([OneTimeHint::FirstDeck])
        .find(|hint| !seen(*hint))
}

/// Opens `open` and records `hint` as shown, unless there is no session or
/// the user has seen it. A caller with a gate guards it to run once.
pub fn open_and_record_hint(
    hint: OneTimeHint,
    mut session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    mut open: Signal<bool>,
) {
    let key = hint.key();
    if has_seen(session, hint) {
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
    use super::*;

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
