//! Stacked card swipe component.
//!
//! Renders up to [`STACK_DEPTH`] cards from a slice as a peeking stack. Only
//! the top card tracks gestures, through the dynamic swipe ([`use_dynamic_swipe`]), the one way a
//! finger or a mouse moves a card here. When a swipe commits, two things happen *simultaneously*:
//!
//! 1. The card is pushed onto an internal `exiting_overlay` and rendered as a
//!    detached layer above the stack, which flies on from the throw and removes
//!    itself on `animationend`.
//! 2. The parent's `on_swipe_*` callback fires immediately so `current_index`
//!    advances right away: the card beneath becomes the new top on the very
//!    next render and is interactive without delay.
//!
//! Down-swipes do not exit. They fire `on_swipe_down` for undo, and the card
//! springs back to rest.
//!
//! Undo uses the `entering` signal: when set to `Some(dir)`, the freshly-
//! restored top card plays a keyframe animation entering from `dir`, then the
//! stack clears the signal on `animationend`, or as soon as a swipe commits,
//! which ends the return with the card at rest.

use std::collections::{HashMap, HashSet};

use chrono::Utc;
use components::swipe_stack::{Swipe, SwipeControl};
use components::{
    DynamicSwipe, Gesture, GhostCard, Throw, share_face, use_dynamic_swipe, use_shared_face,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_profile::CardProfile;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};
use zwipe_ui::stack::double_tap::{DoubleTap, Pointer};
use zwipe_ui::stack::ghost_held;
use zwipe_ui::stack::throws::ThrowCounts;
use zwipe_ui::timing::TOP_PAINT_GRACE;

use crate::inbound::components::interactions::gesture_math;
use crate::inbound::components::interactions::swipe::config::SwipeConfig;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::screens::deck::card::components::flippable_card_image::FlippableCardImage;
use crate::inbound::screens::deck::card::components::image_preview::ImagePreview;

/// How many cards are rendered at once (top + peeking underneath).
pub const STACK_DEPTH: usize = 10;

/// Vertical offset per peek layer in pixels.
const PEEK_OFFSET_PX: f64 = 0.0;
/// Scale reduction per peek layer.
const PEEK_SCALE_STEP: f64 = 0.0;

/// One committed card mid-exit.
#[derive(Clone, PartialEq)]
struct ExitingCard {
    /// This exit's own key, so two exits of one card never share an element.
    key: Uuid,
    id: Uuid,
    direction: Direction,
    card: Card,
    /// The throw it flies on.
    throw: Throw,
}

/// The stack's swipe callbacks, one per direction.
#[derive(Clone, Copy)]
struct SwipeHandlers {
    left: EventHandler<Card>,
    right: EventHandler<Card>,
    up: EventHandler<Card>,
    down: EventHandler<Card>,
    /// The screen's dock control, whose buttons light and flash with the stack's swipes.
    control: Option<SwipeControl>,
}

impl SwipeHandlers {
    /// Notes that a swipe toward `dir` played, flashing its dock button.
    fn fire(self, dir: Direction) {
        if let Some(control) = self.control {
            control.fire(Swipe::from(dir));
        }
    }
}

/// One card of the stack as it draws, worked out before the markup so the
/// markup's loop can key each card by its id.
struct Layer {
    id: Uuid,
    /// The card's key, new each time it comes round again after leaving.
    key: String,
    name: String,
    is_top: bool,
    class: String,
    style: String,
    /// Whether this stack already had the card's image in.
    loaded: bool,
    sd: ScryfallData,
    /// The card's roles and tags, which a no-art proxy lists.
    profile: CardProfile,
}

/// A swipe committed while the top card comes back from an undo ends the return: a down swipe
/// undoes again; any other takes the top card, and the card under it comes up without a return of
/// its own.
fn take_hold(entering: &mut Signal<Option<Direction>>) {
    if entering.peek().is_some() {
        entering.set(None);
    }
}

/// Plays a dynamic throw of `card` toward `dir`: a down throw is the undo, and any other flies its
/// exiting card on from the throw as the handler runs. A return under way ends first
/// ([`take_hold`]), so the card that comes up has none of its own.
fn throw_card(
    mut entering: Signal<Option<Direction>>,
    mut exiting_overlay: Signal<Vec<ExitingCard>>,
    mut throws: Signal<ThrowCounts>,
    handlers: &SwipeHandlers,
    card: &Card,
    dir: Direction,
    throw: Throw,
) {
    handlers.fire(dir);
    take_hold(&mut entering);
    let on_exit = match dir {
        Direction::Down => {
            handlers.down.call(card.clone());
            return;
        }
        Direction::Left => handlers.left,
        Direction::Right => handlers.right,
        Direction::Up => handlers.up,
    };
    throws.write().thrown(card.scryfall_data.id);
    exiting_overlay.write().push(ExitingCard {
        key: Uuid::new_v4(),
        id: card.scryfall_data.id,
        direction: dir,
        card: card.clone(),
        throw,
    });
    on_exit.call(card.clone());
}

/// A peeking card stack with gesture-driven commit-or-return behavior. A double tap on the top
/// card lifts it ([`ImagePreview`], full) to fill most of the screen; a tap never moves the card
/// far enough to swipe, and nothing waits on a single tap, which does nothing.
#[component]
pub fn SwipeStack(
    /// Window of cards to render, top-first. Typically
    /// `cards[current_index..].take(STACK_DEPTH)`.
    cards: Vec<Card>,
    /// Gesture thresholds and allowed directions.
    config: SwipeConfig,
    /// Fires immediately on left-swipe commit (skip).
    on_swipe_left: EventHandler<Card>,
    /// Fires immediately on right-swipe commit (add/remove).
    on_swipe_right: EventHandler<Card>,
    /// Fires immediately on up-swipe commit (maybeboard).
    on_swipe_up: EventHandler<Card>,
    /// Fires immediately on down-swipe (undo; no exit animation).
    on_swipe_down: EventHandler<Card>,
    /// When `Some(dir)`, the new top card plays a keyframe entering from
    /// `dir`. The stack clears this signal on `animationend`.
    entering: Signal<Option<Direction>>,
    /// Fires once the top card's image has its bytes, failed, or has no art.
    #[props(default)]
    on_top_shown: Option<EventHandler<()>>,
    /// Whether to draw the ghost card under the cards until the top card's
    /// image is in and has had [`TOP_PAINT_GRACE`] to paint, while the cards
    /// under the top stay hidden, so neither an empty slot nor another card
    /// shows. The ghost is a stack card in the top card's own box.
    #[props(default)]
    ghost: bool,
    /// Keeps the ghost up regardless, for a pile the host has yet to show.
    #[props(default)]
    hold: bool,
    /// Every card's shown face where the screen keeps them: the top card's flip writes it, and
    /// a flip the screen writes elsewhere (its details drawer) turns the image.
    #[props(default)]
    faces: Option<Signal<HashMap<Uuid, usize>>>,
    /// Set by the screen's Image button: the stack lifts its top card, as a double tap does, and
    /// clears it.
    #[props(default)]
    lift: Option<Signal<bool>>,
    /// The screen's dock control: its buttons swipe the top card, and light and flash with the
    /// stack's own swipes.
    #[props(default)]
    control: Option<SwipeControl>,
) -> Element {
    // The cards whose image has loaded and decoded, failed, or has no art,
    // and the top whose image came in while it was the top, while it paints.
    let mut shown_cards: Signal<HashSet<Uuid>> = use_signal(HashSet::new);
    let mut painting: Signal<Option<Uuid>> = use_signal(|| None);
    let mut taps = use_signal(DoubleTap::new);
    let mut lifted: Signal<Option<(ScryfallData, usize)>> = use_signal(|| None);
    let lift_dismissing = use_signal(|| false);
    let top_sd = cards.first().map(|c| c.scryfall_data.clone());
    use_effect(use_reactive!(|top_sd| {
        let Some(mut asked) = lift else {
            return;
        };
        if !asked() {
            return;
        }
        asked.set(false);
        if let Some(sd) = top_sd {
            let face = faces.map_or(0, |f| f.peek().get(&sd.id).copied().unwrap_or(0));
            lifted.set(Some((sd, face)));
        }
    }));
    // In-flight exiting cards. Each entry is rendered as an overlay layer
    // flying on its throw and removes itself on animationend.
    // Multiple cards may be exiting concurrently during rapid swiping.
    let mut exiting_overlay: Signal<Vec<ExitingCard>> = use_signal(Vec::new);
    // Each card's exits, which its key carries, so a card that comes round again mounts afresh.
    let throws: Signal<ThrowCounts> = use_signal(ThrowCounts::default);

    let visible = cards.into_iter().take(STACK_DEPTH).collect::<Vec<_>>();
    let n = visible.len();
    let top_id = visible.first().map(|c| c.scryfall_data.id);
    let held = hold || ghost_held(top_id, &shown_cards.read(), painting());
    // A top whose image came in while it was the top has the grace to paint
    // before the ghost goes and the cards under it may show.
    let painting_now = painting();
    use_effect(use_reactive!(|painting_now| {
        if let Some(id) = painting_now {
            spawn(async move {
                crate::outbound::timer::sleep(TOP_PAINT_GRACE).await;
                if *painting.peek() == Some(id) {
                    painting.set(None);
                }
            });
        }
    }));

    let handlers = SwipeHandlers {
        left: on_swipe_left,
        right: on_swipe_right,
        up: on_swipe_up,
        down: on_swipe_down,
        control,
    };
    // A dynamic gesture: a throw plays as a swipe whose exiting card flies on from it, and a tap
    // counts toward the double tap that lifts the card.
    let top_for_gesture = visible.first().cloned();
    let allowed = config.allowed_directions.clone();
    let on_gesture = use_callback(move |gesture: Gesture| {
        // A lean clears even with no card left to throw.
        if let Gesture::Leaned(lean) = gesture {
            if let Some(control) = control {
                control.lean(lean);
            }
            return;
        }
        let Some(card) = top_for_gesture.clone() else {
            return;
        };
        match gesture {
            Gesture::Thrown(swipe, throw) => {
                let dir = Direction::from(swipe);
                if allowed.contains(&dir) {
                    throw_card(
                        entering,
                        exiting_overlay,
                        throws,
                        &handlers,
                        &card,
                        dir,
                        throw,
                    );
                }
            }
            Gesture::Leaned(_) => {}
            Gesture::Tapped { from, to, touch } => {
                let pointer = if touch {
                    Pointer::Touch
                } else {
                    Pointer::Mouse
                };
                if taps.write().release(pointer, from, to, Utc::now()) {
                    let face = faces.map_or(0, |f| {
                        f.peek().get(&card.scryfall_data.id).copied().unwrap_or(0)
                    });
                    lifted.set(Some((card.scryfall_data, face)));
                }
            }
        }
    });
    let dynamic = use_dynamic_swipe(on_gesture);
    use_drop(move || {
        if let Some(control) = control {
            control.end_lean();
        }
    });
    let dynamic_allowed = DynamicSwipe::allowed(
        &config
            .allowed_directions
            .iter()
            .map(|&d| Swipe::from(d))
            .collect::<Vec<_>>(),
    );
    // A dock button swipes the top card as a drag would, from rest.
    let top_for_press = visible.first().cloned();
    let press_allowed = config.allowed_directions;
    use_effect(use_reactive!(|top_for_press| {
        let Some(swipe) = control.and_then(SwipeControl::take_press) else {
            return;
        };
        let dir = Direction::from(swipe);
        let Some(card) = top_for_press.filter(|_| press_allowed.contains(&dir)) else {
            return;
        };
        throw_card(
            entering,
            exiting_overlay,
            throws,
            &handlers,
            &card,
            dir,
            Throw::from_rest(swipe),
        );
    }));
    let layers = visible.into_iter().enumerate().rev().map(|(i, card)| {
        let is_top = i == 0;
        let peek_i = gesture_math::layout_index(i);
        // i < n, so this never floors.
        let z = n.saturating_sub(i);

        // The peeking cards take the `.swipe-stack-card` class's
        // transition (0.12s ease-out), so a promotion to the top
        // interpolates. The sheet carries the top card with the swipe,
        // through its own translate and rotate.
        let style = if is_top {
            format!("transform: translate(0px, 0px) rotate(0deg); z-index: {z};")
        } else {
            // Peeking layer behind the top card.
            let ty = peek_i * PEEK_OFFSET_PX;
            let scale = 1.0 - peek_i * PEEK_SCALE_STEP;
            format!("transform: translateY({ty}px) scale({scale}); z-index: {z};")
        };

        // Apply an enter-keyframe class only on the top card, and
        // only when the parent requested one (after undo).
        let entering_class = if is_top {
            match entering() {
                Some(Direction::Left) => " card-stack-enter-left",
                Some(Direction::Right) => " card-stack-enter-right",
                Some(Direction::Up) => " card-stack-enter-up",
                Some(Direction::Down) => " card-stack-enter-down",
                None => "",
            }
        } else {
            ""
        };

        let class = format!(
            "swipe-stack-card{}{}",
            if is_top { " top" } else { "" },
            entering_class
        );

        let card_id = card.scryfall_data.id;
        Layer {
            id: card_id,
            key: throws.read().key(card_id),
            name: card.scryfall_data.name.clone(),
            is_top,
            class,
            style,
            loaded: shown_cards.read().contains(&card_id),
            profile: card.card_profile,
            sd: card.scryfall_data,
        }
    });

    rsx! {
        div {
            class: format!(
                "swipe-stack{} dynamic-swipe",
                if held { " ghost-held" } else { "" },
            ),
            "data-dynamic-host": "{dynamic.host}",
            "data-allowed": "{dynamic_allowed}",
            if held && ghost {
                GhostCard {}
            }
            // Render back-to-front so the DOM order matches z-index painting.
            // Keyed by card and its throws, the loop's own node, so a swipe drops the top and
            // keeps every other card mounted, and a card that comes round again mounts afresh.
            for layer in layers {
                div {
                    key: "{layer.key}",
                    class: "{layer.class}",
                    style: "{layer.style}",
                    "aria-label": "{layer.name}",

                    onanimationend: move |_| {
                        // Enter keyframe finished: clear the request.
                        if layer.is_top && entering.peek().is_some() {
                            entering.set(None);
                        }
                    },

                    StackCardImage {
                        sd: layer.sd,
                        profile: layer.profile,
                        is_top: layer.is_top,
                        loaded: layer.loaded,
                        faces,
                        on_load: move |()| {
                            if layer.is_top && !shown_cards.peek().contains(&layer.id) {
                                painting.set(Some(layer.id));
                            }
                            shown_cards.write().insert(layer.id);
                            if layer.is_top && let Some(handler) = on_top_shown {
                                handler.call(());
                            }
                        },
                    }
                }
            }

            // In-flight exiting cards, each keyed by its own exit so the others keep their element
            // (and their flight) when one lands. Down-swipes never enter the overlay (they trigger
            // undo synchronously), so we filter them defensively.
            for exiting in exiting_overlay().into_iter().filter(|e| !matches!(e.direction, Direction::Down)) {
                ExitingLayer {
                    key: "{exiting.key}",
                    exiting,
                    faces,
                    on_end: move |key: Uuid| exiting_overlay.write().retain(|e| e.key != key),
                }
            }
        }
        ImagePreview { card: lifted, dismissing: lift_dismissing, full: true, faces }
    }
}

/// One card flying off the stack on its throw. `on_end` takes its key once the exit ends.
#[component]
fn ExitingLayer(
    exiting: ExitingCard,
    faces: Option<Signal<HashMap<Uuid, usize>>>,
    on_end: EventHandler<Uuid>,
) -> Element {
    let (key, id) = (exiting.key, exiting.id);
    let components::ExitLook {
        class: exit_class,
        style,
        throw,
    } = components::ExitLook::new(
        Some(exiting.throw),
        components::swipe_stack::Swipe::from(exiting.direction).exit(),
        exiting.throw.x,
        exiting.throw.y,
        exiting.throw.rot,
    );
    rsx! {
        div {
            class: "swipe-stack-card swipe-stack-exiting {exit_class}",
            style: "{style}",
            "data-throw": throw,
            onanimationend: move |_| on_end.call(key),
            // Same element as the resting/peek cards (non-flippable here) so the fly-off matches,
            // and image-less cards show their text frame instead of going blank.
            FlippableCardImage {
                profile: Some(exiting.card.card_profile),
                sd: exiting.card.scryfall_data,
                size: ImageSize::Large,
                class: "card-image".to_string(),
                draggable: false,
                flippable: false,
                // On the face it showed as it went.
                initial_face: faces.map_or(0, |faces| faces.peek().get(&id).copied().unwrap_or(0)),
            }
        }
    }
}

/// One stack card's image, the top one flippable, on its face in `faces` when the screen shares
/// them. It shows at once if this stack already had it in (`loaded`), else only from its own load.
#[component]
fn StackCardImage(
    sd: ScryfallData,
    profile: CardProfile,
    is_top: bool,
    loaded: bool,
    faces: Option<Signal<HashMap<Uuid, usize>>>,
    on_load: EventHandler<()>,
) -> Element {
    let id = sd.id;
    let face = use_shared_face(faces, id);
    rsx! {
        FlippableCardImage {
            sd,
            profile: Some(profile),
            size: ImageSize::Large,
            class: "card-image".to_string(),
            draggable: false,
            flippable: is_top,
            // The top card is one big card on its own; the ones under it hold still.
            sheen: if is_top { components::SheenMotion::Drift } else { components::SheenMotion::Still },
            trust_seen: loaded,
            face,
            on_face_change: share_face(faces, id),
            on_load,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use dioxus::dioxus_core::Mutation;

    use super::*;

    thread_local! {
        static EXITS: Cell<Option<Signal<Vec<ExitingCard>>>> = const { Cell::new(None) };
    }

    /// One exit of the fixture card, under its own key.
    fn exit_of(card: &Card) -> ExitingCard {
        ExitingCard {
            key: Uuid::new_v4(),
            id: card.scryfall_data.id,
            direction: Direction::Up,
            card: card.clone(),
            throw: Throw::from_rest(Swipe::Up),
        }
    }

    /// The overlay as the stack draws it: two exits of one card in flight.
    #[component]
    fn Overlay() -> Element {
        let exits = use_signal(|| {
            let json = include_str!("../../../../../../../zwipe-ui/src/test_support/card.json");
            let card: Card = serde_json::from_str(json).expect("the fixture parses");
            vec![exit_of(&card), exit_of(&card)]
        });
        EXITS.with(|e| e.set(Some(exits)));
        rsx! {
            for exiting in exits() {
                ExitingLayer {
                    key: "{exiting.key}",
                    exiting,
                    faces: None,
                    on_end: move |_| {},
                }
            }
        }
    }

    /// When one exit lands the other keeps its element: a new one would play its exit again.
    #[test]
    fn an_exit_landing_leaves_the_others_in_flight() {
        let mut dom = VirtualDom::new(Overlay);
        dom.rebuild_in_place();
        let mut exits = EXITS.with(Cell::get).expect("the overlay drew");
        dom.in_runtime(|| {
            exits.write().remove(0);
        });
        dom.mark_dirty(ScopeId::ROOT);
        let patch = dom.render_immediate_to_vec().edits;
        assert!(
            patch.iter().all(|edit| !matches!(
                edit,
                Mutation::LoadTemplate { .. }
                    | Mutation::ReplaceWith { .. }
                    | Mutation::CreatePlaceholder { .. }
            )),
            "{patch:?}"
        );
        assert!(
            patch
                .iter()
                .any(|edit| matches!(edit, Mutation::Remove { .. })),
            "{patch:?}"
        );
    }
}
