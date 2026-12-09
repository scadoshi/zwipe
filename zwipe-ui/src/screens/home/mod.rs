//! Home: the activity line with its You | All choice, this week and Playstyle, the hand of cards,
//! then Recent decks beside Explore. It also greets the user and offers the first-login hint.
//!
//! Everything personal comes in one call ([`Effect::FetchHome`]); everybody's counters, the deck
//! list, the featured card and the suggested commander each have their own. The client hands what
//! it holds above its screens to [`Action::Load`] as [`Cached`], the model asks for the rest, and
//! [`view`] works out what each part draws.

pub mod fan;
#[cfg(test)]
mod tests;
pub mod view;

use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::user::User;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::suggestions::{HttpCommanderSuggestions, HttpHome};

pub use self::view::{
    ActivityLine, Decks, ExploreEntry, Hand, HandCard, Level, Outcome, PlayStyle, RecentDeck,
    Segment, Slot, Stat, Thumb, Week, WeekDay,
};
use crate::generation::{Generation, Ticket};
use crate::home::{self, Figures, Scope, UserSource};
use crate::toast::Toast;

/// The screen's title.
pub const TITLE: &str = "Home";

/// The tag beside everybody's counters once they come from this launch.
pub const LIVE: &str = "Live";

/// The button that opens Create deck, which the first-login hint names.
pub const NEW_DECK: &str = "Create deck";

/// The line where This week and Playstyle go when Home's call failed and nothing is held.
pub const HOME_FAILED: &str = "Couldn't load your activity";

/// How many suggested commanders Home asks for: the first fills the hand and Explore.
pub const SUGGESTIONS: u32 = 1;

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Destination {
    /// The deck list.
    Decks,
    /// This deck.
    Deck(Uuid),
    /// Create deck.
    CreateDeck,
    /// Activity, from This week.
    Activity,
    /// Playstyle, from its widget and the pet card.
    Playstyle,
    /// The suggested commanders.
    Commanders,
    /// The commander maybeboard.
    CommanderMaybeboard,
    /// A card's page, by its name's slug.
    Card(String),
    /// A set's cards, by its code.
    Set(String),
    /// A guide, by its slug.
    Guide(&'static str),
    /// About, where the changelog is.
    About,
}

/// How old a client's copy of everybody's counters is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Age {
    /// Saved by the last launch: shown, not live, and asked for again.
    Restored,
    /// Fetched this launch under [`COUNTS_FRESH`](crate::timing::COUNTS_FRESH) ago: live, and not asked for again.
    Fresh,
    /// Fetched this launch longer ago: live, and asked for again.
    Stale,
}

/// Counters a client holds, with how old they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CachedFigures {
    /// The counters as figures.
    pub figures: Figures,
    /// How old they are.
    pub age: Age,
    /// When the server's copy was made, which an edge cache can put well
    /// before the fetch; `None` when it did not say.
    pub made_at: Option<DateTime<Utc>>,
}

/// The featured card a client holds, with when the server picks the next one.
#[derive(Debug, Clone, PartialEq)]
pub struct FlavorCard {
    /// The featured card.
    pub card: Card,
    /// The top of the UTC hour after it was fetched, when it goes stale.
    pub expires_at: DateTime<Utc>,
}

impl FlavorCard {
    /// `card` as fetched at `now`, expiring at the top of the next UTC hour, when the server picks again.
    #[must_use]
    pub fn fetched(card: Card, now: DateTime<Utc>) -> Self {
        Self {
            card,
            expires_at: home::next_hour(now),
        }
    }

    /// Whether the server has picked a new card by `now`.
    #[must_use]
    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        now >= self.expires_at
    }
}

/// What the client holds as Home opens, from its caches above the screens.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cached {
    /// The signed-in user's id. `None` fetches nothing that needs a session.
    pub user: Option<Uuid>,
    /// The scope the user last picked.
    pub scope: Scope,
    /// Everybody's counters, if any copy is held.
    pub everybody: Option<CachedFigures>,
    /// Home's call for the signed-in user, if a copy of theirs is held.
    pub home: Option<HttpHome>,
    /// The signed-in user's decks, if a copy of theirs is held.
    pub decks: Option<Vec<RecentDeck>>,
    /// The featured card, if one is held, expired or not.
    pub flavor: Option<FlavorCard>,
    /// The suggested commanders, if a copy of the user's is held.
    pub suggestions: Option<HttpCommanderSuggestions>,
    /// The time Home opens, for the featured card's expiry.
    pub now: DateTime<Utc>,
}

/// What a user does on Home, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Opens Home with what the client holds. Every fetch starts again, and replies to an earlier visit are dropped.
    Load(Box<Cached>),
    /// The user arrived for the fetch holding `ticket`. The client has already stored them in its session.
    UserLoaded {
        /// The ticket from the [`Effect::FetchUser`] this answers.
        ticket: Ticket,
        /// The user as the server has them now.
        user: Box<User>,
        /// Whether the client has said hello this launch.
        greeted: bool,
    },
    /// The user fetch holding `ticket` failed.
    UserFailed {
        /// The ticket from the [`Effect::FetchUser`] this answers.
        ticket: Ticket,
        /// The user the client's session holds, if any, to greet instead.
        cached: Option<Box<User>>,
        /// Whether the client has said hello this launch.
        greeted: bool,
    },
    /// Everybody's counters arrived for the fetch holding `ticket`. A failed fetch keeps the copy on screen, so the client sends nothing.
    CountsLoaded {
        /// The ticket from the [`Effect::FetchCounts`] this answers.
        ticket: Ticket,
        /// Everybody's counters.
        figures: Figures,
        /// When the server's copy was made, `None` when it did not say.
        made_at: Option<DateTime<Utc>>,
    },
    /// Home's call arrived for the fetch holding `ticket`.
    HomeLoaded {
        /// The ticket from the [`Effect::FetchHome`] this answers.
        ticket: Ticket,
        /// What it carries.
        home: Box<HttpHome>,
    },
    /// Home's call holding `ticket` failed. What is held stays on screen.
    HomeFailed {
        /// The ticket from the [`Effect::FetchHome`] this answers.
        ticket: Ticket,
    },
    /// The decks arrived for the fetch holding `ticket`.
    DecksLoaded {
        /// The ticket from the [`Effect::FetchDecks`] this answers.
        ticket: Ticket,
        /// Every deck of the user's, the most recently changed first.
        decks: Vec<RecentDeck>,
    },
    /// The deck fetch holding `ticket` failed. Decks already held stay on screen.
    DecksFailed {
        /// The ticket from the [`Effect::FetchDecks`] this answers.
        ticket: Ticket,
    },
    /// The suggested commanders arrived for the fetch holding `ticket`.
    SuggestionsLoaded {
        /// The ticket from the [`Effect::FetchSuggestions`] this answers.
        ticket: Ticket,
        /// The suggestions.
        suggestions: Box<HttpCommanderSuggestions>,
    },
    /// The suggestion fetch holding `ticket` failed: the hand and Explore go on without one.
    SuggestionsFailed {
        /// The ticket from the [`Effect::FetchSuggestions`] this answers.
        ticket: Ticket,
    },
    /// Fetches the featured card again if it has expired by `now` and no fetch is out. The clients send it each time the session refreshes.
    CheckFlavor {
        /// The time now.
        now: DateTime<Utc>,
    },
    /// The featured card arrived for the fetch holding `ticket`. The client has already stored it.
    FlavorLoaded {
        /// The ticket from the [`Effect::FetchFlavor`] this answers.
        ticket: Ticket,
        /// The card with its expiry.
        flavor: Box<FlavorCard>,
    },
    /// The featured card fetch holding `ticket` failed. The card already held stays.
    FlavorFailed {
        /// The ticket from the [`Effect::FetchFlavor`] this answers.
        ticket: Ticket,
    },
    /// Fetches Home's call again after it failed, from its Retry.
    RetryHome,
    /// Fetches the decks again after they failed, from Recent decks' Retry.
    RetryDecks,
    /// Shows these counters on the activity line: You or All.
    PickScope {
        /// The scope picked.
        scope: Scope,
        /// Whether the client holds everybody's counters from under [`COUNTS_FRESH`](crate::timing::COUNTS_FRESH) ago, so picking them asks for none.
        everybody_fresh: bool,
    },
    /// Goes to a place Home links to.
    Open(Destination),
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Fetches the user, stores them in the session, and answers with [`Action::UserLoaded`] or [`Action::UserFailed`] carrying this ticket.
    FetchUser(Ticket),
    /// Fetches the settings and applies the theme and pip style. Nothing answers; a failure only logs.
    FetchSettings,
    /// Fetches everybody's counters, stores them, and answers with [`Action::CountsLoaded`] carrying this ticket. A failure only logs.
    FetchCounts(Ticket),
    /// Fetches Home's call, stores it, and answers with [`Action::HomeLoaded`] or [`Action::HomeFailed`] carrying this ticket.
    FetchHome(Ticket),
    /// Fetches the user's decks, stores them, and answers with [`Action::DecksLoaded`] or [`Action::DecksFailed`] carrying this ticket.
    FetchDecks(Ticket),
    /// Fetches [`SUGGESTIONS`] suggested commanders, stores them, and answers with [`Action::SuggestionsLoaded`] or [`Action::SuggestionsFailed`] carrying this ticket.
    FetchSuggestions(Ticket),
    /// Fetches the featured card, stores it, and answers with [`Action::FlavorLoaded`] or [`Action::FlavorFailed`] carrying this ticket.
    FetchFlavor(Ticket),
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Saves the scope for the next launch and for the client's copy.
    SaveScope(Scope),
    /// Sets the client's once-per-launch greeted flag.
    MarkGreeted,
    /// Goes to this screen.
    Navigate(Destination),
    /// Raises this toast.
    Toast(Toast),
}

/// One generation per fetch, so a reply only competes with its own kind.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
struct Generations {
    user: Generation,
    counts: Generation,
    home: Generation,
    decks: Generation,
    suggestions: Generation,
    flavor: Generation,
}

/// Where a fetch that can fail stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Fetch {
    /// None is out and the last one, if any, did not fail.
    #[default]
    Idle,
    /// One is out.
    Out,
    /// The last one failed.
    Failed,
}

/// Home for one visit. Starts with nothing held and nothing out; send [`Action::Load`] with what the client holds.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct State {
    user: Option<Uuid>,
    scope: Scope,
    picked: bool,
    everybody: Option<CachedFigures>,
    home: Option<HttpHome>,
    home_fetch: Fetch,
    decks: Option<Vec<RecentDeck>>,
    decks_fetch: Fetch,
    suggestions: Option<HttpCommanderSuggestions>,
    suggestions_fetch: Fetch,
    flavor: Option<FlavorCard>,
    flavor_fetch: Fetch,
    generations: Generations,
}

impl State {
    /// Home before [`Action::Load`]: every part ghosts.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// A reply whose ticket a newer fetch of its kind has replaced changes nothing. One featured card fetch is out at a time.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load(cached) => return self.load(*cached),
            Action::UserLoaded {
                ticket,
                user,
                greeted,
            } => {
                if self.generations.user.is_current(ticket) {
                    return greet(Some(&user), UserSource::Fetched, greeted);
                }
            }
            Action::UserFailed {
                ticket,
                cached,
                greeted,
            } => {
                if self.generations.user.is_current(ticket) {
                    return greet(cached.as_deref(), UserSource::Cached, greeted);
                }
            }
            Action::CountsLoaded {
                ticket,
                figures,
                made_at,
            } => {
                if self.generations.counts.is_current(ticket) {
                    self.everybody = Some(CachedFigures {
                        figures,
                        age: Age::Fresh,
                        made_at,
                    });
                }
            }
            Action::HomeLoaded { ticket, home } => {
                if self.generations.home.is_current(ticket) {
                    self.home = Some(*home);
                    self.home_fetch = Fetch::Idle;
                }
            }
            Action::HomeFailed { ticket } => {
                if self.generations.home.is_current(ticket) {
                    self.home_fetch = Fetch::Failed;
                }
            }
            Action::DecksLoaded { ticket, decks } => {
                if self.generations.decks.is_current(ticket) {
                    self.decks = Some(decks);
                    self.decks_fetch = Fetch::Idle;
                }
            }
            Action::DecksFailed { ticket } => {
                if self.generations.decks.is_current(ticket) {
                    self.decks_fetch = Fetch::Failed;
                }
            }
            Action::SuggestionsLoaded {
                ticket,
                suggestions,
            } => {
                if self.generations.suggestions.is_current(ticket) {
                    self.suggestions = Some(*suggestions);
                    self.suggestions_fetch = Fetch::Idle;
                }
            }
            Action::SuggestionsFailed { ticket } => {
                if self.generations.suggestions.is_current(ticket) {
                    self.suggestions_fetch = Fetch::Failed;
                }
            }
            Action::CheckFlavor { now } => return self.check_flavor(now).into_iter().collect(),
            Action::FlavorLoaded { ticket, flavor } => {
                if self.generations.flavor.is_current(ticket) {
                    self.flavor = Some(*flavor);
                    self.flavor_fetch = Fetch::Idle;
                }
            }
            Action::FlavorFailed { ticket } => {
                if self.generations.flavor.is_current(ticket) {
                    self.flavor_fetch = Fetch::Failed;
                }
            }
            Action::RetryHome => return self.fetch_home().into_iter().collect(),
            Action::RetryDecks => return self.fetch_decks().into_iter().collect(),
            Action::PickScope {
                scope,
                everybody_fresh,
            } => {
                self.scope = scope;
                self.picked = true;
                let mut effects = vec![Effect::SaveScope(scope)];
                if scope == Scope::Everybody && !everybody_fresh {
                    effects.push(Effect::FetchCounts(self.generations.counts.next_ticket()));
                }
                return effects;
            }
            Action::Open(destination) => return vec![Effect::Navigate(destination)],
        }
        Vec::new()
    }

    /// Takes in what the client holds and asks for what is missing or old: the user and settings, Home's call, the decks and the suggested commanders with a session, everybody's counters unless fresh, and the featured card when none is held or it expired. Then offers the first-login hint.
    fn load(&mut self, cached: Cached) -> Vec<Effect> {
        let Cached {
            user,
            scope,
            everybody,
            home,
            decks,
            flavor,
            suggestions,
            now,
        } = cached;
        let everybody_fresh = everybody.is_some_and(|e| e.age == Age::Fresh);
        *self = Self {
            user,
            scope,
            picked: false,
            everybody,
            home,
            decks,
            suggestions,
            flavor,
            generations: self.generations,
            ..Self::default()
        };
        let mut effects = Vec::new();
        if user.is_some() {
            effects.push(Effect::FetchUser(self.generations.user.next_ticket()));
            effects.push(Effect::FetchSettings);
        }
        if !everybody_fresh {
            effects.push(Effect::FetchCounts(self.generations.counts.next_ticket()));
        }
        effects.extend(self.fetch_home());
        effects.extend(self.fetch_decks());
        if user.is_some() {
            self.suggestions_fetch = Fetch::Out;
            effects.push(Effect::FetchSuggestions(
                self.generations.suggestions.next_ticket(),
            ));
        }
        effects.extend(self.check_flavor(now));
        effects.push(Effect::OfferHint(OneTimeHint::FirstLogin));
        effects
    }

    /// Sends Home's call, with a user to ask for.
    fn fetch_home(&mut self) -> Option<Effect> {
        self.user.is_some().then(|| {
            self.home_fetch = Fetch::Out;
            Effect::FetchHome(self.generations.home.next_ticket())
        })
    }

    /// Sends the deck fetch, with a user to ask for.
    fn fetch_decks(&mut self) -> Option<Effect> {
        self.user.is_some().then(|| {
            self.decks_fetch = Fetch::Out;
            Effect::FetchDecks(self.generations.decks.next_ticket())
        })
    }

    /// Asks for the featured card when none is held or it expired by `now`, unless a fetch is out.
    fn check_flavor(&mut self, now: DateTime<Utc>) -> Option<Effect> {
        let stale = self.flavor.as_ref().is_none_or(|f| f.is_expired(now));
        if !stale || self.flavor_fetch == Fetch::Out {
            return None;
        }
        self.flavor_fetch = Fetch::Out;
        Some(Effect::FetchFlavor(self.generations.flavor.next_ticket()))
    }

    /// How far into Home's data the user is, once Home's call is held.
    #[must_use]
    pub fn level(&self) -> Option<Level> {
        self.home
            .as_ref()
            .map(|h| Level::of(h.play_style.deck_count))
    }

    /// The scope the activity line shows: the one picked, except that a new user sees
    /// everybody's until they pick You themselves.
    #[must_use]
    pub fn scope(&self) -> Scope {
        if !self.picked && self.level() == Some(Level::New) {
            Scope::Everybody
        } else {
            self.scope
        }
    }

    /// The figures for the scope shown, `None` while they load.
    #[must_use]
    pub fn figures(&self) -> Option<Figures> {
        match self.scope() {
            Scope::Everybody => self.everybody.map(|e| e.figures),
            Scope::OnlyMe => self.home.as_ref().map(|h| Figures::from(&h.counts)),
        }
    }

    /// The tag beside everybody's counters at `now`: `Live` while the server's copy is new, "as of" its day after. `None` for the user's own and before everybody's are fetched this launch.
    #[must_use]
    pub fn counts_tag(&self, now: DateTime<Utc>) -> Option<home::CountsTag> {
        match self.scope() {
            Scope::Everybody => self
                .everybody
                .filter(|e| e.age != Age::Restored)
                .map(|e| home::CountsTag::at(e.made_at, now)),
            Scope::OnlyMe => None,
        }
    }

    /// The activity line after its heading and the choice.
    #[must_use]
    pub fn activity(&self) -> ActivityLine {
        view::activity_line(self.scope(), self.figures())
    }

    /// Whether Home's call failed with nothing held, so This week and Playstyle show
    /// [`HOME_FAILED`] and Retry.
    #[must_use]
    pub fn home_failed(&self) -> bool {
        self.home.is_none() && self.home_fetch == Fetch::Failed
    }

    /// What This week draws.
    #[must_use]
    pub fn week(&self) -> Week {
        match (&self.home, self.level()) {
            (Some(home), Some(level)) => view::week(&home.week, level),
            _ => Week::Loading,
        }
    }

    /// What Playstyle draws.
    #[must_use]
    pub fn play_style(&self) -> PlayStyle {
        self.home
            .as_ref()
            .map_or(PlayStyle::Loading, |h| view::play_style(&h.play_style))
    }

    /// Whether a part's fetch has settled: held, or not coming.
    fn settled(held: bool, fetch: Fetch) -> bool {
        held || fetch != Fetch::Out
    }

    /// What the hand draws: ghost cards until Home's call, the decks, the suggested commander
    /// and the featured card have all landed or failed, so the hand deals once.
    #[must_use]
    pub fn hand(&self) -> Hand {
        let Some(home) = self.home.as_ref() else {
            return Hand::Loading;
        };
        let ready = Self::settled(self.decks.is_some(), self.decks_fetch)
            && Self::settled(self.suggestions.is_some(), self.suggestions_fetch)
            && Self::settled(self.flavor.is_some(), self.flavor_fetch);
        if !ready {
            return Hand::Loading;
        }
        let decks = self.decks.as_deref().unwrap_or_default();
        Hand::Cards(view::hand(view::HandParts {
            home,
            decks,
            suggestion: self
                .suggestions
                .as_ref()
                .and_then(|s| s.suggestions.first())
                .map(|s| &s.card),
            featured: self.flavor.as_ref().map(|f| (&f.card, f.expires_at)),
        }))
    }

    /// What Recent decks draws. Decks held show even after a failed refetch.
    #[must_use]
    pub fn decks(&self) -> Decks {
        match &self.decks {
            Some(decks) if decks.is_empty() => Decks::Empty,
            Some(decks) => Decks::Rows(decks.iter().take(view::RECENT).cloned().collect()),
            None if self.decks_fetch == Fetch::Failed => Decks::Failed,
            None => Decks::Loading,
        }
    }

    /// Explore's entries on `today`, `None` while Home's call and the suggestions are out.
    #[must_use]
    pub fn explore(&self, today: NaiveDate) -> Option<Vec<ExploreEntry>> {
        let ready = Self::settled(self.home.is_some(), self.home_fetch)
            && Self::settled(self.suggestions.is_some(), self.suggestions_fetch);
        ready.then(|| {
            view::explore(view::ExploreParts {
                level: self.level().unwrap_or(Level::New),
                suggestions: self.suggestions.as_ref(),
                home: self.home.as_ref(),
                newest: self.decks.as_ref().and_then(|d| d.first()),
                today,
            })
        })
    }
}

/// The greeting for `user`, if any: [`Effect::MarkGreeted`] first when it is the launch's hello, then its toast.
fn greet(user: Option<&User>, source: UserSource, greeted: bool) -> Vec<Effect> {
    let Some(greeting) = user.and_then(|u| home::greeting(u, source, greeted)) else {
        return Vec::new();
    };
    let mut effects = Vec::new();
    if greeting.uses_greeting() {
        effects.push(Effect::MarkGreeted);
    }
    effects.push(Effect::Toast(greeting.toast()));
    effects
}
