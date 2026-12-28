//! The Tune service: a deck's cuts within the run limits, and what players did with them.

use std::sync::Arc;

use uuid::Uuid;
use zwipe_core::domain::deck::requests::get_deck_profile::GetDeckProfile;
use zwipe_core::http::contracts::tune::TuneAction;

use crate::domain::card::models::synergy::SynergyPayload;
use crate::domain::card::ports::CardRepository;
use crate::domain::deck::ports::DeckService;
use crate::domain::tune::brief::Brief;
use crate::domain::tune::models::{
    CutsOutcome, Feature, Limits, Reservation, RunKey, TokenUsage, TuneError, TuneStatus,
};
use crate::domain::tune::ports::{
    AdvisorError, AdvisorRequest, DeckAdvisor, NoAnswer, TuneRepository,
};
use crate::domain::tune::{checks, pricing, prompt};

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

    /// The cards `user_id`'s deck `deck_id` would miss least.
    ///
    /// A finished run for the same deck in the same state, asked with the same prompt version
    /// and model, is served again and uses no run. Otherwise a run is reserved against the day
    /// and the month, the model is asked for cuts and then asked to check their reasons, and the
    /// cuts that pass are stored. A run that
    /// started finishes and is stored even when the caller stops waiting, so asking again
    /// serves it.
    ///
    /// # Errors
    ///
    /// [`TuneError::Deck`] when the deck is missing, isn't the caller's or fails to load,
    /// [`TuneError::Advisor`] when the model gives no usable answer (the run is stored as
    /// failed and doesn't count against the day), and [`TuneError::Database`] on a database
    /// failure.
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

        if let Some(saved) = self.repo.fetch_saved_run(&key).await? {
            let used = self.repo.fetch_used(user_id).await?;
            return Ok(CutsOutcome::Cuts {
                run_id: saved.id,
                cuts: saved.answer.cuts,
                runs_left: used.runs_left(self.limits),
                fresh: false,
            });
        }

        let run_id = Uuid::new_v4();
        match self.repo.reserve_run(run_id, &key, self.limits).await? {
            Reservation::Reserved => {}
            Reservation::NoRunsLeft => return Ok(CutsOutcome::NoRunsLeft),
            Reservation::Paused => return Ok(CutsOutcome::Paused),
        }

        let run = Run {
            repo: self.repo.clone(),
            advisor: Arc::clone(advisor),
            model: self.model.clone(),
            limits: self.limits,
        };
        tokio::spawn(async move { run.finish(run_id, user_id, &brief).await })
            .await
            .map_err(|e| TuneError::Database(anyhow::anyhow!("the run's task ended early: {e}")))?
    }

    /// Records what `user_id` did with the cut of card `scryfall_data_id` in run `run_id`.
    ///
    /// # Errors
    ///
    /// [`TuneError::UnknownCut`] when the run isn't the caller's, isn't finished or doesn't cut
    /// that card, and [`TuneError::Database`] on a database failure.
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
    repo: R,
    advisor: Arc<dyn DeckAdvisor>,
    model: String,
    limits: Limits,
}

impl<R: TuneRepository> Run<R> {
    /// Asks the model for cuts, checks them against `brief`, asks it again to check each
    /// reason, and stores the run as finished with the cuts that passed. When either call gives
    /// nothing to use the run is stored as failed, with what both calls used, and no cut is
    /// returned. An answer with no cut left after the first checks skips the second call.
    async fn finish(
        self,
        run_id: Uuid,
        user_id: Uuid,
        brief: &Brief,
    ) -> Result<CutsOutcome, TuneError> {
        let proposal = AdvisorRequest {
            system: prompt::system(),
            user: prompt::user(brief),
            schema: prompt::schema(),
        };
        let proposed = match self.advisor.advise(proposal).await {
            Ok(advice) => advice,
            Err(error) => return self.fail(run_id, TokenUsage::default(), error).await,
        };
        let mut usage = proposed.usage;
        let mut answer = checks::check(brief, &proposed.answer);
        if !answer.cuts.is_empty() {
            let verification = AdvisorRequest {
                system: prompt::verify_system(),
                user: prompt::verify_user(brief, &answer.cuts),
                schema: prompt::verify_schema(),
            };
            let verdicts = match self.advisor.advise(verification).await {
                Ok(advice) => advice,
                Err(error) => return self.fail(run_id, usage, error).await,
            };
            usage = usage.plus(verdicts.usage);
            let Ok(verified) = checks::verify(answer, &verdicts.answer) else {
                let error = AdvisorError::NoAnswer {
                    reason: NoAnswer::UnreadableVerdicts,
                    usage: TokenUsage::default(),
                };
                return self.fail(run_id, usage, error).await;
            };
            answer = verified;
        }
        let cost = pricing::cost_micro_usd(&self.model, usage);
        tracing::info!(
            event = "tune_run",
            %run_id,
            feature = Feature::Cuts.as_str(),
            prompt_version = prompt::PROMPT_VERSION,
            model = %proposed.model,
            tokens_in = usage.tokens_in,
            tokens_out = usage.tokens_out,
            cost_micro_usd = cost,
            kept = answer.cuts.len(),
            notes = answer.notes.len(),
        );
        self.repo.complete_run(run_id, usage, cost, &answer).await?;
        let used = self.repo.fetch_used(user_id).await?;
        Ok(CutsOutcome::Cuts {
            run_id,
            cuts: answer.cuts,
            runs_left: used.runs_left(self.limits),
            fresh: true,
        })
    }

    /// Stores run `run_id` as failed with `error`, which it returns. The run's cost is what the
    /// calls before the failing one used, `used`, plus what the failing call itself used.
    async fn fail(
        &self,
        run_id: Uuid,
        used: TokenUsage,
        error: AdvisorError,
    ) -> Result<CutsOutcome, TuneError> {
        let usage = match &error {
            AdvisorError::NoAnswer { usage, .. } => used.plus(*usage),
            AdvisorError::Call(_) => used,
        };
        let cost = pricing::cost_micro_usd(&self.model, usage);
        self.repo.fail_run(run_id, usage, cost).await?;
        Err(TuneError::Advisor(error))
    }
}
