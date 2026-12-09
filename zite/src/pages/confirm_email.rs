use components::{HintKey, LinkButton, Panel, Skeleton, SkeletonBar, icons};
use dioxus::prelude::*;
use zwipe_client::ClientError;
use zwipe_ui::write_repeat;

use crate::components::PageMeta;
use crate::{APP_BASE, Nav, api};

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
        main { id: "content", class: "form-page content-enter",
            match &*result.read() {
                None => rsx! {
                    Panel {
                        title_h1: true,
                        centered: true,
                        title_bar: rsx! {
                            SkeletonBar { class: "outcome-ghost-title" }
                        },
                        Skeleton { label: "Confirming", SkeletonBar { class: "outcome-ghost-line" } }
                    }
                },
                Some(Ok(())) => rsx! {
                    div { class: "outcome-success",
                    Panel { title: "Email changed", title_h1: true, centered: true,
                        actions: rsx! { LinkButton { href: "{APP_BASE}", "Open the app" } },
                        p { class: "card-summary", "Your account uses this address now. You can close this page and go back to the app." }
                    }
                    }
                },
                Some(Err(Failure::DeadLink)) => rsx! {
                    div { class: "outcome-error",
                    Panel { title: "Link already used or expired", title_h1: true, centered: true,
                        actions: rsx! { LinkButton { href: "{APP_BASE}", "Open the app" } },
                        p { class: "card-summary", "If you already confirmed, your new email is active. " HintKey { "Account" } " in the app shows which email your account uses." }
                    }
                    }
                },
                Some(Err(Failure::Taken)) => rsx! {
                    div { class: "outcome-error",
                    Panel { title: "Email not changed", title_h1: true, centered: true,
                        actions: rsx! { LinkButton { href: "{APP_BASE}", "Open the app" } },
                        p { class: "card-summary", "Another account started using this address after you asked for it. Your email is the same as before." }
                    }
                    }
                },
                Some(Err(Failure::Lost)) => rsx! {
                    div { class: "outcome-error",
                    Panel { title: write_repeat::LINK_UNCONFIRMED_TITLE, title_h1: true, centered: true,
                        actions: rsx! { LinkButton { href: "{APP_BASE}", "Open the app" } },
                        p { class: "card-summary", {write_repeat::CONFIRM_EMAIL_LOST} }
                    }
                    }
                },
                Some(Err(Failure::Other(e))) => rsx! {
                    div { class: "outcome-error",
                    Panel { title: "Email not changed", title_h1: true, centered: true,
                        actions: rsx! { LinkButton { href: "{APP_BASE}", "Open the app" } },
                        p { class: "card-summary", "{e}" }
                        p { class: "card-summary", "To try again, use " HintKey { icons::DockIcon { path: icons::PENCIL } } " next to your email on " HintKey { "Account" } " in the app." }
                    }
                    }
                },
            }
        }
    }
}
