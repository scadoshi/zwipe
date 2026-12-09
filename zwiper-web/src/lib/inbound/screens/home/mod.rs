//! Home: the shared [`HomeBoard`] under the page title.
//!
//! What the screen knows and does is `zwipe_ui::screens::home`; this file
//! performs its effects, keeping the root's caches current as replies land,
//! and maps where it sends the user to the web's routes.

pub mod hero;

use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Utc};
use components::{HomeBoard, ThemeConfig};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use zwipe_client::ZwipeClient;
use zwipe_client::call::Dated;
use zwipe_client::user::home::{self as home_fixture, HomeFixture};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::models::settings::PipStyle;
use zwipe_ui::generation::Ticket;
use zwipe_ui::home::{Figures, Scope};
use zwipe_ui::screens::home::{
    self, Action, Age, Cached, CachedFigures, Destination, Effect, FlavorCard, State, view,
};
use zwipe_ui::telemetry::vocabulary::Screen;

use crate::domain::counts::CachedCounts;
use crate::inbound::caches::{CachedDecks, CachedHome};
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, open_and_record_hint};
use crate::inbound::chrome::toast::raise;
use crate::inbound::router::Route;
use crate::inbound::session::settings_sync;
use crate::inbound::shell::{DeckOpener, ScreenFrame};
use crate::inbound::telemetry;
use crate::outbound::counts_store::CountsStore;
use crate::outbound::scope_store::ScopeStore;
use crate::outbound::session_store::SessionStore;
use crate::outbound::storage::{BrowserStorage, Storage};

/// The browser storage key that picks which user Home's fixture stands for while `GET
/// /api/user/home` is not served: `full` (the default), `low` or `empty`.
pub const HOME_FIXTURE_KEY: &str = "zwipe.home-fixture";

/// Whether this page load has said hello. Home mounts again on every return
/// to it; the hello shows once per page load, the verify-email nudge on every
/// visit while the email is unverified.
static GREETED: AtomicBool = AtomicBool::new(false);

/// What the root keeps for Home, so a return draws it at once.
#[derive(Clone, Copy)]
struct Caches {
    counts: Signal<Option<CachedCounts>>,
    home: Signal<Option<CachedHome>>,
    flavor: Signal<Option<FlavorCard>>,
    decks: Signal<Option<CachedDecks>>,
}

impl Caches {
    /// What the caches hold for `session`'s user at `now`, for
    /// [`Action::Load`]. The scope is the one stored by the last visit.
    fn snapshot(self, session: Option<&Session>, now: DateTime<Utc>) -> Cached {
        let user = session.map(|s| s.user.id);
        let everybody = self.counts.peek().as_ref().map(|c| CachedFigures {
            figures: Figures::from(&c.metrics),
            age: if !c.is_live() {
                Age::Restored
            } else if c.is_stale(now) {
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
        let decks = self
            .decks
            .peek()
            .as_ref()
            .filter(|c| Some(c.user_id) == user)
            .map(|c| c.decks.clone());
        Cached {
            user,
            scope: ScopeStore::browser().load(),
            everybody,
            home: held.as_ref().and_then(|h| h.home.clone()),
            decks,
            flavor: self.flavor.peek().clone(),
            suggestions: held.and_then(|h| h.suggestions),
            now,
        }
    }

    /// Whether everybody's counters held were fetched this visit under a minute before `now`.
    fn everybody_fresh(self, now: DateTime<Utc>) -> bool {
        self.counts
            .peek()
            .as_ref()
            .is_some_and(|c| !c.is_stale(now))
    }

    /// Keeps `update` of the user's held Home call and suggestions.
    fn keep_home(self, user_id: uuid::Uuid, update: impl FnOnce(&mut CachedHome)) {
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
    theme: Signal<ThemeConfig>,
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
            Effect::FetchSettings => {
                settings_sync::sync_settings(self.session, self.client, self.theme, self.pip_style);
            }
            Effect::FetchCounts(ticket) => self.fetch_counts(ticket),
            Effect::FetchHome(ticket) => self.fetch_home(ticket),
            Effect::FetchDecks(ticket) => self.fetch_decks(ticket),
            Effect::FetchSuggestions(ticket) => self.fetch_suggestions(ticket),
            Effect::FetchFlavor(ticket) => self.fetch_flavor(ticket),
            Effect::OfferHint(hint) => {
                open_and_record_hint(hint, self.session, self.client, self.hint_open);
            }
            Effect::SaveScope(next) => ScopeStore::browser().save(next),
            Effect::MarkGreeted => GREETED.store(true, Ordering::Relaxed),
            Effect::Navigate(destination) => {
                if let Destination::Deck(deck_id) = destination {
                    self.opener.record(deck_id, Route::Home {});
                }
                self.navigator.push(route(destination));
            }
            Effect::Toast(raised) => raise(self.toast, &raised),
        }
    }

    /// The signed-in user's id, if any.
    fn user_id(self) -> Option<uuid::Uuid> {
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
        let Some(current) = session.peek().clone() else {
            return;
        };
        spawn(async move {
            let http = client.peek().clone();
            let action = match http.fetch_user(&current).await {
                Ok(fresh) => {
                    let latest = session.peek().clone();
                    if let Some(mut latest) = latest {
                        latest.user = fresh.clone();
                        SessionStore::browser().infallible_save(&latest);
                        session.set(Some(latest));
                    }
                    Action::UserLoaded {
                        ticket,
                        user: Box::new(fresh),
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

    /// Fetches everybody's counters into the cache and browser storage.
    fn fetch_counts(self, ticket: Ticket) {
        let client = self.client;
        let mut counts = self.caches.counts;
        spawn(async move {
            let http = client.peek().clone();
            match http.fetch_public_metrics_dated().await {
                Ok(Dated {
                    value: metrics,
                    made_at,
                }) => {
                    CountsStore::browser().save(&metrics);
                    let figures = Figures::from(&metrics);
                    counts.set(Some(CachedCounts::fetched(metrics, Utc::now(), made_at)));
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

    /// Fetches Home's call into the cache, its fixture picked by [`HOME_FIXTURE_KEY`].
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

    /// Fetches the hour's featured card into the cache. A failure keeps the last card.
    fn fetch_flavor(self, ticket: Ticket) {
        let client = self.client;
        let mut flavor = self.caches.flavor;
        spawn(async move {
            let http = client.peek().clone();
            let action = match http.featured_flavor().await {
                Ok(card) => {
                    let fetched = FlavorCard::fetched(card, Utc::now());
                    flavor.set(Some(fetched.clone()));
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

/// The fixture [`HOME_FIXTURE_KEY`] names, `Full` without one.
fn chosen_fixture() -> HomeFixture {
    BrowserStorage
        .read(HOME_FIXTURE_KEY)
        .and_then(|name| HomeFixture::from_name(&name))
        .unwrap_or_default()
}

/// The web's route for a place Home sends the user.
fn route(destination: Destination) -> Route {
    match destination {
        Destination::Decks => Route::DeckList {},
        Destination::Deck(deck_id) => Route::ViewDeck {
            deck_id,
            view: None,
        },
        Destination::CreateDeck => Route::CreateDeck {},
        Destination::Activity => Route::Activity {},
        Destination::Playstyle => Route::Playstyle {},
        Destination::Commanders | Destination::CommanderMaybeboard => Route::CommanderMaybeboard {},
        Destination::Card(slug) => Route::CardNamed {
            slug,
            open: None,
            printing: None,
        },
        Destination::Set(code) => Route::SetCards { code, swipe: None },
        Destination::Guide(slug) => Route::GuidePage {
            slug: slug.to_owned(),
        },
        Destination::About => Route::About {},
    }
}

/// Home. Each mount refreshes the user (warning while the email is
/// unverified, greeting once per page load otherwise), the settings (theme
/// and pips), the counters, Home's call, the decks, the suggested commander
/// and, once the hour's card has expired, the featured card, as the model asks.
#[component]
pub fn Home() -> Element {
    telemetry::use_telemetry_screen(Screen::Home);
    let session: Signal<Option<Session>> = use_context();
    let caches = Caches {
        counts: use_context(),
        home: use_context(),
        flavor: use_context(),
        decks: use_context(),
    };
    // Opening Home takes in what the caches hold, so the first render draws
    // it, and keeps what the model asks for to perform below.
    let mut opening = Vec::new();
    let model = use_signal(|| {
        let mut state = State::new();
        let cached = caches.snapshot(session.peek().as_ref(), Utc::now());
        opening = state.update(Action::Load(Box::new(cached)));
        state
    });
    let driver = Driver {
        model,
        navigator: use_navigator(),
        opener: use_context(),
        toast: use_toast(),
        authed: use_authed(),
        session,
        client: use_context(),
        hint_open: use_signal(|| false),
        theme: use_context(),
        pip_style: use_context(),
        caches,
    };

    use_hook(move || {
        for effect in opening {
            driver.perform(effect);
        }
    });

    // The hour's card is checked again whenever the session refreshes, not
    // only on mount.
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
        ScreenFrame {
            title: home::TITLE,
            // `?` opens the welcome, Home's own hint.
            on_hint: move |()| {
                let mut hint_open = driver.hint_open;
                hint_open.set(true);
            },
            div { class: "screen-content home-content web-home",
                div { class: "web-page web-home-page",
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
                            let everybody_fresh = caches.everybody_fresh(Utc::now());
                            driver.dispatch(Action::PickScope { scope, everybody_fresh });
                        },
                        on_open: move |to| driver.dispatch(Action::Open(to)),
                        on_retry_home: move |()| driver.dispatch(Action::RetryHome),
                        on_retry_decks: move |()| driver.dispatch(Action::RetryDecks),
                    }
                }
            }
        }
        OneTimeHintDialog { hint: OneTimeHint::FirstLogin, open: driver.hint_open }
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn every_destination_has_the_web_route() {
        let deck_id = Uuid::nil();
        let cases = [
            (Destination::Decks, Route::DeckList {}),
            (
                Destination::Deck(deck_id),
                Route::ViewDeck {
                    deck_id,
                    view: None,
                },
            ),
            (Destination::CreateDeck, Route::CreateDeck {}),
            (Destination::Activity, Route::Activity {}),
            (Destination::Playstyle, Route::Playstyle {}),
            (Destination::Commanders, Route::CommanderMaybeboard {}),
            (
                Destination::CommanderMaybeboard,
                Route::CommanderMaybeboard {},
            ),
            (
                Destination::Card("sol-ring".to_owned()),
                Route::CardNamed {
                    slug: "sol-ring".to_owned(),
                    open: None,
                    printing: None,
                },
            ),
            (
                Destination::Set("dsc".to_owned()),
                Route::SetCards {
                    code: "dsc".to_owned(),
                    swipe: None,
                },
            ),
            (
                Destination::Guide("swiping"),
                Route::GuidePage {
                    slug: "swiping".to_owned(),
                },
            ),
            (Destination::About, Route::About {}),
        ];
        for (destination, expected) in cases {
            assert_eq!(route(destination), expected);
        }
    }
}
