//! The printing picker's cover flow, shared by the app and the web: one flat
//! row, the selected printing large in the middle and clear of its
//! neighbors, the others stacked under each other on either side, each
//! further one smaller, more overlapped and darker, every card sliding to its
//! new place as the selection moves. Only cards on the same side overlap, and
//! they keep their order as they slide, so no card ever passes through
//! another. A sideways wheel or trackpad scroll and a drag or swipe
//! across the stage step one printing; a tap on a side card brings it to the
//! middle. The host keeps the selection in `index`, so its own keys, step
//! buttons and Save read the same one.
//!
//! While the host fetches the printings, the flow is their ghost: card-shaped
//! ghosts laid in the flow's places. The same flow then takes the
//! printings, so the row stays in place as they arrive.

use std::collections::HashMap;

use dioxus::html::geometry::WheelDelta;
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};
use zwipe_ui::card::finish::Finish;
use zwipe_ui::card::turn::{Turn, UPSIDE_CLASS, upside_rotate};

use crate::back_online::use_back_online;
use crate::flippable_card_image::{decoded, mark_image_seen};
use crate::two_sided::two_sided;
use crate::{CardProxy, CardSheen, SheenMotion};

/// Answers once the browser has drawn three frames, by then the flow's
/// layers are painted.
const PRIME_JS: &str = r"
await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(done))));
dioxus.send(true);
";

/// Answers after three seconds: the longest the flow waits on its middle
/// image before it shows.
const PRIME_LIMIT_JS: &str = r"
await new Promise((done) => setTimeout(done, 3000));
dioxus.send(true);
";

/// How far a wheel or trackpad scrolls, in pixels, to move one printing.
const WHEEL_STEP_PX: f64 = 60.0;

/// How far a drag or swipe runs, in pixels, to move one printing.
const DRAG_STEP_PX: f64 = 50.0;

/// One wheel line, in pixels: a mouse wheel that scrolls three lines a
/// notch moves one printing a notch, as a pixel wheel's notch does.
const WHEEL_LINE_PX: f64 = 20.0;

/// One wheel page, in pixels.
const WHEEL_PAGE_PX: f64 = 400.0;

/// Which way a step through the printings goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// To the printing before.
    Back,
    /// To the printing after.
    Forward,
}

/// A wheel movement along its longer axis, in pixels, whatever unit it
/// came in.
fn wheel_px(delta: &WheelDelta) -> f64 {
    let scale = match delta {
        WheelDelta::Pixels(_) => 1.0,
        WheelDelta::Lines(_) => WHEEL_LINE_PX,
        WheelDelta::Pages(_) => WHEEL_PAGE_PX,
    };
    let moved = delta.strip_units();
    let along = if moved.x.abs() > moved.y.abs() {
        moved.x
    } else {
        moved.y
    };
    along * scale
}

/// The step a wheel movement of `px` makes from the `carried` pixels toward
/// the next one, and what it leaves carried. One movement steps at most one
/// printing, forward when positive, once the carry reaches
/// [`WHEEL_STEP_PX`], and a step starts the carry over, so a mouse notch is
/// one printing however many pixels it reports and a trackpad's run of small
/// movements steps once per [`WHEEL_STEP_PX`]. A movement that is not finite
/// makes none and leaves the carry as it was.
fn wheel_step(carried: f64, px: f64) -> (Option<Step>, f64) {
    if !px.is_finite() {
        return (None, carried);
    }
    let rest = carried + px;
    if rest >= WHEEL_STEP_PX {
        (Some(Step::Forward), 0.0)
    } else if rest <= -WHEEL_STEP_PX {
        (Some(Step::Back), 0.0)
    } else {
        (None, rest)
    }
}

/// How far one printing's image has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrival {
    /// Loaded and decoded, so it paints as soon as it shows.
    Decoded,
    /// It failed to load.
    Failed,
}

/// How far each printing's image has come, and how often a failed one was
/// tried again, so a retry gives the image a new `src` the browser fetches
/// afresh.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Arrivals {
    states: HashMap<String, Arrival>,
    retries: HashMap<String, u32>,
}

impl Arrivals {
    /// How far the image at `url` has come; `None` while on its way.
    fn get(&self, url: &str) -> Option<Arrival> {
        self.states.get(url).copied()
    }

    fn set(&mut self, url: &str, arrival: Arrival) {
        self.states.insert(url.to_owned(), arrival);
    }

    /// The `src` for `url`: the URL itself on the first try, then with a
    /// fragment naming the retry, which the server never sees.
    fn src(&self, url: &str) -> String {
        match self.retries.get(url) {
            Some(n) => format!("{url}#retry-{n}"),
            None => url.to_owned(),
        }
    }

    /// Tries the image at `url` again if it failed. Returns whether it did.
    fn retry(&mut self, url: &str) -> bool {
        if self.get(url) != Some(Arrival::Failed) {
            return false;
        }
        self.states.remove(url);
        let n = self.retries.entry(url.to_owned()).or_insert(0);
        *n = n.saturating_add(1);
        true
    }

    /// Tries every failed image again. Returns whether any had failed.
    fn retry_failed(&mut self) -> bool {
        let failed: Vec<String> = self
            .states
            .iter()
            .filter(|(_, arrival)| **arrival == Arrival::Failed)
            .map(|(url, _)| url.clone())
            .collect();
        for url in &failed {
            self.retry(url);
        }
        !failed.is_empty()
    }
}

/// What one printing's card draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tile {
    /// A card-shaped ghost, its image loading hidden under it.
    Ghost,
    /// The image, fading in and then shown over its ghost, which stays
    /// under it still: an image a phone has not painted yet shows the ghost,
    /// never an empty card.
    Shown,
    /// The set name on a plain card: no art, or the image failed.
    Missing,
}

impl Tile {
    /// Whether the ghost draws.
    fn ghost(self) -> bool {
        matches!(self, Self::Ghost | Self::Shown)
    }

    /// Whether the image shows.
    fn image_shown(self) -> bool {
        self == Self::Shown
    }
}

/// The tile for a printing that `has_art`, its image at `arrival` (`None` while on its way).
/// The ghost stays under the image once it shows, so no frame shows an
/// empty card.
fn tile(has_art: bool, arrival: Option<Arrival>) -> Tile {
    match (has_art, arrival) {
        (true, None) => Tile::Ghost,
        (true, Some(Arrival::Decoded)) => Tile::Shown,
        (true, Some(Arrival::Failed)) | (false, _) => Tile::Missing,
    }
}

/// The melded cards of a meld half's printings, each the other side its printing turns to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlowMelds {
    /// Whether the printings show their melded cards.
    pub on: bool,
    /// Each printing's melded card fetched so far, by the printing's Scryfall id.
    pub cards: HashMap<Uuid, ScryfallData>,
}

/// The printings in a cover flow, the one at `index` in the middle, each on
/// its `face` (0 for the front; a card without that face shows its front). A tap
/// on the middle card calls `on_pick`, when given (a host that only shows
/// printings leaves it out). While `loading`, the flow is the printings'
/// ghost and `printings` is not read. Each card keeps its place by its own
/// printing's id. A meld half's printing whose melded card is in `melds` is one card with the
/// melded card on its other side, spun onto it while `melds` is on.
/// Each printing draws its foil sheen, drifting on the middle card: as a copy in `finish` where the
/// host picks one and the printing is sold in it, else as its default copy ([`Finish::shown`]).
#[component]
pub fn CoverFlow(
    printings: Vec<Card>,
    mut index: Signal<usize>,
    #[props(default)] on_pick: Option<EventHandler<()>>,
    #[props(default)] loading: bool,
    #[props(default)] face: usize,
    #[props(default)] finish: Option<CardFinish>,
    #[props(default)] melds: FlowMelds,
) -> Element {
    crate::use_hover_tilt();
    crate::turn_mark::use_turn_mark();
    let dynamic = crate::dynamic_focus::use_dynamic_focus();
    let stage_id = use_hook(|| format!("cover-flow-{}", uuid::Uuid::new_v4()));
    let mut wheel = use_signal(|| 0.0_f64);
    let mut drag_from: Signal<Option<f64>> = use_signal(|| None);
    // A press past the slop is a drag in either style, so its click picks nothing.
    let press = crate::press_slop::use_press_slop();
    // How far each image URL has come; every card ghosts on its own until
    // its own image has loaded and decoded, then keeps the ghost under it.
    let mut arrived: Signal<Arrivals> = use_signal(Arrivals::default);
    let count = if loading { 0 } else { printings.len() };
    let at = index().min(count.saturating_sub(1));
    // While loading, and then until the middle printing's image is in and
    // has had a few frames to paint, the flow's stage is all but invisible
    // over the primer, the row of ghosts: the stage and its cards are layers
    // of their own, which a phone's browser draws as the page's background
    // until it has painted them. A middle image that never settles shows the
    // flow anyway `PRIME_LIMIT_JS` after the printings arrive.
    let mut primed = use_signal(|| false);
    let center_settled = !loading
        && printings.get(at).is_none_or(|card| {
            card.scryfall_data
                .shown_face_image_url(face, ImageSize::Large)
                .is_none_or(|u| arrived.read().get(u).is_some())
        });
    use_effect(use_reactive!(|center_settled| {
        if center_settled && !*primed.peek() {
            spawn(async move {
                let mut frames = document::eval(PRIME_JS);
                let _drawn: Result<bool, _> = frames.recv().await;
                primed.set(true);
            });
        }
    }));
    use_effect(use_reactive!(|loading| {
        if !loading && !*primed.peek() {
            spawn(async move {
                let mut limit = document::eval(PRIME_LIMIT_JS);
                let _waited: Result<bool, _> = limit.recv().await;
                primed.set(true);
            });
        }
    }));
    let shown = primed() && !loading;

    // An image that failed tries again once the connection is back, and
    // when its printing comes to the middle.
    use_back_online(Callback::new(move |()| {
        if arrived
            .peek()
            .states
            .values()
            .any(|a| *a == Arrival::Failed)
        {
            arrived.write().retry_failed();
        }
    }));
    let center_url = printings
        .get(at)
        .and_then(|card| {
            card.scryfall_data
                .shown_face_image_url(face, ImageSize::Large)
        })
        .map(str::to_owned);
    use_effect(use_reactive!(|center_url| {
        if let Some(url) = center_url
            && arrived.peek().get(&url) == Some(Arrival::Failed)
        {
            arrived.write().retry(&url);
        }
    }));

    let mut go = move |next: usize| {
        if count > 0 {
            index.set(next.min(count.saturating_sub(1)));
        }
    };
    let mut step = move |way: Step| {
        let current = *index.peek();
        go(match way {
            Step::Forward => current.saturating_add(1),
            Step::Back => current.saturating_sub(1),
        });
    };
    // The Dynamic style's motion takes the drag and draws the cards; the host keeps the selection.
    let bound = stage_id.clone();
    use_effect(use_reactive!(|dynamic| {
        if dynamic {
            crate::dynamic_focus::bind_flow(bound.clone(), move |n| index.set(n));
        }
    }));
    let cards = flow_window(at, count)
        .into_iter()
        .filter_map(|(i, offset)| printings.get(i).map(|card| (i, offset, card.clone())));
    let ghosts = ghost_offsets(loading, at, count);

    rsx! {
        div { class: "cover-flow",
            div { class: "cover-flow-frame",
            if !shown {
                div { class: "cover-flow-primer",
                    for offset in ghosts {
                        div {
                            key: "{offset}",
                            class: "cover-flow-card",
                            style: flow_slot(offset).style(),
                            div { class: "cover-flow-ghost" }
                        }
                    }
                }
            }
            div {
                id: "{stage_id}",
                class: match (shown, dynamic) {
                    (true, false) => "cover-flow-stage",
                    (true, true) => "cover-flow-stage dynamic-focus",
                    (false, false) => "cover-flow-stage priming",
                    (false, true) => "cover-flow-stage priming dynamic-focus",
                },
                "data-at": "{at}",
                "data-count": "{count}",
                onwheel: move |e: Event<WheelData>| {
                    let (way, rest) = wheel_step(*wheel.peek(), wheel_px(&e.delta()));
                    if let Some(way) = way {
                        step(way);
                    }
                    wheel.set(rest);
                },
                onpointerdown: move |e: Event<PointerData>| {
                    let p = e.client_coordinates();
                    press.down((p.x, p.y));
                    if dynamic {
                        return;
                    }
                    drag_from.set(Some(p.x));
                },
                onpointermove: move |e: Event<PointerData>| {
                    let p = e.client_coordinates();
                    press.moved((p.x, p.y));
                    let Some(from) = *drag_from.peek() else {
                        return;
                    };
                    let x = p.x;
                    let run = x - from;
                    if run.abs() >= DRAG_STEP_PX {
                        // Dragging left brings the next printing in.
                        step(if run < 0.0 { Step::Forward } else { Step::Back });
                        drag_from.set(Some(x));
                    }
                },
                onpointerup: move |_| {
                    drag_from.set(None);
                    press.up();
                },
                onpointercancel: move |_| {
                    drag_from.set(None);
                    press.up();
                },
                onpointerleave: move |_| drag_from.set(None),
                for (i, offset, card) in cards {
                    div {
                        key: "{card.card_profile.scryfall_data_id}",
                        class: if offset == 0 { "cover-flow-card selected" } else { "cover-flow-card" },
                        "data-i": "{i}",
                        // Under Dynamic the motion draws the card's place.
                        style: if dynamic { String::new() } else { flow_slot(offset).style() },
                        onclick: move |_| {
                            if press.dragged() {
                                return;
                            }
                            if offset == 0 {
                                if let Some(handler) = on_pick {
                                    handler.call(());
                                }
                            } else {
                                go(i);
                            }
                        },
                        {
                            let url = card.scryfall_data.shown_face_image_url(face, ImageSize::Large).map(str::to_owned);
                            let arrival = url.as_deref().and_then(|u| {
                                arrived.read().get(u)
                            });
                            match (tile(url.is_some(), arrival), url) {
                                (Tile::Missing, _) | (_, None) => rsx! {
                                    CardProxy {
                                        sd: card.scryfall_data.clone(),
                                        profile: Some(card.card_profile),
                                        class: "cover-flow-proxy",
                                    }
                                },
                                (_, Some(url)) => {
                                    let eager = offset == 0;
                                    let alt = format!("{}, {}", card.scryfall_data.name, card.scryfall_data.set_name);
                                    let upside = upside_rotate(("flow-upside", card.scryfall_data.id), &card.scryfall_data, face);
                                    let mark = format!("{}:{face}", card.scryfall_data.id);
                                    // A double-faced printing turns as one card with two sides.
                                    let total = card.scryfall_data.face_count();
                                    let turn = Turn::track(("flow", card.scryfall_data.id), face, total);
                                    let side_url = |side: usize| card.scryfall_data.shown_face_image_url(side, ImageSize::Large).map(str::to_owned);
                                    // A meld half's printing turns the same way onto its whole melded card.
                                    let melded = melds.cards.get(&card.scryfall_data.id).and_then(|melded| {
                                        melded.primary_image_url(ImageSize::Large).map(|u| (u.to_owned(), format!("{}, {}", melded.name, melded.set_name)))
                                    });
                                    rsx! {
                                        if let Some((melded_url, melded_alt)) = melded {
                                            {
                                                let on = usize::from(melds.on);
                                                let turn = Turn::track(("flow-meld", card.scryfall_data.id), on, 2);
                                                let mark = format!("{}:meld{on}", card.scryfall_data.id);
                                                let side = |side: usize| if side == 0 {
                                                    flow_image(url.clone(), &alt, None, eager, arrived, None)
                                                } else {
                                                    flow_image(melded_url.clone(), &melded_alt, None, eager, arrived, None)
                                                };
                                                let [up, down] = turn.sides(2);
                                                two_sided(turn, Some(&mark), side(up), side(down))
                                            }
                                        } else if total > 1 {
                                            {
                                                let [up, down] = turn.sides(total);
                                                let side = |url: Option<String>| url.map_or_else(|| rsx! {}, |url| flow_image(url, &alt, None, eager, arrived, None));
                                                two_sided(turn, Some(&mark), side(side_url(up)), side(side_url(down)))
                                            }
                                        } else {
                                            // A flip card turns its one image in place, so its mark names the
                                            // card alone and nothing crossfades over the turn.
                                            {flow_image(url, &alt, Some(&card.scryfall_data.id.to_string()), eager, arrived, upside.as_deref())}
                                        }
                                        // The middle card's sheen drifts; the ones behind hold still.
                                        CardSheen {
                                            finish: Finish::shown(&card.scryfall_data, finish),
                                            motion: if offset == 0 { SheenMotion::Drift } else { SheenMotion::Still },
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
}

/// How many printings show on each side of the selected one.
const FLOW_REACH: usize = 10;

/// The first side card's distance from the middle, in percent of a card's
/// width: half the middle card, half a first side card ([`FIRST_SCALE`]) and
/// a gap of 3%, so the two never overlap. Between two places the card leaving
/// the middle shrinks as fast as the one coming in grows, so the gap holds
/// all the way and the two never pass through each other as they trade
/// layers.
const FIRST_SHIFT_PCT: f64 = 94.0;
/// How much further each next side card sits, in percent of a card's width.
const STEP_SHIFT_PCT: f64 = 13.0;
/// The first side card's scale.
const FIRST_SCALE: f64 = 0.82;
/// How much smaller each next side card is.
const STEP_SCALE: f64 = 0.05;
/// The smallest a side card gets.
const MIN_SCALE: f64 = 0.36;
/// The first side card's brightness.
const FIRST_SHADE: f64 = 0.7;
/// How much darker each next side card is.
const STEP_SHADE: f64 = 0.05;
/// The darkest a side card gets.
const MIN_SHADE: f64 = 0.25;
/// The selected card's stacking layer; each step out is one lower.
const TOP_LAYER: i32 = 100;

/// The slots' constants by name, for the Dynamic motion, which draws the same slots between
/// whole places.
pub(crate) fn slot_constants() -> [(&'static str, String); 9] {
    [
        ("SHIFT0", FIRST_SHIFT_PCT.to_string()),
        ("SHIFT", STEP_SHIFT_PCT.to_string()),
        ("SCALE0", FIRST_SCALE.to_string()),
        ("SCALE", STEP_SCALE.to_string()),
        ("MIN_SCALE", MIN_SCALE.to_string()),
        ("SHADE0", FIRST_SHADE.to_string()),
        ("SHADE", STEP_SHADE.to_string()),
        ("MIN_SHADE", MIN_SHADE.to_string()),
        ("TOP", TOP_LAYER.to_string()),
    ]
}

/// A printing's place in the flow.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FlowSlot {
    /// Sideways shift from the middle, in percent of a card's width;
    /// negative to the left.
    shift_pct: f64,
    /// Size against the selected card's.
    scale: f64,
    /// Stacking layer: the selected card on top, each step out lower.
    layer: i32,
    /// Brightness, 1 for the selected card.
    shade: f64,
}

impl FlowSlot {
    /// The slot as an inline style for a card whose left edge sits at the
    /// stage's middle: the transform (half a card back, then the shift),
    /// its stacking, and `--flow-dim`, how dark the card's veil is.
    #[must_use]
    fn style(&self) -> String {
        format!(
            "transform: translateX({:.2}%) scale({:.3}); z-index: {}; --flow-dim: {:.3};",
            self.shift_pct - 50.0,
            self.scale,
            self.layer,
            1.0 - self.shade
        )
    }
}

/// The slot of the printing `offset` places from the selected one: 0 for
/// the selected printing, negative to its left, positive to its right.
#[must_use]
fn flow_slot(offset: i32) -> FlowSlot {
    if offset == 0 {
        return FlowSlot {
            shift_pct: 0.0,
            scale: 1.0,
            layer: TOP_LAYER,
            shade: 1.0,
        };
    }
    let side = if offset < 0 { -1.0 } else { 1.0 };
    let steps = offset.unsigned_abs();
    let further = f64::from(steps.saturating_sub(1));
    let layer = TOP_LAYER.saturating_sub(i32::try_from(steps).unwrap_or(i32::MAX));
    FlowSlot {
        shift_pct: side * (FIRST_SHIFT_PCT + STEP_SHIFT_PCT * further),
        scale: (FIRST_SCALE - STEP_SCALE * further).max(MIN_SCALE),
        layer,
        shade: (FIRST_SHADE - STEP_SHADE * further).max(MIN_SHADE),
    }
}

/// The offsets of the primer's ghosts: while `loading`, [`FLOW_REACH`] on
/// each side of the middle; then the places the printings take around
/// `selected` in a list of `count`.
#[must_use]
fn ghost_offsets(loading: bool, selected: usize, count: usize) -> Vec<i32> {
    if loading {
        let reach = i32::try_from(FLOW_REACH).unwrap_or(i32::MAX);
        return (reach.saturating_neg()..=reach).collect();
    }
    flow_window(selected, count)
        .into_iter()
        .map(|(_, offset)| offset)
        .collect()
}

/// The indexes the flow draws around `selected` in a list of `count`: the
/// selected one and up to [`FLOW_REACH`] on each side, with each one's
/// offset from the selected.
#[must_use]
fn flow_window(selected: usize, count: usize) -> Vec<(usize, i32)> {
    if count == 0 {
        return Vec::new();
    }
    let selected = selected.min(count.saturating_sub(1));
    let first = selected.saturating_sub(FLOW_REACH);
    let last = selected
        .saturating_add(FLOW_REACH)
        .min(count.saturating_sub(1));
    (first..=last)
        .map(|i| {
            let offset = if i >= selected {
                i32::try_from(i.saturating_sub(selected)).unwrap_or(i32::MAX)
            } else {
                i32::try_from(selected.saturating_sub(i))
                    .unwrap_or(i32::MAX)
                    .saturating_neg()
            };
            (i, offset)
        })
        .collect()
}

/// A flow card's image at `url` with alt text `alt`, over its ghost until it has loaded and
/// decoded (`arrived` records how far it has come). `mark` names the card and face shown, which
/// the card details' crossfade reads (`drawer_swap`), where no two-sided card around it does.
/// The middle card loads at once (`eager`), the sheet sliding in from off screen; the rest as
/// they come near. `spin`, for a flip card, is the in-place turn the image wears.
fn flow_image(
    url: String,
    alt: &str,
    mark: Option<&str>,
    eager: bool,
    mut arrived: Signal<Arrivals>,
    spin: Option<&str>,
) -> Element {
    let shown = tile(true, arrived.read().get(&url));
    let src = arrived.read().src(&url);
    let decode_src = src.clone();
    let loaded = url.clone();
    let failed = url;
    rsx! {
        // A flip card's image turns in place, so once it shows no ghost lies behind it.
        if shown.ghost() && !(spin.is_some() && shown.image_shown()) {
            div { class: "cover-flow-ghost" }
        }
        img {
            class: format!("{} {}", if shown.image_shown() { "shown" } else { "" }, if spin.is_some() { UPSIDE_CLASS } else { "" }),
            style: spin,
            src: "{src}",
            alt: "{alt}",
            "data-face": mark,
            loading: if eager { "eager" } else { "lazy" },
            draggable: false,
            onload: move |_| {
                let loaded = loaded.clone();
                let decode_src = decode_src.clone();
                spawn(async move {
                    decoded(&decode_src).await;
                    mark_image_seen(&loaded);
                    arrived.write().set(&loaded, Arrival::Decoded);
                });
            },
            onerror: move |_| {
                arrived.write().set(&failed, Arrival::Failed);
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use dioxus::html::geometry::LinesVector;

    use super::*;

    /// Off the browser the style is Classic: each card carries its index for the Dynamic motion
    /// and draws its Classic slot, and the stage carries the selection and the count.
    #[test]
    fn a_classic_flow_draws_its_slots_and_marks_its_places() {
        fn app() -> Element {
            let json = include_str!("../../zwipe-ui/src/test_support/card.json");
            let card: Card = serde_json::from_str(json).expect("the fixture card parses");
            let index = use_signal(|| 0_usize);
            rsx! { CoverFlow { printings: vec![card], index } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(r#"data-at="0""#), "{html}");
        assert!(html.contains(r#"data-count="1""#), "{html}");
        assert!(html.contains(r#"data-i="0""#), "{html}");
        assert!(!html.contains("dynamic-focus"), "{html}");
        assert!(html.contains(&flow_slot(0).style()), "{html}");
    }

    #[test]
    fn a_line_wheel_notch_steps_one_printing() {
        let notch = WheelDelta::Lines(LinesVector::new(0.0, 3.0, 0.0));
        assert_eq!(
            wheel_step(0.0, wheel_px(&notch)),
            (Some(Step::Forward), 0.0)
        );
    }

    #[test]
    fn a_pixel_notch_steps_one_printing_with_a_carry_or_without() {
        assert_eq!(wheel_step(0.0, 100.0), (Some(Step::Forward), 0.0));
        assert_eq!(wheel_step(40.0, 100.0), (Some(Step::Forward), 0.0));
        assert_eq!(wheel_step(0.0, -130.0), (Some(Step::Back), 0.0));
        assert_eq!(wheel_step(0.0, 1.0e12), (Some(Step::Forward), 0.0));
    }

    #[test]
    fn a_small_scroll_carries_until_it_makes_a_step() {
        assert_eq!(wheel_step(0.0, 40.0), (None, 40.0));
        assert_eq!(wheel_step(40.0, 30.0), (Some(Step::Forward), 0.0));
        assert_eq!(wheel_step(-40.0, 30.0), (None, -10.0));
    }

    #[test]
    fn a_scroll_that_is_not_finite_changes_nothing() {
        assert_eq!(wheel_step(12.0, f64::NAN), (None, 12.0));
        assert_eq!(wheel_step(12.0, f64::INFINITY), (None, 12.0));
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn the_selected_printing_faces_the_viewer_on_top() {
        let slot = flow_slot(0);
        assert!(near(slot.shift_pct, 0.0));
        assert!(near(slot.scale, 1.0));
        assert!(near(slot.shade, 1.0));
        assert_eq!(slot.layer, TOP_LAYER);
    }

    #[test]
    fn sides_mirror_each_other() {
        for n in 1..=10 {
            let (left, right) = (flow_slot(-n), flow_slot(n));
            assert!(near(left.shift_pct, -right.shift_pct), "shift at {n}");
            assert!(near(left.scale, right.scale), "scale at {n}");
            assert!(near(left.shade, right.shade), "shade at {n}");
            assert_eq!(left.layer, right.layer, "layer at {n}");
        }
    }

    #[test]
    fn side_cards_sit_either_side() {
        assert!(flow_slot(1).shift_pct > 0.0);
        assert!(flow_slot(-1).shift_pct < 0.0);
    }

    /// The middle card and the first side card never overlap, so the two can trade layers as
    /// they pass without one cutting through the other: their half widths fall short of the
    /// distance between their centers at every place between, as each shrinks as fast as the
    /// other grows.
    #[test]
    fn the_middle_card_clears_its_neighbors() {
        let (middle, side) = (flow_slot(0), flow_slot(1));
        let halves = (middle.scale + side.scale) * 50.0;
        assert!(side.shift_pct - middle.shift_pct > halves, "{side:?}");
    }

    /// Cards on one side overlap only the cards on their own side, each stacked under the one
    /// nearer the middle, so sliding the row keeps their order.
    #[test]
    fn side_cards_overlap_only_their_own_side() {
        for n in 1..10 {
            let (inner, outer) = (flow_slot(n), flow_slot(n + 1));
            assert!(inner.layer > outer.layer, "layer at {n}");
        }
        let (left, right) = (flow_slot(-1), flow_slot(1));
        assert!(right.shift_pct - left.shift_pct > (left.scale + right.scale) * 50.0);
    }

    #[test]
    fn each_step_out_is_further_smaller_darker_and_lower() {
        for n in 0..10 {
            let (near_slot, far_slot) = (flow_slot(n), flow_slot(n + 1));
            assert!(far_slot.shift_pct > near_slot.shift_pct, "shift at {n}");
            assert!(far_slot.scale <= near_slot.scale, "scale at {n}");
            assert!(far_slot.shade <= near_slot.shade, "shade at {n}");
            assert!(far_slot.layer < near_slot.layer, "layer at {n}");
        }
    }

    #[test]
    fn scale_and_shade_stop_at_their_floors() {
        let far = flow_slot(40);
        assert!(near(far.scale, MIN_SCALE));
        assert!(near(far.shade, MIN_SHADE));
        assert!(flow_slot(10).scale >= MIN_SCALE);
    }

    #[test]
    fn the_window_holds_the_selected_and_ten_each_side() {
        let window = flow_window(50, 300);
        assert_eq!(window.len(), 21);
        assert_eq!(window.first(), Some(&(40, -10)));
        assert_eq!(window.get(10), Some(&(50, 0)));
        assert_eq!(window.last(), Some(&(60, 10)));
    }

    #[test]
    fn a_printing_ghosts_until_its_own_image_arrives() {
        assert_eq!(tile(true, None), Tile::Ghost, "loading");
        assert_eq!(tile(true, Some(Arrival::Failed)), Tile::Missing, "failed");
        assert_eq!(tile(false, None), Tile::Missing, "no art");
    }

    #[test]
    fn a_failed_printing_loads_again_on_retry() {
        let (sol, bolt) = ("https://img/sol.jpg", "https://img/bolt.jpg");
        let mut arrivals = Arrivals::default();
        arrivals.set(sol, Arrival::Failed);
        arrivals.set(bolt, Arrival::Decoded);
        assert_eq!(
            tile(true, arrivals.get(sol)),
            Tile::Missing,
            "failed: the set name"
        );
        assert_eq!(arrivals.src(sol), sol, "first try: the plain URL");

        assert!(arrivals.retry_failed(), "the connection is back");
        assert_eq!(
            tile(true, arrivals.get(sol)),
            Tile::Ghost,
            "ghosts while it tries again"
        );
        assert_ne!(
            arrivals.src(sol),
            sol,
            "a new src, so the browser asks again"
        );
        assert_eq!(
            arrivals.get(bolt),
            Some(Arrival::Decoded),
            "a shown image stays"
        );
        assert!(!arrivals.retry_failed(), "nothing left to retry");

        arrivals.set(sol, Arrival::Failed);
        let before = arrivals.src(sol);
        assert!(arrivals.retry(sol), "brought to the middle again");
        assert_ne!(arrivals.src(sol), before, "each retry asks anew");
        assert!(!arrivals.retry(bolt), "only a failed image retries");
    }

    #[test]
    fn a_shown_image_always_has_its_ghost_under_it() {
        for arrival in [None, Some(Arrival::Decoded)] {
            let drawn = tile(true, arrival);
            assert!(
                drawn.ghost() || !drawn.image_shown(),
                "{arrival:?} shows the image with nothing under it"
            );
        }
    }

    #[test]
    fn the_loading_fan_is_the_middle_and_the_full_reach_each_side() {
        let fan = ghost_offsets(true, 0, 0);
        assert_eq!(fan.len(), 21);
        assert_eq!(fan.first(), Some(&-10));
        assert_eq!(fan.last(), Some(&10));
    }

    #[test]
    fn the_primer_ghosts_where_the_printings_go() {
        assert_eq!(ghost_offsets(false, 1, 3), vec![-1, 0, 1]);
        assert_eq!(ghost_offsets(false, 0, 0), Vec::<i32>::new());
    }

    #[test]
    fn the_window_stops_at_the_list_ends() {
        assert_eq!(flow_window(0, 3), vec![(0, 0), (1, 1), (2, 2)]);
        assert_eq!(flow_window(2, 3), vec![(0, -2), (1, -1), (2, 0)]);
        assert_eq!(flow_window(0, 0), Vec::new());
        assert_eq!(flow_window(9, 3).last(), Some(&(2, 0)));
    }
}
