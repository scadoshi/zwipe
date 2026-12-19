use super::*;
use crate::account::PASSWORDS_DIFFER;

const GOOD: &str = "Abcdef1!";

fn type_in(state: &mut State, field: Field, value: &str) {
    let action = match field {
        Field::Username => Action::EditUsername(value.to_owned()),
        Field::Email => Action::EditEmail(value.to_owned()),
        Field::Password => Action::EditPassword(Password::new(value)),
        Field::ConfirmPassword => Action::EditConfirm(Password::new(value)),
    };
    assert_eq!(state.update(action), [], "typing does nothing else");
}

/// Moves focus out of `field`.
fn leave(state: &mut State, field: Field) {
    assert_eq!(
        state.update(Action::Left(field)),
        [],
        "leaving does nothing else"
    );
}

/// A form whose four fields pass.
fn filled() -> State {
    let mut state = State::new();
    type_in(&mut state, Field::Username, "newbie");
    type_in(&mut state, Field::Email, " newbie@zwipe.net ");
    type_in(&mut state, Field::Password, GOOD);
    type_in(&mut state, Field::ConfirmPassword, GOOD);
    state
}

/// A filled form whose registration is out, with the ticket it holds.
fn sending() -> (State, Ticket) {
    let mut state = filled();
    let effects = state.update(Action::Submit);
    let [Effect::Register { ticket, .. }] = effects.as_slice() else {
        panic!("Submit sends: {effects:?}");
    };
    (state, *ticket)
}

fn errors(state: &State) -> [Option<String>; 4] {
    Field::ALL.map(|field| state.error(field))
}

#[test]
fn a_new_screen_shows_no_lines_and_is_idle() {
    let state = State::new();
    assert_eq!(errors(&state), [None, None, None, None]);
    assert!(!state.is_loading());
    assert_eq!(state.submit_label(), CREATE_ACCOUNT);
}

#[test]
fn a_field_shows_its_line_once_left_then_follows_its_text() {
    let mut state = State::new();
    type_in(&mut state, Field::Username, "ab");
    assert_eq!(state.error(Field::Username), None, "still typing in it");
    leave(&mut state, Field::Username);
    assert_eq!(
        state.error(Field::Username).as_deref(),
        Some("Must be at least 3 characters long")
    );
    type_in(&mut state, Field::Username, "abc");
    assert_eq!(state.error(Field::Username), None, "live once shown");
    type_in(&mut state, Field::Username, "ab");
    assert_eq!(
        state.error(Field::Username).as_deref(),
        Some("Must be at least 3 characters long"),
        "and back again"
    );
    assert_eq!(state.error(Field::Email), None, "untouched");
    type_in(&mut state, Field::Email, "me.zwipe.net");
    assert_eq!(state.error(Field::Email), None, "not left yet");
    leave(&mut state, Field::Email);
    assert_eq!(
        state.error(Field::Email).as_deref(),
        Some("Enter a valid email address")
    );
    type_in(&mut state, Field::Username, "");
    type_in(&mut state, Field::Email, "");
    assert_eq!(
        state.error(Field::Username),
        None,
        "an emptied field waits for a submit"
    );
    assert_eq!(
        state.error(Field::Email),
        None,
        "an emptied field waits for a submit"
    );
}

#[test]
fn a_showing_error_holds_submit_the_password_s_too() {
    let mut state = State::new();
    assert!(!state.submit_held());
    type_in(&mut state, Field::Email, "me.zwipe.net");
    assert!(state.submit_held());
    type_in(&mut state, Field::Email, "me@zwipe.net");
    assert!(!state.submit_held());
    type_in(&mut state, Field::Password, "abcdef1!");
    assert_eq!(state.error(Field::Password), None, "not left yet");
    assert!(state.submit_held(), "held before the line shows");
    leave(&mut state, Field::Password);
    assert_eq!(
        state.error(Field::Password).as_deref(),
        Some("Must have at least one uppercase letter"),
        "the missing rule shows once left"
    );
    assert!(state.submit_held());
    type_in(&mut state, Field::Password, GOOD);
    type_in(&mut state, Field::ConfirmPassword, GOOD);
    assert_eq!(state.error(Field::Password), None);
    assert!(!state.submit_held());
}

#[test]
fn a_submit_with_a_password_that_breaks_a_rule_sends_nothing() {
    let mut state = filled();
    type_in(&mut state, Field::Password, "Abcdefg1");
    type_in(&mut state, Field::ConfirmPassword, "Abcdefg1");
    assert_eq!(state.update(Action::Submit), []);
    assert!(!state.is_loading());
}

#[test]
fn the_email_is_checked_trimmed() {
    let mut state = State::new();
    type_in(&mut state, Field::Email, "  me@zwipe.net ");
    assert_eq!(state.error(Field::Email), None);
}

#[test]
fn leaving_the_confirmation_says_the_mismatch_under_it() {
    let mut state = State::new();
    type_in(&mut state, Field::ConfirmPassword, "x");
    assert_eq!(state.error(Field::ConfirmPassword), None, "still typing");
    leave(&mut state, Field::ConfirmPassword);
    assert_eq!(
        state.error(Field::ConfirmPassword).as_deref(),
        Some("Passwords do not match")
    );
    assert_eq!(
        state.error(Field::Password),
        None,
        "the password has no line"
    );
}

#[test]
fn a_short_confirmation_waits_until_a_submit() {
    let mut state = State::new();
    type_in(&mut state, Field::Password, GOOD);
    type_in(&mut state, Field::ConfirmPassword, "Abc");
    leave(&mut state, Field::ConfirmPassword);
    assert_eq!(state.error(Field::ConfirmPassword), None, "still typing");
    assert_eq!(
        state.error(Field::Password),
        None,
        "the mismatch shows under the confirmation"
    );
    type_in(&mut state, Field::ConfirmPassword, "Abcdef1?");
    assert_eq!(
        state.error(Field::ConfirmPassword).as_deref(),
        Some(PASSWORDS_DIFFER)
    );
    type_in(&mut state, Field::ConfirmPassword, "Abc");
    assert_eq!(state.update(Action::Submit), []);
    assert_eq!(
        state.error(Field::ConfirmPassword).as_deref(),
        Some(PASSWORDS_DIFFER),
        "judged after a submit"
    );
}

#[test]
fn leaving_an_empty_field_shows_no_line() {
    let mut state = State::new();
    for field in Field::ALL {
        leave(&mut state, field);
    }
    assert_eq!(errors(&state), [None, None, None, None]);
}

#[test]
fn a_submit_shows_every_line_without_leaving_a_field() {
    let mut state = State::new();
    type_in(&mut state, Field::Username, "ab");
    assert_eq!(state.error(Field::Username), None);
    assert_eq!(state.update(Action::Submit), []);
    assert_eq!(
        state.error(Field::Username).as_deref(),
        Some("Must be at least 3 characters long")
    );
}

#[test]
fn a_submit_with_a_failing_field_judges_every_field_and_sends_nothing() {
    let mut state = State::new();
    assert_eq!(state.update(Action::Submit), []);
    assert_eq!(
        errors(&state),
        [
            Some("Must be at least 3 characters long".to_owned()),
            Some("Email is required".to_owned()),
            Some("Password is required".to_owned()),
            None,
        ]
    );
    assert!(!state.is_loading());
}

#[test]
fn a_passing_submit_sends_the_email_trimmed() {
    let mut state = filled();
    let effects = state.update(Action::Submit);
    let [
        Effect::Register {
            username,
            email,
            password,
            ..
        },
    ] = effects.as_slice()
    else {
        panic!("Submit sends: {effects:?}");
    };
    assert_eq!(username, "newbie");
    assert_eq!(email, "newbie@zwipe.net");
    assert_eq!(password.read(), GOOD);
    assert!(state.is_loading());
    assert_eq!(state.submit_label(), CREATING);
}

#[test]
fn a_second_submit_while_one_is_out_does_nothing() {
    let (mut state, _) = sending();
    assert_eq!(state.update(Action::Submit), []);
}

#[test]
fn a_registration_that_goes_through_prefills_login_and_shows_check_your_email() {
    let (mut state, ticket) = sending();
    assert_eq!(
        state.update(Action::Back),
        [Effect::Navigate(Destination::Previous)]
    );
    type_in(&mut state, Field::Username, "changed");
    type_in(&mut state, Field::Email, "changed@example.com");
    assert_eq!(
        state.update(Action::Registered { ticket }),
        vec![Effect::Prefill("newbie".to_owned()), Effect::ClearPasswords],
        "the username sent, not the one typed since"
    );
    assert!(
        state.password.read().is_empty() && state.confirm.read().is_empty(),
        "no password stays behind Check your email"
    );
    assert!(!state.is_loading());
    assert_eq!(
        state.sent_line().map(|line| line.address),
        Some("n***@zwipe.net".to_owned())
    );
    assert_eq!(state.update(Action::Submit), [], "the form is gone");
    assert_eq!(
        state.update(Action::Back),
        [Effect::Navigate(Destination::Login)],
        "Back to log in goes to Login in this screen's place"
    );
}

fn failed(ticket: Ticket, answer: FormAnswer, message: &str) -> Action {
    Action::Failed {
        ticket,
        answer,
        message: message.to_owned(),
    }
}

#[test]
fn a_failed_registration_says_why_and_frees_the_form() {
    let (mut state, ticket) = sending();
    assert_eq!(
        state.update(failed(ticket, FormAnswer::Other, "Server error")),
        []
    );
    assert_eq!(
        state.failure(),
        Some("Server error"),
        "said under the form, not in a toast"
    );
    assert!(!state.is_loading());
    assert!(matches!(
        state.update(Action::Submit).as_slice(),
        [Effect::Register { .. }]
    ));
}

#[test]
fn a_late_reply_is_ignored() {
    let (mut state, first) = sending();
    let _ = state.update(failed(first, FormAnswer::Other, "Server error"));
    let effects = state.update(Action::Submit);
    let [Effect::Register { ticket: second, .. }] = effects.as_slice() else {
        panic!("Submit sends: {effects:?}");
    };
    let second = *second;
    assert_eq!(
        state.update(Action::Registered { ticket: first }),
        [],
        "an earlier registration's reply lands over the newer one"
    );
    assert!(state.is_loading(), "the newer registration is still out");
    assert_eq!(state.update(Action::Registered { ticket: second }).len(), 2);
    assert_eq!(
        state.update(Action::Registered { ticket: second }),
        [],
        "a repeated reply lands twice"
    );
}

#[test]
fn back_goes_back() {
    let mut state = State::new();
    assert_eq!(
        state.update(Action::Back),
        vec![Effect::Navigate(Destination::Previous)]
    );
}

#[test]
fn no_password_shows_in_debug() {
    let (state, _) = sending();
    let mut other = filled();
    let effects = other.update(Action::Submit);
    for shown in [
        format!("{state:?}"),
        format!("{effects:?}"),
        format!("{:?}", Action::EditConfirm(Password::new(GOOD))),
    ] {
        assert!(!shown.contains(GOOD), "{shown}");
    }
}

#[test]
fn the_fields_keep_the_apps_labels() {
    assert_eq!(
        Field::ALL.map(|f| (f.label(), f.is_masked())),
        [
            ("Username", false),
            ("Email", false),
            ("Password", true),
            ("Confirm password", true),
        ]
    );
}

#[test]
fn the_copy_matches_the_app() {
    assert_eq!(
        [TITLE, BACK, CREATE_ACCOUNT, CREATING],
        [
            "Create account",
            "Back to log in",
            "Create account",
            "Creating…"
        ]
    );
}

/// A registration whose answer was lost may have made the account, so the screen says to check
/// the inbox, and a retry the server turns down as a taken username says the account may exist.
#[test]
fn a_lost_registration_points_to_the_inbox_and_its_refused_retry_to_log_in() {
    let (mut state, ticket) = sending();
    assert_eq!(
        state.update(failed(ticket, FormAnswer::Network, "Connection error")),
        []
    );
    assert_eq!(
        state.failure(),
        Some(write_repeat::REGISTER_LOST),
        "said under the form, not in a toast"
    );
    let effects = state.update(Action::Submit);
    let [Effect::Register { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(
        state.update(failed(
            *ticket,
            FormAnswer::RepeatRefused,
            "Username already taken"
        )),
        []
    );
    assert_eq!(
        state.failure(),
        Some(write_repeat::REGISTER_LANDED),
        "said under the form, not in a toast"
    );
}

#[test]
fn a_taken_username_with_no_lost_try_says_so() {
    let (mut state, ticket) = sending();
    assert_eq!(
        state.update(failed(
            ticket,
            FormAnswer::RepeatRefused,
            "Username already taken"
        )),
        []
    );
    assert_eq!(
        state.failure(),
        Some("Username already taken"),
        "said under the form, not in a toast"
    );
}

/// After a lost sign-up, a retry under another username someone holds is turned down as itself.
#[test]
fn a_retry_under_another_username_is_its_own_refusal() {
    let (mut state, ticket) = sending();
    let _ = state.update(failed(ticket, FormAnswer::Network, "Connection error"));
    type_in(&mut state, Field::Username, "someone_else");
    let effects = state.update(Action::Submit);
    let [Effect::Register { ticket, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(
        state.update(failed(
            *ticket,
            FormAnswer::RepeatRefused,
            "Username already taken"
        )),
        []
    );
    assert_eq!(
        state.failure(),
        Some("Username already taken"),
        "said under the form, not in a toast"
    );
}

#[test]
fn create_account_waits_for_all_four_fields_to_hold_text() {
    assert!(!State::new().is_filled());
    assert!(filled().is_filled());
    for field in Field::ALL {
        let mut state = filled();
        type_in(&mut state, field, "");
        assert!(!state.is_filled(), "{field:?} emptied");
    }
}

#[test]
fn a_failure_clears_once_a_field_changes() {
    let (mut state, ticket) = sending();
    let _ = state.update(failed(ticket, FormAnswer::Other, "Server error"));
    assert_eq!(state.failure(), Some("Server error"));
    type_in(&mut state, Field::Username, "someone_else");
    assert_eq!(state.failure(), None);
}
