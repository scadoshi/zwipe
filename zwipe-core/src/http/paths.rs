//! Path constants shared between frontend and backend for URL consistency.
//!
//! Fixed paths are `const`; only the ones interpolating an id are functions.
//! Every path is absolute, so both `Url::set_path` and a plain
//! `format!("{base}{path}")` join produce the same URL.

#![expect(
    missing_docs,
    reason = "each route constant and builder is named for the path it holds"
)]

use uuid::Uuid;

use crate::domain::card::oracle_tag_examples::OracleTagSlug;
use crate::domain::card::slug::CardSlug;
use crate::domain::collection::{CollectionCursor, CollectionPageSize, CollectionSearch};
use crate::domain::share_link::encode_segment;
use crate::http::endpoint::Method;

// == health ==

pub const HEALTH_ROUTE: &str = "/health";
pub const SERVER_HEALTH_ROUTE: &str = "/health/server";
pub const DATABASE_HEALTH_ROUTE: &str = "/health/database";

// == auth ==

pub const REGISTER_ROUTE: &str = "/api/auth/register";
pub const LOGIN_ROUTE: &str = "/api/auth/login";
pub const REFRESH_SESSION_ROUTE: &str = "/api/auth/refresh";
pub const LOGOUT_ROUTE: &str = "/api/auth/logout";
/// The browser's login: the refresh token comes back only as an `HttpOnly`
/// cookie, never in the body.
pub const COOKIE_LOGIN_ROUTE: &str = "/api/auth/cookie/login";
/// The browser's refresh: the refresh token travels only in that cookie.
pub const COOKIE_REFRESH_ROUTE: &str = "/api/auth/cookie/refresh";
/// The browser's logout: ends the cookie's session and expires the cookie.
pub const COOKIE_LOGOUT_ROUTE: &str = "/api/auth/cookie/logout";
pub const VERIFY_EMAIL_ROUTE: &str = "/api/auth/verify-email";
pub const CONFIRM_EMAIL_CHANGE_ROUTE: &str = "/api/auth/confirm-email-change";
pub const FORGOT_PASSWORD_ROUTE: &str = "/api/auth/forgot-password";
pub const RESET_PASSWORD_ROUTE: &str = "/api/auth/reset-password";
/// Whether a reset link's token is still live, read without spending it.
pub const CHECK_RESET_TOKEN_ROUTE: &str = "/api/auth/reset-password/check";
pub const RESEND_VERIFICATION_ROUTE: &str = "/api/auth/resend-verification";
/// Mails a fresh link for the signed-in user's pending email change.
pub const RESEND_EMAIL_CHANGE_ROUTE: &str = "/api/auth/resend-email-change";
/// Drops the signed-in user's pending email change, killing its link.
pub const CANCEL_EMAIL_CHANGE_ROUTE: &str = "/api/auth/cancel-email-change";

// == user ==

pub const GET_USER_ROUTE: &str = "/api/user";
pub const CHANGE_PASSWORD_ROUTE: &str = "/api/user/change-password";
pub const CHANGE_USERNAME_ROUTE: &str = "/api/user/change-username";
pub const CHANGE_EMAIL_ROUTE: &str = "/api/user/change-email";
pub const DELETE_USER_ROUTE: &str = "/api/user/delete-user";
pub const SETTINGS_ROUTE: &str = "/api/user/settings";
pub const MARK_HINT_SHOWN_ROUTE: &str = "/api/user/hint";
pub const GET_MY_METRICS_ROUTE: &str = "/api/user/metrics";
/// The user's swiping and searching over the last year, and what they add,
/// skip, save and remove.
pub const ACTIVITY_ROUTE: &str = "/api/user/activity";

/// Base for the commander maybeboard; the per-card routes hang off it.
pub const COMMANDER_MAYBEBOARD_ROUTE: &str = "/api/user/commander-maybeboard";
pub const GET_COMMANDER_MAYBEBOARD_ROUTE: &str = COMMANDER_MAYBEBOARD_ROUTE;
pub const CLEAR_COMMANDER_MAYBEBOARD_ROUTE: &str = COMMANDER_MAYBEBOARD_ROUTE;

// == card ==

/// Base for card routes that interpolate an id.
pub const CARD_ROUTE: &str = "/api/card";
/// The hour's featured flavor card (unauthed).
pub const FEATURED_FLAVOR_ROUTE: &str = "/api/card/featured-flavor";
pub const SEARCH_CARDS_ROUTE: &str = "/api/card/search";
pub const SEARCH_COMMANDERS_ROUTE: &str = "/api/card/search/commanders";
pub const GET_ARTISTS_ROUTE: &str = "/api/card/artists";
pub const GET_CARD_TYPES_ROUTE: &str = "/api/card/types";
pub const GET_KEYWORDS_ROUTE: &str = "/api/card/keywords";
pub const GET_KEYWORD_REMINDERS_ROUTE: &str = "/api/card/keyword-reminders";
pub const GET_ORACLE_WORDS_ROUTE: &str = "/api/card/oracle-words";
pub const GET_CARD_ROLES_ROUTE: &str = "/api/card/roles";
pub const GET_ORACLE_TAGS_ROUTE: &str = "/api/card/oracle-tags";
/// Universes Beyond franchises offered as exclude-setting exceptions.
pub const GET_UB_FRANCHISES_ROUTE: &str = "/api/card/ub-franchises";
pub const GET_SETS_ROUTE: &str = "/api/card/sets";
pub const GET_LANGUAGES_ROUTE: &str = "/api/card/languages";
/// The card lookup: a narrow card search open to signed-out callers, limited per address.
pub const CARD_LOOKUP_ROUTE: &str = "/api/card/lookup";

// == deck ==

/// Base for deck routes; also the create and list route.
pub const DECK_ROUTE: &str = "/api/deck";
pub const CREATE_DECK_ROUTE: &str = DECK_ROUTE;
pub const GET_DECK_PROFILES_ROUTE: &str = DECK_ROUTE;
pub const GET_DECK_TAGS_ROUTE: &str = "/api/deck/tags";
/// The user's deck count and color map.
pub const PLAYSTYLE_ROUTE: &str = "/api/deck/playstyle";

// == collection ==

/// Imports a collection export.
pub const IMPORT_COLLECTION_ROUTE: &str = "/api/collection/import";
/// Imports a plain card list, one `[qty] [card name]` per line, into the collection.
pub const IMPORT_COLLECTION_LIST_ROUTE: &str = "/api/collection/import/list";
/// How many cards and printings the caller's collection holds.
pub const COLLECTION_SUMMARY_ROUTE: &str = "/api/collection/summary";
/// One page of the caller's collection; [`collection_page_route`] adds the query.
pub const COLLECTION_ROUTE: &str = "/api/collection";
/// Gives one row of the caller's collection its copies.
pub const COLLECTION_CARDS_ROUTE: &str = "/api/collection/cards";
/// How many copies of a deck's cards the caller's collection holds; [`collection_owned_route`]
/// adds the deck.
pub const COLLECTION_OWNED_ROUTE: &str = "/api/collection/owned";
/// The caller's collection as a ManaBox export.
pub const EXPORT_COLLECTION_ROUTE: &str = "/api/collection/export";

// == suggested commanders ==

/// Ranked commander suggestions; the `limit` query caps how many.
pub const COMMANDER_SUGGESTIONS_ROUTE: &str = "/api/commander/suggestions";
/// One page of the merged commander ranking over every commander a filter matches.
pub const COMMANDER_DEAL_ROUTE: &str = "/api/commander/deal";
/// POST dismisses one commander for a week; DELETE clears every dismissal.
pub const COMMANDER_DISMISSALS_ROUTE: &str = "/api/commander/suggestions/dismissals";

// == metrics ==

pub const RECORD_USAGE_ROUTE: &str = "/api/metrics/usage";
pub const RECORD_ANONYMOUS_EVENT_ROUTE: &str = "/api/metrics/anonymous";
/// One card search run signed out, on zwipe.net: no body, no account, counted into the public
/// searches total and nothing else.
pub const RECORD_ANONYMOUS_SEARCH_ROUTE: &str = "/api/metrics/anonymous/search";
pub const RECORD_CRASH_ROUTE: &str = "/api/metrics/crash";
pub const PUBLIC_METRICS_ROUTE: &str = "/api/marketing/stats";

// == misc ==

pub const MIN_CLIENT_VERSION_ROUTE: &str = "/api/client/min-version";
pub const CHANGELOG_ROUTE: &str = "/api/changelog";

// == paths carrying an id ==

#[must_use]
pub fn card_route(scryfall_data_id: Uuid) -> String {
    format!("{CARD_ROUTE}/{scryfall_data_id}")
}

#[must_use]
pub fn printings_route(oracle_id: Uuid) -> String {
    format!("{CARD_ROUTE}/{oracle_id}/printings")
}

/// Every card whose name, or front face's name, folds to `slug`.
#[must_use]
pub fn named_card_route(slug: &CardSlug) -> String {
    format!("{CARD_ROUTE}/named/{slug}")
}

#[must_use]
pub fn card_stats_route(oracle_id: Uuid) -> String {
    format!("{CARD_ROUTE}/{oracle_id}/stats")
}

#[must_use]
pub fn oracle_tag_examples_route(slug: &OracleTagSlug) -> String {
    format!("{CARD_ROUTE}/oracle-tag/{slug}/examples")
}

#[must_use]
pub fn deck_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}")
}

#[must_use]
pub fn deck_tokens_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/tokens")
}

#[must_use]
pub fn deck_profile_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/profile/{deck_id}")
}

#[must_use]
pub fn update_deck_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}")
}

#[must_use]
pub fn delete_deck_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}")
}

#[must_use]
pub fn clone_deck_route(source_deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{source_deck_id}/clone")
}

#[must_use]
pub fn share_deck_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/share")
}

/// The page of the caller's collection after the cursor `after` (from the start without one),
/// `limit` rows long, of the rows whose card names hold `name` (every row when it is empty):
/// [`COLLECTION_OWNED_ROUTE`]'s query for the deck `deck_id`, without the `?`.
#[must_use]
pub fn collection_owned_query(deck_id: Uuid) -> String {
    format!("deck_id={deck_id}")
}

/// [`COLLECTION_OWNED_ROUTE`] for the deck `deck_id`, query and all, as a test or a log names it.
/// A client sends the query apart ([`collection_owned_query`]), since a path's `?` is encoded.
#[must_use]
pub fn collection_owned_route(deck_id: Uuid) -> String {
    format!(
        "{COLLECTION_OWNED_ROUTE}?{}",
        collection_owned_query(deck_id)
    )
}

/// [`COLLECTION_ROUTE`] with its query, the search percent-encoded.
#[must_use]
pub fn collection_page_route(
    name: &CollectionSearch,
    after: Option<&CollectionCursor>,
    limit: CollectionPageSize,
) -> String {
    format!(
        "{COLLECTION_ROUTE}?{}",
        collection_page_query(name, after, limit)
    )
}

/// [`collection_page_route`]'s query, without the `?`, for an endpoint that sends its query
/// apart from its path.
#[must_use]
pub fn collection_page_query(
    name: &CollectionSearch,
    after: Option<&CollectionCursor>,
    limit: CollectionPageSize,
) -> String {
    let mut parts = Vec::new();
    if !name.is_empty() {
        parts.push(format!("name={}", encode_segment(name.as_str())));
    }
    if let Some(after) = after {
        parts.push(format!("after={}", after.as_str()));
    }
    parts.push(format!("limit={}", limit.get()));
    parts.join("&")
}

/// The printings of the card `oracle_id` that the caller's collection holds.
#[must_use]
pub fn collection_printings_route(oracle_id: Uuid) -> String {
    format!("/api/collection/printings/{oracle_id}")
}

#[must_use]
pub fn shared_deck_route(token: Uuid) -> String {
    format!("/api/share/deck/{token}")
}

/// A shared deck's preview image: the PNG its link unfurls with.
#[must_use]
pub fn shared_deck_preview_route(token: Uuid) -> String {
    format!("/api/share/deck/{token}/preview.png")
}

/// The preview image's layout version. Bump it whenever the drawing
/// changes, along with `PREVIEW_LAYOUT` in zite's Pages Function: link
/// unfurlers cache the image by URL, so a new layout needs a new `v`.
pub const SHARE_PREVIEW_LAYOUT: u32 = 5;

/// The `v` a preview URL carries for a deck last updated at `updated_at`
/// (unix seconds): the layout version and the update, `2-1794023263`. zerver
/// caches the image a year only under this exact value.
#[must_use]
pub fn shared_deck_preview_version(updated_at: i64) -> String {
    format!("{SHARE_PREVIEW_LAYOUT}-{updated_at}")
}

#[must_use]
pub fn clear_deck_suppressions_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/suppressions")
}

#[must_use]
pub fn skip_deck_card_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/suppressions")
}

#[must_use]
pub fn unskip_deck_card_route(deck_id: Uuid, oracle_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/suppressions/{oracle_id}")
}

#[must_use]
pub fn add_commander_maybeboard_card_route(oracle_id: Uuid) -> String {
    format!("{COMMANDER_MAYBEBOARD_ROUTE}/{oracle_id}")
}

#[must_use]
pub fn remove_commander_maybeboard_card_route(oracle_id: Uuid) -> String {
    format!("{COMMANDER_MAYBEBOARD_ROUTE}/{oracle_id}")
}

#[must_use]
pub fn import_archidekt_deck_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/import/archidekt")
}

#[must_use]
pub fn undismiss_commander_route(oracle_id: Uuid) -> String {
    format!("{COMMANDER_DISMISSALS_ROUTE}/{oracle_id}")
}

#[must_use]
pub fn search_deck_cards_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/card/search")
}

#[must_use]
pub fn create_deck_card_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/card")
}

#[must_use]
pub fn update_deck_card_route(deck_id: Uuid, scryfall_data_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/card/{scryfall_data_id}")
}

#[must_use]
pub fn delete_deck_card_route(deck_id: Uuid, scryfall_data_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/card/{scryfall_data_id}")
}

#[must_use]
pub fn import_deck_cards_route(deck_id: Uuid) -> String {
    format!("{DECK_ROUTE}/{deck_id}/card/import")
}

/// Every fixed API route: the method that reaches it, and whether it needs a
/// bearer token.
///
/// Derived from the `Endpoint` impls, which is what the clients call, so this
/// is the contract stated as data. `zerver`'s routing test walks it and
/// asserts each entry behaves the way the contract says, because `routes.rs`
/// builds its tree from nested literals and would otherwise agree with these
/// constants only by coincidence.
///
/// The auth flag is what makes that test sharp. A path parameter shadows any
/// unmatched sibling segment (`/api/card/{id}` catches `/api/card/anything`),
/// so "did this 404" cannot tell a missing route from a shadowed one. Knowing
/// a route should answer 401 without a token can.
///
/// Fixed paths only. The id-carrying routes are functions, so the test builds
/// those itself. Health routes are absent: they have no `Endpoint`.
pub const FIXED_ROUTES: &[(Method, &str, bool)] = &[
    (Method::Post, CARD_LOOKUP_ROUTE, false),
    (Method::Get, CHANGELOG_ROUTE, false),
    (Method::Patch, CHANGE_EMAIL_ROUTE, true),
    (Method::Patch, CHANGE_PASSWORD_ROUTE, true),
    (Method::Patch, CHANGE_USERNAME_ROUTE, true),
    (Method::Delete, CLEAR_COMMANDER_MAYBEBOARD_ROUTE, true),
    (Method::Get, COLLECTION_SUMMARY_ROUTE, true),
    (Method::Get, COLLECTION_ROUTE, true),
    (Method::Put, COLLECTION_CARDS_ROUTE, true),
    (Method::Get, EXPORT_COLLECTION_ROUTE, true),
    (Method::Post, COMMANDER_DISMISSALS_ROUTE, true),
    (Method::Delete, COMMANDER_DISMISSALS_ROUTE, true),
    (Method::Get, COMMANDER_SUGGESTIONS_ROUTE, true),
    (Method::Post, COMMANDER_DEAL_ROUTE, true),
    (Method::Post, CONFIRM_EMAIL_CHANGE_ROUTE, false),
    (Method::Post, CREATE_DECK_ROUTE, true),
    (Method::Delete, DELETE_USER_ROUTE, true),
    (Method::Get, FEATURED_FLAVOR_ROUTE, false),
    (Method::Post, FORGOT_PASSWORD_ROUTE, false),
    (Method::Get, GET_ARTISTS_ROUTE, false),
    (Method::Get, GET_CARD_ROLES_ROUTE, false),
    (Method::Get, GET_CARD_TYPES_ROUTE, false),
    (Method::Get, GET_COMMANDER_MAYBEBOARD_ROUTE, true),
    (Method::Get, GET_DECK_PROFILES_ROUTE, true),
    (Method::Get, GET_DECK_TAGS_ROUTE, true),
    (Method::Get, GET_KEYWORDS_ROUTE, false),
    (Method::Get, GET_KEYWORD_REMINDERS_ROUTE, false),
    (Method::Get, GET_LANGUAGES_ROUTE, false),
    (Method::Get, GET_ORACLE_TAGS_ROUTE, false),
    (Method::Get, GET_ORACLE_WORDS_ROUTE, false),
    (Method::Get, GET_SETS_ROUTE, false),
    (Method::Get, GET_UB_FRANCHISES_ROUTE, false),
    (Method::Get, GET_USER_ROUTE, true),
    (Method::Post, LOGIN_ROUTE, false),
    (Method::Post, LOGOUT_ROUTE, true),
    (Method::Patch, MARK_HINT_SHOWN_ROUTE, true),
    (Method::Get, MIN_CLIENT_VERSION_ROUTE, false),
    (Method::Get, PLAYSTYLE_ROUTE, true),
    (Method::Get, ACTIVITY_ROUTE, true),
    (Method::Get, SETTINGS_ROUTE, true),
    (Method::Patch, SETTINGS_ROUTE, true),
    (Method::Get, PUBLIC_METRICS_ROUTE, false),
    (Method::Post, RECORD_ANONYMOUS_EVENT_ROUTE, false),
    (Method::Post, RECORD_ANONYMOUS_SEARCH_ROUTE, false),
    (Method::Post, RECORD_CRASH_ROUTE, false),
    (Method::Post, RECORD_USAGE_ROUTE, true),
    (Method::Post, REFRESH_SESSION_ROUTE, false),
    (Method::Post, REGISTER_ROUTE, false),
    (Method::Post, RESEND_VERIFICATION_ROUTE, true),
    (Method::Post, RESEND_EMAIL_CHANGE_ROUTE, true),
    (Method::Post, CANCEL_EMAIL_CHANGE_ROUTE, true),
    (Method::Post, RESET_PASSWORD_ROUTE, false),
    (Method::Post, CHECK_RESET_TOKEN_ROUTE, false),
    (Method::Post, SEARCH_CARDS_ROUTE, true),
    (Method::Post, SEARCH_COMMANDERS_ROUTE, true),
    (Method::Post, VERIFY_EMAIL_ROUTE, false),
    (Method::Post, COOKIE_LOGIN_ROUTE, false),
    // Answers without a token too: the cookie alone names the session.
    (Method::Post, COOKIE_LOGOUT_ROUTE, false),
    (Method::Post, COOKIE_REFRESH_ROUTE, false),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The id-carrying paths, pinned to their exact shape. These are the
    /// server's registered routes; a shipped client calls whatever is here.
    #[test]
    fn id_paths_render_exactly() {
        let a = Uuid::nil();
        let b = Uuid::from_u128(1);
        let (sa, sb) = (a.to_string(), b.to_string());

        assert_eq!(card_route(a), format!("/api/card/{sa}"));
        assert_eq!(printings_route(a), format!("/api/card/{sa}/printings"));
        let name: CardSlug = "fire-ice".parse().unwrap();
        assert_eq!(named_card_route(&name), "/api/card/named/fire-ice");
        let every = CollectionSearch::default();
        let page = CollectionPageSize::default();
        assert_eq!(
            collection_page_route(&every, None, page),
            "/api/collection?limit=50"
        );
        let search = CollectionSearch::new("Lim-Dûl's & co").unwrap();
        let after = CollectionCursor::new("0a1b").unwrap();
        assert_eq!(
            collection_page_route(&search, Some(&after), page),
            "/api/collection?name=Lim-D%C3%BBl%27s%20%26%20co&after=0a1b&limit=50"
        );
        assert_eq!(card_stats_route(a), format!("/api/card/{sa}/stats"));
        assert_eq!(
            collection_owned_route(b),
            format!("/api/collection/owned?deck_id={sb}")
        );
        let slug: OracleTagSlug = "spot-removal".parse().unwrap();
        assert_eq!(
            oracle_tag_examples_route(&slug),
            "/api/card/oracle-tag/spot-removal/examples"
        );
        assert_eq!(deck_route(a), format!("/api/deck/{sa}"));
        assert_eq!(deck_tokens_route(a), format!("/api/deck/{sa}/tokens"));
        assert_eq!(deck_profile_route(a), format!("/api/deck/profile/{sa}"));
        assert_eq!(update_deck_route(a), format!("/api/deck/{sa}"));
        assert_eq!(delete_deck_route(a), format!("/api/deck/{sa}"));
        assert_eq!(clone_deck_route(a), format!("/api/deck/{sa}/clone"));
        assert_eq!(share_deck_route(a), format!("/api/deck/{sa}/share"));
        assert_eq!(shared_deck_route(a), format!("/api/share/deck/{sa}"));
        assert_eq!(
            shared_deck_preview_route(a),
            format!("/api/share/deck/{sa}/preview.png")
        );
        assert_eq!(
            shared_deck_preview_version(1_794_023_263),
            format!("{SHARE_PREVIEW_LAYOUT}-1794023263")
        );
        assert_eq!(
            clear_deck_suppressions_route(a),
            format!("/api/deck/{sa}/suppressions")
        );
        assert_eq!(
            skip_deck_card_route(a),
            format!("/api/deck/{sa}/suppressions")
        );
        assert_eq!(
            unskip_deck_card_route(a, b),
            format!("/api/deck/{sa}/suppressions/{sb}")
        );
        assert_eq!(
            add_commander_maybeboard_card_route(a),
            format!("/api/user/commander-maybeboard/{sa}")
        );
        assert_eq!(
            remove_commander_maybeboard_card_route(a),
            format!("/api/user/commander-maybeboard/{sa}")
        );
        assert_eq!(
            import_archidekt_deck_route(a),
            format!("/api/deck/{sa}/import/archidekt")
        );
        assert_eq!(
            undismiss_commander_route(a),
            format!("/api/commander/suggestions/dismissals/{sa}")
        );
        assert_eq!(
            search_deck_cards_route(a),
            format!("/api/deck/{sa}/card/search")
        );
        assert_eq!(create_deck_card_route(a), format!("/api/deck/{sa}/card"));
        assert_eq!(
            update_deck_card_route(a, b),
            format!("/api/deck/{sa}/card/{sb}")
        );
        assert_eq!(
            delete_deck_card_route(a, b),
            format!("/api/deck/{sa}/card/{sb}")
        );
        assert_eq!(
            import_deck_cards_route(a),
            format!("/api/deck/{sa}/card/import")
        );
    }

    /// Every path is absolute, so `format!("{base}{path}")` and
    /// `Url::set_path` agree.
    #[test]
    fn every_fixed_path_starts_with_a_slash() {
        for (_, path, _) in FIXED_ROUTES {
            assert!(path.starts_with('/'), "{path} is not absolute");
        }
        for path in [HEALTH_ROUTE, SERVER_HEALTH_ROUTE, DATABASE_HEALTH_ROUTE] {
            assert!(path.starts_with('/'), "{path} is not absolute");
        }
    }

    /// The table is hand-extended alongside the consts, so this catches the
    /// cheapest way to get it wrong: naming the same route twice.
    #[test]
    fn the_route_table_has_no_duplicate_pairs() {
        let mut seen: Vec<(Method, &str)> = Vec::new();
        for (method, path, _) in FIXED_ROUTES {
            let pair = (*method, *path);
            assert!(!seen.contains(&pair), "{method:?} {path} is listed twice");
            seen.push(pair);
        }
    }
}
