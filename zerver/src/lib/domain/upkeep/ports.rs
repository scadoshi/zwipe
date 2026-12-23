//! Port traits for nightly upkeep (maintenance) operations.
//!
//! Constructed ONLY by the zervice bin; zerver's HTTP wiring never straps
//! this on. The scoped `zervice` Postgres role's grants
//! (`zcripts/server/sql/zervice_role.sql`) define exactly what upkeep may
//! touch; a method added here needs a matching grant there.

use std::future::Future;

/// Database port for upkeep deletes.
pub trait UpkeepRepository: Clone + Send + Sync + 'static {
    /// Deletes `client_errors` rows older than the retention window.
    /// Returns the number of rows removed.
    fn prune_client_errors(
        &self,
        retention_days: i32,
    ) -> impl Future<Output = anyhow::Result<u64>> + Send;

    /// Deletes `crash_reports` rows older than the retention window.
    /// Returns the number of rows removed.
    fn prune_crash_reports(
        &self,
        retention_days: i32,
    ) -> impl Future<Output = anyhow::Result<u64>> + Send;

    /// Deletes expired live refresh tokens across all users, the final
    /// dusting for dormant users the insert-time drive-by never revisits, and
    /// rotated rows replaced more than `replaced_retention_days` ago, which
    /// have outlived their use as replay evidence. A replaced row stays for
    /// that whole window even once its own `expires_at` has passed. Returns
    /// the number of rows removed. (The grant behind this is deliberately
    /// destruction-only: `DELETE` + column-scoped `SELECT (expires_at,
    /// replaced_at)`.)
    fn prune_expired_sessions(
        &self,
        replaced_retention_days: i32,
    ) -> impl Future<Output = anyhow::Result<u64>> + Send;

    /// Deletes `email_change_requests` rows whose link has expired. Nothing
    /// reads them and the next request overwrites them, so this only keeps
    /// the table from holding stale addresses. Returns the number of rows
    /// removed. (Destruction-only grant: `DELETE` + `SELECT (expires_at)`.)
    fn prune_expired_email_changes(&self) -> impl Future<Output = anyhow::Result<u64>> + Send;

    /// Deletes `user_activity_buckets` rows older than the retention window.
    /// Returns the number of rows removed. (Destruction-only grant: `DELETE`
    /// + `SELECT (bucket)`.)
    fn prune_activity_buckets(
        &self,
        retention_days: i32,
    ) -> impl Future<Output = anyhow::Result<u64>> + Send;
}

/// Service port for the nightly upkeep step.
pub trait UpkeepService: Clone + Send + Sync + 'static {
    /// Prunes `client_errors` past the standard retention window.
    fn prune_client_errors(&self) -> impl Future<Output = anyhow::Result<u64>> + Send;

    /// Prunes `crash_reports` past the standard retention window.
    fn prune_crash_reports(&self) -> impl Future<Output = anyhow::Result<u64>> + Send;

    /// Prunes expired refresh tokens across all users, and replaced ones past
    /// the standard retention window.
    fn prune_expired_sessions(&self) -> impl Future<Output = anyhow::Result<u64>> + Send;

    /// Prunes email change requests whose link has expired.
    fn prune_expired_email_changes(&self) -> impl Future<Output = anyhow::Result<u64>> + Send;

    /// Prunes 15 minute activity buckets past their retention window.
    fn prune_activity_buckets(&self) -> impl Future<Output = anyhow::Result<u64>> + Send;
}
