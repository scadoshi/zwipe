//! Authed-call facade: the one place every screen-initiated authed request
//! refreshes the session, reports failures to telemetry, and toasts.
//!
//! Screens go through this instead of calling `ensure_fresh`, `report_error`,
//! and the toast themselves, so every screen handles a failed authed call the
//! same way.
//!
//! Not for everything: `session_upkeep`, `signal_logout`, the catalog cache,
//! and the hint recorder have shapes that don't fit a screen-scoped facade
//! and keep calling `ensure_fresh` directly. The facade is for screens.

use components::{TOAST_NORMAL, ToastOptions, Toasts, use_toast};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::deck::DeckCard;
use zwipe_core::http::contracts::deck_card::HttpCreateDeckCard;
use zwipe_ui::write_repeat::{self, Answer, Unconfirmed, Verdict, WriteKey, Written};

use crate::inbound::components::auth::ensure_session::EnsureFresh;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::{Screen, component};

/// Whether a failed call raises its error toast. Every failure is logged and
/// reported to telemetry either way.
#[derive(Debug, Clone, Copy)]
enum Toasting {
    /// The user sees the failure.
    Toast,
    /// Telemetry and log only, for work the user never waits on.
    Quiet,
    /// As [`Toasting::Toast`], except a failure the test picks out, which the caller shows on its
    /// field: a taken deck name, a link Archidekt can't import.
    OnField(fn(&ClientError) -> bool),
    /// As [`Toasting::Toast`], except a failure the test picks out while the session stands, which the
    /// screen shows with a Retry.
    OnPage(fn(&ClientError) -> bool),
}

impl Toasting {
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

/// Everything the ceremony needs, in one Copy handle so closures and spawns
/// capture it freely.
#[derive(Clone, Copy)]
pub struct Authed {
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage_buffer: Signal<UsageBuffer>,
    toast: Toasts,
    screen: Screen,
    /// The session's writes whose answer was lost, kept by the app; `None` outside it.
    unconfirmed: Option<Signal<Unconfirmed>>,
}

// By hand: `Toasts` has no `Debug`.
impl std::fmt::Debug for Authed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Authed")
            .field("session", &self.session)
            .field("client", &self.client)
            .field("usage_buffer", &self.usage_buffer)
            .field("screen", &self.screen)
            .finish_non_exhaustive()
    }
}

/// Reads the app contexts once and pins the telemetry screen for every call
/// made through the handle. One call per screen component, next to the other
/// hooks.
pub fn use_authed(screen: Screen) -> Authed {
    Authed {
        session: use_context(),
        client: use_context(),
        usage_buffer: use_context(),
        toast: use_toast(),
        screen,
        unconfirmed: try_use_context(),
    }
}

impl Authed {
    /// This handle with its calls reported under `screen`, for a sheet above the screens
    /// that learns its host when it opens.
    #[must_use]
    pub fn at(mut self, screen: Screen) -> Self {
        self.screen = screen;
        self
    }
}

impl Authed {
    /// The uniform path: refresh, run, and on any failure report + toast,
    /// yielding `None`. `op` is the telemetry action name, part of the
    /// server-side `client_errors` dedupe key, so it stays fixed per site.
    pub async fn run<T, Fut>(
        &self,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Option<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(component::NONE, op, Toasting::Toast, f)
            .await
            .ok()
    }

    /// [`Self::run`] with a component breadcrumb, for dialogs and sheets that
    /// report their host screen plus their own component name.
    pub async fn run_at<T, Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Option<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(component, op, Toasting::Toast, f).await.ok()
    }

    /// Same reporting as [`Self::run`], but hands the `Err` back instead of
    /// swallowing it, for optimistic-update sites that must revert their
    /// state on failure.
    ///
    /// # Errors
    ///
    /// Returns the refresh's or the call's [`ClientError`].
    pub async fn try_run<T, Fut>(
        &self,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(component::NONE, op, Toasting::Toast, f).await
    }

    /// [`try_run`](Self::try_run) whose error toast says what `say` makes of the failure, for a
    /// caller that knows what failed ([`ClientError::user_message_or`]) or that asked for the
    /// password ([`ClientError::password_message`]).
    ///
    /// # Errors
    ///
    /// The refresh's or the call's [`ClientError`], already logged and toasted.
    pub async fn try_run_saying_at<T, Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        say: impl FnOnce(&ClientError) -> String,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(component, op, Toasting::Quiet, f)
            .await
            .inspect_err(|e| self.toast_text(&say(e)))
    }

    /// [`try_run_saying_at`](Self::try_run_saying_at) with no component breadcrumb.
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
        self.try_run_saying_at(component::NONE, op, say, f).await
    }

    /// [`Self::try_run`] with a component breadcrumb for a call whose failure `on_field` picks out
    /// raises no toast, since the caller shows it on its field: a deck name save's taken name
    /// ([`ClientError::is_deck_name_taken`]), Import's link ([`ClientError::is_archidekt_link`]).
    /// Any other failure toasts as usual.
    ///
    /// # Errors
    ///
    /// Returns the refresh's or the call's [`ClientError`].
    pub async fn try_run_field_at<T, Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        on_field: fn(&ClientError) -> bool,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(component, op, Toasting::OnField(on_field), f)
            .await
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
        self.execute(component::NONE, op, Toasting::OnPage(said), f)
            .await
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
        self.try_run_load_at(component::NONE, op, shown, f).await
    }

    /// [`try_run_load`](Self::try_run_load) with a component breadcrumb.
    ///
    /// # Errors
    ///
    /// As [`try_run_load`](Self::try_run_load).
    pub async fn try_run_load_at<T, Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        shown: bool,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(component, op, Toasting::of_load(shown), f)
            .await
    }

    /// Telemetry and log only, no toast: for work the user never initiated
    /// and never waits on (prefetch, fire-and-forget flushes). When in doubt
    /// use [`Self::run`] instead; a user who hits a dead end deserves a
    /// warning.
    pub async fn run_quiet<T, Fut>(
        &self,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Option<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(component::NONE, op, Toasting::Quiet, f)
            .await
            .ok()
    }

    /// [`Self::run_quiet`] handing the `Err` back, for sites that act on
    /// the kind of failure without toasting it.
    ///
    /// # Errors
    ///
    /// Returns the refresh's or the call's [`ClientError`].
    pub async fn try_run_quiet<T, Fut>(
        &self,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(component::NONE, op, Toasting::Quiet, f).await
    }

    /// [`Self::try_run_quiet`] with a component breadcrumb.
    ///
    /// # Errors
    ///
    /// Returns the refresh's or the call's [`ClientError`].
    pub async fn try_run_quiet_at<T, Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(component, op, Toasting::Quiet, f).await
    }

    /// [`Self::run_quiet`] with a component breadcrumb.
    pub async fn run_quiet_at<T, Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Option<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.execute(component, op, Toasting::Quiet, f).await.ok()
    }

    async fn execute<T, Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        toasting: Toasting,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<T, ClientError>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        // Refresh failure: auth rejections have already cleared the session
        // (the AuthGate redirects to login); transient errors left it alone
        // so the next attempt retries. Either way the site is told.
        let session = match self.session.ensure_fresh(self.client).await {
            Ok(session) => session,
            Err(e) => {
                self.report(component, op, &e, toasting);
                return Err(e);
            }
        };
        match f((self.client)(), session).await {
            Ok(value) => Ok(value),
            Err(e) => {
                self.report(component, op, &e, toasting);
                Err(e)
            }
        }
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
        self.run_write_at(component::NONE, op, key, f).await
    }

    /// [`Self::run_write`] with a component breadcrumb, as [`Self::run_at`] is to [`Self::run`].
    pub async fn run_write_at<T, Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        key: WriteKey,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Written<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.run_write_unless(component, op, key, |_| false, f)
            .await
    }

    /// [`Self::run_write_at`] for a screen that shows some failures itself: one `unsaid` picks
    /// out still answers [`Written::Failed`], with no error toast.
    pub async fn run_write_unless<T, Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        key: WriteKey,
        unsaid: fn(&ClientError) -> bool,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Written<T>
    where
        Fut: Future<Output = Result<T, ClientError>>,
    {
        let result = self.execute(component, op, Toasting::Quiet, f).await;
        match (self.settle(key, &result), result) {
            (Verdict::LandedEarlier, _) => Written::LandedEarlier,
            (Verdict::Done | Verdict::Failed, Ok(value)) => Written::Done(value),
            (Verdict::Done | Verdict::Failed, Err(e)) => {
                if !unsaid(&e) {
                    self.toast_error(&e);
                }
                Written::Failed
            }
        }
    }

    /// [`Self::run_write`] for an add of `sent` to `deck_id`, which also rechecks a first try
    /// whose answer was lost: it reads the deck back, and the sent printing on the sent board
    /// there is the add landing, answered as [`Written::Done`] with the server's row and no error
    /// toast. Not there, or the read failing, keeps the network error, and the add stays
    /// remembered as lost, so a repeat's 409 still reads as landed. A failure toasts what `say`
    /// makes of it.
    pub async fn run_add<Fut>(
        &self,
        op: &'static str,
        key: WriteKey,
        deck_id: Uuid,
        sent: &HttpCreateDeckCard,
        say: impl FnOnce(&ClientError) -> String,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Written<DeckCard>
    where
        Fut: Future<Output = Result<DeckCard, ClientError>>,
    {
        self.add(component::NONE, op, key, deck_id, sent, f)
            .await
            .unwrap_or_else(|e| {
                self.toast_text(&say(&e));
                refused_add(&e)
            })
    }

    /// [`Self::run_add`] with a component breadcrumb, as [`Self::run_at`] is to [`Self::run`].
    pub async fn run_add_at<Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        key: WriteKey,
        deck_id: Uuid,
        sent: &HttpCreateDeckCard,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Written<DeckCard>
    where
        Fut: Future<Output = Result<DeckCard, ClientError>>,
    {
        self.add(component, op, key, deck_id, sent, f)
            .await
            .unwrap_or_else(|e| {
                self.toast_error(&e);
                refused_add(&e)
            })
    }

    /// The add behind [`Self::run_add`] and [`Self::run_add_at`], its failure logged and left for
    /// them to toast.
    async fn add<Fut>(
        &self,
        component: &'static str,
        op: &'static str,
        key: WriteKey,
        deck_id: Uuid,
        sent: &HttpCreateDeckCard,
        f: impl FnOnce(ZwipeClient, Session) -> Fut,
    ) -> Result<Written<DeckCard>, ClientError>
    where
        Fut: Future<Output = Result<DeckCard, ClientError>>,
    {
        let result = self.execute(component, op, Toasting::Quiet, f).await;
        match (self.settle(key, &result), result) {
            (Verdict::LandedEarlier, _) => Ok(Written::LandedEarlier),
            (Verdict::Done | Verdict::Failed, Ok(row)) => Ok(Written::Done(row)),
            (Verdict::Done | Verdict::Failed, Err(e)) => {
                if matches!(e, ClientError::Network(_)) {
                    let read = self
                        .execute(
                            component,
                            "recheck_add",
                            Toasting::Quiet,
                            |c, s| async move { c.fetch_deck(deck_id, &s).await },
                        )
                        .await;
                    if let Some(row) = read
                        .ok()
                        .and_then(|deck| write_repeat::landed_in(&deck, sent))
                    {
                        let _ = self.settle(key, &Ok::<(), ClientError>(()));
                        return Ok(Written::Done(row));
                    }
                }
                Err(e)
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

    fn report(
        &self,
        component: &'static str,
        op: &'static str,
        e: &ClientError,
        toasting: Toasting,
    ) {
        tracing::warn!("{op} failed: {e}");
        self.usage_buffer
            .peek()
            .report_error(self.screen.as_str(), component, op, e);
        if toasting.toasts(e, self.session.peek().is_some()) {
            self.toast_error(e);
        }
    }

    /// Raises the error toast for `e`, or restarts the one saying the same. It carries over to the
    /// next screen, as every failure does.
    pub(crate) fn toast_error(&self, e: &ClientError) {
        self.toast_text(&e.to_user_message());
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
        let shown = Toasting::OnPage(|e| !e.is_deck_gone());
        assert!(!shown.toasts(&refused, true), "the page says it");
        assert!(
            shown.toasts(&refused, false),
            "Log in took the page's place"
        );
        assert!(shown.toasts(&gone, true), "the page doesn't say this one");
        assert!(Toasting::Toast.toasts(&refused, true));
        assert!(!Toasting::Quiet.toasts(&refused, false));
    }

    #[test]
    fn a_failed_load_toasts_only_over_what_is_already_on_screen() {
        let refused = ClientError::InternalServerError(String::new());
        assert!(
            !Toasting::of_load(false).toasts(&refused, true),
            "the page says it"
        );
        assert!(
            Toasting::of_load(false).toasts(&refused, false),
            "no page is left"
        );
        assert!(
            Toasting::of_load(true).toasts(&refused, true),
            "nothing on screen says it"
        );
    }
}
