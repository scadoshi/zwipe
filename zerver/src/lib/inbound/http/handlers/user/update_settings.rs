//! Update user settings handler.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use zwipe_core::domain::user::settings::{UpdateSettings, UserSettings};
use zwipe_core::http::contracts::user::HttpUpdateSettings;

use crate::domain::user::models::settings::{InvalidUpdateSettings, UpdateSettingsError};
use crate::domain::user::ports::UserService;
use crate::inbound::http::middleware::AuthenticatedUser;
use crate::inbound::http::{ApiError, AppState, To500};

impl From<InvalidUpdateSettings> for ApiError {
    fn from(value: InvalidUpdateSettings) -> Self {
        Self::UnprocessableEntity(value.to_string())
    }
}

impl From<UpdateSettingsError> for ApiError {
    fn from(value: UpdateSettingsError) -> Self {
        match value {
            UpdateSettingsError::Invalid(e) => Self::UnprocessableEntity(e.to_string()),
            UpdateSettingsError::Database(e) => e.to_500(),
        }
    }
}

/// Updates the authenticated user's display settings.
///
/// # Errors
///
/// Returns 422 for an invalid setting, and 500 on a database failure.
pub async fn update_settings(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Json(body): Json<HttpUpdateSettings>,
) -> Result<(StatusCode, Json<UserSettings>), ApiError> {
    let request = UpdateSettings::builder(user.id)
        .theme(body.theme.as_deref())
        .dark_mode(body.dark_mode)
        .exclude_universes_beyond(body.exclude_universes_beyond)
        .universes_beyond_exceptions(body.universes_beyond_exceptions)
        .game_colors(body.game_colors)
        .swipe_confirmations(body.swipe_confirmations)
        .foil_effect(body.foil_effect)
        .swipe_style(body.swipe_style)
        .build()
        .map_err(ApiError::from)?;

    state
        .user_service
        .update_settings(&request)
        .await
        .map(|settings| (StatusCode::OK, Json(settings)))
        .map_err(ApiError::from)
}
