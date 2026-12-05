//! Add card to deck handler.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use zwipe_core::domain::deck::DeckCard;
use zwipe_core::domain::deck::requests::create_deck_card::{CreateDeckCard, InvalidCreateDeckCard};
use zwipe_core::domain::user::requests::get_user::GetUser;
use zwipe_core::http::contracts::deck_card::HttpCreateDeckCard;
use zwipe_core::http::messages;

use crate::domain::deck::models::deck_card::create_deck_card::CreateDeckCardError;
use crate::domain::deck::ports::DeckService;
use crate::domain::user::ports::UserService;
use crate::inbound::http::handlers::deck_card::parse_board;
use crate::inbound::http::handlers::metrics::check_completion;
use crate::inbound::http::middleware::AuthenticatedUser;
use crate::inbound::http::{ApiError, AppState, To500};

impl From<CreateDeckCardError> for ApiError {
    fn from(value: CreateDeckCardError) -> Self {
        match value {
            CreateDeckCardError::Duplicate => {
                Self::Conflict(messages::CARD_ALREADY_IN_DECK.to_string())
            }
            CreateDeckCardError::UnknownCard => {
                Self::UnprocessableEntity(CreateDeckCardError::UnknownCard.to_string())
            }
            CreateDeckCardError::IsCommander => {
                Self::UnprocessableEntity(CreateDeckCardError::IsCommander.to_string())
            }
            // Verbatim client-facing copy: the app shows this in a toast.
            CreateDeckCardError::FinishNotSold => {
                Self::UnprocessableEntity(messages::FINISH_NOT_SOLD.to_string())
            }
            CreateDeckCardError::LimitReached => {
                Self::UnprocessableEntity(messages::CARD_LIMIT.to_string())
            }
            CreateDeckCardError::UnverifiedLimitReached => {
                Self::UnprocessableEntity(messages::UNVERIFIED_CARD_LIMIT.to_string())
            }
            CreateDeckCardError::Database(e) | CreateDeckCardError::DeckCardFromDb(e) => e.to_500(),
            CreateDeckCardError::GetDeckProfileError(e) => ApiError::from(e),
            // Someone else's deck and no deck at all read the same, as on
            // the deck routes.
            CreateDeckCardError::Forbidden => Self::NotFound("deck not found".to_string()),
        }
    }
}

impl From<InvalidCreateDeckCard> for ApiError {
    fn from(value: InvalidCreateDeckCard) -> Self {
        match value {
            InvalidCreateDeckCard::ScryfallDataId(e) => {
                Self::UnprocessableEntity(format!("invalid card id: {e}"))
            }
            InvalidCreateDeckCard::DeckId(e) => {
                Self::UnprocessableEntity(format!("invalid deck id: {e}"))
            }
            InvalidCreateDeckCard::OracleId(e) => {
                Self::UnprocessableEntity(format!("invalid oracle id: {e}"))
            }
            InvalidCreateDeckCard::Quantity(e) => {
                Self::UnprocessableEntity(format!("invalid quantity: {e}"))
            }
        }
    }
}

/// Adds a card to a deck with the specified quantity.
///
/// # Errors
///
/// Returns 422 for an invalid id, quantity or board, an unknown card, a commander, or a full
/// deck, 409 when the card is already in it, 404 when the deck isn't the
/// caller's, and 500 on a database failure.
pub async fn create_deck_card(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Path(deck_id): Path<String>,
    Json(body): Json<HttpCreateDeckCard>,
) -> Result<(StatusCode, Json<DeckCard>), ApiError> {
    let db_user = state
        .user_service
        .fetch_user(&GetUser::from(user.id))
        .await?;
    let email_verified = db_user.email_verified_at.is_some();
    let board = parse_board(body.board.as_deref())?;
    let request = CreateDeckCard::new(
        user.id,
        &deck_id,
        &body.scryfall_data_id,
        &body.oracle_id,
        body.quantity,
        board,
        email_verified,
    )?
    .with_mvp_at(body.mvp_at)
    .with_finish(body.finish);

    let deck_card = state
        .deck_service
        .create_deck_card(&request)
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

    Ok((StatusCode::CREATED, Json(deck_card)))
}
