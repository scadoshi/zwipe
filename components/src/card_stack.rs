//! One group of a deck's cards as a stack: the cards overlap, each tucked
//! under the one above it so only its title strip shows, the last in full.
//! Which card tucks, which move down to reveal one, and which show in full
//! come from zwipe-ui's [`stacks::tucked`], [`stacks::shifted`] and
//! [`stacks::exposed`], with [`stacks::tucked_pushed`] in place of the first
//! two on phones.

use std::collections::HashSet;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ImageSize;
use zwipe_core::domain::deck::Board;
use zwipe_ui::card::turn::{Turn, UPSIDE_CLASS, upside_rotate};
use zwipe_ui::deck_cards::keys::card_label;
use zwipe_ui::deck_cards::spot::Spot;
use zwipe_ui::deck_cards::stacks;

use crate::flippable_card_image::{image_seen, mark_image_seen};
use crate::meld::{MeldSource, MeldToggle};
use crate::two_sided::two_sided;
use crate::{CardProxy, CardSheen, CopyFinishes};

/// The class that draws a covered card's [`CardProxy`] as its top strip only.
const STRIP_CLASS: &str = "card-proxy-strip";

/// One card in a [`CardStack`], with its copies in the deck.
#[derive(Debug, Clone, PartialEq)]
pub struct StackCard {
    /// The card.
    pub card: Card,
    /// Its copies; more than one shows a badge.
    pub qty: i32,
    /// The face it shows, `0` the front: a two-faced card shows its back after a flip.
    pub face: usize,
    /// Its board, where it isn't the main deck, named in its accessible name.
    pub board: Option<Board>,
    /// Whether it is starred (an MVP), which shows a star badge.
    pub starred: bool,
}

/// The stack of `cards`, top to bottom. `revealed` shows in full, the cards
/// after it moving down to make room, and floats once it has settled: a small
/// lift and a slow sway, which mark it in place of an outline.
/// A pointer over a card or focus on it calls `on_hover` and leaving calls
/// `on_leave`; a click or Enter calls `on_select`. Each names the card's [`Spot`]: the card in
/// the group keyed `group`, the stack's group on a page that shows one card in several stacks,
/// so what the reader does to one showing stays on it. A host with one group leaves it empty.
///
/// With no `on_hover` the stack is in tap mode, for phones, and carries the
/// `tap` class: a card's mouseenter, mouseleave, focus and blur call
/// nothing, since a webview fires them before a tap's click, and the click
/// stops at the card, so a host's tap-off handler above the stack never
/// sees it. A revealed card pushes the cards after it down in the layout
/// ([`stacks::tucked_pushed`]), so the stack grows over the page below it
/// instead of laying its cards over it. The layout changes in one frame, and
/// what it moved eases home with `translate` (the stack push), a compositor
/// move. While `dealing` the cards
/// rise into their slots one after another, the top card first, each slot
/// carrying its place in the stack for the stagger.
#[component]
pub fn CardStack(
    cards: Vec<StackCard>,
    #[props(default)] group: String,
    #[props(default)] revealed: Option<Uuid>,
    #[props(default)] dealing: bool,
    #[props(default)] on_hover: Option<EventHandler<Spot>>,
    #[props(default)] on_leave: Option<EventHandler<Spot>>,
    on_select: EventHandler<Spot>,
) -> Element {
    crate::count_render!("CardStack");
    crate::stack_push::use_stack_push();
    crate::card_tilt::use_card_tilt();
    let tap = on_hover.is_none();
    let at = revealed.and_then(|r| cards.iter().position(|c| c.card.scryfall_data.id == r));
    let (tucks, shifts) = if tap {
        (
            stacks::tucked_pushed(cards.len(), at),
            vec![false; cards.len()],
        )
    } else {
        (
            stacks::tucked(cards.len()),
            stacks::shifted(cards.len(), at),
        )
    };
    let full = stacks::exposed(cards.len(), at);
    // A meld half with its Meld on shows its melded card.
    let melds = try_use_context::<MeldSource>();
    // The melded cards of the stack's meld halves, fetched as the stack shows, so a half's first
    // Meld spins onto its melded card instead of waiting for it.
    let melded_ids: Vec<Uuid> = cards
        .iter()
        .filter_map(|c| c.card.scryfall_data.meld())
        .map(|m| m.result_id)
        .collect();
    use_effect(use_reactive!(|melded_ids| {
        if let Some(source) = melds {
            for id in melded_ids {
                source.prefetch(id);
            }
        }
    }));
    // The cards whose image failed to load, which draw their text instead.
    let failed: Signal<HashSet<Uuid>> = use_signal(HashSet::new);
    // The images whose bytes arrived here; the rest wait unseen and ease in.
    let loaded: Signal<HashSet<String>> = use_signal(HashSet::new);
    let hover = move |spot: Spot| {
        if let Some(handler) = on_hover {
            handler.call(spot);
        }
    };
    let leave = move |spot: Spot| {
        if let Some(handler) = on_leave {
            handler.call(spot);
        }
    };
    let mut stack_class = String::from("card-stack");
    if tap {
        stack_class.push_str(" tap");
    }
    if dealing {
        stack_class.push_str(" dealing");
    }
    let copies = try_use_context::<CopyFinishes>();
    rsx! {
        div { class: "{stack_class}", role: "list",
            for (index, (((StackCard { card, qty, face, board, starred }, tucked), shifted), exposed)) in cards.into_iter().zip(tucks).zip(shifts).zip(full).enumerate() {
                {
                    let id = card.scryfall_data.id;
                    let spot = Spot::new(&group, id);
                    let name = card.scryfall_data.name.clone();
                    let meld = MeldToggle::of(&card.scryfall_data, melds);
                    // The card a proxy draws: the melded card while Meld is on.
                    let proxy_card = meld.shown().map_or_else(|| card.clone(), |melded| Card { scryfall_data: melded.clone(), ..card.clone() });
                    let image = match meld.shown() {
                        Some(melded) => melded.shown_face_image_url(0, ImageSize::Normal),
                        None => card.scryfall_data.shown_face_image_url(face, ImageSize::Normal),
                    }
                    .map(str::to_owned);
                    // A double-faced card's two faces, one on each side of a card that turns; a meld
                    // half's own face and its melded card turn the same way. A flip card's one image
                    // turns upside down in place.
                    let total = card.scryfall_data.face_count();
                    let upside = upside_rotate(("stack-upside", id), &card.scryfall_data, face);
                    let sides = if total > 1 {
                        let turn = Turn::track(("stack", id), face, total);
                        Some((turn, turn.sides(total).map(|side| {
                            card.scryfall_data.shown_face_image_url(side, ImageSize::Normal).map(str::to_owned)
                        })))
                    } else {
                        meld.turn(("stack-meld", id)).zip(meld.fetched()).map(|(turn, melded)| {
                            (turn, turn.sides(2).map(|side| {
                                let card = if side == 0 { &card.scryfall_data } else { melded };
                                card.shown_face_image_url(0, ImageSize::Normal).map(str::to_owned)
                            }))
                        })
                    };
                    let finish = CopyFinishes::shown(copies, meld.shown().unwrap_or(&card.scryfall_data), None);
                    let mut class = String::from("card-stack-slot");
                    if tucked {
                        class.push_str(" tucked");
                    }
                    if shifted {
                        class.push_str(" shifted");
                    }
                    if revealed == Some(id) {
                        class.push_str(" revealed");
                    }
                    let label = card_label(&name, qty, board);
                    rsx! {
                        // `data-row` names the card, as a list row does, so a
                        // host can find the card under the cursor; `data-group` names
                        // the group, so the two name this showing of it.
                        div {
                            key: "{id}",
                            role: "listitem",
                            class: "{class}",
                            "data-row": "{id}",
                            "data-group": "{spot.group()}",
                            style: dealing.then(|| format!("--deal-i: {index}")),
                            button {
                                r#type: "button",
                                class: if revealed == Some(id) { "card-stack-card floatable floating" } else { "card-stack-card floatable" },
                                // Opens the card's details: they crossfade from an open card's.
                                "data-swap": "card",
                                "aria-label": "{label}",
                                onmouseenter: move |_| hover(spot),
                                onmouseleave: move |_| leave(spot),
                                onfocus: move |_| hover(spot),
                                onblur: move |_| leave(spot),
                                onclick: move |event: MouseEvent| {
                                    if tap {
                                        event.stop_propagation();
                                    }
                                    on_select.call(spot);
                                },
                                // An image that is missing or failed leaves the
                                // card's text in the card's box.
                                if let Some(src) = image.filter(|_| !failed.read().contains(&id)) {
                                    if let Some((turn, [up, down])) = sides {
                                        {two_sided(turn, None, stack_image(up, failed, loaded, id), stack_image(down, failed, loaded, id))}
                                    } else {
                                        // A flip card turns in a box that is the card's own,
                                        // so the turn never clips at the button's edge.
                                        if let Some(spin) = upside {
                                            div { class: UPSIDE_CLASS, style: "{spin}", {stack_image(Some(src), failed, loaded, id)} }
                                        } else {
                                            {stack_image(Some(src), failed, loaded, id)}
                                        }
                                    }
                                    CardSheen { finish }
                                } else {
                                    // A covered card shows only its strip: the
                                    // name and cost on one line.
                                    CardProxy {
                                        sd: proxy_card.scryfall_data,
                                        face,
                                        profile: Some(proxy_card.card_profile),
                                        class: if exposed { String::new() } else { STRIP_CLASS.to_owned() },
                                    }
                                }
                                // The star, the flag and the copies sit side by side at the top left.
                                if starred || crate::is_flagged(id) || qty > 1 {
                                    div { class: "card-stack-badges",
                                        if starred {
                                            crate::StarMark { class: "card-stack-star" }
                                        }
                                        if crate::is_flagged(id) {
                                            crate::FlagMark { class: "card-stack-flag" }
                                        }
                                        if qty > 1 {
                                            span { class: "card-stack-qty", "\u{d7}{qty}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A stack card's image at `src`, lazily loaded; one that fails marks card `id` in `failed`, so
/// the card draws its text instead. It waits unseen for its bytes, noted in `loaded`, then eases
/// in on the shared image-ready fade; an image already seen this session shows at once.
fn stack_image(
    src: Option<String>,
    mut failed: Signal<HashSet<Uuid>>,
    mut loaded: Signal<HashSet<String>>,
    id: Uuid,
) -> Element {
    rsx! {
        if let Some(src) = src {
            img {
                class: if image_seen(&src) || loaded.read().contains(&src) { "img-loaded" } else { "img-pending" },
                src: "{src}",
                alt: "",
                loading: "lazy",
                draggable: "false",
                onload: move |_| {
                    mark_image_seen(&src);
                    if !loaded.peek().contains(&src) {
                        loaded.write().insert(src.clone());
                    }
                },
                onerror: move |_| {
                    failed.write().insert(id);
                },
            }
        }
    }
}
