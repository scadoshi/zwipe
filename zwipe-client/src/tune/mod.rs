//! Tune API client operations.

use std::time::Duration;

use uuid::Uuid;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::contracts::tune::{
    HttpTuneCuts, HttpTuneEvent, HttpTuneRating, HttpTuneRun, HttpTuneStatus, TuneAction,
};
use zwipe_core::http::endpoints::tune::{
    CreateTuneAdds, CreateTuneCuts, GetTuneRun, GetTuneStatus, RateTuneCut, RecordTuneEvent,
    WantMoreTuneRuns,
};

use crate::{ClientError, ZwipeClient};

/// How long one reading of a run waits for its answer: a run is read about once a second, so a
/// stalled reading is worth dropping for the next one.
pub const RUN_READ_TIMEOUT: Duration = Duration::from_secs(10);

impl ZwipeClient {
    /// Reads whether Tune can run for the user: on or off, runs left today, paused or not.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status, or the reply doesn't decode.
    pub async fn tune_status(&self, session: &Session) -> Result<HttpTuneStatus, ClientError> {
        self.call(GetTuneStatus, Some(session)).await
    }

    /// Asks for the cards deck `deck_id` would miss least. The server answers at once: with the
    /// cuts when the deck hasn't changed since a saved answer, else with the id of a run to
    /// read with [`ZwipeClient::tune_run`]. A new run uses one of the day's runs.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status (404 for a deck that isn't the user's), or the reply doesn't decode.
    pub async fn tune_cuts(
        &self,
        deck_id: Uuid,
        session: &Session,
    ) -> Result<HttpTuneCuts, ClientError> {
        self.call(CreateTuneCuts(deck_id), Some(session)).await
    }

    /// Asks for the cards deck `deck_id` is missing. The server answers at once with the id of a
    /// run to read with [`ZwipeClient::tune_run`], whose `adds` are the cards, or with why
    /// nothing ran: no runs left, paused, down or off. It never answers with cuts. A saved
    /// answer comes back as a run too, already finished, and costs no run; a new run uses one of
    /// the day's runs, which Cuts and Adds share.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status (404 for a deck that isn't the user's), or the reply doesn't decode.
    pub async fn tune_adds(
        &self,
        deck_id: Uuid,
        session: &Session,
    ) -> Result<HttpTuneCuts, ClientError> {
        self.call(CreateTuneAdds(deck_id), Some(session)).await
    }

    /// Reads run `run_id` as it stands: its state, how far it has come, and the cuts that have
    /// passed so far. Read it about once a second while its state is running. Gives up after
    /// [`RUN_READ_TIMEOUT`].
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete or times out, the server
    /// answers with an error status (404 for a run that isn't the user's), or the reply doesn't
    /// decode.
    pub async fn tune_run(
        &self,
        run_id: Uuid,
        session: &Session,
    ) -> Result<HttpTuneRun, ClientError> {
        self.call_within(GetTuneRun(run_id), Some(session), RUN_READ_TIMEOUT)
            .await
    }

    /// Records what the player did with the cut of card `scryfall_data_id` in run `run_id`.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status (404 for a run or cut that isn't the user's), or the reply doesn't decode.
    pub async fn record_tune_event(
        &self,
        run_id: Uuid,
        scryfall_data_id: Uuid,
        action: TuneAction,
        session: &Session,
    ) -> Result<(), ClientError> {
        let event = HttpTuneEvent {
            scryfall_data_id,
            action,
        };
        self.call(RecordTuneEvent(run_id, event), Some(session))
            .await
    }

    /// Records what the player thought of one cut of run `run_id`, in place of any rating they
    /// gave it before.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete or the server answers with
    /// an error status (404 for a run or cut that isn't the user's, 422 for a note too long).
    pub async fn rate_tune_cut(
        &self,
        run_id: Uuid,
        rating: HttpTuneRating,
        session: &Session,
    ) -> Result<(), ClientError> {
        self.call(RateTuneCut(run_id, rating), Some(session)).await
    }

    /// Records that the user asked for more runs today. Asking again the same day changes
    /// nothing.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete or the server answers with
    /// an error status (404 when Tune isn't open to the user).
    pub async fn want_more_tune_runs(&self, session: &Session) -> Result<(), ClientError> {
        self.call(WantMoreTuneRuns, Some(session)).await
    }
}
