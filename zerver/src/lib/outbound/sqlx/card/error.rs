//! `SQLx` error-to-domain error mappings.

use crate::domain::card::requests::catalog_read::CatalogReadError;
use crate::domain::card::requests::create_card::CreateCardError;
use crate::domain::card::requests::get_card_profile::GetCardProfileError;
use crate::domain::card::requests::get_scryfall_data::{
    GetScryfallDataError, SearchScryfallDataError,
};
use crate::outbound::sqlx::postgres::IsConstraintViolation;

impl From<sqlx::Error> for CreateCardError {
    fn from(value: sqlx::Error) -> Self {
        if value.is_unique_constraint_violation() {
            return CreateCardError::UniqueConstraintViolation(value.into());
        }
        CreateCardError::Database(value.into())
    }
}

impl From<sqlx::Error> for GetScryfallDataError {
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "sqlx::Error is a foreign enum: every variant but the ones handled is a database failure"
    )]
    fn from(value: sqlx::Error) -> Self {
        match value {
            sqlx::Error::RowNotFound => GetScryfallDataError::NotFound,
            e => GetScryfallDataError::Database(e.into()),
        }
    }
}

impl From<sqlx::Error> for GetCardProfileError {
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "sqlx::Error is a foreign enum: every variant but the ones handled is a database failure"
    )]
    fn from(value: sqlx::Error) -> Self {
        match value {
            sqlx::Error::RowNotFound => Self::NotFound,
            e => Self::Database(e.into()),
        }
    }
}

impl From<sqlx::Error> for SearchScryfallDataError {
    fn from(value: sqlx::Error) -> Self {
        Self::Database(value.into())
    }
}

impl From<sqlx::Error> for CatalogReadError {
    fn from(value: sqlx::Error) -> Self {
        Self::Database(value.into())
    }
}
