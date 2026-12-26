//! Import keeps the parentheses that belong to a card's own name, and still finds a card whose
//! line carries a note in parentheses that no card has.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

mod common;

use axum::http::StatusCode;
use common::{TestApp, card, seed_cards};
use serde_json::json;
use zwipe_core::http::paths::import_deck_cards_route;

#[sqlx::test]
async fn a_name_with_parentheses_resolves_and_a_note_in_them_is_ignored(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    let (token, _) = app.register_verified("parens").await;
    let deck_id = app.create_deck(&token, "Parens Deck", "commander").await;
    seed_cards(
        &pool,
        &[
            card("Erase"),
            card("Erase (Not the Urza's Legacy One)"),
            card("B.F.M. (Big Furry Monster)"),
            card("Hazmat Suit (Used)"),
            card("Sol Ring"),
            card("Opt"),
        ],
    )
    .await;

    for (line, name) in [
        ("1 Erase", "Erase"),
        (
            "1 Erase (Not the Urza's Legacy One)",
            "Erase (Not the Urza's Legacy One)",
        ),
        (
            "1x B.F.M. (Big Furry Monster) (ugl) 28 *F* [Creature]",
            "B.F.M. (Big Furry Monster)",
        ),
        ("1 Hazmat Suit (Used)", "Hazmat Suit (Used)"),
        ("1 Hazmat Suit (Used) (UST) 57", "Hazmat Suit (Used)"),
        ("1 Sol Ring (Extended Art)", "Sol Ring"),
        ("1 Sol Ring (Extended Art) (CMM) 400", "Sol Ring"),
        ("1 Sol Ring (C21) (foil)", "Sol Ring"),
        ("1 Opt (not a set) 5", "Opt"),
        ("1 Opt (xln", "Opt"),
    ] {
        let (status, body) = app
            .post(
                &import_deck_cards_route(deck_id),
                json!({ "text": line }),
                Some(&token),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "import {line:?}: {body}");
        assert_eq!(body["unresolved"], json!([]), "import {line:?}: {body}");
        assert_eq!(body["imported"][0]["name"], name, "import {line:?}: {body}");
    }
}
