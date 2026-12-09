use dioxus::prelude::*;
use zwipe_client::ClientError;

use crate::components::{OpenApp, Outcome, PageMeta};
use crate::{Footer, Nav, api};

/// Where an unsubscribe stands.
#[derive(Clone, PartialEq)]
enum Stage {
    /// Asking first, so a link scanner opening the page unsubscribes no one.
    Confirm,
    /// The request is out.
    Sending,
    /// The account gets no more of these emails.
    Done,
    /// The link is cut short or altered.
    DeadLink,
    /// The request failed or its answer was lost.
    Failed,
}

/// Whether `user` and `tag` look like a link's parts: a uuid and 64 hex characters. The server
/// checks the tag; this only spares a request for a link that is plainly cut short.
fn looks_whole(user: &str, tag: &str) -> bool {
    uuid::Uuid::parse_str(user).is_ok()
        && tag.len() == 64
        && tag.chars().all(|c| c.is_ascii_hexdigit())
}

#[component]
pub fn Unsubscribe(user: String, tag: String) -> Element {
    let mut stage = use_signal(|| {
        if looks_whole(&user, &tag) {
            Stage::Confirm
        } else {
            Stage::DeadLink
        }
    });

    let unsubscribe = move |_| {
        let (user, tag) = (user.clone(), tag.clone());
        stage.set(Stage::Sending);
        spawn(async move {
            let next = match api::client().unsubscribe(user, tag).await {
                Ok(()) => Stage::Done,
                Err(ClientError::UnprocessableEntity(_)) => Stage::DeadLink,
                Err(_) => Stage::Failed,
            };
            stage.set(next);
        });
    };

    let current = stage();
    rsx! {
        PageMeta {
            title: "Unsubscribe",
            description: "Stop occasional emails from Zwipe.",
            path: "/unsubscribe",
        }
        Nav {}
        main { id: "content", class: "page content-enter",
            match current {
                Stage::Done => rsx! {
                    Outcome { title: "Unsubscribed",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "You won't get these emails again." }
                    }
                },
                Stage::DeadLink => rsx! {
                    Outcome { title: "Link not valid",
                        actions: rsx! { OpenApp { label: "Open the app" } },
                        p { "Open the link from the email again." }
                    }
                },
                Stage::Confirm | Stage::Sending | Stage::Failed => rsx! {
                    Outcome { title: "Unsubscribe",
                        actions: rsx! {
                            button {
                                r#type: "button",
                                class: "btn-action btn-primary",
                                disabled: current == Stage::Sending,
                                onclick: unsubscribe,
                                if current == Stage::Sending { "Unsubscribing…" } else { "Unsubscribe" }
                            }
                        },
                        if current == Stage::Failed {
                            p { "That didn't go through. Try again in a minute." }
                        } else {
                            p { "Stop these emails from Zwipe?" }
                        }
                    }
                },
            }
        }
        Footer {}
    }
}
