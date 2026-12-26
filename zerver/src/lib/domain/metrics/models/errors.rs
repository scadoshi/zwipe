//! Service-layer error types for metrics operations.

use thiserror::Error;

/// Errors that can occur on any metrics persistence call.
#[derive(Debug, Error)]
pub enum MetricsError {
    /// Database operation failed.
    #[error(transparent)]
    Database(anyhow::Error),
}
