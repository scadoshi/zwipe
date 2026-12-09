//! Fetch everything personal Home draws in one call.
//!
//! `GET /api/user/home` is not served yet, so
//! [`ZwipeClient::fetch_home`](crate::ZwipeClient::fetch_home) answers from a fixture: real cards
//! fetched by name, real counters and color map for the full user, and made-up week and hand
//! picks around them. [`HomeFixture`](crate::user::home::HomeFixture) picks which user it stands
//! for, so every Home state can be drawn. Once the endpoint lands, `fetch_home` calls it and this
//! fixture goes.

use std::sync::atomic::{AtomicU8, Ordering};

use chrono::{Datelike, Days, NaiveDate, Utc};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::slug::card_slug;
use zwipe_core::domain::deck::DeckProfile;
use zwipe_core::http::contracts::metrics::HttpLifetimeCounters;
use zwipe_core::http::contracts::suggestions::{
    HttpColorCards, HttpColorMap, HttpHome, HttpHomeHand, HttpHomeWeek, HttpLastAdded,
    HttpNewestSet, HttpPetCard, HttpPlayStyleSummary, HttpWeekDay, HttpWeekTotals,
};

use crate::{ClientError, ZwipeClient};

/// Which user the Home fixture stands for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum HomeFixture {
    /// A busy user: the signed-in user's own counters, color map and decks, with a full week and hand.
    #[default]
    Full,
    /// A user with one deck and two days of swipes.
    Low,
    /// A brand-new user: no deck, no counters, no swipes.
    Empty,
}

impl HomeFixture {
    /// The fixture a stored or built-in name picks: `full`, `low` or `empty`, any case. Anything
    /// else is `None`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "full" => Some(Self::Full),
            "low" => Some(Self::Low),
            "empty" => Some(Self::Empty),
            _ => None,
        }
    }

    /// The number [`choose`] keeps.
    fn code(self) -> u8 {
        match self {
            Self::Full => 0,
            Self::Low => 1,
            Self::Empty => 2,
        }
    }

    /// The fixture [`Self::code`] gave `code`, `Full` for any other.
    fn from_code(code: u8) -> Self {
        match code {
            1 => Self::Low,
            2 => Self::Empty,
            _ => Self::Full,
        }
    }

    /// The deck list this fixture's user has, from the signed-in user's own `decks`, newest
    /// first: every deck for `Full`, the newest one for `Low`, none for `Empty`.
    #[must_use]
    pub fn decks(self, mut decks: Vec<DeckProfile>) -> Vec<DeckProfile> {
        match self {
            Self::Full => decks,
            Self::Low => {
                decks.truncate(1);
                decks
            }
            Self::Empty => Vec::new(),
        }
    }
}

/// The fixture [`ZwipeClient::fetch_home`] answers with, as [`HomeFixture::code`].
static CHOSEN: AtomicU8 = AtomicU8::new(0);

/// Makes `fixture` the user [`ZwipeClient::fetch_home`] answers for.
pub fn choose(fixture: HomeFixture) {
    CHOSEN.store(fixture.code(), Ordering::Relaxed);
}

/// The user [`ZwipeClient::fetch_home`] answers for, `Full` until [`choose`] says otherwise.
#[must_use]
pub fn chosen() -> HomeFixture {
    HomeFixture::from_code(CHOSEN.load(Ordering::Relaxed))
}

/// One day of the fixture's week: added, saved to a maybeboard, skipped.
type DaySwipes = (u32, u32, u32);

/// The full user's days from Monday, each the same three counts; days past today stay empty.
const FULL_WEEK: [DaySwipes; 7] = [
    (19, 4, 19),
    (31, 7, 29),
    (11, 2, 10),
    (24, 5, 21),
    (40, 9, 39),
    (22, 4, 28),
    (9, 2, 12),
];

/// The full user's last week, Monday through today's weekday, as one sum per day.
const FULL_LAST_WEEK: [DaySwipes; 7] = [
    (20, 5, 21),
    (30, 6, 30),
    (14, 3, 12),
    (20, 5, 18),
    (35, 8, 33),
    (25, 5, 26),
    (10, 2, 10),
];

/// The low user's swipes: nothing until yesterday, then two days, the newest today.
const LOW_DAYS: [DaySwipes; 2] = [(4, 1, 3), (5, 1, 6)];

impl ZwipeClient {
    /// Reads everything personal Home draws: the user's counters, their color map, this calendar
    /// week's swipes and the personal cards in the hand.
    ///
    /// Answers from the [`chosen`] fixture until the endpoint is served.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when a request behind the fixture fails to complete, the server
    /// answers with an error status, or a reply doesn't decode.
    pub async fn fetch_home(&self, session: &Session) -> Result<HttpHome, ClientError> {
        let today = Utc::now().date_naive();
        let fixture = chosen();
        let newest_set = self
            .named("Gargantos, the Endbringer")
            .await?
            .map(|card| HttpNewestSet {
                code: card.scryfall_data.set.clone(),
                name: card.scryfall_data.set_name.clone(),
                card,
            });
        let home = match fixture {
            HomeFixture::Full => {
                let newest_deck = self.newest_deck(session).await?;
                HttpHome {
                    counts: self.my_metrics(session).await?,
                    play_style: self.play_style_summary(session).await?,
                    week: week(today, &FULL_WEEK, &FULL_LAST_WEEK),
                    hand: HttpHomeHand {
                        pet: self
                            .named("Heroes' Podium")
                            .await?
                            .map(|card| HttpPetCard { card, decks: 4 }),
                        last_added: self
                            .named("Bojuka Bog")
                            .await?
                            .zip(newest_deck)
                            .map(|(card, deck_id)| HttpLastAdded { card, deck_id }),
                        maybeboard_newest: self.named("Prosper, Tome-Bound").await?,
                        newest_set,
                    },
                }
            }
            HomeFixture::Low => {
                let newest_deck = self.newest_deck(session).await?;
                let mut days = [(0, 0, 0); 7];
                let today_index = weekday_index(today);
                for (offset, swipes) in LOW_DAYS.iter().rev().enumerate() {
                    if let Some(slot) = today_index
                        .checked_sub(offset)
                        .and_then(|i| days.get_mut(i))
                    {
                        *slot = *swipes;
                    }
                }
                HttpHome {
                    counts: counters(session, 1, 6, 20),
                    play_style: HttpPlayStyleSummary {
                        deck_count: 1,
                        color_map: Some(HttpColorMap {
                            colors: vec![
                                HttpColorCards {
                                    color: "B".to_owned(),
                                    cards: 31,
                                },
                                HttpColorCards {
                                    color: "G".to_owned(),
                                    cards: 33,
                                },
                            ],
                            colorless_cards: 36,
                            pairs: Vec::new(),
                        }),
                    },
                    week: week(today, &days, &[(0, 0, 0); 7]),
                    hand: HttpHomeHand {
                        pet: None,
                        last_added: self
                            .named("Cultivate")
                            .await?
                            .zip(newest_deck)
                            .map(|(card, deck_id)| HttpLastAdded { card, deck_id }),
                        maybeboard_newest: None,
                        newest_set,
                    },
                }
            }
            HomeFixture::Empty => HttpHome {
                counts: counters(session, 0, 0, 0),
                play_style: HttpPlayStyleSummary {
                    deck_count: 0,
                    color_map: None,
                },
                week: week(today, &[(0, 0, 0); 7], &[(0, 0, 0); 7]),
                hand: HttpHomeHand {
                    pet: None,
                    last_added: None,
                    maybeboard_newest: None,
                    newest_set,
                },
            },
        };
        Ok(home)
    }

    /// The first card named `name`, if any.
    async fn named(&self, name: &str) -> Result<Option<Card>, ClientError> {
        let Some(slug) = card_slug(name) else {
            return Ok(None);
        };
        Ok(self.fetch_named_cards(&slug).await?.into_iter().next())
    }

    /// The id of the user's most recently changed deck, if they have one.
    async fn newest_deck(&self, session: &Session) -> Result<Option<uuid::Uuid>, ClientError> {
        let decks = self.fetch_deck_profiles(session).await?;
        Ok(decks
            .iter()
            .max_by_key(|deck| deck.updated_at)
            .map(|deck| deck.id))
    }
}

/// Monday 0 to Sunday 6.
fn weekday_index(day: NaiveDate) -> usize {
    usize::try_from(day.weekday().num_days_from_monday()).unwrap_or(0)
}

/// The week holding `today`, each day through today from `this_week` and the rest empty, with
/// last week's `last_week` summed through today's weekday.
fn week(today: NaiveDate, this_week: &[DaySwipes; 7], last_week: &[DaySwipes; 7]) -> HttpHomeWeek {
    let today_index = weekday_index(today);
    let monday = today
        .checked_sub_days(Days::new(u64::try_from(today_index).unwrap_or(0)))
        .unwrap_or(today);
    let days = std::array::from_fn(|i| {
        let day = monday
            .checked_add_days(Days::new(u64::try_from(i).unwrap_or(0)))
            .unwrap_or(monday);
        let (added, maybed, skipped) = if i <= today_index {
            this_week.get(i).copied().unwrap_or_default()
        } else {
            (0, 0, 0)
        };
        HttpWeekDay {
            day,
            added,
            maybed,
            skipped,
        }
    });
    let last_week = last_week.iter().take(today_index.saturating_add(1)).fold(
        HttpWeekTotals::default(),
        |sum, &(added, maybed, skipped)| HttpWeekTotals {
            added: sum.added.saturating_add(added),
            maybed: sum.maybed.saturating_add(maybed),
            skipped: sum.skipped.saturating_add(skipped),
        },
    );
    HttpHomeWeek {
        through: today,
        monday,
        days,
        last_week,
    }
}

/// Counters for a made-up user with `decks` decks created, `searches` searches and `swipes`
/// cards swiped, most of them skips.
fn counters(session: &Session, decks: i32, searches: i64, swipes: i64) -> HttpLifetimeCounters {
    let right = swipes.saturating_mul(2).checked_div(5).unwrap_or(0);
    let up = swipes.checked_div(10).unwrap_or(0);
    HttpLifetimeCounters {
        user_id: session.user.id,
        swipes_right: right,
        swipes_left: swipes.saturating_sub(right).saturating_sub(up),
        swipes_up: up,
        swipes_down: 0,
        searches,
        decks_created: decks,
        decks_completed: 0,
        updated_at: Utc::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_picks_its_fixture_and_anything_else_none() {
        assert_eq!(HomeFixture::from_name("full"), Some(HomeFixture::Full));
        assert_eq!(HomeFixture::from_name(" LOW "), Some(HomeFixture::Low));
        assert_eq!(HomeFixture::from_name("empty"), Some(HomeFixture::Empty));
        assert_eq!(HomeFixture::from_name("busy"), None);
    }

    #[test]
    fn every_fixture_round_trips_its_code() {
        for fixture in [HomeFixture::Full, HomeFixture::Low, HomeFixture::Empty] {
            assert_eq!(HomeFixture::from_code(fixture.code()), fixture);
        }
    }

    #[test]
    fn the_week_runs_monday_to_sunday_with_nothing_after_today() {
        let wednesday = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let week = week(wednesday, &FULL_WEEK, &FULL_LAST_WEEK);
        assert_eq!(week.monday, NaiveDate::from_ymd_opt(2026, 12, 7).unwrap());
        assert_eq!(week.days[2].added, FULL_WEEK[2].0);
        assert_eq!(week.days[3].added + week.days[3].skipped, 0);
        assert_eq!(week.last_week.added, 20 + 30 + 14);
    }
}
