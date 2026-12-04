use components::Panel;
use dioxus::prelude::*;
use zwipe_client::ClientError;

use crate::components::PageMeta;
use crate::{Nav, api};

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
        main { id: "content", class: "form-page unsubscribe content-enter",
            match current {
                Stage::Done => rsx! {
                    div { class: "outcome-success",
                    Panel { title: "Unsubscribed", title_h1: true, centered: true,
                        p { class: "card-summary", "You won't get these emails again." }
                    }
                    }
                },
                Stage::DeadLink => rsx! {
                    div { class: "outcome-error",
                    Panel { title: "Link not valid", title_h1: true, centered: true,
                        p { class: "card-summary", "Open the link from the email again." }
                    }
                    }
                },
                Stage::Confirm | Stage::Sending | Stage::Failed => rsx! {
                    Panel { title: "Unsubscribe", title_h1: true, centered: true,
                        actions: rsx! {
                            button {
                                r#type: "button",
                                class: "panel-action",
                                disabled: current == Stage::Sending,
                                onclick: unsubscribe,
                                if current == Stage::Sending { "Unsubscribing…" } else { "Unsubscribe" }
                            }
                        },
                        if current == Stage::Failed {
                            p { class: "card-summary", "That didn't go through. Try again in a minute." }
                        } else {
                            p { class: "card-summary", "Stop these emails from Zwipe?" }
                        }
                    }
                },
            }
        }
    }
}
