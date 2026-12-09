//! The web's oracle tag dictionary: components' shared drawer over the web's catalog, with the
//! web's one-time hint, toasts and examples overlay. The host mounts it for good and opens it
//! with `open`.

use components::OracleTagDictionary as SharedDictionary;
use dioxus::prelude::*;
use dioxus_primitives::toast::use_toast;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_ui::telemetry::vocabulary::{OracleTagScreen, Screen};
use zwipe_ui::toast::Toast;

use crate::inbound::catalog::CatalogCache;
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, open_and_record_hint};
use crate::inbound::screens::oracle_tag_examples::OracleTagExamples;
use crate::inbound::telemetry;

/// The dictionary's drawer, open while `open`. `on_use` takes the slug of the row whose `Use`
/// was pressed.
#[component]
pub fn OracleTagDictionary(open: Signal<bool>, on_use: EventHandler<String>) -> Element {
    let client: Signal<ZwipeClient> = use_context();
    let session: Signal<Option<Session>> = use_context();
    let cache: CatalogCache = use_context();
    let toast = use_toast();
    let mut hint_open = use_signal(|| false);
    let mut examples_open = use_signal(|| false);
    let mut examples_slug = use_signal(String::new);
    rsx! {
        SharedDictionary {
            open,
            catalog: cache.0,
            on_use,
            on_examples: move |slug: String| {
                examples_slug.set(slug);
                examples_open.set(true);
            },
            on_open: move |()| {
                open_and_record_hint(OneTimeHint::OracleTagDictionary, session, client, hint_open);
                cache.ensure_oracle_tags(client);
            },
            on_hint: move |()| hint_open.set(true),
            on_toast: move |t: Toast| crate::inbound::chrome::toast::raise(toast, &t),
        }
        if open() {
            DictionaryTelemetry {}
        }
        OneTimeHintDialog { hint: OneTimeHint::OracleTagDictionary, open: hint_open }
        if examples_open() {
            for slug in [examples_slug()] {
                OracleTagExamples { key: "{slug}", open: examples_open, slug }
            }
        }
    }
}

/// Reports the dictionary as the screen in view while it is open.
#[component]
fn DictionaryTelemetry() -> Element {
    telemetry::use_telemetry_screen(Screen::OracleTag(OracleTagScreen::Dictionary));
    rsx! {}
}
