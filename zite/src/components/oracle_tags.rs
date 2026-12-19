//! The oracle tag dictionary and a tag's examples on zwipe.net: components' shared drawer and
//! viewer over the site's catalog and the public examples route, with their one-time hints
//! shown every visit (zwipe.net keeps no hint record). The card filter's `Browse` opens it.

use components::hint::ContentHintDialog;
use components::{
    DictionarySlot, ExamplesPage, ExamplesSource, OracleTagDictionary as SharedDictionary,
    OracleTagExamples, raise_toast, use_toast,
};
use dioxus::prelude::*;
use zwipe_core::domain::card::oracle_tag_examples::OracleTagSlug;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::hint::one_time;
use zwipe_ui::stores::catalog::Kind;
use zwipe_ui::toast::Toast;

use crate::api;
use crate::catalog::SiteCatalog;
use crate::components::card_sources::use_printings_source;

/// The dictionary's drawer, open while `open`. `on_use` takes the slug of the row whose `Use`
/// was pressed. A row's `Examples` opens that tag's examples over it.
#[component]
pub(crate) fn OracleTagBrowser(open: Signal<bool>, on_use: EventHandler<String>) -> Element {
    let cache: SiteCatalog = use_context();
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
            on_open: move |()| cache.ensure(&[Kind::OracleTags]),
            on_hint: move |()| hint_open.set(true),
            on_toast: move |t: Toast| raise_toast(toast, &t),
        }
        if let Some(content) = one_time::content_for(OneTimeHint::OracleTagDictionary) {
            ContentHintDialog { open: hint_open, content }
        }
        if examples_open() {
            for slug in [examples_slug()] {
                Examples { key: "{slug}", open: examples_open, slug }
            }
        }
    }
}

/// One tag's examples over the dictionary or a card's details, from the public examples route.
/// Mount it fresh per tag.
#[component]
pub(crate) fn Examples(open: Signal<bool>, slug: String) -> Element {
    let hint_open = use_signal(|| false);
    use_printings_source();
    use_context_provider(|| ExamplesSource {
        fetch: Callback::new(move |page: ExamplesPage| {
            let ExamplesPage {
                slug,
                offset,
                reply,
            } = page;
            let Ok(slug) = slug.parse::<OracleTagSlug>() else {
                reply.call(None);
                return;
            };
            spawn(async move {
                reply.call(
                    api::client()
                        .fetch_oracle_tag_examples(&slug, offset)
                        .await
                        .ok(),
                );
            });
        }),
    });
    rsx! {
        OracleTagExamples { open, slug, hint_open }
        if let Some(content) = one_time::content_for(OneTimeHint::OtagExamples) {
            ContentHintDialog { open: hint_open, content }
        }
    }
}

/// A tag's description from the site's catalog, once its oracle tags have loaded, which the first
/// call asks for: the card details' `describe_tag`, so a role's tags open their descriptions.
pub(crate) fn use_describe_tag() -> Callback<String, Option<String>> {
    let cache: SiteCatalog = use_context();
    use_hook(move || cache.ensure(&[Kind::OracleTags]));
    use_callback(move |slug: String| {
        cache
            .0
            .read()
            .oracle_tags
            .ready()?
            .iter()
            .find(|tag| tag.slug == slug)
            .and_then(|tag| tag.description.clone())
    })
}

/// The card filter's `dictionary` prop: [`OracleTagBrowser`] in the slot the filter hands it, so
/// its `Browse` buttons show.
pub(crate) fn use_tag_browser() -> Callback<DictionarySlot, Element> {
    use_callback(|slot: DictionarySlot| {
        rsx! {
            OracleTagBrowser { open: slot.open, on_use: move |slug: String| slot.on_use.call(slug) }
        }
    })
}
