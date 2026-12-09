//! Home: the shared [`HomeBoard`](components::HomeBoard) under the screen title.
//!
//! What the screen knows and does is `zwipe_ui::screens::home`; this file
//! performs its effects, keeping the caches above the router current as
//! replies land, and maps where it sends the user to the app's routes.

use std::sync::atomic::{AtomicBool, Ordering};

use chrono::Utc;
use components::{HomeBoard, ScreenTitle, ThemeConfig, Toasts, use_toast};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use web_time::Instant;
use zwipe_client::ZwipeClient;
use zwipe_client::call::Dated;
use zwipe_client::user::home::{self as home_fixture, HomeFixture};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::domain::user::settings::PipStyle;
use zwipe_ui::generation::Ticket;
use zwipe_ui::hint::guide::{self, GuideBase};
use zwipe_ui::home::{Figures, Scope};
use zwipe_ui::screens::home::{
    self, Action, Age, Cached, CachedFigures, Destination, Effect, State, view,
};

use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::auth::session_upkeep::FlavorCard;
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::home_call::CachedHome;
use crate::inbound::components::home_decks::CachedDecks;
use crate::inbound::components::home_hero::CachedCounts;
use crate::inbound::components::navigation::deck_opener::DeckOpener;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::vocabulary::Screen;
use crate::inbound::components::{settings_sync, ui_toast};
use crate::inbound::router::Router;
use crate::outbound::count_scope_store::CountScope;
use crate::outbound::counts_store::PersistCounts;
use crate::outbound::open_url;

/// Whether this launch has already greeted. Home remounts on every navigation
/// back to it, so the greeting needs somewhere to remember itself that
/// outlives the component.
static GREETED: AtomicBool = AtomicBool::new(false);

/// Which user Home's fixture stands for while `GET /api/user/home` is not
/// served, set at build time by `ZWIPE_HOME_FIXTURE`: `full` (the default),
/// `low` or `empty`.
const HOME_FIXTURE: Option<&str> = option_env!("ZWIPE_HOME_FIXTURE");

/// What Home keeps above the router, so a return draws it at once.
#[derive(Clone, Copy)]
struct Caches {
    counts: Signal<Option<CachedCounts>>,
    home: Signal<Option<CachedHome>>,
    flavor: Signal<Option<FlavorCard>>,
    scope: Signal<CountScope>,
    decks: Signal<Option<CachedDecks>>,
}

impl Caches {
    /// What the caches hold for `session`'s user now, for [`Action::Load`].
    fn snapshot(self, session: Option<&Session>) -> Cached {
        let user = session.map(|s| s.user.id);
        let everybody = self.counts.peek().as_ref().map(|c| CachedFigures {
            figures: Figures::from(&c.metrics),
            age: if c.fetched_at.is_none() {
                Age::Restored
            } else if c.is_stale() {
                Age::Stale
            } else {
                Age::Fresh
            },
            made_at: c.made_at,
        });
        let held = self
            .home
            .peek()
            .as_ref()
            .filter(|c| Some(c.user_id) == user)
            .cloned();
        let flavor = self.flavor.peek().as_ref().map(|f| home::FlavorCard {
            card: f.card.clone(),
            expires_at: f.expires_at,
        });
        let decks = self
            .decks
            .peek()
            .as_ref()
            .filter(|c| Some(c.user_id) == user)
            .map(|c| c.decks.clone());
        Cached {
            user,
            scope: scope_of(*self.scope.peek()),
            everybody,
            home: held.as_ref().and_then(|h| h.home.clone()),
            decks,
            flavor,
            suggestions: held.and_then(|h| h.suggestions),
            now: Utc::now(),
        }
    }

    /// Whether everybody's counters held were fetched this launch under a minute ago.
    fn everybody_fresh(self) -> bool {
        self.counts.peek().as_ref().is_some_and(|c| !c.is_stale())
    }

    /// Keeps `update` of the user's held Home call and suggestions.
    fn keep_home(self, user_id: Uuid, update: impl FnOnce(&mut CachedHome)) {
        let mut cache = self.home;
        let mut held = cache
            .peek()
            .clone()
            .filter(|c| c.user_id == user_id)
            .unwrap_or(CachedHome {
                user_id,
                home: None,
                suggestions: None,
            });
        update(&mut held);
        cache.set(Some(held));
    }
}

/// Home's model with the handles that perform its effects. Copy, so every
/// handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    hint_open: Signal<bool>,
    opener: DeckOpener,
    theme_config: Signal<ThemeConfig>,
    pip_style: Signal<PipStyle>,
    caches: Caches,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        match effect {
            Effect::FetchUser(ticket) => self.fetch_user(ticket),
            Effect::FetchSettings => settings_sync::sync_settings(
                self.session,
                self.client,
                self.theme_config,
                self.pip_style,
            ),
            Effect::FetchCounts(ticket) => self.fetch_counts(ticket),
            Effect::FetchHome(ticket) => self.fetch_home(ticket),
            Effect::FetchDecks(ticket) => self.fetch_decks(ticket),
            Effect::FetchSuggestions(ticket) => self.fetch_suggestions(ticket),
            Effect::FetchFlavor(ticket) => self.fetch_flavor(ticket),
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(
                    hint.key(),
                    self.session,
                    self.client,
                    self.hint_open,
                );
            }
            Effect::SaveScope(next) => {
                let next = count_scope(next);
                next.infallible_save();
                let mut scope = self.caches.scope;
                scope.set(next);
            }
            Effect::MarkGreeted => GREETED.store(true, Ordering::Relaxed),
            Effect::Navigate(Destination::Guide(slug)) => {
                open_url::open(&guide::url(GuideBase::Phone, slug));
            }
            Effect::Navigate(destination) => {
                if let Destination::Deck(deck_id) = destination {
                    self.opener.record(deck_id, Router::Home {});
                }
                self.navigator.push(route(destination));
            }
            Effect::Toast(raised) => ui_toast::raise(self.toast, raised),
        }
    }

    /// The signed-in user's id, if any.
    fn user_id(self) -> Option<Uuid> {
        self.session.peek().as_ref().map(|s| s.user.id)
    }

    /// Refreshes the user in the session, then answers with the user or,
    /// when the refresh failed, the session's copy to greet instead.
    fn fetch_user(self, ticket: Ticket) {
        let Self {
            mut session,
            client,
            ..
        } = self;
        let Some(s) = session.peek().clone() else {
            return;
        };
        spawn(async move {
            let action = match client().fetch_user(&s).await {
                Ok(fresh_user) => {
                    let current = session.peek().clone();
                    if let Some(mut current) = current {
                        current.user = fresh_user.clone();
                        session.set(Some(current));
                    }
                    Action::UserLoaded {
                        ticket,
                        user: Box::new(fresh_user),
                        greeted: GREETED.load(Ordering::Relaxed),
                    }
                }
                Err(e) => {
                    tracing::warn!("home user fetch failed: {e}");
                    let cached = session.peek().as_ref().map(|s| Box::new(s.user.clone()));
                    Action::UserFailed {
                        ticket,
                        cached,
                        greeted: GREETED.load(Ordering::Relaxed),
                    }
                }
            };
            self.dispatch(action);
        });
    }

    /// Fetches everybody's counters into the cache and the saved copy.
    fn fetch_counts(self, ticket: Ticket) {
        let client = self.client;
        let mut counts = self.caches.counts;
        spawn(async move {
            match client().fetch_public_metrics_dated().await {
                Ok(Dated {
                    value: metrics,
                    made_at,
                }) => {
                    metrics.infallible_save();
                    let figures = Figures::from(&metrics);
                    counts.set(Some(CachedCounts {
                        metrics,
                        fetched_at: Some(Instant::now()),
                        made_at,
                    }));
                    self.dispatch(Action::CountsLoaded {
                        ticket,
                        figures,
                        made_at,
                    });
                }
                Err(e) => tracing::warn!("public counters not refreshed: {e}"),
            }
        });
    }

    /// Fetches Home's call into the cache, its fixture picked by [`HOME_FIXTURE`].
    fn fetch_home(self, ticket: Ticket) {
        let authed = self.authed;
        let caches = self.caches;
        let Some(user_id) = self.user_id() else {
            return;
        };
        home_fixture::choose(chosen_fixture());
        spawn(async move {
            let action = match authed
                .run_quiet("fetch_home", |c, s| async move { c.fetch_home(&s).await })
                .await
            {
                Some(home) => {
                    let held = home.clone();
                    caches.keep_home(user_id, |c| c.home = Some(held));
                    Action::HomeLoaded {
                        ticket,
                        home: Box::new(home),
                    }
                }
                None => Action::HomeFailed { ticket },
            };
            self.dispatch(action);
        });
    }

    /// Fetches the user's decks into the cache, as the fixture's user has them.
    fn fetch_decks(self, ticket: Ticket) {
        let authed = self.authed;
        let mut cache = self.caches.decks;
        let Some(user_id) = self.user_id() else {
            return;
        };
        let fixture = chosen_fixture();
        spawn(async move {
            let action = match authed
                .run_quiet("deck_profiles", |c, s| async move {
                    c.fetch_deck_profiles(&s).await
                })
                .await
            {
                Some(profiles) => {
                    let decks = view::recent_decks(&fixture.decks(profiles));
                    cache.set(Some(CachedDecks {
                        user_id,
                        decks: decks.clone(),
                    }));
                    Action::DecksLoaded { ticket, decks }
                }
                None => Action::DecksFailed { ticket },
            };
            self.dispatch(action);
        });
    }

    /// Fetches the suggested commander into the cache.
    fn fetch_suggestions(self, ticket: Ticket) {
        let authed = self.authed;
        let caches = self.caches;
        let Some(user_id) = self.user_id() else {
            return;
        };
        spawn(async move {
            let action = match authed
                .run_quiet("commander_suggestions", |c, s| async move {
                    c.commander_suggestions(home::SUGGESTIONS, &s).await
                })
                .await
            {
                Some(suggestions) => {
                    let held = suggestions.clone();
                    caches.keep_home(user_id, |c| c.suggestions = Some(held));
                    Action::SuggestionsLoaded {
                        ticket,
                        suggestions: Box::new(suggestions),
                    }
                }
                None => Action::SuggestionsFailed { ticket },
            };
            self.dispatch(action);
        });
    }

    /// Fetches the featured card: one shared server pick per UTC hour,
    /// cached until the top of the next hour and overwritten only on
    /// success, so a failed refetch keeps the last card.
    fn fetch_flavor(self, ticket: Ticket) {
        let client = self.client;
        let mut flavor = self.caches.flavor;
        spawn(async move {
            let action = match client().featured_flavor().await {
                Ok(card) => {
                    let entry = FlavorCard::new(card);
                    let fetched = home::FlavorCard {
                        card: entry.card.clone(),
                        expires_at: entry.expires_at,
                    };
                    flavor.set(Some(entry));
                    Action::FlavorLoaded {
                        ticket,
                        flavor: Box::new(fetched),
                    }
                }
                Err(e) => {
                    tracing::warn!("featured card fetch failed: {e}");
                    Action::FlavorFailed { ticket }
                }
            };
            self.dispatch(action);
        });
    }
}

/// The fixture [`HOME_FIXTURE`] names, `Full` without one.
fn chosen_fixture() -> HomeFixture {
    HOME_FIXTURE
        .and_then(HomeFixture::from_name)
        .unwrap_or_default()
}

/// The app's route for a place Home sends the user. A guide opens in the
/// browser instead, so it has no route; it falls back to the guide-less About.
fn route(destination: Destination) -> Router {
    match destination {
        Destination::Decks => Router::DeckList {},
        Destination::Deck(deck_id) => Router::ViewDeck {
            deck_id,
            view: None,
        },
        Destination::CreateDeck => Router::CreateDeck,
        Destination::Activity => Router::Activity {},
        Destination::Playstyle | Destination::Commanders => Router::SuggestedCommanders {},
        Destination::CommanderMaybeboard => Router::CommanderMaybeboard {},
        Destination::Card(slug) => Router::CardNamed { slug },
        Destination::Set(code) => Router::SetCards { code, swipe: None },
        Destination::Guide(_) | Destination::About => Router::About {},
    }
}

/// The model's scope for the app's stored one.
fn scope_of(scope: CountScope) -> Scope {
    match scope {
        CountScope::AllUsers => Scope::Everybody,
        CountScope::JustMe => Scope::OnlyMe,
    }
}

/// The app's stored scope for the model's.
fn count_scope(scope: Scope) -> CountScope {
    match scope {
        Scope::Everybody => CountScope::AllUsers,
        Scope::OnlyMe => CountScope::JustMe,
    }
}

/// Home screen.
#[component]
pub fn Home() -> Element {
    let session: Signal<Option<Session>> = use_context();
    let caches = Caches {
        counts: use_context(),
        home: use_context(),
        flavor: use_context(),
        scope: use_context(),
        decks: use_context(),
    };
    // Opening Home takes in what the caches hold, so a return draws it on
    // the first frame, and keeps what the model asks for to perform below.
    let mut opening = Vec::new();
    let model = use_signal(|| {
        let mut state = State::new();
        let cached = caches.snapshot(session.peek().as_ref());
        opening = state.update(Action::Load(Box::new(cached)));
        state
    });
    let driver = Driver {
        model,
        navigator: use_navigator(),
        toast: use_toast(),
        authed: use_authed(Screen::Home),
        opener: use_context(),
        session,
        client: use_context(),
        hint_open: use_signal(|| false),
        theme_config: use_context(),
        pip_style: use_context(),
        caches,
    };
    let mut first_login_hint_open = driver.hint_open;

    use_hook(move || {
        for effect in opening {
            driver.perform(effect);
        }
    });

    // Re-checks the featured card's expiry each time the session refreshes
    // (~60s), not only on mount; the fetch itself does not need the session.
    use_effect(move || {
        let _ = session();
        driver.dispatch(Action::CheckFlavor { now: Utc::now() });
    });

    let state = driver.model.read();
    let scope = state.scope();
    let activity = state.activity();
    let home_failed = state.home_failed();
    let week = state.week();
    let play_style = state.play_style();
    let hand = state.hand();
    let decks = state.decks();
    let explore = state.explore(Utc::now().date_naive());
    drop(state);

    rsx! {
        div { class: "screen",
            ScreenHeader {}
            div { class: "screen-content home-content",
                ScreenTitle { title: home::TITLE, on_hint: move |()| first_login_hint_open.set(true) }
                HomeBoard {
                    scope,
                    activity,
                    home_failed,
                    week,
                    play_style,
                    hand,
                    decks,
                    explore,
                    on_scope: move |scope: Scope| {
                        let everybody_fresh = caches.everybody_fresh();
                        driver.dispatch(Action::PickScope { scope, everybody_fresh });
                    },
                    on_open: move |to| driver.dispatch(Action::Open(to)),
                    on_retry_home: move |()| driver.dispatch(Action::RetryHome),
                    on_retry_decks: move |()| driver.dispatch(Action::RetryDecks),
                }
            }
            OneTimeHintDialog { open: first_login_hint_open, hint: OneTimeHint::FirstLogin }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_destination_has_the_app_route() {
        let deck_id = Uuid::nil();
        let cases = [
            (Destination::Decks, Router::DeckList {}),
            (
                Destination::Deck(deck_id),
                Router::ViewDeck {
                    deck_id,
                    view: None,
                },
            ),
            (Destination::CreateDeck, Router::CreateDeck),
            (Destination::Activity, Router::Activity {}),
            (Destination::Playstyle, Router::SuggestedCommanders {}),
            (Destination::Commanders, Router::SuggestedCommanders {}),
            (
                Destination::CommanderMaybeboard,
                Router::CommanderMaybeboard {},
            ),
            (
                Destination::Card("sol-ring".to_owned()),
                Router::CardNamed {
                    slug: "sol-ring".to_owned(),
                },
            ),
            (
                Destination::Set("dsc".to_owned()),
                Router::SetCards {
                    code: "dsc".to_owned(),
                    swipe: None,
                },
            ),
            (Destination::About, Router::About {}),
        ];
        for (destination, expected) in cases {
            assert_eq!(route(destination), expected);
        }
    }

    #[test]
    fn the_scope_round_trips_the_apps_stored_one() {
        for scope in [CountScope::AllUsers, CountScope::JustMe] {
            assert_eq!(count_scope(scope_of(scope)), scope);
            assert_eq!(scope_of(scope).label(), scope.label());
        }
    }

    #[test]
    fn the_fixture_defaults_to_the_full_user() {
        assert_eq!(
            HomeFixture::from_name("nope").unwrap_or_default(),
            HomeFixture::Full
        );
    }
}
