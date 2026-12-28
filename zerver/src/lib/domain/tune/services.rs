//! The Tune service: a deck's cuts within the run limits, and what players did with them.

use std::sync::Arc;

use tokio::sync::mpsc;
use tokio::time;
use uuid::Uuid;
use zwipe_core::domain::deck::Deck;
use zwipe_core::domain::deck::requests::get_deck_profile::GetDeckProfile;
use zwipe_core::http::contracts::tune::TuneAction;

use crate::domain::card::models::synergy::SynergyPayload;
use crate::domain::card::ports::CardRepository;
use crate::domain::card::requests::get_scryfall_data::ScryfallDataIds;
use crate::domain::deck::ports::DeckService;
use crate::domain::tune::brief::Brief;
use crate::domain::tune::checks::{self, Verifying};
use crate::domain::tune::models::{
    CALL_LIMIT, CutsOutcome, Feature, KeyedRun, Limits, MIN_CARDS_FOR_CUTS, Progress, Reservation,
    RunKey, RunReport, RunState, RunToday, Stage, TokenUsage, TuneError, TuneStatus,
};
use crate::domain::tune::ports::{
    Advice, AdvisorError, AdvisorRequest, CallEvent, DeckAdvisor, NoAnswer, TuneRepository,
};
use crate::domain::tune::stream::ArrayItems;
use crate::domain::tune::{pricing, prompt};

/// Tune over its run store, the deck service that loads and guards decks, and the card
/// repository that knows how often a commander's decks play each card.
///
/// With no advisor the feature is off: every request for cuts answers [`CutsOutcome::Off`] and
/// no model is ever called.
#[derive(Debug, Clone)]
pub struct Service<R, D, C> {
    repo: R,
    decks: D,
    cards: C,
    advisor: Option<Arc<dyn DeckAdvisor>>,
    model: String,
    limits: Limits,
}

impl<R: TuneRepository, D: DeckService, C: CardRepository> Service<R, D, C> {
    /// The service asking `advisor`, when there is one, under `limits`. `model` is the model the
    /// advisor asks, which a stored run is keyed and priced by.
    pub fn new(
        repo: R,
        decks: D,
        cards: C,
        advisor: Option<Arc<dyn DeckAdvisor>>,
        model: String,
        limits: Limits,
    ) -> Self {
        Self {
            repo,
            decks,
            cards,
            advisor,
            model,
            limits,
        }
    }

    /// How Tune stands for `user_id`. With Tune off the account has no runs and nothing is read.
    ///
    /// # Errors
    ///
    /// [`TuneError::Database`] on a database failure.
    pub async fn status(&self, user_id: Uuid) -> Result<TuneStatus, TuneError> {
        if self.advisor.is_none() {
            return Ok(TuneStatus {
                enabled: false,
                runs_left: 0,
                paused: false,
            });
        }
        let used = self.repo.fetch_used(user_id).await?;
        Ok(TuneStatus {
            enabled: true,
            runs_left: used.runs_left(self.limits),
            paused: used.paused(self.limits),
        })
    }

    /// Starts finding the cards `user_id`'s deck `deck_id` would miss least, and answers at
    /// once: no model call is waited on.
    ///
    /// A finished run for the same deck in the same state, asked with the same prompt version
    /// and model, is served again and uses no run. A run already at work on it is named again.
    /// So is a run of today whose deck differed from this one only by cards it proposed to cut
    /// that have left the deck since: its whole list is served, the cards now gone included.
    /// A deck with fewer than [`MIN_CARDS_FOR_CUTS`] cards besides its commanders has nothing to
    /// cut and uses no run. Otherwise a run is reserved against the day and the month and starts in a task of its
    /// own, which [`Service::run`] reads. A run that started goes on whether or not anyone
    /// reads it.
    ///
    /// # Errors
    ///
    /// [`TuneError::Deck`] when the deck is missing, isn't the caller's or fails to load, and
    /// [`TuneError::Database`] on a database failure.
    pub async fn cuts(&self, user_id: Uuid, deck_id: Uuid) -> Result<CutsOutcome, TuneError> {
        let Some(advisor) = self.advisor.as_ref() else {
            return Ok(CutsOutcome::Off);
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
            feature: Feature::Cuts,
            fingerprint: brief.fingerprint(),
            prompt_version: prompt::PROMPT_VERSION,
            model: self.model.clone(),
        };

        match self.repo.fetch_keyed_run(&key).await? {
            Some(KeyedRun::Finished { id, answer }) => {
                return Ok(CutsOutcome::Cuts {
                    run_id: id,
                    cuts: answer.cuts,
                    runs_left: self.runs_left(user_id).await?,
                });
            }
            Some(KeyedRun::Running { id }) => {
                return Ok(CutsOutcome::Running {
                    run_id: id,
                    runs_left: self.runs_left(user_id).await?,
                });
            }
            None => {}
        }
        if let Some(run) = self
            .run_before_its_cuts(&deck, play_rates.as_ref(), &brief, &key)
            .await?
        {
            let runs_left = self.runs_left(user_id).await?;
            return Ok(match run.state {
                RunState::Done => CutsOutcome::Cuts {
                    run_id: run.id,
                    cuts: run.cuts,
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
                runs_left: self.runs_left(user_id).await?,
            });
        }

        let run_id = Uuid::new_v4();
        match self.repo.reserve_run(run_id, &key, self.limits).await? {
            Reservation::Reserved => {}
            Reservation::AlreadyRunning(id) => {
                return Ok(CutsOutcome::Running {
                    run_id: id,
                    runs_left: self.runs_left(user_id).await?,
                });
            }
            Reservation::NoRunsLeft => return Ok(CutsOutcome::NoRunsLeft),
            Reservation::Paused => return Ok(CutsOutcome::Paused),
        }

        let run = Run {
            id: run_id,
            repo: self.repo.clone(),
            advisor: Arc::clone(advisor),
            model: self.model.clone(),
        };
        tokio::spawn(async move { run.finish(&brief).await });
        Ok(CutsOutcome::Running {
            run_id,
            runs_left: self.runs_left(user_id).await?,
        })
    }

    /// The newest run of today that saw this deck before the player took out cards it proposed:
    /// the deck with one copy of each of the run's cuts it no longer holds put back has the
    /// fingerprint the run was keyed by. A deck that changed any other way matches no run. A
    /// card that can't be read back is logged and its run passed over.
    async fn run_before_its_cuts(
        &self,
        deck: &Deck,
        play_rates: Option<&SynergyPayload>,
        brief: &Brief,
        key: &RunKey,
    ) -> Result<Option<RunToday>, TuneError> {
        for run in self.repo.fetch_runs_today(key).await? {
            let gone: ScryfallDataIds = run
                .cuts
                .iter()
                .map(|cut| cut.scryfall_data_id)
                .filter(|id| brief.cards.iter().all(|card| card.scryfall_data_id != *id))
                .collect();
            if gone.is_empty() {
                continue;
            }
            let cards = match self.cards.fetch_cards(&gone).await {
                Ok(cards) if cards.len() == gone.len() => cards,
                Ok(_) => continue,
                Err(e) => {
                    tracing::warn!(run_id = %run.id, "tune: a cut card wasn't read back: {e}");
                    continue;
                }
            };
            let before = Brief::from_deck_with(deck, play_rates, cards);
            if before.is_some_and(|before| before.fingerprint() == run.fingerprint) {
                return Ok(Some(run));
            }
        }
        Ok(None)
    }

    /// Run `run_id` as it stands, with what `user_id` has left today: its state, how far it has
    /// come, and the cuts that have passed so far.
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
        Ok(RunReport {
            run,
            runs_left: self.runs_left(user_id).await?,
        })
    }

    /// Fresh runs `user_id` has left today.
    async fn runs_left(&self, user_id: Uuid) -> Result<u32, TuneError> {
        let used = self.repo.fetch_used(user_id).await?;
        Ok(used.runs_left(self.limits))
    }

    /// Records what `user_id` did with the cut of card `scryfall_data_id` in run `run_id`.
    ///
    /// # Errors
    ///
    /// [`TuneError::UnknownCut`] when the run isn't the caller's or hasn't shown a cut of that
    /// card, and [`TuneError::Database`] on a database failure.
    pub async fn record_event(
        &self,
        user_id: Uuid,
        run_id: Uuid,
        scryfall_data_id: Uuid,
        action: TuneAction,
    ) -> Result<(), TuneError> {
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
struct Run<R> {
    id: Uuid,
    repo: R,
    advisor: Arc<dyn DeckAdvisor>,
    model: String,
}

/// What a run has learned from its calls so far.
#[derive(Debug, Default)]
struct Work {
    /// How far the run has come. Its stage and counts only go up.
    progress: Progress,
    /// Finds each object of the answer now streaming.
    items: ArrayItems,
    /// The second pass, once the first has left cuts to check.
    verifying: Option<Verifying>,
}

impl<R: TuneRepository> Run<R> {
    /// Asks the model for cuts, checks them against `brief`, asks it again to check each
    /// reason, and stores the run as finished with the cuts that passed. Both answers are read
    /// as they stream: the run's stored progress follows the first, and each cut is stored the
    /// moment the second passes it. When either call gives nothing to use the run is stored as
    /// failed, with what both calls used; the cuts already stored stay. An answer with no cut
    /// left after the first checks skips the second call.
    async fn finish(self, brief: &Brief) {
        let mut work = Work::default();
        match self.work(brief, &mut work).await {
            Ok(()) => {}
            Err(TuneError::Advisor(error)) => {
                tracing::warn!(event = "tune_run_failed", run_id = %self.id, "{error}");
            }
            Err(error) => {
                tracing::error!(event = "tune_run_failed", run_id = %self.id, "{error:#}");
            }
        }
    }

    /// The run itself. An error is one the run couldn't store or already has stored.
    async fn work(&self, brief: &Brief, work: &mut Work) -> Result<(), TuneError> {
        let proposal = AdvisorRequest {
            system: prompt::system(),
            user: prompt::user(brief),
            schema: prompt::schema(),
        };
        let proposed = match self.ask(proposal, work).await {
            Ok(advice) => advice,
            Err(error) => return self.fail(TokenUsage::default(), error).await,
        };
        let mut usage = proposed.usage;
        let mut answer = checks::check(brief, &proposed.answer);
        if !answer.cuts.is_empty() {
            let verification = AdvisorRequest {
                system: prompt::verify_system(),
                user: prompt::verify_user(brief, &answer.cuts),
                schema: prompt::verify_schema(),
            };
            work.progress.to_check = count(answer.cuts.len());
            work.items = ArrayItems::new();
            work.verifying = Some(Verifying::new(answer));
            let verdicts = match self.ask(verification, work).await {
                Ok(advice) => advice,
                Err(error) => return self.fail(usage, error).await,
            };
            usage = usage.plus(verdicts.usage);
            let verified = work
                .verifying
                .as_mut()
                .map(|verifying| verifying.finish(&verdicts.answer));
            let Some(Ok(verified)) = verified else {
                let error = AdvisorError::NoAnswer {
                    reason: NoAnswer::UnreadableVerdicts,
                    usage: TokenUsage::default(),
                };
                return self.fail(usage, error).await;
            };
            answer = verified;
        }
        let cost = pricing::cost_micro_usd(&self.model, usage);
        tracing::info!(
            event = "tune_run",
            run_id = %self.id,
            feature = Feature::Cuts.as_str(),
            prompt_version = prompt::PROMPT_VERSION,
            model = %proposed.model,
            tokens_in = usage.tokens_in,
            tokens_out = usage.tokens_out,
            cost_micro_usd = cost,
            kept = answer.cuts.len(),
            notes = answer.notes.len(),
        );
        self.repo
            .complete_run(self.id, usage, cost, &answer)
            .await?;
        Ok(())
    }

    /// Makes one call, following its events into `work` and the run's stored progress while it
    /// is under way. A call still going after [`CALL_LIMIT`] is dropped and counts as failed.
    async fn ask(&self, request: AdvisorRequest, work: &mut Work) -> Result<Advice, AdvisorError> {
        let (events, mut arriving) = mpsc::unbounded_channel();
        let call = time::timeout(CALL_LIMIT, self.advisor.advise(request, events));
        tokio::pin!(call);
        let outcome = loop {
            tokio::select! {
                biased;
                Some(event) = arriving.recv() => self.follow(event, work).await,
                outcome = &mut call => break outcome,
            }
        };
        while let Ok(event) = arriving.try_recv() {
            self.follow(event, work).await;
        }
        outcome.unwrap_or(Err(AdvisorError::NoAnswer {
            reason: NoAnswer::TimedOut,
            usage: TokenUsage::default(),
        }))
    }

    /// Takes one event of a call into `work`, and stores the run's progress when it moved. A
    /// call that is sent moves the stage on. Text is scanned for finished objects: each one of
    /// the first call is a candidate, and each one of the second is a verdict, whose cut is
    /// stored at once when it passes. Progress that fails to store is logged and the run goes
    /// on, since the finished run stores its whole answer again.
    async fn follow(&self, event: CallEvent, work: &mut Work) {
        let mut passed = false;
        match event {
            CallEvent::Sent => {
                let stage = if work.verifying.is_some() {
                    Stage::Checking
                } else {
                    Stage::Picking
                };
                work.progress.stage = work.progress.stage.max(stage);
            }
            CallEvent::Text(text) => {
                let items = work.items.feed(&text);
                if items.is_empty() {
                    return;
                }
                match work.verifying.as_mut() {
                    Some(verifying) => {
                        for verdict in &items {
                            passed |= verifying.judge(verdict);
                        }
                        work.progress.checked = count(verifying.judged());
                    }
                    None => {
                        work.progress.candidates =
                            work.progress.candidates.saturating_add(count(items.len()));
                    }
                }
            }
        }
        let answer = work
            .verifying
            .as_ref()
            .filter(|_| passed)
            .map(Verifying::passed);
        if let Err(error) = self
            .repo
            .save_progress(self.id, work.progress, answer)
            .await
        {
            tracing::warn!(run_id = %self.id, "tune: progress not stored: {error:#}");
        }
    }

    /// Stores the run as failed with `error`, which it returns. The run's cost is what the
    /// calls before the failing one used, `used`, plus what the failing call itself used.
    async fn fail(&self, used: TokenUsage, error: AdvisorError) -> Result<(), TuneError> {
        let usage = match &error {
            AdvisorError::NoAnswer { usage, .. } => used.plus(*usage),
            AdvisorError::Call(_) => used,
        };
        let cost = pricing::cost_micro_usd(&self.model, usage);
        self.repo.fail_run(self.id, usage, cost).await?;
        Err(TuneError::Advisor(error))
    }
}

/// `number` as a stored count.
fn count(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}
