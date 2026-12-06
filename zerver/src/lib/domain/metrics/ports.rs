//! Port traits for metrics persistence.

use std::future::Future;

use uuid::Uuid;
use zwipe_core::domain::auth::models::platform::ClientPlatform;
use zwipe_core::http::contracts::metrics::{
    AnonymousEventKind, Corrections, HttpCrashReport, HttpUsageBatch,
};

use crate::domain::metrics::models::card_stats::CardStats;
use crate::domain::metrics::models::errors::MetricsError;
use crate::domain::metrics::models::kinds::{AdminAction, AuditAction, EventKind};
use crate::domain::metrics::models::lifetime_counters::LifetimeCounters;
use crate::domain::metrics::models::public_metrics::PublicMetrics;

/// Database port for metrics writes and reads.
pub trait MetricsRepository: Clone + Send + Sync + 'static {
    /// Increments lifetime + daily counters for `user_id` by the batch values,
    /// and the day's totals for the session's `platform` (`None` counts as
    /// unknown).
    fn apply_usage(
        &self,
        user_id: Uuid,
        platform: Option<ClientPlatform>,
        batch: &HttpUsageBatch,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Subtracts what an undo took back after its flush from the counters and
    /// signals [`Self::apply_usage`] raised, never below zero and never
    /// inserting a row. Today's day and week rows take it, whatever day the
    /// swipe was counted on.
    fn apply_corrections(
        &self,
        user_id: Uuid,
        platform: Option<ClientPlatform>,
        back: &Corrections,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Inserts the lifetime counter row for a new user (idempotent).
    fn insert_lifetime_row(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Increments `decks_created` by one.
    fn increment_decks_created(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Increments `decks_completed` by one.
    fn increment_decks_completed(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Appends a sparse event row.
    fn record_event(
        &self,
        user_id: Uuid,
        kind: EventKind,
        deck_id: Option<Uuid>,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Appends a credential / identity audit row.
    fn record_audit(
        &self,
        user_id: Uuid,
        action: AuditAction,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Appends an `admin_action_log` row: `action` ran against `account_id`.
    fn record_admin_action(
        &self,
        account_id: Uuid,
        action: AdminAction,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Appends a pre-auth funnel event row keyed by the client session id, with the platform that sent it (`None` from an older client).
    fn record_anonymous_event(
        &self,
        session_id: Uuid,
        kind: AnonymousEventKind,
        platform: Option<ClientPlatform>,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Adds one to the count of card searches run signed out, which the public searches total
    /// adds in. Stores nothing else about the search.
    fn record_anonymous_search(&self) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Stores a crash report exactly once (`ON CONFLICT (crash_id) DO NOTHING`).
    fn record_crash(
        &self,
        report: &HttpCrashReport,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Fetches lifetime counters for a user; a user with no counters row reads as zeros.
    fn lifetime_counters(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<LifetimeCounters, MetricsError>> + Send;

    /// Marks a deck as first-completed if `first_completed_at` is null. Returns
    /// `true` if this call performed the transition (caller should emit the
    /// completion event), `false` if the deck was already marked.
    fn mark_deck_first_completed(
        &self,
        deck_id: Uuid,
    ) -> impl Future<Output = Result<bool, MetricsError>> + Send;

    /// Aggregates lifetime counters across every user, deleted accounts' folded
    /// in from `retired_lifetime_counters`, so the totals never drop. Used for
    /// public stats.
    fn public_metrics(&self) -> impl Future<Output = Result<PublicMetrics, MetricsError>> + Send;

    /// Reads one card's public numbers by oracle id: its mainboard decks and vested MVPs, its
    /// pooled swipes, the decks it leads and its Swipe select picks. An unknown card reads as
    /// zeros.
    fn card_stats(
        &self,
        oracle_id: Uuid,
    ) -> impl Future<Output = Result<CardStats, MetricsError>> + Send;

    /// Stamps `users.last_active_at` to now.
    fn touch_last_active(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Marks a user as having swiped if `first_swiped_at` is null. Returns
    /// `true` if this call performed the transition (caller should emit the
    /// first-swipe event), `false` if the user was already marked.
    fn mark_user_first_swiped(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<bool, MetricsError>> + Send;
}

/// Service port for metrics business logic.
pub trait MetricsService: Clone + Send + Sync + 'static {
    /// Applies a batched usage update from a client on `platform`, then takes
    /// back what the batch's `taken_back` names.
    fn apply_usage(
        &self,
        user_id: Uuid,
        platform: Option<ClientPlatform>,
        batch: &HttpUsageBatch,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Returns lifetime counters for the caller; a caller with no counters row reads as zeros.
    fn lifetime_counters(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<LifetimeCounters, MetricsError>> + Send;

    /// Fire-and-forget event emission.
    fn record_event(
        &self,
        user_id: Uuid,
        kind: EventKind,
        deck_id: Option<Uuid>,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Fire-and-forget audit emission.
    fn record_audit(
        &self,
        user_id: Uuid,
        action: AuditAction,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Records that a `zerver-admin` command ran against `account_id`. The row names no username
    /// or email and outlives the account.
    fn record_admin_action(
        &self,
        account_id: Uuid,
        action: AdminAction,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Records a pre-auth funnel event from an unauthenticated client.
    fn record_anonymous_event(
        &self,
        session_id: Uuid,
        kind: AnonymousEventKind,
        platform: Option<ClientPlatform>,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Counts one card search run signed out toward the public searches total, and no
    /// account's.
    fn record_anonymous_search(&self) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Stores a crash report from an unauthenticated client (exactly once
    /// per `crash_id`: the client retries until it sees a 2xx).
    fn record_crash(
        &self,
        report: &HttpCrashReport,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Initializes the lifetime row for a new user (idempotent).
    fn insert_lifetime_row(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Increments the lifetime `decks_created` counter.
    fn increment_decks_created(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Increments the lifetime `decks_completed` counter.
    fn increment_decks_completed(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Stamps `decks.first_completed_at` if currently null. Returns true if
    /// this call performed the transition (so the caller fires the event).
    fn mark_deck_first_completed(
        &self,
        deck_id: Uuid,
    ) -> impl Future<Output = Result<bool, MetricsError>> + Send;

    /// Aggregates app-wide totals across every user.
    fn public_metrics(&self) -> impl Future<Output = Result<PublicMetrics, MetricsError>> + Send;

    /// One card's public numbers by oracle id, zeros for a card nobody has touched.
    fn card_stats(
        &self,
        oracle_id: Uuid,
    ) -> impl Future<Output = Result<CardStats, MetricsError>> + Send;

    /// Stamps `users.last_active_at` to now.
    fn touch_last_active(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<(), MetricsError>> + Send;

    /// Stamps `users.first_swiped_at` if currently null. Returns true if
    /// this call performed the transition (so the caller fires the event).
    fn mark_user_first_swiped(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<bool, MetricsError>> + Send;
}
