//! A changed username or email is written to the browser's stored session, not only the one in
//! memory, so a reload still shows it.

/// The Change username and Change email drawers' source.
const CHANGE_FIELD: &str = include_str!("../src/lib/inbound/screens/account/change_field.rs");

#[test]
fn a_changed_username_or_email_is_stored() {
    let (_, landed) = CHANGE_FIELD
        .split_once("latest.user = user;")
        .expect("the drawer puts the changed user in the session");
    let (kept, _) = landed
        .split_once("session.set(")
        .expect("the drawer sets the session");
    assert!(
        kept.contains("SessionStore::browser().infallible_save(&latest);"),
        "the session is set without being stored:{kept}"
    );
}
