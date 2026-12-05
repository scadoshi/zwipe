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

use components::{DictionarySlot, use_toast};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::filter::draft::SheetConfig;
use zwipe_ui::stores::catalog::Kind;
use zwipe_ui::toast::Toast;

use crate::inbound::components::catalog_cache::CatalogCache;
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
            catalog: cache.0,
            on_need: move |kinds: &'static [Kind]| cache.ensure(kinds, client),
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
