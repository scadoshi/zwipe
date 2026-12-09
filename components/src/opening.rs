//! The opening sequence of the signed-out entry: the logo alone on a blank
//! page, then the cards swoop in to form a sphere behind the screen, then the
//! header appears, the logo dissipates and the pane eases in.
//!
//! [`OpeningState`] is the whole sequence as a pure machine; [`Opening`] is
//! the provider and the layer that runs it. The layer is the inside of a ball
//! of small art tiles in CSS 3D (the rules are in `magic.css`): rows by
//! latitude, each tile smaller than its row's spacing in both directions so no
//! two can touch, the eye off the ball's center as in the approved mock, dimmed
//! behind the page color. Nothing shows before it is loaded: the cards stay hidden until
//! every image has settled; one that fails is dropped and the rest still form
//! the sphere, and if none loads the page works without it. The host holds its header and footer back through the
//! `data-header` attribute on the `.opening` element, which keeps their boxes
//! so nothing shifts when they appear.

use std::collections::HashSet;
use std::time::Duration;

use dioxus::prelude::*;
use zwipe_core::domain::logo;

use crate::Decode;
use crate::swipe_stack::sleep;

/// Art crops from Scryfall's CDN, the same host the card images come from.
const ART: [&str; 24] = [
    "https://cards.scryfall.io/art_crop/front/4/1/4131fa63-5afc-4b63-a4b4-f47b4bced87f.jpg?1783907100",
    "https://cards.scryfall.io/art_crop/front/6/7/673c21f8-02b6-4ac4-b2fc-df065b4ac662.jpg?1783909597",
    "https://cards.scryfall.io/art_crop/front/a/2/a24b4cb6-cebb-428b-8654-74347a6a8d63.jpg?1783915679",
    "https://cards.scryfall.io/art_crop/front/7/a/7a8b1c49-8594-426d-b585-41140235bb0e.jpg?1783903761",
    "https://cards.scryfall.io/art_crop/front/9/6/9685e2a0-5573-41bc-a914-f40c3011459b.jpg?1783928196",
    "https://cards.scryfall.io/art_crop/front/6/2/621cfd79-be4e-41e3-95ce-62b0eeff5baf.jpg?1783936010",
    "https://cards.scryfall.io/art_crop/front/d/0/d0b7cecf-b51b-4d30-b7e9-cd7976271e07.jpg?1783908891",
    "https://cards.scryfall.io/art_crop/front/5/9/594cb7dc-ea88-4909-ab40-1d40fecc9817.jpg?1783932950",
    "https://cards.scryfall.io/art_crop/front/5/2/52d3005f-a1c7-4ef5-911f-ccc0752f4181.jpg?1783917037",
    "https://cards.scryfall.io/art_crop/front/e/c/eca092fc-7c67-4a73-989e-5297bbaaea76.jpg?1783912883",
    "https://cards.scryfall.io/art_crop/front/5/1/51710b19-68e3-4853-901f-e618bde61161.jpg?1783909052",
    "https://cards.scryfall.io/art_crop/front/f/c/fc019ffa-4461-4f3d-ab8d-e4d20e77ca0c.jpg?1783903774",
    "https://cards.scryfall.io/art_crop/front/4/2/42ce2d7f-5924-47c0-b5ed-dacf9f9617a0.jpg?1783909087",
    "https://cards.scryfall.io/art_crop/front/b/c/bc6ffc1c-575b-4116-83c9-d13b29886c35.jpg?1783908915",
    "https://cards.scryfall.io/art_crop/front/d/0/d0d33d52-3d28-4635-b985-51e126289259.jpg?1783930136",
    "https://cards.scryfall.io/art_crop/front/0/f/0fab9ee8-776a-48e5-b309-bcd381e67bf7.jpg?1783928238",
    "https://cards.scryfall.io/art_crop/front/e/e/ee008d81-df28-49a8-917d-44f66527e469.jpg?1783907079",
    "https://cards.scryfall.io/art_crop/front/3/3/33c2e889-d2e1-4197-ba97-81a2b8512746.jpg?1783911395",
    "https://cards.scryfall.io/art_crop/front/2/d/2da5f3f8-5eef-498f-ba2c-2f3fbc3745aa.jpg?1783933164",
    "https://cards.scryfall.io/art_crop/front/8/3/83f43730-1c1f-4150-8771-d901c54bedc4.jpg?1783932548",
    "https://cards.scryfall.io/art_crop/front/b/a/bae6a5fb-39f5-4cf8-85f7-661cb4570507.jpg?1783926470",
    "https://cards.scryfall.io/art_crop/front/7/3/7373fe95-ad1c-44b9-8c7f-464ce8cbffc6.jpg?1783926501",
    "https://cards.scryfall.io/art_crop/front/a/0/a062a004-984e-4b62-960c-af7288f7a3e9.jpg?1783923833",
    "https://cards.scryfall.io/art_crop/front/e/d/ed8d665e-9df6-4ae9-a567-977c687fa8e2.jpg?1789753065",
];

/// How long the first tile waits against the last, in milliseconds.
const STAGGER_MS: u32 = 320;

/// How long the page waits for the cards before the header and screen come in without them.
const CAP: Duration = Duration::from_millis(1200);

/// How long the swoop takes to land the last card, after which the header comes in. It is the
/// whole of the flight and the stagger (the `sphere-swoop` rules in `magic.css` run 580ms per card
/// with 8ms between cards, 892ms for the full ball), so the cards have formed when the header
/// starts.
const SWOOP: Duration = Duration::from_millis(900);

/// The fade that stands in for the swoop under reduced motion.
const FADE: Duration = Duration::from_millis(900);

/// The session flag that marks the sequence as played.
const SEEN_KEY: &str = "zwipe.opening";

/// The narrowest window that gets the larger ball.
const WIDE_FROM: f32 = 600.0;

/// The ball a window sees, in CSS pixels: the eye sits `eye` in front of the screen plane and
/// `depth` in front of the ball's center, the ball has radius `radius`, and a tile is about
/// `tile` wide before its gap. The proportions are the approved mock's; the wide tile is a little smaller so the wall runs past a hundred tiles.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ball {
    radius: f32,
    eye: f32,
    depth: f32,
    tile: f32,
    /// How many of the arts this ball shows, so a phone fetches fewer.
    arts: usize,
}

const BALL_WIDE: Ball = Ball {
    radius: 1400.0,
    eye: 600.0,
    depth: 900.0,
    tile: 360.0,
    arts: 24,
};
const BALL_NARROW: Ball = Ball {
    radius: 820.0,
    eye: 450.0,
    depth: 540.0,
    tile: 230.0,
    arts: 12,
};

/// How much of its cell a tile fills along a row, and between rows; the rest is the thin gap.
const FILL_ALONG: f32 = 0.94;
const FILL_BETWEEN: f32 = 0.94 * 0.94;

/// The row spacing in tile widths: the art's shape plus the gap.
const ROW_SHAPE: f32 = 0.73 * 1.08;

impl Ball {
    fn of_width(width: f32) -> Self {
        if width < WIDE_FROM {
            BALL_NARROW
        } else {
            BALL_WIDE
        }
    }

    /// The angle between rows, in radians.
    fn row_step(self) -> f32 {
        self.tile * ROW_SHAPE / self.radius
    }

    /// The distance between neighbors along the equator, in pixels.
    fn cell_width(self) -> f32 {
        self.tile * 1.06
    }

    /// A tile's width in pixels, the same on every row.
    fn tile_width(self) -> f32 {
        self.cell_width() * FILL_ALONG
    }

    /// A tile's height in pixels.
    fn tile_height(self) -> f32 {
        self.row_step() * self.radius * FILL_BETWEEN
    }
}

/// Where the sequence stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The logo alone on a blank page, waiting for the cards.
    Logo,
    /// Every image has loaded and the cards are swooping in; the header and screen follow.
    CardsIn,
    /// The header and screen are in, and so are the cards.
    Settled,
    /// The cap passed first: the header and screen are in and the cards are not.
    Capped,
}

/// What happens to the sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Every card image has loaded.
    ImagesLoaded,
    /// The swoop has landed.
    Landed,
    /// The cap timer ran out.
    Cap,
    /// The visitor asks for reduced motion.
    ReducedMotion,
}

/// How the cards come in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// Flying in and turning slowly.
    Swoop,
    /// Fading in, still.
    Fade,
}

/// The opening sequence as a pure machine: [`Self::on`] takes an [`Input`] and
/// the questions say what shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpeningState {
    phase: Phase,
    reduced: bool,
    quick: bool,
}

impl OpeningState {
    /// The start of a visit. One that has seen the sequence skips it: the
    /// header and screen are in at once and the cards fade in when ready.
    #[must_use]
    pub fn start(seen: bool) -> Self {
        Self {
            phase: if seen { Phase::Capped } else { Phase::Logo },
            reduced: false,
            quick: seen,
        }
    }

    /// The state after `input`.
    #[must_use]
    pub fn on(self, input: Input) -> Self {
        let phase = match (self.phase, input) {
            (Phase::Logo, Input::ImagesLoaded) => Phase::CardsIn,
            (Phase::Logo, Input::Cap) => Phase::Capped,
            // The cap only judges cards that are not ready: ones already flying finish forming
            // before the header comes in.
            (Phase::CardsIn, Input::Landed) | (Phase::Capped, Input::ImagesLoaded) => {
                Phase::Settled
            }
            (
                Phase::Logo | Phase::CardsIn | Phase::Settled | Phase::Capped,
                Input::ImagesLoaded | Input::Landed | Input::Cap | Input::ReducedMotion,
            ) => self.phase,
        };
        Self {
            phase,
            reduced: self.reduced || input == Input::ReducedMotion,
            quick: self.quick,
        }
    }

    /// Where the sequence stands.
    #[must_use]
    pub fn phase(self) -> Phase {
        self.phase
    }

    /// Whether the header, the footer and the screen are in.
    #[must_use]
    pub fn header_shown(self) -> bool {
        matches!(self.phase, Phase::Settled | Phase::Capped)
    }

    /// Whether the logo is still on the page.
    #[must_use]
    pub fn logo_shown(self) -> bool {
        matches!(self.phase, Phase::Logo | Phase::CardsIn)
    }

    /// Whether the cards are in or on their way.
    #[must_use]
    pub fn cards_shown(self) -> bool {
        matches!(self.phase, Phase::CardsIn | Phase::Settled)
    }

    /// Whether this visit already saw the sequence, so the header needs no fade of its own.
    #[must_use]
    pub fn seen(self) -> bool {
        self.quick
    }

    /// Whether the visitor asked for reduced motion.
    #[must_use]
    pub fn reduced(self) -> bool {
        self.reduced
    }

    /// How the cards come in: a visit that already saw the sequence, or one that asks for reduced
    /// motion, gets a fade.
    #[must_use]
    pub fn motion(self) -> Motion {
        if self.reduced || self.quick {
            Motion::Fade
        } else {
            Motion::Swoop
        }
    }

    /// How long the cards take to come in before the header follows.
    #[must_use]
    pub fn landing(self) -> Duration {
        match self.motion() {
            Motion::Swoop => SWOOP,
            Motion::Fade => FADE,
        }
    }
}

/// The sequence for the host's screens to read.
#[derive(Debug, Clone, Copy)]
pub struct OpeningContext(pub Signal<OpeningState>);

/// The sequence the nearest [`Opening`] runs; `None` outside one.
#[must_use]
pub fn use_opening() -> Option<OpeningState> {
    try_use_context::<OpeningContext>().map(|context| (context.0)())
}

/// One tile of the sphere.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spot {
    /// Which row it is on, counting up from the equator (negative below it).
    row: i16,
    /// Turn about the vertical axis, in degrees.
    yaw: f32,
    /// Tilt up or down, in degrees.
    pitch: f32,
    /// The angle to its neighbor along the row, in degrees.
    yaw_step: f32,
    /// The angle the tile spans along the row, in degrees.
    yaw_span: f32,
    /// The angle to the next row, in degrees.
    pitch_step: f32,
    /// The angle the tile spans from top to bottom, in degrees.
    pitch_span: f32,
    /// Which art it shows.
    art: usize,
    /// How long its swoop waits, so they land from the middle outward.
    delay: u32,
    /// Where its swoop starts, across and up.
    from: (f32, f32),
    /// How far it twists on the way in, in degrees.
    twist: f32,
}

/// The tiles of the ball a window of `width` by `height` sees from inside: rows by latitude, as
/// many tiles on each as its circumference holds, odd rows half a tile over, and only the ones
/// the window can see (with a margin for the drift).
fn layout(width: f32, height: f32) -> Vec<Spot> {
    let ball = Ball::of_width(width);
    let rad = f32::to_radians(1.0);
    let step_b = ball.row_step();
    let fov_x = (width / 2.0 / ball.eye).atan() + 10.0 * rad;
    let fov_y = (height / 2.0 / ball.eye).atan() + 8.0 * rad;
    let mut out = Vec::new();
    for row in -8_i16..=8 {
        let b0 = f32::from(row) * step_b;
        if b0.abs() > 85.0 * rad {
            continue;
        }
        let step_a = ball.cell_width() / (ball.radius * b0.cos());
        for col in -12_i16..=12 {
            let shift = if row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
            let a0 = (f32::from(col) + shift) * step_a;
            if a0.abs() > 0.75 * std::f32::consts::PI {
                continue;
            }
            let x = ball.radius * b0.cos() * a0.sin();
            let y = ball.radius * b0.sin();
            let z = -ball.depth - ball.radius * b0.cos() * a0.cos();
            if z >= -140.0 || x.abs().atan2(-z) >= fov_x || y.abs().atan2(-z) >= fov_y {
                continue;
            }
            out.push(Spot {
                row,
                yaw: a0.to_degrees(),
                pitch: b0.to_degrees(),
                yaw_step: step_a.to_degrees(),
                yaw_span: (step_a * FILL_ALONG).to_degrees(),
                pitch_step: step_b.to_degrees(),
                pitch_span: (ball.tile_height() / ball.radius).to_degrees(),
                art: 0,
                delay: 0,
                from: (0.0, 0.0),
                twist: 0.0,
            });
        }
    }
    // Land from the middle outward: rank by distance from the view's center.
    let mut order: Vec<usize> = (0..out.len()).collect();
    order.sort_by(|&p, &q| {
        let far = |i: usize| out.get(i).map_or(0.0, |s| s.yaw.hypot(s.pitch));
        far(p).total_cmp(&far(q))
    });
    let last = u32::try_from(out.len().saturating_sub(1))
        .unwrap_or(1)
        .max(1);
    for (rank, &i) in order.iter().enumerate() {
        let rank = u32::try_from(rank).unwrap_or(0);
        if let Some(spot) = out.get_mut(i) {
            spot.delay = rank
                .saturating_mul(STAGGER_MS)
                .checked_div(last)
                .unwrap_or(0);
        }
    }
    // Arts in reading order, each differing from its left neighbor and from the tiles above it,
    // so no art sits next to itself.
    let mut placed: Vec<Spot> = Vec::with_capacity(out.len());
    for (i, mut spot) in out.drain(..).enumerate() {
        let near = |other: &Spot| {
            other.row.abs_diff(spot.row) <= 1
                && (other.yaw - spot.yaw).abs() < spot.yaw_step.max(other.yaw_step) * 1.5
        };
        let mut art = i
            .wrapping_mul(7)
            .wrapping_add(i.checked_div(5).unwrap_or(0))
            .checked_rem(ball.arts)
            .unwrap_or(0);
        for _ in 0..ball.arts {
            if !placed.iter().any(|other| near(other) && other.art == art) {
                break;
            }
            art = art.wrapping_add(1).checked_rem(ball.arts).unwrap_or(0);
        }
        spot.art = art;
        let wrap = |spread: usize, scale: f32| {
            let slot = i.wrapping_mul(spread).checked_rem(11).unwrap_or(0);
            (f32::from(u16::try_from(slot).unwrap_or(0)) - 5.0) * scale
        };
        spot.from = (wrap(5, 0.16), wrap(3, 0.12));
        spot.twist = wrap(7, 9.0);
        placed.push(spot);
    }
    placed
}

/// What the page tells the sequence at the start: whether this tab saw it, whether motion is
/// reduced, and the window.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Probe {
    seen: bool,
    reduced: bool,
    width: f32,
    height: f32,
}

impl Probe {
    /// What the probe answers when the page cannot be asked: a visit that has seen the sequence,
    /// with reduced motion, so the page shows at once and quietly.
    const FALLBACK: Self = Self {
        seen: true,
        reduced: true,
        width: 0.0,
        height: 0.0,
    };

    /// From the page's `[seen, reduced, width, height]`, flags as 0 or 1.
    fn of(sent: [f32; 4]) -> Self {
        let [seen, reduced, width, height] = sent;
        Self {
            seen: seen > 0.5,
            reduced: reduced > 0.5,
            width,
            height,
        }
    }
}

/// Whether the cards can form: every one of the `total` has loaded (`ready`) or failed (`dead`),
/// and at least one is up to show.
fn cards_settled(total: usize, ready: usize, dead: usize) -> bool {
    total > 0 && ready > 0 && ready.saturating_add(dead) >= total
}

/// The `data-header` value: the header, footer and screen are held until the probe has answered
/// and the sequence says they are in.
fn header_mark(state: OpeningState, known: bool) -> &'static str {
    if known && state.header_shown() {
        "show"
    } else {
        "hold"
    }
}

/// The `data-logo` value: "pending" until the probe has answered (a host that prerenders can show
/// the logo for a first visit meanwhile), then "show" while the logo is on the page and "gone"
/// once it dissipates.
fn logo_mark(state: OpeningState, known: bool) -> &'static str {
    if !known {
        "pending"
    } else if state.logo_shown() {
        "show"
    } else {
        "gone"
    }
}

/// Asks which of the tiles' images finished before the page could listen (a prerendered page
/// hydrates after the cache has them, and sends no load event): `[tile, loaded]` for each.
const COMPLETE_JS: &str = "const out = []; document.querySelectorAll('.opening .sphere-art').forEach((img) => { if (img.complete) out.push([Number(img.dataset.n), img.naturalWidth > 0]); }); dioxus.send(out);";

/// Sends `[0, 0, 0]` when reduced motion is asked for after load and `[1, width, height]` when the
/// window's width changes, and keeps the sphere still while the tab is hidden.
const WATCH_JS: &str = "const mq = matchMedia('(prefers-reduced-motion: reduce)'); mq.addEventListener('change', (e) => { if (e.matches) dioxus.send([0, 0, 0]); }); let last = innerWidth, timer = 0; addEventListener('resize', () => { clearTimeout(timer); timer = setTimeout(() => { if (innerWidth !== last) { last = innerWidth; dioxus.send([1, innerWidth, innerHeight]); } }, 200); }); const pause = () => { const o = document.querySelector('.opening'); if (o) { if (document.hidden) o.setAttribute('data-paused', ''); else o.removeAttribute('data-paused'); } }; document.addEventListener('visibilitychange', pause); pause();";

/// The provider and the layer: runs the sequence, draws the logo and the sphere, and wraps
/// `children`, the page, in an element that says what shows through `data-header` ("hold" or
/// "show") for the host's rules. Mount it above the screens that keep the sphere from one to the
/// next. `still` is the url of the sphere's still picture, which stands in for the tiles under
/// reduced motion and when none of their images loads.
#[component]
pub fn Opening(#[props(default)] still: String, children: Element) -> Element {
    let mut state = use_signal(|| OpeningState::start(false));
    let mut view = use_signal(|| None::<(f32, f32)>);
    let mut ready = use_signal(HashSet::<usize>::new);
    let mut dead = use_signal(HashSet::<usize>::new);
    use_context_provider(|| OpeningContext(state));
    use_future(move || async move {
        let mut probe = document::eval(&format!(
            "let seen = false;\
             try {{ seen = sessionStorage.getItem('{SEEN_KEY}') === '1'; sessionStorage.setItem('{SEEN_KEY}', '1'); }} catch (_) {{}}\
             dioxus.send([seen ? 1 : 0, matchMedia('(prefers-reduced-motion: reduce)').matches ? 1 : 0, innerWidth, innerHeight]);"
        ));
        let probe = probe
            .recv::<[f32; 4]>()
            .await
            .map_or(Probe::FALLBACK, Probe::of);
        let mut next = OpeningState::start(probe.seen);
        if probe.reduced {
            next = next.on(Input::ReducedMotion);
        }
        state.set(next);
        view.set(Some((probe.width, probe.height)));
        if !probe.seen {
            sleep(CAP).await;
            let now = state();
            state.set(now.on(Input::Cap));
        }
    });
    use_future(move || async move {
        let mut watch = document::eval(WATCH_JS);
        while let Ok([kind, width, height]) = watch.recv::<[f32; 3]>().await {
            if kind < 0.5 {
                let now = state();
                state.set(now.on(Input::ReducedMotion));
            } else {
                // A new window size builds a new ball, whose tiles load afresh.
                ready.write().clear();
                dead.write().clear();
                view.set(Some((width, height)));
            }
        }
    });
    let reduced = state().reduced();
    let spots = view().map_or_else(Vec::new, |(width, height)| {
        if reduced {
            Vec::new()
        } else {
            layout(width, height)
        }
    });
    let ball = view().map(|(width, _)| Ball::of_width(width));
    let total = spots.len();
    let tiles_dead = total > 0 && dead.read().len() >= total;
    // Tiles that finished before the page could listen send no load event, so ask each one once
    // they are on the page.
    use_effect(move || {
        if view().is_none() || state.peek().reduced() {
            return;
        }
        spawn(async move {
            let mut done = document::eval(COMPLETE_JS);
            let Ok(finished) = done.recv::<Vec<(usize, bool)>>().await else {
                return;
            };
            for (n, loaded) in finished {
                if loaded {
                    ready.write().insert(n);
                } else {
                    dead.write().insert(n);
                }
            }
        });
    });
    // Every tile has settled and at least one image is up: the rest of the sphere forms without
    // the ones that failed.
    use_effect(move || {
        let (width, height) = view().unwrap_or_default();
        let tiles = if state.peek().reduced() {
            0
        } else {
            layout(width, height).len()
        };
        let up = ready.read().len();
        if cards_settled(tiles, up, dead.read().len()) {
            let now = *state.peek();
            state.set(now.on(Input::ImagesLoaded));
        }
    });
    use_effect(move || {
        if state().phase() == Phase::CardsIn {
            let wait = state.peek().landing();
            spawn(async move {
                sleep(wait).await;
                let now = state();
                state.set(now.on(Input::Landed));
            });
        }
    });
    let now = state();
    let known = view().is_some();
    let sphere_style = ball.map_or_else(String::new, |ball| {
        format!(
            "--eye:{:.0}px;--center:{:.0}px;--radius:{:.0}px;--tw:{:.0}px;--th:{:.0}px;",
            ball.eye,
            ball.eye - ball.depth,
            ball.radius,
            ball.tile_width(),
            ball.tile_height()
        )
    });
    let show_still = known && !still.is_empty() && (reduced || tiles_dead);
    rsx! {
        div {
            class: "opening",
            "data-header": header_mark(now, known),
            "data-cards": if now.cards_shown() { "in" } else { "out" },
            "data-motion": if now.motion() == Motion::Fade { "fade" } else { "swoop" },
            "data-logo": logo_mark(now, known),
            "data-pace": if now.seen() { "quick" } else { "full" },
            div { class: "opening-logo", "aria-hidden": "true",
                // The ghost holds the art's full size while it decodes, so the logo never drifts.
                div { class: "logo opening-logo-ghost", {logo::ZWIPE} }
                div { class: "logo", Decode { text: logo::ZWIPE } }
            }
            div { class: "opening-sphere", style: "{sphere_style}", "aria-hidden": "true",
                if show_still {
                    img {
                        class: "opening-still",
                        src: "{still}",
                        alt: "",
                        draggable: false,
                        onload: move |_| {
                            let now = *state.peek();
                            state.set(now.on(Input::ImagesLoaded));
                        },
                    }
                }
                div { class: "sphere-spin",
                    div { class: "sphere-tilt",
                        div { class: "sphere-ball",
                            for (n , spot) in spots.iter().enumerate().filter(|(n, _)| !dead.read().contains(n)) {
                                div {
                                    key: "{n}",
                                    class: "sphere-card",
                                    style: "--yaw:{spot.yaw:.2}deg;--pitch:{spot.pitch:.2}deg;--delay:{spot.delay}ms;--fx:{spot.from.0:.2};--fy:{spot.from.1:.2};--spin:{spot.twist:.0}deg;",
                                    img {
                                        class: "sphere-art",
                                        src: ART.get(spot.art).copied().unwrap_or_default(),
                                        alt: "",
                                        draggable: false,
                                        "data-n": "{n}",
                                        decoding: "async",
                                        "fetchpriority": "low",
                                        onload: move |_| {
                                            ready.write().insert(n);
                                        },
                                        onerror: move |_| {
                                            dead.write().insert(n);
                                        },
                                    }
                                }
                            }
                        }
                    }
                }
            }
            {children}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(start: OpeningState, inputs: &[Input]) -> OpeningState {
        inputs.iter().fold(start, |state, input| state.on(*input))
    }

    #[test]
    fn a_first_visit_starts_on_the_logo_alone() {
        let state = OpeningState::start(false);
        assert_eq!(state.phase(), Phase::Logo);
        assert!(state.logo_shown());
        assert!(!state.header_shown());
        assert!(!state.cards_shown());
        assert_eq!(state.motion(), Motion::Swoop);
    }

    #[test]
    fn loaded_images_swoop_the_cards_in_and_the_header_follows_the_landing() {
        let state = OpeningState::start(false).on(Input::ImagesLoaded);
        assert_eq!(state.phase(), Phase::CardsIn);
        assert!(state.cards_shown());
        assert!(state.logo_shown());
        assert!(!state.header_shown());
        let state = state.on(Input::Landed);
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.header_shown() && state.cards_shown() && !state.logo_shown());
    }

    #[test]
    fn the_cap_brings_the_header_in_without_the_cards() {
        let state = OpeningState::start(false).on(Input::Cap);
        assert_eq!(state.phase(), Phase::Capped);
        assert!(state.header_shown());
        assert!(!state.cards_shown());
        assert!(!state.logo_shown());
    }

    #[test]
    fn cards_that_arrive_after_the_cap_swoop_in_behind_the_screen() {
        let state = run(
            OpeningState::start(false),
            &[Input::Cap, Input::ImagesLoaded],
        );
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.header_shown() && state.cards_shown());
        assert_eq!(state.motion(), Motion::Swoop);
    }

    #[test]
    fn the_cap_during_the_swoop_waits_for_the_cards_to_land() {
        let state = run(
            OpeningState::start(false),
            &[Input::ImagesLoaded, Input::Cap],
        );
        assert_eq!(state.phase(), Phase::CardsIn);
        assert!(!state.header_shown());
        assert_eq!(state.on(Input::Landed).phase(), Phase::Settled);
    }

    #[test]
    fn the_swoop_forms_the_cards_inside_the_cap() {
        assert!(SWOOP < CAP);
    }

    #[test]
    fn reduced_motion_from_settled_and_capped_changes_only_the_motion() {
        let settled = run(
            OpeningState::start(false),
            &[Input::ImagesLoaded, Input::Landed],
        )
        .on(Input::ReducedMotion);
        assert_eq!(settled.phase(), Phase::Settled);
        assert_eq!(settled.motion(), Motion::Fade);
        let capped = OpeningState::start(false)
            .on(Input::Cap)
            .on(Input::ReducedMotion);
        assert_eq!(capped.phase(), Phase::Capped);
        assert_eq!(capped.motion(), Motion::Fade);
        assert_eq!(capped.on(Input::ImagesLoaded).phase(), Phase::Settled);
    }

    #[test]
    fn only_a_seen_visit_is_marked_seen() {
        assert!(OpeningState::start(true).seen());
        assert!(!OpeningState::start(false).seen());
    }

    #[test]
    fn a_failed_image_never_loads_so_only_the_cap_moves_the_page() {
        let state = run(OpeningState::start(false), &[Input::Landed, Input::Cap]);
        assert_eq!(state.phase(), Phase::Capped);
        assert!(!state.cards_shown());
    }

    #[test]
    fn inputs_out_of_turn_change_nothing() {
        let logo = OpeningState::start(false);
        assert_eq!(logo.on(Input::Landed), logo);
        let settled = run(logo, &[Input::ImagesLoaded, Input::Landed]);
        for input in [Input::ImagesLoaded, Input::Landed, Input::Cap] {
            assert_eq!(settled.on(input), settled);
        }
        let capped = logo.on(Input::Cap);
        assert_eq!(capped.on(Input::Cap), capped);
        assert_eq!(capped.on(Input::Landed), capped);
        let cards = logo.on(Input::ImagesLoaded);
        assert_eq!(cards.on(Input::ImagesLoaded), cards);
    }

    #[test]
    fn reduced_motion_fades_in_every_phase_and_keeps_the_order() {
        let start = OpeningState::start(false).on(Input::ReducedMotion);
        assert_eq!(start.phase(), Phase::Logo);
        assert_eq!(start.motion(), Motion::Fade);
        let state = start.on(Input::ImagesLoaded);
        assert_eq!(state.phase(), Phase::CardsIn);
        assert_eq!(state.motion(), Motion::Fade);
        assert_eq!(state.landing(), FADE);
        assert_eq!(state.on(Input::Landed).phase(), Phase::Settled);
        let late = start.on(Input::Cap).on(Input::ImagesLoaded);
        assert_eq!(late.phase(), Phase::Settled);
        assert_eq!(late.motion(), Motion::Fade);
    }

    #[test]
    fn reduced_motion_can_arrive_mid_sequence() {
        let state = OpeningState::start(false)
            .on(Input::ImagesLoaded)
            .on(Input::ReducedMotion);
        assert_eq!(state.phase(), Phase::CardsIn);
        assert_eq!(state.motion(), Motion::Fade);
    }

    #[test]
    fn a_seen_visit_skips_the_logo_and_fades_the_cards_in_when_ready() {
        let state = OpeningState::start(true);
        assert_eq!(state.phase(), Phase::Capped);
        assert!(state.header_shown());
        assert!(!state.logo_shown());
        assert!(!state.cards_shown());
        assert_eq!(state.motion(), Motion::Fade);
        let state = state.on(Input::ImagesLoaded);
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.cards_shown());
        assert_eq!(state.motion(), Motion::Fade);
        assert_eq!(state.landing(), FADE);
    }

    #[test]
    fn a_swoop_lands_in_its_own_time() {
        assert_eq!(OpeningState::start(false).landing(), SWOOP);
    }

    #[test]
    fn the_cards_form_once_every_image_settled_and_one_is_up() {
        assert!(cards_settled(12, 12, 0));
        assert!(cards_settled(12, 10, 2));
        assert!(!cards_settled(12, 10, 1));
        assert!(!cards_settled(0, 0, 0));
        assert!(!cards_settled(12, 0, 12));
    }

    #[test]
    fn nothing_shows_before_the_probe_answers() {
        let state = OpeningState::start(false);
        assert_eq!(header_mark(state, false), "hold");
        assert_eq!(logo_mark(state, false), "pending");
        assert_eq!(logo_mark(state, true), "show");
        let capped = state.on(Input::Cap);
        assert_eq!(header_mark(capped, false), "hold");
        assert_eq!(header_mark(capped, true), "show");
        assert_eq!(logo_mark(capped, true), "gone");
    }

    #[test]
    fn a_page_that_cannot_be_probed_is_seen_and_quiet() {
        let probe = Probe::FALLBACK;
        let state = OpeningState::start(probe.seen);
        assert!(state.header_shown());
        assert!(probe.reduced);
        assert_eq!(state.motion(), Motion::Fade);
        assert_eq!(Probe::of([1.0, 0.0, 1440.0, 900.0]).width, 1440.0);
        assert!(!Probe::of([0.0, 0.0, 1.0, 1.0]).seen);
    }

    /// The windows the sphere is built for: a desktop, a laptop and a phone.
    const WINDOWS: [(f32, f32); 4] = [
        (1440.0, 900.0),
        (1920.0, 1080.0),
        (900.0, 700.0),
        (390.0, 844.0),
    ];

    #[test]
    fn the_sphere_is_a_dense_wall_of_small_tiles() {
        assert!(
            layout(1440.0, 900.0).len() > 100,
            "{}",
            layout(1440.0, 900.0).len()
        );
        assert!(layout(390.0, 844.0).len() > 50);
        for (width, height) in WINDOWS {
            let all = layout(width, height);
            assert!(all.iter().all(|s| s.art < Ball::of_width(width).arts));
            assert!(all.iter().all(|s| s.row.abs() < 8));
        }
    }

    #[test]
    fn tiles_never_touch_a_neighbor_along_a_row_or_between_rows() {
        for (width, height) in WINDOWS {
            let all = layout(width, height);
            let mut rows: Vec<i16> = all.iter().map(|s| s.row).collect();
            rows.sort_unstable();
            rows.dedup();
            for row in &rows {
                let mut tiles: Vec<&Spot> = all.iter().filter(|s| s.row == *row).collect();
                tiles.sort_by(|a, b| a.yaw.total_cmp(&b.yaw));
                for tile in &tiles {
                    assert!(
                        tile.yaw_span < tile.yaw_step,
                        "row {row}: the tile is wider than its spacing"
                    );
                    assert!(
                        tile.pitch_span < tile.pitch_step,
                        "row {row}: the tile is taller than the row spacing"
                    );
                }
                for pair in tiles.windows(2) {
                    if let [a, b] = pair {
                        assert!(
                            b.yaw - a.yaw > a.yaw_span,
                            "row {row}: neighbors {} and {} overlap",
                            a.yaw,
                            b.yaw
                        );
                    }
                }
            }
            for pair in rows.windows(2) {
                let (Some(low), Some(high)) = (
                    all.iter().find(|s| s.row == pair[0]),
                    all.iter().find(|s| s.row == pair[1]),
                ) else {
                    continue;
                };
                let gap = (high.pitch - low.pitch).abs();
                assert!(
                    gap > low.pitch_span && gap > high.pitch_span,
                    "rows {pair:?} too close"
                );
            }
        }
    }

    #[test]
    fn no_art_sits_next_to_itself() {
        for (width, height) in WINDOWS {
            let all = layout(width, height);
            for (i, a) in all.iter().enumerate() {
                for b in all.iter().skip(i + 1) {
                    let near = a.row.abs_diff(b.row) <= 1
                        && (a.yaw - b.yaw).abs() < a.yaw_step.max(b.yaw_step) * 1.5;
                    assert!(!(near && a.art == b.art), "{width}: art {} repeats", a.art);
                }
            }
        }
    }

    #[test]
    fn rows_have_fewer_tiles_toward_the_poles() {
        let all = layout(1440.0, 900.0);
        let count = |row: i16| all.iter().filter(|s| s.row == row).count();
        assert!(count(0) > count(3));
        assert!(count(3) >= count(5));
    }

    #[test]
    fn the_swoop_lands_from_the_middle_outward_inside_the_stagger() {
        let all = layout(1440.0, 900.0);
        assert!(all.iter().all(|s| s.delay <= STAGGER_MS));
        assert!(all.iter().any(|s| s.delay == STAGGER_MS));
        let middle = all
            .iter()
            .min_by(|a, b| a.yaw.hypot(a.pitch).total_cmp(&b.yaw.hypot(b.pitch)))
            .unwrap();
        assert_eq!(middle.delay, 0);
    }

    #[test]
    fn the_tile_sizes_follow_the_ball() {
        let wide = BALL_WIDE;
        assert!((wide.tile_width() - 360.0 * 1.06 * FILL_ALONG).abs() < 0.5);
        assert!((wide.tile_height() / wide.tile_width() - 0.70).abs() < 0.02);
    }
}
