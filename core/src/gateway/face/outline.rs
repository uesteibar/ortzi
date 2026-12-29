//! Path data for the faces that the core draws: absolute `M`, `L`, `C`, `Q` and `Z`, with two
//! decimals, every outline traced clockwise on the screen.

use std::f64::consts::{FRAC_PI_2, PI};

pub(super) type Point = (f64, f64);

/// The control distance of a cubic that stands for a quarter of a circle.
const QUARTER: f64 = 0.552_284_75;

#[derive(Default)]
pub(super) struct Outline(String);

impl Outline {
    pub(super) fn start(at: Point) -> Self {
        let mut outline = Self::default();
        outline.push('M', &[at]);
        outline
    }

    pub(super) fn line(&mut self, to: Point) {
        self.push('L', &[to]);
    }

    pub(super) fn quad(&mut self, control: Point, to: Point) {
        self.push('Q', &[control, to]);
    }

    pub(super) fn cubic(&mut self, first: Point, second: Point, to: Point) {
        self.push('C', &[first, second, to]);
    }

    pub(super) fn close(mut self) -> String {
        self.0.push('Z');
        self.0
    }

    fn push(&mut self, command: char, points: &[Point]) {
        self.0.push(command);
        for (index, (x, y)) in points.iter().enumerate() {
            if index > 0 {
                self.0.push(' ');
            }
            self.0.push_str(&format!("{} {}", number(*x), number(*y)));
        }
    }
}

fn number(value: f64) -> f64 {
    let rounded = (value * 100.0).round() / 100.0;
    // Never `-0`.
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// `point` turned by `angle` radians around `centre`.
fn turned(centre: Point, point: Point, angle: f64) -> Point {
    let (sin, cos) = angle.sin_cos();
    (
        centre.0 + point.0 * cos - point.1 * sin,
        centre.1 + point.0 * sin + point.1 * cos,
    )
}

/// `|x/rx|^n + |y/ry|^n = 1` as four cubics that pass through its points at 45 degrees. `n` of 2
/// is an ellipse, and more is squarer. `tilt` is in degrees.
pub(super) fn superellipse(centre: Point, rx: f64, ry: f64, n: f64, tilt: f64) -> String {
    let k = ((8.0 * 2_f64.powf(-1.0 / n) - 4.0) / 3.0).min(1.0);
    let at = |x: f64, y: f64| turned(centre, (x * rx, y * ry), tilt.to_radians());
    let mut outline = Outline::start(at(1.0, 0.0));
    outline.cubic(at(1.0, k), at(k, 1.0), at(0.0, 1.0));
    outline.cubic(at(-k, 1.0), at(-1.0, k), at(-1.0, 0.0));
    outline.cubic(at(-1.0, -k), at(-k, -1.0), at(0.0, -1.0));
    outline.cubic(at(k, -1.0), at(1.0, -k), at(1.0, 0.0));
    outline.close()
}

pub(super) fn circle(centre: Point, radius: f64) -> String {
    superellipse(centre, radius, radius, 2.0, 0.0)
}

/// A closed smooth curve through `points`, in their order (Catmull-Rom).
pub(super) fn smooth(points: &[Point]) -> String {
    let count = points.len();
    let at = |index: usize| points[index % count];
    let mut outline = Outline::start(at(0));
    for index in 0..count {
        let (before, from) = (at(index + count - 1), at(index));
        let (to, after) = (at(index + 1), at(index + 2));
        outline.cubic(
            (
                from.0 + (to.0 - before.0) / 6.0,
                from.1 + (to.1 - before.1) / 6.0,
            ),
            (
                to.0 - (after.0 - from.0) / 6.0,
                to.1 - (after.1 - from.1) / 6.0,
            ),
            to,
        );
    }
    outline.close()
}

/// A regular polygon with a corner at the top before `tilt` degrees. Each corner is a curve that
/// takes `round` of an edge, half from each side.
pub(super) fn rounded_polygon(
    centre: Point,
    rx: f64,
    ry: f64,
    sides: usize,
    round: f64,
    tilt: f64,
) -> String {
    let cut = (round / 2.0).clamp(0.0, 0.5);
    let corner = |index: usize| {
        let turn = 2.0 * PI * (index % sides) as f64 / sides as f64;
        let (sin, cos) = (tilt.to_radians() - FRAC_PI_2 + turn).sin_cos();
        (centre.0 + rx * cos, centre.1 + ry * sin)
    };
    // The point where the edge from `from` towards `to` leaves its corner.
    let leaving = |from: usize, to: usize| {
        let (a, b) = (corner(from), corner(to));
        (a.0 + (b.0 - a.0) * cut, a.1 + (b.1 - a.1) * cut)
    };
    let mut outline = Outline::start(leaving(0, sides - 1));
    for index in 0..sides {
        outline.quad(corner(index), leaving(index, index + 1));
        if cut < 0.5 {
            outline.line(leaving(index + 1, index));
        }
    }
    outline.close()
}

/// The outline of a straight stroke from `from` to `to`, `width` wide, with round ends.
pub(super) fn stroke(from: Point, to: Point, width: f64) -> String {
    let radius = width / 2.0;
    let heading = (to.1 - from.1).atan2(to.0 - from.0);
    let on = |centre: Point, angle: f64, along: f64| {
        let (x, y) = turned((0.0, 0.0), (radius, along * radius), angle);
        (centre.0 + x, centre.1 + y)
    };
    // Half a circle around `centre`, as two quarters from `start`.
    let cap = |outline: &mut Outline, centre: Point, start: f64| {
        for quarter in 0..2 {
            let a = start + f64::from(quarter) * FRAC_PI_2;
            let b = a + FRAC_PI_2;
            outline.cubic(
                on(centre, a, QUARTER),
                on(centre, b, -QUARTER),
                on(centre, b, 0.0),
            );
        }
    };
    let left = heading - FRAC_PI_2;
    let mut outline = Outline::start(on(from, left, 0.0));
    outline.line(on(to, left, 0.0));
    cap(&mut outline, to, left);
    outline.line(on(from, left + PI, 0.0));
    cap(&mut outline, from, left + PI);
    outline.close()
}
