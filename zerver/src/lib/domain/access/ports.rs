//! The access ports: where grants are kept, and the question other domains ask.

use std::future::Future;

use uuid::Uuid;

use crate::domain::access::models::{
    Feature, Grant, GrantFilter, GrantOutcome, HeldGrant, NewGrant,
};

/// A database failure in an access operation.
#[derive(Debug, thiserror::Error)]
pub enum AccessError {
    /// The query failed.
    #[error(transparent)]
    Database(#[from] anyhow::Error),
}

/// Where grants are kept.
pub trait AccessRepository: Clone + Send + Sync + 'static {
    /// `user_id`'s live grant of `feature`: not taken back and not run out.
    fn fetch_live_grant(
        &self,
        user_id: Uuid,
        feature: Feature,
    ) -> impl Future<Output = Result<Option<Grant>, AccessError>> + Send;

    /// Stores `grant`, unless the account already holds a live grant of the feature, which is
    /// then answered unchanged. A grant that ran out and was never taken back is closed first, so
    /// the account has one open grant of a feature at most. Two calls at once store one grant.
    fn grant(
        &self,
        grant: &NewGrant,
    ) -> impl Future<Output = Result<GrantOutcome, AccessError>> + Send;

    /// Takes back `user_id`'s open grant of `feature`, live or run out, and answers it as it now
    /// stands. `None`, and nothing changed, when the account has none.
    fn revoke(
        &self,
        user_id: Uuid,
        feature: Feature,
    ) -> impl Future<Output = Result<Option<Grant>, AccessError>> + Send;

    /// Every grant `filter` lets through, newest first, taken back and run out ones included.
    fn fetch_grants(
        &self,
        filter: GrantFilter,
    ) -> impl Future<Output = Result<Vec<HeldGrant>, AccessError>> + Send;
}

/// The question a feature's own domain asks before it serves an account.
pub trait AccessService: Clone + Send + Sync + 'static {
    /// `user_id`'s live grant of `feature`, if the account holds one.
    fn fetch_live_grant(
        &self,
        user_id: Uuid,
        feature: Feature,
    ) -> impl Future<Output = Result<Option<Grant>, AccessError>> + Send;
}
