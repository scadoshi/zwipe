//! The card facts the Sets pages fetch on demand, signed out from the public card routes: each
//! card's stats under its details, and its printings for the Printings sheet.

use std::collections::HashMap;

use components::{CardStatsSource, PrintingsFetch, PrintingsSource};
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
