use chrono::Duration as Span;
use uuid::Uuid;
use zwipe_core::domain::user::Email;

use super::*;

fn user(verified: bool) -> User {
    let mut user = User::new(
        Uuid::nil(),
        Username::new("scotty").unwrap(),
        Email::new("scotty@zwipe.net").unwrap(),
    );
    if verified {
        user.email_verified_at = Some(Utc::now());
    }
    user
}

/// A screen opened for an unverified user, with the open's effects drained.
fn opened() -> State {
    let mut state = State::new();
    let _ = state.update(Action::Load(Some(Box::new(user(false)))));
    state
}

/// Nothing, as an empty list of whatever is compared.
fn none<T>() -> Vec<T> {
    Vec::new()
}

fn ticket_of(effects: &[Effect]) -> Ticket {
    effects
        .iter()
        .find_map(|effect| {
            if let Effect::FetchUser(t)
            | Effect::CheckVerification(t)
            | Effect::ResendVerification(t)
            | Effect::ResendEmailChange(t)
            | Effect::CancelEmailChange(t)
            | Effect::Wait(t)
            | Effect::ChangeUsername { ticket: t, .. }
            | Effect::ChangeEmail { ticket: t, .. }
            | Effect::ChangePassword { ticket: t, .. }
            | Effect::RequestPasswordReset { ticket: t, .. }
            | Effect::DeleteAccount { ticket: t, .. } = effect
            {
                Some(*t)
            } else {
                None
            }
        })
        .expect("an effect holding a ticket")
}

fn wait_of(effects: &[Effect]) -> Ticket {
    effects
        .iter()
        .find_map(|effect| {
            if let Effect::Wait(t) = effect {
                Some(*t)
            } else {
                None
            }
        })
        .expect("a wait")
}

fn edit(state: &mut State, sheet: Sheet, field: Field, value: &str) {
    let effects = state.update(Action::Edit {
        sheet,
        field,
        value: Typed::new(value),
    });
    assert_eq!(effects, none(), "typing asks for nothing");
}

/// Ticks `wait` until the count stops asking for another, returning how many ticks it took.
fn run_down(state: &mut State, wait: Ticket) -> usize {
    let mut ticks: usize = 0;
    loop {
        ticks = ticks.checked_add(1).unwrap();
        let effects = state.update(Action::Tick { ticket: wait });
        if effects.is_empty() {
            return ticks;
        }
        assert_eq!(effects, vec![Effect::Wait(wait)], "tick {ticks}");
    }
}

#[test]
fn a_new_screen_has_no_user_and_nothing_out() {
    let state = State::new();
    assert_eq!(state.user(), None);
    assert!(!state.is_sending() && !state.is_checking() && !state.is_deleting());
    assert!(state.can_resend());
    assert!(!state.can_delete(), "no dialog is open");
}

#[test]
fn load_offers_the_hint_then_refreshes_the_user() {
    let mut state = State::new();
    let effects = state.update(Action::Load(Some(Box::new(user(false)))));
    let ticket = ticket_of(&effects);
    assert_eq!(
        effects,
        vec![
            Effect::OfferHint(OneTimeHint::Profile),
            Effect::FetchUser(ticket)
        ]
    );
    assert_eq!(state.user(), Some(&user(false)));

    let again = state.update(Action::Load(Some(Box::new(user(false)))));
    assert!(
        !again.contains(&Effect::OfferHint(OneTimeHint::Profile)),
        "the hint is offered once per visit"
    );
}

#[test]
fn load_without_a_session_offers_the_hint_and_fetches_nothing() {
    let mut state = State::new();
    assert_eq!(
        state.update(Action::Load(None)),
        vec![Effect::OfferHint(OneTimeHint::Profile)]
    );
    assert_eq!(state.user(), None);
}

#[test]
fn the_refreshed_user_replaces_the_session_s_copy() {
    let mut state = State::new();
    let ticket = ticket_of(&state.update(Action::Load(Some(Box::new(user(false))))));
    let effects = state.update(Action::UserLoaded {
        ticket,
        user: Box::new(user(true)),
    });
    assert_eq!(effects, none(), "the open's refresh raises no toast");
    assert!(state.is_verified());
}

#[test]
fn a_failed_refresh_keeps_the_session_s_user() {
    let mut state = State::new();
    let ticket = ticket_of(&state.update(Action::Load(Some(Box::new(user(false))))));
    assert_eq!(state.update(Action::Failed { ticket }), none());
    assert_eq!(state.user(), Some(&user(false)));
}

#[test]
fn a_late_refresh_is_ignored() {
    let mut state = State::new();
    let old = ticket_of(&state.update(Action::Load(Some(Box::new(user(false))))));
    let _ = state.update(Action::Load(Some(Box::new(user(false)))));
    let _ = state.update(Action::UserLoaded {
        ticket: old,
        user: Box::new(user(true)),
    });
    assert!(!state.is_verified(), "a reply to an earlier open landed");
}

#[test]
fn the_pending_row_carries_its_note_when_the_server_sent_an_expiry() {
    let now = Utc::now();
    let mut pending = user(false);
    pending.pending_email = Some(Email::new("new@zwipe.net").unwrap());
    let mut state = State::new();
    let _ = state.update(Action::Load(Some(Box::new(pending.clone()))));
    assert_eq!(
        state.pending(now),
        Some(Pending {
            email: "new@zwipe.net".to_owned(),
            note: None,
        }),
        "an older server sends no expiry"
    );

    pending.pending_email_expires_at = Some(now + Span::minutes(30));
    let _ = state.update(Action::Load(Some(Box::new(pending))));
    assert_eq!(
        state.pending(now).and_then(|p| p.note).as_deref(),
        Some("Link expires in 30 minutes")
    );
    assert_eq!(opened().pending(now), None);
}

#[test]
fn a_check_toasts_what_it_found() {
    let mut state = opened();
    let effects = state.update(Action::CheckVerification);
    let ticket = ticket_of(&effects);
    assert_eq!(effects, vec![Effect::CheckVerification(ticket)]);
    assert!(state.is_checking());
    assert_eq!(
        state.update(Action::CheckVerification),
        none(),
        "a second check waits for the first"
    );

    let effects = state.update(Action::UserLoaded {
        ticket,
        user: Box::new(user(false)),
    });
    assert_eq!(
        effects,
        vec![Effect::Toast(
            Toast::normal(ToastKind::Info, NOT_VERIFIED).carried()
        )]
    );
    assert!(!state.is_checking());

    let ticket = ticket_of(&state.update(Action::CheckVerification));
    let effects = state.update(Action::UserLoaded {
        ticket,
        user: Box::new(user(true)),
    });
    assert_eq!(
        effects,
        vec![Effect::Toast(Toast::normal(
            ToastKind::Success,
            EMAIL_VERIFIED
        ))]
    );
    assert!(state.is_verified());
}

#[test]
fn a_failed_check_frees_its_button() {
    let mut state = opened();
    let ticket = ticket_of(&state.update(Action::CheckVerification));
    assert_eq!(state.update(Action::Failed { ticket }), none());
    assert!(!state.is_checking());
}

#[test]
fn resend_holds_the_cooldown_from_the_press_and_runs_it_from_the_reply() {
    let mut state = opened();
    assert_eq!(state.resend_label(), "Resend");
    let effects = state.update(Action::Resend);
    let ticket = ticket_of(&effects);
    assert_eq!(effects, vec![Effect::ResendVerification(ticket)]);
    assert_eq!(state.resend_label(), "Sending…");
    assert_eq!(state.cooldown_secs(), 60);
    assert!(!state.can_resend());
    assert_eq!(
        state.update(Action::Resend),
        none(),
        "a second press can't race the first"
    );

    let effects = state.update(Action::Resent { ticket });
    let wait = wait_of(&effects);
    assert_eq!(
        effects,
        vec![
            Effect::Toast(Toast::normal(ToastKind::Success, VERIFICATION_SENT).carried()),
            Effect::Wait(wait),
        ]
    );
    assert_eq!(state.resend_label(), "Resend in 60s");

    let _ = state.update(Action::Tick { ticket: wait });
    assert_eq!(state.resend_label(), "Resend in 59s");
    assert_eq!(run_down(&mut state, wait), 59);
    assert_eq!(state.cooldown_secs(), 0);
    assert!(state.can_resend());
    assert_eq!(state.resend_label(), "Resend");
}

#[test]
fn a_limited_resend_keeps_the_cooldown_with_an_info_toast() {
    let mut state = opened();
    let ticket = ticket_of(&state.update(Action::Resend));
    let effects = state.update(Action::ResendLimited { ticket });
    let wait = wait_of(&effects);
    assert_eq!(
        effects,
        vec![
            Effect::Toast(Toast::normal(ToastKind::Info, RESEND_LIMITED).carried()),
            Effect::Wait(wait),
        ]
    );
    assert_eq!(state.cooldown_secs(), 60);
    assert!(!state.can_resend());
}

#[test]
fn a_failed_resend_clears_the_cooldown() {
    let mut state = opened();
    let ticket = ticket_of(&state.update(Action::Resend));
    assert_eq!(state.update(Action::Failed { ticket }), none());
    assert_eq!(state.cooldown_secs(), 0);
    assert!(state.can_resend());
    assert_eq!(state.resend_label(), "Resend");
}

#[test]
fn a_late_resend_reply_is_ignored() {
    let mut state = opened();
    let old = ticket_of(&state.update(Action::Resend));
    let _ = state.update(Action::Load(Some(Box::new(user(false)))));
    assert_eq!(state.update(Action::Resent { ticket: old }), none());
    assert_eq!(state.cooldown_secs(), 0);
}

#[test]
fn a_reply_of_the_wrong_kind_leaves_its_request_waiting() {
    let mut state = opened();
    let ticket = ticket_of(&state.update(Action::Resend));
    assert_eq!(state.update(Action::Deleted { ticket }), none());
    assert_eq!(state.update(Action::PasswordChanged { ticket }), none());
    assert!(state.is_sending(), "the resend still waits");
}

#[test]
fn a_stray_tick_changes_nothing() {
    let mut state = opened();
    let ticket = ticket_of(&state.update(Action::Resend));
    assert_eq!(state.update(Action::Tick { ticket }), none());
    assert_eq!(state.cooldown_secs(), 60);
}

#[test]
fn a_showing_error_holds_save_and_only_the_new_password_s_does() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Username));
    assert!(!state.submit_held(Sheet::Username), "nothing showing yet");
    edit(&mut state, Sheet::Username, Field::NewUsername, "ab");
    assert!(state.submit_held(Sheet::Username));
    edit(
        &mut state,
        Sheet::Username,
        Field::NewUsername,
        "goblin_king",
    );
    assert!(!state.submit_held(Sheet::Username));
    let _ = state.update(Action::Save(Sheet::Username));
    assert!(
        state.error(Sheet::Username, Field::Password).is_some(),
        "the empty password's line shows"
    );
    assert!(
        !state.submit_held(Sheet::Username),
        "the account password's line never holds Save"
    );
    let _ = state.update(Action::OpenSheet(Sheet::Password));
    edit(&mut state, Sheet::Password, Field::CurrentPassword, "old");
    edit(&mut state, Sheet::Password, Field::NewPassword, "Abcdefg!");
    assert_eq!(
        state.error(Sheet::Password, Field::NewPassword).as_deref(),
        Some("Must have at least one number")
    );
    assert!(
        state.submit_held(Sheet::Password),
        "a broken rule holds Save"
    );
    edit(&mut state, Sheet::Password, Field::NewPassword, "Abcdef1!");
    edit(
        &mut state,
        Sheet::Password,
        Field::ConfirmPassword,
        "Abcdef1!",
    );
    assert_eq!(state.error(Sheet::Password, Field::NewPassword), None);
    assert!(
        !state.submit_held(Sheet::Password),
        "a current password that predates the rules is never judged"
    );
}

#[test]
fn change_password_save_waits_on_a_mismatch() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Password));
    edit(&mut state, Sheet::Password, Field::CurrentPassword, "old");
    edit(&mut state, Sheet::Password, Field::NewPassword, "Abcdef1!");
    edit(
        &mut state,
        Sheet::Password,
        Field::ConfirmPassword,
        "Abcdef1?",
    );
    assert!(state.error(Sheet::Password, Field::NewPassword).is_some());
    assert!(state.submit_held(Sheet::Password), "a mismatch holds Save");
}

#[test]
fn the_username_sheet_judges_each_field_while_it_holds_text() {
    let mut state = opened();
    assert_eq!(
        state.update(Action::OpenSheet(Sheet::Username)),
        vec![Effect::OpenSheet(Sheet::Username)]
    );
    assert_eq!(state.error(Sheet::Username, Field::NewUsername), None);
    edit(&mut state, Sheet::Username, Field::NewUsername, "ab");
    assert_eq!(
        state.error(Sheet::Username, Field::NewUsername).as_deref(),
        Some("Must be at least 3 characters long")
    );
    assert_eq!(
        state.error(Sheet::Username, Field::Password),
        None,
        "an untouched field waits for Save"
    );
    edit(&mut state, Sheet::Username, Field::NewUsername, "");
    assert_eq!(
        state.error(Sheet::Username, Field::NewUsername),
        None,
        "an emptied field waits for Save"
    );
}

#[test]
fn save_with_a_bad_field_shows_every_line_and_sends_nothing() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Email));
    edit(&mut state, Sheet::Email, Field::NewEmail, "me.zwipe.net");
    assert_eq!(state.update(Action::Save(Sheet::Email)), none());
    assert_eq!(
        state.error(Sheet::Email, Field::NewEmail).as_deref(),
        Some("Enter a valid email address")
    );
    assert_eq!(
        state.error(Sheet::Email, Field::Password).as_deref(),
        Some(account::PASSWORD_REQUIRED)
    );
    assert!(!state.is_saving(Sheet::Email));
}

#[test]
fn a_username_change_stores_the_name_and_closes() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Username));
    edit(&mut state, Sheet::Username, Field::NewUsername, "newname");
    edit(&mut state, Sheet::Username, Field::Password, "hunter22");
    let effects = state.update(Action::Save(Sheet::Username));
    let ticket = ticket_of(&effects);
    assert_eq!(
        effects,
        vec![Effect::ChangeUsername {
            ticket,
            username: "newname".to_owned(),
            password: Password::new("hunter22"),
        }]
    );
    assert!(state.is_saving(Sheet::Username));
    assert_eq!(state.save_label(Sheet::Username), SAVING);
    assert_eq!(
        state.update(Action::Save(Sheet::Username)),
        none(),
        "Save is off while the change is out"
    );

    let effects = state.update(Action::UsernameChanged {
        ticket,
        username: Username::new("newname").unwrap(),
    });
    assert_eq!(effects, vec![Effect::CloseSheet(Sheet::Username)]);
    assert_eq!(
        state.user().map(|u| u.username.to_string()).as_deref(),
        Some("newname")
    );
    assert_eq!(state.value(Sheet::Username, Field::NewUsername), "");
    assert_eq!(state.save_label(Sheet::Username), SAVE);
}

#[test]
fn an_email_change_takes_the_whole_user_and_names_the_typed_address() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Email));
    edit(&mut state, Sheet::Email, Field::NewEmail, "new@zwipe.net");
    edit(&mut state, Sheet::Email, Field::Password, "hunter22");
    let ticket = ticket_of(&state.update(Action::Save(Sheet::Email)));

    let mut back = user(false);
    back.pending_email = Some(Email::new("new@zwipe.net").unwrap());
    let effects = state.update(Action::EmailChanged {
        ticket,
        user: Box::new(back),
    });
    assert_eq!(
        effects,
        vec![
            Effect::Toast(
                Toast::normal(
                    ToastKind::Success,
                    "Check new@zwipe.net for a link to confirm the change"
                )
                .carried()
            ),
            Effect::CloseSheet(Sheet::Email),
        ]
    );
    assert!(state.pending(Utc::now()).is_some());
}

#[test]
fn a_password_change_confirms_first_then_sends() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Password));
    edit(
        &mut state,
        Sheet::Password,
        Field::CurrentPassword,
        "Old!pass1",
    );
    edit(
        &mut state,
        Sheet::Password,
        Field::NewPassword,
        "New!pass22",
    );
    assert_eq!(
        state.error(Sheet::Password, Field::NewPassword),
        None,
        "the confirmation is still being typed"
    );
    edit(
        &mut state,
        Sheet::Password,
        Field::ConfirmPassword,
        "New!pass22",
    );
    assert_eq!(
        state.update(Action::Save(Sheet::Password)),
        vec![Effect::OpenDialog(Dialog::ConfirmPassword)]
    );
    let effects = state.update(Action::ConfirmPassword);
    let ticket = ticket_of(&effects);
    assert_eq!(
        effects,
        vec![Effect::ChangePassword {
            ticket,
            current: Password::new("Old!pass1"),
            new: Password::new("New!pass22"),
        }]
    );
    assert_eq!(
        state.update(Action::PasswordChanged { ticket }),
        vec![
            Effect::Toast(Toast::quick(ToastKind::Success, PASSWORD_CHANGED)),
            Effect::CloseSheet(Sheet::Password),
        ]
    );
}

#[test]
fn forgot_password_sends_a_reset_link_to_the_account_email_then_closes_the_sheet() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Password));
    let effects = state.update(Action::ForgotPassword);
    let ticket = ticket_of(&effects);
    assert_eq!(
        effects,
        vec![Effect::RequestPasswordReset {
            ticket,
            email: "scotty@zwipe.net".to_owned(),
        }]
    );
    assert_eq!(
        state.update(Action::ForgotPassword),
        none(),
        "a second press while the link is out sends nothing"
    );
    assert_eq!(
        state.update(Action::ResetLinkSent { ticket }),
        vec![
            Effect::Toast(
                Toast::normal(ToastKind::Success, "Reset link sent to scotty@zwipe.net",).carried()
            ),
            Effect::CloseSheet(Sheet::Password),
        ]
    );
}

#[test]
fn the_reset_link_button_is_off_only_while_its_own_request_is_out() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Password));
    let ticket = ticket_of(&state.update(Action::ForgotPassword));
    assert!(state.is_sending_reset());
    assert!(!state.is_saving(Sheet::Password), "Save stays on");
    let _ = state.update(Action::ResetLinkSent { ticket });
    assert!(!state.is_sending_reset());
    let _ = changing(&mut state);
    assert!(state.is_saving(Sheet::Password));
    assert!(!state.is_sending_reset(), "a password change leaves it on");
}

#[test]
fn a_password_that_repeats_the_current_one_is_refused() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Password));
    for field in Sheet::Password.fields() {
        edit(&mut state, Sheet::Password, *field, "Same!pass1");
    }
    assert_eq!(state.update(Action::Save(Sheet::Password)), none());
    assert_eq!(
        state.error(Sheet::Password, Field::NewPassword).as_deref(),
        Some(account::PASSWORD_UNCHANGED)
    );
    assert_eq!(state.error(Sheet::Password, Field::CurrentPassword), None);
    assert_eq!(state.error(Sheet::Password, Field::ConfirmPassword), None);
}

#[test]
fn a_username_or_email_that_repeats_the_current_one_is_refused() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Username));
    edit(&mut state, Sheet::Username, Field::NewUsername, "scotty");
    edit(&mut state, Sheet::Username, Field::Password, "hunter22");
    assert_eq!(state.update(Action::Save(Sheet::Username)), none());
    assert_eq!(
        state.error(Sheet::Username, Field::NewUsername).as_deref(),
        Some(account::USERNAME_UNCHANGED)
    );

    let _ = state.update(Action::OpenSheet(Sheet::Email));
    edit(
        &mut state,
        Sheet::Email,
        Field::NewEmail,
        "scotty@zwipe.net",
    );
    edit(&mut state, Sheet::Email, Field::Password, "hunter22");
    assert_eq!(state.update(Action::Save(Sheet::Email)), none());
    assert_eq!(
        state.error(Sheet::Email, Field::NewEmail).as_deref(),
        Some(account::EMAIL_UNCHANGED)
    );
}

#[test]
fn a_username_that_only_changes_case_is_sent() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Username));
    edit(&mut state, Sheet::Username, Field::NewUsername, "Scotty");
    edit(&mut state, Sheet::Username, Field::Password, "hunter22");
    assert_eq!(state.error(Sheet::Username, Field::NewUsername), None);
    assert!(
        state
            .update(Action::Save(Sheet::Username))
            .iter()
            .any(|effect| matches!(effect, Effect::ChangeUsername { .. }))
    );
}

#[test]
fn a_failed_change_keeps_the_sheet_as_typed() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Username));
    edit(&mut state, Sheet::Username, Field::NewUsername, "newname");
    edit(&mut state, Sheet::Username, Field::Password, "hunter22");
    let ticket = ticket_of(&state.update(Action::Save(Sheet::Username)));
    assert_eq!(state.update(Action::Failed { ticket }), none());
    assert!(!state.is_saving(Sheet::Username));
    assert_eq!(state.value(Sheet::Username, Field::NewUsername), "newname");
}

#[test]
fn opening_a_sheet_empties_only_that_sheet() {
    let mut state = opened();
    edit(&mut state, Sheet::Username, Field::NewUsername, "ab");
    edit(&mut state, Sheet::Email, Field::NewEmail, "x");
    let _ = state.update(Action::OpenSheet(Sheet::Username));
    assert_eq!(state.value(Sheet::Username, Field::NewUsername), "");
    assert_eq!(state.error(Sheet::Username, Field::NewUsername), None);
    assert_eq!(state.value(Sheet::Email, Field::NewEmail), "x");
}

#[test]
fn a_field_not_on_the_sheet_is_ignored() {
    let mut state = opened();
    edit(&mut state, Sheet::Username, Field::NewEmail, "x");
    assert_eq!(state.value(Sheet::Username, Field::NewEmail), "");
}

#[test]
fn a_late_change_reply_is_ignored() {
    let mut state = opened();
    edit(&mut state, Sheet::Username, Field::NewUsername, "newname");
    edit(&mut state, Sheet::Username, Field::Password, "hunter22");
    let ticket = ticket_of(&state.update(Action::Save(Sheet::Username)));
    let _ = state.update(Action::Load(Some(Box::new(user(false)))));
    assert_eq!(
        state.update(Action::UsernameChanged {
            ticket,
            username: Username::new("newname").unwrap(),
        }),
        none()
    );
    assert_eq!(
        state.user().map(|u| u.username.to_string()).as_deref(),
        Some("scotty")
    );
}

/// Types a change into `sheet` and sends it. `name` is the new username, or the new email's first half.
fn save_change(state: &mut State, sheet: Sheet, name: &str) -> Ticket {
    match sheet {
        Sheet::Username => {
            edit(state, sheet, Field::NewUsername, name);
            edit(state, sheet, Field::Password, "hunter22");
            ticket_of(&state.update(Action::Save(sheet)))
        }
        Sheet::Email => {
            edit(
                state,
                sheet,
                Field::NewEmail,
                &format!("{name}@example.com"),
            );
            edit(state, sheet, Field::Password, "hunter22");
            ticket_of(&state.update(Action::Save(sheet)))
        }
        Sheet::Password => changing(state),
    }
}

/// The reply that says the change `sheet` sent went through.
fn change_landed(sheet: Sheet, ticket: Ticket, name: &str) -> Action {
    match sheet {
        Sheet::Username => Action::UsernameChanged {
            ticket,
            username: Username::new(name).unwrap(),
        },
        Sheet::Email => Action::EmailChanged {
            ticket,
            user: Box::new(user(false)),
        },
        Sheet::Password => Action::PasswordChanged { ticket },
    }
}

fn toasts(effects: &[Effect]) -> usize {
    effects
        .iter()
        .filter(|effect| matches!(effect, Effect::Toast(_)))
        .count()
}

#[test]
fn a_late_save_leaves_a_reopened_sheet_open_with_what_was_typed() {
    for (sheet, field, toasted) in [
        (Sheet::Username, Field::NewUsername, 0),
        (Sheet::Email, Field::NewEmail, 1),
        (Sheet::Password, Field::CurrentPassword, 1),
    ] {
        let mut state = opened();
        let _ = state.update(Action::OpenSheet(sheet));
        let ticket = save_change(&mut state, sheet, "newname");
        let _ = state.update(Action::OpenSheet(sheet));
        edit(&mut state, sheet, field, "typed since");

        let effects = state.update(change_landed(sheet, ticket, "newname"));
        assert!(!effects.contains(&Effect::CloseSheet(sheet)), "{sheet:?}");
        assert_eq!(toasts(&effects), toasted, "{sheet:?}");
        assert_eq!(state.value(sheet, field), "typed since", "{sheet:?}");
        assert!(!state.is_saving(sheet), "{sheet:?}");

        let ticket = save_change(&mut state, sheet, "another");
        let effects = state.update(change_landed(sheet, ticket, "another"));
        assert!(
            effects.contains(&Effect::CloseSheet(sheet)),
            "the reopened {sheet:?} sheet's own save closes it"
        );
    }
}

#[test]
fn a_late_reset_link_leaves_a_reopened_password_sheet_open() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Password));
    let ticket = ticket_of(&state.update(Action::ForgotPassword));
    let _ = state.update(Action::OpenSheet(Sheet::Password));
    edit(
        &mut state,
        Sheet::Password,
        Field::CurrentPassword,
        "typed since",
    );

    let effects = state.update(Action::ResetLinkSent { ticket });
    assert!(!effects.contains(&Effect::CloseSheet(Sheet::Password)));
    assert_eq!(toasts(&effects), 1);
    assert_eq!(
        state.value(Sheet::Password, Field::CurrentPassword),
        "typed since"
    );
}

#[test]
fn opening_another_sheet_leaves_a_save_to_close_its_own() {
    let mut state = opened();
    let _ = state.update(Action::OpenSheet(Sheet::Username));
    let ticket = save_change(&mut state, Sheet::Username, "newname");
    let _ = state.update(Action::OpenSheet(Sheet::Email));
    edit(&mut state, Sheet::Email, Field::NewEmail, "typed since");

    assert_eq!(
        state.update(change_landed(Sheet::Username, ticket, "newname")),
        vec![Effect::CloseSheet(Sheet::Username)]
    );
    assert_eq!(state.value(Sheet::Email, Field::NewEmail), "typed since");
}

#[test]
fn delete_counts_down_five_seconds_before_it_takes_a_press() {
    let mut state = opened();
    let effects = state.update(Action::More(MoreItem::DeleteAccount));
    let wait = wait_of(&effects);
    assert_eq!(
        effects,
        vec![
            Effect::OpenDialog(Dialog::DeleteAccount),
            Effect::Wait(wait)
        ]
    );
    assert_eq!(state.delete_label(), "Delete (5)");
    assert!(!state.can_delete());
    assert_eq!(
        state.update(Action::Delete {
            password: Password::new("hunter22")
        }),
        none(),
        "Delete is off through the countdown"
    );
    assert_eq!(run_down(&mut state, wait), 5);
    assert_eq!(state.delete_label(), "Delete");
    assert!(state.can_delete());

    let effects = state.update(Action::Delete {
        password: Password::new("hunter22"),
    });
    let ticket = ticket_of(&effects);
    assert_eq!(
        effects,
        vec![Effect::DeleteAccount {
            ticket,
            password: Password::new("hunter22"),
        }]
    );
    assert!(state.is_deleting());
    assert!(!state.can_delete());
    assert_eq!(
        state.update(Action::Deleted { ticket }),
        vec![Effect::LogOut]
    );
}

#[test]
fn a_failed_delete_leaves_the_dialog_ready_to_try_again() {
    let mut state = opened();
    let wait = wait_of(&state.update(Action::More(MoreItem::DeleteAccount)));
    run_down(&mut state, wait);
    let ticket = ticket_of(&state.update(Action::Delete {
        password: Password::new("wrong"),
    }));
    assert_eq!(state.update(Action::Failed { ticket }), none());
    assert!(state.can_delete());
}

#[test]
fn reopening_delete_restarts_the_count_without_the_old_waits() {
    let mut state = opened();
    let old = wait_of(&state.update(Action::More(MoreItem::DeleteAccount)));
    let _ = state.update(Action::Tick { ticket: old });
    let _ = state.update(Action::Tick { ticket: old });
    assert_eq!(state.delete_secs(), 3);
    assert_eq!(state.update(Action::CancelDelete), none());
    let new = wait_of(&state.update(Action::More(MoreItem::DeleteAccount)));
    assert_eq!(state.delete_secs(), 5);
    assert_eq!(
        state.update(Action::Tick { ticket: old }),
        none(),
        "the old count's wait"
    );
    assert_eq!(state.delete_secs(), 5);
    assert_eq!(run_down(&mut state, new), 5);
}

#[test]
fn closing_delete_stops_the_count() {
    let mut state = opened();
    let wait = wait_of(&state.update(Action::More(MoreItem::DeleteAccount)));
    let _ = state.update(Action::CancelDelete);
    assert_eq!(state.update(Action::Tick { ticket: wait }), none());
    assert_eq!(state.delete_secs(), 0);
    assert!(!state.can_delete(), "a closed dialog takes no press");
}

#[test]
fn the_resend_and_delete_counts_run_side_by_side() {
    let mut state = opened();
    let ticket = ticket_of(&state.update(Action::Resend));
    let resend = wait_of(&state.update(Action::Resent { ticket }));
    let delete = wait_of(&state.update(Action::More(MoreItem::DeleteAccount)));
    let _ = state.update(Action::Tick { ticket: delete });
    assert_eq!(state.delete_secs(), 4);
    assert_eq!(state.cooldown_secs(), 60);
    let _ = state.update(Action::Tick { ticket: resend });
    assert_eq!(state.cooldown_secs(), 59);
    assert_eq!(state.delete_secs(), 4);
}

#[test]
fn back_goes_to_the_screen_before() {
    let mut state = opened();
    assert_eq!(
        state.update(Action::Back),
        vec![Effect::Navigate(Destination::Previous)]
    );
}

#[test]
fn passwords_stay_out_of_debug_output() {
    let mut state = opened();
    edit(&mut state, Sheet::Username, Field::NewUsername, "newname");
    edit(&mut state, Sheet::Username, Field::Password, "hunter22");
    let effects = state.update(Action::Save(Sheet::Username));
    let printed = format!("{state:?} {effects:?}");
    assert!(!printed.contains("hunter22"), "{printed}");
    assert!(printed.contains("newname"));
}

#[test]
fn the_copy_matches_the_app() {
    assert_eq!(TITLE, "Account");
    assert_eq!(
        [CHANGE_USERNAME, CHANGE_EMAIL, CHANGE_PASSWORD],
        ["Change username", "Change email", "Change password"]
    );
    assert_eq!((VERIFIED, UNVERIFIED), ("Verified", "Unverified"));
    assert_eq!(PASSWORD_MASK, "•••••••");
    assert_eq!(LOG_OUT, "Log out");
    assert_eq!(MoreItem::DeleteAccount.label(), "Delete account");
    assert_eq!(CANCEL, "Cancel");
    assert_eq!(DELETE_PASSWORD, "Password");
    assert_eq!(DELETING, "Deleting…");
    assert_eq!((SAVE, SAVING), ("Save changes", "Saving…"));
    let labels: Vec<&str> = [
        Row::Username,
        Row::Email,
        Row::Pending,
        Row::Verification,
        Row::Password,
    ]
    .into_iter()
    .map(Row::label)
    .collect();
    assert_eq!(
        labels,
        ["Username", "Email", "Pending", "Verification", "Password"]
    );
    let titles: Vec<&str> = Sheet::ALL.into_iter().map(Sheet::title).collect();
    assert_eq!(
        titles,
        ["Change username", "Change email", "Change password"]
    );
    let fields: Vec<(&str, bool)> = Sheet::ALL
        .iter()
        .flat_map(|sheet| sheet.fields())
        .map(|f| (f.label(), f.is_masked()))
        .collect();
    assert_eq!(
        fields,
        [
            ("New username", false),
            ("Password", true),
            ("New email", false),
            ("Password", true),
            ("Current password", true),
            ("New password", true),
            ("Confirm password", true),
        ]
    );
    assert_eq!(
        (
            Dialog::ConfirmPassword.title(),
            Dialog::ConfirmPassword.body(),
            Dialog::ConfirmPassword.confirm()
        ),
        (
            "Change password?",
            "This logs you out on all other devices.",
            "Change password"
        )
    );
    assert_eq!((LOG_OUT, LOG_OUT_TITLE), ("Log out", "Log out?"));
    assert_eq!(
        (
            Dialog::DeleteAccount.title(),
            Dialog::DeleteAccount.body(),
            Dialog::DeleteAccount.confirm()
        ),
        (
            "Delete account?",
            "This deletes your account, all decks and all card data. This can't be undone.",
            "Delete"
        )
    );
    assert_eq!(VERIFICATION_SENT, "Verification email sent");
    assert_eq!(RESEND_LIMITED, "Wait a moment and try again");
    assert_eq!(EMAIL_VERIFIED, "Email verified");
    assert_eq!(NOT_VERIFIED, "Not verified yet. Check your inbox");
    assert_eq!(PASSWORD_CHANGED, "Password changed");
}

#[test]
fn the_waits_are_the_app_s() {
    assert_eq!(TICK, Duration::from_secs(1));
    assert_eq!(timing::RESEND_COOLDOWN, Duration::from_secs(60));
    assert_eq!(timing::DELETE_COUNTDOWN, Duration::from_secs(5));
}

#[test]
fn an_edit_keeps_what_was_typed_out_of_debug() {
    let action = Action::Edit {
        sheet: Sheet::Password,
        field: Field::NewPassword,
        value: Typed::new("New!pass22"),
    };
    let printed = format!("{action:?}");
    assert!(!printed.contains("New!pass22"), "{printed}");
    assert!(printed.contains("Typed(10 chars)"), "{printed}");
}

/// A screen opened for a verified user whose change to new@zwipe.net waits on its link.
fn pending_opened() -> State {
    let mut pending = user(true);
    pending.pending_email = Some(Email::new("new@zwipe.net").unwrap());
    let mut state = State::new();
    let _ = state.update(Action::Load(Some(Box::new(pending))));
    state
}

#[test]
fn the_pending_row_resends_its_link_behind_its_own_cooldown() {
    let mut state = pending_opened();
    assert_eq!(state.resend_change_label(), "Resend");
    let effects = state.update(Action::ResendChange);
    let ticket = ticket_of(&effects);
    assert_eq!(effects, vec![Effect::ResendEmailChange(ticket)]);
    assert_eq!(state.resend_change_label(), "Sending…");
    assert!(!state.can_resend_change());
    assert!(
        state.can_resend(),
        "the verification email keeps its own budget"
    );
    assert_eq!(
        state.update(Action::ResendChange),
        none(),
        "a second press waits"
    );

    let effects = state.update(Action::Resent { ticket });
    let wait = wait_of(&effects);
    assert_eq!(
        effects,
        vec![
            Effect::Toast(
                Toast::normal(ToastKind::Success, "Check new@zwipe.net for a new link").carried()
            ),
            Effect::Wait(wait),
        ]
    );
    assert_eq!(state.resend_change_label(), "Resend in 60s");
    assert_eq!(run_down(&mut state, wait), 60);
    assert!(state.can_resend_change());
}

#[test]
fn a_limited_or_failed_change_resend_answers_like_the_verification_one() {
    let mut state = pending_opened();
    let ticket = ticket_of(&state.update(Action::ResendChange));
    let effects = state.update(Action::ResendLimited { ticket });
    let wait = wait_of(&effects);
    assert_eq!(
        effects,
        vec![
            Effect::Toast(Toast::normal(ToastKind::Info, RESEND_LIMITED).carried()),
            Effect::Wait(wait),
        ]
    );
    assert!(!state.can_resend_change());

    let mut state = pending_opened();
    let ticket = ticket_of(&state.update(Action::ResendChange));
    assert_eq!(state.update(Action::Failed { ticket }), none());
    assert!(state.can_resend_change(), "a failed send frees the button");
}

#[test]
fn the_pending_check_says_whether_the_change_went_through() {
    let mut state = pending_opened();
    let effects = state.update(Action::CheckPending);
    let ticket = ticket_of(&effects);
    assert_eq!(effects, vec![Effect::CheckVerification(ticket)]);
    assert!(state.is_checking_pending());
    assert_eq!(state.update(Action::CheckPending), none());

    let mut waiting = user(true);
    waiting.pending_email = Some(Email::new("new@zwipe.net").unwrap());
    let effects = state.update(Action::UserLoaded {
        ticket,
        user: Box::new(waiting),
    });
    assert_eq!(
        effects,
        vec![Effect::Toast(
            Toast::normal(ToastKind::Info, "Not confirmed yet. Check new@zwipe.net").carried()
        )]
    );
    assert!(!state.is_checking_pending());

    let ticket = ticket_of(&state.update(Action::CheckPending));
    let mut moved = user(true);
    moved.email = Email::new("new@zwipe.net").unwrap();
    let effects = state.update(Action::UserLoaded {
        ticket,
        user: Box::new(moved),
    });
    assert_eq!(
        effects,
        vec![Effect::Toast(
            Toast::normal(ToastKind::Success, "Email changed to new@zwipe.net").carried()
        )]
    );
    assert!(state.pending(Utc::now()).is_none());
}

#[test]
fn a_pending_check_that_finds_the_link_expired_says_so() {
    let mut state = pending_opened();
    let ticket = ticket_of(&state.update(Action::CheckPending));
    let effects = state.update(Action::UserLoaded {
        ticket,
        user: Box::new(user(true)),
    });
    assert_eq!(
        effects,
        vec![Effect::Toast(Toast::normal(
            ToastKind::Info,
            CHANGE_LINK_EXPIRED
        ))]
    );
}

#[test]
fn the_pending_row_s_cancel_asks_first() {
    let mut state = pending_opened();
    assert_eq!(
        state.update(Action::CancelChange),
        vec![Effect::OpenDialog(Dialog::CancelChange)]
    );
    assert_eq!(
        opened().update(Action::CancelChange),
        none(),
        "nothing to cancel without a pending change"
    );
}

#[test]
fn a_confirmed_cancel_drops_the_pending_row() {
    let mut state = pending_opened();
    let resent = ticket_of(&state.update(Action::ResendChange));
    let _ = state.update(Action::Resent { ticket: resent });
    assert!(!state.can_resend_change());

    let effects = state.update(Action::ConfirmCancelChange);
    let ticket = ticket_of(&effects);
    assert_eq!(effects, vec![Effect::CancelEmailChange(ticket)]);
    assert!(state.is_cancelling_change());
    assert_eq!(
        state.update(Action::ConfirmCancelChange),
        none(),
        "a second press waits"
    );

    let effects = state.update(Action::ChangeCancelled { ticket });
    assert_eq!(
        effects,
        vec![Effect::Toast(Toast::normal(
            ToastKind::Success,
            CHANGE_CANCELLED
        ))]
    );
    assert!(!state.is_cancelling_change());
    assert_eq!(state.pending(Utc::now()), None);
    assert_eq!(
        state.user().map(|u| u.email.to_string()),
        Some("scotty@zwipe.net".to_owned()),
        "the address stays"
    );
    assert!(
        state.can_resend_change(),
        "the change's cooldown goes with it"
    );
}

#[test]
fn a_cancel_that_came_too_late_says_where_the_email_stands() {
    let mut moved = user(true);
    moved.email = Email::new("new@zwipe.net").unwrap();
    let changed = Toast::normal(ToastKind::Success, "Email changed to new@zwipe.net").carried();
    let expired = Toast::normal(ToastKind::Info, CHANGE_LINK_EXPIRED);
    for (fresh, toast) in [(moved, changed), (user(true), expired)] {
        let mut state = pending_opened();
        let resent = ticket_of(&state.update(Action::ResendChange));
        let _ = state.update(Action::Resent { ticket: resent });
        let ticket = ticket_of(&state.update(Action::ConfirmCancelChange));
        assert_eq!(
            state.update(Action::UserLoaded {
                ticket,
                user: Box::new(fresh.clone()),
            }),
            vec![Effect::Toast(toast)]
        );
        assert!(!state.is_cancelling_change());
        assert_eq!(state.pending(Utc::now()), None);
        assert_eq!(state.user(), Some(&fresh));
        assert!(
            state.can_resend_change(),
            "the change's cooldown goes with it"
        );
    }
}

#[test]
fn a_late_cancel_after_a_check_cleared_the_row_says_nothing_more() {
    let mut state = pending_opened();
    let check = ticket_of(&state.update(Action::CheckPending));
    let cancel = ticket_of(&state.update(Action::ConfirmCancelChange));
    let _ = state.update(Action::UserLoaded {
        ticket: check,
        user: Box::new(user(true)),
    });
    assert_eq!(
        state.update(Action::UserLoaded {
            ticket: cancel,
            user: Box::new(user(true)),
        }),
        none(),
        "the check already said the link expired"
    );
    assert!(!state.is_cancelling_change());
}

#[test]
fn a_failed_cancel_keeps_the_pending_row() {
    let mut state = pending_opened();
    let ticket = ticket_of(&state.update(Action::ConfirmCancelChange));
    assert_eq!(state.update(Action::Failed { ticket }), none());
    assert!(!state.is_cancelling_change());
    assert!(state.pending(Utc::now()).is_some());
    assert_eq!(
        state.update(Action::ChangeCancelled { ticket }),
        none(),
        "a late reply to a failed cancel lands nowhere"
    );
    assert!(state.pending(Utc::now()).is_some());
}

/// A password change sent with the sheet's fields, its effects drained.
fn changing(state: &mut State) -> Ticket {
    changing_from(state, "Old!pass1")
}

/// A password change from `current` to the same new password, its effects drained.
fn changing_from(state: &mut State, current: &str) -> Ticket {
    let _ = state.update(Action::OpenSheet(Sheet::Password));
    edit(state, Sheet::Password, Field::CurrentPassword, current);
    edit(state, Sheet::Password, Field::NewPassword, "New!pass22");
    edit(state, Sheet::Password, Field::ConfirmPassword, "New!pass22");
    let _ = state.update(Action::Save(Sheet::Password));
    ticket_of(&state.update(Action::ConfirmPassword))
}

fn password_failed(ticket: Ticket, answer: FormAnswer, message: &str) -> Action {
    Action::PasswordFailed {
        ticket,
        answer,
        message: message.to_owned(),
    }
}

/// A change whose answer was lost may have gone through, and its retry then sends a current
/// password that no longer matches: both say the new password may be the one.
#[test]
fn a_lost_password_change_and_its_refused_retry_say_it_may_have_gone_through() {
    let mut state = opened();
    let ticket = changing(&mut state);
    let unconfirmed = vec![Effect::Toast(
        Toast::normal(ToastKind::Error, write_repeat::PASSWORD_UNCONFIRMED).carried(),
    )];
    assert_eq!(
        state.update(password_failed(
            ticket,
            FormAnswer::Network,
            "Connection error"
        )),
        unconfirmed
    );
    let ticket = changing(&mut state);
    assert_eq!(
        state.update(password_failed(
            ticket,
            FormAnswer::RepeatRefused,
            "Invalid credentials"
        )),
        unconfirmed
    );
}

#[test]
fn a_wrong_current_password_with_no_lost_try_says_so() {
    let mut state = opened();
    let ticket = changing(&mut state);
    assert_eq!(
        state.update(password_failed(
            ticket,
            FormAnswer::RepeatRefused,
            "Invalid credentials"
        )),
        vec![Effect::Toast(
            Toast::normal(ToastKind::Error, "Invalid credentials").carried()
        )]
    );
    assert_eq!(
        state.update(password_failed(
            ticket,
            FormAnswer::Network,
            "Connection error"
        )),
        none(),
        "a settled ticket's late answer"
    );
}

/// After a lost change, a retry with a mistyped current password is turned down as itself.
#[test]
fn a_retry_with_another_current_password_is_its_own_refusal() {
    let mut state = opened();
    let ticket = changing(&mut state);
    let _ = state.update(password_failed(
        ticket,
        FormAnswer::Network,
        "Connection error",
    ));
    let ticket = changing_from(&mut state, "Old!pass2");
    assert_eq!(
        state.update(password_failed(
            ticket,
            FormAnswer::RepeatRefused,
            "Invalid credentials"
        )),
        vec![Effect::Toast(
            Toast::normal(ToastKind::Error, "Invalid credentials").carried()
        )]
    );
}
