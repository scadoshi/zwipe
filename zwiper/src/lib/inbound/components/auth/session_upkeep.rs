//! Background session upkeep loop and app context providers.
//!
//! Periodically keeps the access token fresh via the single-flight
//! [`EnsureFresh`](crate::inbound::components::auth::ensure_session::EnsureFresh) helper, and initializes the app-wide Dioxus context
//! (session, client, card search state, theme, game colors, telemetry buffer).

use std::time::Duration;

use chrono::{DateTime, Utc};
use components::{KeywordReminders, ThemeConfig, use_on_resume, use_overlay_back_stack};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::user::settings::GameColors;
use zwipe_core::http::contracts::metrics::AnonymousEventKind;
use zwipe_core::version;
pub use zwipe_ui::changelog::ChangelogCache;
use zwipe_ui::deck::list::Sort;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::remove_cards::parked::RemoveParking;

use crate::config::Config;
use crate::inbound::components::auth::ensure_session::EnsureFresh;
use crate::inbound::components::catalog_cache::{CatalogCache, use_catalog_cache};
use crate::inbound::components::home_decks::{CachedDecks, CachedHand};
use crate::inbound::components::home_hero::{CachedCounts, CachedMyCounts};
use crate::inbound::components::home_play_style::CachedPlayStyle;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::{anonymous, flush_loop};
use crate::inbound::components::{card_stats_source, meld_source, settings_sync};
use crate::inbound::screens::auth::login::LoginPrefill;
use crate::inbound::screens::deck::card::components::add_stack_cache::use_add_stack_cache;
use crate::inbound::screens::deck::card::components::filter_store::use_filter_store;
use crate::inbound::screens::deck::card::components::undo_log::use_undo_store;
use crate::inbound::screens::deck::components::budget_pick::use_budget_picks;
use crate::inbound::screens::deck::create::CreateDeckCommanderSeed;
use crate::inbound::screens::deck::list::DeckSortMemory;
use crate::inbound::screens::deck::view::ShownDeck;
use crate::outbound::app_icon;
use crate::outbound::count_scope_store::CountScope;
use crate::outbound::session::Persist;
use crate::outbound::theme_store::PersistTheme;
use crate::outbound::timer::Ticker;

/// The running app version, baked in at compile time (matches
/// `CFBundleShortVersionString`).
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// How often the upkeep loop refreshes the session and rechecks the minimum
/// version.
const UPKEEP_INTERVAL: Duration = Duration::from_secs(60);

/// The latest point into an hour [`next_hour`] counts, so the gap it adds is
/// always at least a second.
const LAST_SECOND_OF_HOUR: chrono::Duration = chrono::Duration::seconds(3599);

/// The featured flavor card cached for the Home screen, with the time it
/// goes stale.
///
/// Stored above the router (as `Signal<Option<FlavorCard>>`) so it survives
/// navigation: Home reads it and only refetches when empty or expired. The
/// server serves ONE shared pick per UTC hour, so expiry pins to the top of
/// the next hour: the app flips exactly when the server does.
#[derive(Debug, Clone)]
pub struct FlavorCard {
    /// The card whose flavor text is shown.
    pub card: Card,
    /// When this entry goes stale and should be refetched.
    pub expires_at: DateTime<Utc>,
}

impl FlavorCard {
    /// Wrap a freshly fetched card, expiring at the top of the next UTC hour
    /// (the server's rotation boundary).
    pub fn new(card: Card) -> Self {
        Self {
            card,
            expires_at: next_hour(Utc::now()),
        }
    }

    /// Whether the cached card has passed its TTL and should be refetched.
    pub fn is_expired(&self) -> bool {
        Utc::now() >= self.expires_at
    }
}

/// The top of the UTC hour after `now`, keeping `now`'s fraction of a second.
/// Past the last representable instant, the end of time.
fn next_hour(now: DateTime<Utc>) -> DateTime<Utc> {
    use chrono::Timelike;
    // Same fraction of a second as `now`, so the gap is whole seconds.
    let hour_start = now
        .with_minute(0)
        .and_then(|t| t.with_second(0))
        .unwrap_or(now);
    let into_hour = now
        .signed_duration_since(hour_start)
        .min(LAST_SECOND_OF_HOUR);
    chrono::Duration::hours(1)
        .checked_sub(&into_hour)
        .and_then(|gap| now.checked_add_signed(gap))
        .unwrap_or(DateTime::<Utc>::MAX_UTC)
}

/// Min-version gate state: true when this build is below the server minimum.
///
/// Newtype so `try_use_context` / `use_context` lookups can't collide with
/// other `Signal<bool>` contexts, such as the filter sheet's collapse lookup.
#[derive(Debug, Clone, Copy)]
pub struct UpgradeRequired(Signal<bool>);

impl UpgradeRequired {
    /// Reactive read: subscribes the caller to gate changes.
    pub fn required(&self) -> bool {
        (self.0)()
    }
}

/// Spawns a background task that periodically refreshes the user session and
/// polls the server's minimum supported app version.
///
/// Also initializes context providers for session, client, card filter, and
/// cards. Returns the [`UpgradeRequired`] gate, true when this build is
/// below the server minimum; the root component swaps the router for a
/// blocking update screen.
///
/// The API client's base URL comes from the [`Config`] that `main` launches
/// with as root context.
pub fn spawn_upkeeper() -> UpgradeRequired {
    tracing::debug!("upkeeper spawned");
    let (session, client) = use_session_and_client();
    use_screen_state();
    use_server_catalogs(session, client);
    use_theme_and_game_colors(session);
    use_usage_telemetry(session, client);
    let upgrade_required = use_version_gate(session, client);
    use_resume_upkeep(session, client, upgrade_required);
    upgrade_required
}

/// Provides the root-owned session and API client signals.
fn use_session_and_client() -> (Signal<Option<Session>>, Signal<ZwipeClient>) {
    // Owned by the root scope rather than this component's: token refresh
    // writes the session from a `spawn_forever` task, which runs in the root
    // scope, and a signal must be owned by a parent of every scope using it.
    let session = use_hook(|| Signal::new_in_scope(Session::infallible_load(), ScopeId::ROOT));
    use_context_provider(|| session);

    // The client crate reads no environment: zwiper supplies the base URL from
    // its build-time config, which is what lets a debug build point at prod.
    // `main` loads that config and launches with it as root context.
    // Root-owned for the same reason as the session.
    let config: Config = use_context();
    let client =
        use_hook(|| Signal::new_in_scope(ZwipeClient::new(config.backend_url), ScopeId::ROOT));
    use_context_provider(|| client);
    meld_source::use_meld_source(client);
    card_stats_source::use_card_stats_source(client);
    components::use_printings_face_root();

    (session, client)
}

/// Provides the screen state kept above the router: form handoffs, stacks,
/// stores, the hint channel and Home's caches.
fn use_screen_state() {
    // Create account and Forgot password hand their identifier to the login form through this.
    let login_prefill = use_signal(|| None);
    use_context_provider(|| LoginPrefill(login_prefill));

    // Back-aware overlay stack: the OS back gesture closes the top open overlay
    // before falling through to the router (see components::OverlayBackStack).
    let overlay_back_stack = use_overlay_back_stack();
    use_context_provider(|| overlay_back_stack);

    // Remembered filters, one per (screen, deck); each deck-card screen
    // provides its own filter signal seeded from here and parks it back on
    // leave (see filter_store.rs).
    let filter_store = use_filter_store();
    use_context_provider(|| filter_store);

    // The Budget currency picked on each deck, which its Profile and Cards share (see budget_pick.rs).
    let budget_picks = use_budget_picks();
    use_context_provider(|| budget_picks);

    // The deck the deck view last showed, so a return to it shows at once (see ShownDeck).
    let shown_deck: Signal<Option<ShownDeck>> = use_signal(|| None);
    use_context_provider(|| shown_deck);

    // The deck list's sort for the session (see DeckSortMemory).
    let deck_sort = DeckSortMemory(use_signal(Sort::default));
    use_context_provider(|| deck_sort);

    // Per-deck undo stacks, parked/restored by the deck cards screen.
    let undo_store = use_undo_store();
    use_context_provider(|| undo_store);

    // Parked add stacks, one per deck (MRU-capped); leaving the add screen
    // parks the live stack here; returning to that deck restores it.
    let add_stack_cache = use_add_stack_cache();
    use_context_provider(|| add_stack_cache);

    // Remove's place per deck (MRU-capped): leaving Remove parks it, coming back to that deck
    // with the same filter resumes it.
    let remove_parking: Signal<RemoveParking> = use_signal(RemoveParking::default);
    use_context_provider(|| remove_parking);

    // One-shot commander seed for CreateDeck: set by the commander
    // maybeboard's "Create deck" action, taken by CreateDeck at mount. Above
    // the router so it survives the navigation.
    let create_deck_commander_seed = CreateDeckCommanderSeed(use_signal(|| None));
    use_context_provider(|| create_deck_commander_seed);

    // On-demand hint channel: an InfoButton anywhere posts a HintTopic here and
    // the app-root HintHost (components::hint) renders the dialog. One Option = one
    // hint at a time.
    let hint_topic: Signal<Option<HintTopic>> = use_signal(|| None);
    use_context_provider(|| hint_topic);

    // Home's featured card: cached above the router until the hour turns (see FlavorCard).
    let flavor_card: Signal<Option<FlavorCard>> = use_signal(|| None);
    use_context_provider(|| flavor_card);

    // The hero panel's counters: cached above the router for a minute (see
    // CachedCounts), so hopping between screens does not ask zerver each time.
    // Starts from the last launch's copy, so a launch without signal still
    // shows numbers.
    let cached_counts: Signal<Option<CachedCounts>> = use_signal(CachedCounts::restored);
    use_context_provider(|| cached_counts);

    // Home's hero scope (everyone's counts or the user's own), restored from
    // the last launch, and the user's counts for it beside the public ones.
    let count_scope: Signal<CountScope> = use_signal(CountScope::restored);
    use_context_provider(|| count_scope);
    let cached_my_counts: Signal<Option<CachedMyCounts>> = use_signal(|| None);
    use_context_provider(|| cached_my_counts);

    // Home's colors bar: the last summary, kept above the router so a
    // return to Home shows it while the refetch is out (see CachedPlayStyle).
    let cached_play_style: Signal<Option<CachedPlayStyle>> = use_signal(|| None);
    use_context_provider(|| cached_play_style);

    // Home's Recent decks: the last deck list, kept the same way (see
    // CachedDecks).
    let cached_decks: Signal<Option<CachedDecks>> = use_signal(|| None);
    use_context_provider(|| cached_decks);

    // Home's hand: the last cards dealt, kept the same way (see CachedHand).
    let cached_hand: Signal<Option<CachedHand>> = use_signal(|| None);
    use_context_provider(|| cached_hand);
}

/// Starts the changelog and catalog fetches and provides their caches.
fn use_server_catalogs(session: Signal<Option<Session>>, client: Signal<ZwipeClient>) {
    // Changelog: the compiled copy from the first draw, held above the router for the
    // session, and the server's swapped in once the one startup fetch brings a different
    // one; a failed fetch leaves the compiled copy. Public, so it runs even logged out.
    let mut changelog_cache = use_signal(ChangelogCache::default);
    use_context_provider(|| changelog_cache);
    // use_future (not bare spawn) so the fetch runs exactly once, not on every
    // re-render of this root component (e.g. when the min-version gate flips).
    use_future(move || async move {
        // Bind before awaiting so the peek guard is dropped, not held across it.
        let http = client.peek().clone();
        let fetched = http
            .fetch_changelog()
            .await
            .inspect_err(|error| {
                tracing::debug!(?error, "changelog fetch failed; keeping the compiled copy");
            })
            .ok();
        let next = changelog_cache.peek().after_fetch(fetched);
        if let Some(next) = next {
            changelog_cache.set(next);
        }
    });

    // Catalog cache: slow-changing filter metadata (artists, sets, keywords,
    // oracle words, card types, card roles, oracle tags) prefetched in the
    // background at startup and held above the router with a 1-day TTL, so filter
    // sheets / pickers / the dictionary read the cache instead of each firing a
    // fetch on open. Public catalogs send no auth (Cloudflare HITs stay warm);
    // deck tags are authed and warm once a session exists. See catalog_cache.rs.
    let catalog_cache = use_catalog_cache();
    use_context_provider(|| catalog_cache);
    // use_future (not bare spawn) so the prefetch runs exactly once, not on every
    // re-render of this root (e.g. when the min-version gate flips).
    use_future(move || async move {
        catalog_cache.prefetch_public(client);
    });
    // Deck tags need a session; (re)warm when one appears (login / cold-start
    // restore). Single-flight in the cache dedupes repeat runs.
    use_effect(move || {
        if let Some(session) = session() {
            catalog_cache.ensure_deck_tags(client, session);
        }
    });

    // Served keyword reminders → the shared KeywordChips context, so
    // definition fixes land on server deploy instead of an app-store train.
    // Until (or unless) the fetch lands, chips use the compiled-in table.
    let mut keyword_reminders_map: Signal<Option<std::collections::HashMap<String, String>>> =
        use_signal(|| None);
    use_context_provider(|| KeywordReminders(keyword_reminders_map));
    let served = use_memo(move || catalog_cache.0.read().keyword_reminders.ready().cloned());
    use_effect(move || {
        if let Some(map) = served() {
            keyword_reminders_map.set(Some(map));
        }
    });
}

/// Provides the theme and game colors, seeded from the stored session.
fn use_theme_and_game_colors(session: Signal<Option<Session>>) {
    // Theme: the one this device last showed, else a live session's
    // settings, else the default. The session's copy is from the last login
    // or refresh, older than a toggle made since; the settings sync then
    // settles it against the server (see settings_sync).
    let theme = use_signal(|| {
        ThemeConfig::infallible_load()
            .or_else(|| {
                session
                    .peek()
                    .as_ref()
                    .map(|s| components::theme_from_settings(&s.settings))
            })
            .unwrap_or_default()
    });
    use_context_provider(|| theme);

    // Persist every theme change at one point (login, settings update, picker), so
    // the choice survives logout and themes the next launch's pre-auth screens.
    use_effect(move || theme.read().infallible_save());

    // Pip style: the stored session's settings, which the Config toggle
    // keeps current, else the default. Login and the setting fetches set
    // it from the server.
    let game_colors: Signal<GameColors> = use_signal(|| {
        session
            .peek()
            .as_ref()
            .map_or_default(|s| s.settings.game_colors)
    });
    use_context_provider(|| game_colors);

    // An icon a retired theme drew switches to its replacement, once a launch.
    use_hook(app_icon::replace_retired);
}

/// Provides the usage buffer and spawns its flushers, the pre-auth funnel
/// event and the pending crash report send.
fn use_usage_telemetry(session: Signal<Option<Session>>, client: Signal<ZwipeClient>) {
    // Usage telemetry buffer (swipe / search counters + suggestion signals).
    // Flushed two ways from this one buffer: a 30s timer, and a flush the
    // instant the app backgrounds (so a swipe-to-close doesn't lose the last
    // unflushed window).
    // use_hook: spawn exactly once; a plain call here would leak a new flush
    // loop every time the root component re-renders.
    let usage_buffer = use_signal(UsageBuffer::new);
    use_context_provider(|| usage_buffer);
    flush_loop::use_clear_on_logout(usage_buffer, session);
    flush_loop::use_background_flush(usage_buffer.peek().clone(), client, session);
    use_hook(|| {
        flush_loop::spawn_usage_flusher(usage_buffer.peek().clone(), client, session);

        // Pre-auth funnel: a logged-out launch is the top of the register
        // funnel. Logged-in launches are already covered by last_active_at.
        if session.peek().is_none() {
            anonymous::record_anonymous_event(client, AnonymousEventKind::AppOpened);
        }

        // A previous run crashed: post its report (unauthed endpoint) and
        // clear the file only on success; a failed send retries next launch,
        // and the server dedupes on crash_id.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(report) = crate::outbound::crash_store::take_pending() {
            let http = client.peek().clone();
            spawn(async move {
                match http.record_crash(&report).await {
                    Ok(()) => {
                        crate::outbound::crash_store::clear();
                        tracing::info!("crash report {} delivered", report.crash_id);
                    }
                    Err(e) => tracing::warn!("crash report send failed (will retry): {e}"),
                }
            });
        }
    });
}

/// Provides the min-version gate and spawns the upkeep loop that refreshes the
/// session and rechecks the server minimum.
fn use_version_gate(
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
) -> UpgradeRequired {
    // Min-version gate: flipped true when the server says this build is too
    // old. Provided as context (newtyped) so any screen can read it if needed.
    let upgrade_required = use_signal(|| false);
    use_context_provider(|| UpgradeRequired(upgrade_required));

    // use_future (not bare spawn) for the same once-only reason as above,
    // the gate flipping re-renders the root, which re-runs this function.
    use_future(move || async move {
        // first tick fires immediately; this is the cold-start refresh
        let mut interval = Ticker::new(UPKEEP_INTERVAL);
        // Ticks missed in the background come back as one, not a burst.
        loop {
            interval.tick().await;
            upkeep_once(session, client, upgrade_required).await;
        }
    });

    UpgradeRequired(upgrade_required)
}

/// Refreshes the session and rechecks the server minimum, once.
async fn upkeep_once(
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    mut upgrade_required: Signal<bool>,
) {
    // single-flight: free of races with any in-flight user action. The
    // result is dropped: `ensure_fresh` logs a failed refresh and clears or
    // keeps the session itself.
    let _ = session.ensure_fresh(client).await;

    // Min-version gate check. Fails open: only a successful response
    // can flip the gate; a network hiccup never locks anyone out.
    let http = client.peek().clone();
    if let Ok(min) = http.fetch_min_client_version().await {
        let required = !version::version_at_least(APP_VERSION, &min.min_version);
        if required != *upgrade_required.peek() {
            tracing::info!(
                app = APP_VERSION,
                min = %min.min_version,
                required,
                "min-version gate changed"
            );
            upgrade_required.set(required);
        }
    }
}

/// On each return to the foreground: the session upkeep at once, the
/// counters marked stale, the catalogs rechecked against their day and the
/// settings synced, so a long stay in the background leaves nothing stale.
fn use_resume_upkeep(
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    upgrade_required: UpgradeRequired,
) {
    let catalog_cache: CatalogCache = use_context();
    let mut counts: Signal<Option<CachedCounts>> = use_context();
    let mut my_counts: Signal<Option<CachedMyCounts>> = use_context();
    let theme: Signal<ThemeConfig> = use_context();
    let game_colors: Signal<GameColors> = use_context();
    use_on_resume(move || {
        tracing::debug!("app resumed");
        spawn(upkeep_once(session, client, upgrade_required.0));
        if let Some(c) = counts.write().as_mut() {
            c.expire();
        }
        if let Some(c) = my_counts.write().as_mut() {
            c.expire();
        }
        catalog_cache.prefetch_public(client);
        if let Some(current) = session.peek().clone() {
            catalog_cache.ensure_deck_tags(client, current);
        }
        settings_sync::sync_settings(session, client, theme, game_colors);
    });
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Timelike};

    use super::*;

    #[test]
    fn a_flavor_card_expires_at_the_top_of_the_next_hour() {
        let at = |h, m, s| {
            Utc.with_ymd_and_hms(2026, 10, 30, h, m, s)
                .unwrap()
                .with_nanosecond(789_000_000)
                .unwrap()
        };
        assert_eq!(next_hour(at(12, 34, 56)), at(13, 0, 0));
        assert_eq!(next_hour(at(12, 0, 0)), at(13, 0, 0));
        assert_eq!(next_hour(at(12, 59, 59)), at(13, 0, 0));
    }

    #[test]
    fn a_flavor_card_fetched_at_the_end_of_time_never_expires() {
        assert_eq!(
            next_hour(DateTime::<Utc>::MAX_UTC),
            DateTime::<Utc>::MAX_UTC
        );
    }
}
