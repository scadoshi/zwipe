//! A swipe surface's docked details: the card's details standing beside it on a wide window, on
//! the face the surface keeps for the card.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;

use crate::{CardDetailsPanel, CardStatsFolds, share_face, use_shared_face};

/// `card`'s details docked beside it, on the face `faces` holds for it, which their Flip turns.
/// With `stats` the card's stats end them, and `next`, the card under it, has its stats fetched
/// too. The rest goes to the [`CardDetailsPanel`]. Mount it fresh for each card, so its face is
/// that card's.
#[component]
pub fn DockedDetails(
    card: Card,
    next: Option<Card>,
    faces: Signal<HashMap<Uuid, usize>>,
    #[props(default = true)] stats: bool,
    #[props(default = true)] send_to: bool,
    #[props(default)] describe_tag: Option<Callback<String, Option<String>>>,
    #[props(default)] on_examples: Option<Callback<String>>,
    #[props(default)] on_printings: Option<EventHandler<()>>,
    #[props(default)] on_image: Option<EventHandler<()>>,
) -> Element {
    let id = card.scryfall_data.id;
    let face = use_shared_face(Some(faces), id);
    rsx! {
        CardDetailsPanel {
            card: card.clone(),
            send_to,
            describe_tag,
            on_examples,
            on_printings,
            on_image,
            face,
            on_face_change: share_face(Some(faces), id),
            body_end: stats.then(|| rsx! {
                div { class: "card-details-stats",
                    CardStatsFolds { card, next }
                }
            }),
        }
    }
}
