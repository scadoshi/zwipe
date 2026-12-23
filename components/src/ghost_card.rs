//! Card ghosts. A swipe card's ghost is a card-shaped blank in a stack card of its own, so the
//! card's own rules give it the top card's exact box at every width, under a stack whose top
//! card's image is still on its way, or in a stack of its own while a pile loads or where it has
//! run out. A card page's image and dock and a card list's rows ghost here too, each in the
//! loaded element's own classes.

use dioxus::prelude::*;
use orangui::{Button, ButtonVariant};
use zwipe_ui::hint::Span;

use crate::hint::HintSpans;
use crate::icons::{self, DockIcon};
use crate::no_match::CLEAR_FILTERS;

/// A blank in a card image's shape (Scryfall's 672 by 936), in the place a card's image shows,
/// so it sizes as the card's image does.
const CARD_GHOST_SRC: &str =
    "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='672' height='936'/%3E";

/// The top card's ghost: a stack card holding a card-shaped blank in the card's own wrapper,
/// drawn in a `.swipe-stack`. `note` says why there is no card (a filter left nothing to deal)
/// and `detail`, under it, what may be the reason, inside the card's box. `spans` is a note with
/// key chips in it, such as the buttons that deal more, drawn as a hint line draws them. With
/// `on_clear` a filter emptied the pile: a Clear filters button under `note` calls it, and the
/// card is no longer hidden from assistive tech, so its note and button are read.
#[component]
pub fn GhostCard(
    #[props(default)] note: Option<String>,
    #[props(default)] detail: Option<String>,
    #[props(default)] spans: Vec<Span>,
    #[props(default)] on_clear: Option<EventHandler<()>>,
) -> Element {
    let hidden = on_clear.is_none().then_some("true");
    rsx! {
        div { class: "swipe-stack-card swipe-stack-ghost-card", "aria-hidden": hidden,
            div { class: "flippable-card-wrapper card-image",
                div { class: "flip-face",
                    img { class: "img-loaded card-ghost", src: CARD_GHOST_SRC, alt: "", draggable: false }
                    if let Some(note) = note {
                        div { class: "card-ghost-note",
                            span { {note} }
                            if let Some(detail) = detail {
                                span { class: "skeleton-note-detail", {detail} }
                            }
                            if let Some(on_clear) = on_clear {
                                Button {
                                    variant: ButtonVariant::Action,
                                    class: "card-ghost-clear",
                                    onclick: move |_| on_clear.call(()),
                                    {CLEAR_FILTERS}
                                }
                            }
                        }
                    } else if !spans.is_empty() {
                        div { class: "card-ghost-note",
                            span { HintSpans { spans } }
                        }
                    }
                }
            }
        }
    }
}

/// The ghost of a swipe stack's top card where no stack draws: while a pile is on its way, or
/// where it has run out (`note` and `detail`, or `spans`, say why). It is [`GhostCard`] in a stack
/// of its own, so it takes the top card's box exactly and the card lands where its ghost was.
/// `on_clear` offers Clear filters under `note`, as on [`GhostCard`].
#[component]
pub fn CardGhost(
    #[props(default)] note: Option<String>,
    #[props(default)] detail: Option<String>,
    #[props(default)] spans: Vec<Span>,
    #[props(default)] on_clear: Option<EventHandler<()>>,
) -> Element {
    let hidden = on_clear.is_none().then_some("true");
    rsx! {
        div { class: "swipe-stack web-swipe-stack card-ghost-stack", "aria-hidden": hidden,
            GhostCard { note, detail, spans, on_clear }
        }
    }
}

/// A card's image while its card loads, where a [`crate::FlippableCardImage`] goes: the image's
/// own wrapper around a card-shaped blank, so the card lands in its ghost's box.
#[component]
pub fn CardImageGhost() -> Element {
    rsx! {
        div { class: "flippable-card-wrapper", "aria-hidden": "true",
            div { class: "flip-face",
                img { class: "img-loaded card-ghost", src: CARD_GHOST_SRC, alt: "", draggable: false }
            }
        }
    }
}

/// A card page's dock while its card loads: Send to, Share and the details button,
/// each a ghost in its own box, so the dock lands at its size.
#[component]
pub fn CardPageDockGhost() -> Element {
    rsx! {
        div { class: "action-dock action-dock-right", "aria-hidden": "true",
            for i in 0..2 {
                span { key: "{i}", class: "action-dock-btn ghost-box", DockIcon { path: icons::SEND } }
            }
            span { class: "action-dock-btn ghost-box", DockIcon { path: icons::SEND } }
        }
    }
}

/// A [`CardRowGhost`]'s name width in ch, a commander name's.
const CARD_ROW_GHOST_NAME: &[u16] = &[14];
/// A [`CardRowGhost`]'s pips, a two-color commander's.
const CARD_ROW_GHOST_PIPS: [&str; 2] = ["w", "u"];
/// Words as wide as a [`CardRowGhost`]'s price.
const CARD_ROW_GHOST_PRICE: &str = "$0.00";
/// Words as wide as a [`CardRowGhost`]'s power and toughness.
const CARD_ROW_GHOST_STAT: &str = "0/0";

/// A card row while its list loads, in the loaded row's own elements: the art's box, the name's
/// head with its arrow, then the tags, the pips, price and stat each in its own box in its own
/// color with its words drawn invisible, so the row lands at its height.
///
/// `name` is the name's words, each a bar that many characters wide, wrapping as a long name's
/// words do. `tag` is words as wide as the tag a loaded row puts before its name, such as a count
/// of skips, for a list whose rows carry one.
#[component]
pub fn CardRowGhost(
    #[props(default = CARD_ROW_GHOST_NAME)] name: &'static [u16],
    #[props(default)] tag: Option<&'static str>,
) -> Element {
    rsx! {
        div { class: "card-row", "aria-hidden": "true",
            div { class: "card-row-compact",
                div { class: "skeleton-bar card-row-art" }
                div { class: "card-row-body",
                    div { class: "card-row-head",
                        crate::FoldCaret { class: "ghost-box" }
                        if let Some(tag) = tag {
                            span { class: "card-row-stat ghost-box", {tag} }
                        }
                        span { class: "card-row-name",
                            for (i , chars) in name.iter().enumerate() {
                                // The space a long name breaks its line at.
                                if i > 0 {
                                    " "
                                }
                                span { class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                            }
                        }
                    }
                    div { class: "card-row-tags",
                        span { class: "card-row-colors ghost-box",
                            for code in CARD_ROW_GHOST_PIPS {
                                i { key: "{code}", class: "ms ms-{code} ms-cost ms-shadow" }
                            }
                        }
                        span { class: "card-row-price ghost-box", {CARD_ROW_GHOST_PRICE} }
                        span { class: "card-row-stat ghost-box", {CARD_ROW_GHOST_STAT} }
                    }
                }
            }
        }
    }
}
