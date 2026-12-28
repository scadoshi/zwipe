use components::HintKey;
use dioxus::prelude::*;
use zwipe_client::ClientError;
use zwipe_ui::write_repeat;

use crate::components::{AppFailed, OpenApp, Outcome, OutcomeGhost, PAGE_LOAD_FAILED, PageMeta};
use crate::{Footer, Nav, api};

/// Why a verification didn't go through, and what the page says about it.
#[derive(Clone, PartialEq)]
enum Failure {
    /// Unknown, used or expired.
    DeadLink,
    /// The answer was lost: the verification may have gone through.
    Lost,
    /// The server is busy or failing, which says nothing about the link.
    Unreached(String),
    /// The link has no token, or the reply didn't read.
    Other(String),
}

/// What the page says for `error`.
fn failure_of(error: &ClientError) -> Failure {
    match error {
        // A lost answer is not a bad token, and the verification may have landed.
        ClientError::Network(_) => Failure::Lost,
        ClientError::Decode(_) => Failure::Other(error.to_user_message()),
        ClientError::TooManyRequests(_) | ClientError::InternalServerError(_) => {
            Failure::Unreached(error.to_user_message())
        }
        ClientError::BadRequest(_)
        | ClientError::Unauthorized(_)
        | ClientError::Forbidden(_)
        | ClientError::NotFound(_)
        | ClientError::Conflict(_)
        | ClientError::UnprocessableEntity(_)
        | ClientError::PayloadTooLarge(_) => Failure::DeadLink,
    }
}

#[component]
pub fn Verify(token: String) -> Element {
    let result: Resource<Result<(), Failure>> = use_resource(use_reactive!(|token| {
        async move {
            api::link_token(&token).await;
            if token.is_empty() {
                return Err(Failure::Other(
                    "This link is missing its code. Open it from the email again.".to_string(),
                ));
            }

            api::client()
                .verify_email(token)
                .await
                .map_err(|e| failure_of(&e))
        }
    }));

    rsx! {
        PageMeta {
            title: "Verify email",
            description: "Verify the email address on your Zwipe account.",
            path: "/verify",
        }
        Nav {}
        main { id: "content", class: "page content-enter",
            match &*result.read() {
                None => rsx! {
                    AppFailed { message: PAGE_LOAD_FAILED }
                    OutcomeGhost { label: "Verifying" }
                },
                Some(Ok(())) => rsx! {
                    Outcome { title: "Email verified",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                    }
                },
                // A mail scanner opening the link first spends it and does the
                // verifying, so a dead link can't claim it failed.
                Some(Err(Failure::DeadLink)) => rsx! {
                    Outcome { title: "Link already used or expired",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "If you haven't verified yet, use " HintKey { "Resend" } " on " HintKey { "Account" } " in the app for a new link." }
                    }
                },
                Some(Err(Failure::Lost)) => rsx! {
                    Outcome { title: write_repeat::LINK_UNCONFIRMED_TITLE,
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { {write_repeat::VERIFY_LOST} }
                        p { "If not, use " HintKey { "Resend" } " on " HintKey { "Account" } " in the app for a new link." }
                    }
                },
                Some(Err(Failure::Unreached(e))) => rsx! {
                    Outcome { title: write_repeat::LINK_UNCONFIRMED_TITLE,
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "{e}." }
                        p { "Reload the page to use your link again." }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A busy or failing server says nothing about the link.
    #[test]
    fn a_busy_or_failing_server_is_not_a_dead_link() {
        for error in [
            ClientError::TooManyRequests("too many requests, try again in a minute".to_owned()),
            ClientError::InternalServerError(String::new()),
        ] {
            assert!(failure_of(&error) != Failure::DeadLink, "{error:?}");
        }
        for error in [
            ClientError::BadRequest(String::new()),
            ClientError::Unauthorized(String::new()),
            ClientError::NotFound(String::new()),
        ] {
            assert!(failure_of(&error) == Failure::DeadLink, "{error:?}");
        }
    }
}
