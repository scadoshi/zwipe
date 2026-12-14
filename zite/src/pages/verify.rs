use components::HintKey;
use dioxus::prelude::*;
use zwipe_client::ClientError;
use zwipe_ui::write_repeat;

use crate::components::{OpenApp, Outcome, OutcomeGhost, PageMeta};
use crate::{Footer, Nav, api};

/// Why a verification didn't go through, and what the page says about it.
#[derive(Clone, PartialEq)]
enum Failure {
    /// Unknown, used or expired.
    DeadLink,
    /// The answer was lost: the verification may have gone through.
    Lost,
    /// The link has no token, or the reply didn't read.
    Other(String),
}

#[component]
pub fn Verify(token: String) -> Element {
    let result: Resource<Result<(), Failure>> = use_resource(move || {
        let token = token.clone();
        async move {
            api::in_browser().await;
            if token.is_empty() {
                return Err(Failure::Other(
                    "This link is missing its code. Open it from the email again.".to_string(),
                ));
            }

            api::client().verify_email(token).await.map_err(|e| {
                if matches!(e, ClientError::Network(_)) {
                    Failure::Lost
                } else if matches!(e, ClientError::Decode(_)) {
                    Failure::Other(e.to_user_message())
                } else {
                    Failure::DeadLink
                }
            })
        }
    });

    rsx! {
        PageMeta {
            title: "Verify email",
            description: "Verify the email address on your Zwipe account.",
            path: "/verify",
        }
        Nav {}
        main { id: "content", class: "page content-enter",
            match &*result.read() {
                None => rsx! { OutcomeGhost { label: "Verifying" } },
                Some(Ok(())) => rsx! {
                    Outcome { title: "Email verified",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "You can close this page and go back to the app." }
                    }
                },
                // A mail scanner opening the link first spends it and does the
                // verifying, so a dead link can't claim it failed.
                Some(Err(Failure::DeadLink)) => rsx! {
                    Outcome { title: "Link already used or expired",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "If you already verified, you're all set. If not, use " HintKey { "Resend" } " on " HintKey { "Account" } " in the app for a new link." }
                    }
                },
                Some(Err(Failure::Lost)) => rsx! {
                    Outcome { title: write_repeat::LINK_UNCONFIRMED_TITLE,
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { {write_repeat::VERIFY_LOST} }
                        p { "If not, use " HintKey { "Resend" } " on " HintKey { "Account" } " in the app for a new link." }
                    }
                },
                Some(Err(Failure::Other(e))) => rsx! {
                    Outcome { title: "Verification failed",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "{e}" }
                        p { "Use " HintKey { "Resend" } " on " HintKey { "Account" } " in the app for a new link." }
                    }
                },
            }
        }
        Footer {}
    }
}
