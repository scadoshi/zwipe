//! Tune: its status, a deck's cuts, and what the player did with each.

use std::borrow::Cow;

use uuid::Uuid;

use crate::http::contracts::tune::{
    HttpTuneCuts, HttpTuneEvent, HttpTuneRating, HttpTuneRun, HttpTuneStatus,
};
use crate::http::endpoint::{Endpoint, Method};
use crate::http::paths;
use crate::http::paths::{TUNE_STATUS_ROUTE, TUNE_WANT_MORE_ROUTE};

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

/// Asks for the cards the deck would miss least, and is answered at once: a saved answer when
/// the deck hasn't changed, else the id of a run to read. A new run uses one of the day's runs.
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

/// Asks for the cards the deck is missing, and is answered at once like [`CreateTuneCuts`]: the
/// reply has the same shape, and names the run to read, finished or at work, whose `adds` are
/// the cards to add, each with its reason. A new run uses one of the day's runs, which Cuts
/// and Adds share.
#[derive(Debug)]
pub struct CreateTuneAdds(pub Uuid);
impl Endpoint for CreateTuneAdds {
    const METHOD: Method = Method::Post;
    type Request = ();
    type Response = HttpTuneCuts;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::tune_adds_route(self.0))
    }
}

/// A run as it stands: its state, how far it has come and the cuts that have passed so far.
#[derive(Debug)]
pub struct GetTuneRun(pub Uuid);
impl Endpoint for GetTuneRun {
    const METHOD: Method = Method::Get;
    type Request = ();
    type Response = HttpTuneRun;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::tune_run_route(self.0))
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

/// Records what the player thought of one cut of the run, in place of any rating they gave it
/// before.
#[derive(Debug)]
pub struct RateTuneCut(pub Uuid, pub HttpTuneRating);
impl Endpoint for RateTuneCut {
    const METHOD: Method = Method::Post;
    type Request = HttpTuneRating;
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::tune_run_ratings_route(self.0))
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.1)
    }
}

/// Records that the user asked for more runs today. Asking again the same day changes nothing.
#[derive(Debug)]
pub struct WantMoreTuneRuns;
impl Endpoint for WantMoreTuneRuns {
    const METHOD: Method = Method::Post;
    type Request = ();
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Borrowed(TUNE_WANT_MORE_ROUTE)
    }
}
