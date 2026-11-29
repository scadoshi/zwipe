//! The plans the collection leans on, checked with EXPLAIN against a migrated database that
//! autovacuum hasn't analyzed since: "In my collection" probes `collection_cards_owned` for the
//! searching user's oracle id, and the import finds printings by name through
//! `idx_scryfall_data_lower_name`, neither by walking its table. A migration that leaves the
//! planner on a guess shows here as a sequential scan.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]

mod common;

use common::{card, seed_cards};
use serde_json::Value;
use uuid::Uuid;

/// Users whose collections share the table, so the probe has other users' rows to skip.
const USERS: u32 = 4;

/// Rows each user holds.
const ROWS_PER_USER: u32 = 1_000;

/// The plan nodes of `statement` with `binds`, as EXPLAIN's JSON lists them, flattened.
async fn plan_nodes(pool: &sqlx::PgPool, statement: &str, binds: &[Uuid]) -> Vec<Value> {
    let explain = format!("EXPLAIN (FORMAT JSON) {statement}");
    let mut query = sqlx::query_scalar::<_, Value>(sqlx::AssertSqlSafe(explain));
    for bind in binds {
        query = query.bind(bind);
    }
    let plan = query.fetch_one(pool).await.unwrap();
    let mut nodes = Vec::new();
    let mut todo: Vec<Value> = plan
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p.get("Plan").cloned())
        .collect();
    while let Some(node) = todo.pop() {
        if let Some(children) = node.get("Plans").and_then(Value::as_array) {
            todo.extend(children.iter().cloned());
        }
        nodes.push(node);
    }
    nodes
}

/// Whether any node of `nodes` reads `index`.
fn reads_index(nodes: &[Value], index: &str) -> bool {
    nodes
        .iter()
        .any(|n| n.get("Index Name").and_then(Value::as_str) == Some(index))
}

/// Whether any node of `nodes` walks `table` whole.
fn walks(nodes: &[Value], table: &str) -> bool {
    nodes.iter().any(|n| {
        n.get("Node Type").and_then(Value::as_str) == Some("Seq Scan")
            && n.get("Relation Name").and_then(Value::as_str) == Some(table)
    })
}

#[sqlx::test]
async fn in_my_collection_probes_the_owned_index_not_the_table(pool: sqlx::PgPool) {
    let printings: Vec<common::CardFixture> = (0..ROWS_PER_USER)
        .map(|i| card(&format!("Plan Owned {i:04}")))
        .collect();
    seed_cards(&pool, &printings).await;
    let mut users = Vec::new();
    for u in 0..USERS {
        let user: Uuid = sqlx::query_scalar(
            "INSERT INTO users (username, email, password_hash) VALUES ($1, $2, 'x') RETURNING id",
        )
        .bind(format!("planner{u}"))
        .bind(format!("planner{u}@example.com"))
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO collection_cards (user_id, scryfall_data_id, oracle_id, finish, quantity) \
             SELECT $1, sd.id, sd.oracle_id, 'nonfoil', 1 FROM scryfall_data sd \
             WHERE sd.name LIKE 'Plan Owned %'",
        )
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
        users.push(user);
    }
    let (Some(user), Some(oracle)) = (
        users.first().copied(),
        printings.first().and_then(common::CardFixture::oracle_id),
    ) else {
        panic!("seeded users and printings");
    };

    // The probe the card search adds for "In my collection", one candidate's oracle id at a time.
    let nodes = plan_nodes(
        &pool,
        "SELECT 1 FROM collection_cards cc WHERE cc.user_id = $1 AND cc.oracle_id = $2",
        &[user, oracle],
    )
    .await;
    assert!(
        reads_index(&nodes, "collection_cards_owned"),
        "the owned probe reads collection_cards_owned: {nodes:#?}"
    );
    assert!(
        !walks(&nodes, "collection_cards"),
        "the owned probe never walks the table: {nodes:#?}"
    );
}

#[sqlx::test]
async fn the_import_finds_printings_by_name_through_the_lower_name_index(pool: sqlx::PgPool) {
    let printings: Vec<common::CardFixture> = (0..ROWS_PER_USER)
        .map(|i| card(&format!("Plan Named {i:04}")))
        .collect();
    seed_cards(&pool, &printings).await;

    let nodes = plan_nodes(
        &pool,
        "SELECT id FROM scryfall_data WHERE lower(name) = lower('Plan Named 0042')",
        &[],
    )
    .await;
    assert!(
        reads_index(&nodes, "idx_scryfall_data_lower_name"),
        "a name lookup reads idx_scryfall_data_lower_name: {nodes:#?}"
    );
    assert!(
        !walks(&nodes, "scryfall_data"),
        "a name lookup never walks the catalog: {nodes:#?}"
    );
}
