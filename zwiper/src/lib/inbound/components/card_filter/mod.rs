//! The card filter as the app draws it: [`components::CardFilterPanel`]
//! with the app's catalog cache, toasts, the one-time `filter` hint, the
//! Oracle tags info button and the oracle tag dictionary. A screen mounts
//! one beside its body:
//!
//! ```ignore
//! CardFilterPanel {
//!     open: filters_overlay_open,
//!     filter: filter_builder,        // the screen's Signal<CardQueryBuilder>
//!     config: SheetConfig { show_format: true, ..SheetConfig::default() },
//!     on_apply: move |applied| { filter_builder.set(applied); bump(); },
//! }
//! ```
//!
//! The one-time `filter` hint opens the first time the sheet opens.

use chrono::Utc;
use components::{DictionarySlot, use_toast};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::filter::draft::SheetConfig;
use zwipe_ui::stores::catalog::{Catalog, Kind, Slot};
use zwipe_ui::toast::Toast;

use crate::inbound::components::catalog_cache::{CatalogCache, CatalogCell};
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::hint_host::HintTopic;
use crate::inbound::components::info_button::InfoButton;
use crate::inbound::components::ui_toast;
use crate::inbound::screens::oracle_tag_dictionary::OracleTagDictionary;

/// The filter panel. `filter` is the screen's applied filter; `on_apply`
/// takes the committed draft. `quiet_reset` stages the default on `Reset`
/// without a toast, as the commander maybeboard and Swipe select do.
#[component]
pub fn CardFilterPanel(
    open: Signal<bool>,
    filter: ReadSignal<CardQueryBuilder>,
    config: SheetConfig,
    on_apply: EventHandler<CardQueryBuilder>,
    #[props(default)] quiet_reset: bool,
) -> Element {
    let toast = use_toast();
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let cache: CatalogCache = use_context();
    let mut hint_open = use_signal(|| false);
    let catalog = use_catalog_mirror(&cache);

    let mut offered = use_signal(|| false);
    use_effect(move || {
        if open() && !*offered.peek() {
            offered.set(true);
            hint_dialog::open_and_record_hint(
                OneTimeHint::Filter.key(),
                session,
                client,
                hint_open,
            );
        }
    });

    let dictionary = use_callback(|slot: DictionarySlot| {
        rsx! {
            OracleTagDictionary { open: slot.open, on_use: move |slug: String| slot.on_use.call(slug) }
        }
    });

    rsx! {
        components::CardFilterPanel {
            open,
            filter,
            config,
            on_apply,
            catalog,
            on_need: move |kinds: &'static [Kind]| ensure(&cache, kinds, client),
            quiet_reset,
            on_toast: move |t: Toast| ui_toast::raise(toast, t),
            on_hint: move |()| hint_open.set(true),
            oracle_tags_info: rsx! {
                InfoButton { topic: HintTopic::FilterOracleTags }
            },
            hint: rsx! {
                OneTimeHintDialog { open: hint_open, hint: OneTimeHint::Filter }
            },
            dictionary,
        }
    }
}

/// The app cache's public lists as zwipe-ui's [`Catalog`], the shape the
/// panel reads, kept current as the cache's cells change.
fn use_catalog_mirror(cache: &CatalogCache) -> Signal<Catalog> {
    let cache = *cache;
    let mut catalog = use_signal(Catalog::default);
    use_effect(move || {
        let mut next = Catalog::default();
        mirror(&mut next.keywords, &cache.keywords.cell().read());
        mirror(
            &mut next.keyword_reminders,
            &cache.keyword_reminders.cell().read(),
        );
        mirror(&mut next.oracle_words, &cache.oracle_words.cell().read());
        mirror(&mut next.card_types, &cache.card_types.cell().read());
        mirror(&mut next.artists, &cache.artists.cell().read());
        mirror(&mut next.sets, &cache.sets.cell().read());
        mirror(&mut next.card_roles, &cache.card_roles.cell().read());
        mirror(&mut next.oracle_tags, &cache.oracle_tags.cell().read());
        mirror(&mut next.ub_franchises, &cache.ub_franchises.cell().read());
        catalog.set(next);
    });
    catalog
}

/// Copies one cache cell into its catalog slot.
fn mirror<T: Clone>(slot: &mut Slot<T>, cell: &CatalogCell<T>) {
    match cell {
        CatalogCell::Loaded { data, fetched_at } => slot.settle(Some(data.clone()), *fetched_at),
        CatalogCell::Failed => slot.settle(None, Utc::now()),
        CatalogCell::Loading => {}
    }
}

/// Fetches each of `kinds` through the app cache, which skips a list that is
/// fresh or already on its way.
fn ensure(cache: &CatalogCache, kinds: &[Kind], client: Signal<ZwipeClient>) {
    for kind in kinds {
        match kind {
            Kind::Keywords => cache.ensure_keywords(client),
            Kind::KeywordReminders => cache.ensure_keyword_reminders(client),
            Kind::OracleWords => cache.ensure_oracle_words(client),
            Kind::CardTypes => cache.ensure_card_types(client),
            Kind::Artists => cache.ensure_artists(client),
            Kind::Sets => cache.ensure_sets(client),
            Kind::CardRoles => cache.ensure_card_roles(client),
            Kind::OracleTags => cache.ensure_oracle_tags(client),
            Kind::UbFranchises => cache.ensure_ub_franchises(client),
            // The filter never asks for deck tags, which need a session.
            Kind::DeckTags => {}
        }
    }
}
