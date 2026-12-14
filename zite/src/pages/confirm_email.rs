use components::{HintKey, icons};
use dioxus::prelude::*;
use zwipe_client::ClientError;
use zwipe_ui::write_repeat;

use crate::components::{OpenApp, Outcome, OutcomeGhost, PageMeta};
use crate::{Footer, Nav, api};

/// Why a confirmation didn't go through, and what the page says about it.
#[derive(Clone, PartialEq)]
enum Failure {
    /// Unknown, used or expired. A mail scanner opening the link first spends
    /// it and makes the change, so this can't claim nothing changed.
    DeadLink,
    /// Another account took the address after it was asked for.
    Taken,
    /// The answer was lost: the change may have gone through.
    Lost,
    /// The link has no token, or the reply didn't read.
    Other(String),
}

#[component]
pub fn ConfirmEmail(token: String) -> Element {
    let result: Resource<Result<(), Failure>> = use_resource(move || {
        let token = token.clone();
        async move {
            api::in_browser().await;
            if token.is_empty() {
                return Err(Failure::Other(
                    "This link is missing its code. Open it from the email again.".to_string(),
                ));
            }

            api::client()
                .confirm_email_change(token)
                .await
                .map_err(|e| match e {
                    // A lost answer is not a bad token, and the change may have landed.
                    ClientError::Network(_) => Failure::Lost,
                    ClientError::Decode(_) => Failure::Other(e.to_user_message()),
                    ClientError::Conflict(_) => Failure::Taken,
                    ClientError::BadRequest(_)
                    | ClientError::Unauthorized(_)
                    | ClientError::Forbidden(_)
                    | ClientError::NotFound(_)
                    | ClientError::UnprocessableEntity(_)
                    | ClientError::PayloadTooLarge(_)
                    | ClientError::TooManyRequests(_)
                    | ClientError::InternalServerError(_) => Failure::DeadLink,
                })
        }
    });

    rsx! {
        PageMeta {
            title: "Confirm email",
            description: "Confirm the new email address on your Zwipe account.",
            path: "/confirm-email",
        }
        Nav {}
        main { id: "content", class: "page content-enter",
            match &*result.read() {
                None => rsx! { OutcomeGhost { label: "Confirming" } },
                Some(Ok(())) => rsx! {
                    Outcome { title: "Email changed",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "Your account uses this address now. You can close this page and go back to the app." }
                    }
                },
                Some(Err(Failure::DeadLink)) => rsx! {
                    Outcome { title: "Link already used or expired",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "If you already confirmed, your new email is active. " HintKey { "Account" } " in the app shows which email your account uses." }
                    }
                },
                Some(Err(Failure::Taken)) => rsx! {
                    Outcome { title: "Email not changed",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "Another account started using this address after you asked for it. Your email is the same as before." }
                    }
                },
                Some(Err(Failure::Lost)) => rsx! {
                    Outcome { title: write_repeat::LINK_UNCONFIRMED_TITLE,
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { {write_repeat::CONFIRM_EMAIL_LOST} }
                    }
                },
                Some(Err(Failure::Other(e))) => rsx! {
                    Outcome { title: "Email not changed",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "{e}" }
                        p { "To try again, use " HintKey { icons::DockIcon { path: icons::PENCIL } } " next to your email on " HintKey { "Account" } " in the app." }
                    }
                },
            }
        }
        Footer {}
    }
}
