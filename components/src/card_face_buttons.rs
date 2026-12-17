//! The Flip and Meld buttons a card image offers for a double-faced card or a meld half: under
//! the card wherever a [`FlippableCardImage`](crate::FlippableCardImage) draws them, and in the
//! featured cards' label rows (the deck page's and the phone strip's), which draw them through
//! [`use_label_flip`].

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::scryfall_data::ScryfallData;

use crate::icons::{DockIcon, FLIP};
use crate::meld::{MeldToggle, use_meld};
use crate::{MELD, data_action, share_face, use_shared_face};

/// A featured card's Flip and Meld for its label row, from [`use_label_flip`]: the image takes
/// [`face`](Self::face) and [`on_face_change`](Self::on_face_change) with
/// [`FlipControls::Host`](crate::FlipControls::Host), and the row leads with
/// [`buttons`](Self::buttons).
#[derive(Debug, Clone)]
pub(crate) struct LabelFlip {
    face: Signal<usize>,
    on_face_change: Option<EventHandler<usize>>,
    cur: usize,
    total: usize,
    meld: Option<MeldToggle>,
}

/// The label row's flip state for `sd`: the screen's shared face for the card where the screen
/// keeps `faces`, so its flip turns the card's details and rows too and theirs turn it.
pub(crate) fn use_label_flip(
    sd: &ScryfallData,
    faces: Option<Signal<HashMap<Uuid, usize>>>,
) -> LabelFlip {
    let own_face = use_signal(|| 0usize);
    let face = use_shared_face(faces, sd.id).unwrap_or(own_face);
    let meld = use_meld(sd);
    // A meld half showing its melded card turns that card's faces, not its own.
    let total = meld
        .shown()
        .map_or_else(|| sd.face_count(), ScryfallData::face_count);
    LabelFlip {
        face,
        on_face_change: share_face(faces, sd.id),
        cur: face().min(total.saturating_sub(1)),
        total,
        meld: meld.available().then_some(meld),
    }
}

impl LabelFlip {
    /// The face the image shows, and a click opens.
    pub(crate) fn face(&self) -> Signal<usize> {
        self.face
    }

    /// Hands a flip to the screen's shared faces, where it keeps them.
    pub(crate) fn on_face_change(&self) -> Option<EventHandler<usize>> {
        self.on_face_change
    }

    /// The name of what the image shows: the face turned to, or the melded card while Meld is
    /// on, else `sd`'s own name.
    pub(crate) fn shown_name(&self, sd: &ScryfallData) -> String {
        let view = self
            .meld
            .as_ref()
            .and_then(MeldToggle::shown)
            .unwrap_or(sd);
        view.card_faces
            .as_ref()
            .and_then(|faces| faces.get(self.cur))
            .map_or_else(|| view.name.clone(), |face| face.name.clone())
    }

    /// Flip for a double-faced card, then Meld for a meld half; nothing for a card with neither.
    pub(crate) fn buttons(&self) -> Element {
        rsx! {
            if self.total > 1 {
                {flip_button("card-flip-button", self.face, self.cur, self.total, self.on_face_change)}
            }
            if let Some(meld) = self.meld.clone() {
                {meld_button(meld)}
            }
        }
    }
}

/// Flip with classes `class`: turns a card with `total` faces from face `cur` to the next,
/// writing it to `face` and handing it to `on_face_change`. It wears the accent while a face
/// past the front shows, as the details drawer's Flip does. Its presses stop at the button, so
/// a flip never opens or swipes the card under it.
pub(crate) fn flip_button(
    class: &'static str,
    mut face: Signal<usize>,
    cur: usize,
    total: usize,
    on_face_change: Option<EventHandler<usize>>,
) -> Element {
    let on = cur != 0;
    rsx! {
        button {
            r#type: "button",
            class: if on { format!("{class} selected") } else { class.to_string() },
            "aria-label": "Flip",
            title: "Flip",
            "aria-pressed": "{on}",
            "data-action": data_action::FLIP,
            onclick: move |e| {
                e.stop_propagation();
                let next = cur.saturating_add(1).checked_rem(total).unwrap_or(0);
                face.set(next);
                if let Some(handler) = on_face_change {
                    handler.call(next);
                }
            },
            onpointerdown: move |e| e.stop_propagation(),
            onmousedown: move |e| e.stop_propagation(),
            ontouchstart: move |e| e.stop_propagation(),
            DockIcon { path: FLIP }
        }
    }
}

/// Meld for a meld half: shows the melded card in its place, wearing the accent while it does.
/// Its presses stop at the button, as Flip's do.
pub(crate) fn meld_button(meld: MeldToggle) -> Element {
    let on = meld.on();
    rsx! {
        button {
            r#type: "button",
            class: if on { "card-flip-button card-meld-button selected" } else { "card-flip-button card-meld-button" },
            "data-action": data_action::MELD,
            "aria-label": "Meld",
            title: "Meld",
            "aria-pressed": "{on}",
            onclick: move |e: MouseEvent| {
                e.stop_propagation();
                meld.toggle();
            },
            onpointerdown: move |e| e.stop_propagation(),
            onmousedown: move |e| e.stop_propagation(),
            ontouchstart: move |e| e.stop_propagation(),
            DockIcon { path: MELD }
        }
    }
}
