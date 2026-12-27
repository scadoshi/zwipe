//! Repo-level Oracle Tags ingest tests. Constructs `Postgres::from_pool(pool)` and calls
//! `CardRepository::sync_oracle_tags` directly, asserting the catalog + card
//! correlation land, that re-syncing fully replaces scryfall rows idempotently,
//! and that non-scryfall (heuristic) correlations survive a re-sync.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use common::{card, seed_cards};
use uuid::Uuid;
use zwipe::domain::card::ports::{CardRepository, CardService};
use zwipe::domain::card::services::Service;
use zwipe::inbound::external::scryfall::oracle_tag::{OracleTag, Tagging};
use zwipe::outbound::sqlx::card::helpers::derive_categories::derive_categories;
use zwipe::outbound::sqlx::card::helpers::oracle_tag_descriptions::ORACLE_TAG_DESCRIPTIONS;
use zwipe::outbound::sqlx::postgres::Postgres;

fn tag(id: u128, slug: &str, description: Option<&str>, cards: &[Uuid]) -> OracleTag {
    OracleTag {
        id: Uuid::from_u128(id),
        slug: slug.to_string(),
        label: slug.to_string(),
        description: description.map(str::to_string),
        parent_ids: vec![],
        aliases: vec![],
        taggings: cards
            .iter()
            .map(|&c| Tagging { oracle_id: Some(c) })
            .collect(),
    }
}

async fn count(pool: &sqlx::PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

#[sqlx::test]
async fn sync_populates_catalog_and_correlations(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    let card_a = Uuid::from_u128(0xa);
    let card_b = Uuid::from_u128(0xb);
    // NOTE: `test-null-desc` is a synthetic slug, not a real Scryfall tag. It must
    // stay absent from `ORACLE_TAG_DESCRIPTIONS` so the sync-time description overlay
    // leaves it NULL, which is the point of the round-trip assertion below. (A real slug like
    // `ramp` is now authored, so the overlay would fill it and break this.)
    let tags = vec![
        tag(0x1, "removal", Some("Removes stuff"), &[card_a, card_b]),
        tag(0x2, "test-null-desc", None, &[card_a]),
    ];

    let (catalog, correlations) = repo.sync_oracle_tags(&tags, None).await.unwrap();
    assert_eq!(catalog, 2);
    assert_eq!(correlations, 3);

    // null description round-trips as NULL (overlay does not touch an unauthored slug)
    let desc: Option<String> =
        sqlx::query_scalar("SELECT description FROM oracle_tags WHERE slug = 'test-null-desc'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(desc.is_none());

    // card_a carries both oracle tags
    let a_tags: Vec<String> = sqlx::query_scalar(
        "SELECT oracle_tag FROM card_oracle_tags WHERE oracle_id = $1 ORDER BY oracle_tag",
    )
    .bind(card_a)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        a_tags,
        vec!["removal".to_string(), "test-null-desc".to_string()]
    );

    // source defaults to 'scryfall'
    let source: String = sqlx::query_scalar(
        "SELECT source FROM card_oracle_tags WHERE oracle_id = $1 AND oracle_tag = 'test-null-desc'",
    )
    .bind(card_a)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(source, "scryfall");
}

#[sqlx::test]
async fn re_sync_fully_replaces_scryfall_rows(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    let card = Uuid::from_u128(0xc);

    // First sync: five oracle tags on the card.
    repo.sync_oracle_tags(
        &[
            tag(0x1, "removal", None, &[card]),
            tag(0x2, "ramp", None, &[card]),
            tag(0x3, "draw", None, &[card]),
            tag(0x4, "tutor", None, &[card]),
            tag(0x5, "wipe", None, &[card]),
        ],
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        count(&pool, "SELECT count(*) FROM card_oracle_tags").await,
        5
    );

    // Second sync drops 'ramp' and re-sends the rest: a full replace, no dupes.
    let (catalog, correlations) = repo
        .sync_oracle_tags(
            &[
                tag(0x1, "removal", None, &[card]),
                tag(0x3, "draw", None, &[card]),
                tag(0x4, "tutor", None, &[card]),
                tag(0x5, "wipe", None, &[card]),
            ],
            None,
        )
        .await
        .unwrap();
    assert_eq!(catalog, 4);
    assert_eq!(correlations, 4);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM card_oracle_tags").await,
        4
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM oracle_tags").await, 4);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM card_oracle_tags WHERE oracle_tag = 'removal'"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM card_oracle_tags WHERE oracle_tag = 'ramp'"
        )
        .await,
        0
    );
}

#[sqlx::test]
async fn re_sync_preserves_heuristic_rows(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    let card = Uuid::from_u128(0xd);

    // Seed a heuristic-sourced correlation (as the heuristic writer would).
    sqlx::query(
        "INSERT INTO card_oracle_tags (oracle_id, oracle_tag, source) VALUES ($1, 'ramp', 'heuristic')",
    )
    .bind(card)
    .execute(&pool)
    .await
    .unwrap();

    // A scryfall sync of a different tag must leave the heuristic row intact.
    repo.sync_oracle_tags(&[tag(0x1, "removal", None, &[card])], None)
        .await
        .unwrap();

    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM card_oracle_tags WHERE source = 'heuristic'"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM card_oracle_tags WHERE source = 'scryfall'"
        )
        .await,
        1
    );
}

/// An empty pull, as Scryfall served for one night, fails and leaves the stored catalog
/// and card tags as they were.
#[sqlx::test]
async fn an_empty_pull_fails_and_keeps_the_stored_tags(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    let card = Uuid::from_u128(0xe);
    repo.sync_oracle_tags(
        &[
            tag(0x1, "removal", None, &[card]),
            tag(0x2, "ramp", None, &[card]),
        ],
        None,
    )
    .await
    .unwrap();

    let refused = repo.sync_oracle_tags(&[], None).await;

    assert!(refused.is_err(), "an empty pull replaces nothing");
    assert_eq!(count(&pool, "SELECT count(*) FROM oracle_tags").await, 2);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM card_oracle_tags").await,
        2
    );
}

/// A pull under 80% of the stored tags or card tags fails and keeps them, while a first
/// pull into an empty catalog goes through whatever its size.
#[sqlx::test]
async fn a_pull_under_80_percent_of_the_stored_tags_fails_and_keeps_them(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    let cards: Vec<Uuid> = (0x10..0x18).map(Uuid::from_u128).collect();
    repo.sync_oracle_tags(
        &[
            tag(0x1, "removal", None, &cards),
            tag(0x2, "ramp", None, &cards),
            tag(0x3, "draw", None, &cards),
            tag(0x4, "tutor", None, &cards),
        ],
        None,
    )
    .await
    .unwrap();

    let fewer_tags = repo
        .sync_oracle_tags(&[tag(0x1, "removal", None, &cards)], None)
        .await;
    let fewer_cards = repo
        .sync_oracle_tags(
            &[
                tag(0x1, "removal", None, &cards[..1]),
                tag(0x2, "ramp", None, &cards[..1]),
                tag(0x3, "draw", None, &cards[..1]),
                tag(0x4, "tutor", None, &cards[..1]),
            ],
            None,
        )
        .await;

    assert!(fewer_tags.is_err(), "1 tag of 4 is under 80%");
    assert!(fewer_cards.is_err(), "4 card tags of 32 is under 80%");
    assert_eq!(count(&pool, "SELECT count(*) FROM oracle_tags").await, 4);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM card_oracle_tags").await,
        32
    );
}

/// `refresh_card_oracle_tags` aggregates a card's correlations into the sorted
/// JSONB projection on its `card_profiles` row.
#[sqlx::test]
async fn projection_aggregates_onto_card_profiles(pool: sqlx::PgPool) {
    let fixture = card("Test Removal").mono("W");
    let oracle_id = fixture.oracle_id().unwrap();
    seed_cards(&pool, &[fixture]).await;

    sqlx::query(
        "INSERT INTO card_oracle_tags (oracle_id, oracle_tag, source) \
         VALUES ($1, 'spot-removal', 'scryfall'), ($1, 'lifegain', 'scryfall')",
    )
    .bind(oracle_id)
    .execute(&pool)
    .await
    .unwrap();

    let repo = Postgres::from_pool(pool.clone());
    repo.refresh_card_oracle_tags().await.unwrap();

    let tags: serde_json::Value = sqlx::query_scalar(
        "SELECT cp.oracle_tags FROM card_profiles cp \
         JOIN scryfall_data sd ON sd.id = cp.scryfall_data_id WHERE sd.oracle_id = $1",
    )
    .bind(oracle_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    // jsonb_agg is ORDER BY oracle_tag, so alphabetical
    assert_eq!(tags, serde_json::json!(["lifegain", "spot-removal"]));
}

/// `derive_categories` maps an otag under a mapped root's subtree to its category:
/// a card tagged `spot-removal` (child of `removal`) derives category `removal`.
#[sqlx::test]
async fn derive_maps_otag_subtree_to_category(pool: sqlx::PgPool) {
    let removal_id = Uuid::from_u128(0x100);
    let spot_id = Uuid::from_u128(0x101);
    sqlx::query("INSERT INTO oracle_tags (id, slug, label) VALUES ($1, 'removal', 'Removal')")
        .bind(removal_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO oracle_tags (id, slug, label, parent_ids) \
         VALUES ($1, 'spot-removal', 'Spot removal', ARRAY[$2]::uuid[])",
    )
    .bind(spot_id)
    .bind(removal_id)
    .execute(&pool)
    .await
    .unwrap();

    let fixture = card("Test Removal").mono("W");
    let oracle_id = fixture.oracle_id().unwrap();
    seed_cards(&pool, &[fixture]).await;
    sqlx::query(
        "INSERT INTO card_oracle_tags (oracle_id, oracle_tag, source) \
         VALUES ($1, 'spot-removal', 'scryfall')",
    )
    .bind(oracle_id)
    .execute(&pool)
    .await
    .unwrap();

    derive_categories(&mut pool.acquire().await.unwrap())
        .await
        .unwrap();

    let cats: serde_json::Value = sqlx::query_scalar(
        "SELECT cp.card_roles FROM card_profiles cp \
         JOIN scryfall_data sd ON sd.id = cp.scryfall_data_id WHERE sd.oracle_id = $1",
    )
    .bind(oracle_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(cats, serde_json::json!(["removal"]));
}

/// `derive_categories` adds `tokens` for any card whose `all_parts` has a token component.
#[sqlx::test]
async fn derive_tokens_from_all_parts(pool: sqlx::PgPool) {
    let fixture = card("Token Maker").mono("G");
    let oracle_id = fixture.oracle_id().unwrap();
    seed_cards(&pool, &[fixture]).await;
    sqlx::query(
        "UPDATE scryfall_data SET all_parts = '[{\"component\":\"token\",\"name\":\"Goblin\"}]'::jsonb \
         WHERE oracle_id = $1",
    )
    .bind(oracle_id)
    .execute(&pool)
    .await
    .unwrap();

    derive_categories(&mut pool.acquire().await.unwrap())
        .await
        .unwrap();

    let cats: serde_json::Value = sqlx::query_scalar(
        "SELECT cp.card_roles FROM card_profiles cp \
         JOIN scryfall_data sd ON sd.id = cp.scryfall_data_id WHERE sd.oracle_id = $1",
    )
    .bind(oracle_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(cats, serde_json::json!(["tokens"]));
}

/// `derive_card_categories` combines the otag-derived category with a merged
/// heuristic-gap category: a card tagged `spot-removal` (→ `removal` via otags)
/// whose text grants protection ends up with both `removal` and `protection`.
#[sqlx::test]
async fn derive_card_categories_combines_otags_and_gaps(pool: sqlx::PgPool) {
    let removal_id = Uuid::from_u128(0x200);
    let spot_id = Uuid::from_u128(0x201);
    sqlx::query("INSERT INTO oracle_tags (id, slug, label) VALUES ($1, 'removal', 'Removal')")
        .bind(removal_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO oracle_tags (id, slug, label, parent_ids) \
         VALUES ($1, 'spot-removal', 'Spot removal', ARRAY[$2]::uuid[])",
    )
    .bind(spot_id)
    .bind(removal_id)
    .execute(&pool)
    .await
    .unwrap();

    let fixture = card("Combo").mono("W");
    let oracle_id = fixture.oracle_id().unwrap();
    seed_cards(&pool, &[fixture]).await;
    sqlx::query(
        "INSERT INTO card_oracle_tags (oracle_id, oracle_tag, source) \
         VALUES ($1, 'spot-removal', 'scryfall')",
    )
    .bind(oracle_id)
    .execute(&pool)
    .await
    .unwrap();
    // text triggers the Protection gap heuristic
    sqlx::query(
        "UPDATE scryfall_data SET oracle_text = 'Target creature gains protection from red.' \
         WHERE oracle_id = $1",
    )
    .bind(oracle_id)
    .execute(&pool)
    .await
    .unwrap();

    let service = Service::new(Postgres::from_pool(pool.clone()));
    let (_otag_rows, merges) = service.derive_card_categories(100).await.unwrap();
    assert_eq!(merges, 1, "the one card should get a straggler merge");

    let value: serde_json::Value = sqlx::query_scalar(
        "SELECT cp.card_roles FROM card_profiles cp \
         JOIN scryfall_data sd ON sd.id = cp.scryfall_data_id WHERE sd.oracle_id = $1",
    )
    .bind(oracle_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let cats: Vec<String> = serde_json::from_value(value).unwrap();
    assert_eq!(cats.len(), 2, "removal (otag) + protection (gap): {cats:?}");
    assert!(cats.contains(&"removal".to_string()));
    assert!(cats.contains(&"protection".to_string()));
}

/// `fetch_oracle_tags` returns the catalog ordered by slug, with `parent_ids`
/// resolved to parent slugs and null descriptions preserved.
#[sqlx::test]
async fn fetch_oracle_tags_returns_catalog_with_parent_slugs(pool: sqlx::PgPool) {
    let removal_id = Uuid::from_u128(0x300);
    let spot_id = Uuid::from_u128(0x301);
    sqlx::query(
        "INSERT INTO oracle_tags (id, slug, label, description) \
         VALUES ($1, 'removal', 'Removal', 'Removes stuff')",
    )
    .bind(removal_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO oracle_tags (id, slug, label, parent_ids) \
         VALUES ($1, 'spot-removal', 'Spot removal', ARRAY[$2]::uuid[])",
    )
    .bind(spot_id)
    .bind(removal_id)
    .execute(&pool)
    .await
    .unwrap();

    let repo = Postgres::from_pool(pool.clone());
    let tags = repo.fetch_oracle_tags().await.unwrap();

    // ordered by slug: removal, then spot-removal
    assert_eq!(tags.len(), 2);
    assert_eq!(tags[0].slug, "removal");
    assert_eq!(tags[0].label, "Removal");
    assert_eq!(tags[0].description.as_deref(), Some("Removes stuff"));
    assert_eq!(tags[0].parent_slugs, Vec::<String>::new());

    assert_eq!(tags[1].slug, "spot-removal");
    assert_eq!(tags[1].description, None);
    assert_eq!(tags[1].parent_slugs, vec!["removal".to_string()]);
}

/// `refresh_oracle_tag_groups` buckets a card's tags under their role and drops
/// noise + role-less tags into `other_oracle_tags` (noise stripped).
#[sqlx::test]
async fn grouping_buckets_tags_under_roles_and_other(pool: sqlx::PgPool) {
    let removal_id = Uuid::from_u128(0x400);
    let spot_id = Uuid::from_u128(0x401);
    sqlx::query("INSERT INTO oracle_tags (id, slug, label) VALUES ($1, 'removal', 'Removal')")
        .bind(removal_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO oracle_tags (id, slug, label, parent_ids) \
         VALUES ($1, 'spot-removal', 'Spot removal', ARRAY[$2]::uuid[])",
    )
    .bind(spot_id)
    .bind(removal_id)
    .execute(&pool)
    .await
    .unwrap();

    let fixture = card("Grouped").mono("W");
    let oracle_id = fixture.oracle_id().unwrap();
    seed_cards(&pool, &[fixture]).await;
    // spot-removal → role removal; scry → other (functional, no role);
    // alliteration → dropped (noise pattern).
    sqlx::query(
        "INSERT INTO card_oracle_tags (oracle_id, oracle_tag, source) VALUES \
         ($1, 'spot-removal', 'scryfall'), ($1, 'scry', 'scryfall'), ($1, 'alliteration', 'scryfall')",
    )
    .bind(oracle_id)
    .execute(&pool)
    .await
    .unwrap();

    let repo = Postgres::from_pool(pool.clone());
    repo.refresh_oracle_tag_groups().await.unwrap();

    let (by_role, other): (serde_json::Value, serde_json::Value) = sqlx::query_as(
        "SELECT cp.oracle_tags_by_role, cp.other_oracle_tags FROM card_profiles cp \
         JOIN scryfall_data sd ON sd.id = cp.scryfall_data_id WHERE sd.oracle_id = $1",
    )
    .bind(oracle_id)
    .fetch_one(&pool)
    .await
    .unwrap();

    assert_eq!(by_role, serde_json::json!({ "removal": ["spot-removal"] }));
    // scry is functional-but-role-less → other; alliteration noise dropped.
    assert_eq!(other, serde_json::json!(["scry"]));
}

/// A card with no correlations projects to an empty array (LEFT JOIN + COALESCE).
#[sqlx::test]
async fn projection_untagged_card_is_empty(pool: sqlx::PgPool) {
    let fixture = card("No Tags").mono("U");
    let oracle_id = fixture.oracle_id().unwrap();
    seed_cards(&pool, &[fixture]).await;

    let repo = Postgres::from_pool(pool.clone());
    repo.refresh_card_oracle_tags().await.unwrap();

    let tags: serde_json::Value = sqlx::query_scalar(
        "SELECT cp.oracle_tags FROM card_profiles cp \
         JOIN scryfall_data sd ON sd.id = cp.scryfall_data_id WHERE sd.oracle_id = $1",
    )
    .bind(oracle_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tags, serde_json::json!([]));
}

/// The sync-time overlay writes our authored `ORACLE_TAG_DESCRIPTIONS` over
/// whatever Scryfall shipped: an authored slug is served with OUR text, and a
/// slug we don't author keeps Scryfall's. Exercises overlay (in `sync_oracle_tags`)
/// + serve (in `fetch_oracle_tags`) end to end, the pipeline the dictionary reads.
#[sqlx::test]
async fn sync_overlays_authored_descriptions(pool: sqlx::PgPool) {
    let repo = Postgres::from_pool(pool.clone());
    // A real authored entry: the overlay must REPLACE Scryfall's text with ours.
    let (authored_slug, our_desc) = ORACLE_TAG_DESCRIPTIONS[0];
    // A slug absent from the const: Scryfall's text must pass through untouched.
    let passthrough_slug = "zzz-unauthored-test-tag";
    let passthrough_desc = "Scryfall's own words";
    let card = Uuid::from_u128(0xf);

    repo.sync_oracle_tags(
        &[
            tag(
                0x1,
                authored_slug,
                Some("scryfall placeholder, should be overwritten"),
                &[card],
            ),
            tag(0x2, passthrough_slug, Some(passthrough_desc), &[card]),
        ],
        None,
    )
    .await
    .unwrap();

    let served = repo.fetch_oracle_tags().await.unwrap();
    let desc_of = |slug: &str| {
        served
            .iter()
            .find(|t| t.slug == slug)
            .unwrap()
            .description
            .clone()
    };

    assert_eq!(
        desc_of(authored_slug).as_deref(),
        Some(our_desc),
        "overlay replaces Scryfall's description with our authored text"
    );
    assert_eq!(
        desc_of(passthrough_slug).as_deref(),
        Some(passthrough_desc),
        "a slug we don't author keeps Scryfall's description"
    );
}

#[sqlx::test]
async fn a_failed_unknown_slug_check_returns_its_own_error(pool: sqlx::PgPool) {
    // Once the descriptions are written the tables can't be found, so the next statement, the
    // check for unknown slugs, is the one that fails.
    for sql in [
        "CREATE FUNCTION lose_the_tables() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN PERFORM set_config('search_path', 'pg_catalog', true); RETURN NULL; END $$",
        "CREATE TRIGGER lose_the_tables AFTER UPDATE ON oracle_tags \
         FOR EACH STATEMENT EXECUTE FUNCTION lose_the_tables()",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }
    let repo = Postgres::from_pool(pool);
    let tags = [tag(0x1, "removal", None, &[Uuid::from_u128(0xa)])];

    let error = repo.sync_oracle_tags(&tags, None).await.unwrap_err();
    let error = format!("{error:#}");
    assert!(
        error.contains("relation \"oracle_tags\" does not exist"),
        "the statement that failed is the one reported: {error}"
    );
}
