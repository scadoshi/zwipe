//! The deck view, the deck page both sites share (`page`). On a wide window
//! its name and facts run across the top, over the featured cards and the
//! cards as bands beside a side column of the stats and
//! Warnings, with Share, Buy, Clone, Import, Export, Clear skips and Delete
//! in the head's more options menu. Below the deck page's side column breakpoint it is the app's: the
//! deck opens on its cards, a layer over its Profile, and a switch under the
//! head moves to the Profile (`?view=profile`) and back. A deck the server
//! doesn't have is the deck dead end (`DeckMissing`).

pub mod body;
pub(crate) mod cards_layer;
pub mod dialogs;
pub mod page;
pub(crate) mod profile;
pub mod sections;

use std::iter;

use components::icons::EditIcon;
use components::{
    KnownDeck, ScreenLoadFailed, TOAST_NORMAL, TOAST_QUICK, spawn_deck_write, use_back_online,
    use_mounted, use_overlay_wait,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::{DeckEntry, DeckProfile};
use zwipe_core::http::contracts::deck_card::HttpPatchDeckCard;
use zwipe_ui::deck::form::Slot;
use zwipe_ui::deck::view::DeckView;
use zwipe_ui::screens::deck_cards::{self, LOAD_FAILED};
use zwipe_ui::screens::deck_view::{EDIT, delete_body};
use zwipe_ui::stores::undo::UndoAction;
use zwipe_ui::telemetry::vocabulary::{DeckScreen, Screen, component};
use zwipe_ui::write_repeat::{Unconfirmed, Verdict, WriteKey};

use self::cards_layer::use_view_route;
use self::dialogs::{DeckDialogsHost, use_deck_dialogs};
use self::page::DeckWidePage;
use self::sections::WarningFixes;
use crate::inbound::card_stores::CardStores;
use crate::inbound::cards::card_row::{CardOverlaysHost, use_card_overlays};
use crate::inbound::cards::otag::{OtagExamplesHost, use_otag_reveals};
use crate::inbound::chrome::authed::{answer_of, use_authed};
use crate::inbound::chrome::media::{DECK_SIDE_PX, use_min_width};
use crate::inbound::chrome::one_time_hint::FirstDeckHintDialog;
use crate::inbound::router::Route;
use crate::inbound::screens::not_found::{DeckMissing, deck_missing};
use crate::inbound::shell::{DeckOpener, ScreenFrame, nav};
use crate::inbound::{remembered, telemetry};
use crate::outbound::timer;

/// The screen's title, in the tab and over the content.
const TITLE: &str = "Deck";

/// The deck view for `deck_id`, mounted afresh for each deck, so a deck that
/// opens another (a clone) or the browser's back and forward between two
/// decks never shows one deck's state under the other's address.
#[component]
pub fn ViewDeck(deck_id: Uuid, view: Option<DeckView>) -> Element {
    // A key takes effect only among a list's items, so the body renders as a
    // list of one.
    rsx! {
        for deck_id in iter::once(deck_id) {
            DeckViewScreen { key: "{deck_id}", deck_id, view }
        }
    }
}

/// Which failures of the profile's load the page says itself: any while it has nothing to show, and
/// with a deck already `shown` only that the server no longer has it.
fn said_on_page(shown: bool) -> fn(&ClientError) -> bool {
    if shown { deck_missing } else { |_| true }
}

/// The deck view's body for one deck.
#[component]
fn DeckViewScreen(deck_id: Uuid, view: Option<DeckView>) -> Element {
    telemetry::use_telemetry_screen(Screen::Deck(DeckScreen::View));
    let navigator = use_navigator();
    let on_view = use_view_route(move |view| Route::ViewDeck { deck_id, view });
    // The back arrow over the Cards layer leaves the deck, as the page's own does.
    let opener: DeckOpener = use_context();
    let on_leave = use_callback(move |()| nav::back_or(navigator, opener.back_from(deck_id)));
    let side_fits = use_min_width(DECK_SIDE_PX);
    let client: Signal<ZwipeClient> = use_context();
    let session: Signal<Option<Session>> = use_context();
    let authed = use_authed();
    let toast = use_toast();
    // A fix lands even after the page goes; what it then changes here waits on this.
    let mounted = use_mounted();
    let usage = telemetry::use_usage();
    // The session's writes whose answer was lost, so the warnings' Remove reads a repeat as done.
    let unconfirmed: Option<Signal<Unconfirmed>> = try_use_context();
    // The page opens it, on a visit that has no hint about the cards to show.
    let hint_open = use_signal(|| false);
    let on_hint = use_callback(move |()| {
        let mut hint_open = hint_open;
        hint_open.set(true);
    });
    let dialogs = use_deck_dialogs();
    // The Cards over the Profile take a place on the overlay stack too; on a wide window the page
    // shows both and has no such layer.
    let cards_over = !side_fits() && DeckView::of_route(view) == DeckView::Cards;
    let overlay_wait = use_overlay_wait(usize::from(cards_over));
    let examples = use_otag_reveals("deck-view");
    let overlays = use_card_overlays();
    let mut currency = use_signal(|| PriceCurrency::Usd);
    // The currency Budget opened on, once the deck is in; a pick away from it is kept for the session.
    let mut opened: Signal<Option<PriceCurrency>> = use_signal(|| None);
    let share_token: Signal<Option<Uuid>> = use_signal(|| None);
    let mut seeded_for: Signal<Option<Uuid>> = use_signal(|| None);
    let mut commander: Signal<Option<Card>> = use_signal(|| None);
    // Counts the warning fixes that have landed, so the wide page reloads
    // its own copy of the deck after each.
    let mut fixed = use_signal(|| 0u32);

    // The profile was read ahead of a save still out.
    let mut owed = use_signal(|| false);
    // The last profile that loaded, which a reload that fails leaves on screen.
    let mut last_profile: Signal<Option<DeckProfile>> = use_signal(|| None);
    let mut profile: Resource<Result<DeckProfile, ClientError>> =
        use_resource(use_reactive!(|deck_id| async move {
            let mut share_token = share_token;
            components::writes_settled(deck_id, timer::sleep(components::SETTLE_WAIT)).await;
            let said = said_on_page(last_profile.peek().is_some());
            // Asked before the request, so a save that lands during the read still counts.
            let early = components::writes_out(deck_id);
            let before = *share_token.peek();
            let read = authed
                .try_run_on_page("load_deck", said, |c, s| async move {
                    c.fetch_deck_profile(deck_id, &s).await
                })
                .await;
            // A link made or removed during the read is newer than the reply.
            if let Ok(loaded) = &read
                && *share_token.peek() == before
            {
                share_token.set(loaded.share_token);
            }
            if early && read.is_ok() {
                owed.set(true);
            }
            read
        }));
    // Read again once that save is in, so a link it removed or a commander it cleared goes.
    use_effect(move || {
        if !owed() {
            return;
        }
        owed.set(false);
        spawn(components::once_settled(deck_id, mounted, move || {
            profile.restart();
        }));
    });
    let CardStores { undo, .. } = use_context();
    // The deck's rows as the page's editor holds them, its edits since the fetch included,
    // which the page keeps current: the fixes read a card's row from it before they change it.
    let rows: Signal<Vec<DeckEntry>> = use_signal(Vec::new);

    // The profile landed but the deck's own fetch, the page's, failed.
    let mut cards_failed = use_signal(|| false);

    // Tries a failed load again, from Retry or the connection coming back. The page mounts
    // afresh once `cards_failed` clears, and fetches the deck as it does.
    let retry = use_callback(move |()| {
        if *cards_failed.peek() {
            cards_failed.set(false);
        }
        if matches!(&*profile.peek(), Some(Err(_))) {
            profile.restart();
        }
    });
    use_back_online(retry);

    // Once per deck: the currency chips start on this session's pick, else the
    // target's currency, and the commander card is fetched for its name.
    use_effect(move || {
        let Some(Ok(loaded)) = &*profile.read() else {
            return;
        };
        last_profile.set(Some(loaded.clone()));
        components::known_decks::learn([loaded]);
        if *seeded_for.peek() == Some(loaded.id) {
            return;
        }
        seeded_for.set(Some(loaded.id));
        let own = loaded
            .price_target_currency
            .unwrap_or_else(|| *currency.peek());
        let open = remembered::budget_opening(&remembered::budget_slot(loaded.id), own);
        opened.set(Some(open));
        currency.set(open);
        commander.set(None);
        if let Some(id) = loaded.commander_id {
            spawn(async move {
                let http = client.peek().clone();
                match http.fetch_card(id).await {
                    Ok(card) => commander.set(Some(card)),
                    Err(e) => {
                        tracing::warn!("load_commander failed: {e}");
                        toast.error(
                            components::carry_title(&e.to_user_message()),
                            ToastOptions::default().duration(TOAST_NORMAL),
                        );
                    }
                }
            });
        }
    });

    use_effect(move || {
        let picked = currency();
        if let Some(opened) = *opened.peek() {
            remembered::keep_budget_pick(&remembered::budget_slot(deck_id), opened, picked);
        }
    });

    let fixes = WarningFixes {
        fix_quantity: use_callback(move |(card, quantity): (Uuid, i32)| {
            let request = HttpPatchDeckCard::new(Some(quantity), None);
            // What the fix changes, for the deck's undo log, which Cards' Undo walks.
            let before = rows
                .peek()
                .iter()
                .find(|e| e.deck_card.scryfall_data_id == card)
                .map(|e| (e.card.scryfall_data.name.clone(), *e.deck_card.quantity));
            spawn_deck_write(deck_id, card, async move {
                if authed
                    .run("update_card_quantity", |c, s| async move {
                        c.update_deck_card(deck_id, card, &request, &s).await
                    })
                    .await
                    .is_some()
                {
                    if let Some((card_name, baseline)) = before {
                        let mut undo = undo;
                        undo.write().push(
                            deck_id,
                            UndoAction::QuantityChanged {
                                card_id: card,
                                card_name,
                                net: quantity.saturating_sub(baseline),
                                baseline,
                            },
                        );
                    }
                    toast.info(
                        format!("Quantity set to {quantity}"),
                        ToastOptions::default().duration(TOAST_QUICK),
                    );
                    if mounted.get() {
                        // The reload can take a warning away, so the page settles around it.
                        components::settle::watch();
                        fixed.with_mut(|n| *n = n.wrapping_add(1));
                    }
                }
            });
        }),
        clear_commander: use_callback(move |()| {
            let request = Slot::Commander.update_request(None);
            spawn_deck_write(deck_id, deck_id, async move {
                let cleared = authed
                    .run("remove_commander", |c, s| async move {
                        c.update_deck_profile(deck_id, &request, &s).await
                    })
                    .await;
                let Some(cleared) = cleared else {
                    return;
                };
                let label = Slot::Commander.label(cleared.format);
                toast.info(
                    format!("{label} cleared"),
                    ToastOptions::default().duration(TOAST_QUICK),
                );
                if !mounted.get() {
                    return;
                }
                commander.set(None);
                components::settle::watch();
                profile.restart();
                fixed.with_mut(|n| *n = n.wrapping_add(1));
            });
        }),
        // As in the app, straight to the client: a missing session reads
        // `Session expired`.
        remove: use_callback(move |card: Uuid| {
            // The row as it stands, for the deck's undo log, which Cards' Undo walks.
            let undone = UndoAction::removal(&rows.peek(), card);
            spawn_deck_write(deck_id, card, async move {
                let current = session.peek().clone();
                let result = match current {
                    Some(current) => {
                        let http = client.peek().clone();
                        http.delete_deck_card(deck_id, card, &current).await
                    }
                    None => Err(ClientError::Unauthorized("Session expired".to_owned())),
                };
                // A lost earlier try that removed it reads as removed.
                let landed = unconfirmed.is_some_and(|mut unconfirmed| {
                    unconfirmed
                        .write()
                        .settle(WriteKey::remove_card(deck_id, card), answer_of(&result))
                        == Verdict::LandedEarlier
                });
                let result = if landed { Ok(()) } else { result };
                match result {
                    Ok(()) => {
                        if let Some(undone) = undone {
                            let mut undo = undo;
                            undo.write().push(deck_id, undone);
                        }
                        toast.info(
                            "Card removed".to_string(),
                            ToastOptions::default().duration(TOAST_QUICK),
                        );
                        if mounted.get() {
                            components::settle::watch();
                            fixed.with_mut(|n| *n = n.wrapping_add(1));
                        }
                    }
                    Err(e) => {
                        tracing::warn!("remove_flagged_card failed: {e}");
                        usage.peek().report_error(
                            telemetry::screen_name(),
                            component::DECK_WARNINGS,
                            "remove_flagged_card",
                            &telemetry::failure(&e),
                        );
                        toast.error(
                            components::carry_title(&e.to_user_message()),
                            ToastOptions::default().duration(TOAST_NORMAL),
                        );
                    }
                }
            });
        }),
    };

    let loaded_profile: Option<Result<DeckProfile, ()>> =
        profile.read().as_ref().map(|r| match r {
            Ok(loaded) => Ok(loaded.clone()),
            Err(_) => last_profile.read().clone().ok_or(()),
        });
    let failed = cards_failed() || matches!(loaded_profile, Some(Err(())));
    // Clone and Share wait for the deck: Clone's name and Share's link come from its profile.
    let profile_loaded = matches!(loaded_profile, Some(Ok(_)));
    // What a list or an earlier visit read of the deck shapes the page until the deck is in.
    let user = session.peek().as_ref().map(|s| s.user.id);
    let known = components::known_decks::known(deck_id, user);
    let holds_featured = known.as_ref().map_or_else(
        || deck_cards::holds_featured(loaded_profile.as_ref().and_then(|r| r.as_ref().ok()), None),
        KnownDeck::holds_featured,
    );
    let clone_name = loaded_profile
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map_or_default(|p| zwipe_ui::deck::view::clone_name(&p.name));
    let deck_name = loaded_profile
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map_or_default(|p| p.name.to_string());
    let delete_body = delete_body(
        loaded_profile
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .map(|p| &*p.name),
    );

    // The deck's name names the page in the tab and over the content, once
    // the profile has loaded.
    let deck_title = loaded_profile
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map_or_else(|| TITLE.to_owned(), |p| p.name.to_string());

    // A deck the server doesn't have is a dead end with a way on to Decks.
    if matches!(&*profile.read(), Some(Err(ClientError::NotFound(_)))) {
        return rsx! {
            DeckMissing {}
        };
    }

    rsx! {
        ScreenFrame {
            title: deck_title,
            on_hint,
            // The deck's head names it in its own h1, and its ghost holds that place while the
            // deck loads; only a failed load shows the screen's title.
            titled: !failed,
            named: true,
            div { class: "screen-content",
                if failed {
                    ScreenLoadFailed { message: LOAD_FAILED, on_retry: retry }
                } else {
                        DeckWidePage {
                            deck_id,
                            currency,
                            fixes,
                            fixed,
                            rows,
                            cards_failed,
                            welcome_open: hint_open,
                            dialogs,
                            deck_view: DeckView::of_route(view),
                            profile_loaded,
                            holds_featured,
                            known,
                            on_view,
                            on_leave,
                            // The deck's own action; Share, Buy and Clone are in the head's menu.
                            profile_dock: rsx! {
                                button {
                                    class: "action-dock-btn",
                                    "aria-label": EDIT,
                                    onclick: move |_| {
                                        navigator.push(Route::EditDeck { deck_id });
                                    },
                                    EditIcon {}
                                }
                            },
                        }
                }
            }
        }
        DeckDialogsHost {
            deck_id,
            dialogs,
            overlay_wait,
            share_token,
            deck_name,
            clone_name,
            delete_body,
        }
        FirstDeckHintDialog { open: hint_open, wide: side_fits() }
        CardOverlaysHost { overlays }
        OtagExamplesHost { examples }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_says_a_first_load_s_failure_and_a_gone_deck_but_not_a_refused_refresh() {
        let refused = ClientError::InternalServerError(String::new());
        let gone = ClientError::NotFound("deck not found".to_owned());
        assert!(said_on_page(false)(&refused));
        assert!(said_on_page(false)(&gone));
        assert!(!said_on_page(true)(&refused), "the old deck is still up");
        assert!(said_on_page(true)(&gone), "Deck not found takes the page");
    }
}
