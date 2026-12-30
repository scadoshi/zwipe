//! Card data and Scryfall sync repository implementation.

pub mod card_profile;
pub mod error;
pub mod helpers;
pub mod models;
pub mod oracle_tag;
mod printing_removal;

use std::collections::HashMap;

use anyhow::Context;
use chrono::Utc;
use sqlx::query_builder::Separated;
use sqlx::types::Json;
use sqlx::{Postgres, QueryBuilder, Row, query, query_as, query_scalar};
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::card_profile::CardProfile;
use zwipe_core::domain::card::oracle_tag::OracleTag;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::scryfall_data::prices::Prices;
use zwipe_core::domain::card::search_card::card_filter;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::card_sort_key::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::criteria::{
    CardCriteria, PLAYABLE_LAYOUTS,
};
use zwipe_core::domain::card::search_card::card_filter::sort_direction::SortDirection;
use zwipe_core::domain::card::set_catalog::CatalogSet;
use zwipe_core::domain::card::slug::CardSlug;
use zwipe_core::domain::deck::Format;
use zwipe_core::domain::deck::requests::import_deck_cards;
use zwipe_core::domain::deck::tag_profile::{PROFILE_EXCLUDED_TAG_PREFIX, PROFILE_TAG_LIMIT};
use zwipe_core::http::contracts::card::UniversesBeyond;

use crate::domain::card::models::cheapest_printing::CheapestPrinting;
use crate::domain::card::models::helpers::SleeveCardProfile;
use crate::domain::card::models::keyword_catalog::printed_keyword;
use crate::domain::card::models::printing_removal::{
    Printing, References, RemovalCounts, RemovalPlan, Survivors,
};
use crate::domain::card::models::scryfall_pull::{CatalogCounts, ScryfallLoad};
use crate::domain::card::models::search_card::error::SearchCardsError;
use crate::domain::card::models::set_sync::SetSyncCounts;
use crate::domain::card::models::zervice_metrics::ZerviceMetrics;
use crate::domain::card::models::zervice_step::{StepOutcome, StepRecord};
use crate::domain::card::ports::{CardRepository, DeckServeContext};
use crate::domain::card::requests::catalog_read::CatalogReadError;
use crate::domain::card::requests::create_card::CreateCardError;
use crate::domain::card::requests::get_card::GetCardError;
use crate::domain::card::requests::get_card_profile::GetCardProfileError;
use crate::domain::card::requests::get_scryfall_data::{
    GetScryfallData, GetScryfallDataError, ScryfallDataIds, SearchScryfallDataError,
};
use crate::domain::card::services::universes_beyond_setting;
use crate::domain::deck::models::deck::commander_deal::{CommanderDeal, DealSignal};
use crate::domain::deck::models::deck::commander_suggestions::{
    CommanderSuggestionsError, DeckTagProfile, MAX_PER_COLOR_IDENTITY, ScoredCommander,
};
use crate::domain::deck::models::deck_card::import_deck_cards::Accents;
use crate::inbound::external::scryfall::sets::ScryfallSet;
use crate::outbound::sqlx::card::card_profile::DatabaseCardProfile;
use crate::outbound::sqlx::card::helpers::commander_scoring::SCORE_COMMANDER_SUGGESTIONS_SQL;
use crate::outbound::sqlx::card::helpers::oracle_tag_groups::{self, RoleMembershipBinds};
use crate::outbound::sqlx::card::helpers::rebuild_guard::{self, Column};
use crate::outbound::sqlx::card::helpers::scryfall_loads;
use crate::outbound::sqlx::card::helpers::upsert_card::{
    BatchDeltaUpsertWithTx, BatchUpsertWithTx, SingleUpsertWithTx,
};
use crate::outbound::sqlx::card::models::{DatabaseCheapestPrinting, DatabaseScryfallData};
use crate::outbound::sqlx::card::oracle_tag::DatabaseOracleTag;
use crate::outbound::sqlx::postgres::Postgres as MyPostgres;

/// Hard ceiling on rows returned by a single card search.
///
/// `CardQuery::limit` arrives from untrusted request JSON; without a cap a
/// client could ask for an arbitrarily large page and force the DB to
/// materialize and serialize it. The frontend default is 25; 250 is generous
/// headroom. Note `CardQuery` is also used for *client-side* in-memory
/// filtering with much larger limits, but that path never reaches this query.
const MAX_SEARCH_LIMIT: u32 = 250;

/// A request offset as the `INTEGER` Postgres binds, capped at `i32::MAX`.
///
/// A plain cast would wrap a larger value negative, and Postgres rejects a
/// negative OFFSET; capped, it only pages past the end.
fn clamped_offset(offset: u32) -> i32 {
    i32::try_from(offset).unwrap_or(i32::MAX)
}

/// The LIMIT and OFFSETs of a wildcard page's two slices.
#[derive(Debug, PartialEq, Eq)]
struct WildcardWindow {
    /// Rows the band slice takes.
    band_limit: i64,
    /// Rows the band slice skips.
    band_offset: i64,
    /// Rows the deep slice skips.
    deep_offset: i64,
}

impl WildcardWindow {
    /// The window for a request's limit and offset.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "limit <= MAX_SEARCH_LIMIT and offset <= i32::MAX keep every product far inside i64"
    )]
    fn new(limit: u32, offset: u32) -> Self {
        let limit = i64::from(limit.min(MAX_SEARCH_LIMIT));
        let band_limit = (limit - WILDCARD_SLOTS).max(1);
        let page_index = i64::from(clamped_offset(offset)) / limit.max(1);
        Self {
            band_limit,
            band_offset: page_index * band_limit,
            deep_offset: page_index * WILDCARD_SLOTS,
        }
    }
}

// Default-synergy-ordering dials.
// `BAND_SIZE = 1` gives plain score ordering.

/// Band size for the default-ordering shuffle: cards ranked by score are cut
/// into hands of this many, bands served in strict order, position within a
/// band purely the (card, deck, day) hash.
/// 25 matches the client page size, so each page is exactly one shuffled
/// hand; cast-level variety per deck per day without a band-2 card ever
/// leading band 1. 1 = pure score ordering (no shuffle).
const BAND_SIZE: i64 = 25;

/// Weight of the oracle-tag correlation term: a fixed lift for cards
/// whose `card_profiles.oracle_tags` overlap the deck's selected otags. Units
/// are synergy-score points (scores span roughly -0.6..1.0), sized to float a
/// strategy-relevant card up a band or so without swamping commander synergy.
/// The term only applies when the deck has selected otags; `0.0` disables it
/// exactly (the revert lever), and an empty otag set is a no-op regardless.
const W_ORACLE_TAG: f64 = 0.20;

/// Weight of the MVP steering term (deck-MVPs phase 3): a flat lift for cards
/// whose `card_profiles.card_roles` overlap the roles of the deck's mainboard
/// MVPs. Units are synergy-score points (scores span roughly -0.6..1.0). Sized
/// below `W_ORACLE_TAG` because a deck's three MVPs can share one role and
/// would otherwise lift that whole role above commander synergy. Flat, not a
/// per-role tally: matching two MVP roles is not twice the endorsement, and a
/// tally spikes hard when all three MVPs are the same kind of card. The term
/// is dormant when the deck has no MVPs, and `0.0` disables it exactly (the
/// revert lever).
const W_STEER: f64 = 0.12;

/// Weight of what the deck is short on: a card takes the strongest pull (0..1) among its roles
/// and, for a land, the land count, times this. A deck at 60 of 100 cards with no ramp is 6 cards
/// and 0.6 short on it, a lift of 0.3, above `W_ORACLE_TAG`. With no wipes it is 0.6 short too, but
/// by 2 cards, a lift of about 0.03.
/// The strongest one rather than the sum, so a card filling two gaps doesn't jump the pile. The term
/// is dormant when the deck is on pace, and `0.0` disables it exactly.
const W_SHORT: f64 = 0.5;

/// Weight of the user's own swipes in the deck today: a card takes the average lean across its
/// roles, times this. Leans seldom pass 0.4 either way, so the term stays within about 0.08,
/// under `W_STEER`. A card filling a gap in the deck is never lowered by it. The term is dormant
/// with no swipes today, and `0.0` disables it exactly.
const W_LEAN: f64 = 0.2;

/// Base score for cards absent from the commander's synergy map, 0.5 below the
/// floor its scoreless entries get (-10, see `SynergyPayload::into_scores`). At
/// zero dials this exactly matches plain `NULLS LAST` ordering. The lifts can
/// carry an unscored card past that floor, so one that fits the deck can rank
/// above a scoreless entry with no lift. All of them together add less than 1.5,
/// so it never reaches a card with a synergy score of its own.
const UNSCORED_ANCHOR: f64 = -10.5;

// Wildcard slot dials.

/// Wildcard slots per page: positions reserved for cards drawn from beyond
/// the reachable horizon (rank > `DEEP_POOL_FLOOR`), least-shown first, so the
/// deep pool accrues impressions at all. 0 reverts to pure band serving.
const WILDCARD_SLOTS: i64 = 1;

/// The reachable horizon: mirrors the client add-stack hard cap (zwiper
/// `MAX_CARDS_IN_STACK`, `action_history.rs`, which zerver can't import). Cards
/// ranked past this are structurally unreachable by band pagination within a
/// session, so no signal can ever accrue for them without the wildcard probe.
const DEEP_POOL_FLOOR: i64 = 500;

/// 0-based in-page index where a wildcard lands: deep enough not to lead the
/// hand, early enough to be reliably seen before the page is exhausted.
const WILDCARD_POSITION: usize = 17;

/// Days a left swipe keeps a card out of the deck's swipe pile. Skipping it
/// again restarts the clock (the insert refreshes `suppressed_at`).
const SKIP_TTL_DAYS: i32 = 7;

/// Days a deliberate removal keeps a card out of the pile: longer than a
/// skip, since taking a card out of the deck is the stronger "doesn't fit".
pub(crate) const REMOVAL_TTL_DAYS: i32 = 30;

// Related-card tiers: cards outside the synergy payload are ranked above
// UNSCORED_ANCHOR by how well their otags cover the deck's tag profile
// (tier 2), then by overall popularity (tier 3). W_NEIGHBOR + W_POPULAR stays
// under the 0.5 gap between UNSCORED_ANCHOR and the payload's scoreless floor
// (-10.0), so these two tiers alone never lift a related card over a payload
// card. The lifts for otags, MVP roles, shortfalls and leans apply to both kinds
// of card, and with them a related card can pass a scoreless payload card.

/// Lift for a card covering the whole deck tag profile (coverage is 0..1).
const W_NEIGHBOR: f64 = 0.4;

/// Lift for the most popular card overall, fading with Scryfall's rank.
const W_POPULAR: f64 = 0.05;

/// The serve-time deck tag profile that ranks related cards keeps its
/// strongest this-many tags.
const SERVE_PROFILE_TAG_LIMIT: i64 = 40;

// == suggested commanders ==

/// Weight of the color term in a commander suggestion's score: the best
/// Jaccard match (0..1) of the candidate's color identity against the color
/// identities of the user's decks, times this. Tag overlap is a sum
/// of products of two profiles that each sum to 1, so it lands well under 1
/// and this keeps colors a tiebreak rather than the ranking.
const W_COLOR_AFFINITY: f64 = 0.15;

/// Shared tags a suggestion carries as its reasons.
const SUGGESTION_TAG_LIMIT: i64 = 5;

/// Days a dismissal keeps a commander out of the suggestions. Dismissing it
/// again restarts the clock.
const DISMISSAL_TTL_DAYS: i32 = 7;

/// Weight of a deal candidate's best match to a commander the user saved (that commander's tag
/// overlap plus the color term, on the deck term's scale): half a built deck's, since a save shows
/// interest and a deck shows play.
const W_SAVED: f64 = 0.5;

/// Weight of a deal candidate's popularity prior (0..1): lean, so the user's decks and saves decide
/// wherever they reach and popularity orders only what they leave even.
const W_POPULARITY: f64 = 0.1;

/// The Jaccard match of two `text[]` color identities, `a` and `b`, as a SQL expression: shared
/// colors over all of them; colorless against colorless is 1, colorless against colored 0.
fn jaccard_sql(a: &str, b: &str) -> String {
    format!(
        "CASE WHEN cardinality({a}) = 0 AND cardinality({b}) = 0 THEN 1.0::float8 \
         WHEN cardinality({a}) = 0 OR cardinality({b}) = 0 THEN 0.0::float8 \
         ELSE (SELECT count(*) FROM unnest({a}) x WHERE x = ANY({b}))::float8 \
         / (SELECT count(DISTINCT x) FROM unnest({a} || {b}) x)::float8 END"
    )
}

/// The deal statement for `deal` against `signal`, `commander` holding only the format's commander
/// rules. The candidates are the card search's own WHERE (`push_criteria_conditions`) over the
/// filter and those rules; the scoring is the suggestions statement's, plus the saved-commander
/// and popularity terms. See [`CardRepository::score_commander_deal`] for the ranking.
///
/// Each color match is worked out once per distinct color identity among the candidates, not
/// once per candidate. The per-user terms are materialized: inlined, the planner reruns them for
/// every candidate row.
fn commander_deal_query(
    deal: &CommanderDeal,
    signal: &DealSignal,
    commander: &CardCriteria,
) -> QueryBuilder<Postgres> {
    let mut qb = deal_candidates(deal, signal, commander);
    push_deal_ranking(&mut qb, deal);
    qb
}

/// The deal statement's opening CTEs, through `candidates`: the user's decks and saved
/// commanders, the popularity scale, and every commander the filter and `commander`'s rules let
/// through, less tokens, `signal.exclude` and the user's live dismissals. A sorted deal also leaves
/// out the cards the card search drops for that sort, and carries each candidate's sort key and
/// name. A sort on what differs between printings reads the one the deal shows, as the search does,
/// and with a Set picked leaves no card out for having no price. The `candidates` CTE is left open
/// for [`push_deal_ranking`] to close.
fn deal_candidates(
    deal: &CommanderDeal,
    signal: &DealSignal,
    commander: &CardCriteria,
) -> QueryBuilder<Postgres> {
    let sort_key = deal.sort().map(|(key, _)| key);
    let shown = deal_shown_sort(deal);
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(
        "WITH decks AS (
             SELECT d.ord,
                    ARRAY(SELECT jsonb_array_elements_text(d.value->'colors')) AS colors,
                    COALESCE(d.value->'profile', '{}'::jsonb) AS profile
             FROM jsonb_array_elements(",
    );
    qb.push_bind(signal.decks.clone());
    qb.push(
        "::jsonb) WITH ORDINALITY d(value, ord)
         ),
         deck_tags AS MATERIALIZED (
             SELECT d.ord, k.key, k.value::float8 AS w
             FROM decks d, jsonb_each_text(d.profile) k
             WHERE jsonb_typeof(d.profile) = 'object'
         ),
         saved AS (
             SELECT lc.oracle_id AS saved_id, COALESCE(lc.color_identity, '{}') AS colors,
                    sp.profile
             FROM latest_cards lc
             LEFT JOIN commander_tag_profiles sp ON sp.oracle_id = lc.oracle_id
             WHERE lc.oracle_id = ANY(",
    );
    qb.push_bind(signal.maybeboard.clone());
    qb.push(
        "::uuid[])
         ),
         saved_tags AS MATERIALIZED (
             SELECT s.saved_id, k.key, k.value::float8 AS w
             FROM saved s, jsonb_each_text(s.profile) k
             WHERE jsonb_typeof(s.profile) = 'object'
         ),
         popularity_scale AS (
             SELECT (SELECT ln(1 + max(decks))::float8 FROM commander_popularity) AS decks,
                    (SELECT max(edhrec_rank)::float8 FROM latest_cards) AS rank
         ),
         candidates AS (
             SELECT latest_cards.oracle_id,
                    COALESCE(latest_cards.color_identity, '{}') AS color_identity,
                    ctp.ctp_profile AS profile,
                    CASE
                        WHEN pop.pop_decks IS NOT NULL AND ps.decks > 0
                            THEN ln(1 + pop.pop_decks)::float8 / ps.decks
                        WHEN latest_cards.edhrec_rank IS NOT NULL AND ps.rank > 0
                            THEN 1 - latest_cards.edhrec_rank::float8 / ps.rank
                        ELSE 0
                    END AS popularity",
    );
    // A sorted deal carries each candidate's sort key and name, which order its page.
    if let Some(key) = sort_key {
        qb.push(format!(
            ", {} AS sort_key, latest_cards.name AS sort_name",
            if shown.is_some() {
                "shown.sort_value"
            } else {
                sort_column(key)
            }
        ));
    }
    qb.push(
        "
             FROM latest_cards
             JOIN card_profiles ON latest_cards.id = card_profiles.scryfall_data_id
             LEFT JOIN (SELECT oracle_id AS ctp_oracle_id, profile AS ctp_profile
                        FROM commander_tag_profiles) ctp
                 ON ctp.ctp_oracle_id = latest_cards.oracle_id
             ",
    );
    qb.push(POPULARITY_JOIN);
    if let Some(shown) = shown {
        shown.push_join(&mut qb);
    }
    qb.push(
        "
             CROSS JOIN popularity_scale ps
             WHERE ",
    );
    {
        let mut sep: Separated<'_, Postgres, &'static str> = qb.separated(" AND ");
        sep.push("TRUE");
        if let Some(filter) = &deal.filter {
            push_criteria_conditions(&mut sep, filter.criteria());
        }
        push_criteria_conditions(&mut sep, commander);
        if let Some(condition) = sort_condition(sort_key, shown) {
            sep.push(condition);
        }
        push_deal_exclusions(&mut sep, signal);
    }
    qb
}

/// Pushes what keeps a card out of the deal whatever its filter: a layout or a missing oracle id no
/// commander has, `signal.exclude`, the user's live dismissals and the Universes Beyond setting.
fn push_deal_exclusions(sep: &mut Separated<'_, Postgres, &'static str>, signal: &DealSignal) {
    sep.push(COMMANDER_CANDIDATE_LAYOUT);
    sep.push("latest_cards.oracle_id IS NOT NULL");
    sep.push("NOT (latest_cards.oracle_id = ANY(");
    sep.push_bind_unseparated(signal.exclude.clone());
    sep.push_unseparated("::uuid[]))");
    sep.push("NOT EXISTS (SELECT 1 FROM user_commander_dismissals dis WHERE dis.user_id = ");
    sep.push_bind_unseparated(signal.user_id);
    sep.push_unseparated(
        " AND dis.oracle_id = latest_cards.oracle_id \
         AND dis.dismissed_at > now() - make_interval(days => ",
    );
    sep.push_bind_unseparated(DISMISSAL_TTL_DAYS);
    sep.push_unseparated("))");
    if let Some(exceptions) = &signal.universes_beyond_exceptions {
        push_universes_beyond_condition(sep, "latest_cards.", exceptions.clone());
    }
}

/// Universes Beyond setting: serve a card only when its pick is in-universe (the view's pick
/// preference makes that a card-level truth: an OOU pick means no in-universe printing exists) or
/// it has a printing in a whitelisted franchise, `exception_set_names`. An empty whitelist overlaps
/// nothing and the OR term is inert. `table` qualifies the `latest_cards` columns (`latest_cards.`)
/// where a join could make them ambiguous, or is empty.
fn push_universes_beyond_condition(
    sep: &mut Separated<'_, Postgres, &'static str>,
    table: &str,
    exception_set_names: Vec<String>,
) {
    let ub_codes: Vec<String> =
        zwipe_core::domain::card::models::scryfall_data::universe::all_set_codes()
            .map(str::to_string)
            .collect();
    sep.push(format!(
        "(NOT (COALESCE({table}security_stamp, '') = 'triangle' OR {table}set = ANY("
    ));
    sep.push_bind_unseparated(ub_codes);
    sep.push_unseparated(format!(")) OR {table}printing_set_names && "));
    sep.push_bind_unseparated(exception_set_names);
    sep.push_unseparated(")");
}

/// The deal statement's CTEs after `candidates`: each candidate's tags, its best deck and the
/// tags it shares with that deck, and the color and saved-commander matches, then
/// [`push_deal_order`] for the score and the page.
fn push_deal_ranking(qb: &mut QueryBuilder<Postgres>, deal: &CommanderDeal) {
    qb.push(format!(
        "
         ),
         candidate_tags AS MATERIALIZED (
             SELECT c.oracle_id, t.key, t.value::float8 AS w
             FROM candidates c, jsonb_each_text(c.profile) t
             WHERE jsonb_typeof(c.profile) = 'object'
         ),
         overlap AS (
             SELECT ct.oracle_id, dt.ord AS deck, ct.key AS oracle_tag, dt.w * ct.w AS w
             FROM candidate_tags ct
             JOIN deck_tags dt ON dt.key = ct.key
         ),
         deck_tag_score AS (
             SELECT oracle_id, deck, sum(w) AS s FROM overlap GROUP BY oracle_id, deck
         ),
         best_deck AS MATERIALIZED (
             SELECT DISTINCT ON (oracle_id) oracle_id, deck, s
             FROM deck_tag_score
             ORDER BY oracle_id, s DESC, deck
         ),
         identities AS MATERIALIZED (
             SELECT DISTINCT color_identity FROM candidates
         ),
         color_score AS MATERIALIZED (
             SELECT i.color_identity, max({deck_colors}) AS s
             FROM identities i CROSS JOIN decks d
             GROUP BY i.color_identity
         ),
         saved_colors AS MATERIALIZED (
             SELECT i.color_identity, s.saved_id, {saved_colors} AS s
             FROM identities i CROSS JOIN saved s
         ),
         saved_overlap AS (
             SELECT ct.oracle_id, st.saved_id, sum(ct.w * st.w) AS s
             FROM candidate_tags ct
             JOIN saved_tags st ON st.key = ct.key
             GROUP BY ct.oracle_id, st.saved_id
         ),
         saved_fit AS MATERIALIZED (
             SELECT c.oracle_id, max(COALESCE(so.s, 0) + ",
        deck_colors = jaccard_sql("i.color_identity", "d.colors"),
        saved_colors = jaccard_sql("i.color_identity", "s.colors"),
    ));
    qb.push_bind(W_COLOR_AFFINITY);
    qb.push(
        " * sc.s) AS s
             FROM candidates c
             JOIN saved_colors sc ON sc.color_identity = c.color_identity
             LEFT JOIN saved_overlap so ON so.oracle_id = c.oracle_id AND so.saved_id = sc.saved_id
             WHERE sc.saved_id <> c.oracle_id
             GROUP BY c.oracle_id
         ),
         shared_tags AS MATERIALIZED (
             SELECT o.oracle_id,
                    array_agg(o.oracle_tag ORDER BY o.w DESC, o.oracle_tag) AS tags
             FROM (
                 SELECT o.oracle_id, o.oracle_tag, o.w,
                        row_number() OVER (
                            PARTITION BY o.oracle_id ORDER BY o.w DESC, o.oracle_tag
                        ) AS rn
                 FROM overlap o
                 JOIN best_deck bd ON bd.oracle_id = o.oracle_id AND bd.deck = o.deck
             ) o
             WHERE o.rn <= ",
    );
    qb.push_bind(SUGGESTION_TAG_LIMIT);
    qb.push(
        "
             GROUP BY o.oracle_id
         ),",
    );
    push_deal_order(qb, deal);
}

/// The deal statement's last CTEs and its page: each candidate's score from the terms before
/// it, the identity cap as an ordering key while `deal.caps_identities()`, then the order and
/// `deal`'s offset and limit. A sorted deal orders by its sort key instead, the identity cap
/// unused.
fn push_deal_order(qb: &mut QueryBuilder<Postgres>, deal: &CommanderDeal) {
    qb.push(
        "
         scored AS (
             SELECT c.oracle_id, c.color_identity,
                    COALESCE(bd.s, 0) + ",
    );
    qb.push_bind(W_COLOR_AFFINITY);
    qb.push(" * COALESCE(cs.s, 0) + ");
    qb.push_bind(W_SAVED);
    qb.push(" * COALESCE(sf.s, 0) + ");
    qb.push_bind(W_POPULARITY);
    qb.push(
        " * c.popularity AS score,
                    COALESCE(st.tags, '{}'::text[]) AS tags",
    );
    if deal.sort().is_some() {
        qb.push(", c.sort_key, c.sort_name");
    }
    qb.push(
        "
             FROM candidates c
             LEFT JOIN best_deck bd ON bd.oracle_id = c.oracle_id
             LEFT JOIN color_score cs ON cs.color_identity = c.color_identity
             LEFT JOIN saved_fit sf ON sf.oracle_id = c.oracle_id
             LEFT JOIN shared_tags st ON st.oracle_id = c.oracle_id
         ),
         ranked AS (
             SELECT s.*,
                    (",
    );
    qb.push_bind(deal.caps_identities());
    qb.push(
        " AND row_number() OVER (
                        PARTITION BY s.color_identity ORDER BY s.score DESC, s.oracle_id
                    ) > ",
    );
    qb.push_bind(i64::try_from(MAX_PER_COLOR_IDENTITY).unwrap_or(i64::MAX));
    qb.push(
        ") AS over_cap
             FROM scored s
         )
         SELECT oracle_id, color_identity, score, tags
         FROM ranked
         ORDER BY ",
    );
    // A sort is the order, as the card search writes it, with no identity held back.
    match deal.sort() {
        Some((key, direction)) => {
            qb.push("sort_key");
            if key == CardSortKey::BestMatch {
                qb.push(" ASC");
            } else if key != CardSortKey::Random {
                qb.push(match direction {
                    SortDirection::Ascending => " ASC",
                    SortDirection::Descending => " DESC",
                });
            }
            if matches!(key, CardSortKey::EdhrecRank | CardSortKey::BestMatch)
                || deal_shown_sort(deal).is_some_and(|shown| shown.is_in_picked_set())
            {
                qb.push(" NULLS LAST");
            }
            qb.push(", sort_name ASC, oracle_id");
        }
        None => {
            qb.push("over_cap, score DESC, oracle_id");
        }
    }
    qb.push(" OFFSET ");
    qb.push_bind(i64::from(deal.offset));
    qb.push(" LIMIT ");
    qb.push_bind(i64::from(deal.limit));
}

/// A printing's rarity as its rank, for the Rarity sort: common, uncommon, rare, mythic, bonus,
/// special, the tier order `Rarity`'s `Ord` gives the in-memory sorts, rather than the stored
/// codes' alphabetical one.
const RARITY_RANK: &str = "CASE rarity WHEN 'C' THEN 0 WHEN 'U' THEN 1 WHEN 'R' THEN 2 \
     WHEN 'M' THEN 3 WHEN 'B' THEN 4 WHEN 'S' THEN 5 END";

/// A printing's price in the currency `$key` names, in the finish it is sold in: nonfoil, or foil
/// when it has no nonfoil price, or etched when it has neither. NULL with none of the three.
macro_rules! sold_price {
    ($key:literal) => {
        concat!(
            "COALESCE(NULLIF(prices->>'",
            $key,
            "', ''), NULLIF(prices->>'",
            $key,
            "_foil', ''), NULLIF(prices->>'",
            $key,
            "_etched', ''))::NUMERIC"
        )
    };
}

/// The SQL a card search orders by for `key`, over `latest_cards`' columns.
fn sort_column(key: CardSortKey) -> &'static str {
    match key {
        CardSortKey::Name => "name",
        CardSortKey::Cmc => "cmc",
        CardSortKey::Power => POWER,
        CardSortKey::Toughness => TOUGHNESS,
        CardSortKey::Rarity => RARITY_RANK,
        CardSortKey::ReleasedAt => "released_at",
        CardSortKey::PriceUsd => sold_price!("usd"),
        CardSortKey::PriceEur => sold_price!("eur"),
        CardSortKey::PriceTix => "(prices->>'tix')::NUMERIC",
        CardSortKey::EdhrecRank => "edhrec_rank",
        CardSortKey::BestMatch => BEST_MATCH_POPULARITY,
        CardSortKey::Random => "RANDOM()",
        CardSortKey::CollectorNumber => COLLECTOR_NUMBER_LEAD,
    }
}

/// The condition a card search sorted by `key` adds, leaving out cards with no value to sort
/// on, or `None` when every card has one (or sorts last without one).
fn sort_null_filter(key: CardSortKey) -> Option<&'static str> {
    match key {
        CardSortKey::Power => Some(POWER_IS_WHOLE),
        CardSortKey::Toughness => Some(TOUGHNESS_IS_WHOLE),
        CardSortKey::PriceUsd => Some(concat!(sold_price!("usd"), " IS NOT NULL")),
        CardSortKey::PriceEur => Some(concat!(sold_price!("eur"), " IS NOT NULL")),
        CardSortKey::PriceTix => Some("prices->>'tix' IS NOT NULL AND prices->>'tix' != ''"),
        CardSortKey::Name
        | CardSortKey::Cmc
        | CardSortKey::Rarity
        | CardSortKey::ReleasedAt
        | CardSortKey::EdhrecRank
        | CardSortKey::Random
        | CardSortKey::BestMatch
        | CardSortKey::CollectorNumber => None,
    }
}

/// The value a printing `sd` is sorted on for `key`, or `None` for a key that reads the same on
/// every printing of a card, or that orders by its printings its own way.
fn printing_sort_value(key: CardSortKey) -> Option<&'static str> {
    match key {
        CardSortKey::Rarity => Some(RARITY_RANK),
        CardSortKey::ReleasedAt => Some("sd.released_at"),
        CardSortKey::PriceUsd => Some(sold_price!("usd")),
        CardSortKey::PriceEur => Some(sold_price!("eur")),
        CardSortKey::PriceTix => Some("NULLIF(sd.prices->>'tix', '')::NUMERIC"),
        CardSortKey::Name
        | CardSortKey::Cmc
        | CardSortKey::Power
        | CardSortKey::Toughness
        | CardSortKey::EdhrecRank
        | CardSortKey::Random
        | CardSortKey::BestMatch
        | CardSortKey::CollectorNumber => None,
    }
}

/// A sort that reads the printing the results show rather than `latest_cards`' own.
#[derive(Debug, Clone, Copy)]
struct ShownSort<'q> {
    /// The printing the results show.
    wanted: WantedPrinting<'q>,
    /// What the sort reads from it, one of [`printing_sort_value`]'s.
    value: &'static str,
}

impl<'q> ShownSort<'q> {
    /// The sort by `key` under `criteria`. `None` with no Set picked, or for a key that isn't one
    /// of [`printing_sort_value`]'s.
    fn new(criteria: &'q CardCriteria, key: Option<CardSortKey>) -> Option<Self> {
        let wanted = WantedPrinting {
            criteria,
            by_number: false,
        };
        let value = key.and_then(printing_sort_value)?;
        criteria
            .set_equals_any()
            .is_some()
            .then_some(Self { wanted, value })
    }

    /// Whether a Set is picked. Its cards all stay under a sort, those with no value last in
    /// either direction, and cards that tie go by name.
    fn is_in_picked_set(&self) -> bool {
        self.wanted.criteria.set_equals_any().is_some()
    }

    /// Pushes the join that gives each card `shown.sort_value`. The printing it is read from is
    /// the view's own when that is one of those wanted, as [`WantedPrinting::fits`] keeps it, or
    /// else the first by [`PRINTING_PREFERENCE`].
    fn push_join(&self, qb: &mut QueryBuilder<Postgres>) {
        qb.push(format!(
            " LEFT JOIN LATERAL (SELECT {} AS sort_value FROM scryfall_data sd \
             JOIN card_profiles cp ON sd.id = cp.scryfall_data_id WHERE ",
            self.value
        ));
        let mut sep = qb.separated(" AND ");
        sep.push("sd.oracle_id = latest_cards.oracle_id");
        self.wanted.push_conditions(&mut sep);
        qb.push(format!(
            " ORDER BY (sd.id = latest_cards.id) DESC, {PRINTING_PREFERENCE}, {PRINTING_TIEBREAK} \
             LIMIT 1) shown ON TRUE"
        ));
    }
}

/// The condition a sort by `key` adds to leave out cards with no value to sort on, read from the
/// printing `shown` sorts by when there is one. `None` when every card stays.
fn sort_condition(key: Option<CardSortKey>, shown: Option<ShownSort<'_>>) -> Option<&'static str> {
    let own = key.and_then(sort_null_filter)?;
    match shown {
        Some(shown) if shown.is_in_picked_set() => None,
        Some(_) => Some("shown.sort_value IS NOT NULL"),
        None => Some(own),
    }
}

/// The printing sort a commander deal goes by, or `None` when it reads the default printing.
fn deal_shown_sort(deal: &CommanderDeal) -> Option<ShownSort<'_>> {
    let (key, _) = deal.sort()?;
    ShownSort::new(deal.filter.as_ref()?.criteria(), Some(key))
}

/// A collector number's leading digits as a number, over `latest_cards`' own printing: the
/// Collector number sort when no set filter names the printing to order by.
const COLLECTOR_NUMBER_LEAD: &str = "substring(collector_number FROM '^[0-9]+')::numeric";

/// Pushes the Collector number order in `direction`: the leading digits as a number, unnumbered
/// last, then the whole number as text. With a Set picked it orders by the card's printing that
/// answers `criteria`, the printing the results show; without, by `latest_cards`' own printing.
fn push_collector_order(
    qb: &mut QueryBuilder<sqlx::Postgres>,
    criteria: &CardCriteria,
    direction: &str,
) {
    let Some(sets) = criteria.set_equals_any() else {
        qb.push(format!(
            "{COLLECTOR_NUMBER_LEAD}{direction} NULLS LAST, collector_number{direction}"
        ));
        return;
    };
    let mut push_lowest = |number: &str, close: String| {
        qb.push(format!(
            "(SELECT min({number}) FROM scryfall_data sd WHERE "
        ));
        let mut sep = qb.separated(" AND ");
        sep.push("sd.oracle_id = latest_cards.oracle_id");
        push_set_printing_conditions(&mut sep, sets, criteria);
        qb.push(close);
    };
    push_lowest(
        "substring(sd.collector_number FROM '^[0-9]+')::numeric",
        format!("){direction} NULLS LAST, "),
    );
    push_lowest("sd.collector_number", format!("){direction}"));
}

/// The last key of every order the card search builds: the printing id, so cards tied on every
/// other key come back in one fixed order, on any copy of the database and under any plan.
const TIEBREAK: &str = ", latest_cards.id";

/// The order of a card's printings tied on every other key, as `latest_cards` breaks the tie:
/// the collector number's leading digits as a number (99 before 100), then the whole number as
/// text, then the id.
const PRINTING_TIEBREAK: &str = "substring(sd.collector_number FROM '^[0-9]+')::numeric NULLS LAST, \
                                 sd.collector_number, sd.id";

/// Which of a card's printings `sd` a search shows when its filters leave several, before
/// [`PRINTING_TIEBREAK`]: paper, non-promo, regular size, no content warning, English, a normal
/// layout, then the newest, the view's own preferences.
const PRINTING_PREFERENCE: &str = "sd.digital, sd.promo, sd.oversized, \
     COALESCE(sd.content_warning, false), (sd.lang IS DISTINCT FROM 'en'), \
     (sd.layout = 'reversible_card'), sd.released_at DESC";

/// The most cards one name slug answers: well above the largest real collision, which is all
/// tokens, so it cuts nothing real and keeps a public, cached answer small.
const NAMED_CARDS_LIMIT: i64 = 50;

/// The sort memory a search runs with: room for the commander pool's ranking to sort in memory
/// rather than spilling to disk at the server's 4MB default.
const SEARCH_WORK_MEM: &str = "16MB";

/// Base ranking for the commander-select ordering: decks-helmed popularity
/// first (`commander_popularity`, written by the synergy worker), then
/// `edhrec_rank` as the fallback for commanders the table doesn't cover, then
/// name, then id for a stable tiebreak. Shared by the wildcard CTE's
/// `row_number()` and the non-wildcard banded ORDER BY. Absent popularity rows
/// sort last, so an empty table degrades to pure `edhrec_rank`; the revert
/// lever.
const POPULARITY_RANK: &str = "pop.pop_decks DESC NULLS LAST, latest_cards.edhrec_rank ASC NULLS LAST, latest_cards.name ASC, latest_cards.id";

/// A best match's popularity: the card's EDHREC rank, or, for one of the 100 most-helmed
/// commanders in `commander_popularity`, its place among them when that is smaller.
/// Read through scalar subqueries rather than a join; unranked and uncounted is NULL.
const BEST_MATCH_POPULARITY: &str = "LEAST(latest_cards.edhrec_rank, \
     (SELECT s.pos FROM (SELECT 1 + (SELECT count(*) FROM commander_popularity c2 \
     WHERE c2.decks > cp.decks) AS pos FROM commander_popularity cp \
     WHERE cp.oracle_id = latest_cards.oracle_id) s WHERE s.pos <= 100))";

/// The popularity at or under which a best match lifts a name that starts with the query, or
/// holds it as a whole word, into the first-word tier.
const VERY_POPULAR: i64 = 300;

/// A name folded for a best match's word check: hyphens break words ("The Ur-Dragon" holds the
/// word "Dragon"), then the rest of the punctuation goes and each run of spaces is one, as the
/// name filter folds it.
const WORDS_NAME: &str = "regexp_replace(regexp_replace(regexp_replace(f_unaccent(name), '-', ' ', 'g'), \
     '[^a-zA-Z0-9 ]', '', 'g'), ' {2,}', ' ', 'g')";

/// The popularity join, aliased so it exposes only `pop_decks`, never a bare
/// `name`/`oracle_id`/`decks`, which would collide with `latest_cards` and the
/// shared WHERE filters (name search, exclude-oracle_ids) and make those
/// columns ambiguous. Keyed on the real card's `oracle_id`.
const POPULARITY_JOIN: &str = "LEFT JOIN (SELECT oracle_id AS pop_oracle_id, decks AS pop_decks FROM commander_popularity) pop ON pop.pop_oracle_id = latest_cards.oracle_id";

/// The exposure join for the wildcard's least-shown deep slice. How often a card was shown is all
/// it reads: whether people kept the card has no part in the ranking.
const EXPOSURE_JOIN: &str =
    "LEFT JOIN card_signal_rollup sig ON sig.card_oracle_id = latest_cards.oracle_id";

/// First-party select-signal join for the commander-select wildcard's
/// least-shown deep slice, aliased for the same ambiguity reason as
/// [`POPULARITY_JOIN`]. An absent row COALESCEs to 0 impressions, so an empty
/// table leaves the deep slice on the daily shuffle alone, so the signal stays
/// dormant until data accrues.
const SELECT_SIGNAL_JOIN: &str = "LEFT JOIN (SELECT commander_oracle_id AS sel_oid, shown AS sel_shown FROM commander_select_signal) sel ON sel.sel_oid = latest_cards.oracle_id";

/// Recounts each set's cards as a search filtered to the set returns them under the default filters (`CardQueryBuilder::default`: playable layouts, paper unless the set is digital, not oversized, no content warning, English), so a set's count is what its page can show. Returns how many sets changed.
async fn recount_sets(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> anyhow::Result<u64> {
    let layouts: Vec<String> = PLAYABLE_LAYOUTS.iter().map(|l| (*l).to_owned()).collect();
    Ok(query!(
        "WITH counts AS (
             SELECT s.code, count(DISTINCT lc.id)::int AS cards
             FROM latest_cards lc
             JOIN card_profiles cp ON cp.scryfall_data_id = lc.id
             CROSS JOIN LATERAL unnest(lc.printing_set_names) AS p(set_name)
             JOIN sets s ON s.name = p.set_name
             WHERE lc.layout = ANY($1)
               AND (lc.digital = false OR s.digital)
               AND lc.oversized = false
               AND (lc.content_warning = false OR lc.content_warning IS NULL)
               AND lc.lang = 'en'
             GROUP BY s.code
         )
         UPDATE sets SET card_count = COALESCE(counts.cards, 0)
         FROM sets s
         LEFT JOIN counts ON counts.code = s.code
         WHERE sets.code = s.code
           AND sets.card_count IS DISTINCT FROM COALESCE(counts.cards, 0)",
        &layouts
    )
    .execute(&mut **tx)
    .await
    .context("failed to recount set cards")?
    .rows_affected())
}

/// The layouts a commander pick never offers: tokens and emblems have no deck to lead, and an Art
/// Series card (named `"A // A"`) is no card at all. Reads against `latest_cards`.
const COMMANDER_CANDIDATE_LAYOUT: &str =
    "latest_cards.layout NOT IN ('art_series', 'token', 'double_faced_token', 'emblem')";

/// A printing a decklist import may resolve to: never an Art Series card
/// (named `"A // A"`, so its front face would match `"A"`), a token, an emblem,
/// or a memorabilia printing (gold-bordered World Championship cards and the
/// like). Unqualified columns, so it reads against `latest_cards` and
/// `scryfall_data` alike.
const IMPORTABLE_PRINTING: &str = "layout NOT IN ('art_series', 'token', 'double_faced_token', 'emblem') \
     AND set_type NOT IN ('memorabilia', 'token')";

/// The printing a search shows when its filters match a card by any of its
/// printings rather than the view's pick.
#[derive(Debug, Clone, Copy)]
struct WantedPrinting<'q> {
    /// The search's filters. With a Set picked the printing is in one of the sets and answers
    /// Rarity, Artist, price and Is promo too; with none, under Is promo: Yes, it is a promo.
    criteria: &'q CardCriteria,
    /// A Collector number sort under the Set filter: every card shows its lowest-numbered
    /// printing of those wanted, the number its place in the order comes from.
    by_number: bool,
}

impl WantedPrinting<'_> {
    /// Whether the search asks for a printing other than the view's pick.
    fn is_any(&self) -> bool {
        self.criteria.set_equals_any().is_some() || self.wants_promo()
    }

    /// Whether Is promo is Yes.
    fn wants_promo(&self) -> bool {
        self.criteria.promo() == Some(true)
    }

    /// Pushes what a printing `sd` has to answer to be one of those wanted.
    fn push_conditions(&self, sep: &mut Separated<'_, Postgres, &'static str>) {
        if let Some(sets) = self.criteria.set_equals_any() {
            push_set_printing_conditions(sep, sets, self.criteria);
        } else if self.wants_promo() {
            sep.push("sd.promo");
        }
    }

    /// Whether `printing` already is the one wanted.
    fn fits(&self, printing: &ScryfallData) -> bool {
        !self.by_number
            && self.criteria.set_equals_any().is_none_or(|sets| {
                sets.contains(&printing.set_name) && self.criteria.matches_printing(printing)
            })
            && self
                .criteria
                .promo()
                .is_none_or(|promo| printing.promo == promo)
    }
}

impl MyPostgres {
    /// The `latest_cards` row of each of `oracle_ids`, in no set order. Unknown ids are absent.
    async fn latest_printings(
        &self,
        oracle_ids: &[uuid::Uuid],
    ) -> anyhow::Result<Vec<ScryfallData>> {
        // latest_cards holds one row per oracle, so ANY($1) yields at most
        // one printing per requested id.
        let db_rows: Vec<DatabaseScryfallData> =
            query_as("SELECT * FROM latest_cards WHERE oracle_id = ANY($1)")
                .bind(oracle_ids)
                .fetch_all(&self.pool)
                .await?;
        db_rows.into_iter().map(ScryfallData::try_from).collect()
    }

    /// `cards` with each card whose printing isn't the `wanted` one swapped
    /// for one that is, in order. Among several, [`PRINTING_PREFERENCE`]
    /// picks. A card with no such printing keeps its own.
    async fn swap_to_wanted_printings(
        &self,
        cards: Vec<ScryfallData>,
        wanted: WantedPrinting<'_>,
    ) -> Result<Vec<ScryfallData>, SearchScryfallDataError> {
        let unfit: Vec<uuid::Uuid> = cards
            .iter()
            .filter(|card| !wanted.fits(card))
            .filter_map(|card| card.oracle_id)
            .collect();
        if unfit.is_empty() {
            return Ok(cards);
        }
        let preference = if wanted.by_number {
            String::new()
        } else {
            format!("{PRINTING_PREFERENCE}, ")
        };
        let mut qb = QueryBuilder::new(
            "SELECT DISTINCT ON (sd.oracle_id) sd.* FROM scryfall_data sd \
             JOIN card_profiles cp ON sd.id = cp.scryfall_data_id WHERE ",
        );
        let mut sep = qb.separated(" AND ");
        sep.push("sd.oracle_id = ANY(");
        sep.push_bind_unseparated(unfit);
        sep.push_unseparated(")");
        wanted.push_conditions(&mut sep);
        qb.push(format!(
            " ORDER BY sd.oracle_id, {preference}{PRINTING_TIEBREAK}"
        ));
        let db_rows: Vec<DatabaseScryfallData> = qb.build_query_as().fetch_all(&self.pool).await?;
        let mut swaps: HashMap<uuid::Uuid, ScryfallData> = HashMap::new();
        for row in db_rows {
            let printing =
                ScryfallData::try_from(row).map_err(SearchScryfallDataError::Database)?;
            if let Some(oracle_id) = printing.oracle_id {
                swaps.insert(oracle_id, printing);
            }
        }
        Ok(cards
            .into_iter()
            .map(|card| {
                card.oracle_id
                    .filter(|_| !wanted.fits(&card))
                    .and_then(|oracle_id| swaps.remove(&oracle_id))
                    .unwrap_or(card)
            })
            .collect())
    }
}

// Fold accents, then strip punctuation, from DB columns for accent- and
// punctuation-insensitive text search. The query values are already
// folded and stripped the same way by CardQueryBuilder setters. A name
// also makes each run of spaces one, as its query value does here, so
// "fire ice" finds Fire // Ice.
const STRIP_NAME: &str = "regexp_replace(regexp_replace(f_unaccent(name), '[^a-zA-Z0-9 ]', '', 'g'), \
     ' {2,}', ' ', 'g') ILIKE ";
const STRIP_TYPE: &str = "regexp_replace(f_unaccent(type_line), '[^a-zA-Z0-9 ]', '', 'g') ILIKE ";
// A card with no Oracle text of its own (a transforming, split or adventure
// card) is read by its faces' texts, as `ScryfallData::rules_text` reads it.
// The " // " leaves two spaces between faces, so no phrase runs from one into
// the next. No card has more than five faces. They are read by index because a
// subquery over them keeps the scan from running in parallel, which doubles
// the search's time.
const STRIP_ORACLE: &str = "regexp_replace(f_unaccent(COALESCE(NULLIF(oracle_text, ''), \
     NULLIF(concat_ws(' // ', card_faces->0->>'oracle_text', card_faces->1->>'oracle_text', \
     card_faces->2->>'oracle_text', card_faces->3->>'oracle_text', \
     card_faces->4->>'oracle_text'), ''), oracle_text)), '[^a-zA-Z0-9 ]', '', 'g') ILIKE ";

/// Whether a card's power is a whole number: its own, or its front face's when it has none.
/// Ask it before reading [`POWER`], whose cast fails on a power like `*`.
const POWER_IS_WHOLE: &str = "COALESCE(NULLIF(power, ''), card_faces->0->>'power') ~ '^\\d+$'";
/// A card's power as a number: its own, or its front face's when it has none.
const POWER: &str = "CAST(COALESCE(NULLIF(power, ''), card_faces->0->>'power') AS INT)";
/// [`POWER_IS_WHOLE`], for toughness.
const TOUGHNESS_IS_WHOLE: &str =
    "COALESCE(NULLIF(toughness, ''), card_faces->0->>'toughness') ~ '^\\d+$'";
/// [`POWER`], for toughness.
const TOUGHNESS: &str = "CAST(COALESCE(NULLIF(toughness, ''), card_faces->0->>'toughness') AS INT)";

/// Pushes the Artist and Rarity filters over the printing `alias` names, a table alias with its
/// dot, or nothing for `latest_cards`' own printing.
fn push_artist_and_rarity(
    sep: &mut Separated<'_, Postgres, &'static str>,
    alias: &str,
    criteria: &CardCriteria,
) {
    if let Some(artists) = criteria.artist_equals_any() {
        sep.push(format!("{alias}artist = ANY("));
        sep.push_bind_unseparated(artists);
        sep.push_unseparated(")");
    }

    if let Some(rarities) = criteria.rarity_equals_any() {
        sep.push(format!("{alias}rarity = ANY("));
        sep.push_bind_unseparated(rarities.to_short_names());
        sep.push_unseparated(")");
    }
}

/// Pushes the filters that leave out artists and rarities, over the printing `alias` names as in
/// [`push_artist_and_rarity`].
fn push_artist_and_rarity_excluded(
    sep: &mut Separated<'_, Postgres, &'static str>,
    alias: &str,
    criteria: &CardCriteria,
) {
    if let Some(artists) = criteria.artist_excludes_any() {
        sep.push(format!(
            "({alias}artist IS NULL OR NOT ({alias}artist = ANY("
        ));
        sep.push_bind_unseparated(artists);
        sep.push_unseparated(")))");
    }

    if let Some(rarities) = criteria.rarity_excludes_any() {
        sep.push(format!("NOT ({alias}rarity = ANY("));
        sep.push_bind_unseparated(rarities.to_short_names());
        sep.push_unseparated("))");
    }
}

/// Pushes the price filter, over the printing `alias` names as in [`push_artist_and_rarity`].
fn push_price(
    sep: &mut Separated<'_, Postgres, &'static str>,
    alias: &str,
    criteria: &CardCriteria,
) {
    // Price range against the selected currency's JSONB price. NULLIF turns
    // empty/missing prices into NULL (excluded, no cast error), matching the
    // client predicate. json_key() is a fixed enum literal, not user input.
    if criteria.price_min().is_some() || criteria.price_max().is_some() {
        let col = format!(
            "NULLIF({alias}prices->>'{}', '')::FLOAT8",
            criteria.price_currency().unwrap_or_default().json_key()
        );
        if let Some(min) = criteria.price_min() {
            sep.push(format!("{col} >= "));
            sep.push_bind_unseparated(min);
        }
        if let Some(max) = criteria.price_max() {
            sep.push(format!("{col} <= "));
            sep.push_bind_unseparated(max);
        }
    }
}

/// Whether `criteria` asks a printing in the picked sets for more than being in them.
fn asks_more_of_a_set_printing(criteria: &CardCriteria) -> bool {
    criteria.promo().is_some()
        || criteria.artist_equals_any().is_some()
        || criteria.artist_excludes_any().is_some()
        || criteria.rarity_equals_any().is_some()
        || criteria.rarity_excludes_any().is_some()
        || criteria.price_min().is_some()
        || criteria.price_max().is_some()
}

/// Pushes what a printing `sd` has to answer when `sets` are picked: it is in one of them and
/// passes the Artist, Rarity, price and Is promo filters. The search, the printing it shows
/// and the Collector number order all read it, so they agree on the printing.
fn push_set_printing_conditions(
    sep: &mut Separated<'_, Postgres, &'static str>,
    sets: &[String],
    criteria: &CardCriteria,
) {
    sep.push("sd.set_name = ANY(");
    sep.push_bind_unseparated(sets.to_vec());
    sep.push_unseparated(")");
    if let Some(promo) = criteria.promo() {
        sep.push(if promo { "sd.promo" } else { "NOT sd.promo" });
    }
    push_artist_and_rarity(sep, "sd.", criteria);
    push_artist_and_rarity_excluded(sep, "sd.", criteria);
    push_price(sep, "sd.", criteria);
}

/// Pushes the conditions `criteria` sets onto `sep`, a WHERE over `latest_cards` joined to
/// `card_profiles` whose items `AND` joins: every filter the card search takes, the commander
/// eligibility for a format among them. The search writes its WHERE with it, so anything that
/// reuses it filters exactly as the search does.
#[expect(
    clippy::too_many_lines,
    reason = "one condition per filter field, pushed in order onto one WHERE"
)]
fn push_criteria_conditions(
    sep: &mut Separated<'_, Postgres, &'static str>,
    criteria: &CardCriteria,
) {
    if let Some(query_string) = criteria.name_contains().map(card_filter::collapse_spaces) {
        sep.push(STRIP_NAME);
        sep.push_bind_unseparated(format!("%{query_string}%"));
    }

    if let Some(query_string) = criteria
        .name_not_contains()
        .map(card_filter::collapse_spaces)
    {
        sep.push("NOT (");
        sep.push_unseparated(STRIP_NAME);
        sep.push_bind_unseparated(format!("%{query_string}%"));
        sep.push_unseparated(")");
    }

    if let Some(query_string) = &criteria.type_line_contains() {
        sep.push(STRIP_TYPE);
        sep.push_bind_unseparated(format!("%{query_string}%"));
    }

    if let Some(query_string_array) = &criteria.type_line_contains_any() {
        sep.push(" (");
        for (i, query_string) in query_string_array.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(" OR ");
            }
            sep.push_unseparated(STRIP_TYPE);
            sep.push_bind_unseparated(format!("%{query_string}%"));
        }
        sep.push_unseparated(") ");
    }

    if let Some(card_types) = &criteria.card_type_contains_any() {
        sep.push(" (");
        for (i, query_string) in card_types.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(" OR ");
            }
            sep.push_unseparated(STRIP_TYPE);
            sep.push_bind_unseparated(format!("%{query_string}%"));
        }
        sep.push_unseparated(") ");
    }

    if let Some(query_string_array) = &criteria.type_line_contains_all() {
        for query_string in *query_string_array {
            sep.push(STRIP_TYPE);
            sep.push_bind_unseparated(format!("%{query_string}%"));
        }
    }

    if let Some(card_types) = &criteria.card_type_contains_all() {
        for card_type in *card_types {
            sep.push(STRIP_TYPE);
            sep.push_bind_unseparated(format!("%{card_type}%"));
        }
    }

    if let Some(query_string) = &criteria.type_line_not_contains() {
        sep.push("(type_line IS NULL OR NOT (");
        sep.push_unseparated(STRIP_TYPE);
        sep.push_bind_unseparated(format!("%{query_string}%"));
        sep.push_unseparated("))");
    }

    if let Some(query_string_array) = &criteria.type_line_excludes_any() {
        sep.push("(type_line IS NULL OR NOT (");
        for (i, query_string) in query_string_array.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(" OR ");
            }
            sep.push_unseparated(STRIP_TYPE);
            sep.push_bind_unseparated(format!("%{query_string}%"));
        }
        sep.push_unseparated(")) ");
    }

    if let Some(card_types) = &criteria.card_type_excludes_any() {
        sep.push("(type_line IS NULL OR NOT (");
        for (i, query_string) in card_types.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(" OR ");
            }
            sep.push_unseparated(STRIP_TYPE);
            sep.push_bind_unseparated(format!("%{query_string}%"));
        }
        sep.push_unseparated(")) ");
    }

    let picked_sets = criteria.set_equals_any();
    if let Some(sets) = picked_sets {
        // Printing-aware: matches a card with a printing in any of these
        // sets, not just the view's picked printing (printing_set_names
        // aggregates every printing). && is array overlap.
        sep.push("printing_set_names && ");
        sep.push_bind_unseparated(sets);
        // One printing in those sets has to answer the rest, the one the results show.
        if asks_more_of_a_set_printing(criteria) {
            sep.push(
                "EXISTS (SELECT 1 FROM scryfall_data sd \
                 JOIN card_profiles pp ON sd.id = pp.scryfall_data_id \
                 WHERE sd.oracle_id = latest_cards.oracle_id",
            );
            push_set_printing_conditions(sep, sets, criteria);
            sep.push_unseparated(")");
        }
    }

    if picked_sets.is_none() {
        push_artist_and_rarity(sep, "", criteria);
    }

    if let Some(sets) = criteria.set_excludes_any() {
        // Printing-aware: a card survives unless EVERY set it was printed
        // in is excluded (<@ is "contained by"), so one excluded set never
        // hides a card whose picked printing happens to be in it.
        sep.push("NOT (printing_set_names <@ ");
        sep.push_bind_unseparated(sets);
        sep.push_unseparated(")");
    }

    if picked_sets.is_none() {
        push_artist_and_rarity_excluded(sep, "", criteria);
    }

    if let Some(query_string) = criteria.cmc_equals() {
        sep.push("cmc = ");
        sep.push_bind_unseparated(query_string);
    }

    if let Some(cmc_range) = criteria.cmc_range() {
        let lower = cmc_range.0.min(cmc_range.1);
        let higher = cmc_range.0.max(cmc_range.1);
        sep.push("cmc between ");
        sep.push_bind_unseparated(lower);
        sep.push("");
        sep.push_bind_unseparated(higher);
    }

    if picked_sets.is_none() {
        push_price(sep, "", criteria);
    }

    if let Some(query_string) = criteria.power_equals() {
        sep.push(format!("{POWER_IS_WHOLE} AND {POWER} = "));
        sep.push_bind_unseparated(query_string);
    }

    if let Some(power_range) = criteria.power_range() {
        let lower = power_range.0.min(power_range.1);
        let higher = power_range.0.max(power_range.1);
        sep.push(format!("{POWER_IS_WHOLE} AND {POWER} between "));
        sep.push_bind_unseparated(lower);
        sep.push_unseparated(" AND ");
        sep.push_bind_unseparated(higher);
    }

    if let Some(query_string) = criteria.toughness_equals() {
        sep.push(format!("{TOUGHNESS_IS_WHOLE} AND {TOUGHNESS} = "));
        sep.push_bind_unseparated(query_string);
    }

    if let Some(toughness_range) = criteria.toughness_range() {
        let lower = toughness_range.0.min(toughness_range.1);
        let higher = toughness_range.0.max(toughness_range.1);
        sep.push(format!("{TOUGHNESS_IS_WHOLE} AND {TOUGHNESS} between "));
        sep.push_bind_unseparated(lower);
        sep.push_unseparated(" AND ");
        sep.push_bind_unseparated(higher);
    }

    if let Some(colors) = criteria.color_identity_equals() {
        sep.push("color_identity @> ");
        sep.push_bind_unseparated(colors.to_short_names());
        sep.push("color_identity <@ ");
        sep.push_bind_unseparated(colors.to_short_names());
    }

    if let Some(colors) = criteria.color_identity_within() {
        sep.push("color_identity <@ ");
        sep.push_bind_unseparated(colors.to_short_names());
    }

    if let Some(query_string) = &criteria.oracle_text_contains() {
        sep.push(STRIP_ORACLE);
        sep.push_bind_unseparated(format!("%{query_string}%"));
    }

    if let Some(query_string_array) = &criteria.oracle_text_contains_any() {
        sep.push(" (");
        for (i, query_string) in query_string_array.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(" OR ");
            }
            sep.push_unseparated(STRIP_ORACLE);
            sep.push_bind_unseparated(format!("%{query_string}%"));
        }
        sep.push_unseparated(") ");
    }

    if let Some(query_string_array) = &criteria.oracle_text_contains_all() {
        for query_string in *query_string_array {
            sep.push(STRIP_ORACLE);
            sep.push_bind_unseparated(format!("%{query_string}%"));
        }
    }

    if let Some(query_string) = &criteria.oracle_text_not_contains() {
        sep.push("((");
        sep.push_unseparated(STRIP_ORACLE);
        sep.push_bind_unseparated(format!("%{query_string}%"));
        sep.push_unseparated(") IS NOT TRUE)");
    }

    if let Some(query_string_array) = &criteria.oracle_text_excludes_any() {
        sep.push("((");
        for (i, query_string) in query_string_array.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(" OR ");
            }
            sep.push_unseparated(STRIP_ORACLE);
            sep.push_bind_unseparated(format!("%{query_string}%"));
        }
        sep.push_unseparated(") IS NOT TRUE)");
    }

    // Keywords are stored capitalized (e.g. "Flying") but UI lowercases them.
    // Use array_lowercase() via subquery to compare case-insensitively.
    if let Some(keywords) = &criteria.keywords_contains_any() {
        sep.push("(SELECT array_agg(lower(k)) FROM unnest(keywords) k) && ARRAY[");
        for (i, kw) in keywords.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(", ");
            }
            sep.push_bind_unseparated(kw.to_lowercase());
        }
        sep.push_unseparated("]::text[]");
    }

    if let Some(keywords) = &criteria.keywords_contains_all() {
        sep.push("(SELECT array_agg(lower(k)) FROM unnest(keywords) k) @> ARRAY[");
        for (i, kw) in keywords.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(", ");
            }
            sep.push_bind_unseparated(kw.to_lowercase());
        }
        sep.push_unseparated("]::text[]");
    }

    if let Some(keywords) = &criteria.keywords_excludes() {
        sep.push("(keywords IS NULL OR NOT ((SELECT array_agg(lower(k)) FROM unnest(keywords) k) && ARRAY[");
        for (i, kw) in keywords.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(", ");
            }
            sep.push_bind_unseparated(kw.to_lowercase());
        }
        sep.push_unseparated("]::text[]))");
    }

    if let Some(colors) = &criteria.produced_mana_contains_any() {
        sep.push("produced_mana && ARRAY[");
        for (i, c) in colors.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(", ");
            }
            sep.push_bind_unseparated(c.to_uppercase());
        }
        sep.push_unseparated("]::text[]");
    }

    if let Some(colors) = &criteria.produced_mana_contains_all() {
        sep.push("produced_mana @> ARRAY[");
        for (i, c) in colors.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(", ");
            }
            sep.push_bind_unseparated(c.to_uppercase());
        }
        sep.push_unseparated("]::text[]");
    }

    if let Some(colors) = &criteria.produced_mana_excludes() {
        sep.push("(produced_mana IS NULL OR NOT (produced_mana && ARRAY[");
        for (i, c) in colors.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(", ");
            }
            sep.push_bind_unseparated(c.to_uppercase());
        }
        sep.push_unseparated("]::text[]))");
    }

    if let Some(query_string) = &criteria.flavor_text_contains() {
        sep.push("regexp_replace(f_unaccent(flavor_text), '[^a-zA-Z0-9 ]', '', 'g') ILIKE ");
        sep.push_bind_unseparated(format!("%{query_string}%"));
    }

    if let Some(query_string) = &criteria.flavor_text_not_contains() {
        sep.push("(flavor_text IS NULL OR NOT (regexp_replace(f_unaccent(flavor_text), '[^a-zA-Z0-9 ]', '', 'g') ILIKE ");
        sep.push_bind_unseparated(format!("%{query_string}%"));
        sep.push_unseparated("))");
    }

    if let Some(has_flavor_text) = criteria.has_flavor_text() {
        if has_flavor_text {
            sep.push("flavor_text IS NOT NULL AND flavor_text != ''");
        } else {
            sep.push("(flavor_text IS NULL OR flavor_text = '')");
        }
    }

    // flag filters
    if let Some(is_tok) = criteria.is_token() {
        sep.push(" card_profiles.is_token = ");
        sep.push_bind_unseparated(is_tok);
    }

    if let Some(is_playable) = criteria.is_playable()
        && is_playable
    {
        // Only playable layouts
        sep.push("latest_cards.layout = ANY(");
        sep.push_bind_unseparated(PLAYABLE_LAYOUTS);
        sep.push_unseparated(")");
    } else if let Some(is_playable) = criteria.is_playable()
        && !is_playable
    {
        // Only non-playable layouts
        sep.push("latest_cards.layout != ALL(");
        sep.push_bind_unseparated(PLAYABLE_LAYOUTS);
        sep.push_unseparated(")");
    }

    if let Some(is_digital) = criteria.digital() {
        sep.push("latest_cards.digital = ");
        sep.push_bind_unseparated(is_digital);
    }

    if let Some(is_oversized) = criteria.oversized() {
        sep.push("latest_cards.oversized = ");
        sep.push_bind_unseparated(is_oversized);
    }

    match criteria.promo() {
        // With a Set picked, the set's printing already has to answer.
        Some(_) if picked_sets.is_some() => {}
        // Printing-aware: a card with any promo printing.
        Some(true) => {
            sep.push(
                "EXISTS (SELECT 1 FROM scryfall_data p \
                 JOIN card_profiles pp ON p.id = pp.scryfall_data_id \
                 WHERE p.oracle_id = latest_cards.oracle_id AND p.promo)",
            );
        }
        // The view picks a non-promo printing whenever the card has one.
        Some(false) => {
            sep.push("latest_cards.promo = false");
        }
        None => {}
    }

    if let Some(has_warning) = criteria.content_warning() {
        if has_warning {
            sep.push("latest_cards.content_warning = true");
        } else {
            // Hide cards with warnings (include false OR null)
            sep.push(
                "(latest_cards.content_warning = false OR latest_cards.content_warning IS NULL)",
            );
        }
    }

    if let Some(language) = criteria.language() {
        sep.push("latest_cards.lang = ");
        sep.push_bind_unseparated(language);
    }

    if let Some(formats) = criteria.legalities_contains_any() {
        sep.push("(");
        for (i, format_key) in formats.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(" OR ");
            }
            sep.push_unseparated("legalities->>");
            sep.push_bind_unseparated(format_key.clone());
            sep.push_unseparated(" IN ('legal', 'restricted')");
        }
        sep.push_unseparated(")");
    }

    if let Some(formats) = criteria.legalities_contains_all() {
        sep.push("(");
        for (i, format_key) in formats.iter().enumerate() {
            if i > 0 {
                sep.push_unseparated(" AND ");
            }
            sep.push_unseparated("legalities->>");
            sep.push_bind_unseparated(format_key.clone());
            sep.push_unseparated(" IN ('legal', 'restricted')");
        }
        sep.push_unseparated(")");
    }

    if let Some(format) = criteria.is_commander_in_format() {
        // A meld result (Brisela, Titania Gaea Incarnate) is its own card
        // object with a legendary creature type line and no " // " to
        // split, so the front-face rule below cannot see it. It can never
        // be a commander: it exists only by melding two cards already on
        // the battlefield. Its two parts share `layout = 'meld'` and are
        // often legal commanders, so the layout alone cannot separate
        // them; each meld card names its own role in `all_parts`.
        //
        // Applied before the match because it holds for every format.
        // `all_parts` is nullable and `jsonb_array_elements` over NULL
        // yields no rows, so a null column leaves the card alone.
        sep.push(
            "NOT (latest_cards.layout = 'meld' AND EXISTS (\
             SELECT 1 FROM jsonb_array_elements(latest_cards.all_parts) mp \
             WHERE mp->>'component' = 'meld_result' \
               AND mp->>'name' = latest_cards.name))",
        );

        // Mirrors `zwipe_core::domain::card::is_valid_commander`. Every type
        // test reads the FRONT face: Scryfall joins both faces into one
        // `type_line` with " // ", so matching the whole string makes a card
        // eligible for what its back face is (Westvale Abbey is a Land).
        //
        // Each `split_part` is paired with the same test on the raw column.
        // That conjunct is logically redundant, since the front face is a
        // substring of the whole line, but `type_line ILIKE` can use the
        // trigram index while `split_part(type_line, ...)` cannot. Keeping
        // both lets the index narrow first: measured at 12ms, against 57ms
        // with the raw test dropped.
        match format {
            // Legendary creature, legendary vehicle with P/T, or "can be your commander"
            Format::Commander | Format::Duel | Format::Predh => {
                sep.push(
                    "((type_line ILIKE '%Legendary%' \
                       AND split_part(type_line, ' // ', 1) ILIKE '%Legendary%' \
                       AND ((type_line ILIKE '%Creature%' \
                             AND split_part(type_line, ' // ', 1) ILIKE '%Creature%') \
                            OR (power IS NOT NULL AND toughness IS NOT NULL))) \
                     OR oracle_text ILIKE '%can be your commander%')",
                );
            }
            // Legendary creature or legendary planeswalker
            Format::Brawl | Format::StandardBrawl | Format::HistoricBrawl => {
                sep.push(
                    "(type_line ILIKE '%Legendary%' \
                     AND split_part(type_line, ' // ', 1) ILIKE '%Legendary%' \
                     AND ((type_line ILIKE '%Creature%' \
                           AND split_part(type_line, ' // ', 1) ILIKE '%Creature%') \
                          OR (type_line ILIKE '%Planeswalker%' \
                              AND split_part(type_line, ' // ', 1) ILIKE '%Planeswalker%')))",
                );
            }
            // Uncommon creature: legendary or not. Two fixes here:
            //   1. Rarity is stored as the short code ('U'), not the word
            //      'uncommon'.
            //   2. PDH eligibility is "has appeared at uncommon in ANY
            //      printing", not "this cached printing is uncommon", so we
            //      check all printings via scryfall_data (catches cards whose
            //      preferred printing is common but were printed uncommon).
            Format::PauperCommander => {
                sep.push(
                    "(type_line ILIKE '%Creature%' \
                     AND split_part(type_line, ' // ', 1) ILIKE '%Creature%' AND EXISTS (\
                     SELECT 1 FROM scryfall_data sd2 \
                     WHERE sd2.oracle_id = latest_cards.oracle_id \
                     AND sd2.rarity = 'U'))",
                );
            }
            // Any planeswalker
            Format::Oathbreaker => {
                sep.push(
                    "(type_line ILIKE '%Planeswalker%' \
                     AND split_part(type_line, ' // ', 1) ILIKE '%Planeswalker%')",
                );
            }
            // Non-commander formats: no filter (should not happen, but safe)
            Format::Standard
            | Format::Future
            | Format::Historic
            | Format::Timeless
            | Format::Gladiator
            | Format::Pioneer
            | Format::Modern
            | Format::Legacy
            | Format::Pauper
            | Format::Vintage
            | Format::Penny
            | Format::Alchemy
            | Format::OldSchool
            | Format::Premodern
            | Format::Explorer => {}
        }
    }

    // partner/background/spell filters
    if let Some(true) = criteria.is_partner() {
        sep.push(
            "(type_line ILIKE '%Legendary%' AND type_line ILIKE '%Creature%' AND (\
             keywords @> ARRAY['Partner']::text[] \
             OR keywords @> ARRAY['Friends forever']::text[] \
             OR keywords @> ARRAY['Doctor''s companion']::text[] \
             OR oracle_text ILIKE '%partner with%'))",
        );
    }

    if let Some(true) = criteria.is_background() {
        sep.push(
            "(type_line ILIKE '%Legendary%' AND type_line ILIKE '%Enchantment%' \
             AND type_line ILIKE '%Background%')",
        );
    }

    if let Some(true) = criteria.is_signature_spell() {
        // Mirrors `zwipe_core::domain::card::is_valid_signature_spell_type`.
        // Oathbreaker wants an instant or sorcery CARD, so an Adventure or
        // `prepare` creature does not qualify however its back half reads.
        // Split cards are both halves at once (CR 709.4) and keep the whole
        // line; everything else is judged on its front face (CR 712.4a).
        //
        // The raw ILIKE pair stays in front for the trigram index, as in the
        // commander filter above.
        sep.push(
            "((type_line ILIKE '%Instant%' OR type_line ILIKE '%Sorcery%') \
             AND (layout = 'split' \
                  OR split_part(type_line, ' // ', 1) ILIKE '%Instant%' \
                  OR split_part(type_line, ' // ', 1) ILIKE '%Sorcery%'))",
        );
    }

    // mechanical category filters
    if let Some(categories) = criteria.card_roles_contains_any() {
        sep.push("(card_profiles.card_roles ?| ");
        sep.push_bind_unseparated(categories.to_vec());
        sep.push_unseparated(")");
    }

    if let Some(categories) = criteria.card_roles_contains_all() {
        let json = serde_json::to_value(categories).unwrap_or_default();
        sep.push("(card_profiles.card_roles @> ");
        sep.push_bind_unseparated(json);
        sep.push_unseparated(")");
    }

    if let Some(categories) = criteria.card_roles_excludes() {
        sep.push("NOT (card_profiles.card_roles ?| ");
        sep.push_bind_unseparated(categories.to_vec());
        sep.push_unseparated(")");
    }

    if let Some(tags) = criteria.oracle_tags_contains_any() {
        sep.push("(card_profiles.oracle_tags ?| ");
        sep.push_bind_unseparated(tags.to_vec());
        sep.push_unseparated(")");
    }

    if let Some(tags) = criteria.oracle_tags_contains_all() {
        let json = serde_json::to_value(tags).unwrap_or_default();
        sep.push("(card_profiles.oracle_tags @> ");
        sep.push_bind_unseparated(json);
        sep.push_unseparated(")");
    }

    if let Some(tags) = criteria.oracle_tags_excludes() {
        sep.push("NOT (card_profiles.oracle_tags ?| ");
        sep.push_bind_unseparated(tags.to_vec());
        sep.push_unseparated(")");
    }
}

/// Flattens decks into parallel (deck index, oracle id) arrays, one pair per
/// card, since a `uuid[][]` does not bind.
fn deck_card_pairs(
    decks: &[Vec<uuid::Uuid>],
) -> Result<(Vec<i32>, Vec<uuid::Uuid>), SearchCardsError> {
    let mut deck_indices: Vec<i32> = Vec::new();
    let mut oracle_ids: Vec<uuid::Uuid> = Vec::new();
    for (index, deck) in decks.iter().enumerate() {
        let index = i32::try_from(index)
            .context("deck index")
            .map_err(SearchScryfallDataError::Database)?;
        deck_indices.extend(std::iter::repeat_n(index, deck.len()));
        oracle_ids.extend_from_slice(deck);
    }
    Ok((deck_indices, oracle_ids))
}

/// The statement behind `deck_tag_profiles`, built around the shared role
/// membership CTEs.
fn deck_tag_profiles_sql() -> String {
    // Lift weighting, the steps in zwipe_core::domain::deck::tag_profile
    // run for every deck in one statement. The decks bind as two parallel
    // arrays, one (deck index, oracle id) pair per card, since a
    // uuid[][] does not bind. Only tags under a card role (the shared
    // membership CTEs, the same lookup tag_roles reads) and outside the
    // excluded prefix count. A deck's tagged cards and the corpus's
    // tagged cards both count cards with any oracle tag. The lift test
    // compares the cross products, which are exact in float8 for these
    // counts, so it agrees with lift_weight. The corpus counts do not
    // depend on the deck, so they are counted once; the per-deck rank and
    // the normalizing sum are window functions partitioned by deck. Each
    // kept tag's card count rides along as a second object. A third
    // counts, per role, the deck's distinct cards carrying any kept tag
    // filed under it; a tag under several roles files under the first by
    // name, as tag_roles does, so the counts line up with the roles the
    // domain sums. A deck whose cards carry no usable tags produces no
    // row and stays None.
    format!(
        "WITH RECURSIVE {},
             profile_cards AS (
                 SELECT DISTINCT deck, oracle_id
                 FROM unnest($7::int4[], $8::uuid[]) AS c(deck, oracle_id)
             ),
             deck_tagged AS (
                 SELECT p.deck, count(*)::float8 AS n
                 FROM profile_cards p
                 WHERE EXISTS (SELECT 1 FROM card_oracle_tags t WHERE t.oracle_id = p.oracle_id)
                 GROUP BY p.deck
             ),
             tf AS (
                 SELECT p.deck, t.oracle_tag, count(*)::float8 AS n
                 FROM card_oracle_tags t JOIN profile_cards p USING (oracle_id)
                 WHERE t.oracle_tag NOT LIKE $10
                   AND t.oracle_tag IN (SELECT slug FROM membership)
                 GROUP BY p.deck, t.oracle_tag
             ),
             df AS (
                 SELECT oracle_tag, count(*)::float8 AS n FROM card_oracle_tags
                 WHERE oracle_tag IN (SELECT oracle_tag FROM tf)
                 GROUP BY oracle_tag
             ),
             total AS (SELECT count(DISTINCT oracle_id)::float8 AS n FROM card_oracle_tags),
             weighted AS (
                 SELECT tf.deck, tf.oracle_tag, tf.n AS cards,
                        tf.n * ln((tf.n / dt.n) / (df.n / total.n)) AS w
                 FROM tf
                 JOIN df USING (oracle_tag)
                 JOIN deck_tagged dt USING (deck)
                 CROSS JOIN total
                 WHERE tf.n * total.n > df.n * dt.n
             ),
             ranked AS (
                 SELECT deck, oracle_tag, cards, w,
                        row_number() OVER (PARTITION BY deck ORDER BY w DESC, oracle_tag) AS rn
                 FROM weighted
             ),
             normalized AS (
                 SELECT deck, oracle_tag, cards, w / sum(w) OVER (PARTITION BY deck) AS w
                 FROM ranked WHERE rn <= $9
             ),
             tag_role AS (
                 SELECT slug, min(role) AS role FROM membership
                 WHERE slug IN (SELECT oracle_tag FROM normalized)
                 GROUP BY slug
             ),
             role_cards AS (
                 SELECT n.deck, tr.role, count(DISTINCT p.oracle_id)::int4 AS cards
                 FROM normalized n
                 JOIN tag_role tr ON tr.slug = n.oracle_tag
                 JOIN profile_cards p ON p.deck = n.deck
                 JOIN card_oracle_tags t
                   ON t.oracle_id = p.oracle_id AND t.oracle_tag = n.oracle_tag
                 GROUP BY n.deck, tr.role
             )
             SELECT deck, jsonb_object_agg(oracle_tag, w),
                    jsonb_object_agg(oracle_tag, cards::int4),
                    coalesce(
                        (SELECT jsonb_object_agg(rc.role, rc.cards)
                         FROM role_cards rc WHERE rc.deck = normalized.deck),
                        '{{}}'::jsonb
                    )
             FROM normalized GROUP BY deck",
        oracle_tag_groups::role_membership_ctes(1)
    )
}

impl CardRepository for MyPostgres {
    // == create ==
    async fn upsert(&self, scryfall_data: &ScryfallData) -> Result<Card, CreateCardError> {
        let mut tx = self.pool.begin().await?;
        let card = scryfall_data.single_upsert_with_tx(&mut tx).await?;
        tx.commit().await?;
        Ok(card)
    }

    async fn batch_upsert(
        &self,
        multiple_scryfall_data: &[ScryfallData],
        batch_size: usize,
        zervice_metrics: &mut ZerviceMetrics,
    ) -> Result<Vec<Card>, CreateCardError> {
        let mut tx = self.pool.begin().await?;
        let cards = multiple_scryfall_data
            .batch_upsert_with_tx(&mut tx, batch_size, zervice_metrics)
            .await?;
        tx.commit().await?;
        Ok(cards)
    }

    async fn batch_delta_upsert(
        &self,
        multiple_scryfall_data: &[ScryfallData],
        batch_size: usize,
        zervice_metrics: &mut ZerviceMetrics,
        load: Option<&ScryfallLoad>,
    ) -> Result<Vec<Card>, CreateCardError> {
        let mut tx = self.pool.begin().await?;
        let cards = multiple_scryfall_data
            .batch_delta_upsert_with_tx(&mut tx, batch_size, zervice_metrics)
            .await?;
        if let Some(load) = load {
            scryfall_loads::record_load(&mut tx, load)
                .await
                .map_err(CreateCardError::Database)?;
        }
        self.finish(tx).await?;
        Ok(cards)
    }

    async fn fetch_stored_prices(
        &self,
        ids: &[uuid::Uuid],
    ) -> anyhow::Result<std::collections::HashMap<uuid::Uuid, Prices>> {
        let rows: Vec<(uuid::Uuid, sqlx::types::Json<Prices>)> =
            sqlx::query_as("SELECT id, prices FROM scryfall_data WHERE id = ANY($1)")
                .bind(ids)
                .fetch_all(&self.pool)
                .await
                .context("failed to read the stored prices")?;
        Ok(rows
            .into_iter()
            .map(|(id, prices)| (id, prices.0))
            .collect())
    }

    async fn fetch_catalog_counts(&self) -> anyhow::Result<CatalogCounts> {
        let (printings, cards, priced): (i64, i64, i64) = sqlx::query_as(
            "SELECT count(*), count(DISTINCT oracle_id), count(*) FILTER (WHERE prices->>'usd' IS NOT NULL)
             FROM scryfall_data",
        )
        .fetch_one(&self.pool)
        .await
        .context("failed to count the stored catalog")?;
        let count = |n: i64| u64::try_from(n).unwrap_or_default();
        Ok(CatalogCounts {
            printings: count(printings),
            cards: count(cards),
            priced: count(priced),
        })
    }

    /// Persists a completed sync run to `zervice_metrics`.
    async fn record_zervice_metrics(
        &self,
        zervice_metrics: &ZerviceMetrics,
    ) -> Result<(), anyhow::Error> {
        let mut tx = self.pool.begin().await?;
        let query_sql = "INSERT INTO zervice_metrics \
             (started_at, ended_at, duration_in_seconds, status, received_count, upserted_count, skipped_count, error_count, errors) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)";
        query(query_sql)
            .bind(zervice_metrics.started_at())
            .bind(zervice_metrics.ended_at())
            .bind(zervice_metrics.duration_in_seconds())
            .bind(zervice_metrics.status().to_string())
            .bind(zervice_metrics.received_count())
            .bind(zervice_metrics.upserted_count())
            .bind(zervice_metrics.skipped_count())
            .bind(zervice_metrics.error_count())
            .bind(Json(zervice_metrics.errors()))
            .execute(&mut *tx)
            .await?;
        // A dry run records no sync row, so a preview never reads as a real night.
        self.finish(tx).await?;
        Ok(())
    }

    async fn fetch_scryfall_load(
        &self,
        kind: &str,
    ) -> anyhow::Result<Option<chrono::DateTime<chrono::Utc>>> {
        let mut conn = self.pool.acquire().await?;
        scryfall_loads::fetch_load(&mut conn, kind).await
    }

    async fn record_zervice_step(&self, record: &StepRecord) -> anyhow::Result<()> {
        let (rows, error) = match &record.outcome {
            StepOutcome::Ok { rows, .. } => {
                (rows.map(|n| i64::try_from(n).unwrap_or(i64::MAX)), None)
            }
            StepOutcome::Failed(error) => (None, Some(error.as_str())),
            StepOutcome::Skipped(_) => (None, None),
        };
        // Straight on the pool, never through `finish`: a dry run keeps its step rows.
        sqlx::query(
            "INSERT INTO zervice_steps \
             (run_id, step, started_at, duration_ms, status, rows, counts, error, dry_run) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(record.run_id)
        .bind(record.step.as_str())
        .bind(record.started_at)
        .bind(i64::try_from(record.duration_ms).unwrap_or(i64::MAX))
        .bind(record.outcome.status())
        .bind(rows)
        .bind(record.counts_json())
        .bind(error)
        .bind(record.dry_run)
        .execute(&self.pool)
        .await
        .with_context(|| format!("recording zervice step {}", record.step.as_str()))?;
        Ok(())
    }

    async fn fetch_stored_printings(&self) -> anyhow::Result<Vec<Printing>> {
        printing_removal::stored(&self.pool)
            .await
            .context("reading the stored printings")
    }

    async fn fetch_printing_survivors(
        &self,
        oracle_ids: &[uuid::Uuid],
        removed: &[uuid::Uuid],
    ) -> anyhow::Result<Survivors> {
        printing_removal::survivors(&self.pool, oracle_ids, removed)
            .await
            .context("reading the surviving printings")
    }

    async fn fetch_printing_references(
        &self,
        ids: &[uuid::Uuid],
    ) -> anyhow::Result<HashMap<uuid::Uuid, References>> {
        printing_removal::references(&self.pool, ids)
            .await
            .context("reading what references the removed printings")
    }

    async fn apply_printing_removals(&self, plan: &RemovalPlan) -> anyhow::Result<RemovalCounts> {
        printing_removal::apply(&self.pool, plan)
            .await
            .context("removing the deleted printings")
    }

    async fn refresh_latest_cards(&self) -> anyhow::Result<()> {
        // Overlay zwipe-core's wholly-UB set list into oou_sets before the
        // refresh, so the view's printing preference always matches the
        // deployed const. Delete-then-fill keeps removals honest; the pair
        // shares a transaction so the refresh never sees a half-applied list.
        let codes: Vec<String> =
            zwipe_core::domain::card::models::scryfall_data::universe::all_set_codes()
                .map(str::to_string)
                .collect();
        let mut tx = self
            .pool
            .begin()
            .await
            .context("failed to begin oou_sets overlay transaction")?;
        sqlx::query("DELETE FROM oou_sets WHERE code <> ALL($1)")
            .bind(&codes)
            .execute(&mut *tx)
            .await
            .context("failed to prune oou_sets")?;
        sqlx::query(
            "INSERT INTO oou_sets (code) SELECT unnest($1::text[]) ON CONFLICT (code) DO NOTHING",
        )
        .bind(&codes)
        .execute(&mut *tx)
        .await
        .context("failed to fill oou_sets")?;
        self.finish(tx)
            .await
            .context("failed to commit oou_sets overlay")?;
        tracing::info!("oou sets overlay: {} wholly-UB set codes", codes.len());

        // CONCURRENTLY keeps card reads flowing during the nightly rebuild; it
        // needs the unique index idx_latest_cards_id, which every migration
        // that recreates the view also recreates.
        sqlx::query("REFRESH MATERIALIZED VIEW CONCURRENTLY latest_cards")
            .execute(&self.pool)
            .await
            .context("failed to refresh latest_cards materialized view")?;
        Ok(())
    }

    async fn refresh_card_signal_rollup(&self) -> anyhow::Result<()> {
        sqlx::query("REFRESH MATERIALIZED VIEW card_signal_rollup")
            .execute(&self.pool)
            .await
            .context("failed to refresh card_signal_rollup materialized view")?;
        Ok(())
    }

    async fn refresh_otag_context_signal_rollup(&self) -> anyhow::Result<()> {
        sqlx::query("REFRESH MATERIALIZED VIEW otag_context_signal_rollup")
            .execute(&self.pool)
            .await
            .context("failed to refresh otag_context_signal_rollup materialized view")?;
        Ok(())
    }

    async fn sync_oracle_tags(
        &self,
        tags: &[crate::inbound::external::scryfall::oracle_tag::OracleTag],
        load: Option<&ScryfallLoad>,
    ) -> anyhow::Result<(usize, usize)> {
        let mut tx = self.pool.begin().await?;
        let counts = crate::outbound::sqlx::card::helpers::oracle_tags::sync_oracle_tags(
            &mut tx, tags, load,
        )
        .await?;
        self.finish(tx).await?;
        Ok(counts)
    }

    async fn refresh_card_oracle_tags(&self) -> anyhow::Result<u64> {
        // Aggregate oracle tags per oracle_id once, then fan out to every printing's
        // card_profile. LEFT JOIN so cards that lost all tags reset to '[]'.
        let mut tx = self.pool.begin().await?;
        let before = rebuild_guard::before(&mut tx, Column::OracleTags).await?;
        let result = sqlx::query(
            "WITH oracle_agg AS (
                 SELECT oracle_id, jsonb_agg(oracle_tag ORDER BY oracle_tag) AS tags
                 FROM card_oracle_tags
                 GROUP BY oracle_id
             )
             UPDATE card_profiles cp
             SET oracle_tags = COALESCE(oa.tags, '[]'::jsonb)
             FROM scryfall_data sd
             LEFT JOIN oracle_agg oa ON oa.oracle_id = sd.oracle_id
             WHERE cp.scryfall_data_id = sd.id",
        )
        .execute(&mut *tx)
        .await
        .context("failed to refresh card_profiles.oracle_tags projection")?;
        rebuild_guard::after(&mut tx, Column::OracleTags, before).await?;
        self.finish(tx).await?;
        Ok(result.rows_affected())
    }

    // == get ==
    async fn fetch_scryfall_data(
        &self,
        request: &GetScryfallData,
    ) -> Result<ScryfallData, GetScryfallDataError> {
        let db: DatabaseScryfallData = query_as("SELECT * FROM scryfall_data WHERE id = $1")
            .bind(**request)
            .fetch_one(&self.pool)
            .await?;
        let scryfall_data: ScryfallData = db.try_into().map_err(GetScryfallDataError::Database)?;

        Ok(scryfall_data)
    }

    async fn fetch_multiple_scryfall_data(
        &self,
        request: &ScryfallDataIds,
    ) -> Result<Vec<ScryfallData>, GetScryfallDataError> {
        let db_rows: Vec<DatabaseScryfallData> =
            query_as("SELECT * FROM scryfall_data WHERE id = ANY($1)")
                .bind(&**request)
                .fetch_all(&self.pool)
                .await?;
        let scryfall_data: Vec<ScryfallData> = db_rows
            .into_iter()
            .map(ScryfallData::try_from)
            .collect::<Result<_, _>>()
            .map_err(GetScryfallDataError::Database)?;

        Ok(scryfall_data)
    }

    /// Searches the `latest_cards` materialized view (pre-deduplicated to one row per
    /// `oracle_id`). Joins `card_profiles` for `is_token` / `card_roles` filters.
    /// Filter clauses are composed with `AND` via `QueryBuilder::separated`.
    async fn search_scryfall_data(
        &self,
        request: &CardQuery,
    ) -> Result<Vec<ScryfallData>, SearchScryfallDataError> {
        self.search_scryfall_data_deck_aware(request, DeckServeContext::default())
            .await
    }

    /// `search_scryfall_data` plus the deck-aware extras: `oracle_id` exclusion,
    /// suppression filtering for `deck_id` (skipped/removed cards), synergy-score
    /// default ordering, and (when `synergy_only`) a membership constraint to
    /// the commander's synergy pool. The plain search is this with no extras.
    ///
    /// `commander_seed` switches the engine into commander-select mode:
    /// decks-helmed popularity
    /// ordering, banded + wildcarded by that caller-supplied seed (typically
    /// `{user_id}:{date}`, no deck required), and token/emblem printings
    /// excluded from the candidate pool. Exposed as `search_commanders`; every
    /// other caller passes a default context and is unaffected.
    #[expect(
        clippy::too_many_lines,
        reason = "one QueryBuilder composed in order: the filters, the deck extras, then the ordering"
    )]
    async fn search_scryfall_data_deck_aware(
        &self,
        request: &CardQuery,
        context: DeckServeContext<'_>,
    ) -> Result<Vec<ScryfallData>, SearchScryfallDataError> {
        // Deck-serving inputs arrive bundled; unpack them into the locals the
        // QueryBuilder threads them into (never stored beyond this call).
        let DeckServeContext {
            deck_id,
            exclude_oracle_ids,
            synergy_scores,
            synergy_only,
            neighbor_weights,
            commander_seed,
            deck_oracle_tags,
            mvp_card_roles,
            shortfalls,
            role_leans,
            exclude_universes_beyond,
            universes_beyond_exception_set_names,
        } = context;
        // WHERE clauses read the predicate fields; LIMIT/OFFSET/ORDER BY read
        // the query config: the CardCriteria/CardQuery split, mirrored here.
        let criteria = request.criteria();
        // The deck whose suppressions apply: set for the swipe pile, unset for
        // quick add (`include_skipped`) and every deckless search.
        let returned_deck = deck_id.filter(|_| !request.include_skipped());
        // Sort key for returning cards: the WHERE clause drops every live
        // suppression, so a row left for a served card is an expired one.
        // False sorts first, so cards nobody has passed on lead the pile.
        let push_returned = |qb: &mut QueryBuilder<Postgres>, deck_id: uuid::Uuid| {
            qb.push("EXISTS (SELECT 1 FROM deck_card_suppressions ret WHERE ret.deck_id = ");
            qb.push_bind(deck_id);
            qb.push(" AND ret.oracle_id = latest_cards.oracle_id)");
        };
        // Default synergy ordering: no explicit sort, score map present.
        let synergy_ordering = request.sort().is_none() && synergy_scores.is_some();
        // Commander-select mode: caller (search_commanders) supplied a shuffle
        // seed. Token/emblem exclusion applies whenever this is set; popularity
        // ordering + banding + wildcard apply only when the user hasn't pinned
        // an explicit sort (an explicit sort still wins, as everywhere).
        let commander_select = commander_seed.is_some();
        let popularity_ordering = commander_select && request.sort().is_none();
        // Wildcard serving: the banded serve
        // reserves WILDCARD_SLOTS per page for deep-pool probes. It needs the
        // ranked pool twice (band + deep slice), so the query becomes a CTE.
        // Synergy seeds by deck; commander-select seeds by `commander_seed`.
        let wildcard_serving =
            WILDCARD_SLOTS > 0 && ((synergy_ordering && deck_id.is_some()) || popularity_ordering);
        // The score expression, shared by the wildcard CTE header and the plain
        // synergy ORDER BY below: the commander's synergy score (unscored cards
        // anchor below the scored floor, see UNSCORED_ANCHOR) plus the lifts.
        let short = shortfalls.filter(|short| !short.is_empty());
        let leans = role_leans.filter(|leans| !leans.is_empty());
        // The land pull, the role pulls and the role leans, when either term is live.
        let lifts = (short.is_some() || leans.is_some()).then(|| {
            let short = short.cloned().unwrap_or_default();
            let leans = leans.cloned().unwrap_or_default();
            (
                short.lands,
                serde_json::json!(short.roles),
                serde_json::json!(leans),
            )
        });
        let push_score = |qb: &mut QueryBuilder<Postgres>, scores: &serde_json::Value| {
            qb.push("COALESCE((");
            qb.push_bind(scores.clone());
            // Cards outside the score map: the anchor plus the related-card
            // tiers. COALESCE skips this branch for scored cards.
            qb.push(format!(" ->> LOWER(name))::float8, {UNSCORED_ANCHOR}"));
            if let Some(weights) = neighbor_weights {
                qb.push(format!(
                    " + {W_NEIGHBOR} * LEAST(1.0, (SELECT COALESCE(SUM(("
                ));
                qb.push_bind(weights.clone());
                qb.push(
                    " ->> tag)::float8), 0) \
                     FROM jsonb_array_elements_text(card_profiles.oracle_tags) tag))",
                );
            }
            qb.push(format!(
                " + {W_POPULAR} / (1.0 + COALESCE(latest_cards.edhrec_rank, 1000000) / 1000.0))"
            ));
            // Oracle-tag term: a flat lift for cards whose otags overlap
            // the deck's selected otags. Dormant when the deck selected none, so
            // decks without otags keep byte-identical ordering. Mirrors the
            // filter's `?|` jsonb-array overlap probe.
            if !deck_oracle_tags.is_empty() {
                qb.push(format!(
                    " + {W_ORACLE_TAG} * (card_profiles.oracle_tags ?| "
                ));
                qb.push_bind(deck_oracle_tags.to_vec());
                qb.push(")::int");
            }
            // MVP steering (deck-MVPs phase 3): a flat lift for cards sharing a
            // role with the deck's mainboard MVPs. The MVPs themselves are
            // already in the deck and thus excluded from the pool, so this
            // steers by kind rather than resurfacing the starred cards. Dormant
            // when the deck has no MVPs, so those decks keep byte-identical
            // ordering.
            if !mvp_card_roles.is_empty() {
                qb.push(format!(" + {W_STEER} * (card_profiles.card_roles ?| "));
                qb.push_bind(mvp_card_roles.to_vec());
                qb.push(")::int");
            }
            // What the deck is short on, plus the average lean over the card's roles, one with no
            // lean counting as 0. A card that fills a gap keeps its place however its other roles
            // lean. Both come from one pass over the card's roles.
            if let Some((lands, roles, leans)) = &lifts {
                qb.push(format!(
                    " + (SELECT {W_SHORT} * short \
                       + {W_LEAN} * GREATEST(lean, CASE WHEN short > 0 THEN 0 ELSE -1 END) \
                     FROM (SELECT GREATEST(CASE WHEN latest_cards.type_line ILIKE '%land%' THEN "
                ));
                qb.push_bind(*lands);
                qb.push(" ELSE 0 END, COALESCE(MAX((");
                qb.push_bind(roles.clone());
                qb.push(" ->> role)::float8), 0)) AS short, COALESCE(AVG(COALESCE((");
                qb.push_bind(leans.clone());
                qb.push(
                    " ->> role)::float8, 0)), 0) AS lean \
                     FROM jsonb_array_elements_text(card_profiles.card_roles) role) lifts)",
                );
            }
        };
        // Banding/wildcard shuffle seed: synergy serves seed by deck+day,
        // commander-select by the caller's `commander_seed` (user+day, no deck).
        let band_seed: Option<String> = if popularity_ordering {
            commander_seed.clone()
        } else if synergy_ordering {
            deck_id.map(|d| format!("{d}:{}", Utc::now().date_naive()))
        } else {
            None
        };
        // A sort on what differs between printings reads the one shown.
        let shown_sort = ShownSort::new(criteria, request.sort());
        let mut qb: QueryBuilder<Postgres> = if wildcard_serving
            && synergy_ordering
            && let (Some(scores), Some(seed)) = (synergy_scores, band_seed.clone())
        {
            // Synergy wildcard CTE: rank + shuffle + exposure computed once; the
            // two slices at the end page it two ways. The predicate pushes below
            // land inside the CTE, so filters, legality, and suppressions bound
            // both slices.
            let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(
                "WITH pool AS (SELECT latest_cards.*, row_number() OVER (ORDER BY ",
            );
            push_score(&mut qb, scores);
            qb.push(
                " DESC, name ASC, latest_cards.id) AS rn, \
                     hashtext(COALESCE(latest_cards.oracle_id::text, '') || ",
            );
            qb.push_bind(seed);
            qb.push(") AS shuffle, ");
            match returned_deck {
                Some(d) => push_returned(&mut qb, d),
                None => {
                    qb.push("FALSE");
                }
            }
            qb.push(format!(
                " AS pool_returned, COALESCE(sig.shown, 0) AS pool_shown
             FROM latest_cards
             JOIN card_profiles ON latest_cards.id = card_profiles.scryfall_data_id
             {EXPOSURE_JOIN}
             WHERE "
            ));
            qb
        } else if wildcard_serving
            && popularity_ordering
            && let Some(seed) = band_seed.clone()
        {
            // Commander-select wildcard CTE: same banded-pool + deep-probe
            // machinery as the synergy arm, ranked by decks-helmed popularity
            // instead of synergy score. The deep slice orders least-shown first
            // using the first-party select signal; with no signal rows yet the
            // COALESCE floors every pool_shown to 0 and the ordering collapses
            // to the daily shuffle alone. Both
            // joins are 1:1 (PK on oracle_id) and aliased so no bare
            // `name`/`oracle_id` collides with the shared WHERE filters.
            // The pool carries only the id and the sort keys; the served rows join
            // latest_cards back by id, so the window sorts narrow rows.
            let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(
                "WITH pool AS (SELECT latest_cards.id, latest_cards.name, row_number() OVER (ORDER BY ",
            );
            qb.push(POPULARITY_RANK);
            qb.push(
                ") AS rn, \
                     hashtext(COALESCE(latest_cards.oracle_id::text, '') || ",
            );
            qb.push_bind(seed);
            qb.push(format!(
                ") AS shuffle, FALSE AS pool_returned, COALESCE(sel.sel_shown, 0) AS pool_shown
             FROM latest_cards
             JOIN card_profiles ON latest_cards.id = card_profiles.scryfall_data_id
             {POPULARITY_JOIN}
             {SELECT_SIGNAL_JOIN}
             WHERE "
            ));
            qb
        } else if popularity_ordering {
            // Non-wildcard commander-select (WILDCARD_SLOTS = 0 revert lever):
            // popularity join for the banded ORDER BY below, no deep-probe CTE.
            QueryBuilder::new(format!(
                "SELECT latest_cards.* FROM latest_cards
             JOIN card_profiles ON latest_cards.id = card_profiles.scryfall_data_id
             {POPULARITY_JOIN}
             WHERE "
            ))
        } else {
            let mut qb = QueryBuilder::new(
                "SELECT latest_cards.* FROM latest_cards
             JOIN card_profiles ON latest_cards.id = card_profiles.scryfall_data_id",
            );
            if let Some(shown) = shown_sort {
                shown.push_join(&mut qb);
            }
            qb.push(
                "
             WHERE ",
            );
            qb
        };
        let mut sep: Separated<'_, Postgres, &'static str> = qb.separated(" AND ");
        // Seed an always-true clause so the baked `WHERE` is valid even when no
        // filter conditions are pushed (e.g. an empty filter). It also lets every
        // real condition below rely on the `AND` separator: the first real push
        // becomes the second element, so it is correctly prefixed with ` AND `.
        sep.push("TRUE");

        // Commander-select candidate pool must exclude token/emblem printings.
        // The popularity table (written by the synergy worker) keys on the real
        // card's oracle_id and excludes these layouts, so serving must agree;
        // otherwise a same-named token could be offered as a commander and would
        // never join a real deck. Art Series cards (`"Birgi // Birgi"`) carry
        // their own oracle id, so one saved as a commander would not keep the real
        // card out of a pile. Applies to every commander search, even one with an
        // explicit sort.
        if commander_select {
            sep.push(COMMANDER_CANDIDATE_LAYOUT);
        }

        push_criteria_conditions(&mut sep, criteria);

        // Deck-aware exclusion: omit cards already in the deck. Null-oracle
        // printings are kept; they can't match a deck's oracle_ids anyway,
        // and a bare NOT(= ANY) would NULL them out of the results.
        if !exclude_oracle_ids.is_empty() {
            sep.push("(oracle_id IS NULL OR NOT (oracle_id = ANY(");
            sep.push_bind_unseparated(exclude_oracle_ids.to_vec());
            sep.push_unseparated(")))");
        }

        // Suppression filtering: the deck's skipped cards stay out of the
        // deck-aware search for SKIP_TTL_DAYS and removed cards for
        // REMOVAL_TTL_DAYS (Clear skips brings them back sooner). Expired rows
        // stay in the table, and the ORDER BY below serves those cards after
        // everything unseen. Quick add opts out via `include_skipped`: a typed
        // card name is explicit intent, so suppressed cards stay findable
        // there while the swipe pile keeps respecting them. NOT EXISTS rather
        // than a bind array; the set can be thousands of rows. Null-oracle
        // printings pass, matching the exclusion clause above.
        if let Some(deck_id) = returned_deck {
            sep.push("NOT EXISTS (SELECT 1 FROM deck_card_suppressions dcs WHERE dcs.deck_id = ");
            sep.push_bind_unseparated(deck_id);
            sep.push_unseparated(format!(
                " AND dcs.oracle_id = latest_cards.oracle_id \
                 AND dcs.suppressed_at > now() - make_interval(days => CASE dcs.source \
                 WHEN 'removal' THEN {REMOVAL_TTL_DAYS} ELSE {SKIP_TTL_DAYS} END))"
            ));
        }

        // Synergy ON: constrain to the commander's synergy pool (membership).
        // Same per-row jsonb probe the synergy ORDER BY uses; the user's sort, if
        // any, then applies within this set. Skipped when no score map (cold
        // cache / no commander) so it gracefully falls back to the full pool.
        if synergy_only && let Some(scores) = synergy_scores {
            sep.push("(");
            sep.push_bind_unseparated(scores.clone());
            sep.push_unseparated(" ->> LOWER(name)) IS NOT NULL");
        }

        if exclude_universes_beyond {
            push_universes_beyond_condition(&mut sep, "", universes_beyond_exception_set_names);
        }

        // Filter out NULLs for sorted field
        if let Some(condition) = sort_condition(request.sort(), shown_sort) {
            sep.push(condition);
        }

        // ORDER BY
        if let Some(order_by) = request.sort() {
            qb.push(" ORDER BY ");
            if let Some(d) = returned_deck {
                push_returned(&mut qb, d);
                qb.push(", ");
            }
            // The name tiers, folded and stripped as the name filter is: the
            // whole name, then a name whose first word is the query, then one
            // that starts with it, then one with a word that does, each name
            // in its closest tier only. They lead a Name sort and a best match
            // (which ranks each tier by popularity), so typing "Sol" finds Sol
            // Ring before Solar Array and Absolute Grace even when the limit
            // cuts the rest short; under any other sort the chosen column
            // leads and the tiers only break its ties. The query holds
            // only letters, digits and spaces, so ILIKE without a wildcard is
            // equality. A best match also lifts a very popular name that
            // starts with the query, or holds it as a whole word, into the
            // first-word tier, so "bolt" offers Lightning Bolt and "ring" Sol
            // Ring; a word that only starts with the query ("sol" in
            // Ex-SOLDIER) or a match inside a word never lifts.
            let push_tiers = |qb: &mut QueryBuilder<sqlx::Postgres>, lift: bool| {
                let Some(query_string) = criteria.name_contains().map(card_filter::collapse_spaces)
                else {
                    return;
                };
                qb.push("CASE");
                let tiers = [
                    query_string.clone(),
                    format!("{query_string} %"),
                    format!("{query_string}%"),
                    format!("% {query_string}%"),
                ];
                for (rank, pattern) in tiers.into_iter().enumerate() {
                    qb.push(" WHEN ");
                    qb.push(STRIP_NAME);
                    qb.push_bind(pattern);
                    qb.push(format!(" THEN {rank}"));
                    if lift && rank == 1 {
                        qb.push(format!(
                            " WHEN {BEST_MATCH_POPULARITY} <= {VERY_POPULAR} AND ({WORDS_NAME} ILIKE "
                        ));
                        qb.push_bind(format!("{query_string}%"));
                        qb.push(format!(" OR {WORDS_NAME} ILIKE "));
                        qb.push_bind(format!("% {query_string}"));
                        qb.push(format!(" OR {WORDS_NAME} ILIKE "));
                        qb.push_bind(format!("% {query_string} %"));
                        qb.push(") THEN 1");
                    }
                }
                qb.push(" ELSE 4 END ASC");
            };
            if matches!(order_by, CardSortKey::Name | CardSortKey::BestMatch)
                && criteria.name_contains().is_some()
            {
                push_tiers(&mut qb, order_by == CardSortKey::BestMatch);
                qb.push(", ");
            }
            let direction = match request.direction() {
                SortDirection::Ascending => " ASC",
                SortDirection::Descending => " DESC",
            };
            if order_by == CardSortKey::CollectorNumber {
                push_collector_order(&mut qb, criteria, direction);
            } else {
                qb.push(if shown_sort.is_some() {
                    "shown.sort_value"
                } else {
                    sort_column(order_by)
                });
                // Best match is best first, whatever the direction.
                if order_by == CardSortKey::BestMatch {
                    qb.push(" ASC");
                } else if order_by != CardSortKey::Random {
                    qb.push(direction);
                }
            }
            // edhrec_rank is nullable (obscure/new cards lack a rank): keep them
            // but sort last in either direction, with a name tiebreak so paging
            // through the unranked tail stays stable.
            let in_picked_set = shown_sort.is_some_and(|shown| shown.is_in_picked_set());
            if matches!(order_by, CardSortKey::EdhrecRank | CardSortKey::BestMatch) || in_picked_set
            {
                qb.push(" NULLS LAST");
            }
            if !matches!(
                order_by,
                CardSortKey::Name | CardSortKey::BestMatch | CardSortKey::Random
            ) && criteria.name_contains().is_some()
            {
                qb.push(", ");
                push_tiers(&mut qb, false);
            }
            if matches!(order_by, CardSortKey::EdhrecRank | CardSortKey::BestMatch) || in_picked_set
            {
                qb.push(", name ASC");
            }
            qb.push(TIEBREAK);
        } else if wildcard_serving {
            // Close the pool CTE and take two slices of it:
            //   band slice: the normal banded page, WILDCARD_SLOTS narrower.
            //         Offsets are consumption-aligned (page_index * band
            //         width) for pools that hold still between pages. The
            //         deck swipe pile doesn't: swiped cards leave it, so the
            //         deck service always asks for page 0 and the next page
            //         is simply the top of what is left.
            //   deep slice: the probe, cards beyond the reachable horizon,
            //         least-shown first, then the daily shuffle. In a still
            //         pool, pages walk the deep list so a probe never repeats
            //         within a day; in the swipe pile a swiped probe leaves
            //         the pool, so page 0 serves the next one.
            //         A pool that never reaches the horizon (tight filters,
            //         synergy ON) yields an empty slice and pure band
            //         serving, automatically.
            // The outer ORDER BY re-sorts deterministically (UNION ALL order
            // is not guaranteed): band cards in band order, probes last;
            // the Rust splice below lifts them to WILDCARD_POSITION.
            let window = WildcardWindow::new(request.limit(), request.offset());
            // The commander pool holds keys only, so its page joins the printings back.
            let served = if popularity_ordering {
                "SELECT latest_cards.* FROM"
            } else {
                "SELECT * FROM"
            };
            qb.push(format!(
                ") {served} ((SELECT *, 0 AS slice FROM pool \
                 ORDER BY pool_returned, (rn - 1) / {BAND_SIZE}, shuffle, name ASC, id LIMIT "
            ));
            qb.push_bind(window.band_limit);
            qb.push(" OFFSET ");
            qb.push_bind(window.band_offset);
            qb.push(format!(
                ") UNION ALL (SELECT *, 1 AS slice FROM pool WHERE rn > {DEEP_POOL_FLOOR} \
                 ORDER BY pool_returned, pool_shown ASC, shuffle, id LIMIT {WILDCARD_SLOTS} OFFSET "
            ));
            qb.push_bind(window.deep_offset);
            if popularity_ordering {
                qb.push(format!(
                    ")) AS combined JOIN latest_cards ON latest_cards.id = combined.id \
                     ORDER BY combined.slice ASC, combined.pool_returned, (combined.rn - 1) / {BAND_SIZE}, \
                     combined.shuffle, combined.name ASC, combined.id"
                ));
            } else {
                qb.push(format!(
                    ")) AS combined ORDER BY slice ASC, pool_returned, (rn - 1) / {BAND_SIZE}, shuffle, name ASC, id"
                ));
            }
        } else if let Some(scores) = synergy_scores {
            // Default synergy ordering: band shuffle over the score.
            // Cards ranked by score are cut into BAND_SIZE hands. Bands stay in
            // strict order, and position *within* a band is purely the
            // (card, deck, day) hash: a different opening hand per deck per day,
            // while a band-2 card can never lead band 1.
            qb.push(" ORDER BY ");
            if let Some(d) = returned_deck {
                push_returned(&mut qb, d);
                qb.push(", ");
            }
            if let Some(deck_id) = deck_id {
                let seed = format!("{deck_id}:{}", Utc::now().date_naive());
                qb.push("(row_number() OVER (ORDER BY ");
                push_score(&mut qb, scores);
                qb.push(format!(
                    " DESC, name ASC, latest_cards.id) - 1) / {BAND_SIZE}, "
                ));
                // COALESCE the oracle_id: it is nullable, and NULL || seed
                // would NULL the shuffle key.
                qb.push("hashtext(COALESCE(latest_cards.oracle_id::text, '') || ");
                qb.push_bind(seed);
                qb.push("), name ASC");
            } else {
                // No deck to seed by (plain search): pure score ordering.
                push_score(&mut qb, scores);
                qb.push(" DESC, name ASC");
            }
            qb.push(TIEBREAK);
        } else if popularity_ordering {
            // Commander-select without a wildcard (WILDCARD_SLOTS = 0): band
            // shuffle over the decks-helmed popularity base, same machinery as
            // the synergy branch above with POPULARITY_RANK as the score.
            // band_seed is guaranteed present (popularity_ordering requires it).
            if let Some(seed) = band_seed.clone() {
                qb.push(" ORDER BY (row_number() OVER (ORDER BY ");
                qb.push(POPULARITY_RANK);
                qb.push(format!(") - 1) / {BAND_SIZE}, "));
                qb.push("hashtext(COALESCE(latest_cards.oracle_id::text, '') || ");
                qb.push_bind(seed);
                qb.push("), latest_cards.name ASC");
                qb.push(TIEBREAK);
            }
        } else if let Some(d) = returned_deck {
            // No sort and no synergy data (cold cache): the pool is otherwise
            // unordered, but returning cards still come after the rest.
            qb.push(" ORDER BY ");
            push_returned(&mut qb, d);
            qb.push(TIEBREAK);
        } else {
            // No sort, no synergy and no deck: the printing id alone, so a page is the same
            // page on every search.
            qb.push(" ORDER BY latest_cards.id");
        }

        // The wildcard CTE carries per-slice LIMIT/OFFSET above.
        if !wildcard_serving {
            qb.push(" LIMIT ");
            qb.push_bind(i64::from(request.limit().min(MAX_SEARCH_LIMIT)));
            qb.push(" OFFSET ");
            qb.push_bind(clamped_offset(request.offset()));
        }

        // The timeout and the sort memory are transaction-local, so the pooled
        // connection keeps the defaults once the search ends.
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "SELECT set_config('statement_timeout', $1, true), set_config('work_mem', $2, true)",
        )
        .bind(format!("{}ms", self.search_timeout.as_millis()))
        .bind(SEARCH_WORK_MEM)
        .execute(&mut *tx)
        .await?;
        let db_rows: Vec<DatabaseScryfallData> = qb.build_query_as().fetch_all(&mut *tx).await?;
        tx.commit().await?;
        let mut scryfall_data: Vec<ScryfallData> = db_rows
            .into_iter()
            .map(ScryfallData::try_from)
            .collect::<Result<_, _>>()
            .map_err(SearchScryfallDataError::Database)?;

        // Wildcard splice: the outer ORDER BY sorts probes after the band
        // page, so any rows past the band width are wildcards: lift them to
        // a fixed mid-hand position. A short band page (pool exhausted) can
        // hide a probe inside the band width; it then simply serves at the
        // tail, which is fine.
        if wildcard_serving {
            let band_limit = i64::from(request.limit().min(MAX_SEARCH_LIMIT))
                .saturating_sub(WILDCARD_SLOTS)
                .max(1);
            if let Ok(band_limit) = usize::try_from(band_limit)
                && scryfall_data.len() > band_limit
            {
                let wildcards = scryfall_data.split_off(band_limit);
                for wildcard in wildcards {
                    let position = WILDCARD_POSITION.min(scryfall_data.len());
                    scryfall_data.insert(position, wildcard);
                }
            }
        }

        // The Set filter and Is promo: Yes match a card by any of its
        // printings; show the printing they matched rather than the view's pick.
        let wanted = WantedPrinting {
            criteria,
            by_number: request.sort() == Some(CardSortKey::CollectorNumber)
                && criteria.set_equals_any().is_some(),
        };
        if wanted.is_any() {
            scryfall_data = self.swap_to_wanted_printings(scryfall_data, wanted).await?;
        }
        Ok(scryfall_data)
    }

    async fn featured_flavor_id(&self, hour_key: &str) -> anyhow::Result<Option<uuid::Uuid>> {
        // Pool = the flavor UI's standing filters (has flavor text, English,
        // physical, no content warning) + the 12-month recency rule, with an
        // all-time fallback so the feature never serves nothing. Ordering by
        // md5(id || hour_key) makes the pick deterministic per hour: the
        // serving cache is an optimization, never load-bearing state. The
        // WHERE clause is duplicated across the two literals because sqlx's
        // injection lint (rightly) refuses assembled SQL strings.
        let recent: Option<uuid::Uuid> = sqlx::query_scalar(
            "SELECT id FROM latest_cards \
             WHERE flavor_text IS NOT NULL AND flavor_text != '' \
               AND lang = 'en' AND digital = false AND oversized = false \
               AND (content_warning = false OR content_warning IS NULL) \
               AND released_at >= (CURRENT_DATE - INTERVAL '12 months') \
             ORDER BY md5(id::text || $1) LIMIT 1",
        )
        .bind(hour_key)
        .fetch_optional(&self.pool)
        .await?;
        if recent.is_some() {
            return Ok(recent);
        }

        Ok(sqlx::query_scalar(
            "SELECT id FROM latest_cards \
             WHERE flavor_text IS NOT NULL AND flavor_text != '' \
               AND lang = 'en' AND digital = false AND oversized = false \
               AND (content_warning = false OR content_warning IS NULL) \
             ORDER BY md5(id::text || $1) LIMIT 1",
        )
        .bind(hour_key)
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn fetch_card(&self, request: &GetScryfallData) -> Result<Card, GetCardError> {
        let scryfall_data = self.fetch_scryfall_data(request).await?;
        let card_profile = self.fetch_card_profile(request).await?;
        let card = Card::new(card_profile, scryfall_data);
        Ok(card)
    }

    async fn fetch_cards(&self, request: &ScryfallDataIds) -> Result<Vec<Card>, GetCardError> {
        let scryfall_data = self.fetch_multiple_scryfall_data(request).await?;
        let scryfall_data_ids: ScryfallDataIds = scryfall_data.as_slice().into();
        let card_profiles = self.fetch_card_profiles(&scryfall_data_ids).await?;
        let cards = card_profiles.sleeve(scryfall_data);
        Ok(cards)
    }

    /// Returns all printings of a card by `oracle_id`, ordered by release date (newest first).
    async fn fetch_printings(&self, oracle_id: uuid::Uuid) -> Result<Vec<Card>, GetCardError> {
        let db_rows: Vec<DatabaseScryfallData> =
            query_as("SELECT sd.* FROM scryfall_data sd JOIN card_profiles cp ON sd.id = cp.scryfall_data_id WHERE sd.oracle_id = $1 ORDER BY sd.released_at ASC")
                .bind(oracle_id)
                .fetch_all(&self.pool)
                .await
                .map_err(|e| GetScryfallDataError::Database(e.into()))?;
        let scryfall_data: Vec<ScryfallData> = db_rows
            .into_iter()
            .map(ScryfallData::try_from)
            .collect::<Result<_, _>>()
            .map_err(GetScryfallDataError::Database)?;
        if scryfall_data.is_empty() {
            return Ok(vec![]);
        }
        let scryfall_data_ids: ScryfallDataIds = scryfall_data.as_slice().into();
        let card_profiles = self.fetch_card_profiles(&scryfall_data_ids).await?;
        let cards = card_profiles.sleeve(scryfall_data);
        Ok(cards)
    }

    async fn fetch_named_cards(&self, slug: &CardSlug) -> Result<Vec<Card>, GetCardError> {
        // One row per card from latest_cards, so each is the printing search shows. A card
        // matches by its full name on any printing, else by its front face; playable is the
        // search's own playable filter.
        let db_rows: Vec<DatabaseScryfallData> = query_as(
            "SELECT lc.* FROM ( \
                 SELECT oracle_id, bool_or(name_slug = $1) AS full_match FROM scryfall_data \
                 WHERE name_slug = $1 OR front_slug = $1 GROUP BY oracle_id \
             ) named JOIN latest_cards lc ON lc.oracle_id = named.oracle_id \
             ORDER BY named.full_match DESC, (lc.layout = ANY($2)) DESC, lc.name, lc.id \
             LIMIT $3",
        )
        .bind(slug.as_str())
        .bind(PLAYABLE_LAYOUTS)
        .bind(NAMED_CARDS_LIMIT)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| GetScryfallDataError::Database(e.into()))?;
        let scryfall_data: Vec<ScryfallData> = db_rows
            .into_iter()
            .map(ScryfallData::try_from)
            .collect::<Result<_, _>>()
            .map_err(GetScryfallDataError::Database)?;
        if scryfall_data.is_empty() {
            return Ok(vec![]);
        }
        let scryfall_data_ids: ScryfallDataIds = scryfall_data.as_slice().into();
        let card_profiles = self.fetch_card_profiles(&scryfall_data_ids).await?;
        Ok(card_profiles.sleeve(scryfall_data))
    }

    async fn fetch_latest_cards_by_oracle_ids(
        &self,
        oracle_ids: &[uuid::Uuid],
    ) -> Result<Vec<Card>, GetCardError> {
        if oracle_ids.is_empty() {
            return Ok(vec![]);
        }
        let scryfall_data = self
            .latest_printings(oracle_ids)
            .await
            .map_err(GetScryfallDataError::Database)?;
        if scryfall_data.is_empty() {
            return Ok(vec![]);
        }
        let scryfall_data_ids: ScryfallDataIds = scryfall_data.as_slice().into();
        let card_profiles = self.fetch_card_profiles(&scryfall_data_ids).await?;
        let cards = card_profiles.sleeve(scryfall_data);
        Ok(cards)
    }

    async fn fetch_matching_printings(
        &self,
        oracle_ids: &[uuid::Uuid],
        criteria: &CardCriteria,
    ) -> Result<Vec<Card>, SearchCardsError> {
        let mut scryfall_data = self
            .latest_printings(oracle_ids)
            .await
            .map_err(SearchScryfallDataError::Database)?;
        let wanted = WantedPrinting {
            criteria,
            by_number: false,
        };
        if wanted.is_any() {
            scryfall_data = self.swap_to_wanted_printings(scryfall_data, wanted).await?;
        }
        if scryfall_data.is_empty() {
            return Ok(vec![]);
        }
        let scryfall_data_ids: ScryfallDataIds = scryfall_data.as_slice().into();
        let card_profiles = self.fetch_card_profiles(&scryfall_data_ids).await?;
        Ok(card_profiles.sleeve(scryfall_data))
    }

    /// Composes `search_scryfall_data` results with card profiles into `Card` values.
    async fn search_cards(&self, request: &CardQuery) -> Result<Vec<Card>, SearchCardsError> {
        let scryfall_data = self.search_scryfall_data(request).await?;
        if scryfall_data.is_empty() {
            return Ok(vec![]);
        }
        let scryfall_data_ids: ScryfallDataIds = scryfall_data.as_slice().into();
        let card_profiles = self.fetch_card_profiles(&scryfall_data_ids).await?;
        let cards = card_profiles.sleeve(scryfall_data);
        Ok(cards)
    }

    /// Extracts distinct card types by tokenizing `type_line` with `STRING_TO_ARRAY`.
    async fn fetch_card_types(&self) -> Result<Vec<String>, CatalogReadError> {
        // Stop words: see domain::card::models::search_card::stop_words::TYPE_STOP_WORDS
        let card_types: Vec<String> = query_scalar!(
            "SELECT DISTINCT subtype FROM (
                SELECT TRIM(BOTH ':-?, ' FROM UNNEST(STRING_TO_ARRAY(type_line, ' '))) subtype
                FROM latest_cards
            ) subtypes
            WHERE subtype NOT IN ('//', '-', 'the', 'of', 'and/or', 'you', 'you''ll')
            ORDER BY subtype ASC"
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .flatten()
        .collect();
        Ok(card_types)
    }

    /// Returns the real keywords (keyword abilities, keyword actions, ability words) found in the
    /// `keywords` array column, in printed casing. Flavor words from Un-sets and Universes Beyond
    /// are dropped.
    async fn fetch_keywords(&self) -> Result<Vec<String>, CatalogReadError> {
        let names: Vec<String> = query_scalar!(
            "SELECT DISTINCT LOWER(TRIM(keyword)) AS keyword
             FROM latest_cards, UNNEST(keywords) AS keyword
             WHERE keywords IS NOT NULL
             ORDER BY keyword ASC"
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .flatten()
        .collect();
        // Restoring the printed casing keeps the query's alphabetical order.
        Ok(names
            .iter()
            .filter_map(|name| printed_keyword(name))
            .map(str::to_owned)
            .collect())
    }

    /// Returns the full oracle tag catalog: every row of `oracle_tags` with its
    /// `parent_ids` resolved to parent slugs, ordered by slug.
    async fn fetch_oracle_tags(&self) -> Result<Vec<OracleTag>, CatalogReadError> {
        let oracle_tags: Vec<OracleTag> = query_as!(
            DatabaseOracleTag,
            r#"SELECT
                 o.slug AS "slug!",
                 o.label AS "label!",
                 o.description,
                 COALESCE(
                     ARRAY(
                         SELECT p.slug FROM oracle_tags p
                         WHERE p.id = ANY(o.parent_ids)
                         ORDER BY p.slug
                     ),
                     ARRAY[]::text[]
                 ) AS "parent_slugs!"
               FROM oracle_tags o
               ORDER BY o.slug ASC"#
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(OracleTag::from)
        .collect();
        Ok(oracle_tags)
    }

    /// Returns distinct normalized words extracted from oracle text, noise-filtered. Mana symbols
    /// like `{B/G}` are removed first so their letters ("bg") never show up as words.
    async fn fetch_oracle_words(&self) -> Result<Vec<String>, CatalogReadError> {
        // Stop words: see domain::card::models::search_card::stop_words::ORACLE_STOP_WORDS
        let words: Vec<String> = query_scalar!(
            "SELECT DISTINCT LOWER(REGEXP_REPLACE(word, '[^a-zA-Z]', '', 'g')) AS word
             FROM latest_cards, REGEXP_SPLIT_TO_TABLE(REGEXP_REPLACE(oracle_text, '\\{[^}]*\\}', ' ', 'g'), '\\s+') AS word
             WHERE oracle_text IS NOT NULL
               AND LOWER(REGEXP_REPLACE(word, '[^a-zA-Z]', '', 'g')) NOT IN (
                 'a', 'an', 'the', 'of', 'to', 'in', 'on', 'at', 'by', 'for', 'with',
                 'from', 'into', 'as', 'and', 'or', 'but', 'that', 'which', 'who',
                 'it', 'its', 'you', 'your', 'this', 'those', 'these', 'they', 'their',
                 'is', 'are', 'was', 'be', 'has', 'have', 'do', 'does', 'been', ''
               )
               AND LENGTH(REGEXP_REPLACE(word, '[^a-zA-Z]', '', 'g')) > 1
             ORDER BY word ASC"
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .flatten()
        .collect();
        Ok(words)
    }

    async fn fetch_artists(&self) -> Result<Vec<String>, CatalogReadError> {
        let artists: Vec<String> = query_scalar!(
            "SELECT DISTINCT artist FROM latest_cards
             WHERE artist IS NOT NULL
             ORDER BY artist"
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .flatten()
        .collect();
        Ok(artists)
    }

    async fn fetch_set_catalog(&self) -> Result<Vec<CatalogSet>, CatalogReadError> {
        let rows = query!(
            r#"SELECT code, name, set_type, released_at, card_count, icon_svg_uri,
                      parent_set_code, digital,
                      COALESCE(released_at > CURRENT_DATE, false) AS "previewing!"
               FROM sets
               WHERE set_type NOT IN ('token', 'memorabilia')
                 AND (card_count > 0 OR released_at > CURRENT_DATE)
               ORDER BY COALESCE(released_at > CURRENT_DATE, false) DESC,
                        released_at DESC NULLS LAST, name, code"#
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| CatalogSet {
                code: row.code,
                name: row.name,
                set_type: row.set_type,
                released_at: row.released_at,
                card_count: u32::try_from(row.card_count).unwrap_or(0),
                icon_svg_uri: row.icon_svg_uri,
                parent_set_code: row.parent_set_code,
                digital: row.digital,
                previewing: row.previewing,
            })
            .collect())
    }

    async fn sync_sets(&self, sets: &[ScryfallSet]) -> anyhow::Result<SetSyncCounts> {
        let mut codes: Vec<String> = Vec::with_capacity(sets.len());
        let mut ids: Vec<uuid::Uuid> = Vec::with_capacity(sets.len());
        let mut names: Vec<String> = Vec::with_capacity(sets.len());
        let mut set_types: Vec<String> = Vec::with_capacity(sets.len());
        let mut released: Vec<Option<chrono::NaiveDate>> = Vec::with_capacity(sets.len());
        let mut scryfall_counts: Vec<i32> = Vec::with_capacity(sets.len());
        let mut icons: Vec<String> = Vec::with_capacity(sets.len());
        let mut parents: Vec<Option<String>> = Vec::with_capacity(sets.len());
        let mut digital: Vec<bool> = Vec::with_capacity(sets.len());
        for set in sets {
            codes.push(set.code.clone());
            ids.push(set.id);
            names.push(set.name.clone());
            set_types.push(set.set_type.clone());
            released.push(set.released_at);
            scryfall_counts.push(i32::try_from(set.card_count).unwrap_or(i32::MAX));
            icons.push(set.icon_svg_uri.clone());
            parents.push(set.parent_set_code.clone());
            digital.push(set.digital);
        }
        let mut tx = self
            .pool
            .begin()
            .await
            .context("failed to begin the set sync")?;
        let upserted = query(
            "INSERT INTO sets (code, scryfall_id, name, set_type, released_at,
                                 scryfall_card_count, icon_svg_uri, parent_set_code, digital)
               SELECT * FROM UNNEST($1::text[], $2::uuid[], $3::text[], $4::text[], $5::date[],
                                    $6::int[], $7::text[], $8::text[], $9::bool[])
               ON CONFLICT (code) DO UPDATE SET
                   scryfall_id = EXCLUDED.scryfall_id,
                   name = EXCLUDED.name,
                   set_type = EXCLUDED.set_type,
                   released_at = EXCLUDED.released_at,
                   scryfall_card_count = EXCLUDED.scryfall_card_count,
                   icon_svg_uri = EXCLUDED.icon_svg_uri,
                   parent_set_code = EXCLUDED.parent_set_code,
                   digital = EXCLUDED.digital,
                   updated_at = now()
               WHERE (sets.scryfall_id, sets.name, sets.set_type, sets.released_at,
                      sets.scryfall_card_count, sets.icon_svg_uri, sets.parent_set_code,
                      sets.digital)
                     IS DISTINCT FROM
                     (EXCLUDED.scryfall_id, EXCLUDED.name, EXCLUDED.set_type,
                      EXCLUDED.released_at, EXCLUDED.scryfall_card_count,
                      EXCLUDED.icon_svg_uri, EXCLUDED.parent_set_code, EXCLUDED.digital)",
        )
        .bind(&codes)
        .bind(&ids)
        .bind(&names)
        .bind(&set_types)
        .bind(&released)
        .bind(&scryfall_counts)
        .bind(&icons)
        .bind(&parents)
        .bind(&digital)
        .execute(&mut *tx)
        .await
        .context("failed to upsert sets")?
        .rows_affected();
        let deleted = query!("DELETE FROM sets WHERE code <> ALL($1)", &codes)
            .execute(&mut *tx)
            .await
            .context("failed to delete sets Scryfall no longer lists")?
            .rows_affected();
        let recounted = recount_sets(&mut tx).await?;
        self.finish(tx)
            .await
            .context("failed to end the set sync")?;
        Ok(SetSyncCounts {
            upserted,
            deleted,
            recounted,
        })
    }

    async fn fetch_sets(&self) -> Result<Vec<String>, CatalogReadError> {
        let sets: Vec<String> =
            query_scalar!("SELECT DISTINCT set_name FROM latest_cards ORDER BY set_name")
                .fetch_all(&self.pool)
                .await?
                .into_iter()
                .flatten()
                .collect();
        Ok(sets)
    }

    async fn fetch_universes_beyond_settings(
        &self,
        user_id: uuid::Uuid,
    ) -> anyhow::Result<(bool, Vec<String>)> {
        let row: Option<(bool, Vec<String>)> = sqlx::query_as(
            "SELECT exclude_universes_beyond, universes_beyond_exceptions \
             FROM user_settings WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .context("failed to read universes beyond settings")?;
        let (exclude, slugs) = row.unwrap_or((false, Vec::new()));
        Ok((
            exclude,
            zwipe_core::domain::card::models::scryfall_data::universe::exception_set_names(&slugs),
        ))
    }

    async fn fetch_languages(&self) -> Result<Vec<String>, CatalogReadError> {
        let languages: Vec<String> = query_scalar!(
            "SELECT DISTINCT lang FROM latest_cards
             WHERE lang IS NOT NULL
             ORDER BY lang"
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .flatten()
        .collect();
        Ok(languages)
    }

    async fn fetch_card_profile(
        &self,
        request: &GetScryfallData,
    ) -> Result<CardProfile, GetCardProfileError> {
        let card_profile: CardProfile = query_as!(
            DatabaseCardProfile,
            "SELECT scryfall_data_id, is_token, card_roles, oracle_tags, oracle_tags_by_role, other_oracle_tags, created_at, updated_at
            FROM card_profiles WHERE scryfall_data_id = $1",
            **request
        )
        .fetch_one(&self.pool)
        .await?
        .into();
        Ok(card_profile)
    }

    async fn fetch_card_profiles(
        &self,
        request: &ScryfallDataIds,
    ) -> Result<Vec<CardProfile>, GetCardProfileError> {
        let card_profiles: Vec<CardProfile> = query_as!(
            DatabaseCardProfile,
            "SELECT scryfall_data_id, is_token, card_roles, oracle_tags, oracle_tags_by_role, other_oracle_tags, created_at, updated_at
            FROM card_profiles WHERE scryfall_data_id = ANY($1)",
            &**request
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();
        Ok(card_profiles)
    }

    async fn find_cards_by_exact_names(
        &self,
        names: &[String],
        accents: Accents,
    ) -> Result<Vec<Card>, SearchCardsError> {
        if names.is_empty() {
            return Ok(vec![]);
        }
        // Match the full name, and also the front face of double-faced cards, so
        // "Boggart Trawler // Boggart Bog" resolves whether the entry is the full
        // name, just the front ("Boggart Trawler"), or a "/" spelling. Each entry
        // contributes both itself and its pre-slash front to the match set, and
        // the query checks each card's full name and its front face. Each entry is
        // looked up as written and by its `Accents::key`, so a name typed with curly
        // quotes or extra spaces finds the plainly spelled card.
        let mut lowered: std::collections::HashSet<String> = std::collections::HashSet::new();
        for name in names {
            for spelling in [name.to_lowercase(), accents.key(name)] {
                let front = import_deck_cards::entry_front_face(&spelling);
                if !front.is_empty() {
                    lowered.insert(front.to_string());
                }
                lowered.insert(spelling);
            }
        }
        let lowered: Vec<String> = lowered.into_iter().collect();
        let name = match accents {
            Accents::Kept => "latest_cards.name",
            Accents::Folded => "f_unaccent(latest_cards.name)",
        };
        // `latest_cards` holds one printing per card and prefers the newest, which
        // can be a memorabilia one. That pick stays when an import may land it;
        // otherwise the card's next importable printing takes its place.
        // A name whose pick is a token, or with no importable printing, stays unmatched.
        // Rows of one name come best first, and no two rows tie: a playtest or Un-set
        // card goes after the rest, then the card legal in the most formats leads.
        let sql = format!(
            "SELECT printing.* FROM latest_cards \
             CROSS JOIN LATERAL ( \
                 SELECT sd.* FROM scryfall_data sd \
                 JOIN card_profiles cp ON sd.id = cp.scryfall_data_id \
                 WHERE (sd.id = latest_cards.id OR sd.oracle_id = latest_cards.oracle_id) \
                   AND {IMPORTABLE_PRINTING} \
                 ORDER BY (sd.id = latest_cards.id) DESC, {} \
                 LIMIT 1 \
             ) printing \
             WHERE (LOWER({name}) = ANY($1) \
                OR LOWER(split_part({name}, ' // ', 1)) = ANY($1)) \
               AND {COMMANDER_CANDIDATE_LAYOUT} \
             ORDER BY latest_cards.name, \
                      (printing.set_type = 'funny'), \
                      (SELECT COUNT(*) FROM jsonb_each_text(printing.legalities) format \
                       WHERE format.value IN ('legal', 'restricted')) DESC, \
                      printing.oracle_id, printing.id",
            printing_removal::PREFERRED_ORDER
        );
        // Built from string constants only; every value is bound.
        let db_rows: Vec<DatabaseScryfallData> = query_as(sqlx::AssertSqlSafe(sql))
            .bind(&lowered)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| SearchScryfallDataError::Database(e.into()))?;
        let scryfall_data: Vec<ScryfallData> = db_rows
            .into_iter()
            .map(ScryfallData::try_from)
            .collect::<Result<_, _>>()
            .map_err(SearchScryfallDataError::Database)?;
        if scryfall_data.is_empty() {
            return Ok(vec![]);
        }
        let scryfall_data_ids: ScryfallDataIds = scryfall_data.as_slice().into();
        let card_profiles = self.fetch_card_profiles(&scryfall_data_ids).await?;
        let cards = card_profiles.sleeve(scryfall_data);
        Ok(cards)
    }

    async fn fetch_cheapest_printings(
        &self,
        oracle_ids: &[uuid::Uuid],
        finish: CardFinish,
    ) -> Result<Vec<CheapestPrinting>, SearchCardsError> {
        if oracle_ids.is_empty() {
            return Ok(vec![]);
        }
        // The pick the printing removal shares (`printing_removal::cheapest_filter`).
        let sql = format!(
            "SELECT DISTINCT ON (sd.oracle_id) sd.*, ({}) IS TRUE AS priced \
             FROM scryfall_data sd \
             JOIN card_profiles cp ON sd.id = cp.scryfall_data_id \
             WHERE sd.oracle_id = ANY($1) AND {} \
             ORDER BY sd.oracle_id, {}",
            printing_removal::believable_price(finish),
            printing_removal::cheapest_filter(finish),
            printing_removal::cheapest_order(finish)
        );
        // Built from string constants only; every value is bound.
        let db_rows: Vec<DatabaseCheapestPrinting> = query_as(sqlx::AssertSqlSafe(sql))
            .bind(oracle_ids)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| SearchScryfallDataError::Database(e.into()))?;
        let printings: Vec<CheapestPrinting> = db_rows
            .into_iter()
            .map(CheapestPrinting::try_from)
            .collect::<Result<_, _>>()
            .map_err(SearchScryfallDataError::Database)?;
        Ok(printings)
    }

    async fn fetch_printings_in_sets(
        &self,
        oracle_ids: &[uuid::Uuid],
        set_codes: &[String],
    ) -> Result<Vec<ScryfallData>, SearchCardsError> {
        if oracle_ids.is_empty() || set_codes.is_empty() {
            return Ok(vec![]);
        }
        let sql = format!(
            "SELECT sd.* FROM scryfall_data sd \
             JOIN card_profiles cp ON sd.id = cp.scryfall_data_id \
             WHERE sd.oracle_id = ANY($1) AND LOWER(sd.set) = ANY($2) \
               AND {IMPORTABLE_PRINTING} \
             ORDER BY (sd.lang IS DISTINCT FROM 'en'), sd.digital, sd.promo, \
                      {PRINTING_TIEBREAK}"
        );
        // Built from string constants only; every value is bound.
        let db_rows: Vec<DatabaseScryfallData> = query_as(sqlx::AssertSqlSafe(sql))
            .bind(oracle_ids)
            .bind(set_codes)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| SearchScryfallDataError::Database(e.into()))?;
        let printings: Vec<ScryfallData> = db_rows
            .into_iter()
            .map(ScryfallData::try_from)
            .collect::<Result<_, _>>()
            .map_err(SearchScryfallDataError::Database)?;
        Ok(printings)
    }

    async fn search_cards_deck_aware(
        &self,
        request: &CardQuery,
        context: DeckServeContext<'_>,
    ) -> Result<Vec<Card>, SearchCardsError> {
        // Card-level wrapper: forward the deck-serve context straight through
        // (its callers never set a commander seed; that path is commander-select).
        let scryfall_data = self
            .search_scryfall_data_deck_aware(request, context)
            .await?;
        if scryfall_data.is_empty() {
            return Ok(vec![]);
        }
        let scryfall_data_ids: ScryfallDataIds = scryfall_data.as_slice().into();
        let card_profiles = self.fetch_card_profiles(&scryfall_data_ids).await?;
        let cards = card_profiles.sleeve(scryfall_data);
        Ok(cards)
    }

    /// First-class commander search: decks-helmed popularity ordering, banded +
    /// wildcarded per user per day
    /// (no deck required), token/emblem printings excluded. An explicit sort in
    /// `request` still wins; the pool is always token-free. The shuffle seed is
    /// `{user_id}:{date}`, mirroring the synergy serve's `{deck_id}:{date}`.
    async fn search_commanders(
        &self,
        request: &CardQuery,
        user_id: uuid::Uuid,
        universes_beyond: UniversesBeyond,
    ) -> Result<Vec<Card>, SearchCardsError> {
        let seed = format!("{user_id}:{}", Utc::now().date_naive());
        let (exclude_universes_beyond, universes_beyond_exception_set_names) =
            universes_beyond_setting(self, Some(user_id), universes_beyond).await;
        let scryfall_data = self
            .search_scryfall_data_deck_aware(
                request,
                DeckServeContext {
                    commander_seed: Some(seed),
                    exclude_universes_beyond,
                    universes_beyond_exception_set_names,
                    ..Default::default()
                },
            )
            .await?;
        if scryfall_data.is_empty() {
            return Ok(vec![]);
        }
        let scryfall_data_ids: ScryfallDataIds = scryfall_data.as_slice().into();
        let card_profiles = self.fetch_card_profiles(&scryfall_data_ids).await?;
        let cards = card_profiles.sleeve(scryfall_data);
        Ok(cards)
    }

    async fn commander_synergy_payload(
        &self,
        commander_printing_id: uuid::Uuid,
    ) -> Result<Option<serde_json::Value>, SearchCardsError> {
        let payload: Option<serde_json::Value> = sqlx::query_scalar(
            "SELECT cs.payload FROM scryfall_data s
             JOIN commander_synergy cs ON cs.oracle_id = s.oracle_id
             WHERE s.id = $1",
        )
        .bind(commander_printing_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| SearchScryfallDataError::Database(e.into()))?;
        Ok(payload)
    }

    async fn deck_tag_profile(
        &self,
        oracle_ids: &[uuid::Uuid],
        lowercased_names: &[String],
    ) -> Result<Option<serde_json::Value>, SearchCardsError> {
        // Weight = how many profile cards carry the tag × ln(tagged cards /
        // cards with the tag), so a shared rare tag counts far more than a
        // common one. Cycle tags group cards by print run, not by what they
        // do, so they carry no synergy and are left out. The strongest
        // SERVE_PROFILE_TAG_LIMIT tags are kept, normalized to sum to 1.
        let profile: Option<serde_json::Value> = sqlx::query_scalar(
            "WITH profile_cards AS (
                 SELECT unnest($1::uuid[]) AS oracle_id
                 UNION
                 SELECT oracle_id FROM latest_cards
                 WHERE LOWER(name) = ANY($2) AND oracle_id IS NOT NULL
             ),
             tf AS (
                 SELECT t.oracle_tag, count(*)::float8 AS n
                 FROM card_oracle_tags t JOIN profile_cards p USING (oracle_id)
                 WHERE t.oracle_tag NOT LIKE 'cycle-%'
                 GROUP BY t.oracle_tag
             ),
             df AS (
                 SELECT oracle_tag, count(*)::float8 AS n FROM card_oracle_tags
                 WHERE oracle_tag IN (SELECT oracle_tag FROM tf)
                 GROUP BY oracle_tag
             ),
             total AS (SELECT count(DISTINCT oracle_id)::float8 AS n FROM card_oracle_tags),
             weighted AS (
                 SELECT tf.oracle_tag, tf.n * ln(total.n / df.n) AS w
                 FROM tf JOIN df USING (oracle_tag) CROSS JOIN total
                 WHERE df.n < total.n
                 ORDER BY w DESC
                 LIMIT $3
             )
             SELECT jsonb_object_agg(oracle_tag, w / (SELECT sum(w) FROM weighted))
             FROM weighted",
        )
        .bind(oracle_ids)
        .bind(lowercased_names)
        .bind(SERVE_PROFILE_TAG_LIMIT)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| SearchScryfallDataError::Database(e.into()))?;
        Ok(profile)
    }

    async fn deck_tag_profiles(
        &self,
        decks: &[Vec<uuid::Uuid>],
    ) -> Result<Vec<Option<DeckTagProfile>>, SearchCardsError> {
        /// Deck index, tag weights, each kept tag's card count, and each
        /// role's distinct card count.
        type ProfileRow = (
            i32,
            serde_json::Value,
            Json<HashMap<String, u32>>,
            Json<HashMap<String, u32>>,
        );

        let (deck_indices, oracle_ids) = deck_card_pairs(decks)?;
        let excluded = format!("{PROFILE_EXCLUDED_TAG_PREFIX}%");
        // The SQL text is literals plus parameter numbers; the data is all
        // bound.
        let binds = RoleMembershipBinds::new();
        let sql = deck_tag_profiles_sql();
        let rows: Vec<ProfileRow> = binds
            .bind(sqlx::query(sqlx::AssertSqlSafe(sql)))
            .bind(&deck_indices)
            .bind(&oracle_ids)
            .bind(i64::from(PROFILE_TAG_LIMIT))
            .bind(&excluded)
            .map(|row: sqlx::postgres::PgRow| (row.get(0), row.get(1), row.get(2), row.get(3)))
            .fetch_all(&self.pool)
            .await
            .map_err(|e| SearchScryfallDataError::Database(e.into()))?;
        let mut profiles: Vec<Option<DeckTagProfile>> = vec![None; decks.len()];
        for (deck, weights, Json(cards), Json(role_cards)) in rows {
            let slot = usize::try_from(deck)
                .ok()
                .and_then(|index| profiles.get_mut(index));
            if let Some(slot) = slot {
                *slot = Some(DeckTagProfile {
                    weights,
                    cards,
                    role_cards,
                });
            }
        }
        Ok(profiles)
    }

    async fn score_commander_suggestions(
        &self,
        user_id: uuid::Uuid,
        decks: &serde_json::Value,
        exclude_oracle_ids: &[uuid::Uuid],
        universes_beyond_exceptions: Option<&[String]>,
        limit: i64,
    ) -> Result<Vec<ScoredCommander>, CommanderSuggestionsError> {
        let ub_codes: Vec<String> =
            zwipe_core::domain::card::models::scryfall_data::universe::all_set_codes()
                .map(str::to_string)
                .collect();
        // The statement and its scoring rules are documented on
        // SCORE_COMMANDER_SUGGESTIONS_SQL.
        let rows: Vec<(uuid::Uuid, Vec<String>, f64, Vec<String>)> =
            sqlx::query(SCORE_COMMANDER_SUGGESTIONS_SQL)
                .bind(decks)
                .bind(exclude_oracle_ids)
                .bind(user_id)
                .bind(DISMISSAL_TTL_DAYS)
                .bind(SUGGESTION_TAG_LIMIT)
                .bind(W_COLOR_AFFINITY)
                .bind(limit)
                .bind(universes_beyond_exceptions)
                .bind(ub_codes)
                .map(|row: sqlx::postgres::PgRow| (row.get(0), row.get(1), row.get(2), row.get(3)))
                .fetch_all(&self.pool)
                .await
                .map_err(|e| CommanderSuggestionsError::Database(e.into()))?;
        Ok(rows
            .into_iter()
            .map(
                |(oracle_id, color_identity, _score, tag_slugs)| ScoredCommander {
                    oracle_id,
                    color_identity,
                    tag_slugs,
                },
            )
            .collect())
    }

    async fn score_commander_deal(
        &self,
        deal: &CommanderDeal,
        signal: &DealSignal,
    ) -> Result<Vec<ScoredCommander>, CommanderSuggestionsError> {
        // The format's commander rules, as the search writes them for a commander pick.
        let mut commander = CardQueryBuilder::default();
        commander.set_is_commander_in_format(deal.format);
        let commander = commander
            .build()
            .map_err(|e| CommanderSuggestionsError::Database(anyhow::anyhow!(e)))?;
        let rows: Vec<(uuid::Uuid, Vec<String>, f64, Vec<String>)> =
            commander_deal_query(deal, signal, commander.criteria())
                .build()
                .map(|row: sqlx::postgres::PgRow| (row.get(0), row.get(1), row.get(2), row.get(3)))
                .fetch_all(&self.pool)
                .await
                .map_err(|e| CommanderSuggestionsError::Database(e.into()))?;
        Ok(rows
            .into_iter()
            .map(
                |(oracle_id, color_identity, _score, tag_slugs)| ScoredCommander {
                    oracle_id,
                    color_identity,
                    tag_slugs,
                },
            )
            .collect())
    }

    async fn any_commander_tag_profile(
        &self,
        oracle_ids: &[uuid::Uuid],
    ) -> Result<bool, CommanderSuggestionsError> {
        if oracle_ids.is_empty() {
            return Ok(false);
        }
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM commander_tag_profiles WHERE oracle_id = ANY($1))",
        )
        .bind(oracle_ids)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| CommanderSuggestionsError::Database(e.into()))
    }

    async fn tag_roles(
        &self,
        slugs: &[String],
    ) -> Result<HashMap<String, String>, CommanderSuggestionsError> {
        if slugs.is_empty() {
            return Ok(HashMap::new());
        }
        // The SQL text is literals plus parameter numbers; the data is all
        // bound.
        let binds = RoleMembershipBinds::new();
        let sql = format!(
            "WITH RECURSIVE {}
             SELECT slug, min(role) FROM membership
             WHERE slug = ANY($7::text[])
             GROUP BY slug",
            oracle_tag_groups::role_membership_ctes(1)
        );
        let rows: Vec<(String, String)> = binds
            .bind(sqlx::query(sqlx::AssertSqlSafe(sql)))
            .bind(slugs)
            .map(|row: sqlx::postgres::PgRow| (row.get(0), row.get(1)))
            .fetch_all(&self.pool)
            .await
            .map_err(|e| CommanderSuggestionsError::Database(e.into()))?;
        Ok(rows.into_iter().collect())
    }

    // == category derivation ==

    async fn fetch_cards_batch(&self, ids: &[uuid::Uuid]) -> Result<Vec<Card>, anyhow::Error> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let scryfall_data_ids: ScryfallDataIds = ids.iter().copied().collect();
        self.fetch_cards(&scryfall_data_ids)
            .await
            .map_err(|e| anyhow::anyhow!("failed to fetch card batch: {e}"))
    }

    async fn update_card_roles(
        &self,
        updates: &[(
            uuid::Uuid,
            Vec<zwipe_core::domain::card::card_role::CardRole>,
        )],
    ) -> Result<(), anyhow::Error> {
        if updates.is_empty() {
            return Ok(());
        }

        let mut tx = self.pool.begin().await?;

        for (id, categories) in updates {
            let cat_strings: Vec<String> = categories.iter().map(ToString::to_string).collect();
            let json = serde_json::to_value(&cat_strings)?;
            sqlx::query!(
                "UPDATE card_profiles SET card_roles = $1, updated_at = NOW() WHERE scryfall_data_id = $2",
                json,
                id
            )
            .execute(&mut *tx)
            .await?;
        }

        self.finish(tx).await?;
        Ok(())
    }

    async fn derive_oracle_tag_categories(&self) -> anyhow::Result<u64> {
        let mut tx = self.pool.begin().await?;
        let before = rebuild_guard::before(&mut tx, Column::CardRoles).await?;
        let rows =
            crate::outbound::sqlx::card::helpers::derive_categories::derive_categories(&mut tx)
                .await?;
        rebuild_guard::after(&mut tx, Column::CardRoles, before).await?;
        self.finish(tx).await?;
        Ok(rows)
    }

    async fn refresh_oracle_tag_groups(&self) -> anyhow::Result<u64> {
        let mut tx = self.pool.begin().await?;
        let before = rebuild_guard::before(&mut tx, Column::TagGroups).await?;
        let rows = oracle_tag_groups::refresh_oracle_tag_groups(&mut tx).await?;
        rebuild_guard::after(&mut tx, Column::TagGroups, before).await?;
        self.finish(tx).await?;
        Ok(rows)
    }

    async fn fetch_card_ids_with_oracle_text(&self) -> Result<Vec<uuid::Uuid>, anyhow::Error> {
        let ids: Vec<uuid::Uuid> = sqlx::query_scalar(
            "SELECT cp.scryfall_data_id FROM card_profiles cp \
             JOIN scryfall_data sd ON cp.scryfall_data_id = sd.id \
             WHERE sd.oracle_text IS NOT NULL AND sd.oracle_id IS NOT NULL",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamped_offset_keeps_offsets_that_fit() {
        assert_eq!(clamped_offset(0), 0);
        assert_eq!(clamped_offset(500), 500);
    }

    #[test]
    fn clamped_offset_caps_instead_of_wrapping_negative() {
        assert_eq!(clamped_offset(u32::MAX), i32::MAX);
    }

    #[test]
    fn wildcard_window_pages_both_slices() {
        let window = WildcardWindow::new(25, 50);
        assert_eq!(
            window,
            WildcardWindow {
                band_limit: 24,
                band_offset: 48,
                deep_offset: 2,
            }
        );
    }

    #[test]
    fn wildcard_window_survives_extreme_requests() {
        let window = WildcardWindow::new(u32::MAX, u32::MAX);
        assert_eq!(window.band_limit, 249);
        assert_eq!(window.deep_offset, i64::from(i32::MAX) / 250);
        let tiny = WildcardWindow::new(0, 10);
        assert_eq!(tiny.band_limit, 1);
    }
}
