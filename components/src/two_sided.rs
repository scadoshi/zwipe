//! A double-faced card drawn as one card with two sides, turned about its vertical axis to show
//! the other face: the turn every flip uses, the card lift's included (its sides wear the same
//! classes, though its drag drives the turn). The logic is [`Turn`].

use dioxus::prelude::*;
use zwipe_ui::card::turn::Turn;

/// A card with two sides, `up` drawn on the side that faces the viewer unturned and `down` on
/// the other, turned by `turn`'s half turns. `mark`, where the host has one, names the card and
/// the face showing (`data-face`), for the card details' crossfade. Each side sizes as its
/// content does; the side down lies over the side up.
pub(crate) fn two_sided(turn: Turn, mark: Option<&str>, up: Element, down: Element) -> Element {
    let turns = turn.half_turns();
    // The side turned away is hidden from screen readers, so only the face showing is read.
    let back_up = !turns.is_multiple_of(2);
    rsx! {
        div { class: "two-sided", style: "--flip-turns: {turns}", "data-face": mark,
            div { class: "two-sided-face", "aria-hidden": back_up.then_some("true"), {up} }
            div { class: "two-sided-face two-sided-back", "aria-hidden": (!back_up).then_some("true"), {down} }
        }
    }
}
