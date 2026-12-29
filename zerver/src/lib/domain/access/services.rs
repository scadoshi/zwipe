//! The access service: who holds a feature, and giving and taking grants.

use uuid::Uuid;

use crate::domain::access::models::{
    Feature, Grant, GrantFilter, GrantOutcome, HeldGrant, NewGrant,
};
use crate::domain::access::ports::{AccessError, AccessRepository, AccessService};

/// Feature access over its repository.
#[derive(Debug, Clone)]
pub struct Service<R> {
    repo: R,
}

impl<R: AccessRepository> Service<R> {
    /// The service over `repo`.
    pub fn new(repo: R) -> Self {
        Self { repo }
    }

    /// Whether `user_id` holds a live grant of `feature`.
    ///
    /// # Errors
    ///
    /// [`AccessError::Database`] on a database failure.
    pub async fn holds(&self, user_id: Uuid, feature: Feature) -> Result<bool, AccessError> {
        Ok(self
            .repo
            .fetch_live_grant(user_id, feature)
            .await?
            .is_some())
    }

    /// Gives `grant`, unless the account already holds the feature, which changes nothing.
    ///
    /// # Errors
    ///
    /// [`AccessError::Database`] on a database failure, an account that doesn't exist included.
    pub async fn grant(&self, grant: &NewGrant) -> Result<GrantOutcome, AccessError> {
        self.repo.grant(grant).await
    }

    /// Takes back `user_id`'s grant of `feature`. `None` when the account has none to take.
    ///
    /// # Errors
    ///
    /// [`AccessError::Database`] on a database failure.
    pub async fn revoke(
        &self,
        user_id: Uuid,
        feature: Feature,
    ) -> Result<Option<Grant>, AccessError> {
        self.repo.revoke(user_id, feature).await
    }

    /// Every grant `filter` lets through, newest first, with its account's name.
    ///
    /// # Errors
    ///
    /// [`AccessError::Database`] on a database failure.
    pub async fn fetch_grants(&self, filter: GrantFilter) -> Result<Vec<HeldGrant>, AccessError> {
        self.repo.fetch_grants(filter).await
    }
}

impl<R: AccessRepository> AccessService for Service<R> {
    async fn fetch_live_grant(
        &self,
        user_id: Uuid,
        feature: Feature,
    ) -> Result<Option<Grant>, AccessError> {
        self.repo.fetch_live_grant(user_id, feature).await
    }
}
