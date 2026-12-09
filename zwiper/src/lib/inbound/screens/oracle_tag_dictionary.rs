//! The app's oracle tag dictionary: components' shared drawer over the app's catalog cache, with
//! the app's one-time hint, toasts and example-cards browse. The host mounts it for good and
//! opens it with `open`.

use components::{OracleTagDictionary as SharedDictionary, use_toast};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::toast::Toast;

use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::ui_toast;
use crate::inbound::screens::oracle_tag_examples::OracleTagExamples;

/// The dictionary's drawer, open while `open`. `on_use` takes the slug of the row whose `Use`
/// was pressed; the drawer stays open.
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
                hint_dialog::open_and_record_hint(
                    OneTimeHint::OracleTagDictionary.key(),
                    session,
                    client,
                    hint_open,
                );
                cache.ensure_oracle_tags(client);
            },
            on_hint: move |()| hint_open.set(true),
            on_toast: move |t: Toast| ui_toast::raise(toast, t),
        }
        OneTimeHintDialog { open: hint_open, hint: OneTimeHint::OracleTagDictionary }
        if examples_open() {
            OracleTagExamples { open: examples_open, slug: examples_slug() }
        }
    }
}
