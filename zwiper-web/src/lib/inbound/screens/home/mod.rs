//! Home: the counts line, the hand of cards, Recent decks beside Explore, the Playstyle colors bar and the week chart.
//!
//! What the screen knows and does is `zwipe_ui::screens::home`, and what it draws is
//! `components::HomePage`, the app's Home too; this file performs the model's effects, keeping
//! the root's caches current as replies land, and maps its destinations to the web's routes.

pub mod hero;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Local, Utc};
use components::{HAND_REFOCUS, HandLiftGo, HandLiftLabel, HomePage, use_kept_scroll};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_client::call::Dated;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::user::models::settings::GameColors;
use zwipe_ui::changelog::ChangelogCache;
use zwipe_ui::generation::Ticket;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::home::Figures;
use zwipe_ui::screens::home::{
    self, Action, Age, Cached, CachedFigures, DeckShape, Destination, Effect, FlavorCard, Hand,
    HandCard, HeldHand, KeptSections, KeptWeek, RecentDecks, SetCard, State,
};
use zwipe_ui::shortcuts::CardReadKey;
use zwipe_ui::telemetry::SharedUsageBuffer;
use zwipe_ui::telemetry::vocabulary::Screen;

use crate::domain::counts::CachedCounts;
use crate::inbound::caches::{CachedHand, CachedMyCounts, CachedPlayStyle};
use crate::inbound::cards::card_grid::{CardGridHost, use_card_grid, use_card_keys};
use crate::inbound::cards::image_preview::ImagePreview;
use crate::inbound::cards::send_to::{SendToHost, use_send_to};
use crate::inbound::catalog::CatalogCache;
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, open_and_record_hint};
use crate::inbound::chrome::shortcuts::ShortcutsScreen;
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::chrome::toast::raise;
use crate::inbound::router::Route;
use crate::inbound::session::ensure_fresh::ensure_fresh;
use crate::inbound::session::settings_sync;
use crate::inbound::shell::{DeckOpener, ScreenFrame};
use crate::inbound::telemetry;
use crate::outbound::counts_store::CountsStore;
use crate::outbound::hand_places_store::HandPlacesStore;
use crate::outbound::scope_store::ScopeStore;
use crate::outbound::session_store::SessionStore;

/// Whether this page load has said hello. Home mounts again on every return
/// to it; the hello shows once per page load, the verify-email nudge on every
/// visit while the email is unverified.
static GREETED: AtomicBool = AtomicBool::new(false);

/// What Home scrolls with, so Back to it finds it where it was.
const HOME_SCROLLERS: [&str; 1] = [".home-page"];

/// What the root keeps for Home, so a return draws it at once.
#[derive(Clone, Copy)]
struct Caches {
    counts: Signal<Option<CachedCounts>>,
    my_counts: Signal<Option<CachedMyCounts>>,
    play_style: Signal<Option<CachedPlayStyle>>,
    flavor: Signal<Option<FlavorCard>>,
    hand: Signal<Option<CachedHand>>,
}

impl Caches {
    /// What the caches hold for `session`'s user at `now`, for
    /// [`Action::Load`]. The scope is the one stored by the last visit, and
    /// `active` is whether `usage` counted a swipe or a search.
    fn snapshot(
        self,
        session: Option<&Session>,
        usage: Signal<SharedUsageBuffer>,
        now: DateTime<Utc>,
    ) -> Cached {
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
        });
        let mine = self
            .my_counts
            .peek()
            .as_ref()
            .filter(|c| Some(c.user_id) == user)
            .map(|c| CachedFigures {
                figures: Figures::from(&c.metrics),
                age: if user.is_some_and(|id| c.is_fresh_for(id, now)) {
                    Age::Fresh
                } else {
                    Age::Stale
                },
            });
        let play_style = self
            .play_style
            .peek()
            .as_ref()
            .filter(|c| Some(c.user_id) == user)
            .map(|c| c.summary.clone());
        let decks = components::known_decks::peek_listed(user);
        let hand = self
            .hand
            .peek()
            .as_ref()
            .filter(|c| Some(c.user_id) == user)
            .map(|c| c.hand.clone());
        Cached {
            user,
            scope: ScopeStore::browser().load(),
            active: usage.peek().is_active(),
            everybody,
            mine,
            play_style,
            flavor: self.flavor.peek().clone(),
            decks,
            hand,
            places: remembered_places(user),
            sections: user.and_then(remembered_sections),
            deck_rows: user.and_then(remembered_deck_rows),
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

    /// Whether the user's own counters held are theirs and under a minute old at `now`.
    fn mine_fresh(self, session: Option<&Session>, now: DateTime<Utc>) -> bool {
        let user = session.map(|s| s.user.id);
        self.my_counts
            .peek()
            .as_ref()
            .is_some_and(|c| user.is_some_and(|id| c.is_fresh_for(id, now)))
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
    theme: Signal<components::ThemeConfig>,
    game_colors: Signal<GameColors>,
    caches: Caches,
    catalog: CatalogCache,
    /// The newest set card's ticket while it waits on the set catalog.
    newest_set: CopyValue<Option<Ticket>>,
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
            Effect::FetchSettings => self.fetch_settings(),
            Effect::FetchCounts(ticket) => self.fetch_counts(ticket),
            Effect::FetchMyCounts(ticket) => self.fetch_my_counts(ticket),
            Effect::FetchPlayStyle(ticket) => self.fetch_play_style(ticket),
            Effect::FetchDecks(ticket) => self.fetch_decks(ticket),
            Effect::FetchFlavor(ticket) => self.fetch_flavor(ticket),
            Effect::FetchCommander { ticket, card_id } => self.fetch_commander(ticket, card_id),
            Effect::FetchSuggested(ticket) => self.fetch_suggested(ticket),
            Effect::FetchMaybeboard(ticket) => self.fetch_maybeboard(ticket),
            Effect::FetchHome(ticket) => self.fetch_home(ticket),
            Effect::FetchNewestSet(ticket) => self.fetch_newest_set(ticket),
            Effect::KeepHand(held) => self.keep_hand(*held),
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

    /// Refreshes the user in the session, then answers with the user or,
    /// when the refresh failed, the session's copy to greet instead.
    fn fetch_user(self, ticket: Ticket) {
        let Self {
            mut session,
            client,
            ..
        } = self;
        if session.peek().is_none() {
            return;
        }
        spawn(async move {
            // The stored session holds no access token on a first load, so it is freshened
            // before the user is asked for.
            let fetched = match ensure_fresh(session, client).await {
                Ok(current) => {
                    let http = client.peek().clone();
                    http.fetch_user(&current).await
                }
                Err(e) => Err(e),
            };
            let action = match fetched {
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

    /// Applies fresh settings (see `session::settings_sync`).
    fn fetch_settings(self) {
        settings_sync::sync_settings(self.session, self.client, self.theme, self.game_colors);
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
                    self.dispatch(Action::CountsLoaded { ticket, figures });
                }
                Err(e) => {
                    tracing::warn!("public counters not refreshed: {e}");
                    self.dispatch(Action::CountsFailed { ticket });
                }
            }
        });
    }

    /// Fetches the user's own counters into the cache, reporting a failure
    /// without a toast and to the model, which says so on the page.
    fn fetch_my_counts(self, ticket: Ticket) {
        let authed = self.authed;
        let mut my_counts = self.caches.my_counts;
        let Some(user_id) = self.session.peek().as_ref().map(|s| s.user.id) else {
            return;
        };
        spawn(async move {
            if let Some(metrics) = authed
                .run_quiet("my_metrics", |c, s| async move { c.my_metrics(&s).await })
                .await
            {
                let figures = Figures::from(&metrics);
                my_counts.set(Some(CachedMyCounts {
                    user_id,
                    metrics,
                    fetched_at: Utc::now(),
                }));
                self.dispatch(Action::MyCountsLoaded { ticket, figures });
            } else {
                self.dispatch(Action::MyCountsFailed { ticket });
            }
        });
    }

    /// Fetches the playstyle summary into the cache, reporting a failure
    /// without a toast.
    fn fetch_play_style(self, ticket: Ticket) {
        let authed = self.authed;
        let mut play_style = self.caches.play_style;
        let Some(user_id) = self.session.peek().as_ref().map(|s| s.user.id) else {
            return;
        };
        spawn(async move {
            let action = match authed
                .run_quiet("play_style_summary", |c, s| async move {
                    c.play_style_summary(&s).await
                })
                .await
            {
                Some(summary) => {
                    play_style.set(Some(CachedPlayStyle {
                        user_id,
                        summary: summary.clone(),
                    }));
                    Action::PlayStyleLoaded { ticket, summary }
                }
                None => Action::PlayStyleFailed { ticket },
            };
            self.dispatch(action);
        });
    }

    /// Fetches the user's decks, reporting a failure without
    /// a toast.
    fn fetch_decks(self, ticket: Ticket) {
        let authed = self.authed;
        if self.session.peek().is_none() {
            return;
        }
        spawn(async move {
            let action = match authed
                .run_quiet("deck_profiles", |c, s| async move {
                    components::known_decks::note(s.user.id, c.fetch_deck_profiles(&s).await)
                })
                .await
            {
                Some(decks) => Action::DecksLoaded { ticket, decks },
                None => Action::DecksFailed { ticket },
            };
            self.dispatch(action);
        });
    }

    /// Fetches the hour's featured card into the cache. A failure keeps the
    /// last card.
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

    /// Fetches the last deck's commander, the printing `card_id`.
    fn fetch_commander(self, ticket: Ticket, card_id: Uuid) {
        let client = self.client;
        spawn(async move {
            let http = client.peek().clone();
            let card = http
                .fetch_card(card_id)
                .await
                .inspect_err(|e| tracing::warn!("home commander not fetched: {e}"))
                .ok()
                .map(Box::new);
            self.dispatch(Action::CommanderLoaded { ticket, card });
        });
    }

    /// Fetches the top commander suggestion.
    fn fetch_suggested(self, ticket: Ticket) {
        let authed = self.authed;
        spawn(async move {
            let reply = authed
                .run_quiet("home_suggestion", |c, s| async move {
                    c.commander_suggestions(1, &s).await
                })
                .await;
            self.dispatch(match reply {
                Some(reply) => Action::SuggestedLoaded {
                    ticket,
                    card: reply
                        .suggestions
                        .into_iter()
                        .next()
                        .map(|suggestion| Box::new(suggestion.card)),
                },
                None => Action::SuggestedFailed { ticket },
            });
        });
    }

    /// Fetches the commander maybeboard's newest entry.
    fn fetch_maybeboard(self, ticket: Ticket) {
        let authed = self.authed;
        spawn(async move {
            let reply = authed
                .run_quiet("home_maybeboard", |c, s| async move {
                    c.fetch_commander_maybeboard(&s).await
                })
                .await;
            self.dispatch(match reply {
                Some(cards) => Action::MaybeboardLoaded {
                    ticket,
                    card: cards.into_iter().next().map(Box::new),
                },
                None => Action::MaybeboardFailed { ticket },
            });
        });
    }

    /// Fetches the week's swipe outcomes, the most used card and the last card added.
    fn fetch_home(self, ticket: Ticket) {
        let authed = self.authed;
        spawn(async move {
            let reply = authed
                .run_quiet("home_own", |c, s| async move { c.home(&s).await })
                .await;
            self.dispatch(match reply {
                Some(home) => Action::HomeLoaded {
                    ticket,
                    home: Box::new(home),
                },
                None => Action::HomeFailed { ticket },
            });
        });
    }

    /// Asks for the newest set's card once the set catalog has answered, fetching the catalog
    /// when it is missing or old.
    fn fetch_newest_set(self, ticket: Ticket) {
        let mut waiting = self.newest_set;
        waiting.set(Some(ticket));
        self.catalog.ensure_set_catalog(self.client);
        self.deal_newest_set();
    }

    /// Fetches the newest set's card for the ticket waiting, once the set catalog has answered.
    fn deal_newest_set(self) {
        // `None` when the catalog could not be fetched, `Some(None)` when it lists no such set.
        let Some(newest) = self
            .catalog
            .0
            .peek()
            .set_catalog
            .answer()
            .map(|catalog| catalog.map(|sets| home::newest_set(sets).cloned()))
        else {
            return;
        };
        let mut waiting = self.newest_set;
        let Some(ticket) = *waiting.peek() else {
            return;
        };
        waiting.set(None);
        let client = self.client;
        spawn(async move {
            let http = client.peek().clone();
            let action = match newest {
                Some(Some(set)) => match http.fetch_set_top_card(&set).await {
                    Ok(card) => Action::NewestSetLoaded {
                        ticket,
                        set: card.map(|card| {
                            Box::new(SetCard {
                                code: set.code,
                                name: set.name,
                                card,
                            })
                        }),
                    },
                    Err(e) => {
                        tracing::warn!("newest set card not fetched: {e}");
                        Action::NewestSetFailed { ticket }
                    }
                },
                Some(None) => Action::NewestSetLoaded { ticket, set: None },
                None => Action::NewestSetFailed { ticket },
            };
            self.dispatch(action);
        });
    }

    /// Keeps the settled hand for the next visit.
    fn keep_hand(self, hand: HeldHand) {
        let Some(user_id) = self.session.peek().as_ref().map(|s| s.user.id) else {
            return;
        };
        let mut cache = self.caches.hand;
        cache.set(Some(CachedHand { user_id, hand }));
    }
}

/// The places this page load last read from or wrote to the store, with their user, so a visit
/// reads the store once and one that deals the same hand writes nothing.
static KEPT_PLACES: Mutex<Option<(Option<Uuid>, Vec<usize>)>> = Mutex::new(None);

/// The places of the hand `user` was last dealt, from this page load's copy or else the store.
fn remembered_places(user: Option<Uuid>) -> Option<Vec<usize>> {
    let mut kept = KEPT_PLACES.lock().ok()?;
    if let Some((owner, places)) = kept.as_ref()
        && *owner == user
    {
        return Some(places.clone());
    }
    let places = HandPlacesStore::browser().load(user)?;
    *kept = Some((user, places.clone()));
    Some(places)
}

/// The sections this page load last read from or wrote to the store, with their user, as [`KEPT_PLACES`] holds the places.
static KEPT_SECTIONS: Mutex<Option<(Uuid, KeptSections)>> = Mutex::new(None);

/// The sections `user`'s Home last had, from this page load's copy or else the store.
fn remembered_sections(user: Uuid) -> Option<KeptSections> {
    let mut kept = KEPT_SECTIONS.lock().ok()?;
    if let Some((owner, sections)) = *kept
        && owner == user
    {
        return Some(sections);
    }
    let sections = HandPlacesStore::browser().load_sections(user)?;
    *kept = Some((user, sections));
    Some(sections)
}

/// Remembers `sections` as what `user`'s Home had, for the next visit's first paint.
fn remember_sections(user: Uuid, sections: KeptSections) {
    let Ok(mut kept) = KEPT_SECTIONS.lock() else {
        return;
    };
    if *kept == Some((user, sections)) {
        return;
    }
    HandPlacesStore::browser().save_sections(user, sections);
    *kept = Some((user, sections));
}

/// The rows of Recent decks this page load last read from or wrote to the store, with their user, as [`KEPT_PLACES`] holds the places.
static KEPT_DECK_ROWS: Mutex<Option<(Uuid, usize)>> = Mutex::new(None);

/// How many rows `user`'s Recent decks last stood, from this page load's copy or else the store.
fn remembered_deck_rows(user: Uuid) -> Option<usize> {
    let mut kept = KEPT_DECK_ROWS.lock().ok()?;
    if let Some((owner, rows)) = *kept
        && owner == user
    {
        return Some(rows);
    }
    let rows = HandPlacesStore::browser().load_deck_rows(user)?;
    *kept = Some((user, rows));
    Some(rows)
}

/// Remembers `rows` as how many `user`'s Recent decks stood, for the next visit's ghosts.
fn remember_deck_rows(user: Uuid, rows: usize) {
    let Ok(mut kept) = KEPT_DECK_ROWS.lock() else {
        return;
    };
    if *kept == Some((user, rows)) {
        return;
    }
    HandPlacesStore::browser().save_deck_rows(user, rows);
    *kept = Some((user, rows));
}

/// The shapes of Recent decks' rows this page load last read from or wrote to the store, with their user, as [`KEPT_PLACES`] holds the places.
static KEPT_DECK_SHAPES: Mutex<Option<(Uuid, Vec<DeckShape>)>> = Mutex::new(None);

/// The shapes of the rows `user`'s Recent decks last stood, from this page load's copy or else the store.
fn remembered_deck_shapes(user: Uuid) -> Option<Vec<DeckShape>> {
    let mut kept = KEPT_DECK_SHAPES.lock().ok()?;
    if let Some((owner, shapes)) = kept.as_ref()
        && *owner == user
    {
        return Some(shapes.clone());
    }
    let shapes = HandPlacesStore::browser().load_deck_shapes(user)?;
    *kept = Some((user, shapes.clone()));
    Some(shapes)
}

/// Remembers `shapes` as how `user`'s Recent decks stood, for the next visit's ghosts.
fn remember_deck_shapes(user: Uuid, shapes: Vec<DeckShape>) {
    let Ok(mut kept) = KEPT_DECK_SHAPES.lock() else {
        return;
    };
    if matches!(&*kept, Some((owner, held)) if *owner == user && *held == shapes) {
        return;
    }
    HandPlacesStore::browser().save_deck_shapes(user, &shapes);
    *kept = Some((user, shapes));
}

/// Whether the week had a swipe, as this page load last read it from or wrote it to the store, with its user, as [`KEPT_PLACES`] holds the places.
static KEPT_WEEK: Mutex<Option<(Uuid, KeptWeek)>> = Mutex::new(None);

/// Whether `user`'s week last had a swipe, from this page load's copy or else the store.
fn remembered_week(user: Uuid) -> Option<KeptWeek> {
    let mut kept = KEPT_WEEK.lock().ok()?;
    if let Some((owner, week)) = *kept
        && owner == user
    {
        return Some(week);
    }
    let week = HandPlacesStore::browser().load_week(user)?;
    *kept = Some((user, week));
    Some(week)
}

/// Remembers `week` as whether `user`'s had a swipe, for the next visit's loading chart.
fn remember_week(user: Uuid, week: KeptWeek) {
    let Ok(mut kept) = KEPT_WEEK.lock() else {
        return;
    };
    if *kept == Some((user, week)) {
        return;
    }
    HandPlacesStore::browser().save_week(user, week);
    *kept = Some((user, week));
}

/// Remembers `places` as the hand `user` was last dealt, for the next visit's loading hand.
fn remember_places(user: Option<Uuid>, places: Vec<usize>) {
    let Ok(mut kept) = KEPT_PLACES.lock() else {
        return;
    };
    let next = (user, places);
    if kept.as_ref() == Some(&next) {
        return;
    }
    HandPlacesStore::browser().save(next.0, &next.1);
    *kept = Some(next);
}

/// The web's route for a place Home sends the user. The suggested commanders
/// and the maybeboard share the Commanders page.
fn route(destination: Destination) -> Route {
    match destination {
        Destination::Deck(deck_id) => Route::ViewDeck {
            deck_id,
            view: None,
        },
        Destination::CreateDeck => Route::CreateDeck {},
        Destination::Commanders | Destination::CommanderMaybeboard => Route::Commanders {},
        Destination::Playstyle => Route::Playstyle {},
        Destination::Activity => Route::Activity {},
        Destination::Card { slug, id } => Route::CardPrinting {
            slug,
            id,
            open: None,
            printing: None,
        },
        Destination::Set(code) => Route::SetCards { code, swipe: None },
        Destination::Changelog => Route::About {},
        Destination::Guide(slug) => Route::GuidePage {
            slug: slug.to_owned(),
        },
    }
}

/// Home. Each mount refreshes the user (warning while the email is
/// unverified, greeting once per page load otherwise), the settings (theme
/// and pips), the counters, the decks, the playstyle summary, the hand's
/// cards and, once the hour's card has expired, the featured card, as the
/// model asks.
#[component]
pub fn Home() -> Element {
    telemetry::use_telemetry_screen(Screen::Home);
    let session: Signal<Option<Session>> = use_context();
    let changelog: Signal<ChangelogCache> = use_context();
    let caches = Caches {
        counts: use_context(),
        my_counts: use_context(),
        play_style: use_context(),
        flavor: use_context(),
        hand: use_context(),
    };
    let usage = telemetry::use_usage();
    // Opening Home takes in what the caches hold, so the first render draws
    // it, and keeps what the model asks for to perform below.
    let mut opening = Vec::new();
    let model = use_signal(|| {
        let mut state = State::new();
        let cached = caches.snapshot(session.peek().as_ref(), usage, Utc::now());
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
        game_colors: use_context(),
        caches,
        catalog: use_context(),
        newest_set: use_hook(|| CopyValue::new(None)),
    };
    let mut hint: Signal<Option<HintTopic>> = use_context();
    use_offer_shortcuts(ShortcutsScreen::Home);

    let listed = use_memo(move || driver.model.read().recent_decks() != RecentDecks::Loading);
    use_kept_scroll("home scroll", &HOME_SCROLLERS, listed.into());

    use_hook(move || {
        for effect in opening {
            driver.perform(effect);
        }
    });

    // The newest set's card waits on the set catalog, so it goes out once the catalog answers.
    use_effect(move || {
        let _ = driver.catalog.0.read();
        driver.deal_newest_set();
    });

    // The deck list read anywhere else on the page stands in for a load of Home's own that failed.
    use_effect(move || {
        let user = session.peek().as_ref().map(|s| s.user.id);
        if let Some(decks) = components::known_decks::listed(user) {
            driver.dispatch(Action::DecksListed { decks });
        }
    });

    // The hour's card is checked again whenever the session refreshes, not
    // only on mount.
    use_effect(move || {
        let _ = session();
        driver.dispatch(Action::CheckFlavor { now: Utc::now() });
    });

    let state = driver.model.read();
    let figures = state.figures();
    let counts_failed = state.counts_failed();
    let scope = state.scope();
    let hand = state.hand();
    let decks = state.recent_decks();
    let deck_ghosts = state.deck_ghosts();
    let play_style = state.play_style();
    let week = state.week(Local::now().date_naive());
    // The hand just dealt is what the next visit's loading hand stands for, once every source
    // of it has answered: a failed or unfinished load is not remembered as a short hand.
    let dealt = state.dealt_places();
    let sections = state.sections();
    let hand_unplaced = state.hand_unplaced();
    let kept = state.kept_sections();
    let kept_rows = state.kept_deck_rows();
    let kept_shapes = state.kept_deck_shapes();
    let kept_week = state.kept_week();
    drop(state);
    use_effect(use_reactive!(|dealt| {
        if let Some(places) = dealt {
            remember_places(session.peek().as_ref().map(|s| s.user.id), places);
        }
    }));
    use_effect(use_reactive!(|kept| {
        if let Some((user, kept)) = session.peek().as_ref().map(|s| s.user.id).zip(kept) {
            remember_sections(user, kept);
        }
    }));
    use_effect(use_reactive!(|kept_rows| {
        if let Some((user, rows)) = session.peek().as_ref().map(|s| s.user.id).zip(kept_rows) {
            remember_deck_rows(user, rows);
        }
    }));
    use_effect(use_reactive!(|kept_shapes| {
        if let Some((user, shapes)) = session.peek().as_ref().map(|s| s.user.id).zip(kept_shapes) {
            remember_deck_shapes(user, shapes);
        }
    }));
    use_effect(use_reactive!(|kept_week| {
        if let Some((user, week)) = session.peek().as_ref().map(|s| s.user.id).zip(kept_week) {
            remember_week(user, week);
        }
    }));
    // Whether the week loads with its key: as it last stood, or with one when none is remembered.
    let week_key = use_hook(|| {
        let user = session.peek().as_ref().map(|s| s.user.id);
        let today = Local::now().date_naive();
        user.and_then(remembered_week)
            .is_none_or(|kept| kept.swiped_by(today))
    });
    // The rows as they stood on the last visit, for this one's ghosts.
    let deck_shapes = use_hook(|| {
        let user = session.peek().as_ref().map(|s| s.user.id);
        user.and_then(remembered_deck_shapes).unwrap_or_default()
    });
    let explore = home::explore(changelog.read().shown(), Some(Local::now().date_naive()));

    // `?` opens the welcome, Home's own hint.
    let open_welcome = move |()| {
        let mut hint_open = driver.hint_open;
        hint_open.set(true);
    };

    // The hand card being inspected: the card the lift draws, and the hand's card its chips and
    // its button come from, which stays while the lift sets down.
    let mut lifted: Signal<Option<(ScryfallData, usize)>> = use_signal(|| None);
    let mut inspected: Signal<Option<HandCard>> = use_signal(|| None);
    let check_flavor = move |()| driver.dispatch(Action::CheckFlavor { now: Utc::now() });
    // The hand's cards answer the card keys as every card does: Printings, Send to, the other
    // face and the details open over Home as over a card grid.
    let hand_cards = use_memo(move || match driver.model.read().hand() {
        Hand::Dealt { cards } => cards.into_iter().map(|c| c.card).collect(),
        Hand::Loading | Hand::Remembered(_) => Vec::new(),
    });
    let send_to = use_send_to();
    let grid = use_card_grid(hand_cards, send_to);
    let card_keys = use_card_keys(&grid);
    // The featured card's Card details opens its details over Home, as `d` does; every other
    // card's button goes to its page.
    let go = move |destination: Destination| {
        if let Destination::Card { id, .. } = destination {
            grid.open_details(id);
        } else {
            driver.dispatch(Action::Go(destination));
        }
    };

    rsx! {
        // Home draws its own h1, in its header line.
        ScreenFrame {
            title: home::TITLE,
            on_hint: open_welcome,
            titled: true,
            div { class: "screen-content",
                HomePage {
                    figures,
                    counts_failed,
                    scope,
                    hand,
                    decks,
                    deck_ghosts,
                    deck_shapes,
                    explore,
                    play_style,
                    week,
                    week_key,
                    sections,
                    hand_unplaced,
                    href: Callback::new(|destination: Destination| route(destination).to_string()),
                    on_hint: open_welcome,
                    on_go: go,
                    on_inspect: move |card: HandCard| {
                        let face = grid.face_of(card.card.scryfall_data.id);
                        lifted.set(Some((card.card.scryfall_data.clone(), face)));
                        inspected.set(Some(card));
                    },
                    on_flavor_expired: check_flavor,
                    faces: Some(grid.shared_faces()),
                    on_card_key: move |(pressed, card): (CardReadKey, HandCard)| {
                        let face = grid.face_of(card.card.scryfall_data.id);
                        card_keys.press(pressed, card.card, face);
                    },
                    // The details drawer open over the hand follows the card the keys move to.
                    on_step: move |card: HandCard| grid.follow(card.card.scryfall_data.id),
                    on_scope: move |scope| {
                        let now = Utc::now();
                        let mine_fresh = caches.mine_fresh(session.peek().as_ref(), now);
                        let everybody_fresh = caches.everybody_fresh(now);
                        driver.dispatch(Action::PickScope { scope, mine_fresh, everybody_fresh });
                    },
                    on_retry_counts: move |()| driver.dispatch(Action::RetryCounts),
                    on_retry_decks: move |()| driver.dispatch(Action::RetryDecks),
                    on_retry_play_style: move |()| driver.dispatch(Action::RetryPlayStyle),
                    on_retry_week: move |()| driver.dispatch(Action::RetryWeek),
                    on_colors_info: move |()| hint.set(Some(HintTopic::HomeColors)),
                }
            }
        }
        ImagePreview {
            card: lifted,
            refocus: HAND_REFOCUS,
            above: inspected().map(|card| rsx! {
                HandLiftLabel { card, on_flavor_expired: check_flavor }
            }),
            below: inspected().map(|card| rsx! {
                HandLiftGo {
                    card,
                    on_go: move |destination| {
                        lifted.set(None);
                        go(destination);
                    },
                }
            }),
        }
        CardGridHost { grid }
        SendToHost { send_to }
        OneTimeHintDialog { hint: OneTimeHint::FirstLogin, open: driver.hint_open }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_destination_has_the_web_route() {
        let deck_id = Uuid::nil();
        for (destination, want) in [
            (
                Destination::Deck(deck_id),
                Route::ViewDeck {
                    deck_id,
                    view: None,
                },
            ),
            (Destination::CreateDeck, Route::CreateDeck {}),
            (Destination::Commanders, Route::Commanders {}),
            (Destination::CommanderMaybeboard, Route::Commanders {}),
            (Destination::Playstyle, Route::Playstyle {}),
            (Destination::Activity, Route::Activity {}),
            (
                Destination::Card {
                    slug: "sol-ring".to_owned(),
                    id: deck_id,
                },
                Route::CardPrinting {
                    slug: "sol-ring".to_owned(),
                    id: deck_id,
                    open: None,
                    printing: None,
                },
            ),
            (
                Destination::Set("dsk".to_owned()),
                Route::SetCards {
                    code: "dsk".to_owned(),
                    swipe: None,
                },
            ),
            (Destination::Changelog, Route::About {}),
            (
                Destination::Guide("swiping"),
                Route::GuidePage {
                    slug: "swiping".to_owned(),
                },
            ),
        ] {
            assert_eq!(route(destination.clone()), want, "{destination:?}");
        }
    }
}
