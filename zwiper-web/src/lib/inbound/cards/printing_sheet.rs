//! The printing sheet: components' sheet over the session's printings fetch, with the web's toasts.

use std::collections::HashMap;

use components::{
    PRINTING_SHEET_BODY, PickedCopy, PrintingSheet as SharedPrintingSheet, PrintingsFetch,
    PrintingsSource, TOAST_QUICK,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_ui::card::finish::Finish;
use zwipe_ui::screens::printing_sheet::{PrintingsMode, UNCHANGED};
use zwipe_ui::telemetry::vocabulary::component;

use crate::inbound::cards::image_preview::ImagePreview;
use crate::inbound::chrome::authed::use_authed;

/// The printings of `card`, opening on the one shown, fetched for the signed-in session. `mode`
/// says what a pick does there ([`PrintingsMode`]). In [`PrintingsMode::View`] the sheet only
/// browses: no Save, Enter does nothing, nothing toasts, and any handler is ignored. Otherwise
/// Save or Enter hands `on_save` the showing printing; in [`PrintingsMode::Pick`] it toasts the
/// mode's word, and in [`PrintingsMode::Save`] the host toasts once its write lands. Leaving with
/// a different printing showing toasts `Printing unchanged`. The printings open on `face`, the face
/// `card`'s row shows, or without one on the face its details drawer handed over. With an
/// `on_save_copy` in place of `on_save` it picks a deck entry's copy, with the finishes too,
/// opening on `finish`.
#[component]
pub fn PrintingSheet(
    card: Card,
    open: Signal<bool>,
    #[props(default)] on_save: Option<EventHandler<Card>>,
    #[props(default)] on_save_copy: Option<EventHandler<PickedCopy>>,
    #[props(default)] finish: Option<CardFinish>,
    mode: PrintingsMode,
    #[props(default)] face: Option<usize>,
) -> Element {
    use_printings_source();
    let toast = use_toast();
    let confirms = mode.confirms();
    let saved = mode.toasts_on_press();
    let on_save = on_save
        .filter(|_| confirms)
        .map(|on_save| toasting(on_save, toast, saved));
    let on_save_copy = on_save_copy
        .filter(|_| confirms)
        .map(|on_save_copy| toasting(on_save_copy, toast, saved));
    let on_unchanged = toasting(EventHandler::new(|()| {}), toast, Some(UNCHANGED));
    // The printing in view lifted up close from the sheet's Image button or `i`; the sheet stays
    // on it, and takes the keys again once the card is down.
    let mut lifted: Signal<Option<(ScryfallData, usize)>> = use_signal(|| None);
    let mut lifted_finish: Signal<Option<Finish>> = use_signal(|| None);
    rsx! {
        SharedPrintingSheet {
            card,
            open,
            on_save,
            on_save_copy,
            finish,
            on_unchanged,
            face,
            on_image: move |(sd, face, finish): (ScryfallData, usize, Option<Finish>)| {
                lifted_finish.set(finish);
                lifted.set(Some((sd, face)));
            },
        }
        ImagePreview { card: lifted, refocus: PRINTING_SHEET_BODY, finish: lifted_finish() }
    }
}

/// `handler`, then a quick toast of `message` when there is one.
fn toasting<T: 'static>(
    handler: EventHandler<T>,
    toast: Toasts,
    message: Option<&'static str>,
) -> EventHandler<T> {
    EventHandler::new(move |value: T| {
        handler.call(value);
        if let Some(message) = message {
            toast.info(
                message.to_string(),
                ToastOptions::default().duration(TOAST_QUICK),
            );
        }
    })
}

/// Provides the sheet's [`PrintingsSource`] under it: each fetch runs for the session, its
/// failure reported under the printing sheet. Signed out (a shared deck's reader) it runs on the
/// public route with no session. Either way the sheet says a failure itself, with a Retry.
pub(crate) fn use_printings_source() {
    let authed = use_authed().in_component(component::PRINTING_SHEET);
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let mut results: Signal<HashMap<Uuid, PrintingsFetch>> = use_signal(HashMap::new);
    let request = use_callback(move |oracle_id: Uuid| {
        results.write().insert(oracle_id, PrintingsFetch::Loading);
        let signed_in = session.peek().is_some();
        spawn(async move {
            let fetched = if signed_in {
                authed
                    .try_run_load(
                        "load_printings",
                        /* shown */ false,
                        |c, _| async move { c.fetch_printings(oracle_id).await },
                    )
                    .await
                    .ok()
            } else {
                let http = client.peek().clone();
                http.fetch_printings(oracle_id).await.ok()
            };
            let fetch = fetched.map_or(PrintingsFetch::Failed, PrintingsFetch::Ready);
            results.write().insert(oracle_id, fetch);
        });
    });
    use_context_provider(|| PrintingsSource { results, request });
}
