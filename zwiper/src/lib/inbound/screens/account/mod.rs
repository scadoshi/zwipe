//! Account screen and its edit sheets.
//!
//! The shared Account and Danger zone lists, with sheets to change the
//! username, email and password and a dialog to delete the account. Log out
//! lives in the menu.
//!
//! What the screen knows and does is `zwipe_ui::screens::account`; these
//! files draw its state and perform its effects.

/// Change username and Change email bottom sheets.
pub mod change_field;
/// Change password bottom sheet.
pub mod change_password;
/// Extracted components for the Account screen.
mod components;
/// The model with the handles that perform its effects.
mod driver;

use ::components::{AccountLists, AccountShown};
use change_field::ChangeFieldSheet;
use change_password::ChangePasswordSheet;
use chrono::Utc;
use components::delete_account_dialog::DeleteAccountDialog;
use components::email_verification::{CancelChangeDialog, PendingActions, VerificationActions};
use dioxus::prelude::*;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::screens::account::{self as model, Action, MoreItem, Sheet};

use self::driver::{Driver, use_driver};
use crate::inbound::components::hint_dialog::OneTimeHintDialog;
use crate::inbound::components::screen_header::ScreenHeader;

/// Account screen showing account details and management options.
#[component]
pub fn Account() -> Element {
    let driver: Driver = use_driver();
    use_context_provider(|| driver);
    let session: Signal<Option<Session>> = use_context();
    // Offers the hint and refreshes the user once per mount, while the screen
    // first draws, so the hint opens with the screen and the verification is
    // current without signing in again.
    use_hook(move || {
        let user = session.peek().as_ref().map(|s| Box::new(s.user.clone()));
        driver.dispatch(Action::Load(user));
    });
    let mut account_hint_open = driver.overlays.hint;

    let state = driver.model.read();
    let shown = state.user().map(|user| AccountShown {
        username: user.username.to_string(),
        email: user.email.to_string(),
        verified: state.is_verified(),
        pending: state.pending(Utc::now()),
    });
    drop(state);

    rsx! {
        div { class: "screen",
            ScreenHeader {
                back: move |()| driver.dispatch(Action::Back),
                title: model::TITLE,
                on_hint: move |()| account_hint_open.set(true),
            }
            OneTimeHintDialog { open: account_hint_open, hint: OneTimeHint::Profile }
            div { class: "screen-content content-enter",
                if let Some(shown) = shown {
                    AccountLists {
                        shown,
                        pending_actions: rsx! { PendingActions {} },
                        verification_actions: rsx! { VerificationActions {} },
                        on_username: move |()| driver.dispatch(Action::OpenSheet(Sheet::Username)),
                        on_email: move |()| driver.dispatch(Action::OpenSheet(Sheet::Email)),
                        on_password: move |()| driver.dispatch(Action::OpenSheet(Sheet::Password)),
                        on_delete: move |()| driver.dispatch(Action::More(MoreItem::DeleteAccount)),
                    }
                }
            }
            DeleteAccountDialog { open: driver.overlays.delete }
            CancelChangeDialog {}
            ChangeFieldSheet { sheet: Sheet::Username, open: driver.overlays.username }
            ChangeFieldSheet { sheet: Sheet::Email, open: driver.overlays.email }
            ChangePasswordSheet { open: driver.overlays.password }
        }
    }
}
