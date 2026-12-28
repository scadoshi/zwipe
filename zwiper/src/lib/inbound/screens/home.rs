//! Home: the counts line, the hand of cards, Recent decks with What's new,
//! the Playstyle colors bar and the week chart.
//!
//! What the screen knows and does is `zwipe_ui::screens::home`, and what it
//! draws is `components::HomePage`, the web's Home too; this file performs
//! the model's effects, keeping the caches above the router current as
//! replies land, and maps its destinations to the app's routes.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{Local, Utc};
use components::{
    HandLiftGo, HandLiftLabel, HomePage, ThemeConfig, Toasts, use_kept_scroll, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use web_time::Instant;
use zwipe_client::ZwipeClient;
use zwipe_client::call::Dated;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::domain::user::settings::GameColors;
use zwipe_ui::changelog::ChangelogCache;
use zwipe_ui::generation::Ticket;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::home::{Figures, Scope};
use zwipe_ui::screens::home::{
    self, Action, Age, Cached, CachedFigures, DeckShape, Destination, Effect, Hand, HandCard,
    HeldHand, KeptSections, KeptWeek, RecentDecks, SetCard, State,
};

use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::auth::session_upkeep::FlavorCard;
use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::home_decks::CachedHand;
use crate::inbound::components::home_hero::{CachedCounts, CachedMyCounts};
use crate::inbound::components::home_play_style::CachedPlayStyle;
use crate::inbound::components::navigation::deck_opener::DeckOpener;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::Screen;
use crate::inbound::components::{settings_sync, ui_toast};
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::components::card_info::CardDetailsSheet;
use crate::inbound::screens::deck::card::components::image_preview::ImagePreview;
use crate::outbound::count_scope_store::CountScope;
use crate::outbound::counts_store::PersistCounts;
use crate::outbound::hand_places_store;

/// Whether this launch has already greeted. Home remounts on every navigation
/// back to it, so the greeting needs somewhere to remember itself that
/// outlives the component.
static GREETED: AtomicBool = AtomicBool::new(false);

/// What Home scrolls with, so Back to it finds it where it was.
const HOME_SCROLLERS: [&str; 1] = [".home-page"];

/// What Home keeps above the router, so a return draws it at once.
#[derive(Clone, Copy)]
struct Caches {
    counts: Signal<Option<CachedCounts>>,
    my_counts: Signal<Option<CachedMyCounts>>,
    play_style: Signal<Option<CachedPlayStyle>>,
    flavor: Signal<Option<FlavorCard>>,
    scope: Signal<CountScope>,
    hand: Signal<Option<CachedHand>>,
}

impl Caches {
    /// What the caches hold for `session`'s user now, for [`Action::Load`].
    /// `active` is whether `usage` counted a swipe or a search.
    fn snapshot(self, session: Option<&Session>, usage: Signal<UsageBuffer>) -> Cached {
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
        });
        let mine = self
            .my_counts
            .peek()
            .as_ref()
            .filter(|c| Some(c.user_id) == user)
            .map(|c| CachedFigures {
                figures: Figures::from(&c.metrics),
                age: if c.is_stale() { Age::Stale } else { Age::Fresh },
            });
        let play_style = self
            .play_style
            .peek()
            .as_ref()
            .filter(|c| Some(c.user_id) == user)
            .map(|c| c.summary.clone());
        let flavor = self.flavor.peek().as_ref().map(|f| home::FlavorCard {
            card: f.card.clone(),
            expires_at: f.expires_at,
        });
        let decks = components::known_decks::peek_listed(user);
        let hand = self
            .hand
            .peek()
            .as_ref()
            .filter(|c| Some(c.user_id) == user)
            .map(|c| c.hand.clone());
        Cached {
            user,
            scope: scope_of(*self.scope.peek()),
            active: usage.peek().is_active(),
            everybody,
            mine,
            play_style,
            flavor,
            decks,
            hand,
            places: remembered_places(user),
            sections: user.and_then(remembered_sections),
            deck_rows: user.and_then(remembered_deck_rows),
            now: Utc::now(),
        }
    }

    /// Whether everybody's counters held were fetched this launch under a minute ago.
    fn everybody_fresh(self) -> bool {
        self.counts.peek().as_ref().is_some_and(|c| !c.is_stale())
    }

    /// Whether the user's own counters held are theirs and under a minute
    /// old.
    fn mine_fresh(self, session: Option<&Session>) -> bool {
        let user = session.map(|s| s.user.id);
        self.my_counts
            .peek()
            .as_ref()
            .is_some_and(|c| Some(c.user_id) == user && !c.is_stale())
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
            Effect::Navigate(destination) => {
                if let Destination::Deck(deck_id) = destination {
                    self.opener.record(deck_id, Router::Home {});
                }
                if let Some(to) = route(destination) {
                    self.navigator.push(to);
                }
            }
            Effect::Toast(raised) => ui_toast::raise(self.toast, raised),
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

    /// Applies fresh settings, so the theme stays current mid-session.
    fn fetch_settings(self) {
        settings_sync::sync_settings(
            self.session,
            self.client,
            self.theme_config,
            self.game_colors,
        );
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
                    fetched_at: Instant::now(),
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

    /// Fetches the featured card, one server pick per UTC hour that everyone
    /// sees, cached until the top of the next hour and overwritten only on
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

    /// Fetches the last deck's commander, the printing `card_id`.
    fn fetch_commander(self, ticket: Ticket, card_id: Uuid) {
        let client = self.client;
        spawn(async move {
            let card = client()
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
            let http = client();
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

/// The app's route for a place Home sends the user, if the app has one.
/// The app has no guide pages, so its Explore offers none.
fn route(destination: Destination) -> Option<Router> {
    let to = match destination {
        Destination::Deck(deck_id) => Router::ViewDeck {
            deck_id,
            view: None,
        },
        Destination::CreateDeck => Router::CreateDeck,
        // Commanders holds both the maybeboard and the suggested list, so both cards open it.
        Destination::Commanders | Destination::CommanderMaybeboard => Router::Commanders {},
        Destination::Playstyle => Router::Playstyle {},
        Destination::Activity => Router::Activity {},
        Destination::Card { slug, id } => Router::CardPrinting { slug, id },
        Destination::Set(code) => Router::SetCards { code, swipe: None },
        Destination::Changelog => Router::About {},
        Destination::Guide(_) => return None,
    };
    Some(to)
}

/// A destination's address for its link, empty where the app has no route.
fn href(destination: Destination) -> String {
    route(destination).map_or_default(|to| to.to_string())
}

/// The model's scope for the app's stored one.
fn scope_of(scope: CountScope) -> Scope {
    match scope {
        CountScope::AllUsers => Scope::Everybody,
        CountScope::JustMe => Scope::OnlyMe,
    }
}

/// The places this launch last read from or wrote to the store, with their user, so a visit
/// reads the store once and one that deals the same hand writes nothing.
static KEPT_PLACES: Mutex<Option<(Option<Uuid>, Vec<usize>)>> = Mutex::new(None);

/// The places of the hand `user` was last dealt, from this launch's copy or else the store.
fn remembered_places(user: Option<Uuid>) -> Option<Vec<usize>> {
    let mut kept = KEPT_PLACES.lock().ok()?;
    if let Some((owner, places)) = kept.as_ref()
        && *owner == user
    {
        return Some(places.clone());
    }
    let places = hand_places_store::restored(user)?;
    *kept = Some((user, places.clone()));
    Some(places)
}

/// The sections this launch last read from or wrote to the store, with their user, as [`KEPT_PLACES`] holds the places.
static KEPT_SECTIONS: Mutex<Option<(Uuid, KeptSections)>> = Mutex::new(None);

/// The sections `user`'s Home last had, from this launch's copy or else the store.
fn remembered_sections(user: Uuid) -> Option<KeptSections> {
    let mut kept = KEPT_SECTIONS.lock().ok()?;
    if let Some((owner, sections)) = *kept
        && owner == user
    {
        return Some(sections);
    }
    let sections = hand_places_store::restored_sections(user)?;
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
    hand_places_store::infallible_save_sections(user, sections);
    *kept = Some((user, sections));
}

/// The rows of Recent decks this launch last read from or wrote to the store, with their user, as [`KEPT_PLACES`] holds the places.
static KEPT_DECK_ROWS: Mutex<Option<(Uuid, usize)>> = Mutex::new(None);

/// How many rows `user`'s Recent decks last stood, from this launch's copy or else the store.
fn remembered_deck_rows(user: Uuid) -> Option<usize> {
    let mut kept = KEPT_DECK_ROWS.lock().ok()?;
    if let Some((owner, rows)) = *kept
        && owner == user
    {
        return Some(rows);
    }
    let rows = hand_places_store::restored_deck_rows(user)?;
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
    hand_places_store::infallible_save_deck_rows(user, rows);
    *kept = Some((user, rows));
}

/// The shapes of Recent decks' rows this launch last read from or wrote to the store, with their user, as [`KEPT_PLACES`] holds the places.
static KEPT_DECK_SHAPES: Mutex<Option<(Uuid, Vec<DeckShape>)>> = Mutex::new(None);

/// The shapes of the rows `user`'s Recent decks last stood, from this launch's copy or else the store.
fn remembered_deck_shapes(user: Uuid) -> Option<Vec<DeckShape>> {
    let mut kept = KEPT_DECK_SHAPES.lock().ok()?;
    if let Some((owner, shapes)) = kept.as_ref()
        && *owner == user
    {
        return Some(shapes.clone());
    }
    let shapes = hand_places_store::restored_deck_shapes(user)?;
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
    hand_places_store::infallible_save_deck_shapes(user, &shapes);
    *kept = Some((user, shapes));
}

/// Whether the week had a swipe, as this launch last read it from or wrote it to the store, with its user, as [`KEPT_PLACES`] holds the places.
static KEPT_WEEK: Mutex<Option<(Uuid, KeptWeek)>> = Mutex::new(None);

/// Whether `user`'s week last had a swipe, from this launch's copy or else the store.
fn remembered_week(user: Uuid) -> Option<KeptWeek> {
    let mut kept = KEPT_WEEK.lock().ok()?;
    if let Some((owner, week)) = *kept
        && owner == user
    {
        return Some(week);
    }
    let week = hand_places_store::restored_week(user)?;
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
    hand_places_store::infallible_save_week(user, week);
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
    hand_places_store::infallible_save(next.0, &next.1);
    *kept = Some(next);
}

/// The app's stored scope for the model's.
fn count_scope(scope: Scope) -> CountScope {
    match scope {
        Scope::Everybody => CountScope::AllUsers,
        Scope::OnlyMe => CountScope::JustMe,
    }
}

/// Home. Each mount refreshes the user (then greets), the settings, the
/// counters, the decks, the playstyle summary, the hand's cards and, once
/// the hour's card has expired, the featured card, as the model asks.
#[component]
pub fn Home() -> Element {
    let session: Signal<Option<Session>> = use_context();
    let changelog: Signal<ChangelogCache> = use_context();
    let caches = Caches {
        counts: use_context(),
        my_counts: use_context(),
        play_style: use_context(),
        flavor: use_context(),
        scope: use_context(),
        hand: use_context(),
    };
    let usage: Signal<UsageBuffer> = use_context();
    // Opening Home takes in what the caches hold, so a return draws it on
    // the first frame, and keeps what the model asks for to perform below.
    let mut opening = Vec::new();
    let model = use_signal(|| {
        let mut state = State::new();
        let cached = caches.snapshot(session.peek().as_ref(), usage);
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
        game_colors: use_context(),
        caches,
        catalog: use_context(),
        newest_set: use_hook(|| CopyValue::new(None)),
    };
    let mut first_login_hint_open = driver.hint_open;
    let mut hint: Signal<Option<HintTopic>> = use_context();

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

    // The hour's card is checked again each time the session refreshes,
    // not only on mount.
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
    let explore = home::explore(changelog.read().shown(), None);

    // The hand card being inspected: the card the lift draws, and the hand's card its chips and
    // its button come from, which stays while the lift sets down.
    let mut lifted: Signal<Option<(ScryfallData, usize)>> = use_signal(|| None);
    let lift_dismissing = use_signal(|| false);
    let mut inspected: Signal<Option<HandCard>> = use_signal(|| None);
    let check_flavor = move |()| driver.dispatch(Action::CheckFlavor { now: Utc::now() });
    // The card whose details drawer shows over Home, kept while it slides shut.
    let mut details: Signal<Option<Card>> = use_signal(|| None);
    let mut details_open = use_signal(|| false);
    // The featured card's Card details opens its details over Home; every other card's button
    // goes to its page.
    let mut go = move |destination: Destination| {
        let Destination::Card { id, .. } = destination else {
            driver.dispatch(Action::Go(destination));
            return;
        };
        let Hand::Dealt { cards } = driver.model.peek().hand() else {
            return;
        };
        if let Some(held) = cards.into_iter().find(|c| c.card.scryfall_data.id == id) {
            details.set(Some(held.card));
            details_open.set(true);
        }
    };

    rsx! {
        div { class: "screen",
            ScreenHeader { title: home::TITLE, on_hint: move |()| first_login_hint_open.set(true) }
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
                    href: Callback::new(href),
                    on_hint: move |()| first_login_hint_open.set(true),
                    on_go: go,
                    on_inspect: move |card: HandCard| {
                        lifted.set(Some((card.card.scryfall_data.clone(), 0)));
                        inspected.set(Some(card));
                    },
                    on_flavor_expired: check_flavor,
                    on_scope: move |scope| {
                        let mine_fresh = caches.mine_fresh(session.peek().as_ref());
                        let everybody_fresh = caches.everybody_fresh();
                        driver.dispatch(Action::PickScope { scope, mine_fresh, everybody_fresh });
                    },
                    on_retry_counts: move |()| driver.dispatch(Action::RetryCounts),
                    on_retry_decks: move |()| driver.dispatch(Action::RetryDecks),
                    on_retry_play_style: move |()| driver.dispatch(Action::RetryPlayStyle),
                    on_retry_week: move |()| driver.dispatch(Action::RetryWeek),
                    on_colors_info: move |()| hint.set(Some(HintTopic::HomeColors)),
                }
            }
            ImagePreview {
                card: lifted,
                dismissing: lift_dismissing,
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
            if let Some(card) = details() {
                CardDetailsSheet { open: details_open, card }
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
        for (destination, want) in [
            (
                Destination::Deck(deck_id),
                Some(Router::ViewDeck {
                    deck_id,
                    view: None,
                }),
            ),
            (Destination::CreateDeck, Some(Router::CreateDeck)),
            (Destination::Commanders, Some(Router::Commanders {})),
            (
                Destination::CommanderMaybeboard,
                Some(Router::Commanders {}),
            ),
            (Destination::Playstyle, Some(Router::Playstyle {})),
            (Destination::Activity, Some(Router::Activity {})),
            (
                Destination::Card {
                    slug: "sol-ring".to_owned(),
                    id: deck_id,
                },
                Some(Router::CardPrinting {
                    slug: "sol-ring".to_owned(),
                    id: deck_id,
                }),
            ),
            (
                Destination::Set("dsk".to_owned()),
                Some(Router::SetCards {
                    code: "dsk".to_owned(),
                    swipe: None,
                }),
            ),
            (Destination::Changelog, Some(Router::About {})),
            (Destination::Guide("swiping"), None),
        ] {
            assert_eq!(route(destination.clone()), want, "{destination:?}");
        }
    }

    #[test]
    fn the_scope_round_trips_the_apps_stored_one() {
        for scope in [CountScope::AllUsers, CountScope::JustMe] {
            assert_eq!(count_scope(scope_of(scope)), scope);
            assert_eq!(scope_of(scope).label(), scope.label());
        }
    }
}
