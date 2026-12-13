//! The opening sequence of the signed-out entry: the logo alone on a blank
//! page, then the cards swoop in to form a sphere behind the screen, then the
//! header appears, the logo dissipates and the pane eases in.
//!
//! [`OpeningState`] is the whole sequence as a pure machine; [`Opening`] is
//! the provider and the layer that runs it. The layer is a ball of cards in
//! CSS 3D (the rules are in `magic.css`), seen from inside, dimmed behind the
//! page color: rows of art tiles on the ball's lines of latitude, each tile
//! flat on the ball and cut to its own cell, so none reaches a neighbor. Nothing shows before it is loaded: the cards stay hidden until
//! every image has loaded, and one that fails keeps the sphere hidden while
//! the page works. A card that would stay off the window or behind a solid box of the page is
//! never made, and where the browser asks to spare data there is no sphere at all. The host
//! holds its header and footer back through the
//! `data-header` attribute on the `.opening` element, which keeps their boxes
//! so nothing shifts when they appear.

use std::time::Duration;

use dioxus::prelude::*;
use zwipe_core::domain::logo;

use crate::Decode;
use crate::opening_art::ART;
use crate::swipe_stack::sleep;

/// How long the page waits for the cards before the header and screen come in without them.
const CAP: Duration = Duration::from_millis(1200);

/// How long the swoop takes to land the last card, after which the header comes in.
const SWOOP: Duration = Duration::from_millis(1600);

/// The fade that stands in for the swoop under reduced motion.
const FADE: Duration = Duration::from_millis(900);

/// The session flag that marks the sequence as played.
const SEEN_KEY: &str = "zwipe.opening";

/// The window a failed probe is taken for: a phone's.
const FALLBACK_VIEW: (f32, f32) = (390.0, 844.0);

/// How far the ball sways either side of straight ahead, in degrees: the ends of `sphere-sway`
/// in `magic.css`.
const SWAY: f32 = 5.0;

/// How far the ball nods up and down, in degrees: the ends of `sphere-nod` in `magic.css`.
const NOD: f32 = 2.0;

/// What a tile's sweep is widened by on every side, in pixels. The drift is sampled at its ends
/// and its middle, and a corner can pass a hair beyond those between them.
const SLOP: f32 = 2.0;

/// The nearest to the eye a tile's corner is given a place on the window, in pixels.
const NEAR: f32 = 1.0;

/// The page's JavaScript `measure()`: the window's width and height and the boxes that hide the
/// sphere, each as its left, top, right and bottom. A box is an element matching `__COVERS__`
/// with a solid fill, placed where the layout puts it, so an entrance that slides it in or a
/// header that slides away does not move it. It is cut in by its corner radius, so nothing counts
/// as hidden under a rounded corner, and by how far its page can scroll, so it is only the part
/// that stays covered wherever the page is scrolled to. The scroll's range is read from the
/// scrolling element's own blocks, since a sliding entrance stretches its `scrollHeight`.
const MEASURE_JS: &str = r"const measure = () => {
    const solid = (el) => !/^rgba\(|\/|transparent/.test(getComputedStyle(el).backgroundColor);
    const boxes = __COVERS__ ? [...document.querySelectorAll(__COVERS__)].filter(solid) : [];
    const place = (el) => {
        let left = 0, top = 0;
        for (let at = el; at; at = at.offsetParent) {
            left += at.offsetLeft + (at === el ? 0 : at.clientLeft);
            top += at.offsetTop + (at === el ? 0 : at.clientTop);
        }
        return [left, top, left + el.offsetWidth, top + el.offsetHeight];
    };
    const range = (area) => {
        let end = 0;
        for (const child of area.children) {
            const style = getComputedStyle(child);
            if (style.position === 'fixed') continue;
            const top = child.offsetTop - (child.offsetParent === area ? 0 : area.offsetTop);
            end = Math.max(end, top + child.offsetHeight + parseFloat(style.marginBottom));
        }
        return Math.max(0, end + parseFloat(getComputedStyle(area).paddingBottom) - area.clientHeight);
    };
    let slack = 0;
    for (const el of boxes) {
        for (let up = el.parentElement; up; up = up.parentElement) {
            if (/auto|scroll/.test(getComputedStyle(up).overflowY)) slack = Math.max(slack, range(up));
        }
    }
    return [innerWidth, innerHeight, boxes.map((el) => {
        const [left, top, right, bottom] = place(el);
        const round = parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0;
        return [left + round, top + round, right - round, bottom - slack - round];
    })];
};";

/// Waits in the page until the layout can be measured: the page loaded, which takes every
/// stylesheet, and then the fonts they ask for, or [`STYLED_CAP_MS`] gone by. The app can mount
/// before its last stylesheet or its font lands, and boxes measured then are not where the page
/// puts them. The fonts only start to load once the page is laid out, so it is laid out before
/// they are waited for.
const STYLED_JS: &str = r"await Promise.race([
    (async () => {
        if (document.readyState !== 'complete') {
            await new Promise((done) => addEventListener('load', done, { once: true }));
        }
        void document.body.offsetHeight;
        await document.fonts.ready;
    })(),
    new Promise((done) => setTimeout(done, __CAP__)),
]);";

/// The longest the layer waits for the page's styles before it measures, in milliseconds.
const STYLED_CAP_MS: u32 = 1500;

/// Sends `measure()` whenever it changes: the window resizes, a hiding box changes size or the
/// page's elements change. It stops once the sphere has left the page.
const WATCH_JS: &str = r"let last = '', timer;
const watched = new WeakSet();
const look = () => {
    if (!document.querySelector('.opening-sphere')) return stop();
    for (const el of __COVERS__ ? document.querySelectorAll(__COVERS__) : []) {
        if (watched.has(el)) continue;
        watched.add(el);
        sizes.observe(el);
    }
    const now = measure(), text = JSON.stringify(now);
    if (text === last) return;
    last = text;
    dioxus.send(now);
};
const soon = () => { clearTimeout(timer); timer = setTimeout(look, 200); };
const sizes = new ResizeObserver(soon);
const changes = new MutationObserver(soon);
const stop = () => {
    removeEventListener('resize', soon);
    sizes.disconnect();
    changes.disconnect();
};
addEventListener('resize', soon);
changes.observe(document.body, { childList: true, subtree: true });
soon();";

/// Whether the browser asks the page to go easy on data, so the sphere and its images are left
/// out: the visitor has data saving on (`save_data`), or the browser rates the connection as
/// slow. `effective_type` is that rating (`navigator.connection.effectiveType`), empty where the
/// browser gives none.
fn spares_data(save_data: bool, effective_type: &str) -> bool {
    save_data || matches!(effective_type, "slow-2g" | "2g" | "3g")
}

/// A box on the window, in CSS pixels from the window's top left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Rect {
    /// The part of this box that lies inside `other`, which may be nothing.
    fn inside(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    /// Whether all of `other` lies inside this box.
    fn holds(self, other: Self) -> bool {
        other.left >= self.left
            && other.top >= self.top
            && other.right <= self.right
            && other.bottom <= self.bottom
    }
}

/// What `measure()` sends: the window's width and height, then each hiding box as its left, top,
/// right and bottom.
type Measure = (f32, f32, Vec<[f32; 4]>);

/// What the sphere is laid out for: the window, and the boxes of the page that hide what is
/// behind them.
#[derive(Debug, Clone, PartialEq)]
struct Scene {
    /// The window's width and height, in pixels.
    view: (f32, f32),
    /// The solid boxes over the sphere.
    covers: Vec<Rect>,
}

impl From<Measure> for Scene {
    fn from((width, height, covers): Measure) -> Self {
        Self {
            view: (width, height),
            covers: covers
                .into_iter()
                .map(|[left, top, right, bottom]| Rect {
                    left,
                    top,
                    right,
                    bottom,
                })
                .collect(),
        }
    }
}

impl Scene {
    /// Whether any of a tile can show: some of the box it stays in while the ball drifts is on
    /// the window and not all of that is under one hiding box. A tile with no such box (see
    /// [`Ball::sweep`]) counts as showing.
    fn shows(&self, ball: Ball, turn: f32, latitude: f32, half: (f32, f32)) -> bool {
        let Some(sweep) = ball.sweep(self.view, turn, latitude, half) else {
            return true;
        };
        let window = Rect {
            left: 0.0,
            top: 0.0,
            right: self.view.0,
            bottom: self.view.1,
        };
        let seen = sweep.inside(window);
        !seen.is_empty() && !self.covers.iter().any(|cover| cover.holds(seen))
    }
}

/// The ball the cards sit on and where the eye is in it, in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ball {
    /// How far the eye sits from the page, the layer's perspective.
    eye: f32,
    /// The ball's radius.
    radius: f32,
    /// How far the eye sits behind the ball's middle, looking through it at the far wall.
    behind: f32,
    /// A cell's width along its row. A tile fills 94% of it.
    tile: f32,
}

impl Ball {
    /// The ball on a window at least [`Self::WIDE_FROM`] wide.
    const WIDE: Self = Self {
        eye: 600.0,
        radius: 1400.0,
        behind: 900.0,
        tile: 400.0,
    };

    /// The ball on a narrower window: smaller and nearer, so a phone still sees whole rows.
    const NARROW: Self = Self {
        eye: 450.0,
        radius: 820.0,
        behind: 540.0,
        tile: 230.0,
    };

    /// The narrowest window that gets [`Self::WIDE`].
    const WIDE_FROM: f32 = 600.0;

    fn for_width(width: f32) -> Self {
        if width < Self::WIDE_FROM {
            Self::NARROW
        } else {
            Self::WIDE
        }
    }

    /// The angle from one row to the next, in radians: a cell is 0.73 as tall as it is wide,
    /// plus the gap between rows.
    fn row_step(self) -> f32 {
        self.tile * 0.73 * 1.08 / self.radius
    }

    /// The angle from one cell to the next along the row at `latitude`, in radians. Rows nearer
    /// the poles turn further per cell, so every cell is as wide as the equator's.
    fn cell_step(self, latitude: f32) -> f32 {
        self.tile * 1.06 / (self.radius * latitude.cos())
    }

    /// Whether the cell at `turn` and `latitude` (radians) can come into a window `width` by
    /// `height`: in front of the eye and inside the view, with room for the drift.
    fn sees(self, (width, height): (f32, f32), turn: f32, latitude: f32) -> bool {
        let across = self.radius * latitude.cos() * turn.sin();
        let down = self.radius * latitude.sin();
        let away = self.behind + self.radius * latitude.cos() * turn.cos();
        let view_across = (width / 2.0 / self.eye).atan() + 10.0_f32.to_radians();
        let view_down = (height / 2.0 / self.eye).atan() + 8.0_f32.to_radians();
        away > 140.0
            && across.abs().atan2(away) < view_across
            && down.abs().atan2(away) < view_down
    }

    /// The box on a window `width` by `height` that a tile stays inside while the ball drifts.
    /// The tile touches the ball at `turn` and `latitude` (radians) and reaches `half` across and
    /// down from there. `None` when the drift brings a corner of it up to the eye, where it has
    /// no place on the window.
    fn sweep(
        self,
        (width, height): (f32, f32),
        turn: f32,
        latitude: f32,
        half: (f32, f32),
    ) -> Option<Rect> {
        let mut sweep = Rect {
            left: f32::INFINITY,
            top: f32::INFINITY,
            right: f32::NEG_INFINITY,
            bottom: f32::NEG_INFINITY,
        };
        for (side, end) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            // The corner as the card's own transform places it, measured from the eye: out on
            // the ball, tilted to its row, turned to its place in the row, the ball set back.
            let (x, y, z) = (side * half.0, end * half.1, -self.radius);
            let (y, z) = (
                y * latitude.cos() - z * latitude.sin(),
                y * latitude.sin() + z * latitude.cos(),
            );
            let (x, z) = (
                x * turn.cos() - z * turn.sin(),
                x * turn.sin() + z * turn.cos() - self.behind,
            );
            for sway in [-SWAY, 0.0, SWAY].map(f32::to_radians) {
                for nod in [-NOD, 0.0, NOD].map(f32::to_radians) {
                    // The drift turns the ball about the eye, across and then up or down.
                    let (x, z) = (
                        x * sway.cos() + z * sway.sin(),
                        z * sway.cos() - x * sway.sin(),
                    );
                    let (y, z) = (y * nod.cos() - z * nod.sin(), y * nod.sin() + z * nod.cos());
                    if z > -NEAR {
                        return None;
                    }
                    let scale = self.eye / -z;
                    let (across, down) = (width / 2.0 + x * scale, height / 2.0 + y * scale);
                    sweep = Rect {
                        left: sweep.left.min(across - SLOP),
                        top: sweep.top.min(down - SLOP),
                        right: sweep.right.max(across + SLOP),
                        bottom: sweep.bottom.max(down + SLOP),
                    };
                }
            }
        }
        Some(sweep)
    }
}

/// The rows either side of the equator, and the cells either side of a row's middle, that the
/// grid walks. More than any ball has: the walk stops at [`LAST_ROW`] and [`LAST_TURN`].
const WALK: i16 = 32;

/// The latitude past which there are no rows, in degrees.
const LAST_ROW: f32 = 85.0;

/// How far round the ball a row runs either side of straight ahead, in degrees.
const LAST_TURN: f32 = 135.0;

/// The straight pieces a tile's top and bottom edges are drawn in, each edge a line of latitude.
const EDGE_PIECES: u8 = 6;

/// A tile's corner radius, as a share of a cell's width.
const CORNER: f32 = 0.05;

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
            (Phase::CardsIn, Input::Landed | Input::Cap) | (Phase::Capped, Input::ImagesLoaded) => {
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

/// One card of the sphere.
#[derive(Debug, Clone, PartialEq)]
struct Spot {
    /// Its cell in the whole grid, the same whatever the window shows of it.
    cell: usize,
    /// Turn about the vertical axis, in degrees.
    yaw: f32,
    /// Tilt up or down, in degrees.
    pitch: f32,
    /// Which art it shows.
    art: usize,
    /// Its box, in pixels: the tile is cut out of it by `outline`.
    size: (f32, f32),
    /// The tile's edge inside the box, as an SVG path.
    outline: String,
    /// Where its swoop starts, across and up, in sphere radii.
    from: (f32, f32),
    /// How far it twists on the way in, in degrees.
    twist: f32,
}

/// A point on a tile, across and down from the point where the tile touches the ball.
type Point = (f32, f32);

/// The cell around the point at `latitude`, `half_turn` wide and `half_rise` tall either side
/// (radians), as it falls on the flat tile touching the ball there: its box and its edge.
///
/// Each point of the cell goes to where the line from the ball's middle through it meets the
/// tile, so a tile stays inside its own cell as seen from the middle and no two tiles cross.
fn tile(ball: Ball, latitude: f32, half_turn: f32, half_rise: f32) -> ((f32, f32), String) {
    let place = |turn: f32, at: f32| -> Point {
        let facing = at.sin() * latitude.sin() + at.cos() * turn.cos() * latitude.cos();
        let across = at.cos() * turn.sin();
        let down = at.sin() * latitude.cos() - at.cos() * turn.cos() * latitude.sin();
        (
            ball.radius * across / facing,
            ball.radius * down / facing,
        )
    };
    let along = |at: f32, sign: f32| -> Vec<Point> {
        (0..=EDGE_PIECES)
            .map(|piece| {
                let share = f32::from(piece) / f32::from(EDGE_PIECES);
                place(sign * half_turn * (2.0 * share - 1.0), at)
            })
            .collect()
    };
    // Clockwise from the top left: the top edge left to right, the bottom edge back.
    let top = along(latitude - half_rise, 1.0);
    let bottom = along(latitude + half_rise, -1.0);
    let reach = |pick: fn(&Point) -> f32| {
        top.iter()
            .chain(&bottom)
            .map(|point| pick(point).abs())
            .fold(0.0, f32::max)
    };
    let half = (reach(|point| point.0), reach(|point| point.1));
    let (Some(&top_left), Some(&bottom_right)) = (top.first(), bottom.first()) else {
        return ((0.0, 0.0), String::new());
    };
    let radius = ball.tile * CORNER;
    let mut outline = String::new();
    edge(&mut outline, &top, bottom_right, half, radius, 'M');
    edge(&mut outline, &bottom, top_left, half, radius, 'L');
    outline.push('Z');
    ((half.0 * 2.0, half.1 * 2.0), outline)
}

/// Adds one edge of a tile to `path`, rounding the corner at each end. The edge comes from the
/// other edge's last point and goes on to `after`, the other edge's first; `half` moves the
/// points into the box and `lead` is the command that reaches the edge's start.
fn edge(path: &mut String, points: &[Point], after: Point, half: Point, radius: f32, lead: char) {
    let [first, middle @ .., last] = points else {
        return;
    };
    // The tile mirrors left to right, so the point before this edge is its last point's mirror.
    let before = (-after.0, after.1);
    // The point `radius` from `corner` toward `to`, or halfway when they are nearer.
    let toward = |corner: Point, to: Point| -> Point {
        let (across, down) = (to.0 - corner.0, to.1 - corner.1);
        let length = across.hypot(down);
        if length <= 0.0 {
            return corner;
        }
        let share = radius.min(length / 2.0) / length;
        (corner.0 + across * share, corner.1 + down * share)
    };
    let text = |point: Point| format!("{:.1} {:.1}", point.0 + half.0, point.1 + half.1);
    let second = middle.first().unwrap_or(last);
    let second_last = middle.last().unwrap_or(first);
    path.push_str(&format!(
        "{lead}{} Q{} {}",
        text(toward(*first, before)),
        text(*first),
        text(toward(*first, *second)),
    ));
    for point in middle {
        path.push_str(&format!(" L{}", text(*point)));
    }
    path.push_str(&format!(
        " L{} Q{} {} ",
        text(toward(*last, *second_last)),
        text(*last),
        text(toward(*last, after)),
    ));
}

/// The cards `scene` can show: a grid on the ball's lines of latitude, every other row shifted
/// half a cell, each cell with its own art and the start of its swoop. A cell that stays off the
/// window or behind a hiding box however the ball drifts has no card.
fn spots(scene: &Scene) -> Vec<Spot> {
    let view = scene.view;
    let ball = Ball::for_width(view.0);
    let row_step = ball.row_step();
    let last_turn = LAST_TURN.to_radians();
    let mut cell = 0_usize;
    let mut all = Vec::new();
    for row in -WALK..=WALK {
        let latitude = f32::from(row) * row_step;
        if latitude.abs() > LAST_ROW.to_radians() {
            continue;
        }
        let cell_step = ball.cell_step(latitude);
        let shift = if row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        // A tile fills 94% of its cell across; down, a little less, so the rows part as far.
        let (size, outline) = tile(ball, latitude, cell_step * 0.47, row_step * 0.47 * 0.94);
        for column in -WALK..=WALK {
            let reach = f32::from(column) * cell_step;
            if reach > last_turn || reach <= -last_turn - cell_step {
                continue;
            }
            let turn = (f32::from(column) + shift) * cell_step;
            let this = cell;
            cell = cell.saturating_add(1);
            let half = (size.0 / 2.0, size.1 / 2.0);
            if !ball.sees(view, turn, latitude) || !scene.shows(ball, turn, latitude, half) {
                continue;
            }
            let wrap = |spread: usize, scale: f32| {
                let slot = this.wrapping_mul(spread).checked_rem(11).unwrap_or(0);
                (f32::from(u16::try_from(slot).unwrap_or(0)) - 5.0) * scale
            };
            all.push(Spot {
                cell: this,
                yaw: -turn.to_degrees(),
                pitch: latitude.to_degrees(),
                art: this.checked_rem(ART.len()).unwrap_or(0),
                size,
                outline: outline.clone(),
                from: (wrap(5, 0.16), wrap(3, 0.12)),
                twist: wrap(7, 9.0),
            });
        }
    }
    all
}

/// The provider and the layer: runs the sequence, draws the logo and the sphere, and wraps
/// `children`, the page, in an element that says what shows through `data-header` ("hold" or
/// "show") for the host's rules. Mount it above the screens that keep the sphere from one to the
/// next.
///
/// `covers` is a CSS selector for the page's boxes that lie over the sphere with a solid fill (a
/// pane, a header, a footer). A card that stays wholly behind one is never made, so its image is
/// never asked for. The selector is read once, when the layer mounts.
#[component]
pub fn Opening(#[props(default)] covers: String, children: Element) -> Element {
    let mut state = use_signal(|| OpeningState::start(false));
    let mut scene = use_signal(|| None::<Scene>);
    // Whether the sphere is left out to spare the visitor's data. It is read once, with the
    // rest of the probe.
    let mut spare = use_signal(|| false);
    // The cells whose images have loaded.
    let mut loaded = use_signal(Vec::<usize>::new);
    let mut failed = use_signal(|| false);
    use_context_provider(|| OpeningContext(state));
    let measure = format!(
        "{}\n{}",
        MEASURE_JS.replace("__COVERS__", &format!("{covers:?}")),
        STYLED_JS.replace("__CAP__", &STYLED_CAP_MS.to_string()),
    );
    let probe = format!(
        "{measure}\n\
         let seen = false;\
         try {{ seen = sessionStorage.getItem('{SEEN_KEY}') === '1'; sessionStorage.setItem('{SEEN_KEY}', '1'); }} catch (_) {{}}\
         const link = navigator.connection;\
         dioxus.send([seen, matchMedia('(prefers-reduced-motion: reduce)').matches, link ? link.saveData === true : false, (link && link.effectiveType) || '', measure()]);"
    );
    let watch = format!(
        "{measure}\n{}",
        WATCH_JS.replace("__COVERS__", &format!("{covers:?}"))
    );
    use_future(move || {
        let probe = probe.clone();
        async move {
            let mut probe = document::eval(&probe);
            let (seen, reduced, save_data, effective_type, measured) = probe
                .recv::<(bool, bool, bool, String, Measure)>()
                .await
                .unwrap_or((
                    true,
                    true,
                    false,
                    String::new(),
                    (FALLBACK_VIEW.0, FALLBACK_VIEW.1, Vec::new()),
                ));
            let mut next = OpeningState::start(seen);
            if reduced {
                next = next.on(Input::ReducedMotion);
            }
            state.set(next);
            spare.set(spares_data(save_data, &effective_type));
            scene.set(Some(Scene::from(measured)));
            if !seen {
                sleep(CAP).await;
                let now = state();
                state.set(now.on(Input::Cap));
            }
        }
    });
    // A window that changes size sees another stretch of the grid, and a hiding box that moves
    // or changes size (the pane as its form changes) hides another part of it. The cards both
    // layouts share stay as they are; only those newly in view are made.
    use_future(move || {
        let watch = watch.clone();
        async move {
            let mut measures = document::eval(&watch);
            while let Ok(measured) = measures.recv::<Measure>().await {
                scene.set(Some(Scene::from(measured)));
            }
        }
    });
    let spots = use_memo(move || {
        if spare() {
            return Vec::new();
        }
        scene.read().as_ref().map(spots).unwrap_or_default()
    });
    use_effect(move || {
        let spots = spots.read();
        let loaded = loaded.read();
        let all_loaded = spots.iter().all(|spot| loaded.contains(&spot.cell));
        if !spots.is_empty() && all_loaded && !failed() {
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
    let known = scene.read().is_some();
    let (width, _) = scene
        .read()
        .as_ref()
        .map_or(FALLBACK_VIEW, |scene| scene.view);
    let ball = Ball::for_width(width);
    let spots = spots.read();
    rsx! {
        div {
            class: "opening",
            "data-header": if known && now.header_shown() { "show" } else { "hold" },
            "data-cards": if now.cards_shown() { "in" } else { "out" },
            "data-motion": if now.motion() == Motion::Fade { "fade" } else { "swoop" },
            "data-logo": if known && now.logo_shown() { "show" } else { "gone" },
            div { class: "opening-logo", "aria-hidden": "true",
                // The ghost holds the art's full size while it decodes, so the logo never drifts.
                div { class: "logo opening-logo-ghost", {logo::ZWIPE} }
                div { class: "logo", Decode { text: logo::ZWIPE } }
            }
            div {
                class: "opening-sphere",
                "aria-hidden": "true",
                style: "--eye:{ball.eye}px;--sphere-r:{ball.radius}px;--behind:{ball.behind}px;",
                div { class: "sphere-spin",
                    for (n , spot) in spots.iter().enumerate() {
                        div {
                            key: "{spot.cell}",
                            class: "sphere-card",
                            style: "--n:{n};--yaw:{spot.yaw:.2}deg;--pitch:{spot.pitch:.2}deg;--w:{spot.size.0:.1}px;--h:{spot.size.1:.1}px;--fx:{spot.from.0:.2};--fy:{spot.from.1:.2};--tw:{spot.twist:.0}deg;",
                            img {
                                class: "sphere-art",
                                style: "clip-path:path('{spot.outline}');",
                                src: ART.get(spot.art).copied().unwrap_or_default(),
                                alt: "",
                                draggable: false,
                                onload: {
                                    let cell = spot.cell;
                                    move |_| loaded.write().push(cell)
                                },
                                onerror: move |_| failed.set(true),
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
    fn the_cap_during_the_swoop_brings_the_header_in_over_it() {
        let state = run(
            OpeningState::start(false),
            &[Input::ImagesLoaded, Input::Cap],
        );
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.header_shown() && state.cards_shown());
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

    /// A desktop window and a phone's.
    const WIDE_VIEW: (f32, f32) = (1440.0, 1100.0);
    const NARROW_VIEW: (f32, f32) = (390.0, 844.0);

    /// A window with nothing over the sphere.
    fn open(view: (f32, f32)) -> Scene {
        Scene {
            view,
            covers: Vec::new(),
        }
    }

    #[test]
    fn the_sphere_lays_its_cards_in_rows_with_no_art_twice() {
        for view in [WIDE_VIEW, NARROW_VIEW] {
            let all = spots(&open(view));
            assert!(all.len() > 40, "{view:?}: {}", all.len());
            assert!(all.iter().all(|s| s.pitch.abs() <= LAST_ROW));
            let mut arts: Vec<usize> = all.iter().map(|s| s.art).collect();
            arts.sort_unstable();
            arts.dedup();
            assert_eq!(arts.len(), all.len(), "{view:?}: an art shows twice");
            let mut rows: Vec<f32> = all.iter().map(|s| s.pitch).collect();
            rows.dedup_by(|a, b| (*a - *b).abs() < 0.01);
            assert!(rows.len() >= 9 && rows.len() <= 13, "{view:?}: {rows:?}");
        }
    }

    #[test]
    fn a_tile_stays_inside_its_cell() {
        let ball = Ball::WIDE;
        let ((width, height), outline) = tile(ball, 0.0, 0.1, 0.08);
        // On the equator the tile is the cell's own width and height on the flat.
        assert!((width - 2.0 * ball.radius * 0.1_f32.tan()).abs() < 0.5, "{width}");
        let tall = 2.0 * ball.radius * 0.08_f32.tan() / 0.1_f32.cos();
        assert!((height - tall).abs() < 0.5, "{height}");
        assert!(outline.starts_with('M') && outline.ends_with('Z'), "{outline}");
        assert_eq!(outline.matches('Q').count(), 4, "four rounded corners: {outline}");
    }

    #[test]
    fn a_tile_sweeps_as_far_as_the_ball_drifts() {
        let ball = Ball::WIDE;
        let half = (40.0, 30.0);
        let Some(sweep) = ball.sweep(WIDE_VIEW, 0.0, 0.0, half) else {
            panic!("the tile straight ahead has a place on the window");
        };
        // Straight ahead the tile sits on the far wall, and the sway carries the wall across.
        let scale = ball.eye / (ball.radius + ball.behind);
        let swayed = ball.eye * SWAY.to_radians().tan();
        let middle = WIDE_VIEW.0 / 2.0;
        assert!(sweep.right > middle + swayed, "{sweep:?}");
        assert!(sweep.left < middle - swayed, "{sweep:?}");
        assert!(
            sweep.right < middle + swayed + half.0 * scale + 10.0,
            "{sweep:?}"
        );
        let nodded = ball.eye * NOD.to_radians().tan();
        assert!(sweep.bottom > WIDE_VIEW.1 / 2.0 + nodded, "{sweep:?}");
        assert!(sweep.top < WIDE_VIEW.1 / 2.0 - nodded, "{sweep:?}");
    }

    #[test]
    fn a_card_wholly_behind_a_box_is_not_made() {
        for view in [WIDE_VIEW, NARROW_VIEW] {
            let all = spots(&open(view));
            // A pane over the middle and a footer along the bottom.
            let covers = vec![
                Rect {
                    left: view.0 / 2.0 - 180.0,
                    top: 80.0,
                    right: view.0 / 2.0 + 180.0,
                    bottom: 480.0,
                },
                Rect {
                    left: 0.0,
                    top: view.1 - 180.0,
                    right: view.0,
                    bottom: view.1,
                },
            ];
            let scene = Scene { view, covers };
            let ball = Ball::for_width(view.0);
            let window = Rect {
                left: 0.0,
                top: 0.0,
                right: view.0,
                bottom: view.1,
            };
            let shown = spots(&scene);
            assert!(shown.len() < all.len(), "{view:?}: nothing was hidden");
            assert!(shown.iter().all(|spot| all.contains(spot)), "{view:?}");
            for spot in all.iter().filter(|spot| !shown.contains(spot)) {
                let half = (spot.size.0 / 2.0, spot.size.1 / 2.0);
                let (turn, latitude) = (-spot.yaw.to_radians(), spot.pitch.to_radians());
                let Some(sweep) = ball.sweep(view, turn, latitude, half) else {
                    panic!("{view:?}: a hidden card has a place on the window");
                };
                let seen = sweep.inside(window);
                let under = scene.covers.iter().any(|cover| cover.holds(seen));
                assert!(under, "{view:?}: cell {} is hidden yet shows", spot.cell);
            }
        }
    }

    #[test]
    fn a_box_over_the_whole_window_hides_every_card() {
        let (width, height) = NARROW_VIEW;
        let scene = Scene {
            view: NARROW_VIEW,
            covers: vec![Rect {
                left: 0.0,
                top: 0.0,
                right: width,
                bottom: height,
            }],
        };
        assert!(spots(&scene).is_empty());
    }

    #[test]
    fn data_saving_or_a_slow_connection_leaves_the_sphere_out() {
        assert!(spares_data(true, "4g"));
        assert!(spares_data(true, ""));
        for slow in ["slow-2g", "2g", "3g"] {
            assert!(spares_data(false, slow), "{slow}");
        }
        // A fast connection, and a browser that says nothing of it, get the sphere.
        assert!(!spares_data(false, "4g"));
        assert!(!spares_data(false, ""));
    }

    #[test]
    fn a_narrow_window_gets_the_smaller_ball() {
        assert_eq!(Ball::for_width(599.0), Ball::NARROW);
        assert_eq!(Ball::for_width(600.0), Ball::WIDE);
    }
}
