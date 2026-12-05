//! The app-wide catalog cache: zwipe-ui's [`Catalog`] in a root signal, the
//! slow-changing lists the filter pickers, the oracle tag dictionary and the
//! deck form read, prefetched at launch and held above the router.
//!
//! [`Catalog`]: zwipe_ui::stores::catalog::Catalog
//!
//! zwipe-ui decides when a list needs fetching (missing, failed or a day old,
//! the nightly sync's cadence and Cloudflare's 24h edge cache on
//! `/api/card/*`) and keeps one fetch per list in flight; this module runs the
//! fetches. A stale list stays readable while it refreshes, and a failed
//! refresh keeps it. Cold start (process killed) clears the cache.
//!
//! The public card catalogs send **no** `Authorization` header, so they warm
//! even logged out and keep Cloudflare cache HITs working: do not add bearer
//! auth to them. Deck tags are the one authed catalog; they warm once a
//! session exists.

use chrono::Utc;
use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_ui::stores::catalog::{Catalog, Kind};

/// The app's catalog lists, provided as context in `spawn_upkeeper`. `Copy`;
/// read a list with `cache.0.read().oracle_tags.ready()`.
#[derive(Debug, Clone, Copy)]
pub struct CatalogCache(pub Signal<Catalog>);

impl CatalogCache {
    /// Fetches each of `kinds` that is missing, failed or stale, unless a
    /// fetch for it is already out. A fetch outlives the screen that asked,
    /// so a screen leaving mid-fetch never strands a list in flight.
    pub fn ensure(mut self, kinds: &[Kind], client: Signal<ZwipeClient>) {
        let claimed = self.0.write().claim(kinds, Utc::now());
        for kind in claimed {
            let mut cell = self.0;
            spawn_forever(async move {
                let http = client.peek().clone();
                macro_rules! settle {
                    ($slot:ident, $fetch:expr) => {{
                        let answer = $fetch
                            .await
                            .inspect_err(|error| {
                                tracing::debug!(?error, ?kind, "catalog fetch failed");
                            })
                            .ok();
                        cell.write().$slot.settle(answer, Utc::now());
                    }};
                }
                match kind {
                    Kind::Keywords => settle!(keywords, http.fetch_keywords()),
                    Kind::KeywordReminders => {
                        settle!(keyword_reminders, http.fetch_keyword_reminders());
                    }
                    Kind::OracleWords => settle!(oracle_words, http.fetch_oracle_words()),
                    Kind::CardTypes => settle!(card_types, http.fetch_card_types()),
                    Kind::Artists => settle!(artists, http.fetch_artists()),
                    Kind::Sets => settle!(sets, http.fetch_sets()),
                    Kind::SetCatalog => settle!(set_catalog, http.fetch_set_catalog()),
                    Kind::CardRoles => settle!(card_roles, http.fetch_card_roles()),
                    Kind::OracleTags => settle!(oracle_tags, http.fetch_oracle_tags()),
                    Kind::UbFranchises => settle!(ub_franchises, http.fetch_ub_franchises()),
                    // The deck tag list needs a session: see `ensure_deck_tags`.
                    Kind::DeckTags => cell.write().deck_tags.settle(None, Utc::now()),
                }
            });
        }
    }

    /// Fetches every public card catalog. Called at startup and on resume;
    /// a list that is fresh or on its way is skipped.
    pub fn prefetch_public(self, client: Signal<ZwipeClient>) {
        self.ensure(&Kind::PUBLIC, client);
    }

    /// Fetches the set catalog when it needs it, for the Sets page, a set's page and the set chips.
    pub fn ensure_set_catalog(self, client: Signal<ZwipeClient>) {
        self.ensure(&[Kind::SetCatalog], client);
    }

    /// Fetches the oracle tag catalog when it needs it.
    pub fn ensure_oracle_tags(self, client: Signal<ZwipeClient>) {
        self.ensure(&[Kind::OracleTags], client);
    }

    /// Fetches the deck tag catalog when it needs it, with `session`, since
    /// the list is authed.
    pub fn ensure_deck_tags(mut self, client: Signal<ZwipeClient>, session: Session) {
        if !self.0.write().deck_tags.claim(Utc::now()) {
            return;
        }
        let mut cell = self.0;
        spawn_forever(async move {
            let http = client.peek().clone();
            let answer = http
                .fetch_deck_tags(&session)
                .await
                .inspect_err(|error| tracing::debug!(?error, "catalog fetch failed"))
                .ok();
            cell.write().deck_tags.settle(answer, Utc::now());
        });
    }

    /// The description of the oracle tag `slug`, once the catalog has loaded
    /// and the tag has one.
    pub fn describe(self, slug: &str) -> Option<String> {
        self.0
            .read()
            .oracle_tags
            .ready()?
            .iter()
            .find(|tag| tag.slug == slug)
            .and_then(|tag| tag.description.clone())
    }
}

/// Creates the cache. Call once, in `spawn_upkeeper`, then provide it as
/// context. The signal belongs to the root scope, where `spawn_forever` runs
/// the fetches that write it, so a task never touches a value owned by a
/// scope below it.
pub fn use_catalog_cache() -> CatalogCache {
    CatalogCache(use_hook(|| {
        Signal::new_in_scope(Catalog::default(), ScopeId::ROOT)
    }))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::time::Duration;

    use super::*;

    thread_local! {
        static CACHE: RefCell<Option<CatalogCache>> = const { RefCell::new(None) };
        static SHOW_SCREEN: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
    }

    /// A client whose every request is refused at once.
    fn refused() -> ZwipeClient {
        ZwipeClient::new("http://127.0.0.1:9".parse().expect("a base url"))
    }

    /// Stands in for `spawn_upkeeper`: owns the cache above the screens.
    #[component]
    fn Root() -> Element {
        let cache = use_catalog_cache();
        use_context_provider(|| Signal::new(refused()));
        let show_screen = use_signal(|| true);
        CACHE.with(|c| *c.borrow_mut() = Some(cache));
        SHOW_SCREEN.with(|s| *s.borrow_mut() = Some(show_screen));
        rsx! {
            if show_screen() {
                Screen {}
            }
        }
    }

    /// A screen that asks for the keywords on mount.
    #[component]
    fn Screen() -> Element {
        let client: Signal<ZwipeClient> = use_context();
        use_hook(|| {
            let cache = CACHE.with(|c| c.borrow().expect("the root rendered"));
            cache.ensure(&[Kind::Keywords], client);
        });
        rsx! {}
    }

    #[tokio::test]
    async fn leaving_the_screen_mid_fetch_does_not_wedge_the_list() {
        let mut dom = VirtualDom::new(Root);
        dom.rebuild_in_place();

        let mut show_screen = SHOW_SCREEN.with(|s| s.borrow().expect("the root rendered"));
        dom.in_runtime(|| show_screen.set(false));
        let deadline = tokio::time::Instant::now() + Duration::from_millis(500);
        while tokio::time::timeout_at(deadline, dom.wait_for_work())
            .await
            .is_ok()
        {
            dom.render_immediate_to_vec();
        }
        let cache = CACHE.with(|c| c.borrow().expect("the root rendered"));
        assert!(
            dom.in_runtime(|| cache.0.peek().keywords.is_failed()),
            "the refused fetch settled"
        );
        let claimed = dom.in_runtime(|| {
            let mut catalog = cache.0;
            catalog.write().keywords.claim(Utc::now())
        });
        assert!(claimed, "the list stays in flight and never fetches again");
    }
}
