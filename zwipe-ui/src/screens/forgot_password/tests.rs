use super::*;
use crate::account::{EMAIL_REQUIRED, INVALID_EMAIL};

fn typed(email: &str) -> State {
    let mut state = State::new();
    assert_eq!(state.update(Action::EditEmail(email.to_owned())), []);
    state
}

/// A send for `state`, with the ticket it holds.
fn send(state: &mut State) -> Ticket {
    let effects = state.update(Action::Submit);
    let [Effect::RequestReset { ticket, .. }] = effects.as_slice() else {
        panic!("Submit sends: {effects:?}");
    };
    *ticket
}

#[test]
fn a_new_screen_shows_the_form_with_no_line() {
    let state = State::new();
    assert_eq!(state.error(), None);
    assert!(!state.is_loading());
    assert!(state.sent_line().is_none());
}

#[test]
fn any_address_typed_is_left_to_the_server() {
    let mut state = typed("nope");
    assert_eq!(
        state.error(),
        None,
        "an existing account's address is not judged here"
    );
    assert_eq!(state.update(Action::EditEmail(String::new())), []);
    assert_eq!(state.error(), None, "an emptied field waits for a send");
}

#[test]
fn a_failing_submit_shows_the_line_and_sends_nothing() {
    let mut state = State::new();
    assert_eq!(state.update(Action::Submit), []);
    assert_eq!(state.error().as_deref(), Some(EMAIL_REQUIRED));
    assert!(!state.is_loading());
}

#[test]
fn a_send_with_no_address_in_it_says_so_and_asks_for_nothing() {
    for bad in ["nope", "@", "@zwipe.net", "me@", " me@ "] {
        let mut state = typed(bad);
        assert_eq!(state.update(Action::Submit), [], "{bad:?}");
        assert_eq!(state.error().as_deref(), Some(INVALID_EMAIL), "{bad:?}");
        assert!(state.submit_held(), "{bad:?}");
        assert!(state.sent_line().is_none(), "{bad:?}");
        assert_eq!(state.update(Action::EditEmail("a@b.co".to_owned())), []);
        assert_eq!(state.error(), None, "the line goes as the address is fixed");
        let _ticket = send(&mut state);
    }
}

#[test]
fn an_address_older_rules_took_still_asks_for_its_link() {
    for address in ["me@localhost", "me@[127.0.0.1]", "\"me@home\"@zwipe.net"] {
        let mut state = typed(address);
        let _ticket = send(&mut state);
        assert_eq!(state.error(), None, "{address:?}");
    }
}

#[test]
fn the_email_is_sent_as_typed() {
    let mut state = typed(" a@b.co");
    assert!(matches!(
        state.update(Action::Submit).as_slice(),
        [Effect::RequestReset { email, .. }] if email == " a@b.co"
    ));
    let mut state = typed("a@b.co");
    assert!(matches!(
        state.update(Action::Submit).as_slice(),
        [Effect::RequestReset { email, .. }] if email == "a@b.co"
    ));
    assert!(state.is_loading());
}

/// The effects a request that goes in with `email` returns: Login's prefill alone, the form
/// giving way to Check your email in place.
fn leaves_for_login(email: &str) -> Vec<Effect> {
    vec![Effect::Prefill(email.to_owned())]
}

#[test]
fn a_request_that_goes_in_prefills_login_and_shows_check_your_email() {
    let mut state = typed("a@b.co");
    let ticket = send(&mut state);
    assert_eq!(
        state.update(Action::EditEmail("c@d.co".to_owned())),
        [],
        "typing after a send"
    );
    assert_eq!(
        state.update(Action::Sent { ticket }),
        leaves_for_login("a@b.co"),
        "the address sent, not the one typed since"
    );
    assert!(state.sent_line().is_some());
    assert!(!state.is_loading());
    assert_eq!(state.sent_line(), Some(SentLine::reset("a@b.co")));
    assert_eq!(state.update(Action::Submit), [], "the form is gone");
    assert_eq!(
        state.update(Action::Back),
        [Effect::Navigate(Destination::Login)],
        "Back to log in goes to Login in this screen's place"
    );
}

#[test]
fn a_failed_request_frees_the_send_and_keeps_the_form() {
    let mut state = typed("a@b.co");
    let ticket = send(&mut state);
    assert_eq!(
        state.update(Action::Failed {
            ticket,
            message: "Server error".to_owned()
        }),
        []
    );
    assert_eq!(
        state.failure(),
        Some("Server error"),
        "said under the email"
    );
    assert!(!state.is_loading());
    assert!(state.sent_line().is_none());
}

#[test]
fn a_send_while_one_is_out_does_nothing() {
    let mut state = typed("a@b.co");
    let first = send(&mut state);
    assert_eq!(
        state.update(Action::Submit),
        [],
        "Enter in the field while a request is out"
    );
    assert!(state.is_loading());
    assert_eq!(
        state.update(Action::Sent { ticket: first }),
        leaves_for_login("a@b.co")
    );
}

#[test]
fn after_a_failure_only_the_new_request_s_reply_lands() {
    let mut state = typed("a@b.co");
    let first = send(&mut state);
    assert_eq!(
        state.update(Action::Failed {
            ticket: first,
            message: "Server error".to_owned()
        }),
        []
    );
    assert!(!state.is_loading());
    let second = send(&mut state);
    assert_ne!(first, second);
    assert_eq!(state.update(Action::Sent { ticket: first }), []);
    assert_eq!(
        state.update(Action::Sent { ticket: second }),
        leaves_for_login("a@b.co")
    );
    assert_eq!(
        state.update(Action::Sent { ticket: second }),
        [],
        "a repeated reply lands twice"
    );
}

#[test]
fn a_late_reply_is_ignored() {
    let mut state = typed("a@b.co");
    let ticket = send(&mut state);
    assert_eq!(
        state.update(Action::Failed {
            ticket,
            message: "Server error".to_owned()
        }),
        []
    );
    let before = state.clone();
    assert_eq!(state.update(Action::Sent { ticket }), []);
    assert_eq!(state, before, "a reply already settled lands again");
    let stranger = Generation::default().next_ticket();
    let mut idle = typed("a@b.co");
    assert_eq!(idle.update(Action::Sent { ticket: stranger }), []);
    assert!(idle.sent_line().is_none(), "a reply to nothing sent leaves");
}

#[test]
fn back_goes_back_even_while_a_request_is_out() {
    let mut state = typed("a@b.co");
    send(&mut state);
    assert_eq!(
        state.update(Action::Back),
        vec![Effect::Navigate(Destination::Previous)]
    );
}

#[test]
fn create_profile_goes_to_register() {
    let mut state = State::new();
    assert_eq!(
        state.update(Action::CreateProfile),
        vec![Effect::Navigate(Destination::Register)]
    );
}

#[test]
fn the_copy_matches_the_app() {
    assert_eq!(
        [TITLE, EMAIL, BACK, SEND, CREATE_ACCOUNT],
        [
            "Forgot password",
            "Email",
            "Back to log in",
            "Send reset link",
            "Create account",
        ]
    );
}

#[test]
fn the_email_error_holds_send_while_it_shows() {
    let mut state = typed("me@zwipe.net");
    assert!(!state.submit_held());
    assert_eq!(state.update(Action::EditEmail("   ".to_owned())), []);
    assert!(state.submit_held());
}

#[test]
fn send_waits_for_the_email_to_hold_text() {
    let mut state = State::new();
    assert!(!state.is_filled());
    assert_eq!(state.update(Action::EditEmail("a".to_owned())), []);
    assert!(state.is_filled());
    assert_eq!(state.update(Action::EditEmail(String::new())), []);
    assert!(!state.is_filled());
}
