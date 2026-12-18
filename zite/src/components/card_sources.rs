//! The card facts the Sets pages fetch on demand, signed out from the public card routes: each
//! card's stats under its details, its printings for the Printings sheet and a meld half's
//! melded card.

use std::collections::{HashMap, HashSet};

use components::{CardStatsSource, MeldFetch, MeldSource, PrintingsFetch, PrintingsSource};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_ui::screens::card_lookup::CardStats;

use crate::api;

/// Provides a [`CardStatsSource`] under the caller: the stats asked for so far, each fetched once
/// by its Oracle id. A failed fetch is left as [`CardStats::Failed`], which offers Retry.
pub(crate) fn use_card_stats_source() {
    let mut results: Signal<HashMap<Uuid, CardStats>> = use_signal(HashMap::new);
    let request = use_callback(move |oracle_id: Uuid| {
        results.write().insert(oracle_id, CardStats::Loading);
        spawn(async move {
            let fetched = api::client()
                .fetch_card_stats(oracle_id)
                .await
                .map_or(CardStats::Failed, CardStats::Loaded);
            results.write().insert(oracle_id, fetched);
        });
    });
    use_context_provider(|| CardStatsSource { results, request });
}

/// Provides a [`PrintingsSource`] under the caller: each card's printings, fetched when its sheet
/// opens. A failure offers Retry.
pub(crate) fn use_printings_source() {
    let mut results: Signal<HashMap<Uuid, PrintingsFetch>> = use_signal(HashMap::new);
    let request = use_callback(move |oracle_id: Uuid| {
        results.write().insert(oracle_id, PrintingsFetch::Loading);
        spawn(async move {
            let fetched = api::client()
                .fetch_printings(oracle_id)
                .await
                .map_or(PrintingsFetch::Failed, PrintingsFetch::Ready);
            results.write().insert(oracle_id, fetched);
        });
    });
    use_context_provider(|| PrintingsSource { results, request });
}

/// Provides a [`MeldSource`] under the caller: the melded cards asked for so far, each fetched
/// once by its Scryfall id, so a meld half's Meld shows on its image, details and lifted image as
/// it does in the web app. A failed fetch is left as [`MeldFetch::Failed`]; the half keeps
/// showing and a later Meld tries again.
pub(crate) fn use_meld_source() {
    let mut results: Signal<HashMap<Uuid, MeldFetch>> = use_signal(HashMap::new);
    let request = use_callback(move |id: Uuid| {
        results.write().insert(id, MeldFetch::Loading);
        spawn(async move {
            let fetched = api::client()
                .fetch_card(id)
                .await
                .map_or(MeldFetch::Failed, |card| {
                    MeldFetch::Ready(Box::new(card.scryfall_data))
                });
            results.write().insert(id, fetched);
        });
    });
    let on: Signal<HashSet<Uuid>> = use_signal(HashSet::new);
    use_context_provider(|| MeldSource {
        results,
        on,
        request,
    });
}
