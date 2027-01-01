//! The Tune service: a deck's cuts within the run limits, and what players did with them.

use std::collections::{HashMap, HashSet};
use std::mem;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use anyhow::{Context, anyhow};
use chrono::Utc;
use regex::Regex;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::{self, JoinError, JoinSet};
use tokio::time;
use uuid::Uuid;
use zwipe_core::domain::deck::Deck;
use zwipe_core::domain::deck::requests::get_deck_profile::GetDeckProfile;
use zwipe_core::http::contracts::tune::TuneAction;

use crate::domain::access;
use crate::domain::access::ports::AccessService;
use crate::domain::card::models::synergy::SynergyPayload;
use crate::domain::card::ports::CardRepository;
use crate::domain::card::requests::get_scryfall_data::ScryfallDataIds;
use crate::domain::deck::models::deck_card::import_deck_cards::Accents;
use crate::domain::deck::ports::DeckService;
use crate::domain::email::models::SendEmail;
use crate::domain::tune::breaker::Breaker;
use crate::domain::tune::brief::{self, Brief, Play, Read};
use crate::domain::tune::checks::{self, Candidate, Screen};
use crate::domain::tune::meter::Meter;
use crate::domain::tune::models::{
    Audience, CALL_LIMIT, CheckedAnswer, CutsOutcome, Failure, Feature, KeyedRun, Limits,
    MIN_CARDS_FOR_CUTS, Progress, RUN_LIMIT, Rating, Reservation, RunKey, RunReport, RunState,
    RunToday, Settings, Stage, TokenUsage, TuneError, TuneStatus,
};
use crate::domain::tune::pace::{Clock, Watch};
use crate::domain::tune::ports::{
    Advice, AdvisorError, AdvisorRequest, CallEvent, Checking, DeckAdvisor, Effort, Efforts,
    NoAnswer, Operator, Thinking, TuneRepository,
};
use crate::domain::tune::prompt::{MAX_CANDIDATES, MAX_CUTS};
use crate::domain::tune::stream::ArrayItems;
use crate::domain::tune::{adds, factcheck, pricing, prompt, shortlist};

/// Tune over its run store, the deck service that loads and guards decks, the card repository
/// that knows how often a commander's decks play each card, and the access service that knows
/// who holds a Tune grant.
///
/// With no advisor the feature is off: every request for cuts answers [`CutsOutcome::Off`] and
/// no model is ever called. It is off the same way for an account Tune isn't open to: under
/// [`Audience::Granted`], one with no live grant.
///
/// When the model's service refuses a call for the account's own standing, the run fails
/// without using one of the player's, and Tune is down for a while: no run starts and no model
/// is called until the window has passed. The first refusal of a UTC day is mailed to the
/// operator, when there is one.
#[derive(Debug, Clone)]
pub struct Service<R, D, C, A> {
    repo: R,
    decks: D,
    cards: C,
    access: A,
    advisor: Option<Arc<dyn DeckAdvisor>>,
    model: String,
    checking: Checking,
    limits: Limits,
    efforts: Efforts,
    audience: Audience,
    breaker: Arc<Breaker>,
    operator: Option<Operator>,
    watch: Watch,
}

impl<R: TuneRepository, D: DeckService, C: CardRepository, A: AccessService> Service<R, D, C, A> {
    /// The service asking `advisor`, when there is one, under `settings`, and telling
    /// `operator`, when there is one, that the model's service is refusing calls.
    pub fn new(
        repo: R,
        decks: D,
        cards: C,
        access: A,
        advisor: Option<Arc<dyn DeckAdvisor>>,
        settings: Settings,
        operator: Option<Operator>,
    ) -> Self {
        let Settings {
            model,
            checking,
            limits,
            efforts,
            audience,
            down_for,
        } = settings;
        Self {
            repo,
            decks,
            cards,
            access,
            advisor,
            model,
            checking,
            limits,
            efforts,
            audience,
            breaker: Arc::new(Breaker::new(down_for)),
            operator,
            watch: Watch::new(limits, audience),
        }
    }

    /// The same service mailing `owner`, when there is one, the first time in a UTC day that
    /// the free daily runs fall to one and to none. With nobody to mail the fall is only logged.
    #[must_use]
    pub fn with_pace_alerts(mut self, owner: Option<Operator>) -> Self {
        self.watch = self.watch.with_owner(owner);
        self
    }

    /// The same service reading the day from `clock`, for the runs an account has left and for
    /// the free daily runs falling.
    #[must_use]
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.watch = self.watch.with_clock(clock);
        self
    }

    /// Takes a fall of today's free runs from before this process as already told. For the
    /// start of the server, so a restart doesn't mail the owner again.
    pub async fn note_pace_at_start(&self) {
        self.watch.note_start(&self.repo).await;
    }

    /// The limits `user_id` runs under, or `None` when Tune isn't open to the account. A live
    /// grant's own daily number stands in for the free one; a grant with no number, and an
    /// account with no grant under [`Audience::Everyone`], get the free one. Only the last one's
    /// falls when the day's spending runs ahead, and it is none until the account's email is
    /// verified. The monthly cap is everyone's.
    async fn limits_of(&self, user_id: Uuid) -> Result<Option<Limits>, TuneError> {
        let grant = self
            .access
            .fetch_live_grant(user_id, access::models::Feature::Tune)
            .await
            .map_err(|access::ports::AccessError::Database(e)| TuneError::Database(e))?;
        Ok(match (grant, self.audience) {
            (Some(grant), Audience::Granted | Audience::Everyone) => {
                Some(grant.daily_runs.map_or_else(
                    || self.limits.for_grant(),
                    |runs| self.limits.with_daily_runs(runs.get()),
                ))
            }
            (None, Audience::Everyone) => Some(if self.repo.fetch_email_verified(user_id).await? {
                self.limits
            } else {
                self.limits.for_unverified()
            }),
            (None, Audience::Granted) => None,
        })
    }

    /// How Tune stands for `user_id`. With Tune off, or not open to the account, the account has
    /// no runs and no run is read.
    ///
    /// # Errors
    ///
    /// [`TuneError::Database`] on a database failure.
    pub async fn status(&self, user_id: Uuid) -> Result<TuneStatus, TuneError> {
        const OFF: TuneStatus = TuneStatus {
            enabled: false,
            runs_left: 0,
            paused: false,
            down: false,
            runs_used: 0,
            wanted_more: false,
            needs_verified_email: false,
        };
        if self.advisor.is_none() {
            return Ok(OFF);
        }
        let Some(limits) = self.limits_of(user_id).await? else {
            return Ok(OFF);
        };
        let used = self.repo.fetch_used_at(user_id, self.watch.now()).await?;
        Ok(TuneStatus {
            enabled: true,
            runs_left: used.runs_left(limits),
            paused: used.paused(limits),
            down: self.breaker.is_down(),
            runs_used: used.runs_used(limits),
            wanted_more: self.repo.fetch_wanted_more(user_id).await?,
            needs_verified_email: limits.needs_verified_email(),
        })
    }

    /// Records that `user_id` asked for more runs today, with the runs a day the account has.
    /// Asking again the same UTC day records nothing more. Only an account that has used all of
    /// today's runs has more to ask for, and one that must verify its email first hasn't.
    ///
    /// # Errors
    ///
    /// [`TuneError::Closed`] when Tune is off, isn't open to the account, or the account still
    /// has a run left today or must verify its email, and [`TuneError::Database`] on a database
    /// failure.
    pub async fn want_more(&self, user_id: Uuid) -> Result<(), TuneError> {
        if self.advisor.is_none() {
            return Err(TuneError::Closed);
        }
        let Some(limits) = self.limits_of(user_id).await? else {
            return Err(TuneError::Closed);
        };
        if limits.needs_verified_email() {
            return Err(TuneError::Closed);
        }
        let used = self.repo.fetch_used_at(user_id, self.watch.now()).await?;
        if used.runs_left(limits) > 0 {
            return Err(TuneError::Closed);
        }
        if self.repo.record_want_more(user_id).await? {
            tracing::info!(
                event = "tune_want_more",
                %user_id,
                daily_runs = used.runs_a_day(limits),
                "an account asked for more Tune runs"
            );
        }
        Ok(())
    }

    /// Starts finding the cards `user_id`'s deck `deck_id` would miss least, and answers at
    /// once: no model call is waited on.
    ///
    /// A finished run for the same deck in the same state, asked with the same prompt version
    /// and model, is served again and uses no run. A run already at work on it is named again.
    /// So is a run of today whose deck differed from this one only by one copy each of cards it
    /// proposed to cut that have left the deck since: its whole list is served, those included.
    /// An account Tune isn't open to is answered [`CutsOutcome::Off`] before its deck is read.
    /// A deck with fewer than [`MIN_CARDS_FOR_CUTS`] cards besides its commanders has nothing to
    /// cut and uses no run. While the model's service is refusing calls, a deck with no answer
    /// to serve is answered [`CutsOutcome::Down`]: nothing is reserved and no model is called.
    /// Otherwise a run is reserved against the day and the month and starts in a task of its
    /// own, which [`Service::run`] reads. A run that was reserved starts and goes on whether or
    /// not anyone waits for this answer or reads the run.
    ///
    /// # Errors
    ///
    /// [`TuneError::Deck`] when the deck is missing, isn't the caller's or fails to load, and
    /// [`TuneError::Database`] on a database failure.
    pub async fn cuts(&self, user_id: Uuid, deck_id: Uuid) -> Result<CutsOutcome, TuneError> {
        let asked = self
            .asked(user_id, deck_id, Feature::Cuts, prompt::PROMPT_VERSION)
            .await?;
        let Some(asked) = asked else {
            return Ok(CutsOutcome::Off);
        };
        let Asked {
            limits,
            deck,
            play_rates,
            brief,
            key,
            ..
        } = &asked;
        let limits = *limits;

        match self.repo.fetch_keyed_run(key).await? {
            Some(KeyedRun::Finished { id, answer }) => {
                return Ok(CutsOutcome::Cuts {
                    run_id: id,
                    cuts: answer.cuts,
                    rated: self.repo.fetch_rated(id).await?,
                    runs_left: self.runs_left(user_id, limits).await?,
                });
            }
            Some(KeyedRun::Running { id }) => {
                return Ok(CutsOutcome::Running {
                    run_id: id,
                    runs_left: self.runs_left(user_id, limits).await?,
                });
            }
            None => {}
        }
        if let Some(run) = self
            .run_before_its_cuts(deck, play_rates.as_ref(), brief, key)
            .await?
        {
            let runs_left = self.runs_left(user_id, limits).await?;
            return Ok(match run.state {
                RunState::Done => CutsOutcome::Cuts {
                    run_id: run.id,
                    cuts: run.cuts,
                    rated: self.repo.fetch_rated(run.id).await?,
                    runs_left,
                },
                RunState::Running | RunState::Failed => CutsOutcome::Running {
                    run_id: run.id,
                    runs_left,
                },
            });
        }
        if brief.card_count() < MIN_CARDS_FOR_CUTS {
            return Ok(CutsOutcome::TooSmall {
                runs_left: self.runs_left(user_id, limits).await?,
            });
        }

        self.start(asked, Job::Cuts).await
    }

    /// Starts a run of adds for deck `deck_id`, or names the one the deck already has.
    ///
    /// The answer is [`CutsOutcome::Running`] with the run to read, for a run this request
    /// started, one already at work, and a finished one saved for the deck as it stands, which
    /// uses no run. A run of today whose deck differed from this one only by cards it proposed
    /// that the deck has gained since is named the same way and uses no run. Otherwise it is one
    /// of the refusals a request for cuts gets: no runs left, paused, down and off. It is never [`CutsOutcome::Cuts`] or [`CutsOutcome::TooSmall`]. The adds are
    /// read from the run.
    ///
    /// A deck with a commander is offered cards inside its commanders' colors, and one without
    /// cards inside the colors of the cards it holds.
    /// A card the deck's runs of adds showed in the last
    /// [`SHOWN_REST_DAYS`](adds::candidates::SHOWN_REST_DAYS) days is not offered again. Nor is a
    /// card the player removed from the deck, for as long as the deck's card search holds a
    /// removed card out. Nor is a card on the deck's maybeboard.
    ///
    /// # Errors
    ///
    /// [`TuneError::Deck`] when the deck is missing or isn't `user_id`'s, and
    /// [`TuneError::Database`] when a query fails.
    pub async fn adds(&self, user_id: Uuid, deck_id: Uuid) -> Result<CutsOutcome, TuneError> {
        let asked = self
            .asked(
                user_id,
                deck_id,
                Feature::Adds,
                adds::prompt::PROMPT_VERSION,
            )
            .await?;
        let Some(asked) = asked else {
            return Ok(CutsOutcome::Off);
        };
        if let Some(KeyedRun::Finished { id, .. } | KeyedRun::Running { id }) =
            self.repo.fetch_keyed_run(&asked.key).await?
        {
            return Ok(CutsOutcome::Running {
                run_id: id,
                runs_left: self.runs_left(user_id, asked.limits).await?,
            });
        }
        if let Some(run) = self
            .run_before_its_adds(
                &asked.deck,
                asked.play_rates.as_ref(),
                &asked.brief,
                &asked.key,
            )
            .await?
        {
            return Ok(CutsOutcome::Running {
                run_id: run.id,
                runs_left: self.runs_left(user_id, asked.limits).await?,
            });
        }
        let shown = self.repo.fetch_shown_adds(user_id, deck_id).await?;
        let removed = self.repo.fetch_removed_cards(deck_id).await?;
        let maybeboard = asked
            .deck
            .entries
            .iter()
            .filter(|entry| entry.deck_card.board.is_maybeboard())
            .map(|entry| entry.card.scryfall_data.name.to_lowercase());
        let list = List {
            identity: adds::colors::identity(&asked.deck),
            plays: asked.play_rates.as_ref().map_or_default(brief::plays),
            held_out: shown.into_iter().chain(removed).chain(maybeboard).collect(),
        };
        self.start(asked, Job::Adds(list)).await
    }

    /// What a request for a run of `feature` works with: `None` when Tune is off or isn't open
    /// to `user_id`, else the account's limits, deck `deck_id` as it stands and the key a run
    /// on it under `prompt_version` is stored by.
    async fn asked(
        &self,
        user_id: Uuid,
        deck_id: Uuid,
        feature: Feature,
        prompt_version: &'static str,
    ) -> Result<Option<Asked>, TuneError> {
        let Some(advisor) = self.advisor.as_ref() else {
            return Ok(None);
        };
        let Some(limits) = self.limits_of(user_id).await? else {
            return Ok(None);
        };
        let deck = self
            .decks
            .fetch_deck(&GetDeckProfile::new(user_id, deck_id))
            .await?;
        let play_rates = match deck.deck_profile.commander_id {
            Some(commander_id) => self.play_rates(commander_id).await,
            None => None,
        };
        let brief = Brief::from_deck(&deck, play_rates.as_ref());
        let key = RunKey {
            user_id,
            deck_id,
            feature,
            fingerprint: brief.fingerprint(),
            prompt_version,
            model: self.model.clone(),
        };
        Ok(Some(Asked {
            advisor: Arc::clone(advisor),
            limits,
            deck,
            play_rates,
            brief,
            key,
        }))
    }

    /// Reserves a run of `job` for the deck `asked` read and starts its work, unless the
    /// model's service is refusing calls. An account that must verify its email has no runs left,
    /// whatever else would stop one. Answers with the run to read, or why none started.
    async fn start(&self, asked: Asked, job: Job) -> Result<CutsOutcome, TuneError> {
        if asked.limits.needs_verified_email() {
            return Ok(CutsOutcome::NoRunsLeft);
        }
        if self.breaker.is_down() {
            return Ok(CutsOutcome::Down);
        }
        let Asked {
            advisor,
            limits,
            brief,
            key,
            ..
        } = asked;
        let user_id = key.user_id;
        let run_id = Uuid::new_v4();
        let run = Run {
            id: run_id,
            job,
            repo: self.repo.clone(),
            cards: self.cards.clone(),
            advisor,
            arm: Arm {
                model: self.model.clone(),
                checking: self.checking.clone(),
                efforts: self.efforts,
            },
            breaker: Arc::clone(&self.breaker),
            operator: self.operator.clone(),
            watch: self.watch.clone(),
        };
        // A task of its own, so a request dropped as the run is stored can't leave it unstarted.
        let starting = tokio::spawn(run.start_reserved(brief, key, limits));
        let run_id = match starting.await.context("reserving a tune run")?? {
            Reservation::Reserved => run_id,
            Reservation::AlreadyRunning(id) => id,
            Reservation::NoRunsLeft => return Ok(CutsOutcome::NoRunsLeft),
            Reservation::Paused => return Ok(CutsOutcome::Paused),
        };
        Ok(CutsOutcome::Running {
            run_id,
            runs_left: self.runs_left(user_id, limits).await?,
        })
    }

    /// The newest run of today that saw this deck before the player took out cards it proposed:
    /// the deck with one copy put back of some of the run's cuts has the fingerprint the run was
    /// keyed by. A cut the deck no longer holds is always among those, and one it still holds may
    /// have lost a copy or not, so each set of them is tried. A deck that changed any other way
    /// matches no run. A card that can't be read back is logged and its run passed over.
    async fn run_before_its_cuts(
        &self,
        deck: &Deck,
        play_rates: Option<&SynergyPayload>,
        brief: &Brief,
        key: &RunKey,
    ) -> Result<Option<RunToday>, TuneError> {
        for run in self.repo.fetch_runs_today(key).await? {
            let (held, gone): (Vec<Uuid>, Vec<Uuid>) = run
                .cuts
                .iter()
                .take(MAX_CUTS)
                .map(|cut| cut.scryfall_data_id)
                .partition(|id| brief.cards.iter().any(|card| card.scryfall_data_id == *id));
            let gone: ScryfallDataIds = gone.into_iter().collect();
            let cards = if gone.is_empty() {
                Vec::new()
            } else {
                match self.cards.fetch_cards(&gone).await {
                    Ok(cards) if cards.len() == gone.len() => cards,
                    Ok(_) => continue,
                    Err(e) => {
                        tracing::warn!(run_id = %run.id, "tune: a cut card wasn't read back: {e}");
                        continue;
                    }
                }
            };
            for held in sets_of(&held) {
                let before = Brief::from_deck_with(deck, play_rates, &held, &cards);
                if before.is_some_and(|before| before.fingerprint() == run.fingerprint) {
                    return Ok(Some(run));
                }
                // A big deck's brief takes milliseconds to build and there may be 32 of them.
                task::yield_now().await;
            }
        }
        Ok(None)
    }

    /// The newest run of adds of today that saw this deck before the player added cards it
    /// proposed: the deck with one copy of each of the run's adds it now holds taken out has the
    /// fingerprint the run was keyed by. A deck that changed any other way matches no run.
    async fn run_before_its_adds(
        &self,
        deck: &Deck,
        play_rates: Option<&SynergyPayload>,
        brief: &Brief,
        key: &RunKey,
    ) -> Result<Option<RunToday>, TuneError> {
        for run in self.repo.fetch_runs_today(key).await? {
            let added: Vec<Uuid> = run
                .adds
                .iter()
                .map(|add| add.scryfall_data_id)
                .filter(|id| brief.cards.iter().any(|card| card.scryfall_data_id == *id))
                .collect();
            if added.is_empty() {
                continue;
            }
            let before = Brief::from_deck_without(deck, play_rates, &added);
            if before.fingerprint() == run.fingerprint {
                return Ok(Some(run));
            }
        }
        Ok(None)
    }

    /// Run `run_id` as it stands, with what `user_id` has left today: its state, how far it has
    /// come, and the cuts that have passed so far. An account Tune is no longer open to still
    /// reads its own runs, with no runs left.
    ///
    /// # Errors
    ///
    /// [`TuneError::UnknownRun`] when the run doesn't exist or isn't the caller's, and
    /// [`TuneError::Database`] on a database failure.
    pub async fn run(&self, user_id: Uuid, run_id: Uuid) -> Result<RunReport, TuneError> {
        let run = self
            .repo
            .fetch_run(user_id, run_id)
            .await?
            .ok_or(TuneError::UnknownRun)?;
        let runs_left = match self.limits_of(user_id).await? {
            Some(limits) => self.runs_left(user_id, limits).await?,
            None => 0,
        };
        let rated = self.repo.fetch_rated(run_id).await?;
        Ok(RunReport {
            run,
            rated,
            runs_left,
        })
    }

    /// Reads the cards a run of adds picks from, so the first run doesn't wait for them. For
    /// the start of the server, on a task of its own: the read scans every printing. A failure
    /// is logged and nothing more, since the next run of adds reads them itself. Reads nothing
    /// when Tune is off.
    pub async fn warm_adds(&self) {
        if self.advisor.is_none() {
            return;
        }
        match self.repo.warm_add_pool().await {
            Ok(()) => tracing::info!(event = "tune_add_pool_warmed", "tune: add pool read"),
            Err(error) => tracing::warn!(
                event = "tune_add_pool_not_warmed",
                error = %error,
                "tune: add pool not read at start, the first run of adds reads it"
            ),
        }
    }

    /// Marks the runs a server that ended left at work as failed, and logs how many, so their
    /// players are told at once and get the runs back. For the start of the server, before it
    /// takes a request. A failure is logged and nothing more: those runs still read as failed
    /// once they are older than [`RUN_LIMIT`].
    pub async fn fail_lost_runs(&self) {
        match self.repo.fail_pending_runs().await {
            Ok(runs) => {
                tracing::info!(
                    event = "tune_lost_runs",
                    runs,
                    "tune: lost runs marked failed"
                );
            }
            Err(error) => {
                tracing::error!(
                    event = "tune_lost_runs",
                    "tune: lost runs not marked: {error:#}"
                );
            }
        }
    }

    /// Fresh runs `user_id` has left today under `limits`.
    async fn runs_left(&self, user_id: Uuid, limits: Limits) -> Result<u32, TuneError> {
        let used = self.repo.fetch_used_at(user_id, self.watch.now()).await?;
        Ok(used.runs_left(limits))
    }

    /// Records what `user_id` did with the cut of card `scryfall_data_id` in run `run_id`.
    ///
    /// # Errors
    ///
    /// [`TuneError::UnknownCut`] when the run isn't the caller's or hasn't shown a cut of that
    /// card, or Tune isn't open to the account, and [`TuneError::Database`] on a database
    /// failure.
    pub async fn record_event(
        &self,
        user_id: Uuid,
        run_id: Uuid,
        scryfall_data_id: Uuid,
        action: TuneAction,
    ) -> Result<(), TuneError> {
        if self.limits_of(user_id).await?.is_none() {
            return Err(TuneError::UnknownCut);
        }
        if self
            .repo
            .record_event(user_id, run_id, scryfall_data_id, action)
            .await?
        {
            Ok(())
        } else {
            Err(TuneError::UnknownCut)
        }
    }

    /// Stores what `user_id` thought of one cut of run `run_id`, in place of any rating they
    /// gave that cut before. The rating is kept for people to read: nothing here reaches a
    /// model, and the note is in no log line.
    ///
    /// # Errors
    ///
    /// [`TuneError::UnknownCut`] when the run isn't the caller's or hasn't shown a cut of that
    /// card, or Tune isn't open to the account, and [`TuneError::Database`] on a database
    /// failure.
    pub async fn rate(
        &self,
        user_id: Uuid,
        run_id: Uuid,
        rating: &Rating,
    ) -> Result<(), TuneError> {
        if self.limits_of(user_id).await?.is_none() {
            return Err(TuneError::UnknownCut);
        }
        if self.repo.record_rating(user_id, run_id, rating).await? {
            Ok(())
        } else {
            Err(TuneError::UnknownCut)
        }
    }

    /// The commander's synergy payload, when it has one that parses. A failure here is logged
    /// and the brief goes without play rates.
    async fn play_rates(&self, commander_id: Uuid) -> Option<SynergyPayload> {
        match self.cards.commander_synergy_payload(commander_id).await {
            Ok(payload) => payload.and_then(|payload| serde_json::from_value(payload).ok()),
            Err(e) => {
                tracing::warn!(%commander_id, "tune: no play rates, the synergy read failed: {e}");
                None
            }
        }
    }
}

/// One reserved run and what finishing it needs, owned so it outlives the request.
struct Run<R, C> {
    id: Uuid,
    job: Job,
    repo: R,
    cards: C,
    advisor: Arc<dyn DeckAdvisor>,
    arm: Arm,
    breaker: Arc<Breaker>,
    operator: Option<Operator>,
    watch: Watch,
}

/// What a request for a run works with once Tune is on for its account and its deck is read.
struct Asked {
    advisor: Arc<dyn DeckAdvisor>,
    limits: Limits,
    deck: Deck,
    /// The commander's synergy payload, when it has one.
    play_rates: Option<SynergyPayload>,
    brief: Brief,
    key: RunKey,
}

/// What a run is for, with what only that work needs.
#[derive(Debug)]
enum Job {
    /// The cards the deck would miss least.
    Cuts,
    /// The cards the deck is missing, picked from `List`.
    Adds(List),
}

impl Job {
    /// The feature the run is stored and logged under.
    fn feature(&self) -> Feature {
        match self {
            Self::Cuts => Feature::Cuts,
            Self::Adds(_) => Feature::Adds,
        }
    }

    /// The version of the prompt the run asks with.
    fn prompt_version(&self) -> &'static str {
        match self {
            Self::Cuts => prompt::PROMPT_VERSION,
            Self::Adds(_) => adds::prompt::PROMPT_VERSION,
        }
    }
}

/// What a run of adds builds its candidate list from, besides the deck.
#[derive(Debug)]
struct List {
    /// The colors a candidate must stay inside, one letter each.
    identity: Vec<String>,
    /// Lowercased card name to how the commander's decks play it. Empty with no commander or
    /// no play data.
    plays: HashMap<String, Play>,
    /// Lowercased names of the cards held out of the deck's list: the ones its earlier runs of
    /// adds showed and the ones the player removed from it, each for its own number of days,
    /// and the ones on its maybeboard.
    held_out: HashSet<String>,
}

/// The models and settings one pass over a deck works with.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Arm {
    /// The model that proposes.
    model: String,
    /// Whether each cut is checked, and by which model.
    checking: Checking,
    /// How hard the calls work.
    efforts: Efforts,
}

impl Arm {
    /// The arm a run falls back to when this one's proposing model refuses: the checking model
    /// proposes, and checks each cut. `None` when this arm is that one already.
    fn fallback(&self) -> Option<Self> {
        let fallback = Self {
            model: self.checking.model.clone(),
            checking: Checking {
                each_cut: true,
                model: self.checking.model.clone(),
            },
            efforts: self.efforts,
        };
        (fallback != *self).then_some(fallback)
    }
}

/// What a run has learned from its calls so far.
#[derive(Debug, Default)]
struct Work {
    /// How far the run has come. Its stage and counts only go up.
    progress: Progress,
    /// The calls that are out, each of which costs something whether or not it ever answers.
    open: Vec<OpenCall>,
    /// What every ended call used, the failed ones included.
    usage: TokenUsage,
    /// What those calls cost in millionths of a US dollar, each at its own model's price.
    cost_micro_usd: i64,
    /// The answer so far: the cuts that have passed their checks, in the order they passed.
    answer: CheckedAnswer,
}

/// A call that is out: whom it asks and what it has used so far.
#[derive(Debug)]
struct OpenCall {
    model: String,
    meter: Arc<Meter>,
}

impl Work {
    /// Notes a call to `model` going out, and gives back the meter it reports to.
    fn open(&mut self, model: &str) -> Arc<Meter> {
        let meter = Arc::new(Meter::default());
        self.open.push(OpenCall {
            model: model.to_owned(),
            meter: Arc::clone(&meter),
        });
        meter
    }

    /// Bills the open call of `meter`, which ended with `outcome`.
    fn close(&mut self, meter: &Arc<Meter>, outcome: &Result<Advice, AdvisorError>) {
        let ended = |call: &OpenCall| Arc::ptr_eq(&call.meter, meter);
        if let Some(at) = self.open.iter().position(ended) {
            let call = self.open.swap_remove(at);
            self.bill(&call.model, meter.billed(outcome));
        }
    }

    /// Bills every call still out for what it has reported: the run ends without them.
    fn close_all(&mut self) {
        for call in mem::take(&mut self.open) {
            self.bill(&call.model, call.meter.used());
        }
    }

    /// Counts `usage` of a call to `model` into the run's tokens and cost.
    fn bill(&mut self, model: &str, usage: TokenUsage) {
        self.usage = self.usage.plus(usage);
        self.cost_micro_usd = self
            .cost_micro_usd
            .saturating_add(pricing::cost_micro_usd(model, usage));
    }
}

/// A check that ended: its cut, the meter of its call and its outcome.
type LandedCheck = (Candidate, Arc<Meter>, Result<Advice, AdvisorError>);

/// The checks of a run: one call for each cut, running side by side. A run that checks no cut
/// passes each one as it starts.
#[derive(Debug, Default)]
struct Checks {
    /// The calls still out, each handing back its cut with its outcome.
    calls: JoinSet<LandedCheck>,
    /// The cuts whose check has started, in the order they started.
    started: Vec<Candidate>,
    /// The cuts whose check passed, in the order they passed.
    passed: Vec<Candidate>,
}

/// A proposal as far as its stream has come.
#[derive(Debug, Default)]
struct Proposal {
    /// Finds each cut or pick the moment it is complete.
    items: ArrayItems,
    /// The answer's text so far.
    text: String,
    /// The complete cuts, or picks of adds, so far that name a card and give a reason.
    cuts: Vec<Value>,
}

/// How the call of a run of adds ended.
enum Picked {
    /// Every place was taken by a pick, so the call was dropped before its answer ended.
    Full,
    /// The call ended on its own, with its answer or without one.
    Ended(Result<Advice, AdvisorError>),
}

/// How one pass over the deck ended.
enum Pass {
    /// It has its answer, in the run's work.
    Done,
    /// The proposing model refused before any cut was complete.
    Refused(AdvisorError),
}

/// The plan in a proposal's text, complete or not: the root's `plan` string.
static PLAN: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#""plan"\s*:\s*("(?:[^"\\]|\\.)*")"#).ok());

/// How long a run may work before it is stored as failed: inside [`RUN_LIMIT`], past which a
/// pending run reads as failed anyway and another may start on the deck.
const RUN_BUDGET: Duration = RUN_LIMIT.saturating_sub(Duration::from_secs(15));

impl<R: TuneRepository, C: CardRepository> Run<R, C> {
    /// Reserves the run with `key` under `limits` and, once it is stored, starts its work in a
    /// task of its own. Answers how the reservation went without waiting on the work.
    async fn start_reserved(
        self,
        brief: Brief,
        key: RunKey,
        limits: Limits,
    ) -> Result<Reservation, anyhow::Error> {
        let reservation = self
            .repo
            .reserve_run_at(self.id, &key, limits, self.watch.now())
            .await?;
        if matches!(reservation, Reservation::Reserved) {
            tokio::spawn(async move { self.finish(&brief).await });
        }
        Ok(reservation)
    }

    /// Does the run and logs how it ended. A run still at work after [`RUN_BUDGET`] is stopped
    /// and stored as failed with what its calls used, the ones still out by what they have
    /// reported; the cuts already stored stay. Once the run's cost is stored the owner is told if
    /// it made the free daily runs fall.
    async fn finish(self, brief: &Brief) {
        let mut work = Work::default();
        let within = time::timeout(RUN_BUDGET, self.work(brief, &mut work)).await;
        let ended = if let Ok(ended) = within {
            ended
        } else {
            self.fail(&mut work, timed_out()).await
        };
        match ended {
            Ok(()) => {}
            Err(TuneError::Advisor(error)) => {
                tracing::warn!(event = "tune_run_failed", run_id = %self.id, "{error}");
            }
            Err(error) => {
                tracing::error!(event = "tune_run_failed", run_id = %self.id, "{error:#}");
            }
        }
        self.watch.check(&self.repo).await;
    }

    /// The run itself, by what it is for. The run is stored as finished with what it has to
    /// show: for cuts the first [`MAX_CUTS`] that were shown, for adds the ones chosen.
    ///
    /// An error is one the run couldn't store or already has stored.
    async fn work(&self, brief: &Brief, work: &mut Work) -> Result<(), TuneError> {
        let (model, checks) = match &self.job {
            Job::Cuts => {
                let arm = self.cut(brief, work).await?;
                (arm.model, arm.checking.each_cut)
            }
            Job::Adds(list) => {
                self.add(brief, list, work).await?;
                (self.arm.model.clone(), false)
            }
        };
        work.close_all();
        tracing::info!(
            event = "tune_run",
            run_id = %self.id,
            feature = self.job.feature().as_str(),
            prompt_version = self.job.prompt_version(),
            model = %model,
            checks,
            tokens_in = work.usage.tokens_in,
            tokens_out = work.usage.tokens_out,
            cost_micro_usd = work.cost_micro_usd,
            kept = work.answer.cuts.len().saturating_add(work.answer.adds.len()),
            notes = work.answer.notes.len(),
        );
        self.repo
            .complete_run(self.id, work.usage, work.cost_micro_usd, &work.answer)
            .await?;
        Ok(())
    }

    /// A run of cuts: one pass over the deck with the run's own arm, and when its proposing
    /// model refuses, one more with the arm it falls back to. Gives back the arm that answered.
    /// The run is stored as failed when a refusal has nowhere to fall back to.
    async fn cut(&self, brief: &Brief, work: &mut Work) -> Result<Arm, TuneError> {
        let mut arm = self.arm.clone();
        if let Pass::Refused(refusal) = self.pass(brief, &arm, work).await? {
            let Some(fallback) = arm.fallback() else {
                return self.fail(work, refusal).await.map(|()| arm);
            };
            work.answer.notes.push(format!(
                "{} refused; the run goes on with {} and a check of each cut",
                arm.model, fallback.model
            ));
            arm = fallback;
            if let Pass::Refused(refusal) = self.pass(brief, &arm, work).await? {
                return self.fail(work, refusal).await.map(|()| arm);
            }
        }
        Ok(arm)
    }

    /// A run of adds: builds the list the model picks from out of the card pool for the
    /// colors and play data in `list`, asks the run's model once with no fallback, and stores
    /// each pick that holds up under the caps, and so shows it, the moment it is complete in the
    /// stream. A pick shown keeps its place to the end: the choice over the whole answer only
    /// takes the places still empty.
    ///
    /// No pick gets a call of its own. A deck with no card to pick from is asked nothing and
    /// its run fails, so it costs the player none of the day's runs. The run also fails when
    /// the pool can't be read, and when the call gives
    /// no answer before a pick that holds up: places are only filled by code beside an answer
    /// of the model's. A call that breaks after such a pick keeps the picks that were complete.
    /// A call whose picks take every place is dropped there, and the run finishes with them.
    /// A failed run is stored with what the call cost.
    async fn add(&self, brief: &Brief, list: &List, work: &mut Work) -> Result<(), TuneError> {
        let mut names: Vec<String> = list.plays.keys().cloned().collect();
        names.sort_unstable();
        let mut pool = match self.repo.fetch_add_pool(&list.identity, &names).await {
            Ok(pool) => pool,
            Err(error) => {
                work.close_all();
                self.repo
                    .fail_run(self.id, work.usage, work.cost_micro_usd, None)
                    .await?;
                return Err(TuneError::Database(error));
            }
        };
        pool.retain(|card| !list.held_out.contains(&card.card.name.to_lowercase()));
        let listed = adds::candidates::mix(
            brief,
            &pool,
            &list.plays,
            &list.identity,
            adds::prompt::LIST_SIZE,
        );
        work.answer.notes = listed.log;
        if listed.candidates.is_empty() {
            work.answer
                .notes
                .push("no card to pick from, nothing was asked".to_owned());
            self.save(work, Shown::More).await;
            let nothing = anyhow!("no card in the deck's colors to pick from, nothing was asked");
            return self.fail(work, AdvisorError::Call(nothing)).await;
        }
        let user = adds::prompt::user(brief, &listed.candidates);
        let screen = adds::checks::Screen::new(brief, &listed.candidates, &user);
        // Stored before the call, so a run that fails with nothing to show still says its list.
        self.save(work, Shown::More).await;
        let request = AdvisorRequest {
            model: self.arm.model.clone(),
            system: adds::prompt::system(),
            user: user.clone(),
            schema: adds::prompt::schema(),
            effort: self.arm.efforts.propose,
            thinking: Thinking::Unset,
            max_tokens: adds::prompt::MAX_TOKENS,
        };
        let (proposal, picked) = self.pick(request, &screen, work).await;
        let answer = match picked {
            Picked::Ended(Ok(advice)) => advice.answer,
            Picked::Ended(Err(error)) if work.answer.adds.is_empty() => {
                return self.fail(work, error).await;
            }
            Picked::Ended(Err(error)) => {
                work.answer.notes.push(format!(
                    "proposal stream failed ({error}) after {} complete picks; those stay",
                    proposal.cuts.len()
                ));
                json!({"plan": proposal.plan(), "adds": proposal.cuts})
            }
            Picked::Full => {
                work.answer.notes.push(format!(
                    "every place was taken after {} complete picks; the call was dropped there",
                    proposal.cuts.len()
                ));
                json!({"plan": proposal.plan(), "adds": proposal.cuts})
            }
        };
        let chosen = screen.choose(&answer);
        work.answer.plan = chosen.plan;
        // What the player has already seen keeps its place; the choice over the whole answer
        // only takes the places after it.
        for add in chosen.adds {
            let shown = &mut work.answer.adds;
            let seen = shown
                .iter()
                .any(|seen| seen.scryfall_data_id == add.add.scryfall_data_id);
            if shown.len() < adds::prompt::SHOWN && !seen {
                shown.push(add.add);
            }
        }
        work.answer.notes.extend(chosen.notes);
        Ok(())
    }

    /// Asks the run's model for adds with `request` and follows the answer as it streams: each
    /// complete pick goes through `screen` and, when it holds up, straight to the player.
    /// The call is dropped the moment [`adds::prompt::SHOWN`] picks are with the player: no
    /// later pick could take a place.
    /// Gives back the proposal as far as it came and how the call ended, which is billed by
    /// then: a call that was dropped or ran out of time by what it had reported.
    async fn pick(
        &self,
        request: AdvisorRequest,
        screen: &adds::checks::Screen<'_>,
        work: &mut Work,
    ) -> (Proposal, Picked) {
        let mut proposal = Proposal::default();
        let (events, mut arriving) = mpsc::unbounded_channel();
        let meter = work.open(&request.model);
        let outcome = {
            let call = self
                .advisor
                .advise_metered(request, events, Arc::clone(&meter));
            let call = time::timeout(CALL_LIMIT, call);
            tokio::pin!(call);
            loop {
                tokio::select! {
                    biased;
                    Some(event) = arriving.recv() => {
                        self.follow_picks(event, screen, &mut proposal, work).await;
                        if work.answer.adds.len() >= adds::prompt::SHOWN {
                            break None;
                        }
                    }
                    outcome = &mut call => break Some(outcome.unwrap_or(Err(timed_out()))),
                }
            }
        };
        let Some(outcome) = outcome else {
            // Billed as a call that ran out of time is: by what it had reported.
            work.close(&meter, &Err(timed_out()));
            return (proposal, Picked::Full);
        };
        work.close(&meter, &outcome);
        while let Ok(event) = arriving.try_recv() {
            self.follow_picks(event, screen, &mut proposal, work).await;
        }
        (proposal, Picked::Ended(outcome))
    }

    /// Takes one event of a proposal of adds into the run: text that completes a pick puts
    /// every complete pick through `screen` again, and the first [`adds::prompt::SHOWN`] that
    /// hold up are stored for the player.
    async fn follow_picks(
        &self,
        event: CallEvent,
        screen: &adds::checks::Screen<'_>,
        proposal: &mut Proposal,
        work: &mut Work,
    ) {
        let mut shown = Shown::Same;
        match event {
            CallEvent::Sent => work.progress.stage = work.progress.stage.max(Stage::Picking),
            CallEvent::Text(text) => {
                proposal.text.push_str(&text);
                let found = proposal.cuts.len();
                let complete = proposal.items.feed(&text);
                proposal.cuts.extend(
                    complete
                        .iter()
                        .filter_map(|item| serde_json::from_str::<Value>(item).ok())
                        .filter(is_a_cut),
                );
                if proposal.cuts.len() == found {
                    return;
                }
                let arriving = screen.arriving(&json!({"adds": proposal.cuts}));
                work.progress.candidates = work.progress.candidates.max(count(arriving.proposed));
                // Only ever added to, so a card the player has seen is never taken back.
                for add in arriving.adds {
                    let seen = work
                        .answer
                        .adds
                        .iter()
                        .any(|seen| seen.scryfall_data_id == add.add.scryfall_data_id);
                    if work.answer.adds.len() < adds::prompt::SHOWN && !seen {
                        work.answer.adds.push(add.add);
                        shown = Shown::More;
                    }
                }
            }
        }
        self.save(work, shown).await;
    }

    /// One pass over the deck with `arm`: asks its model for cuts, about a shortlist where the
    /// commander's play data gives one and about the whole deck otherwise, and puts each cut
    /// through the code's checks the moment it is complete in the proposal's stream.
    ///
    /// With `arm` checking each cut, a cut the code keeps gets a call of its own and is stored,
    /// and so shown, the moment that passes; when fewer than [`prompt::MIN_KEPT`] pass, the
    /// model is asked once more for other cards and those are checked the same way. Without,
    /// a cut the code keeps is stored at once and nothing more is asked.
    ///
    /// A proposal whose answer breaks its schema before a complete cut is asked again, once.
    /// The run fails when the proposal gives no answer before its first complete cut, and when
    /// the refill it needed gives none. A proposal that breaks after a complete cut keeps its
    /// cuts and their checks, but with no check of each cut the run fails when the code kept
    /// none of them. A check that gives no answer only drops its cut. A failed run is stored
    /// with what every call cost; the cuts already stored stay.
    async fn pass(&self, brief: &Brief, arm: &Arm, work: &mut Work) -> Result<Pass, TuneError> {
        let candidates = shortlist::candidates(brief, shortlist::SIZE);
        let mut screen = candidates.clone().map_or_else(
            || Screen::new(brief),
            |candidates| Screen::for_shortlist(brief, candidates),
        );
        let read = screen.read();
        tracing::info!(
            event = "tune_read",
            run_id = %self.id,
            read = read.as_str(),
            model = %arm.model,
            "a Cuts pass reads the deck"
        );
        work.answer.read = Some(read.as_str().to_owned());
        // Stored before the call, so a run that fails with nothing to show still says it.
        self.save(work, Shown::More).await;
        let request = AdvisorRequest {
            model: arm.model.clone(),
            system: prompt::system(read),
            user: candidates.as_deref().map_or_else(
                || prompt::user(brief),
                |candidates| prompt::shortlist_user(brief, candidates),
            ),
            schema: prompt::schema(read),
            effort: arm.efforts.propose,
            thinking: Thinking::Unset,
            max_tokens: prompt::PROPOSE_MAX_TOKENS,
        };
        let mut checks = Checks::default();
        let (mut proposal, mut outcome) = self
            .propose(request.clone(), brief, arm, &mut screen, &mut checks, work)
            .await;
        if let Err(AdvisorError::NoAnswer {
            reason: NoAnswer::SchemaMismatch,
            ..
        }) = &outcome
            && proposal.cuts.is_empty()
        {
            work.answer
                .notes
                .push("the proposal broke its schema and was asked again".to_owned());
            (proposal, outcome) = self
                .propose(request, brief, arm, &mut screen, &mut checks, work)
                .await;
        }
        let mut broke = None;
        match outcome {
            Ok(advice) => {
                proposal.settle(&advice.answer, &mut work.answer);
            }
            Err(error) if proposal.cuts.is_empty() => {
                if matches!(
                    error,
                    AdvisorError::NoAnswer {
                        reason: NoAnswer::Refused,
                        ..
                    }
                ) {
                    return Ok(Pass::Refused(error));
                }
                return self.fail(work, error).await.map(|()| Pass::Done);
            }
            Err(error) => {
                work.answer.plan = proposal.plan();
                work.answer.notes.push(proposal.broken_note(&error, arm));
                broke = Some(error);
            }
        }
        self.learn(&mut screen, &proposal.cuts).await;
        let screened = screen.check(&json!({"cuts": proposal.cuts}), &[]);
        let shown = self.start(brief, arm, read, &screened.candidates, &mut checks, work);
        // The code's notes come before the checks' own, whenever each check landed.
        work.answer.notes.splice(0..0, screened.notes);
        work.progress.candidates = work.progress.candidates.max(count(proposal.cuts.len()));
        // With nothing to check the run is still picking: the refill names cuts again.
        if arm.checking.each_cut && !checks.started.is_empty() {
            work.progress.stage = work.progress.stage.max(Stage::Checking);
        }
        self.save(work, shown).await;
        if let Some(error) = broke
            && !arm.checking.each_cut
            && work.answer.cuts.is_empty()
        {
            // The notes say which cuts came and why each was dropped.
            self.save(work, Shown::More).await;
            return self.fail(work, error).await.map(|()| Pass::Done);
        }
        while let Some(landed) = checks.calls.join_next().await {
            self.land(landed, &mut checks, work).await;
        }

        if arm.checking.each_cut && checks.passed.len() < prompt::MIN_KEPT {
            self.refill(brief, arm, &screen, screened.capped, &mut checks, work)
                .await?;
        }
        Ok(Pass::Done)
    }

    /// Asks `arm`'s model for cuts with `request` and follows the answer as it streams: each
    /// complete cut goes through `screen` and on to its check or straight to the player. Gives
    /// back the proposal as far as it came and how the call ended, which is billed by then.
    async fn propose(
        &self,
        request: AdvisorRequest,
        brief: &Brief,
        arm: &Arm,
        screen: &mut Screen<'_>,
        checks: &mut Checks,
        work: &mut Work,
    ) -> (Proposal, Result<Advice, AdvisorError>) {
        let mut proposal = Proposal::default();
        let (events, mut arriving) = mpsc::unbounded_channel();
        let meter = work.open(&arm.model);
        let outcome = {
            let call = self
                .advisor
                .advise_metered(request, events, Arc::clone(&meter));
            let call = time::timeout(CALL_LIMIT, call);
            tokio::pin!(call);
            loop {
                tokio::select! {
                    biased;
                    Some(event) = arriving.recv() => {
                        self.follow(event, brief, arm, screen, &mut proposal, checks, work).await;
                    }
                    Some(landed) = checks.calls.join_next() => {
                        self.land(landed, checks, work).await;
                    }
                    outcome = &mut call => break outcome,
                }
            }
        }
        .unwrap_or(Err(timed_out()));
        work.close(&meter, &outcome);
        while let Ok(event) = arriving.try_recv() {
            self.follow(event, brief, arm, screen, &mut proposal, checks, work)
                .await;
        }
        (proposal, outcome)
    }

    /// Asks once more for cuts when too few passed: the proposal again, told every card
    /// already looked at, `capped` included, with each new cut the code keeps checked like
    /// the first round's. A shortlist's proposal is asked about a longer shortlist without the
    /// cards already looked at, with no thinking. The run fails when this call gives no answer.
    async fn refill(
        &self,
        brief: &Brief,
        arm: &Arm,
        screen: &Screen<'_>,
        capped: Vec<String>,
        checks: &mut Checks,
        work: &mut Work,
    ) -> Result<(), TuneError> {
        let tried: Vec<String> = checks
            .started
            .iter()
            .map(|candidate| candidate.cut.name.clone())
            .chain(capped)
            .collect();
        let want = MAX_CANDIDATES.saturating_sub(checks.passed.len());
        let read = screen.read();
        let wider = match read {
            Read::Full => None,
            Read::Shortlist => shortlist::candidates(
                brief,
                shortlist::SIZE.saturating_add(shortlist::REFILL_WIDENS_BY),
            ),
        };
        let open: Option<Vec<String>> = wider.map(|wider| {
            wider
                .into_iter()
                .filter(|name| !tried.contains(name))
                .collect()
        });
        let wider_screen = open.clone().map(|open| {
            let mut wider = Screen::for_shortlist(brief, open);
            wider.learn(screen.known().iter().cloned());
            wider
        });
        let refill = AdvisorRequest {
            model: arm.model.clone(),
            system: prompt::system(read),
            user: open.as_deref().map_or_else(
                || prompt::refill_user(brief, &tried, want),
                |open| prompt::shortlist_refill_user(brief, open, &tried, want),
            ),
            schema: prompt::schema(read),
            effort: match read {
                Read::Full => REFILL_EFFORT,
                Read::Shortlist => SHORTLIST_REFILL_EFFORT,
            },
            thinking: match read {
                Read::Full => Thinking::Unset,
                Read::Shortlist => Thinking::Off,
            },
            max_tokens: prompt::PROPOSE_MAX_TOKENS,
        };
        let meter = work.open(&arm.model);
        let outcome = ask(self.advisor.as_ref(), refill, &meter).await;
        work.close(&meter, &outcome);
        let advice = match outcome {
            Ok(advice) => advice,
            Err(error) => {
                work.answer.notes.push("refill: no answer".to_owned());
                return self.fail(work, error).await;
            }
        };
        let named = advice
            .answer
            .get("cuts")
            .and_then(Value::as_array)
            .map_or_default(Vec::as_slice);
        let is_tried = |cut: &Value| {
            let name = cut.get("name").and_then(Value::as_str).unwrap_or_default();
            tried
                .iter()
                .any(|tried| tried.eq_ignore_ascii_case(name.trim()))
        };
        let new: Vec<Value> = named.iter().filter(|cut| !is_tried(cut)).cloned().collect();
        let mut again = wider_screen.unwrap_or_else(|| screen.clone());
        self.learn(&mut again, &new).await;
        let fresh = again.check(&json!({"cuts": new}), &checks.passed);
        let passed_before = checks.passed.len();
        let started_before = checks.started.len();
        for candidate in &fresh.candidates {
            self.check(brief, arm, read, candidate, checks, work);
        }
        work.progress.candidates = work
            .progress
            .candidates
            .saturating_add(count(fresh.candidates.len()));
        work.progress.to_check = count(checks.started.len());
        if !checks.started.is_empty() {
            work.progress.stage = work.progress.stage.max(Stage::Checking);
        }
        self.save(work, Shown::Same).await;
        while let Some(landed) = checks.calls.join_next().await {
            self.land(landed, checks, work).await;
        }
        work.answer.notes.push(format!(
            "refill: model named {}, {} new after checks, {} kept",
            named.len(),
            checks.started.len().saturating_sub(started_before),
            checks.passed.len().saturating_sub(passed_before)
        ));
        Ok(())
    }

    /// Takes one event of the first proposal into the run. Once the call is sent the run is
    /// picking. Text is scanned for complete cuts; each one that names a card and gives a
    /// reason is a candidate, and every candidate the code's checks keep goes on at once: to
    /// its check, or with no checks to the player.
    #[expect(
        clippy::too_many_arguments,
        reason = "the proposal's state, the run's and what both are read against"
    )]
    async fn follow(
        &self,
        event: CallEvent,
        brief: &Brief,
        arm: &Arm,
        screen: &mut Screen<'_>,
        proposal: &mut Proposal,
        checks: &mut Checks,
        work: &mut Work,
    ) {
        let mut shown = Shown::Same;
        match event {
            CallEvent::Sent => work.progress.stage = work.progress.stage.max(Stage::Picking),
            CallEvent::Text(text) => {
                proposal.text.push_str(&text);
                let found = proposal.cuts.len();
                let complete = proposal.items.feed(&text);
                proposal.cuts.extend(
                    complete
                        .iter()
                        .filter_map(|item| serde_json::from_str::<Value>(item).ok())
                        .filter(is_a_cut),
                );
                if proposal.cuts.len() == found {
                    return;
                }
                work.progress.candidates = work.progress.candidates.max(count(proposal.cuts.len()));
                self.learn(screen, proposal.cuts.get(found..).unwrap_or_default())
                    .await;
                let screened = screen.check(&json!({"cuts": proposal.cuts}), &[]);
                shown = self.start(
                    brief,
                    arm,
                    screen.read(),
                    &screened.candidates,
                    checks,
                    work,
                );
            }
        }
        self.save(work, shown).await;
    }

    /// Looks up which of the capitalized names in the reasons of `cuts` are real cards the deck
    /// doesn't hold, so `screen` can drop a reason that leans on one. A lookup that fails is
    /// logged and those reasons go unchecked for it.
    async fn learn(&self, screen: &mut Screen<'_>, cuts: &[Value]) {
        let mut names: Vec<String> = cuts
            .iter()
            .filter_map(|cut| cut.get("reason").and_then(Value::as_str))
            .flat_map(factcheck::named_phrases)
            .filter(|name| !screen.known().contains(name))
            .collect();
        names.sort();
        names.dedup();
        if names.is_empty() {
            return;
        }
        match self
            .cards
            .find_cards_by_exact_names(&names, Accents::Kept)
            .await
        {
            Ok(cards) => screen.learn(
                cards
                    .into_iter()
                    .map(|card| card.scryfall_data.name)
                    .filter(|name| names.contains(name)),
            ),
            Err(error) => {
                tracing::warn!(run_id = %self.id, "tune: card names not looked up: {error}");
            }
        }
    }

    /// Sends on each of `candidates` that hasn't gone yet: to its check when `arm` checks each
    /// cut, and otherwise straight into the answer, while there is room. The code's checks keep
    /// the same cuts of a longer answer as of the same answer cut short, so the candidates past
    /// the ones already started are the new ones. Says whether the answer grew.
    fn start(
        &self,
        brief: &Brief,
        arm: &Arm,
        read: Read,
        candidates: &[Candidate],
        checks: &mut Checks,
        work: &mut Work,
    ) -> Shown {
        let mut shown = Shown::Same;
        for candidate in candidates.iter().skip(checks.started.len()) {
            if arm.checking.each_cut {
                self.check(brief, arm, read, candidate, checks, work);
                continue;
            }
            checks.started.push(candidate.clone());
            checks.passed.push(candidate.clone());
            if work.answer.cuts.len() < MAX_CUTS {
                work.answer.cuts.push(candidate.cut.clone());
                shown = Shown::More;
            }
        }
        if arm.checking.each_cut {
            work.progress.to_check = count(checks.started.len());
        }
        shown
    }

    /// Starts the check of `candidate` as a call of its own to `arm`'s checking model, which
    /// ends after [`CALL_LIMIT`] at the latest, or twice that when its answer breaks its schema
    /// and it is asked again.
    fn check(
        &self,
        brief: &Brief,
        arm: &Arm,
        read: Read,
        candidate: &Candidate,
        checks: &mut Checks,
        work: &mut Work,
    ) {
        checks.started.push(candidate.clone());
        let Some(user) = prompt::verify_user(brief, &candidate.cut, read) else {
            return;
        };
        let request = AdvisorRequest {
            model: arm.checking.model.clone(),
            system: prompt::verify_system(),
            user,
            schema: prompt::verify_schema(),
            effort: arm.efforts.verify,
            thinking: Thinking::Unset,
            max_tokens: prompt::VERIFY_MAX_TOKENS,
        };
        let advisor = Arc::clone(&self.advisor);
        let candidate = candidate.clone();
        let meter = work.open(&arm.checking.model);
        checks.calls.spawn(async move {
            let outcome = ask(advisor.as_ref(), request, &meter).await;
            (candidate, meter, outcome)
        });
    }

    /// Takes one finished check into the run: a cut that passed is stored at once, while there
    /// is room for it, and any other is noted. A check that gave no answer drops its cut.
    async fn land(
        &self,
        landed: Result<LandedCheck, JoinError>,
        checks: &mut Checks,
        work: &mut Work,
    ) {
        work.progress.checked = work.progress.checked.saturating_add(1);
        let mut shown = Shown::Same;
        if let Ok((_, meter, outcome)) = &landed {
            work.close(meter, outcome);
        }
        match landed {
            Ok((candidate, _, Ok(advice))) => match checks::verdict(&advice.answer) {
                Some(true) => {
                    if work.answer.cuts.len() < MAX_CUTS {
                        work.answer.cuts.push(candidate.cut.clone());
                        shown = Shown::More;
                    }
                    checks.passed.push(candidate);
                }
                Some(false) => {
                    work.answer
                        .notes
                        .push(format!("verify dropped: {}", candidate.cut.name));
                }
                None => work.answer.notes.push(no_verdict(&candidate)),
            },
            Ok((candidate, _, Err(error))) => {
                tracing::warn!(run_id = %self.id, card = %candidate.cut.name, "tune: a check gave no answer: {error}");
                if error.is_provider_refusal() {
                    self.trip(&error).await;
                }
                work.answer.notes.push(no_verdict(&candidate));
            }
            Err(error) => {
                tracing::error!(run_id = %self.id, "tune: a check never ended: {error}");
            }
        }
        self.save(work, shown).await;
    }

    /// Stores the run's progress, and with [`Shown::More`] its cuts so far. Progress that fails
    /// to store is logged and the run goes on, since the finished run stores its whole answer
    /// again.
    async fn save(&self, work: &Work, shown: Shown) {
        let answer = (shown == Shown::More).then_some(&work.answer);
        if let Err(error) = self
            .repo
            .save_progress(self.id, work.progress, answer)
            .await
        {
            tracing::warn!(run_id = %self.id, "tune: progress not stored: {error:#}");
        }
    }

    /// Stores the run as failed with `error`, which it returns. The run's cost is what every
    /// call cost, the ones still out by what they have reported. A call the service
    /// refused for the account's own standing used nothing, is stored as that kind of failure,
    /// and takes Tune down for a while.
    async fn fail(&self, work: &mut Work, error: AdvisorError) -> Result<(), TuneError> {
        work.close_all();
        let failure = if error.is_provider_refusal() {
            self.trip(&error).await;
            Some(Failure::ProviderDown)
        } else {
            None
        };
        self.repo
            .fail_run(self.id, work.usage, work.cost_micro_usd, failure)
            .await?;
        Err(TuneError::Advisor(error))
    }

    /// Takes Tune down for the breaker's window after `refusal`, and mails the operator when it
    /// is the first of its UTC day. A mail that fails to send is logged; the run goes on to its
    /// end either way.
    async fn trip(&self, refusal: &AdvisorError) {
        let trip = self.breaker.trip(Utc::now().date_naive());
        let down_for_secs = self.breaker.window().as_secs();
        tracing::error!(
            event = "tune_provider_down",
            run_id = %self.id,
            down_for_secs,
            "tune: the provider refused a call, Tune is down: {refusal}"
        );
        let Some(operator) = self.operator.as_ref().filter(|_| trip.first_today) else {
            return;
        };
        let text = format!(
            "The AI provider refused a Tune call, so Tune is down for players for the next \
             {down_for_secs} seconds, and again after every further refusal. No player was \
             charged a run.\n\nWhat it said: {refusal}\n\nCheck the provider account's \
             credit, billing and API key. This is the only email about it today."
        );
        let email = SendEmail {
            to: operator.address.clone(),
            subject: "Tune is down: the AI provider refused a call".to_owned(),
            html_body: format!("<pre>{}</pre>", escape_html(&text)),
            text_body: Some(text),
            reply_to: None,
            from_name: None,
            headers: Vec::new(),
        };
        if let Err(error) = operator.sender.send_email(email).await {
            tracing::error!(run_id = %self.id, "tune: the operator wasn't mailed: {error}");
        }
    }
}

/// `text` with the characters HTML reads as markup written out.
fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// Asks `advisor` one question nothing follows the stream of, within [`CALL_LIMIT`]. An answer
/// that breaks its schema is thrown away and the question asked again, once; what the first
/// call used is counted into whatever the second gives back. Both report to `meter`.
async fn ask(
    advisor: &dyn DeckAdvisor,
    request: AdvisorRequest,
    meter: &Arc<Meter>,
) -> Result<Advice, AdvisorError> {
    let once = |request: AdvisorRequest| async move {
        let (unfollowed, _events) = mpsc::unbounded_channel();
        let call = advisor.advise_metered(request, unfollowed, Arc::clone(meter));
        time::timeout(CALL_LIMIT, call)
            .await
            .unwrap_or(Err(timed_out()))
    };
    let first = once(request.clone()).await;
    let Err(AdvisorError::NoAnswer {
        reason: NoAnswer::SchemaMismatch,
        usage: thrown_away,
    }) = first
    else {
        return first;
    };
    meter.settle(thrown_away);
    match once(request).await {
        Ok(mut advice) => {
            advice.usage = advice.usage.plus(thrown_away);
            Ok(advice)
        }
        Err(AdvisorError::NoAnswer { reason, usage }) => Err(AdvisorError::NoAnswer {
            reason,
            usage: usage.plus(thrown_away),
        }),
        Err(AdvisorError::Call(error)) => {
            tracing::warn!("tune: a call asked again after a broken schema failed: {error:#}");
            Err(AdvisorError::NoAnswer {
                reason: NoAnswer::SchemaMismatch,
                usage: thrown_away,
            })
        }
    }
}

impl Proposal {
    /// The note on a proposal of `arm` that broke with `error` after a complete cut.
    fn broken_note(&self, error: &AdvisorError, arm: &Arm) -> String {
        let next = if arm.checking.each_cut {
            "those go on, the refill covers the rest"
        } else {
            "those stay"
        };
        format!(
            "proposal stream failed ({error}) after {} complete cuts; {next}",
            self.cuts.len()
        )
    }

    /// Takes the whole `answer` of the call into `checked`: its plan, and any cut the scan of
    /// the stream missed, which joins at the end so no check already out is restarted.
    fn settle(&mut self, answer: &Value, checked: &mut CheckedAnswer) {
        let plan = answer.get("plan").and_then(Value::as_str);
        plan.unwrap_or_default().clone_into(&mut checked.plan);
        let whole = answer
            .get("cuts")
            .and_then(Value::as_array)
            .map_or_default(Vec::as_slice);
        let names = |cuts: &[Value]| {
            cuts.iter()
                .map(|cut| cut.get("name").cloned())
                .collect::<Vec<_>>()
        };
        if names(whole) != names(&self.cuts) {
            checked.notes.push(format!(
                "stream scan saw {} cuts, the whole answer has {}",
                self.cuts.len(),
                whole.len()
            ));
            let missed = whole.iter().skip(self.cuts.len()).cloned();
            self.cuts.extend(missed);
        }
    }

    /// The plan as far as the text holds it whole, else empty.
    fn plan(&self) -> String {
        PLAN.as_ref()
            .and_then(|plan| plan.captures(&self.text))
            .and_then(|found| serde_json::from_str(found.get(1)?.as_str()).ok())
            .unwrap_or_default()
    }
}

/// Whether a run's stored cuts changed with its progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// The same cuts as before.
    Same,
    /// One more cut.
    More,
}

/// The effort of the refill of a proposal that read the whole deck. It only runs when the first
/// list was thin, and it is already the slow path.
const REFILL_EFFORT: Effort = Effort::Medium;

/// The effort of the refill of a shortlist's proposal, which is asked with no thinking.
const SHORTLIST_REFILL_EFFORT: Effort = Effort::Low;

/// Every set of `ids`, the empty one included, each in the order given.
fn sets_of(ids: &[Uuid]) -> Vec<Vec<Uuid>> {
    ids.iter().fold(vec![Vec::new()], |mut sets, id| {
        let with_id: Vec<Vec<Uuid>> = sets.iter().map(|set| [&set[..], &[*id]].concat()).collect();
        sets.extend(with_id);
        sets
    })
}

/// Whether an object out of a proposal's stream is a cut worth checking: it names a card and
/// gives a reason.
fn is_a_cut(item: &Value) -> bool {
    ["name", "reason"].into_iter().all(|field| {
        item.get(field)
            .and_then(Value::as_str)
            .is_some_and(|text| !text.is_empty())
    })
}

/// The note for a cut whose check gave no verdict.
fn no_verdict(candidate: &Candidate) -> String {
    format!("verify: no answer for {}, dropped", candidate.cut.name)
}

/// A call that ran past [`CALL_LIMIT`]. What it used is on its meter.
fn timed_out() -> AdvisorError {
    AdvisorError::NoAnswer {
        reason: NoAnswer::TimedOut,
        usage: TokenUsage::default(),
    }
}

/// `number` as a stored count.
fn count(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}
