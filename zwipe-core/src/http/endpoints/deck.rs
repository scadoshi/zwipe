//! Decks, their cards, sharing and suppressions.

use std::borrow::Cow;

use uuid::Uuid;

use crate::domain::card::Card;
use crate::domain::card::search_card::card_filter::CardQuery;
use crate::domain::deck::Deck;
use crate::domain::deck::models::deck_card::DeckCard;
use crate::domain::deck::models::deck_profile::DeckProfile;
use crate::domain::deck::models::deck_tag::DeckTagView;
use crate::domain::deck::requests::import_deck_cards::ImportDeckCardsResult;
use crate::http::contracts::card::UniversesBeyond;
use crate::http::contracts::deck::{
    HttpClearedSuppressions, HttpCloneDeck, HttpClonedDeck, HttpCreateDeckProfile,
    HttpDeckCardSearch, HttpDeckShareToken, HttpImportArchidektDeck, HttpSharedDeck,
    HttpSkipDeckCard, HttpUpdateDeckProfile,
};
use crate::http::contracts::deck_card::{
    HttpCreateDeckCard, HttpImportDeckCards, HttpPatchDeckCard, UNDO_QUERY,
};
use crate::http::endpoint::{Endpoint, Method};
use crate::http::paths;
use crate::http::paths::{CREATE_DECK_ROUTE, GET_DECK_PROFILES_ROUTE, GET_DECK_TAGS_ROUTE};

/// Every deck profile the user owns.
#[derive(Debug)]
pub struct GetDeckProfiles;
impl Endpoint for GetDeckProfiles {
    const METHOD: Method = Method::Get;
    type Request = ();
    type Response = Vec<DeckProfile>;
    fn path(&self) -> Cow<'static, str> {
        Cow::Borrowed(GET_DECK_PROFILES_ROUTE)
    }
}

/// Create a deck. Answers 201.
#[derive(Debug)]
pub struct CreateDeck(pub HttpCreateDeckProfile);
// Not IDEMPOTENT though the body may name the deck's id: when the reply is lost, the client looks
// the deck up by that id instead of sending the call again.
impl Endpoint for CreateDeck {
    const METHOD: Method = Method::Post;
    type Request = HttpCreateDeckProfile;
    type Response = DeckProfile;
    fn path(&self) -> Cow<'static, str> {
        Cow::Borrowed(CREATE_DECK_ROUTE)
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.0)
    }
}

/// One deck with its entries and warnings.
#[derive(Debug)]
pub struct GetDeck(pub Uuid);
impl Endpoint for GetDeck {
    const METHOD: Method = Method::Get;
    type Request = ();
    type Response = Deck;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::deck_route(self.0))
    }
}

/// One deck's profile only.
#[derive(Debug)]
pub struct GetDeckProfile(pub Uuid);
impl Endpoint for GetDeckProfile {
    const METHOD: Method = Method::Get;
    type Request = ();
    type Response = DeckProfile;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::deck_profile_route(self.0))
    }
}

/// Edit a deck's profile.
#[derive(Debug)]
pub struct UpdateDeckProfile(pub Uuid, pub HttpUpdateDeckProfile);
impl Endpoint for UpdateDeckProfile {
    const METHOD: Method = Method::Patch;
    const IDEMPOTENT: bool = true;
    type Request = HttpUpdateDeckProfile;
    type Response = DeckProfile;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::update_deck_route(self.0))
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.1)
    }
}

/// Delete a deck. Answers 204.
#[derive(Debug)]
pub struct DeleteDeck(pub Uuid);
impl Endpoint for DeleteDeck {
    const METHOD: Method = Method::Delete;
    type Request = ();
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::delete_deck_route(self.0))
    }
}

/// Copy a deck into a new one. Answers 201.
#[derive(Debug)]
pub struct CloneDeck(pub Uuid, pub HttpCloneDeck);
// Not IDEMPOTENT though the body may name the deck's id: when the reply is lost, the client looks
// the deck up by that id instead of sending the call again.
impl Endpoint for CloneDeck {
    const METHOD: Method = Method::Post;
    type Request = HttpCloneDeck;
    type Response = HttpClonedDeck;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::clone_deck_route(self.0))
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.1)
    }
}

/// Deck-aware card search. Scoped to a deck, so cards already in it are
/// excluded and results default to synergy ordering. The third field says
/// whether the user's Universes Beyond setting applies. The default order
/// follows the user's swipes in the deck today, in the device's time zone.
#[derive(Debug)]
pub struct SearchDeckCards(pub Uuid, pub CardQuery, pub UniversesBeyond);
impl Endpoint for SearchDeckCards {
    const METHOD: Method = Method::Post;
    const TIME_ZONE: bool = true;
    type Request = CardQuery;
    type Response = HttpDeckCardSearch;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::search_deck_cards_route(self.0))
    }
    fn query(&self) -> Option<String> {
        self.2.query()
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.1)
    }
}

/// Token-producing tokens the deck's cards create.
#[derive(Debug)]
pub struct GetDeckTokens(pub Uuid);
impl Endpoint for GetDeckTokens {
    const METHOD: Method = Method::Get;
    type Request = ();
    type Response = Vec<Card>;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::deck_tokens_route(self.0))
    }
}

/// The user's deck tag vocabulary.
#[derive(Debug)]
pub struct GetDeckTags;
impl Endpoint for GetDeckTags {
    const METHOD: Method = Method::Get;
    type Request = ();
    type Response = Vec<DeckTagView>;
    fn path(&self) -> Cow<'static, str> {
        Cow::Borrowed(GET_DECK_TAGS_ROUTE)
    }
}

/// Start sharing a deck publicly.
#[derive(Debug)]
pub struct ShareDeck(pub Uuid);
impl Endpoint for ShareDeck {
    const METHOD: Method = Method::Post;
    type Request = ();
    type Response = HttpDeckShareToken;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::share_deck_route(self.0))
    }
}

/// Stop sharing a deck. Answers 204.
#[derive(Debug)]
pub struct UnshareDeck(pub Uuid);
impl Endpoint for UnshareDeck {
    const METHOD: Method = Method::Delete;
    type Request = ();
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::share_deck_route(self.0))
    }
}

/// Suppress one card from a deck's suggestions. Answers 204.
#[derive(Debug)]
pub struct SkipDeckCard(pub Uuid, pub HttpSkipDeckCard);
impl Endpoint for SkipDeckCard {
    const METHOD: Method = Method::Post;
    const IDEMPOTENT: bool = true;
    type Request = HttpSkipDeckCard;
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::skip_deck_card_route(self.0))
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.1)
    }
}

/// Lift one suppression. Answers 204.
#[derive(Debug)]
pub struct UnskipDeckCard(pub Uuid, pub Uuid);
impl Endpoint for UnskipDeckCard {
    const METHOD: Method = Method::Delete;
    type Request = ();
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::unskip_deck_card_route(self.0, self.1))
    }
}

/// Lift every suppression on a deck.
#[derive(Debug)]
pub struct ClearDeckSuppressions(pub Uuid);
impl Endpoint for ClearDeckSuppressions {
    const METHOD: Method = Method::Delete;
    type Request = ();
    type Response = HttpClearedSuppressions;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::clear_deck_suppressions_route(self.0))
    }
}

/// Add a card to a deck. Answers 201.
#[derive(Debug)]
pub struct CreateDeckCard(pub Uuid, pub HttpCreateDeckCard);
impl Endpoint for CreateDeckCard {
    const METHOD: Method = Method::Post;
    type Request = HttpCreateDeckCard;
    type Response = DeckCard;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::create_deck_card_route(self.0))
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.1)
    }
}

/// Edit one deck card.
#[derive(Debug)]
pub struct UpdateDeckCard(pub Uuid, pub Uuid, pub HttpPatchDeckCard);
impl Endpoint for UpdateDeckCard {
    const METHOD: Method = Method::Patch;
    const IDEMPOTENT: bool = true;
    type Request = HttpPatchDeckCard;
    type Response = DeckCard;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::update_deck_card_route(self.0, self.1))
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.2)
    }
}

/// Remove one deck card.
#[derive(Debug)]
pub struct DeleteDeckCard(pub Uuid, pub Uuid);

/// Take back one deck card an undo reverses: [`DeleteDeckCard`] with
/// [`UNDO_QUERY`], so the server leaves no removal suppression and the card
/// can serve again.
#[derive(Debug)]
pub struct DeleteUndoneDeckCard(pub Uuid, pub Uuid);
impl Endpoint for DeleteUndoneDeckCard {
    const METHOD: Method = Method::Delete;
    type Request = ();
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::delete_deck_card_route(self.0, self.1))
    }
    fn query(&self) -> Option<String> {
        Some(UNDO_QUERY.to_owned())
    }
}
impl Endpoint for DeleteDeckCard {
    const METHOD: Method = Method::Delete;
    type Request = ();
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::delete_deck_card_route(self.0, self.1))
    }
}

/// Import a decklist from pasted text.
#[derive(Debug)]
pub struct ImportDeckCards(pub Uuid, pub HttpImportDeckCards);
impl Endpoint for ImportDeckCards {
    const METHOD: Method = Method::Post;
    const IDEMPOTENT: bool = true;
    type Request = HttpImportDeckCards;
    type Response = ImportDeckCardsResult;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::import_deck_cards_route(self.0))
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.1)
    }
}

/// Import a public Archidekt deck by URL.
#[derive(Debug)]
pub struct ImportArchidektDeck(pub Uuid, pub HttpImportArchidektDeck);
// Not IDEMPOTENT though its upsert sets quantities: a second send fetches the deck from
// Archidekt again and spends another of the import limiter's tries.
impl Endpoint for ImportArchidektDeck {
    const METHOD: Method = Method::Post;
    type Request = HttpImportArchidektDeck;
    type Response = ImportDeckCardsResult;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::import_archidekt_deck_route(self.0))
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.1)
    }
}

/// Read a deck through its public share token.
///
/// Unauthenticated: the share link is meant to open for anyone, including
/// people with no account. A revoked or unknown token answers 404.
#[derive(Debug)]
pub struct GetSharedDeck(pub Uuid);
impl Endpoint for GetSharedDeck {
    const METHOD: Method = Method::Get;
    const AUTH: bool = false;
    type Request = ();
    type Response = HttpSharedDeck;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::shared_deck_route(self.0))
    }
}
