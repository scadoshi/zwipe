//! Tune: its status, a deck's cuts, and what the player did with each.

use std::borrow::Cow;

use uuid::Uuid;

use crate::http::contracts::tune::{HttpTuneCuts, HttpTuneEvent, HttpTuneStatus};
use crate::http::endpoint::{Endpoint, Method};
use crate::http::paths;
use crate::http::paths::TUNE_STATUS_ROUTE;

/// Whether Tune can run for the user: on or off, runs left today, paused or not.
#[derive(Debug)]
pub struct GetTuneStatus;
impl Endpoint for GetTuneStatus {
    const METHOD: Method = Method::Get;
    type Request = ();
    type Response = HttpTuneStatus;
    fn path(&self) -> Cow<'static, str> {
        Cow::Borrowed(TUNE_STATUS_ROUTE)
    }
}

/// The cards the deck would miss least. Uses one of the day's runs unless the deck hasn't
/// changed since a saved answer. A run takes about ten seconds.
#[derive(Debug)]
pub struct CreateTuneCuts(pub Uuid);
impl Endpoint for CreateTuneCuts {
    const METHOD: Method = Method::Post;
    type Request = ();
    type Response = HttpTuneCuts;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::tune_cuts_route(self.0))
    }
}

/// Records what the player did with one cut of the run.
#[derive(Debug)]
pub struct RecordTuneEvent(pub Uuid, pub HttpTuneEvent);
impl Endpoint for RecordTuneEvent {
    const METHOD: Method = Method::Post;
    type Request = HttpTuneEvent;
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::tune_run_events_route(self.0))
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.1)
    }
}
