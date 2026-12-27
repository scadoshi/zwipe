//! Deck metadata update handler.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_core::domain::deck::requests::update_deck_profile::{
    InvalidUpdateDeckProfile, UpdateDeckProfile,
};
use zwipe_core::http::contracts::deck::HttpUpdateDeckProfile;
use zwipe_core::http::messages;

use crate::domain::deck::models::deck::update_deck_profile::UpdateDeckProfileError;
use crate::domain::deck::ports::DeckService;
use crate::inbound::http::handlers::deck_card::patch_deck_card;
use crate::inbound::http::handlers::metrics::check_completion;
use crate::inbound::http::middleware::AuthenticatedUser;
use crate::inbound::http::{ApiError, AppState, To500};

impl From<UpdateDeckProfileError> for ApiError {
    fn from(value: UpdateDeckProfileError) -> Self {
        match value {
            UpdateDeckProfileError::NotFound => {
                Self::NotFound("deck profile not found".to_string())
            }
            UpdateDeckProfileError::Duplicate => {
                Self::Conflict(messages::DECK_NAME_TAKEN.to_string())
            }
            UpdateDeckProfileError::GetDeckProfileError(e) => ApiError::from(e),
            UpdateDeckProfileError::DeckFromDb(e) | UpdateDeckProfileError::Database(e) => {
                e.to_500()
            }
            UpdateDeckProfileError::Forbidden => Self::NotFound("deck not found".to_string()),
        }
    }
}

impl From<InvalidUpdateDeckProfile> for ApiError {
    fn from(value: InvalidUpdateDeckProfile) -> Self {
        match value {
            InvalidUpdateDeckProfile::DeckName(e) => {
                Self::UnprocessableEntity(format!("invalid deck name: {e}"))
            }
            InvalidUpdateDeckProfile::Format(e) => {
                Self::UnprocessableEntity(format!("invalid format: {e}"))
            }
            InvalidUpdateDeckProfile::DeckTag(e) => {
                Self::UnprocessableEntity(format!("invalid deck tag: {e}"))
            }
            InvalidUpdateDeckProfile::TooManyTags => {
                Self::UnprocessableEntity("a deck may have at most 5 tags".to_string())
            }
            InvalidUpdateDeckProfile::PowerLevel(e) => {
                Self::UnprocessableEntity(format!("invalid power level: {e}"))
            }
            InvalidUpdateDeckProfile::DeckOtherTag(e) => {
                Self::UnprocessableEntity(format!("invalid other-tag: {e}"))
            }
            InvalidUpdateDeckProfile::TooManyOtherTags => {
                Self::UnprocessableEntity("a deck may have at most 5 other-tags".to_string())
            }
            InvalidUpdateDeckProfile::TooManyOracleTags => {
                Self::UnprocessableEntity("a deck may have at most 30 oracle tags".to_string())
            }
            e @ (InvalidUpdateDeckProfile::LandTarget
            | InvalidUpdateDeckProfile::RoleTarget
            | InvalidUpdateDeckProfile::PriceTarget) => Self::UnprocessableEntity(e.to_string()),
            InvalidUpdateDeckProfile::NoUpdates => {
                Self::UnprocessableEntity("must update at least one field".to_string())
            }
        }
    }
}

/// Updates deck metadata with ownership verification.
///
/// # Errors
///
/// Returns 422 for a `null` name, an invalid field or no change, 409 when the
/// name is taken, 404 when the deck is missing or isn't the caller's, and 500
/// on a database failure.
pub async fn update_deck_profile(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
    Json(body): Json<HttpUpdateDeckProfile>,
) -> Result<(StatusCode, Json<DeckProfile>), ApiError> {
    // A deck always has a name: explicit null is a 422 (RFC 7396 policy),
    // absent leaves it unchanged.
    let name = patch_deck_card::reject_null(body.name, "name")?;
    let format_raw: Option<Option<String>> = body.format.into_option();
    let format_option: Option<Option<&str>> = format_raw.as_ref().map(|opt| opt.as_deref());
    let power_level_raw: Option<Option<String>> = body.power_level.into_option();
    let power_level_option: Option<Option<&str>> =
        power_level_raw.as_ref().map(|opt| opt.as_deref());
    let request = UpdateDeckProfile::builder(deck_id, user.id)
        .name(name.as_deref())
        .commander_id(body.commander_id.into_option())
        .partner_commander_id(body.partner_commander_id.into_option())
        .background_id(body.background_id.into_option())
        .signature_spell_id(body.signature_spell_id.into_option())
        .format(format_option)
        .tags(body.tags.into_option())
        .oracle_tags(body.oracle_tags.into_option())
        .power_level(power_level_option)
        .other_tags(body.other_tags.into_option())
        .land_target(body.land_target.into_option())
        .ramp_target(body.ramp_target.into_option())
        .draw_target(body.draw_target.into_option())
        .removal_target(body.removal_target.into_option())
        .wipe_target(body.wipe_target.into_option())
        .targets_off(
            body.targets_off
                .into_option()
                .map(Option::unwrap_or_default),
        )
        .price_target(body.price_target.into_option())
        .price_target_currency(body.price_target_currency.into_option())
        .build()?;

    let deck_profile = state
        .deck_service
        .update_deck_profile(&request)
        .await
        .map_err(ApiError::from)?;

    let metrics = std::sync::Arc::clone(&state.metrics_service);
    let deck_service = std::sync::Arc::clone(&state.deck_service);
    let uid = user.id;
    tokio::spawn(check_completion::check_deck_completion(
        deck_service,
        metrics,
        uid,
        deck_id,
    ));

    Ok((StatusCode::OK, Json(deck_profile)))
}
