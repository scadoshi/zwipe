//! The spindown d20 that counts a day's Tune runs: its faces, how it turns, and what to draw.
//!
//! The die is a regular icosahedron numbered so each number shares an edge with the next, as a
//! spindown die is: using a run tips it over one edge to the number below. [`facing`] is the
//! turn that shows a number upright to the viewer, [`Turn`] eases from one such turn to another,
//! and [`draw`] projects the die as it stands into a 24 by 24 box for an SVG.

use std::sync::LazyLock;

/// How many faces the die has, and the highest number on it.
pub const FACES: u32 = 20;

/// How long one turn takes, in milliseconds.
pub const TURN_MS: u32 = 460;

/// The side of the box [`draw`] projects into, in SVG user units.
pub const BOX: f64 = 24.0;

/// The die's radius in the box: its corners reach this far from the middle.
const RADIUS: f64 = 11.0;

/// How far a face has to lean toward the viewer to be drawn at all: the cosine of its tilt.
const FACING_MIN: f64 = 0.02;

/// How far the numbered face has to lean toward the viewer for its number to show.
const NUMBER_MIN: f64 = 0.3;

/// The number's size on its face against the die's radius, for a font size of 10.
const NUMBER_SCALE: f64 = 0.1;

/// The fill of a face that catches none of the light, and how much more one facing it gets.
const SHADE_MIN: f64 = 0.03;
const SHADE_SPAN: f64 = 0.2;

/// A point or a direction in the die's own space.
#[derive(Debug, Clone, Copy, PartialEq)]
struct V3 {
    x: f64,
    y: f64,
    z: f64,
}

impl V3 {
    const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    fn minus(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    fn plus(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    fn times(self, by: f64) -> Self {
        Self::new(self.x * by, self.y * by, self.z * by)
    }

    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    fn unit(self) -> Self {
        self.times(1.0 / self.length())
    }
}

/// A turn of the die, as a unit quaternion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quat {
    w: f64,
    x: f64,
    y: f64,
    z: f64,
}

impl Quat {
    /// This turn after `first`.
    fn after(self, first: Self) -> Self {
        let (a, b) = (self, first);
        Self {
            w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
            x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            y: a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            z: a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        }
    }

    fn inverse(self) -> Self {
        Self {
            w: self.w,
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    fn turned(self, point: V3) -> V3 {
        let point = Self {
            w: 0.0,
            x: point.x,
            y: point.y,
            z: point.z,
        };
        let turned = self.after(point).after(self.inverse());
        V3::new(turned.x, turned.y, turned.z)
    }

    /// A turn of `angle` radians about the unit `axis`.
    fn about(axis: V3, angle: f64) -> Self {
        let (sin, cos) = (angle / 2.0).sin_cos();
        Self {
            w: cos,
            x: axis.x * sin,
            y: axis.y * sin,
            z: axis.z * sin,
        }
    }

    /// The turn that takes the directions `right`, `up` and `out` onto the viewer's x, y and z.
    fn onto_axes(right: V3, up: V3, out: V3) -> Self {
        let trace = right.x + up.y + out.z;
        if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            Self {
                w: s / 4.0,
                x: (out.y - up.z) / s,
                y: (right.z - out.x) / s,
                z: (up.x - right.y) / s,
            }
        } else if right.x > up.y && right.x > out.z {
            let s = (1.0 + right.x - up.y - out.z).sqrt() * 2.0;
            Self {
                w: (out.y - up.z) / s,
                x: s / 4.0,
                y: (right.y + up.x) / s,
                z: (right.z + out.x) / s,
            }
        } else if up.y > out.z {
            let s = (1.0 + up.y - right.x - out.z).sqrt() * 2.0;
            Self {
                w: (right.z - out.x) / s,
                x: (right.y + up.x) / s,
                y: s / 4.0,
                z: (up.z + out.y) / s,
            }
        } else {
            let s = (1.0 + out.z - right.x - up.y).sqrt() * 2.0;
            Self {
                w: (up.x - right.y) / s,
                x: (right.z + out.x) / s,
                y: (up.z + out.y) / s,
                z: s / 4.0,
            }
        }
    }

    /// The shortest turn from `self` to `to`: its angle in radians and its axis.
    fn arc_to(self, to: Self) -> (f64, V3) {
        let mut step = to.after(self.inverse());
        if step.w < 0.0 {
            step = Self {
                w: -step.w,
                x: -step.x,
                y: -step.y,
                z: -step.z,
            };
        }
        let angle = 2.0 * step.w.min(1.0).acos();
        let sin = (angle / 2.0).sin();
        let axis = if sin < 1e-6 {
            V3::new(0.0, 1.0, 0.0)
        } else {
            V3::new(step.x / sin, step.y / sin, step.z / sin)
        };
        (angle, axis)
    }
}

/// One face of the die.
#[derive(Debug, Clone, Copy)]
struct Face {
    /// Its corners, as places in [`Solid::corners`].
    corners: [usize; 3],
    /// Its middle.
    center: V3,
    /// The direction it faces.
    normal: V3,
    /// The number's right and up on the face.
    right: V3,
    up: V3,
    /// The turn that shows the face upright to the viewer.
    facing: Quat,
    /// The number on it, 1 to [`FACES`].
    number: u32,
}

/// The die: its twelve corners and twenty numbered faces.
#[derive(Debug)]
struct Solid {
    corners: Vec<V3>,
    /// The faces in the order of their numbers: the face numbered 1 first.
    faces: Vec<Face>,
}

/// Where the light comes from, for the faces' shading.
fn light() -> V3 {
    V3::new(-0.45, 0.65, 0.6).unit()
}

static SOLID: LazyLock<Solid> = LazyLock::new(Solid::build);

impl Solid {
    fn build() -> Self {
        let phi = f64::midpoint(1.0, 5.0_f64.sqrt());
        let mut corners = Vec::with_capacity(12);
        for a in [-1.0, 1.0] {
            for b in [-1.0, 1.0] {
                corners.push(V3::new(0.0, a, b * phi).unit());
                corners.push(V3::new(a, b * phi, 0.0).unit());
                corners.push(V3::new(b * phi, 0.0, a).unit());
            }
        }
        let first = corners.first().copied().unwrap_or(V3::new(0.0, 0.0, 1.0));
        let edge = corners
            .iter()
            .skip(1)
            .map(|corner| corner.minus(first).length())
            .fold(f64::INFINITY, f64::min);
        let joined = |a: V3, b: V3| (a.minus(b).length() - edge).abs() < 1e-6;
        // Every three corners that are each an edge apart are a face.
        let mut bare: Vec<([usize; 3], V3)> = Vec::with_capacity(20);
        for (a, &at_a) in corners.iter().enumerate() {
            for (b, &at_b) in corners.iter().enumerate().skip(a.saturating_add(1)) {
                for (c, &at_c) in corners.iter().enumerate().skip(b.saturating_add(1)) {
                    if joined(at_a, at_b) && joined(at_b, at_c) && joined(at_a, at_c) {
                        bare.push(([a, b, c], at_a.plus(at_b).plus(at_c).times(1.0 / 3.0)));
                    }
                }
            }
        }
        let shares_edge = |one: &[usize; 3], other: &[usize; 3]| {
            one.iter().filter(|corner| other.contains(corner)).count() == 2
        };
        let neighbors: Vec<Vec<usize>> = bare
            .iter()
            .map(|(one, _)| {
                let others = bare.iter().enumerate();
                let next_to = others.filter(|(_, (other, _))| shares_edge(one, other));
                next_to.map(|(at, _)| at).collect()
            })
            .collect();
        // The numbers follow a path that crosses one edge at a time and visits every face.
        let mut path = vec![0];
        walk(&neighbors, &mut path);

        let mut faces: Vec<Face> = Vec::with_capacity(path.len());
        for (place, at) in path.iter().enumerate() {
            let Some(&(face_corners, center)) = bare.get(*at) else {
                continue;
            };
            let normal = center.unit();
            let framed = |corner: usize| {
                let toward = corners.get(corner).copied().unwrap_or(center);
                let up = toward.minus(center).unit();
                let right = up.cross(normal);
                (right, up, Quat::onto_axes(right, up, normal))
            };
            // The number stands with the corner up that takes the smallest turn from the face
            // before it, so one run is one tip and never a spin.
            let stands = face_corners.map(framed);
            let [first_frame, ..] = stands;
            let (right, up, facing) = match faces.last() {
                None => first_frame,
                Some(before) => {
                    let mut best = first_frame;
                    let mut least = f64::INFINITY;
                    for frame in stands {
                        let (angle, _) = before.facing.arc_to(frame.2);
                        if angle < least {
                            least = angle;
                            best = frame;
                        }
                    }
                    best
                }
            };
            faces.push(Face {
                corners: face_corners,
                center,
                normal,
                right,
                up,
                facing,
                number: u32::try_from(place).unwrap_or(0).saturating_add(1),
            });
        }
        Self { corners, faces }
    }

    /// The face that shows for `number`: its own for 1 to [`FACES`], the nearest end otherwise.
    fn face_of(&self, number: u32) -> Option<&Face> {
        let place = number.clamp(1, FACES).saturating_sub(1);
        self.faces.get(usize::try_from(place).ok()?)
    }
}

/// Grows `path` into one that visits every face of `neighbors`, each step to a face next to the
/// last, trying each face's neighbors in order. Says whether it got there.
fn walk(neighbors: &[Vec<usize>], path: &mut Vec<usize>) -> bool {
    if path.len() == neighbors.len() {
        return true;
    }
    let Some(next_to) = path.last().and_then(|last| neighbors.get(*last)) else {
        return false;
    };
    for next in next_to {
        if path.contains(next) {
            continue;
        }
        path.push(*next);
        if walk(neighbors, path) {
            return true;
        }
        path.pop();
    }
    false
}

/// The turn that shows `number` upright to the viewer. A number past the die's faces shows on
/// the nearest face it has.
#[must_use]
pub fn facing(number: u32) -> Quat {
    SOLID.face_of(number).map_or(
        Quat {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        |face| face.facing,
    )
}

/// One turn of the die from a standing start to a stop: the shortest way round, eased.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    from: Quat,
    to: Quat,
    angle: f64,
    axis: V3,
}

impl Turn {
    /// The turn from `from` to `to`.
    #[must_use]
    pub fn new(from: Quat, to: Quat) -> Self {
        let (angle, axis) = from.arc_to(to);
        Self {
            from,
            to,
            angle,
            axis,
        }
    }

    /// How the die stands `progress` of the way through, 0 to 1 by the clock. It moves on the
    /// house curve, `cubic-bezier(.2, .8, .3, 1)`, and at 1 stands exactly on its target.
    #[must_use]
    pub fn at(&self, progress: f64) -> Quat {
        if progress >= 1.0 {
            return self.to;
        }
        let eased = ease(progress.max(0.0));
        Quat::about(self.axis, self.angle * eased).after(self.from)
    }

    /// Whether the turn goes anywhere.
    #[must_use]
    pub fn moves(&self) -> bool {
        self.angle > 1e-6
    }
}

/// The house curve `cubic-bezier(.2, .8, .3, 1)` at `time`, 0 to 1.
fn ease(time: f64) -> f64 {
    const X1: f64 = 0.2;
    const Y1: f64 = 0.8;
    const X2: f64 = 0.3;
    const Y2: f64 = 1.0;
    let bezier = |a: f64, b: f64, t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    // The curve's x rises with its parameter, so the parameter for `time` is found by halving.
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for _ in 0..40 {
        let middle = f64::midpoint(low, high);
        if bezier(X1, X2, middle) < time {
            low = middle;
        } else {
            high = middle;
        }
    }
    bezier(Y1, Y2, f64::midpoint(low, high))
}

/// One face as drawn: a triangle and how strongly it is filled.
#[derive(Debug, Clone, PartialEq)]
pub struct Facet {
    /// The triangle's corners for a polygon's `points`: "x,y x,y x,y".
    pub points: String,
    /// The fill's opacity, from the light the face catches.
    pub shade: f64,
}

/// A line of the die's outline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rim {
    /// One end.
    pub from: (f64, f64),
    /// The other end.
    pub to: (f64, f64),
}

/// The number on the die's front face, laid on the face as it leans.
#[derive(Debug, Clone, PartialEq)]
pub struct Numeral {
    /// The digits.
    pub text: String,
    /// The six numbers of the SVG `matrix()` that lays text set at the origin onto the face.
    pub matrix: [f64; 6],
    /// The font size, in the matrix's own units: smaller for a longer number.
    pub size: f64,
    /// The baseline, in the same units, that centers the digits on the face.
    pub baseline: f64,
    /// Whether the number is underlined, as 6 and 9 are so one can't be read as the other.
    pub underlined: bool,
}

/// The die as it stands, ready to draw in a [`BOX`] by [`BOX`] view box.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    /// The faces turned toward the viewer.
    pub facets: Vec<Facet>,
    /// The outline: the edges with a face toward the viewer on one side only.
    pub rim: Vec<Rim>,
    /// The number, once its face leans far enough toward the viewer to be read.
    pub numeral: Option<Numeral>,
}

/// Draws the die turned by `turn`, with `number` on the face it belongs to. `None` draws a blank
/// die.
#[must_use]
pub fn draw(turn: Quat, number: Option<u32>) -> Drawing {
    let solid = &*SOLID;
    let middle = BOX / 2.0;
    let place = |point: V3| {
        let turned = turn.turned(point);
        (middle + turned.x * RADIUS, middle - turned.y * RADIUS)
    };
    let numbered = number.and_then(|number| solid.face_of(number).map(|face| face.number));
    let mut facets = Vec::new();
    // Each edge seen so far, with whether one face or two toward the viewer hold it.
    let mut edges: Vec<((usize, usize), Rim, bool)> = Vec::new();
    let mut numeral = None;
    for face in &solid.faces {
        let leaning = turn.turned(face.normal);
        if leaning.z <= FACING_MIN {
            continue;
        }
        let corner = |at: usize| solid.corners.get(at).copied().map(place);
        let [a, b, c] = face.corners;
        let (Some(at_a), Some(at_b), Some(at_c)) = (corner(a), corner(b), corner(c)) else {
            continue;
        };
        for ((one, from), (other, to)) in [
            ((a, at_a), (b, at_b)),
            ((b, at_b), (c, at_c)),
            ((c, at_c), (a, at_a)),
        ] {
            let key = (one.min(other), one.max(other));
            match edges.iter_mut().find(|(seen, _, _)| *seen == key) {
                Some((_, _, shared)) => *shared = true,
                None => edges.push((key, Rim { from, to }, false)),
            }
        }
        facets.push(Facet {
            points: format!(
                "{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
                at_a.0, at_a.1, at_b.0, at_b.1, at_c.0, at_c.1
            ),
            shade: SHADE_MIN + SHADE_SPAN * leaning.dot(light()).max(0.0),
        });
        if numbered != Some(face.number) || leaning.z < NUMBER_MIN {
            continue;
        }
        let Some(number) = number else {
            continue;
        };
        let text = number.to_string();
        let center = place(face.center);
        let right = turn.turned(face.right);
        let up = turn.turned(face.up);
        let scale = RADIUS * NUMBER_SCALE;
        let underlined = matches!(number, 6 | 9);
        numeral = Some(Numeral {
            matrix: [
                right.x * scale,
                -right.y * scale,
                -up.x * scale,
                up.y * scale,
                center.0,
                center.1,
            ],
            size: match text.len() {
                0..=2 => 10.0,
                _ => 7.0,
            },
            baseline: if underlined { 4.4 } else { 4.0 },
            underlined,
            text,
        });
    }
    let outline = edges.into_iter().filter(|(_, _, shared)| !shared);
    Drawing {
        facets,
        rim: outline.map(|(_, rim, _)| rim).collect(),
        numeral,
    }
}

/// How far `turn` has the face of `number` leaning toward the viewer: 1 when it faces them
/// squarely. For checking a turn frame by frame.
#[must_use]
pub fn leaning(turn: Quat, number: u32) -> f64 {
    SOLID
        .face_of(number)
        .map_or(0.0, |face| turn.turned(face.normal).z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_die_has_twelve_corners_and_twenty_numbered_faces() {
        assert_eq!(SOLID.corners.len(), 12);
        assert_eq!(SOLID.faces.len(), 20);
        let numbers: Vec<u32> = SOLID.faces.iter().map(|face| face.number).collect();
        assert_eq!(numbers, (1..=20).collect::<Vec<_>>());
    }

    #[test]
    fn each_number_shares_an_edge_with_the_next() {
        for pair in SOLID.faces.windows(2) {
            let shared = pair[0]
                .corners
                .iter()
                .filter(|corner| pair[1].corners.contains(corner))
                .count();
            assert_eq!(shared, 2, "{} and {}", pair[0].number, pair[1].number);
        }
    }

    #[test]
    fn a_number_faces_the_viewer_upright_at_its_own_turn() {
        for number in 1..=FACES {
            let face = SOLID.face_of(number).unwrap();
            let turn = facing(number);
            let out = turn.turned(face.normal);
            let up = turn.turned(face.up);
            assert!((out.z - 1.0).abs() < 1e-9, "{number} faces out: {out:?}");
            assert!((up.y - 1.0).abs() < 1e-9, "{number} stands up: {up:?}");
            let drawn = draw(turn, Some(number));
            let numeral = drawn.numeral.unwrap();
            assert_eq!(numeral.text, number.to_string());
            let upright = [1.1, 0.0, 0.0, 1.1, 12.0, 12.0];
            for (got, want) in numeral.matrix.iter().zip(upright) {
                assert!(
                    (got - want).abs() < 1e-9,
                    "{number} is upright, in the middle: {:?}",
                    numeral.matrix
                );
            }
        }
    }

    #[test]
    fn one_run_is_one_tip_over_an_edge_and_never_a_spin() {
        // Two faces of an icosahedron meet at about 41.8 degrees; the number may also swing
        // round to stand upright, which a third of a turn always covers.
        let tip = 41.81_f64.to_radians();
        for number in 2..=FACES {
            let turn = Turn::new(facing(number), facing(number - 1));
            assert!(turn.moves());
            assert!(
                turn.angle >= tip - 1e-3,
                "{number}: {}",
                turn.angle.to_degrees()
            );
            assert!(turn.angle < 2.2, "{number}: {}", turn.angle.to_degrees());
        }
    }

    #[test]
    fn a_turn_starts_and_stops_on_its_faces_and_only_moves_forward() {
        let turn = Turn::new(facing(3), facing(2));
        assert!(leaning(turn.at(0.0), 3) > 0.999_999);
        assert_eq!(turn.at(1.0), facing(2));
        assert_eq!(turn.at(1.5), facing(2));
        let mut before = leaning(turn.at(0.0), 2);
        for step in 1..=46 {
            let now = leaning(turn.at(f64::from(step) / 46.0), 2);
            assert!(now >= before - 1e-12, "step {step}: {now} after {before}");
            before = now;
        }
        assert!(!Turn::new(facing(4), facing(4)).moves());
    }

    #[test]
    fn the_number_shows_only_once_its_face_can_be_read_and_never_leaves_the_die() {
        let turn = Turn::new(facing(3), facing(2));
        let mut shown = 0;
        for step in 0..=46 {
            let drawn = draw(turn.at(f64::from(step) / 46.0), Some(2));
            let Some(numeral) = drawn.numeral else {
                assert_eq!(shown, 0, "step {step}: the number went away again");
                continue;
            };
            shown += 1;
            let [.., x, y] = numeral.matrix;
            let from_middle = (x - 12.0).hypot(y - 12.0);
            assert!(from_middle < RADIUS * 0.8, "step {step}: {from_middle}");
        }
        assert!(shown > 30, "the number is up for most of the turn: {shown}");
    }

    #[test]
    fn the_curve_starts_fast_and_lands_on_its_ends() {
        assert!(ease(0.0).abs() < 1e-9);
        assert!((ease(1.0) - 1.0).abs() < 1e-9);
        assert!(ease(0.25) > 0.6, "{}", ease(0.25));
        let mut before = 0.0;
        for step in 1..=100 {
            let now = ease(f64::from(step) / 100.0);
            assert!(now >= before);
            before = now;
        }
    }

    #[test]
    fn a_still_die_shows_ten_faces_and_an_outline_of_six_lines() {
        for number in [1, 7, 20] {
            let drawn = draw(facing(number), Some(number));
            assert_eq!(drawn.facets.len(), 10, "{number}");
            assert_eq!(drawn.rim.len(), 6, "{number}");
            for facet in &drawn.facets {
                assert!((0.03..=0.23).contains(&facet.shade), "{}", facet.shade);
            }
        }
        assert_eq!(draw(facing(1), None).numeral, None, "a blank die");
    }

    #[test]
    fn six_and_nine_are_underlined_and_a_number_past_twenty_sits_on_the_last_face() {
        for number in 1..=FACES {
            let numeral = draw(facing(number), Some(number)).numeral.unwrap();
            assert_eq!(numeral.underlined, number == 6 || number == 9, "{number}");
        }
        assert_eq!(facing(25), facing(20));
        assert_eq!(facing(0), facing(1));
        let many = draw(facing(100), Some(100)).numeral.unwrap();
        assert_eq!((many.text.as_str(), many.size), ("100", 7.0));
    }
}
