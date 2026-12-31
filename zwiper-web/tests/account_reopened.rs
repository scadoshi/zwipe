//! An Account drawer opened again while its last save or reset link is still out stays open, with
//! what was typed, when that reply lands.

#![expect(
    clippy::expect_used,
    reason = "a test: a missing piece of source fails it"
)]

/// The Change username and Change email drawers' source.
const CHANGE_FIELD: &str = include_str!("../src/lib/inbound/screens/account/change_field.rs");
/// The Change password drawer's source.
const CHANGE_PASSWORD: &str = include_str!("../src/lib/inbound/screens/account/change_password.rs");

/// Opens the block that runs only while the drawer hasn't been opened or closed since the send.
const SAME_OPENING: &str = "if *opening.peek() == sent_in {";

/// Each request `source` sends: the text just before it, and its body.
fn requests(source: &str) -> Vec<(&str, &str)> {
    source
        .match_indices("spawn(async move {")
        .map(|(at, _)| {
            let (before, rest) = source.split_at(at);
            let (body, _) = rest
                .split_once("\n        });\n")
                .expect("the request's block ends");
            (before, body)
        })
        .collect()
}

/// `body` without its [`SAME_OPENING`] blocks.
fn outside_same_opening(body: &str) -> String {
    let mut kept = String::new();
    let mut closing: Option<String> = None;
    for line in body.lines() {
        if let Some(close) = &closing {
            if line == close {
                closing = None;
            }
        } else if line.trim() == SAME_OPENING {
            closing = Some(line.replace(SAME_OPENING, "}"));
        } else {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept
}

#[test]
fn a_late_reply_leaves_a_reopened_drawer_alone() {
    for (name, source, count) in [
        ("change_field", CHANGE_FIELD, 1),
        ("change_password", CHANGE_PASSWORD, 2),
    ] {
        let sent = requests(source);
        assert_eq!(sent.len(), count, "{name}'s requests");
        for (before, body) in sent {
            assert!(
                before
                    .trim_end()
                    .ends_with("let sent_in = *opening.peek();"),
                "{name} sends without noting which opening it is"
            );
            assert!(
                body.contains("open.set(false);"),
                "{name} closes on success"
            );
            let always = outside_same_opening(body);
            for touched in [
                "open.set(",
                "clear()",
                "value.set(",
                "password.set(",
                "submit_attempted.set(",
            ] {
                assert!(
                    !always.contains(touched),
                    "{name} runs {touched} on a drawer opened again since"
                );
            }
        }
    }
}

#[test]
fn every_open_and_close_counts_as_a_new_opening() {
    for (name, source) in [
        ("change_field", CHANGE_FIELD),
        ("change_password", CHANGE_PASSWORD),
    ] {
        let (_, effect) = source
            .split_once("let _open = open();")
            .expect("the drawer starts over as it opens or closes");
        let (effect, _) = effect.split_once("});").expect("the effect ends");
        assert!(
            effect.contains("opening.set(last.wrapping_add(1));"),
            "{name} does not count its openings:{effect}"
        );
    }
}
