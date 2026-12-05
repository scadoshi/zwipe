//! Idempotent (PATCH) deck-card update.
//!
//! `quantity` is an **absolute** value ("set to 3"), so replaying the
//! request is harmless.
//!
//! Every field of a deck card is non-clearable, so an explicit `null` in
//! the body is a 422 per the RFC 7396 resolution (null clears nullable
//! fields, errors on required ones); absent means untouched.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use zwipe_core::domain::deck::DeckCard;
use zwipe_core::domain::deck::requests::update_deck_card::{
    Changes, InvalidUpdateDeckCard, UpdateDeckCard,
};
use zwipe_core::domain::user::requests::get_user::GetUser;
use zwipe_core::http::contracts::deck_card::HttpPatchDeckCard;
use zwipe_core::http::helpers::Patch;
use zwipe_core::http::messages;

use crate::domain::deck::models::deck_card::update_deck_card::UpdateDeckCardError;
use crate::domain::deck::ports::DeckService;
use crate::domain::user::ports::UserService;
use crate::inbound::http::handlers::deck_card::parse_board;
use crate::inbound::http::handlers::metrics::check_completion;
use crate::inbound::http::middleware::AuthenticatedUser;
use crate::inbound::http::{ApiError, AppState, To500};

impl From<UpdateDeckCardError> for ApiError {
    fn from(value: UpdateDeckCardError) -> Self {
        match value {
            UpdateDeckCardError::QuantityUnderflow => {
                Self::UnprocessableEntity("resulting quantity cannot be zero or less".to_string())
            }
            UpdateDeckCardError::NotFound => {
                Self::UnprocessableEntity("deck card not found".to_string())
            }
            // Verbatim client-facing copy: the app shows this in a toast.
            UpdateDeckCardError::MvpCapReached => {
                Self::UnprocessableEntity("This deck already has 3 MVPs".to_string())
            }
            UpdateDeckCardError::MvpNotMainboard => {
                Self::UnprocessableEntity("Only cards in the deck can be MVPs".to_string())
            }
            UpdateDeckCardError::PrintingMismatch => {
                Self::UnprocessableEntity(UpdateDeckCardError::PrintingMismatch.to_string())
            }
            UpdateDeckCardError::FinishNotSold => {
                Self::UnprocessableEntity(messages::FINISH_NOT_SOLD.to_string())
            }
            UpdateDeckCardError::LimitReached => {
                Self::UnprocessableEntity(messages::CARD_LIMIT.to_string())
            }
            UpdateDeckCardError::UnverifiedLimitReached => {
                Self::UnprocessableEntity(messages::UNVERIFIED_CARD_LIMIT.to_string())
            }
            UpdateDeckCardError::Database(e) | UpdateDeckCardError::DeckCardFromDb(e) => e.to_500(),
            UpdateDeckCardError::GetDeckProfileError(e) => ApiError::from(e),
            UpdateDeckCardError::Forbidden => Self::NotFound("deck not found".to_string()),
        }
    }
}

impl From<InvalidUpdateDeckCard> for ApiError {
    fn from(value: InvalidUpdateDeckCard) -> Self {
        match value {
            InvalidUpdateDeckCard::DeckId(e) => {
                Self::UnprocessableEntity(format!("invalid deck id: {e}"))
            }
            InvalidUpdateDeckCard::ScryfallDataId(e) => {
                Self::UnprocessableEntity(format!("invalid card id: {e}"))
            }
            InvalidUpdateDeckCard::Quantity(e) => {
                Self::UnprocessableEntity(format!("invalid quantity: {e}"))
            }
            InvalidUpdateDeckCard::NewScryfallDataId(e) => {
                Self::UnprocessableEntity(format!("invalid printing id: {e}"))
            }
            InvalidUpdateDeckCard::NothingToUpdate => {
                Self::UnprocessableEntity(InvalidUpdateDeckCard::NothingToUpdate.to_string())
            }
        }
    }
}

/// Flattens a non-clearable field: absent passes through as no-op, a value
/// passes through as set, and explicit `null` is a 422 (the field always
/// has a value, so "clear" is meaningless).
///
/// # Errors
///
/// Returns 422 naming `name` when the field is an explicit `null`.
pub fn reject_null<T>(field: Patch<T>, name: &str) -> Result<Option<T>, ApiError> {
    match field {
        Patch::Unchanged => Ok(None),
        Patch::Set(Some(value)) => Ok(Some(value)),
        Patch::Set(None) => Err(ApiError::UnprocessableEntity(format!(
            "{name} cannot be null"
        ))),
    }
}

/// Sets a card's quantity (absolute), board, printing, MVP star, flag and/or finish.
///
/// # Errors
///
/// Returns 422 for a `null` field, an invalid id, quantity or board, a card not
/// in the deck, a printing of another card, a finish the printing isn't sold in, or a broken MVP
/// rule, 404 when the deck isn't the caller's, and
/// 500 on a database failure.
pub async fn patch_deck_card(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Path((deck_id, scryfall_data_id)): Path<(String, String)>,
    Json(body): Json<HttpPatchDeckCard>,
) -> Result<(StatusCode, Json<DeckCard>), ApiError> {
    let quantity = reject_null(body.quantity, "quantity")?;
    let board = reject_null(body.board, "board")?;
    let printing = reject_null(body.scryfall_data_id, "scryfall_data_id")?;
    let mvp = reject_null(body.mvp, "mvp")?;
    let flagged = reject_null(body.flagged, "flagged")?;
    let finish = reject_null(body.finish, "finish")?;

    let board = parse_board(board.as_deref())?;
    let request = UpdateDeckCard::patch(
        user.id,
        &deck_id,
        &scryfall_data_id,
        Changes {
            quantity,
            board,
            printing: printing.as_deref(),
            mvp,
            flagged,
            finish,
        },
    )?;

    // Only a quantity change weighs the deck's limit, so only it looks the user up.
    let email_verified = if request.set_quantity.is_some() {
        state
            .user_service
            .fetch_user(&GetUser::from(user.id))
            .await?
            .email_verified_at
            .is_some()
    } else {
        true
    };
    let deck_card = state
        .deck_service
        .update_deck_card(&request, email_verified)
        .await
        .map_err(ApiError::from)?;

    let metrics = std::sync::Arc::clone(&state.metrics_service);
    let deck_service = std::sync::Arc::clone(&state.deck_service);
    let uid = user.id;
    let did = request.deck_id;
    tokio::spawn(check_completion::check_deck_completion(
        deck_service,
        metrics,
        uid,
        did,
    ));

    Ok((StatusCode::OK, Json(deck_card)))
}
