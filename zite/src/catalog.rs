//! The catalog lists zwipe.net keeps for the visit: zwipe-ui's [`Catalog`] in a root signal,
//! fetched signed out from the public card routes by the pages that read it. The set catalog
//! names the Sets pages' sets and draws the set chips' symbols; the card filter's pickers read the
//! rest.
//!
//! zwipe-ui decides when a list needs fetching (missing, failed or a day old) and keeps one fetch
//! per list in flight, so a page that asks again while a fetch is out sends nothing.

use chrono::Utc;
use components::SetChips;
use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use zwipe_ui::stores::catalog::{Catalog, Kind};

use crate::api;
use crate::route::Route;

/// The visit's catalog lists. `Copy`; read a list with `cache.0.read().set_catalog.ready()`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SiteCatalog(pub(crate) Signal<Catalog>);

impl SiteCatalog {
    /// Fetches each of `kinds` that is missing, failed or stale, unless a fetch for it is already
    /// out. A fetch outlives the page that asked, so leaving mid-fetch never strands a list. The
    /// deck tag list needs a session, which zwipe.net never has, so it settles empty.
    pub(crate) fn ensure(self, kinds: &[Kind]) {
        let mut cell = self.0;
        let claimed = cell.write().claim(kinds, Utc::now());
        for kind in claimed {
            spawn_forever(async move {
                let http = api::client();
                let label = format!("{kind:?}");
                macro_rules! settle {
                    ($slot:ident, $fetch:expr) => {{
                        let answer = $fetch
                            .await
                            .inspect_err(|e| warn!("catalog {label} not fetched: {e}"))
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
                    Kind::DeckTags => cell.write().deck_tags.settle(None, Utc::now()),
                }
            });
        }
    }

    /// Fetches the set catalog when it needs it, for the Sets pages and the set chips.
    pub(crate) fn ensure_set_catalog(self) {
        self.ensure(&[Kind::SetCatalog]);
    }
}

/// Provides the [`SiteCatalog`] under the root. Call once, in the root, which never unmounts.
/// Nothing is fetched here; the pages that show sets ask.
pub(crate) fn use_site_catalog() {
    // Owned by the root scope, which the fetches run in.
    use_context_provider(|| SiteCatalog(Signal::new_in_scope(Catalog::default(), ScopeId::ROOT)));
}

/// Provides the set chips under the caller, a page inside the router: a chip draws its set's
/// symbol from the catalog once it has loaded and opens the set's page here on zwipe.net.
pub(crate) fn use_set_chips() {
    let cache: SiteCatalog = use_context();
    let navigator = use_navigator();
    let open = use_callback(move |code: String| {
        navigator.push(Route::SetCards { code, swipe: None });
    });
    use_context_provider(|| SetChips {
        catalog: cache.0,
        open,
    });
}
