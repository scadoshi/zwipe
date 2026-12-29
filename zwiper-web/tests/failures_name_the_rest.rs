//! A failed clear, skip, email, password or account deletion says what failed, on the web and in
//! the app, and so does an undone quantity change in the app. A connection error, a wrong
//! password and the server's own reason keep their words.

use zwipe_client::ClientError;
use zwipe_ui::screens::account::{DELETE_FAILED, EMAIL_FAILED, PASSWORD_FAILED};

/// Each source, and the calls in it with the words their failure falls back to.
const NAMED: [(&str, &str, &[&str]); 9] = [
    (
        "Clear maybeboard on the web",
        include_str!("../src/lib/inbound/screens/commanders/maybeboard.rs"),
        &["\"clear_commander_maybeboard\",|e|e.user_message_or(maybeboard_model::CLEAR_FAILED)"],
    ),
    (
        "Suggested on the web",
        include_str!("../src/lib/inbound/screens/playstyle/suggestions.rs"),
        &[
            "\"dismiss_commander\",|e|e.user_message_or(&failed)",
            "\"clear_commander_dismissals\",|e|e.user_message_or(suggested::CLEAR_SKIPS_FAILED)",
        ],
    ),
    (
        "Suggested in the app",
        include_str!("../../zwiper/src/lib/inbound/screens/commanders/suggested.rs"),
        &[
            "\"dismiss_commander\",|e|e.user_message_or(&failed)",
            "\"clear_commander_dismissals\",|e|e.user_message_or(model::CLEAR_SKIPS_FAILED)",
        ],
    ),
    (
        "Change email on the web",
        include_str!("../src/lib/inbound/screens/account/change_field.rs"),
        &["\"change_email\",|e|e.password_message_or(EMAIL_FAILED)"],
    ),
    (
        "Change password on the web",
        include_str!("../src/lib/inbound/screens/account/change_password.rs"),
        &["e.password_message_or(PASSWORD_FAILED)"],
    ),
    (
        "Delete account on the web",
        include_str!("../src/lib/inbound/screens/account/delete_account.rs"),
        &["\"delete_account\",|e|e.password_message_or(DELETE_FAILED)"],
    ),
    (
        "Account in the app",
        include_str!("../../zwiper/src/lib/inbound/screens/account/driver.rs"),
        &[
            "\"change_email\",|e|e.password_message_or(EMAIL_FAILED)",
            "message:e.password_message_or(PASSWORD_FAILED)",
            "\"delete_account\",|e|e.password_message_or(DELETE_FAILED)",
        ],
    ),
    (
        "A deck's Undo in the app",
        include_str!("../../zwiper/src/lib/inbound/screens/deck/card/view.rs"),
        &[
            "matches!(op,Op::Undo|Op::UndoQuantity){e.user_message_or(UNDO_FAILED)",
            "\"flush_quantity\",|e|failure(op,e)",
        ],
    ),
    (
        "Commanders in the app",
        include_str!("../../zwiper/src/lib/inbound/screens/commanders/mod.rs"),
        &["e.user_message_or(&f)"],
    ),
];

#[test]
fn the_rest_of_the_failures_name_what_failed() {
    for (screen, source, calls) in NAMED {
        let source: String = source.split_whitespace().collect();
        for call in calls {
            assert!(source.contains(call), "{screen} has {call}");
        }
    }
}

#[test]
fn a_known_reason_keeps_its_words() {
    for failed in [EMAIL_FAILED, PASSWORD_FAILED, DELETE_FAILED] {
        assert_eq!(
            ClientError::InternalServerError(String::new()).password_message_or(failed),
            failed
        );
        assert_eq!(
            ClientError::Conflict("that email is taken".to_owned()).password_message_or(failed),
            "That email is taken"
        );
    }
}
