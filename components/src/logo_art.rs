//! The Zwipe logo, drawn. [`zwipe_core::domain::logo`] holds its art as block
//! characters, and [`LogoArt`] draws those as one SVG in the text color, in
//! the shapes the logo's font gives them, so the gaps between blocks and the
//! thin stripes stay. Rows overlap by a third of a block; each column merges
//! them into one outline, so no spot is painted twice and no seam shows.
//!
//! [`LogoDecode`] brings the logo in out of noise and shimmers it under a
//! pointer. Its frames are art too, drawn by the same rules.

use std::fmt::Write;
use std::time::Duration;

use dioxus::prelude::*;
use orangui::{Replay, SplashGate};
use orangui_core::decode;
use zwipe_core::domain::logo;

use crate::swipe_stack::sleep;

/// A column's width in drawing units: 0.6em, as the logo's font sets it.
const COLUMN: usize = 8;

/// From one row's top to the next, in drawing units: 0.9em.
const ROW: usize = 15;

/// How far a glyph reaches into the next row, in drawing units. A glyph is a
/// row and this tall, 1.32em.
const OVERLAP: usize = 7;

/// Half of [`OVERLAP`], which the first row reaches above the box and the last
/// below it, as the characters do.
const RISE: &str = "3.5";

/// The shades' strengths, lightest first.
const SHADES: [&str; 3] = ["0.25", "0.5", "0.75"];

/// Which logo to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Logo {
    /// The Z alone, for a nav bar or an icon.
    Z,
    /// The whole word.
    Zwipe,
}

impl Logo {
    /// The logo's art, to hand to [`LogoArt`].
    #[must_use]
    pub const fn art(self) -> &'static str {
        match self {
            Self::Z => logo::Z,
            Self::Zwipe => logo::ZWIPE,
        }
    }
}

/// What one character of the art paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ink {
    /// A bar this wide from the column's left edge.
    Solid(usize),
    /// The whole cell, at this place in [`SHADES`].
    Shade(usize),
}

impl Ink {
    fn of(glyph: char) -> Option<Self> {
        match glyph {
            '▎' => Some(Self::Solid(2)),
            '▍' => Some(Self::Solid(3)),
            '▉' => Some(Self::Solid(7)),
            '░' => Some(Self::Shade(0)),
            '▒' => Some(Self::Shade(1)),
            '▓' => Some(Self::Shade(2)),
            _ => None,
        }
    }
}

/// One rectangle of a column's outline, in drawing units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slab {
    left: usize,
    right: usize,
    top: usize,
    bottom: usize,
}

/// One frame of the art as SVG path data.
#[derive(Debug, Default, PartialEq, Eq)]
struct Outlines {
    solid: String,
    shades: [String; SHADES.len()],
}

impl Outlines {
    fn of(art: &str) -> Self {
        let rows: Vec<Vec<char>> = art.lines().map(|line| line.chars().collect()).collect();
        let mut out = Self::default();
        for column in 0..decode::columns(art) {
            let x = column.saturating_mul(COLUMN);
            let mut solid = Vec::new();
            let mut shades: [Vec<Slab>; SHADES.len()] = Default::default();
            let mut above = None;
            // One past the last row, for the reach of the glyphs in it.
            for row in 0..=rows.len() {
                let here = rows
                    .get(row)
                    .and_then(|line| line.get(column))
                    .and_then(|glyph| Ink::of(*glyph));
                let top = row.saturating_mul(ROW);
                let middle = top.saturating_add(OVERLAP);
                let bottom = top.saturating_add(ROW);
                for (top, bottom, inks) in
                    [(top, middle, [above, here]), (middle, bottom, [here, None])]
                {
                    // Where two glyphs meet, the wider bar holds the left and the stronger
                    // shade what is left of the cell.
                    let mut bar = 0;
                    let mut shade = None;
                    for ink in inks.into_iter().flatten() {
                        match ink {
                            Ink::Solid(width) => bar = bar.max(width),
                            Ink::Shade(strength) => shade = shade.max(Some(strength)),
                        }
                    }
                    let edge = x.saturating_add(bar);
                    if bar > 0 {
                        stack(
                            &mut solid,
                            Slab {
                                left: x,
                                right: edge,
                                top,
                                bottom,
                            },
                        );
                    }
                    if let Some(slabs) = shade.and_then(|strength| shades.get_mut(strength)) {
                        let right = x.saturating_add(COLUMN);
                        stack(
                            slabs,
                            Slab {
                                left: edge,
                                right,
                                top,
                                bottom,
                            },
                        );
                    }
                }
                above = here;
            }
            trace(&solid, &mut out.solid);
            for (slabs, path) in shades.iter().zip(&mut out.shades) {
                trace(slabs, path);
            }
        }
        out
    }
}

/// Adds `slab` under the others, growing the last one when it carries straight on.
fn stack(slabs: &mut Vec<Slab>, slab: Slab) {
    match slabs.last_mut() {
        Some(last)
            if last.bottom == slab.top && last.left == slab.left && last.right == slab.right =>
        {
            last.bottom = slab.bottom;
        }
        _ => slabs.push(slab),
    }
}

/// Writes one closed outline for each run of `slabs` that touch: down the right side, up the left.
fn trace(slabs: &[Slab], path: &mut String) {
    for run in slabs.chunk_by(|upper, lower| upper.bottom == lower.top) {
        let Some(first) = run.first() else { continue };
        // Writing to a String cannot fail.
        let _ = write!(path, "M{} {}", first.left, first.top);
        for slab in run {
            let _ = write!(path, "H{}V{}", slab.right, slab.bottom);
        }
        for slab in run.iter().rev() {
            let _ = write!(path, "H{}V{}", slab.left, slab.top);
        }
        path.push('Z');
    }
}

/// `art`, a logo or one frame of it, as an SVG in the text color. It takes the
/// room the same characters would at this font size, and like them its first
/// and last rows reach a little past the box. `--logo-column` and
/// `--logo-row` resize it (`magic.css`).
///
/// `whole` is the finished logo for a prerendered page, which serves `art`
/// blank: it is there but not drawn, for a page without script to show.
#[component]
pub fn LogoArt(#[props(into)] art: String, #[props(default)] whole: Option<Logo>) -> Element {
    let columns = decode::columns(&art);
    let rows = art.lines().count();
    let width = columns.saturating_mul(COLUMN);
    let height = rows.saturating_mul(ROW);
    let Outlines { solid, shades } = Outlines::of(&art);
    rsx! {
        svg {
            class: "logo-art",
            style: "--columns:{columns};--rows:{rows};",
            view_box: "0 {RISE} {width} {height}",
            preserve_aspect_ratio: "none",
            fill: "currentColor",
            "aria-hidden": "true",
            path { d: "{solid}" }
            for (strength , shade) in SHADES.into_iter().zip(shades) {
                path { key: "{strength}", opacity: strength, d: "{shade}" }
            }
            if let Some(logo) = whole {
                path { class: "logo-art-whole", display: "none", d: "{Outlines::of(logo.art()).solid}" }
            }
        }
    }
}

/// Whether the viewer has asked for less motion; `false` when nothing answers.
async fn reduced_motion() -> bool {
    document::eval("dioxus.send(matchMedia('(prefers-reduced-motion: reduce)').matches);")
        .recv::<bool>()
        .await
        .unwrap_or(false)
}

/// A logo that decodes in out of noise, left to right, once the page's
/// [`SplashGate`] opens, or on mount without one, and again on every
/// [`Replay`]. It is blank until then, its room kept. While `hover` is true a
/// band of noise travels across it. Under reduced motion it shows whole, still.
///
/// `prerendered` puts the finished logo in the markup too, as [`LogoArt`]'s
/// `whole`, for a page that is served before its script runs.
#[component]
pub fn LogoDecode(
    logo: Logo,
    #[props(default)] hover: Option<Signal<bool>>,
    #[props(default)] prerendered: bool,
) -> Element {
    let text = logo.art();
    let own = use_signal(|| 0_u32);
    let replay = try_consume_context::<Replay>().map_or(own, |replay| replay.0);
    let gate = try_consume_context::<SplashGate>();
    let mut shown = use_signal(|| decode::blank(text));
    let tick = Duration::from_millis(u64::from(decode::TICK_MS));
    use_effect(move || {
        let run = replay();
        if !gate.is_none_or(|gate| gate.0()) {
            return;
        }
        spawn(async move {
            if reduced_motion().await {
                shown.set(text.to_owned());
                return;
            }
            let frames = decode::frames(u64::from(decode::DURATION_MS));
            for frame in 1..=frames {
                sleep(tick).await;
                // A later replay owns the logo from here.
                if *replay.peek() != run {
                    return;
                }
                shown.set(decode::entry_frame(text, frame, frames));
            }
            shown.set(text.to_owned());
        });
    });
    use_effect(move || {
        if !hover.is_some_and(|hover| hover()) {
            return;
        }
        spawn(async move {
            if reduced_motion().await {
                return;
            }
            let columns = decode::columns(text);
            let mut center = 0;
            while hover.is_some_and(|hover| *hover.peek()) {
                sleep(tick).await;
                center = decode::next_shimmer_center(center, columns);
                shown.set(decode::shimmer_frame(text, center));
            }
            shown.set(text.to_owned());
        });
    });
    rsx! {
        LogoArt { art: shown(), whole: prerendered.then_some(logo) }
    }
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a test: sums over a few hundred drawing units"
)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use super::*;

    type Point = (usize, usize);

    /// Every outline in `path` as its corners.
    fn corners(path: &str) -> Vec<Vec<Point>> {
        path.split_terminator('Z')
            .map(|outline| {
                let spaced = outline
                    .replace('M', "")
                    .replace('H', " H ")
                    .replace('V', " V ");
                let mut words = spaced.split_whitespace();
                let mut number = || words.next().map(str::to_owned);
                let mut at: Point = (
                    number().unwrap().parse().unwrap(),
                    number().unwrap().parse().unwrap(),
                );
                let mut points = vec![at];
                while let Some(axis) = number() {
                    let to = number().unwrap().parse().unwrap();
                    if axis == "H" {
                        at.0 = to;
                    } else {
                        at.1 = to;
                    }
                    points.push(at);
                }
                points
            })
            .collect()
    }

    /// The unit cells inside `path`, and how often each unit of its edges is drawn at most.
    fn fill(path: &str) -> (HashSet<Point>, usize) {
        let mut edges: HashMap<(Point, Point), usize> = HashMap::new();
        let mut cells = HashSet::new();
        for points in corners(path) {
            let mut walls = HashSet::new();
            for (from, to) in points.iter().zip(points.iter().cycle().skip(1)) {
                for x in from.0.min(to.0)..from.0.max(to.0) {
                    *edges.entry(((x, from.1), (x + 1, from.1))).or_default() += 1;
                }
                for y in from.1.min(to.1)..from.1.max(to.1) {
                    *edges.entry(((from.0, y), (from.0, y + 1))).or_default() += 1;
                    walls.insert((from.0, y));
                }
            }
            let right = points.iter().map(|p| p.0).max().unwrap();
            let bottom = points.iter().map(|p| p.1).max().unwrap();
            for y in 0..bottom {
                let mut inside = false;
                for x in 0..right {
                    inside ^= walls.contains(&(x, y));
                    if inside {
                        assert!(cells.insert((x, y)), "({x}, {y}) is painted twice");
                    }
                }
            }
        }
        let most = edges.values().copied().max().unwrap_or(0);
        (cells, most)
    }

    /// The unit cells the block characters of `art` cover.
    fn covered(art: &str) -> HashSet<Point> {
        let mut cells = HashSet::new();
        for (row, line) in art.lines().enumerate() {
            for (column, glyph) in line.chars().enumerate() {
                let width = match glyph {
                    '▎' => 2,
                    '▉' => 7,
                    _ => 0,
                };
                for x in 0..width {
                    for y in 0..22 {
                        cells.insert((column * 8 + x, row * 15 + y));
                    }
                }
            }
        }
        cells
    }

    #[test]
    fn each_logo_is_one_outline_a_column_over_exactly_its_characters() {
        for (logo, size) in [(Logo::Z, (112, 112)), (Logo::Zwipe, (392, 172))] {
            let Outlines { solid, shades } = Outlines::of(logo.art());
            let (cells, most) = fill(&solid);
            assert_eq!(most, 1, "{logo:?}: no edge is shared");
            assert_eq!(cells, covered(logo.art()), "{logo:?}");
            let right = cells.iter().map(|cell| cell.0).max().unwrap();
            let bottom = cells.iter().map(|cell| cell.1).max().unwrap();
            // The last column's block stops a unit short of its cell.
            assert_eq!((right + 2, bottom + 1), size, "{logo:?}");
            assert!(shades.iter().all(String::is_empty), "{logo:?} is solid");
        }
    }

    #[test]
    fn a_frame_s_bars_and_shades_never_overlap() {
        let art = Logo::Zwipe.art();
        for frame in 1..=21 {
            let Outlines { solid, shades } = Outlines::of(&decode::entry_frame(art, frame, 21));
            let mut painted = HashSet::new();
            for path in std::iter::once(&solid).chain(&shades) {
                for cell in fill(path).0 {
                    assert!(painted.insert(cell), "frame {frame}: {cell:?} twice");
                }
            }
        }
    }

    #[test]
    fn a_shade_is_the_whole_cell_and_gives_way_to_a_bar() {
        let out = Outlines::of("░▒▓\n▍");
        assert_eq!(out.solid, "M0 15H3V37H0V15Z");
        assert_eq!(
            out.shades,
            [
                "M0 0H8V15H8V22H3V15H0V0Z",
                "M8 0H16V22H8V0Z",
                "M16 0H24V22H16V0Z"
            ]
        );
    }

    #[test]
    fn a_blank_frame_keeps_the_logo_s_room_and_draws_nothing() {
        let html = dioxus_ssr::render_element(rsx! {
            LogoArt { art: decode::blank(Logo::Z.art()) }
        });
        assert!(html.contains("--columns:14;--rows:7;"), "{html}");
        assert!(html.contains("viewBox=\"0 3.5 112 105\""), "{html}");
        assert!(!html.contains("d=\"M"), "{html}");
    }

    #[test]
    fn a_prerendered_logo_is_blank_with_its_finished_outline_undrawn() {
        let html = dioxus_ssr::render_element(rsx! {
            LogoDecode { logo: Logo::Z, prerendered: true }
        });
        let drawn: Vec<&str> = html
            .split("<path")
            .filter(|p| p.contains("d=\"M"))
            .collect();
        assert_eq!(drawn.len(), 1, "{html}");
        assert!(drawn[0].contains("display=\"none\""), "{html}");
    }
}
