//! How a failed catalog read answers: a 500.

use crate::domain::card::requests::catalog_read::CatalogReadError;
use crate::inbound::http::{ApiError, To500};

impl From<CatalogReadError> for ApiError {
    fn from(value: CatalogReadError) -> Self {
        match value {
            CatalogReadError::Database(e) => e.to_500(),
        }
    }
}
