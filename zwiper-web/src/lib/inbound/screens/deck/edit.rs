//! Edit deck: the deck form filled from the saved deck, with Save as the
//! dock's checkmark only while something differs from it. Only the changed
//! fields are sent.

use components::TOAST_NORMAL;
use components::icons::{CHECK, DockIcon};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::deck::Deck;
use zwipe_ui::deck::form::Slot;
use zwipe_ui::screens::deck_form;
use zwipe_ui::telemetry::vocabulary::{DeckScreen, Screen};

use super::form::fields::DeckFields;
use super::form::overlays::DeckFormOverlays;
use super::form::pickers::use_pickers_cover;
use super::form::{DECK_LEAVE, use_deck_form};
use super::skeletons::EditDeckSkeleton;
use crate::domain;
use crate::domain::deck::{FormStart, FormValues};
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::leave_guard::use_leave_guard;
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::chrome::shortcuts::ShortcutsScreen;
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::router::Route;
use crate::inbound::shell::{ScreenFrame, nav};
use crate::inbound::telemetry;

/// The Edit deck screen for `deck_id`.
#[component]
pub fn EditDeck(deck_id: Uuid) -> Element {
    telemetry::use_telemetry_screen(Screen::Deck(DeckScreen::Edit));
    let navigator = use_navigator();
    let client: Signal<ZwipeClient> = use_context();
    let authed = use_authed();
    let toast = use_toast();
    let hint_open = use_one_time_hint(OneTimeHint::EditDeck);
    use_offer_shortcuts(ShortcutsScreen::EditDeck);
    let form = use_deck_form();
    let mut original: Signal<FormValues> = use_signal(FormValues::default);
    let mut saving = use_signal(|| false);
    // The command-zone cards still on their way, once the deck is in.
    let mut cards_out: Signal<Option<usize>> = use_signal(|| None);

    let deck: Resource<Result<Deck, ClientError>> = use_resource(move || async move {
        authed
            .try_run("load_deck", |c, s| async move {
                c.fetch_deck(deck_id, &s).await
            })
            .await
    });

    // The profile fills the form at once; each command-zone card fills its
    // slot, and its original, as it arrives, in any order. The form draws
    // once every card has answered, so a saved commander never shows empty.
    use_effect(move || {
        let Some(Ok(loaded)) = &*deck.read() else {
            return;
        };
        let profile = loaded.deck_profile.clone();
        form.fill(&profile);
        original.set(FormValues::saved(&profile));
        let slots = [
            (Slot::Commander, profile.commander_id),
            (Slot::Partner, profile.partner_commander_id),
            (Slot::Background, profile.background_id),
            (Slot::SignatureSpell, profile.signature_spell_id),
        ];
        let ids: Vec<(Slot, Uuid)> = slots
            .into_iter()
            .filter_map(|(slot, id)| id.map(|id| (slot, id)))
            .collect();
        cards_out.set(Some(ids.len()));
        for (slot, id) in ids {
            spawn(async move {
                let http = client.peek().clone();
                match http.fetch_card(id).await {
                    Ok(card) => {
                        let mut held = original.write();
                        match slot {
                            Slot::Commander => held.commander = Some(id),
                            Slot::Partner => held.partner = Some(id),
                            Slot::Background => held.background = Some(id),
                            Slot::SignatureSpell => held.signature_spell = Some(id),
                        }
                        drop(held);
                        form.slot(slot).pick(card);
                    }
                    Err(e) => {
                        tracing::warn!("load {slot:?} failed: {e}");
                        toast.error(
                            components::carry_title(&e.to_user_message()),
                            ToastOptions::default().duration(TOAST_NORMAL),
                        );
                    }
                }
                cards_out.with_mut(|out| *out = out.map(|n| n.saturating_sub(1)));
            });
        }
    });

    // Save shows, and leaving asks first, while the form differs from the
    // deck as loaded.
    let changed = use_memo(move || {
        domain::deck::has_unsaved_changes(FormStart::Saved(&original()), &form.values())
    });
    let guard = use_leave_guard(changed, DECK_LEAVE);
    let has_changes = changed();

    let submit = use_callback(move |(): ()| {
        if *saving.peek() || deck.peek().as_ref().is_none_or(Result::is_err) {
            return;
        }
        if let Some(message) = deck_form::name_error(&form.name.peek()) {
            let mut error = form.name_error;
            error.set(Some(message));
            return;
        }
        let Some(request) = domain::deck::update_request(&original.peek(), &form.values()) else {
            toast.error(
                deck_form::NO_CHANGES.to_owned(),
                ToastOptions::default().duration(TOAST_NORMAL),
            );
            return;
        };
        saving.set(true);
        spawn(async move {
            // A taken name shows on the name field instead of as a toast.
            let saved = authed
                .try_run_name_field("save_profile", |c, s| async move {
                    c.update_deck_profile(deck_id, &request, &s).await
                })
                .await;
            saving.set(false);
            if saved.as_ref().is_err_and(ClientError::is_deck_name_taken) {
                let mut error = form.name_error;
                error.set(Some(deck_form::NAME_TAKEN.to_owned()));
            }
            if saved.is_ok() {
                guard.release();
                nav::back_or(
                    navigator,
                    Route::ViewDeck {
                        deck_id,
                        view: None,
                    },
                );
            }
        });
    });

    let state = match &*deck.read() {
        Some(Ok(_)) if cards_out() == Some(0) => Some(true),
        Some(Err(_)) => Some(false),
        Some(Ok(_)) | None => None,
    };
    // A phone's open picker is a screen over the form.
    let pickers_cover = use_pickers_cover(&form);
    rsx! {
        ScreenFrame {
            title: "Edit deck",
            covered: pickers_cover,
            on_hint: move |()| {
                let mut hint_open = hint_open;
                hint_open.set(true);
            },
            div { class: "screen-content content-enter",
                match state {
                    Some(true) => rsx! {
                        DeckFields { form, on_submit: move |()| submit.call(()) }
                    },
                    Some(false) => rsx! {
                        p { class: "text-muted", "Couldn't load deck" }
                    },
                    None => rsx! {
                        EditDeckSkeleton {}
                    },
                }
            }
            // Save as the action dock's checkmark, pinned bottom right, while
            // there is something to save; dimmed while the save is out or
            // the name's error line shows.
            if has_changes {
                div { class: "action-dock action-dock-right",
                    button {
                        class: "action-dock-btn",
                        "aria-label": if saving() { "Saving…" } else { "Save changes" },
                        disabled: saving() || (form.name_error)().is_some(),
                        onclick: move |_| submit.call(()),
                        DockIcon { path: CHECK }
                    }
                }
            }
        }
        DeckFormOverlays { form }
        OneTimeHintDialog { hint: OneTimeHint::EditDeck, open: hint_open }
    }
}
