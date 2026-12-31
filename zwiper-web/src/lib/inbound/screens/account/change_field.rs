//! The Change username and Change email drawers: one new value and the password, along the right
//! edge at every width.

use components::icons::{CHECK, DockIcon};
use components::keys::{SHEET_ENTER, use_sheet_focus};
use components::{ChangeFields, DrawerSheet, TOAST_NORMAL, change_focus, use_overlay_back};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::User;
use zwipe_core::http::contracts::auth::{HttpChangeEmail, HttpChangeUsername};
use zwipe_ui::account;
use zwipe_ui::screens::account::{EMAIL_FAILED, Field, Sheet, USERNAME_FAILED};
use zwipe_ui::telemetry::vocabulary::{ProfileScreen, Screen};

use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::enter_submit::EnterSubmit;
use crate::inbound::telemetry;
use crate::outbound::session_store::SessionStore;

/// What is wrong with `sheet`'s new value: an email on Change email, else a username, and for the
/// `current` user the one they already have.
fn value_error(sheet: Sheet, current: Option<&User>, value: &str) -> Option<String> {
    match (sheet == Sheet::Email, current) {
        (true, Some(user)) => account::change_email_error(user.email.as_ref(), value),
        (true, None) => account::email_error(value),
        (false, Some(user)) => account::change_username_error(user.username.as_ref(), value),
        (false, None) => account::username_error(value),
    }
}

/// The new value and the password for `sheet`. Every open starts empty; each field shows its error
/// line once it has held text or after a submit attempt. Enter runs `Save changes`. A new email
/// waits under `Pending` until its link is followed, and the answer is the same whether or not the
/// address is free.
#[component]
pub(super) fn ChangeFieldSheet(sheet: Sheet, mut open: Signal<bool>) -> Element {
    telemetry::use_telemetry_screen(Screen::Profile(if sheet == Sheet::Email {
        ProfileScreen::ChangeEmail
    } else {
        ProfileScreen::ChangeUsername
    }));
    // The first field takes focus as the sheet opens, and the button that opened it gets it back.
    use_sheet_focus(open.into(), change_focus(sheet));
    let mut session: Signal<Option<Session>> = use_context();
    let authed = use_authed();
    let toast = use_toast();

    let mut value = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut submit_attempted = use_signal(|| false);
    let mut is_loading = use_signal(|| false);
    // Which opening of the drawer this is, so a late reply can tell it was opened again.
    let mut opening = use_signal(|| 0_u32);

    use_effect(move || {
        // Opening and closing both start the form over.
        let _open = open();
        let last = *opening.peek();
        opening.set(last.wrapping_add(1));
        value.set(String::new());
        password.set(String::new());
        submit_attempted.set(false);
    });

    let attempted = submit_attempted();
    // A field is judged while it holds text, and every field once a submit was tried.
    let error = (!value().is_empty() || attempted)
        .then(|| value_error(sheet, session.read().as_ref().map(|s| &s.user), &value()))
        .flatten();
    let password_error = (!password().is_empty() || attempted)
        .then(|| account::password_required(&password()))
        .flatten();
    let is_filled = filled(sheet, &value(), &password());

    let mut attempt_submit = move || {
        if *is_loading.peek() {
            return;
        }
        let typed = value.peek().clone();
        let typed_password = password.peek().clone();
        // Enter while Save is off does nothing, as Save itself does.
        if !filled(sheet, &typed, &typed_password) {
            return;
        }
        submit_attempted.set(true);
        let refused = value_error(sheet, session.peek().as_ref().map(|s| &s.user), &typed);
        if refused.is_some() || account::password_required(&typed_password).is_some() {
            return;
        }
        is_loading.set(true);
        let sent_in = *opening.peek();
        spawn(async move {
            let saved = if sheet == Sheet::Email {
                let request = HttpChangeEmail::new(&typed, &typed_password);
                authed
                    .try_run_saying(
                        "change_email",
                        |e| e.password_message_or(EMAIL_FAILED),
                        |c, s| async move { c.change_email(request, &s).await },
                    )
                    .await
            } else {
                let request = HttpChangeUsername::new(&typed, &typed_password);
                authed
                    .try_run_saying(
                        "change_username",
                        |e| e.password_message_or(USERNAME_FAILED),
                        |c, s| async move { c.change_username(request, &s).await },
                    )
                    .await
            };
            if let Ok(user) = saved {
                // The new value is about to be the current one, which its own line would refuse.
                if *opening.peek() == sent_in {
                    value.set(String::new());
                    password.set(String::new());
                    submit_attempted.set(false);
                }
                let latest = session.peek().clone();
                if let Some(mut latest) = latest {
                    latest.user = user;
                    SessionStore::browser().infallible_save(&latest);
                    session.set(Some(latest));
                }
                // The link goes to the new inbox, which nothing on Account can show.
                if sheet == Sheet::Email {
                    toast.success(
                        components::carry_title(&format!(
                            "Check {typed} for a link to confirm the change"
                        )),
                        ToastOptions::default().duration(TOAST_NORMAL),
                    );
                }
                if *opening.peek() == sent_in {
                    open.set(false);
                }
            }
            is_loading.set(false);
        });
    };

    let layer = use_overlay_back(open);

    rsx! {
        DrawerSheet {
            layer: layer(),
            open,
            title: sheet.title(),
            on_close: move |()| open.set(false),
            // Save, at the drawer's bottom right.
            dock: rsx! {
                button {
                    class: "action-dock-btn {SHEET_ENTER}",
                    "aria-label": if is_loading() { "Saving…" } else { "Save changes" },
                    // An empty field or an error line showing holds Save; the password's line never does.
                    disabled: is_loading() || error.is_some() || !is_filled,
                    onclick: move |_| attempt_submit(),
                    DockIcon { path: CHECK }
                }
            },
            form {
                class: "form-plain",
                novalidate: true,
                onsubmit: move |event| {
                    event.prevent_default();
                    attempt_submit();
                },
                EnterSubmit {}
                ChangeFields {
                    sheet,
                    value,
                    password,
                    value_error: error,
                    password_error,
                }
            }
        }
    }
}

/// Whether both of `sheet`'s fields hold text: the new `value` and the `password`.
fn filled(sheet: Sheet, value: &str, password: &str) -> bool {
    sheet.is_filled(|field| {
        if field == Field::Password {
            password
        } else {
            value
        }
    })
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;
    use zwipe_core::domain::user::{Email, Username};

    use super::*;

    #[test]
    fn the_username_or_email_you_already_have_is_refused() {
        let user = User::new(
            Uuid::nil(),
            Username::new("scotty").unwrap(),
            Email::new("scotty@zwipe.net").unwrap(),
        );
        for (sheet, same, other) in [
            (Sheet::Username, "scotty", "Scotty"),
            (Sheet::Email, "scotty@zwipe.net", "other@zwipe.net"),
        ] {
            assert!(value_error(sheet, Some(&user), same).is_some());
            assert_eq!(value_error(sheet, Some(&user), other), None);
            assert_eq!(value_error(sheet, None, same), None);
        }
    }
}
