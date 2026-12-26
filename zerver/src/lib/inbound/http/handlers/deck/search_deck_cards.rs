//! Deck-aware card search handler (exclusion + synergy ordering).

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;
use zwipe_core::domain::deck::requests::get_deck_profile::GetDeckProfile;
use zwipe_core::http::contracts::card::HttpUniversesBeyondQuery;
use zwipe_core::http::contracts::deck::HttpDeckCardSearch;

use crate::domain::deck::models::deck::search_deck_cards::SearchDeckCardsError;
use crate::domain::deck::ports::DeckService;
use crate::inbound::http::middleware::{AuthenticatedUser, ViewerZone};
use crate::inbound::http::{ApiError, AppState};

impl From<SearchDeckCardsError> for ApiError {
    fn from(value: SearchDeckCardsError) -> Self {
        use crate::inbound::http::To500;

        match value {
            SearchDeckCardsError::GetDeckProfile(e) => e.into(),
            SearchDeckCardsError::SearchCards(e) => e.into(),
            SearchDeckCardsError::Database(e) => e.to_500(),
        }
    }
}

/// Deck-aware card search: same `CardQuery` body as the plain search, but
/// scoped to a deck: cards already in the deck (any board, plus profile
/// slots) are excluded, and results default to synergy ordering when no
/// explicit `order_by` is set. `offset` is ignored: every page is the top of
/// what is left, since swiped cards leave the pool before the next request.
/// The user's Universes Beyond setting applies unless the query string says
/// `universes_beyond=show`. The default order also follows what the deck is short
/// on and the user's swipes in it today, in the time zone the client names.
///
/// # Errors
///
/// Returns 404 when the deck is missing or isn't the caller's, and 500 when the
/// search fails.
pub async fn search_deck_cards(
    user: AuthenticatedUser,
    ViewerZone(zone): ViewerZone,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
    Query(query): Query<HttpUniversesBeyondQuery>,
    Json(filter): Json<CardQuery>,
) -> Result<(StatusCode, Json<HttpDeckCardSearch>), ApiError> {
    let request = GetDeckProfile::new(user.id, deck_id);

    state
        .deck_service
        .search_deck_cards(&request, &filter, query.universes_beyond, zone)
        .await
        .map_err(ApiError::from)
        .map(|serve| {
            (
                StatusCode::OK,
                Json(HttpDeckCardSearch {
                    cards: serve.cards,
                    synergy_applied: !serve.synergy_warming,
                    related_from: serve.related_from,
                }),
            )
        })
}
