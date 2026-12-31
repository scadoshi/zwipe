//! The authed-call facade: the one way a screen makes an authed request.
//!
//! It refreshes the session, runs the call, and on a failure logs it,
//! reports it to telemetry under the screen and component it came from, and
//! raises the app's error toast, so every screen handles a failed call the
//! same way.

use std::fmt;

use components::TOAST_NORMAL;
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::deck::DeckCard;
use zwipe_core::http::contracts::deck_card::HttpCreateDeckCard;
use zwipe_ui::telemetry::SharedUsageBuffer;
use zwipe_ui::telemetry::vocabulary::component;
use zwipe_ui::write_repeat::{self, Answer, Unconfirmed, Verdict, WriteKey, Written};

use crate::inbound::session::ensure_fresh::ensure_fresh;
use crate::inbound::telemetry;

/// The contexts a call needs, in one `Copy` handle that closures and spawned
/// tasks capture freely.
#[derive(Clone, Copy)]
pub struct Authed {
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    toast: Toasts,
    usage: Signal<SharedUsageBuffer>,
    screen: &'static str,
    component: &'static str,
    /// The session's writes whose answer was lost, kept above the screens; `None` outside them.
    unconfirmed: Option<Signal<Unconfirmed>>,
}

impl fmt::Debug for Authed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Authed")
            .field("session", &self.session)
            .field("client", &self.client)
            .field("screen", &self.screen)
            .field("component", &self.component)
            .finish_non_exhaustive()
    }
}

/// Reads the root contexts once, and the screen its failures are reported
/// under. Call it beside a screen's other hooks.
pub fn use_authed() -> Authed {
    Authed {
        session: use_context(),
        client: use_context(),
        toast: use_toast(),
        usage: telemetry::use_usage(),
        screen: telemetry::screen_name(),
        component: component::NONE,
        unconfirmed: try_use_context(),
    }
}

/// Whether a failure raises the error toast.
#[derive(Debug, Clone, Copy)]
enum Report {
    /// Log and toast `to_user_message()` for 5 s.
    Toast,
    /// Log only, for work the user never waits on.
    Quiet,
    /// As [`Report::Toast`], except a failure the test picks out, which the caller shows on its
    /// field: a taken deck name, a link Archidekt can't import.
    OnField(fn(&ClientError) -> bool),
    /// As [`Report::Toast`], except a failure the test picks out while the session stands, which the
    /// screen shows with a Retry.
    OnPage(fn(&ClientError) -> bool),
}

impl Report {
    /// A load's report: with `shown`, what it loads is on screen and stays there, so its failure
    /// toasts; otherwise the page says it.
    fn of_load(shown: bool) -> Self {
        if shown {
            Self::Toast
        } else {
            Self::OnPage(|_| true)
        }
    }

    /// Whether the failure `e` raises the toast, `signed_in` being whether a session is left.
    fn toasts(self, e: &ClientError, signed_in: bool) -> bool {
        match self {
            Self::Toast => true,
            Self::Quiet => false,
            Self::OnField(on_field) => !on_field(e),
            Self::OnPage(said) => !(signed_in && said(e)),
        }
    }
}

impl Authed {
    /// Refreshes the session, runs `f`, and on any failure logs it and
    /// toasts the error, yielding `None`. `op` names the call in the log.
    pub async fn run<T, Fut>(
        &self,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Option<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(op, Report::Toast, f).await.ok()
    }

    /// [`run`](Self::run) that hands the error back as well, for an
    /// optimistic change that reverts on failure.
    ///
    /// # Errors
    ///
    /// The refresh's or the call's [`ClientError`], already logged and
    /// toasted.
    pub async fn try_run<T, Fut>(
        &self,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(op, Report::Toast, f).await
    }

    /// [`try_run`](Self::try_run) whose error toast says what `say` makes of the failure, for a
    /// caller that knows what failed ([`ClientError::user_message_or`]) or that asked for the
    /// password ([`ClientError::password_message`]).
    ///
    /// # Errors
    ///
    /// The refresh's or the call's [`ClientError`], already logged and toasted.
    pub async fn try_run_saying<T, Fut>(
        &self,
        op: &'static str,
        say: impl FnOnce(&ClientError) -> String,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(op, Report::Quiet, f)
            .await
            .inspect_err(|e| self.toast_text(&say(e)))
    }

    /// [`try_run`](Self::try_run) for a call whose failure `on_field` picks out raises no toast,
    /// since the caller shows it on its field: a deck name save's taken name
    /// ([`ClientError::is_deck_name_taken`]), Import's link ([`ClientError::is_archidekt_link`]).
    /// Any other failure toasts as usual.
    ///
    /// # Errors
    ///
    /// The refresh's or the call's [`ClientError`], already logged, and toasted unless `on_field`
    /// picks it out.
    pub async fn try_run_field<T, Fut>(
        &self,
        op: &'static str,
        on_field: fn(&ClientError) -> bool,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(op, Report::OnField(on_field), f).await
    }

    /// [`try_run`](Self::try_run) for a load whose failure `said` picks out raises no toast, since
    /// the screen shows it with a Retry. A failure that ended the session toasts all the same:
    /// Log in takes the screen's place.
    ///
    /// # Errors
    ///
    /// The refresh's or the call's [`ClientError`], already logged, and toasted unless the screen
    /// shows it.
    pub async fn try_run_on_page<T, Fut>(
        &self,
        op: &'static str,
        said: fn(&ClientError) -> bool,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(op, Report::OnPage(said), f).await
    }

    /// [`try_run`](Self::try_run) for a load whose page says a failure where the content would be.
    /// `shown` is whether an earlier load's content is on screen: it stays there when a refresh
    /// fails, so that failure toasts.
    ///
    /// # Errors
    ///
    /// The refresh's or the call's [`ClientError`], already logged, and toasted unless the page
    /// says it.
    pub async fn try_run_load<T, Fut>(
        &self,
        op: &'static str,
        shown: bool,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(op, Report::of_load(shown), f).await
    }

    /// [`run`](Self::run) with no toast, for loads the user never asked for
    /// and never waits on.
    pub async fn run_quiet<T, Fut>(
        &self,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Option<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(op, Report::Quiet, f).await.ok()
    }

    /// [`run_quiet`](Self::run_quiet) that hands the error back, for a
    /// load beside another that already toasts, which still needs to know
    /// what failed.
    ///
    /// # Errors
    ///
    /// The refresh's or the call's [`ClientError`], already logged.
    pub async fn try_run_quiet<T, Fut>(
        &self,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(op, Report::Quiet, f).await
    }

    async fn execute<T, Fut>(
        &self,
        op: &'static str,
        report: Report,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        // A rejected refresh has already cleared the session, and the auth
        // gate sends the user to Login; the caller still hears of it.
        let session = match ensure_fresh(self.session, self.client).await {
            Ok(session) => session,
            Err(e) => {
                self.report(op, &e, report);
                return Err(e);
            }
        };
        let http = self.client.peek().clone();
        f(http, session)
            .await
            .inspect_err(|e| self.report(op, e, report))
    }

    /// Runs a write `f` that acts on `key`, as [`run`](Self::run) does, except that the answer a
    /// repeat gives once an earlier, lost try landed (an add's 409, a card removal's 422, a deck deletion's 404) reads as
    /// [`Written::LandedEarlier`] with no error toast. A network error is remembered for the
    /// session, so the next try of the same write can tell.
    pub async fn run_write<T, Fut>(
        &self,
        op: &'static str,
        key: WriteKey,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Written<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.run_write_named(op, key, None, f).await
    }

    /// [`run_write`](Self::run_write), its error toast saying `failed` ("Couldn't remove Sol
    /// Ring") where the error itself would only say something went wrong.
    pub async fn run_write_named<T, Fut>(
        &self,
        op: &'static str,
        key: WriteKey,
        failed: Option<&str>,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Written<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.run_write_unless(op, key, failed, |_| false, f).await
    }

    /// [`run_write_named`](Self::run_write_named) for a screen that shows some failures itself:
    /// one `unsaid` picks out still answers [`Written::Failed`], with no error toast.
    pub async fn run_write_unless<T, Fut>(
        &self,
        op: &'static str,
        key: WriteKey,
        failed: Option<&str>,
        unsaid: fn(&ClientError) -> bool,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Written<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        let result = self.execute(op, Report::Quiet, f).await;
        match (self.settle(key, &result), result) {
            (Verdict::LandedEarlier, _) => Written::LandedEarlier,
            (Verdict::Done | Verdict::Failed, Ok(value)) => Written::Done(value),
            (Verdict::Done | Verdict::Failed, Err(e)) => {
                if !unsaid(&e) {
                    self.toast_failed(&e, failed);
                }
                Written::Failed
            }
        }
    }

    /// [`run_write`](Self::run_write) for an add of `sent` to `deck_id`, which also rechecks a
    /// first try whose answer was lost: it reads the deck back, and the sent printing on the sent
    /// board there is the add landing, answered as [`Written::Done`] with the server's row and no
    /// error toast. Not there, or the read failing, keeps the network error, and the add stays
    /// remembered as lost, so a repeat's 409 still reads as landed. The error toast says
    /// `failed` ("Couldn't add Sol Ring") where the error itself would only say something went
    /// wrong.
    pub async fn run_add<Fut>(
        &self,
        op: &'static str,
        key: WriteKey,
        deck_id: Uuid,
        sent: &HttpCreateDeckCard,
        failed: &str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Written<DeckCard>
    where
        Fut: Future<Output = Result<DeckCard, ClientError>>,
    {
        let result = self.execute(op, Report::Quiet, f).await;
        match (self.settle(key, &result), result) {
            (Verdict::LandedEarlier, _) => Written::LandedEarlier,
            (Verdict::Done | Verdict::Failed, Ok(row)) => Written::Done(row),
            (Verdict::Done | Verdict::Failed, Err(e)) => {
                if matches!(e, ClientError::Network(_)) {
                    let read = self
                        .execute("recheck_add", Report::Quiet, |c, s| async move {
                            c.fetch_deck(deck_id, &s).await
                        })
                        .await;
                    if let Some(row) = read
                        .ok()
                        .and_then(|deck| write_repeat::landed_in(&deck, sent))
                    {
                        let _ = self.settle(key, &Ok::<(), ClientError>(()));
                        return Written::Done(row);
                    }
                }
                self.toast_failed(&e, Some(failed));
                refused_add(&e)
            }
        }
    }

    /// How a write on `key` that ended in `result` reads once a lost earlier try is counted, for
    /// a caller that makes its own failure message; [`run_write`](Self::run_write) uses it.
    pub fn settle<T>(&self, key: WriteKey, result: &Result<T, ClientError>) -> Verdict {
        let answer = answer_of(result);
        match self.unconfirmed {
            Some(mut unconfirmed) => unconfirmed.write().settle(key, answer),
            None if result.is_ok() => Verdict::Done,
            None => Verdict::Failed,
        }
    }

    /// This handle with its failures reported under `component`.
    #[must_use]
    pub fn in_component(mut self, component: &'static str) -> Self {
        self.component = component;
        self
    }

    fn report(&self, op: &'static str, e: &ClientError, report: Report) {
        tracing::warn!("{op} failed: {e}");
        self.usage
            .peek()
            .report_error(self.screen, self.component, op, &telemetry::failure(e));
        if report.toasts(e, self.session.peek().is_some()) {
            self.toast_error(e);
        }
    }

    /// Raises the error toast for `e`, or restarts the one saying the same. It carries over to the
    /// next screen, as every failure does.
    fn toast_error(&self, e: &ClientError) {
        self.toast_failed(e, None);
    }

    /// Toasts `e`, or `failed` where `e` would only say something went wrong.
    pub fn toast_failed(&self, e: &ClientError, failed: Option<&str>) {
        self.toast_text(&failed.map_or_else(|| e.to_user_message(), |f| e.user_message_or(f)));
    }

    /// Raises `message` as an error toast that carries over to the next screen.
    fn toast_text(&self, message: &str) {
        self.toast.error(
            components::carry_title(message),
            ToastOptions::default().duration(TOAST_NORMAL),
        );
    }
}

/// How a write's `result` ended, for [`Unconfirmed::settle`]: a call made outside [`Authed`]
/// settles through it too.
pub(crate) fn answer_of<T>(result: &Result<T, ClientError>) -> Answer {
    match result {
        Ok(_) => Answer::Done,
        Err(ClientError::Network(_)) => Answer::Network,
        Err(e) => e.status().map_or(Answer::Failed, Answer::Status),
    }
}

/// What a refused add answers: the server's only conflict there is the card being in the deck.
fn refused_add<T>(e: &ClientError) -> Written<T> {
    if matches!(e, ClientError::Conflict(_)) {
        Written::AlreadyIn
    } else {
        Written::Failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_add_refused_as_a_conflict_is_a_card_the_deck_holds() {
        let held = ClientError::Conflict("card already in deck".to_owned());
        assert_eq!(refused_add::<()>(&held), Written::AlreadyIn);
        let broke = ClientError::InternalServerError(String::new());
        assert_eq!(refused_add::<()>(&broke), Written::Failed);
        let full = ClientError::UnprocessableEntity("card limit".to_owned());
        assert_eq!(refused_add::<()>(&full), Written::Failed);
    }

    #[test]
    fn a_failure_the_page_shows_toasts_only_once_the_session_is_gone() {
        let refused = ClientError::InternalServerError(String::new());
        let gone = ClientError::NotFound("deck not found".to_owned());
        let shown = Report::OnPage(|e| !e.is_deck_gone());
        assert!(!shown.toasts(&refused, true), "the page says it");
        assert!(
            shown.toasts(&refused, false),
            "Log in took the page's place"
        );
        assert!(shown.toasts(&gone, true), "the page doesn't say this one");
        assert!(Report::Toast.toasts(&refused, true));
        assert!(!Report::Quiet.toasts(&refused, false));
    }

    #[test]
    fn a_failed_load_toasts_only_over_what_is_already_on_screen() {
        let refused = ClientError::InternalServerError(String::new());
        assert!(
            !Report::of_load(false).toasts(&refused, true),
            "the page says it"
        );
        assert!(
            Report::of_load(false).toasts(&refused, false),
            "no page is left"
        );
        assert!(
            Report::of_load(true).toasts(&refused, true),
            "nothing on screen says it"
        );
    }
}
