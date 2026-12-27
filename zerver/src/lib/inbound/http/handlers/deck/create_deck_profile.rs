//! Deck creation handler.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_core::domain::deck::requests::create_deck_profile::{
    CreateDeckProfile, InvalidCreateDeckProfile,
};
use zwipe_core::domain::user::requests::get_user::GetUser;
use zwipe_core::http::contracts::deck::HttpCreateDeckProfile;
use zwipe_core::http::messages;

use crate::domain::deck::models::deck::create_deck_profile::CreateDeckProfileError;
use crate::domain::deck::ports::DeckService;
use crate::domain::metrics::models::kinds::EventKind;
use crate::domain::metrics::ports::MetricsService;
use crate::domain::user::ports::UserService;
use crate::inbound::http::middleware::AuthenticatedUser;
use crate::inbound::http::{ApiError, AppState, To500};

impl From<CreateDeckProfileError> for ApiError {
    fn from(value: CreateDeckProfileError) -> Self {
        match value {
            CreateDeckProfileError::Duplicate => {
                Self::Conflict(messages::DECK_NAME_TAKEN.to_string())
            }
            CreateDeckProfileError::IdTaken => Self::Conflict(DECK_ID_TAKEN.to_string()),
            CreateDeckProfileError::LimitReached => {
                Self::UnprocessableEntity("deck limit reached".to_string())
            }
            CreateDeckProfileError::UnverifiedLimitReached => Self::UnprocessableEntity(
                "deck limit reached, verify your email to unlock more".to_string(),
            ),
            CreateDeckProfileError::Database(e) | CreateDeckProfileError::DeckFromDb(e) => {
                e.to_500()
            }
        }
    }
}

impl From<InvalidCreateDeckProfile> for ApiError {
    fn from(value: InvalidCreateDeckProfile) -> Self {
        match value {
            InvalidCreateDeckProfile::DeckName(e) => {
                Self::UnprocessableEntity(format!("invalid deck name: {e}"))
            }
            InvalidCreateDeckProfile::Format(e) => {
                Self::UnprocessableEntity(format!("invalid format: {e}"))
            }
            InvalidCreateDeckProfile::DeckTag(e) => {
                Self::UnprocessableEntity(format!("invalid deck tag: {e}"))
            }
            InvalidCreateDeckProfile::TooManyTags => {
                Self::UnprocessableEntity("a deck may have at most 5 tags".to_string())
            }
            InvalidCreateDeckProfile::PowerLevel(e) => {
                Self::UnprocessableEntity(format!("invalid power level: {e}"))
            }
            InvalidCreateDeckProfile::DeckOtherTag(e) => {
                Self::UnprocessableEntity(format!("invalid other-tag: {e}"))
            }
            InvalidCreateDeckProfile::TooManyOtherTags => {
                Self::UnprocessableEntity("a deck may have at most 5 other-tags".to_string())
            }
            InvalidCreateDeckProfile::TooManyOracleTags => {
                Self::UnprocessableEntity("a deck may have at most 30 oracle tags".to_string())
            }
            e @ (InvalidCreateDeckProfile::LandTarget
            | InvalidCreateDeckProfile::RoleTarget
            | InvalidCreateDeckProfile::PriceTarget) => Self::UnprocessableEntity(e.to_string()),
        }
    }
}

/// The answer to a create or clone whose client-picked id another user's deck holds.
pub(super) const DECK_ID_TAKEN: &str = "deck id taken";

/// Creates a new deck for the authenticated user. A body with the id of a deck the caller
/// already owns is a repeat of the request that made it, and answers that deck as created.
///
/// # Errors
///
/// Returns 422 for an invalid field or the deck limit, 409 when the name or the id is
/// taken, 404 when the user is gone, and 500 on a database failure.
pub async fn create_deck_profile(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Json(body): Json<HttpCreateDeckProfile>,
) -> Result<(StatusCode, Json<DeckProfile>), ApiError> {
    let db_user = state
        .user_service
        .fetch_user(&GetUser::from(user.id))
        .await?;
    let email_verified = db_user.email_verified_at.is_some();
    let request = CreateDeckProfile::builder(body.name, user.id, email_verified)
        .commander_id(body.commander_id)
        .partner_commander_id(body.partner_commander_id)
        .background_id(body.background_id)
        .signature_spell_id(body.signature_spell_id)
        .format(body.format.as_deref())
        .tags(body.tags.unwrap_or_default())
        .power_level(body.power_level.as_deref())
        .other_tags(body.other_tags.unwrap_or_default())
        .oracle_tags(body.oracle_tags.unwrap_or_default())
        .land_target(body.land_target)
        .ramp_target(body.ramp_target)
        .draw_target(body.draw_target)
        .removal_target(body.removal_target)
        .wipe_target(body.wipe_target)
        .targets_off(body.targets_off.unwrap_or_default())
        .price_target(body.price_target)
        .price_target_currency(body.price_target_currency)
        .id(body.id)
        .build()?;

    let deck_profile = state
        .deck_service
        .create_deck_profile(&request)
        .await
        .map_err(ApiError::from)?;

    let metrics = std::sync::Arc::clone(&state.metrics_service);
    let uid = user.id;
    let deck_id = deck_profile.id;
    tokio::spawn(async move {
        if let Err(e) = metrics.increment_decks_created(uid).await {
            tracing::warn!(error = ?e, "metrics: increment decks_created failed");
        }
        if let Err(e) = metrics
            .record_event(uid, EventKind::DeckCreated, Some(deck_id))
            .await
        {
            tracing::warn!(error = ?e, "metrics: record deck_created event failed");
        }
    });

    Ok((StatusCode::CREATED, Json(deck_profile)))
}
