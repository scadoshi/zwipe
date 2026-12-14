//! The swipe surface for a browser: the app's stack of cards, dragged with
//! the mouse or a finger, plus arrow keys and one button per direction.
//!
//! A drag commits past [`COMMIT_PX`] along its axis; a shorter one springs
//! back. A committed card flies off on the app's exit keyframes while the
//! host's handler runs at once, so the next card takes a drag right away. A
//! down swipe never moves the card: it is the host's undo. The keys and the
//! dock's buttons ([`SwipeDock`]) go through [`SwipeControl`], so they
//! animate the same way a drag does, and a press before the last card is half way out is dropped, so
//! two exits overlap at most by half.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};
use zwipe_ui::stack::double_tap::{DoubleTap, Pointer};
use zwipe_ui::stack::throws::ThrowCounts;
use zwipe_ui::stack::{Direction, STACK_DEPTH, ghost_held};
use zwipe_ui::telemetry::SwipeDirection;
use zwipe_ui::timing::TOP_PAINT_GRACE;

use crate::icons::{ARROW_DOWN, ARROW_LEFT, ARROW_RIGHT, ARROW_UP};
use crate::keys::{PRESSED_KEY, guard_js, press_first_js};
use crate::swipe_lean::Lean;

/// A drag this far along its axis, in pixels, commits; the app's distance.
pub const COMMIT_PX: f64 = 90.0;

/// Degrees of tilt per pixel of horizontal drag, as in the app.
const TILT_PER_PX: f64 = 0.06;

/// Installs, once per page, a capture of a mouse or pen press on a web swipe stack's top card (or
/// the stack, during an undo's return) to that element, so the drag keeps its moves, its release
/// and no leave while the pointer runs past the card's box or over what sits beside it. A touch is
/// captured by the browser already.
const DRAG_CAPTURE_JS: &str = r"if (!window.__zwipeDragCapture) {
  window.__zwipeDragCapture = true;
  document.addEventListener('pointerdown', (e) => {
    if (e.pointerType === 'touch' || !(e.target instanceof Element) || e.target.closest('button')) return;
    const el = e.target.closest('.web-swipe-stack > .swipe-stack-card.top') || e.target.closest('.web-swipe-stack');
    if (el) try { el.setPointerCapture(e.pointerId); } catch (_) {}
  }, true);
}";

/// How long a card's exit runs on the web, in milliseconds: `web.css`'s
/// `--web-swipe-exit`.
const EXIT_MS: i64 = 320;

/// How long after a card starts flying off a key or button press plays:
/// half of [`EXIT_MS`], when the card is half way out.
const PRESS_GAP_MS: i64 = EXIT_MS / 2;

/// A direction a card can be swiped, down being the host's undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Swipe {
    /// Left.
    Left,
    /// Right.
    Right,
    /// Up.
    Up,
    /// Down, which never moves the card.
    Down,
}

impl From<Swipe> for SwipeDirection {
    fn from(swipe: Swipe) -> Self {
        match swipe {
            Swipe::Left => Self::Left,
            Swipe::Right => Self::Right,
            Swipe::Up => Self::Up,
            Swipe::Down => Self::Down,
        }
    }
}

impl Swipe {
    /// The arrow key that swipes this way.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Left => "ArrowLeft",
            Self::Right => "ArrowRight",
            Self::Up => "ArrowUp",
            Self::Down => "ArrowDown",
        }
    }

    /// The arrow icon its dock button shows, a path for [`DockIcon`](crate::icons::DockIcon).
    #[must_use]
    pub fn arrow(self) -> &'static str {
        match self {
            Self::Left => ARROW_LEFT,
            Self::Right => ARROW_RIGHT,
            Self::Up => ARROW_UP,
            Self::Down => ARROW_DOWN,
        }
    }

    /// The direction a card leaves by, for the exit keyframe and the screen's model; `None` for
    /// down, which undoes.
    #[must_use]
    pub fn exit(self) -> Option<Direction> {
        match self {
            Self::Left => Some(Direction::Left),
            Self::Right => Some(Direction::Right),
            Self::Up => Some(Direction::Up),
            Self::Down => None,
        }
    }

    /// Whether a key or button press of this swipe plays now, given how
    /// long ago, in milliseconds, the last card started flying off (`None`
    /// when none has). It plays once that card is half way out, so two exits
    /// overlap. Down always plays, having no exit.
    fn plays_after(self, since_last_exit_ms: Option<i64>) -> bool {
        self == Self::Down || since_last_exit_ms.is_none_or(|ms| ms >= PRESS_GAP_MS)
    }

    /// The swipe a drag of `(dx, dy)` pixels makes, if it went far enough.
    /// The longer axis decides.
    #[must_use]
    pub fn of_drag(dx: f64, dy: f64) -> Option<Self> {
        if dx.abs() >= dy.abs() {
            if dx >= COMMIT_PX {
                Some(Self::Right)
            } else if dx <= -COMMIT_PX {
                Some(Self::Left)
            } else {
                None
            }
        } else if dy <= -COMMIT_PX {
            Some(Self::Up)
        } else if dy >= COMMIT_PX {
            Some(Self::Down)
        } else {
            None
        }
    }
}

/// The swipe `key` (a `KeyboardEvent.key`) stands for on a swipe surface: an arrow, or the vim
/// letters `l`, `h`, `k` and `j`, with `u` for down. Letters answer in either case, so Caps Lock
/// doesn't turn them off, except `H`, which opens the shortcuts sheet.
#[must_use]
pub fn swipe_key(key: &str) -> Option<Swipe> {
    match key {
        "ArrowRight" | "l" | "L" => Some(Swipe::Right),
        "ArrowLeft" | "h" => Some(Swipe::Left),
        "ArrowUp" | "k" | "K" => Some(Swipe::Up),
        "ArrowDown" | "j" | "J" | "u" | "U" => Some(Swipe::Down),
        _ => None,
    }
}

/// The letter keys that swipe, beside the arrows ([`swipe_key`]).
pub const SWIPE_LETTERS: [&str; 9] = ["h", "j", "k", "l", "u", "J", "K", "L", "U"];

/// Resolves after `duration` on the browser's clock; off the browser it never resolves, so
/// nothing times there.
pub(crate) async fn sleep(duration: std::time::Duration) {
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::sleep(duration).await;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = duration;
        std::future::pending::<()>().await;
    }
}

/// A swipe or a lift asked for by a key or a button, which the stack plays on
/// its top card. `Copy`, so the host's key handler and buttons share it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwipeControl {
    swipe: Signal<Option<Swipe>>,
    lift: Signal<bool>,
    lean: Signal<Option<Lean>>,
    /// The swipe that fired last, with a flag that flips on every fire so its flash plays again.
    fired: Signal<Option<(Swipe, bool)>>,
    /// When the last card started flying off.
    exited_at: Signal<Option<DateTime<Utc>>>,
}

impl SwipeControl {
    /// Asks the stack to swipe its top card `swipe`.
    pub fn press(mut self, swipe: Swipe) {
        self.swipe.set(Some(swipe));
    }

    /// Asks the stack to lift its top card, as a double tap on it does.
    pub fn lift(mut self) {
        self.lift.set(true);
    }

    /// Takes the swipe asked for, if any, clearing it; the reader rereads on the next ask.
    pub fn take(mut self) -> Option<Swipe> {
        let asked = (self.swipe)();
        if asked.is_some() {
            self.swipe.set(None);
        }
        asked
    }

    /// Takes the swipe asked for as [`Self::take`] does, when it may play now: once the last card
    /// to fly off is half way out, so two exits overlap without a press landing on a card still
    /// leaving.
    pub fn take_press(self) -> Option<Swipe> {
        let swipe = self.take()?;
        let exited_at = *self.exited_at.peek();
        let since = exited_at.map(|at| Utc::now().signed_duration_since(at).num_milliseconds());
        swipe.plays_after(since).then_some(swipe)
    }

    /// Plays `swipe` as a key or button asks: through the stack while `card_on_top`, else down
    /// undoes at once ([`SwipeRoute::of`]) and flashes its button.
    pub fn route(self, swipe: Swipe, card_on_top: bool, on_undo: Callback<()>) {
        match SwipeRoute::of(swipe, card_on_top) {
            SwipeRoute::Stack => self.press(swipe),
            SwipeRoute::Undo => {
                self.fire(swipe);
                on_undo.call(());
            }
            SwipeRoute::Ignore => {}
        }
    }

    /// Notes how far a drag in progress leans, or none once it ends.
    pub fn lean(mut self, lean: Option<Lean>) {
        if *self.lean.peek() != lean {
            self.lean.set(lean);
        }
    }

    /// Notes that `swipe` played: the lean ends and its button flashes.
    pub fn fire(mut self, swipe: Swipe) {
        let odd = self.fired.peek().is_none_or(|(_, odd)| !odd);
        if swipe.exit().is_some() {
            self.exited_at.set(Some(Utc::now()));
        }
        self.lean(None);
        self.fired.set(Some((swipe, odd)));
    }

    /// Ends a lean as its stack goes, if the control is still there.
    pub fn end_lean(mut self) {
        if let Ok(mut lean) = self.lean.try_write()
            && lean.is_some()
        {
            *lean = None;
        }
    }

    /// The drag's lean, read reactively.
    #[must_use]
    pub fn leaning(self) -> Option<Lean> {
        (self.lean)()
    }

    /// The swipe that fired last, read reactively.
    #[must_use]
    pub fn fired(self) -> Option<(Swipe, bool)> {
        (self.fired)()
    }

    /// Sets the lean and the last fire as given.
    #[cfg(test)]
    pub(crate) fn set_feedback(mut self, lean: Option<Lean>, fired: Option<(Swipe, bool)>) {
        self.lean.set(lean);
        self.fired.set(fired);
    }
}

/// Where a key or button press goes on a surface whose pile can run out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeRoute {
    /// To the stack, which plays it on its top card.
    Stack,
    /// Straight to the host's undo.
    Undo,
    /// Nowhere, since no card is on top to take it.
    Ignore,
}

impl SwipeRoute {
    /// Routes `swipe` by whether a card is on top. With none, down goes
    /// straight to undo and never through [`SwipeControl`], where it would
    /// wait for the next stack to mount and swipe its first card.
    #[must_use]
    pub fn of(swipe: Swipe, card_on_top: bool) -> Self {
        match (card_on_top, swipe) {
            (true, _) => Self::Stack,
            (false, Swipe::Down) => Self::Undo,
            (false, _) => Self::Ignore,
        }
    }
}

/// A control with nothing asked for yet.
#[must_use]
pub fn use_swipe_control() -> SwipeControl {
    SwipeControl {
        swipe: use_signal(|| None),
        lift: use_signal(|| false),
        lean: use_signal(|| None),
        fired: use_signal(|| None),
        exited_at: use_signal(|| None),
    }
}

/// A swipe the stack plays: the direction, the card, where it was let go, and the dynamic throw
/// it flies on, if any.
type Thrown = (Swipe, Card, (f64, f64), Option<crate::Throw>);

/// One committed card on its way off the stack.
#[derive(Debug, Clone, PartialEq)]
struct Exiting {
    key: Uuid,
    /// The face it shows as it goes.
    face: usize,
    card: Card,
    direction: Direction,
    from_x: f64,
    from_y: f64,
    /// The dynamic throw it flies on, or none for the keyframe exit.
    throw: Option<crate::Throw>,
}

/// Where a drag started and where it is now, in window pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Drag {
    start: (f64, f64),
    now: (f64, f64),
}

impl Drag {
    fn delta(self) -> (f64, f64) {
        (self.now.0 - self.start.0, self.now.1 - self.start.1)
    }
}

/// The stack: `cards` top first, of which only the top takes input. A swipe
/// in `allowed` calls `on_swipe` with the top card; any other springs back.
/// `entering` names the side the top card comes back from after an undo,
/// and `on_entered` clears it once that keyframe ends. `on_top_shown` fires
/// once the top card's image has its bytes, failed, or has no art. Until
/// then, and for [`TOP_PAINT_GRACE`] after when it came in on top, the
/// stack draws, with `ghost`, the top card's ghost ([`GhostCard`](crate::GhostCard), in the
/// top card's own box) under its cards and hides the cards under the top,
/// so neither an empty slot nor another card shows while the top's image
/// arrives. `hold` keeps the ghost up regardless, for a pile the host has
/// yet to show. `faces`, when the host keeps each card's face there, is the
/// face every card shows: the top card's flip writes it, and a flip the host
/// writes elsewhere turns the image. A double tap on the top card lifts it
/// ([`CardLift`](crate::CardLift)) to fill most of the screen; a tap never
/// moves the card far enough to swipe, and nothing waits on a single tap,
/// which does nothing. With the Dynamic swipe style the top card takes the
/// dynamic swipe ([`use_dynamic_swipe`](crate::use_dynamic_swipe)) unless
/// motion is reduced: it moves and turns with the finger and flies off as
/// thrown, and keys and buttons throw it from rest.
///
/// A host that clips the stack can pass `lift_target` and render [`StackLift`] outside the clip
/// with the same signal. Otherwise the stack renders the lifted card beside the pile.
#[component]
pub fn SwipeStack(
    cards: Vec<Card>,
    allowed: Vec<Swipe>,
    control: SwipeControl,
    on_swipe: EventHandler<(Swipe, Card)>,
    #[props(default)] entering: Option<Direction>,
    #[props(default)] on_entered: Option<EventHandler<()>>,
    #[props(default)] on_top_shown: Option<EventHandler<()>>,
    #[props(default)] ghost: bool,
    #[props(default)] hold: bool,
    #[props(default)] faces: Option<Signal<HashMap<Uuid, usize>>>,
    #[props(default)] lift_target: Option<Signal<Option<(ScryfallData, usize)>>>,
) -> Element {
    let mut drag: Signal<Option<Drag>> = use_signal(|| None);
    use_hook(|| {
        document::eval(DRAG_CAPTURE_JS);
    });
    let mut taps = use_signal(DoubleTap::new);
    let local_lift = use_signal(|| None);
    let mut lifted = lift_target.unwrap_or(local_lift);
    crate::use_card_lift();
    crate::use_hover_tilt();
    // The cards whose image has loaded and decoded, failed, or has no art,
    // and the top whose image came in while it was the top, while it paints.
    let mut shown_cards: Signal<HashSet<Uuid>> = use_signal(HashSet::new);
    let mut painting: Signal<Option<Uuid>> = use_signal(|| None);
    let mut exiting: Signal<Vec<Exiting>> = use_signal(Vec::new);
    let mut throws: Signal<ThrowCounts> = use_signal(ThrowCounts::default);
    let top = cards.first().cloned();
    let allowed_for_control = allowed.clone();

    let commit = use_callback(move |(swipe, card, from, throw): Thrown| {
        control.fire(swipe);
        // A swipe while the top card enters takes that card where it is: its
        // enter ends now, so the card under it comes up without one.
        if entering.is_some()
            && let Some(handler) = on_entered
        {
            handler.call(());
        }
        if let Some(direction) = swipe.exit() {
            throws.write().thrown(card.scryfall_data.id);
            exiting.write().push(Exiting {
                key: Uuid::new_v4(),
                face: faces.map_or(0, |f| {
                    f.peek().get(&card.scryfall_data.id).copied().unwrap_or(0)
                }),
                card: card.clone(),
                direction,
                from_x: from.0,
                from_y: from.1,
                throw,
            });
        }
        on_swipe.call((swipe, card));
    });

    // A dynamic gesture: a throw plays as a swipe whose exiting card flies on from it, and a tap
    // counts toward the double tap that lifts the card.
    let top_for_gesture = top.clone();
    let allowed_for_gesture = allowed.clone();
    let on_gesture = use_callback(move |gesture: crate::Gesture| {
        // A lean clears even with no card left to throw.
        if let crate::Gesture::Leaned(lean) = gesture {
            control.lean(lean);
            return;
        }
        let Some(card) = top_for_gesture.clone() else {
            return;
        };
        match gesture {
            crate::Gesture::Thrown(swipe, throw) if allowed_for_gesture.contains(&swipe) => {
                let thrown = swipe.exit().map(|_| throw);
                commit.call((swipe, card, (throw.x, throw.y), thrown));
            }
            crate::Gesture::Thrown(..) | crate::Gesture::Leaned(_) => {}
            crate::Gesture::Tapped { from, to, touch } => {
                let pointer = if touch {
                    Pointer::Touch
                } else {
                    Pointer::Mouse
                };
                if taps.write().release(pointer, from, to, Utc::now()) {
                    let id = card.scryfall_data.id;
                    let face = faces.map_or(0, |f| f.peek().get(&id).copied().unwrap_or(0));
                    lifted.set(Some((card.scryfall_data, face)));
                }
            }
        }
    });
    let dynamic = crate::use_dynamic_swipe(on_gesture);
    // Only the start and end of a lean redraw the stack; the dock's buttons read each step.
    let leaning = use_memo(move || control.leaning().is_some());
    use_drop(move || control.end_lean());
    let dynamic_on = dynamic.on;
    let dynamic_allowed = crate::DynamicSwipe::allowed(&allowed);

    // The details' Image button or its key: lift the top card, as a double tap does.
    let top_for_lift = top.clone();
    let mut lift_asked = control.lift;
    use_effect(use_reactive!(|top_for_lift| {
        if !lift_asked() {
            return;
        }
        lift_asked.set(false);
        if let Some(card) = top_for_lift {
            let id = card.scryfall_data.id;
            let face = faces.map_or(0, |f| f.peek().get(&id).copied().unwrap_or(0));
            lifted.set(Some((card.scryfall_data, face)));
        }
    }));

    // A key or a button: play the swipe on the top card from rest, or drop
    // it while the last card is less than half way out.
    use_effect(use_reactive!(|top| {
        let Some(swipe) = control.take_press() else {
            return;
        };
        if !allowed_for_control.contains(&swipe) {
            return;
        }
        if let Some(card) = top {
            let throw = dynamic_on.then(|| crate::Throw::from_rest(swipe));
            commit.call((swipe, card, (0.0, 0.0), throw));
        }
    }));

    let allowed_for_release = allowed.clone();
    let top_for_release = top;
    let shown: Vec<Card> = cards.into_iter().take(STACK_DEPTH).collect();
    let count = shown.len();
    let allowed_up = allowed.contains(&Swipe::Up);
    let top_id = shown.first().map(|c| c.scryfall_data.id);
    let held = hold || ghost_held(top_id, &shown_cards.read(), painting());
    // A top whose image came in while it was the top has the grace to paint
    // before the ghost goes and the cards under it may show.
    let painting_now = painting();
    use_effect(use_reactive!(|painting_now| {
        if let Some(id) = painting_now {
            spawn(async move {
                sleep(TOP_PAINT_GRACE).await;
                if *painting.peek() == Some(id) {
                    painting.set(None);
                }
            });
        }
    }));

    let layers = shown.into_iter().enumerate().rev().map(|(i, card)| {
        let is_top = i == 0;
        let z = count.saturating_sub(i);
        let style = if is_top {
            let (dx, dy) = drag().map_or_default(Drag::delta);
            let horizontal = dx.abs() >= dy.abs();
            let tx = if horizontal { dx } else { 0.0 };
            let ty = if !horizontal && allowed_up {
                dy.min(0.0)
            } else {
                0.0
            };
            let rot = tx * TILT_PER_PX;
            let transition = if drag().is_some() {
                "transition: transform 0s;"
            } else {
                "transition: transform 0.3s cubic-bezier(0.34, 1.56, 0.64, 1);"
            };
            format!(
                "transform: translate({tx}px, {ty}px) rotate({rot}deg); {transition} z-index: {z};"
            )
        } else {
            format!("z-index: {z};")
        };
        let entering_class = match (is_top, entering) {
            (true, Some(Direction::Left)) => " card-stack-enter-left",
            (true, Some(Direction::Right)) => " card-stack-enter-right",
            (true, Some(Direction::Up)) => " card-stack-enter-up",
            _ => "",
        };
        let id = card.scryfall_data.id;
        Layer {
            id,
            key: throws.read().key(id),
            name: card.scryfall_data.name.clone(),
            is_top,
            class: format!(
                "swipe-stack-card{}{entering_class}",
                if is_top { " top" } else { "" }
            ),
            style,
            loaded: shown_cards.read().contains(&id),
            card,
            allowed: allowed.clone(),
        }
    });

    rsx! {
        div {
            class: format!(
                "swipe-stack web-swipe-stack{}{}",
                if held { " ghost-held" } else { "" },
                if dynamic_on { " dynamic-swipe" } else { "" },
            ),
            "data-leaning": leaning().then_some("true"),
            "data-dynamic-host": "{dynamic.host}",
            "data-allowed": "{dynamic_allowed}",
            // The cards under the top take no pointer, so a press that misses
            // the top card while it comes back from an undo lands here. It
            // ends the return, the card at rest under the pointer, and drags
            // the top card, so no swipe made during a return is lost.
            onpointerdown: move |e: Event<PointerData>| {
                let Some(handler) = on_entered.filter(|_| entering.is_some()) else {
                    return;
                };
                handler.call(());
                let p = e.client_coordinates();
                drag.set(Some(Drag { start: (p.x, p.y), now: (p.x, p.y) }));
            },
            onpointermove: move |e: Event<PointerData>| follow(&mut drag, &e, control),
            onpointerup: move |_| release(&mut drag, &allowed_for_release, top_for_release.clone(), commit, control),
            onpointerleave: move |_| let_go(&mut drag, control),
            onpointercancel: move |_| let_go(&mut drag, control),
            if held && ghost {
                crate::GhostCard {}
            }
            // Keyed by card and its throws, the loop's own node, so a swipe drops the top and
            // keeps every other card mounted, and a card that comes round again mounts afresh.
            for layer in layers {
                div {
                    key: "{layer.key}",
                    class: "{layer.class}",
                    style: "{layer.style}",
                    "aria-label": "{layer.name}",
                    // Only the top card takes the pointer (the cards under it
                    // have none), and the stack under it never sees its events.
                    onpointerdown: move |e: Event<PointerData>| {
                        e.stop_propagation();
                        if !layer.is_top {
                            return;
                        }
                        // A grab while the card comes back from an undo ends
                        // the return, the card at rest, so the drag counts.
                        if entering.is_some()
                            && let Some(handler) = on_entered
                        {
                            handler.call(());
                        }
                        let p = e.client_coordinates();
                        drag.set(Some(Drag { start: (p.x, p.y), now: (p.x, p.y) }));
                    },
                    onpointermove: move |e: Event<PointerData>| {
                        e.stop_propagation();
                        follow(&mut drag, &e, control);
                    },
                    onpointerup: move |e: Event<PointerData>| {
                        e.stop_propagation();
                        let start = (*drag.peek()).map(|d| d.start);
                        if layer.is_top && let Some(start) = start {
                            let p = e.client_coordinates();
                            let pointer = if e.pointer_type() == "touch" { Pointer::Touch } else { Pointer::Mouse };
                            if taps.write().release(pointer, start, (p.x, p.y), Utc::now()) {
                                let id = layer.card.scryfall_data.id;
                                let face = faces.map_or(0, |f| f.peek().get(&id).copied().unwrap_or(0));
                                lifted.set(Some((layer.card.scryfall_data.clone(), face)));
                            }
                        }
                        release(&mut drag, &layer.allowed, Some(layer.card.clone()), commit, control);
                    },
                    onpointerleave: move |e: Event<PointerData>| {
                        e.stop_propagation();
                        let_go(&mut drag, control);
                    },
                    onpointercancel: move |e: Event<PointerData>| {
                        e.stop_propagation();
                        let_go(&mut drag, control);
                    },
                    onanimationend: move |_| {
                        if layer.is_top && entering.is_some()
                            && let Some(handler) = on_entered
                        {
                            handler.call(());
                        }
                    },
                    StackCardImage {
                        card: layer.card.clone(),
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
            for gone in exiting() {
                ExitingCard {
                    key: "{gone.key}",
                    gone,
                    on_end: move |key: Uuid| exiting.write().retain(|e| e.key != key),
                }
            }
        }
        if lift_target.is_none() {
            StackLift { card: lifted }
        }
    }
}

/// The top card lifted off the stack, over the page, filling most of it. A clear tap beside it,
/// Esc or back sets it down onto the stack, and the stack clears `card` once it has.
#[component]
pub fn StackLift(mut card: Signal<Option<(ScryfallData, usize)>>) -> Element {
    let mut dismissing = use_signal(|| false);
    let reopen = crate::use_lift_reopen(card, dismissing);
    let mut open = use_signal(|| false);
    let layer = crate::use_overlay_back(open);
    use_effect(move || {
        let shown = card().is_some();
        if shown != *open.peek() && !*dismissing.peek() {
            open.set(shown);
        }
    });
    use_effect(move || {
        if !open() && card.peek().is_some() && !*dismissing.peek() {
            dismissing.set(true);
            spawn(async move {
                sleep(std::time::Duration::from_millis(crate::CARD_LIFT_MS)).await;
                reopen.end().await;
            });
        }
    });
    rsx! {
        if let Some((sd, face)) = card() {
            crate::CardLift {
                key: "{sd.id}",
                sd,
                face,
                closing: dismissing(),
                full: true,
                style: layer().map(|z| format!("--overlay-z: {z};")),
                on_close: move |()| open.set(false),
            }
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
    card: Card,
    allowed: Vec<Swipe>,
}

/// Moves a drag in progress to the pointer in `e`, and notes its lean on `control`.
fn follow(drag: &mut Signal<Option<Drag>>, e: &Event<PointerData>, control: SwipeControl) {
    let current = *drag.peek();
    if let Some(mut d) = current {
        let p = e.client_coordinates();
        d.now = (p.x, p.y);
        drag.set(Some(d));
        let (dx, dy) = d.delta();
        control.lean(Lean::of_drag(dx, dy, COMMIT_PX));
    }
}

/// Drops a drag in progress without a swipe.
fn let_go(drag: &mut Signal<Option<Drag>>, control: SwipeControl) {
    drag.set(None);
    control.lean(None);
}

/// Ends a drag in progress: a swipe in `allowed` commits `card`; any other springs back.
fn release(
    drag: &mut Signal<Option<Drag>>,
    allowed: &[Swipe],
    card: Option<Card>,
    commit: Callback<Thrown>,
    control: SwipeControl,
) {
    control.lean(None);
    let Some(d) = drag.take() else {
        return;
    };
    let (dx, dy) = d.delta();
    if let Some(swipe) = Swipe::of_drag(dx, dy).filter(|s| allowed.contains(s))
        && let Some(card) = card
    {
        let from = if swipe == Swipe::Up {
            (0.0, dy.min(0.0))
        } else {
            (dx, 0.0)
        };
        commit.call((swipe, card, from, None));
    }
}

/// One stack card's image, the top one flippable, on its face in `faces` when
/// the host shares them. It shows at once if this stack already had it in
/// (`loaded`), else only from its own load.
#[component]
fn StackCardImage(
    card: Card,
    is_top: bool,
    loaded: bool,
    faces: Option<Signal<HashMap<Uuid, usize>>>,
    on_load: EventHandler<()>,
) -> Element {
    let id = card.scryfall_data.id;
    let face = crate::use_shared_face(faces, id);
    rsx! {
        crate::FlippableCardImage {
            sd: card.scryfall_data.clone(),
            profile: Some(card.card_profile),
            size: ImageSize::Large,
            class: "card-image".to_string(),
            draggable: false,
            flippable: is_top,
            // The top card is one big card on its own; the ones under it hold still.
            sheen: if is_top { crate::SheenMotion::Drift } else { crate::SheenMotion::Still },
            trust_seen: loaded,
            face,
            on_face_change: crate::share_face(faces, id),
            on_load,
        }
    }
}

/// One card flying off on its exit keyframe, keyed by its own id so the
/// cards still flying keep their place when another one lands. `on_end`
/// takes the id once the flight ends.
#[component]
fn ExitingCard(gone: Exiting, on_end: EventHandler<Uuid>) -> Element {
    let key = gone.key;
    let rot = gone.from_x * TILT_PER_PX;
    let crate::ExitLook {
        class: exit_class,
        style,
        throw,
    } = crate::ExitLook::new(
        gone.throw,
        Some(gone.direction),
        gone.from_x,
        gone.from_y,
        rot,
    );
    rsx! {
        div {
            class: "swipe-stack-card swipe-stack-exiting {exit_class}",
            style: "{style}",
            "data-throw": throw,
            onanimationend: move |_| on_end.call(key),
            crate::FlippableCardImage {
                sd: gone.card.scryfall_data.clone(),
                profile: Some(gone.card.card_profile.clone()),
                size: ImageSize::Large,
                class: "card-image".to_string(),
                draggable: false,
                flippable: false,
                initial_face: gone.face,
            }
        }
    }
}

/// The swipes as an action dock beside the surface's own dock, which comes
/// in as `children`: one button per direction in `buttons`, each with its
/// arrow and the action's name, the name hiding below the breakpoint. The
/// two docks sit side by side at the bottom right on a wide window and the
/// swipes' stack over the other below it. A surface with one or two controls
/// of its own passes them as `tail` instead, after the swipes in their own
/// dock, so the whole set is one bar at every width. The buttons route as the arrow
/// keys do ([`SwipeRoute::of`]): through `control` while `card_on_top`,
/// else down calls `on_undo` and the rest are off. Down is off too while
/// `can_undo` says there is nothing to undo. While `ghost`, the swipes' buttons are ghosts; the
/// surface ghosts its own.
#[component]
pub fn SwipeDock(
    control: SwipeControl,
    buttons: Vec<(Swipe, &'static str)>,
    /// What the right swipe does, which its button lights in.
    #[props(default)]
    right_tone: crate::Tone,
    card_on_top: bool,
    on_undo: EventHandler<()>,
    /// Whether there is a swipe to undo; without one the down button is off.
    #[props(default = true)]
    can_undo: bool,
    /// Whether each button names its action beside the arrow; the app's are arrows only.
    #[props(default = true)]
    labeled: bool,
    /// Whether the buttons are the screen's loading ghosts.
    #[props(default)]
    ghost: bool,
    #[props(default)] tail: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "swipe-dock-pair",
            div {
                class: "action-dock swipe-dock",
                crate::SwipeArrows { control, buttons, right_tone, card_on_top, on_undo, can_undo, labeled, ghost }
                if let Some(tail) = tail {
                    {tail}
                }
            }
            {children}
        }
    }
}

/// Presses the top swipe card's flip control, which a card with two faces
/// has, else its Meld toggle, which a meld half has; on any other card
/// nothing happens.
pub fn flip_top_card() {
    document::eval(&press_first_js(
        ".swipe-stack-card.top",
        &crate::data_action::FLIP_OR_MELD,
    ));
}

/// Listens for arrow keys like [`use_swipe_keys`], routed by
/// [`SwipeRoute::of`]: through `control` while `card_on_top` says a card is
/// on top, else down calls `on_undo` and the rest do nothing.
pub fn use_swipe_keys_or_undo(
    control: SwipeControl,
    keys: Vec<Swipe>,
    card_on_top: Callback<(), bool>,
    on_undo: Callback<()>,
) {
    use_swipe_key_listener(
        keys,
        Letters::Vim,
        Callback::new(move |swipe: Swipe| control.route(swipe, card_on_top.call(()), on_undo)),
    );
}

/// The swipe a browse screen's key plays, on a pile that only goes on (left)
/// and back one (down): each key a dock button lacks plays the button
/// opposite it, so right and `l` go back one and up and `k` go on.
#[must_use]
pub fn browse_swipe(swipe: Swipe) -> Swipe {
    match swipe {
        Swipe::Left | Swipe::Up => Swipe::Left,
        Swipe::Right | Swipe::Down => Swipe::Down,
    }
}

/// [`use_swipe_keys_or_undo`] for a browse screen, whose pile only goes on
/// and back one: every arrow and `hjkl` key moves through it, by
/// [`browse_swipe`].
pub fn use_browse_keys(
    control: SwipeControl,
    card_on_top: Callback<(), bool>,
    on_undo: Callback<()>,
) {
    use_swipe_key_listener(
        vec![Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down],
        Letters::Vim,
        Callback::new(move |swipe: Swipe| {
            let swipe = browse_swipe(swipe);
            match SwipeRoute::of(swipe, card_on_top.call(())) {
                SwipeRoute::Stack => control.press(swipe),
                SwipeRoute::Undo => on_undo.call(()),
                SwipeRoute::Ignore => {}
            }
        }),
    );
}

/// Listens for the arrow keys in `keys` while this surface is the top one
/// and no text field or dialog has focus, and presses them on `control`.
/// Surfaces stack: one mounted over another takes the keys until it goes.
pub fn use_swipe_keys(control: SwipeControl, keys: Vec<Swipe>) {
    use_swipe_key_handler(keys, Callback::new(move |swipe| control.press(swipe)));
}

/// [`use_swipe_keys`] that hands each key to `on_key` instead, for a host
/// that answers a key itself when no card is on top, such as undo at the
/// end of the results.
pub fn use_swipe_key_handler(keys: Vec<Swipe>, on_key: Callback<Swipe>) {
    use_swipe_key_listener(keys, Letters::Arrows, on_key);
}

/// Which keys stand for a swipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Letters {
    /// The arrow keys alone.
    Arrows,
    /// The arrow keys and the swipe screens' `hjkl` and `u` ([`swipe_key`]).
    Vim,
}

/// The keys that swipe in `keys`' directions under `letters`.
fn swipe_keys(keys: &[Swipe], letters: Letters) -> Vec<&'static str> {
    let vim: &[&'static str] = match letters {
        Letters::Arrows => &[],
        Letters::Vim => &SWIPE_LETTERS,
    };
    keys.iter()
        .map(|s| s.key())
        .chain(
            vim.iter()
                .copied()
                .filter(|key| swipe_key(key).is_some_and(|s| keys.contains(&s))),
        )
        .collect()
}

/// Calls `on_key` with the swipe each of `keys`' keys stands for, under
/// `letters`, while this surface is the newest and the key reaches it.
fn use_swipe_key_listener(keys: Vec<Swipe>, letters: Letters, on_key: Callback<Swipe>) {
    let id = use_hook(Uuid::new_v4);
    use_hook(move || {
        let wanted = swipe_keys(&keys, letters);
        let script = SWIPE_KEYS_JS
            .replace("__KEY__", PRESSED_KEY)
            .replace("__ID__", &id.to_string())
            .replace("__KEYS__", &format!("{wanted:?}"))
            .replace("__GUARD__", &guard_js());
        spawn(async move {
            let mut keys_in = document::eval(&script);
            while let Ok(key) = keys_in.recv::<String>().await {
                if let Some(swipe) = swipe_key(&key) {
                    on_key.call(swipe);
                }
            }
        });
    });
    use_drop(move || {
        document::eval(&SWIPE_KEYS_DROP_JS.replace("__ID__", &id.to_string()));
    });
}

/// Registers a key listener for one surface. Only the newest registered
/// surface answers, never while a text field has focus or a dialog is open,
/// and never to a held key's repeats.
const SWIPE_KEYS_JS: &str = r"
window.__zwipeSwipe = window.__zwipeSwipe || [];
window.__zwipeSwipe.push('__ID__');
const wanted = __KEYS__;
const onKey = (e) => {
    const stack = window.__zwipeSwipe;
    if (!stack.length || stack[stack.length - 1] !== '__ID__') return;
    if (!wanted.includes(__KEY__) || !__GUARD__) return;
    e.preventDefault();
    if (e.repeat) return;
    dioxus.send(__KEY__);
};
window['__zwipeSwipeKey__ID__'] = onKey;
document.addEventListener('keydown', onKey);
";

/// Removes one surface's key listener.
const SWIPE_KEYS_DROP_JS: &str = r"
const onKey = window['__zwipeSwipeKey__ID__'];
if (onKey) document.removeEventListener('keydown', onKey);
delete window['__zwipeSwipeKey__ID__'];
window.__zwipeSwipe = (window.__zwipeSwipe || []).filter((id) => id !== '__ID__');
";

#[cfg(test)]
mod tests {
    use super::*;

    /// A mouse press on the top card captures the pointer, so a drag past the card's box still
    /// ends in a swipe; a touch is left to the browser's own capture.
    #[test]
    fn a_mouse_drag_is_captured_to_the_top_card() {
        assert!(DRAG_CAPTURE_JS.contains("el.setPointerCapture(e.pointerId)"));
        assert!(DRAG_CAPTURE_JS.contains("e.pointerType === 'touch'"));
        assert!(DRAG_CAPTURE_JS.contains("'.web-swipe-stack > .swipe-stack-card.top'"));
    }

    #[test]
    fn u_undoes_with_the_vim_letters() {
        let down = swipe_keys(&[Swipe::Down], Letters::Vim);
        for key in ["j", "J", "u", "U"] {
            assert!(down.contains(&key), "{key} in {down:?}");
        }
        assert!(
            !swipe_keys(&[Swipe::Down], Letters::Arrows).contains(&"u"),
            "a surface without the letters keeps u off"
        );
    }

    #[test]
    fn a_browse_key_plays_its_dock_button_or_the_one_opposite() {
        assert_eq!(browse_swipe(Swipe::Left), Swipe::Left);
        assert_eq!(browse_swipe(Swipe::Up), Swipe::Left);
        assert_eq!(browse_swipe(Swipe::Down), Swipe::Down);
        assert_eq!(browse_swipe(Swipe::Right), Swipe::Down);
    }

    #[test]
    fn a_short_drag_springs_back() {
        assert_eq!(Swipe::of_drag(89.0, 0.0), None);
        assert_eq!(Swipe::of_drag(0.0, -89.0), None);
    }

    #[test]
    fn a_card_on_top_takes_every_press() {
        for swipe in [Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down] {
            assert_eq!(SwipeRoute::of(swipe, true), SwipeRoute::Stack, "{swipe:?}");
        }
    }

    #[test]
    fn an_empty_pile_undoes_on_down_and_ignores_the_rest() {
        assert_eq!(SwipeRoute::of(Swipe::Down, false), SwipeRoute::Undo);
        for swipe in [Swipe::Left, Swipe::Right, Swipe::Up] {
            assert_eq!(
                SwipeRoute::of(swipe, false),
                SwipeRoute::Ignore,
                "{swipe:?}"
            );
        }
    }

    #[test]
    fn a_press_waits_until_the_last_card_is_half_way_out() {
        for swipe in [Swipe::Left, Swipe::Right, Swipe::Up] {
            assert!(swipe.plays_after(None), "{swipe:?}");
            assert!(!swipe.plays_after(Some(0)), "{swipe:?}");
            assert!(!swipe.plays_after(Some(PRESS_GAP_MS - 1)), "{swipe:?}");
            assert!(swipe.plays_after(Some(PRESS_GAP_MS)), "{swipe:?}");
            assert!(swipe.plays_after(Some(EXIT_MS)), "{swipe:?}");
        }
    }

    #[test]
    fn undo_never_waits() {
        assert!(Swipe::Down.plays_after(None));
        assert!(Swipe::Down.plays_after(Some(0)));
    }

    #[test]
    fn the_longer_axis_decides() {
        assert_eq!(Swipe::of_drag(120.0, 100.0), Some(Swipe::Right));
        assert_eq!(Swipe::of_drag(-120.0, 30.0), Some(Swipe::Left));
        assert_eq!(Swipe::of_drag(40.0, -95.0), Some(Swipe::Up));
        assert_eq!(Swipe::of_drag(-20.0, 95.0), Some(Swipe::Down));
    }
}

#[cfg(test)]
mod swipe_key_tests {
    use super::*;

    #[test]
    fn the_swipe_letters_are_exactly_the_letters_that_swipe() {
        for byte in b' '..=b'~' {
            let key = char::from(byte).to_string();
            assert_eq!(
                swipe_key(&key).is_some(),
                SWIPE_LETTERS.contains(&key.as_str()),
                "{key}"
            );
        }
    }
}

#[cfg(test)]
mod face_tests {
    use std::collections::HashMap;

    use dioxus::dioxus_core::NoOpMutations;
    use serde_json::{Value, json};

    use super::*;

    /// A real card, as the API serves it.
    const CARD_JSON: &str = include_str!("../../zwipe-ui/src/test_support/card.json");

    /// A transform card with an image per face, as Delver of Secrets is served.
    fn delver() -> Card {
        let mut card: Value = serde_json::from_str(CARD_JSON).unwrap();
        let sd = card.get_mut("scryfall_data").unwrap();
        let front = sd["image_uris"].clone();
        sd["image_uris"] = Value::Null;
        sd["oracle_text"] = Value::Null;
        sd["card_faces"] = json!([
            {
                "object": "card_face",
                "name": "Delver of Secrets",
                "mana_cost": "{U}",
                "type_line": "Creature — Human Wizard",
                "oracle_text": "At the beginning of your upkeep, look at the top card of your library.",
                "image_uris": front
            },
            {
                "object": "card_face",
                "name": "Insectile Aberration",
                "mana_cost": "",
                "type_line": "Creature — Human Insect",
                "oracle_text": "Flying",
                "image_uris": front
            }
        ]);
        serde_json::from_value(card).unwrap()
    }

    #[test]
    fn the_top_card_shows_the_face_the_host_shares() {
        fn app() -> Element {
            let card = delver();
            let faces = use_signal(|| HashMap::from([(card.scryfall_data.id, 1)]));
            rsx! {
                SwipeStack {
                    cards: vec![card],
                    allowed: vec![Swipe::Left, Swipe::Right],
                    control: use_swipe_control(),
                    on_swipe: |_| {},
                    faces,
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(r#"alt="Insectile Aberration""#), "{html}");
    }

    #[test]
    fn a_held_stack_draws_its_ghost_as_a_card_in_the_top_card_s_box() {
        fn app() -> Element {
            rsx! {
                SwipeStack {
                    cards: vec![delver()],
                    allowed: vec![Swipe::Left, Swipe::Right],
                    control: use_swipe_control(),
                    on_swipe: |_| {},
                    ghost: true,
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains(r#"<div class="swipe-stack-card swipe-stack-ghost-card" aria-hidden="true"><div class="flippable-card-wrapper card-image"><div class="flip-face"><img class="img-loaded card-ghost""#),
            "a stack card with the card's own wrapper and a card-shaped blank: {html}"
        );
        assert!(!html.contains("swipe-stack-ghost\""), "{html}");
    }

    /// Delver under another id and name, so a stack can hold several.
    fn delver_as(id: u128, name: &str) -> Card {
        let mut card = delver();
        card.scryfall_data.id = Uuid::from_u128(id);
        card.scryfall_data.name = name.to_owned();
        card
    }

    #[test]
    fn a_swipe_while_a_card_enters_ends_the_enter_before_it_swipes() {
        #[derive(Clone, Copy)]
        struct Log(Signal<Vec<&'static str>>);

        fn app() -> Element {
            let mut log = use_signal(Vec::new);
            use_context_provider(|| Log(log));
            let control = use_swipe_control();
            use_hook(move || control.press(Swipe::Right));
            rsx! {
                SwipeStack {
                    cards: vec![delver_as(1, "Incoming"), delver_as(2, "Under")],
                    allowed: vec![Swipe::Left, Swipe::Right],
                    control,
                    on_swipe: move |_| log.write().push("swiped"),
                    entering: Some(Direction::Left),
                    on_entered: move |()| log.write().push("entered"),
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        for _ in 0..4 {
            dom.process_events();
            dom.render_immediate(&mut NoOpMutations);
        }
        let Log(log) = dom.in_scope(ScopeId::APP, consume_context::<Log>);
        assert_eq!(
            *log.peek(),
            ["entered", "swiped"],
            "the incoming card's enter ends first, so the card under it has none"
        );
    }

    #[test]
    fn a_burst_of_undos_draws_only_its_final_card_entering() {
        fn app() -> Element {
            rsx! {
                SwipeStack {
                    cards: vec![delver_as(1, "Final"), delver_as(2, "Middle"), delver_as(3, "Under")],
                    allowed: vec![Swipe::Left, Swipe::Right],
                    control: use_swipe_control(),
                    on_swipe: |_| {},
                    entering: Some(Direction::Left),
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert_eq!(
            html.matches("card-stack-enter-").count(),
            1,
            "one enter: {html}"
        );
        assert!(
            html.contains(r#"class="swipe-stack-card top card-stack-enter-left""#)
                && html.contains(r#"aria-label="Final""#),
            "{html}"
        );
    }

    #[test]
    fn undo_is_off_with_nothing_to_undo() {
        fn app() -> Element {
            rsx! {
                SwipeDock {
                    control: use_swipe_control(),
                    buttons: vec![(Swipe::Left, "Skip"), (Swipe::Down, "Undo")],
                    card_on_top: true,
                    can_undo: false,
                    on_undo: |()| {},
                }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        let button = |label: &str| {
            let at = html.find(&format!("aria-label=\"{label}\"")).unwrap();
            let start = html[..at].rfind("<button").unwrap();
            let end = at.saturating_add(html[at..].find('>').unwrap());
            html[start..end].to_owned()
        };
        assert!(button("Undo").contains("disabled"), "Undo off: {html}");
        assert!(!button("Skip").contains("disabled"), "Skip on: {html}");
    }

    /// Runs `check` with a fresh control inside a running dom.
    fn with_control(check: fn(SwipeControl)) {
        fn app() -> Element {
            let control = use_swipe_control();
            use_hook(|| CHECK.with(|c| c.take().map(|check| check(control))));
            rsx! {}
        }
        thread_local! {
            static CHECK: std::cell::Cell<Option<fn(SwipeControl)>> = const { std::cell::Cell::new(None) };
        }
        CHECK.with(|c| c.set(Some(check)));
        VirtualDom::new(app).rebuild_in_place();
    }

    #[test]
    fn a_press_waits_while_the_last_card_is_less_than_half_way_out() {
        with_control(|control| {
            control.press(Swipe::Right);
            assert_eq!(control.take_press(), Some(Swipe::Right), "nothing flying");
            control.fire(Swipe::Right);
            control.press(Swipe::Left);
            assert_eq!(control.take_press(), None, "a card just left");
            control.press(Swipe::Down);
            assert_eq!(control.take_press(), Some(Swipe::Down), "undo always plays");
        });
    }

    #[test]
    fn a_press_with_no_card_undoes_on_down_only_and_a_fire_ends_the_lean() {
        with_control(|control| {
            let undone = std::rc::Rc::new(std::cell::Cell::new(false));
            let seen = std::rc::Rc::clone(&undone);
            let on_undo = Callback::new(move |()| seen.set(true));
            control.route(Swipe::Right, false, on_undo);
            assert_eq!(control.take(), None, "nothing on top takes it");
            control.route(Swipe::Down, false, on_undo);
            assert!(undone.get(), "down undoes at once");
            assert_eq!(control.fired().map(|(s, _)| s), Some(Swipe::Down));
            control.lean(crate::Lean::of_drag(60.0, 0.0, COMMIT_PX));
            assert!(control.leaning().is_some());
            control.fire(Swipe::Right);
            assert_eq!(control.leaning(), None);
            control.lean(crate::Lean::of_drag(60.0, 0.0, COMMIT_PX));
            control.end_lean();
            assert_eq!(control.leaning(), None, "the stack going ends it");
        });
    }
}
