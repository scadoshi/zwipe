//! Card catalog, search and metadata endpoints.

use std::borrow::Cow;

use uuid::Uuid;

use crate::domain::card::Card;
use crate::domain::card::card_role::CardRoleView;
use crate::domain::card::oracle_tag::OracleTag;
use crate::domain::card::oracle_tag_examples::OracleTagSlug;
use crate::domain::card::scryfall_data::universe::UbFranchiseView;
use crate::domain::card::search_card::card_filter::CardQuery;
use crate::domain::card::set_catalog::CatalogSet;
use crate::domain::card::slug::CardSlug;
use crate::http::contracts::card::{HttpCardLookup, HttpCardStats, UniversesBeyond};
use crate::http::endpoint::{Endpoint, Method};
use crate::http::paths;
use crate::http::paths::{
    CARD_LOOKUP_ROUTE, FEATURED_FLAVOR_ROUTE, GET_ARTISTS_ROUTE, GET_CARD_ROLES_ROUTE,
    GET_CARD_TYPES_ROUTE, GET_KEYWORD_REMINDERS_ROUTE, GET_KEYWORDS_ROUTE, GET_LANGUAGES_ROUTE,
    GET_ORACLE_TAGS_ROUTE, GET_ORACLE_WORDS_ROUTE, GET_SET_CATALOG_ROUTE, GET_SETS_ROUTE,
    GET_UB_FRANCHISES_ROUTE, SEARCH_CARDS_ROUTE, SEARCH_COMMANDERS_ROUTE,
};

/// Builds an unauthed GET returning `$resp` from a fixed path.
macro_rules! public_get {
    ($(#[$doc:meta])* $name:ident => $path:expr, $resp:ty) => {
        $(#[$doc])*
        #[derive(Debug)]
        pub struct $name;
        impl Endpoint for $name {
            const METHOD: Method = Method::Get;
            const AUTH: bool = false;
            type Request = ();
            type Response = $resp;
            fn path(&self) -> Cow<'static, str> {
                Cow::Borrowed($path)
            }
        }
    };
}

public_get!(
    /// The hour's featured flavor card.
    FeaturedFlavor => FEATURED_FLAVOR_ROUTE, Card
);
public_get!(
    /// Every artist name in the catalog.
    GetArtists => GET_ARTISTS_ROUTE, Vec<String>
);
public_get!(
    /// Every card type in the catalog.
    GetCardTypes => GET_CARD_TYPES_ROUTE, Vec<String>
);
public_get!(
    /// Every keyword in the catalog.
    GetKeywords => GET_KEYWORDS_ROUTE, Vec<String>
);
public_get!(
    /// Reminder text for each keyword, by keyword.
    GetKeywordReminders => GET_KEYWORD_REMINDERS_ROUTE, std::collections::HashMap<String, String>
);
public_get!(
    /// Every language in the catalog.
    GetLanguages => GET_LANGUAGES_ROUTE, Vec<String>
);
public_get!(
    /// Every oracle word in the catalog.
    GetOracleWords => GET_ORACLE_WORDS_ROUTE, Vec<String>
);
public_get!(
    /// Every set code in the catalog.
    GetSets => GET_SETS_ROUTE, Vec<String>
);
public_get!(
    /// The set catalog, newest first, sets still in previews leading.
    GetSetCatalog => GET_SET_CATALOG_ROUTE, Vec<CatalogSet>
);
public_get!(
    /// The card-role catalog.
    GetCardRoles => GET_CARD_ROLES_ROUTE, Vec<CardRoleView>
);
public_get!(
    /// The oracle-tag catalog.
    GetOracleTags => GET_ORACLE_TAGS_ROUTE, Vec<OracleTag>
);

/// One card by its Scryfall printing id.
#[derive(Debug)]
pub struct GetCard(pub Uuid);
impl Endpoint for GetCard {
    const METHOD: Method = Method::Get;
    const AUTH: bool = false;
    type Request = ();
    type Response = Card;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::card_route(self.0))
    }
}

/// Every printing of one oracle id.
#[derive(Debug)]
pub struct GetPrintings(pub Uuid);
impl Endpoint for GetPrintings {
    const METHOD: Method = Method::Get;
    const AUTH: bool = false;
    type Request = ();
    type Response = Vec<Card>;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::printings_route(self.0))
    }
}

/// Every card whose name, or front face's name, folds to one slug, for a reader with no account.
#[derive(Debug)]
pub struct GetNamedCards(pub CardSlug);
impl Endpoint for GetNamedCards {
    const METHOD: Method = Method::Get;
    const AUTH: bool = false;
    type Request = ();
    type Response = Vec<Card>;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::named_card_route(&self.0))
    }
}

/// One card's public numbers by oracle id, for a reader with or without an account.
#[derive(Debug)]
pub struct GetCardStats(pub Uuid);
impl Endpoint for GetCardStats {
    const METHOD: Method = Method::Get;
    const AUTH: bool = false;
    type Request = ();
    type Response = HttpCardStats;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::card_stats_route(self.0))
    }
}

/// One page of an oracle tag's example cards, from `offset`, for a reader with no account.
#[derive(Debug)]
pub struct GetOracleTagExamples {
    /// The tag.
    pub slug: OracleTagSlug,
    /// How many examples come before this page.
    pub offset: u32,
}
impl Endpoint for GetOracleTagExamples {
    const METHOD: Method = Method::Get;
    const AUTH: bool = false;
    type Request = ();
    type Response = Vec<Card>;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::oracle_tag_examples_route(&self.slug))
    }
    fn query(&self) -> Option<String> {
        Some(format!("offset={}", self.offset))
    }
}

/// Filtered card search. The filter is pre-serialized so this type stays free
/// of the query builder's generics. The second field says whether the user's
/// Universes Beyond setting applies.
#[derive(Debug)]
pub struct SearchCards(pub CardQuery, pub UniversesBeyond);
impl Endpoint for SearchCards {
    const METHOD: Method = Method::Post;
    type Request = CardQuery;
    type Response = Vec<Card>;
    fn path(&self) -> Cow<'static, str> {
        Cow::Borrowed(SEARCH_CARDS_ROUTE)
    }
    fn query(&self) -> Option<String> {
        self.1.query()
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.0)
    }
}

/// One set's cards (unauthed): a card search whose set filter is that set's name.
#[derive(Debug)]
pub struct SearchSetCards {
    /// The set's code.
    pub code: String,
    /// The search, its set filter that set's name.
    pub query: CardQuery,
}
impl Endpoint for SearchSetCards {
    const METHOD: Method = Method::Post;
    const AUTH: bool = false;
    type Request = CardQuery;
    type Response = Vec<Card>;
    fn path(&self) -> Cow<'static, str> {
        Cow::Owned(paths::set_cards_route(&self.code))
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.query)
    }
}

/// The card lookup: a narrow search a signed-out caller may make. A token, when sent, applies the
/// user's Universes Beyond setting unless the second field says [`UniversesBeyond::Show`].
#[derive(Debug)]
pub struct LookupCards(pub HttpCardLookup, pub UniversesBeyond);
impl Endpoint for LookupCards {
    const METHOD: Method = Method::Post;
    const AUTH: bool = false;
    const AUTH_OPTIONAL: bool = true;
    type Request = HttpCardLookup;
    type Response = Vec<Card>;
    fn path(&self) -> Cow<'static, str> {
        Cow::Borrowed(CARD_LOOKUP_ROUTE)
    }
    fn query(&self) -> Option<String> {
        self.1.query()
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.0)
    }
}

/// Filtered search restricted to commander-eligible cards.
#[derive(Debug)]
pub struct SearchCommanders(pub CardQuery, pub UniversesBeyond);
impl Endpoint for SearchCommanders {
    const METHOD: Method = Method::Post;
    type Request = CardQuery;
    type Response = Vec<Card>;
    fn path(&self) -> Cow<'static, str> {
        Cow::Borrowed(SEARCH_COMMANDERS_ROUTE)
    }
    fn query(&self) -> Option<String> {
        self.1.query()
    }
    fn body(&self) -> Option<&Self::Request> {
        Some(&self.0)
    }
}

public_get!(
    /// Franchises the Universes Beyond exceptions picker offers.
    GetUbFranchises => GET_UB_FRANCHISES_ROUTE, Vec<UbFranchiseView>
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_examples_offset_rides_the_query_not_the_path() {
        let endpoint = GetOracleTagExamples {
            slug: "spot-removal".parse().unwrap(),
            offset: 25,
        };
        assert_eq!(
            endpoint.path(),
            "/api/card/oracle-tag/spot-removal/examples"
        );
        assert_eq!(endpoint.query().as_deref(), Some("offset=25"));
    }
}
