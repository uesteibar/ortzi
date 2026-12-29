//! The other faces without a picture that the official apps draw: the sigil, the blob and the
//! colour of an orb. They draw the first two in a box of 40, here scaled to 100.

use std::f64::consts::{FRAC_PI_2, TAU};

use super::outline::{self, Point};
use crate::view::FacePath;

const SCALE: f64 = 2.5;
const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];
/// The eyes on a dark body.
const CREAM: [u8; 3] = [232, 220, 195];
/// A body darker than this takes light eyes.
const DARK_BELOW: f64 = 110.0;

/// The eight colours of an orb: the name that can be saved, the hue that picks it, the colour on a
/// dark ground and the one on a light ground, which is ours. The first is the default.
const ORBS: [(&str, f64, &str, &str); 8] = [
    ("blue", 240.0, "#0000f2", "#0000f2"),
    ("violet", 263.0, "#6d28d9", "#6d28d9"),
    ("pink", 337.0, "#b0124f", "#b0124f"),
    ("red", 0.0, "#c40d0d", "#c40d0d"),
    ("orange", 23.0, "#a33f00", "#a33f00"),
    ("yellow", 60.0, "#f2f200", "#9e7400"),
    ("green", 150.0, "#00f279", "#007a3d"),
    ("cyan", 180.0, "#00f2f2", "#00696b"),
];

fn path(d: String, fill: &str) -> FacePath {
    FacePath {
        d,
        fill: fill.to_string(),
    }
}

fn scaled(x: f64, y: f64) -> Point {
    (x * SCALE, y * SCALE)
}

/// The red, green and blue of `#rrggbb`.
fn channels(colour: &str) -> [u8; 3] {
    let value = u32::from_str_radix(colour.trim_start_matches('#'), 16).unwrap_or(0);
    let [_, r, g, b] = value.to_be_bytes();
    [r, g, b]
}

/// `over` on `under` at `percent` of opacity: a path has no transparency of its own.
fn blend(under: [u8; 3], over: [u8; 3], percent: u32) -> String {
    let [r, g, b] = [0, 1, 2]
        .map(|i| (u32::from(under[i]) * (100 - percent) + u32::from(over[i]) * percent + 50) / 100);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The disc of an orb in the one of its colours that is nearest to `colour`, and that colour. The
/// artwork on it is a picture.
pub(super) fn orb(picked: Option<&str>, hex: Option<&str>) -> (String, Vec<FacePath>) {
    let picked = picked.map(|c| c.trim().to_ascii_lowercase());
    let named = ORBS.iter().find(|(name, _, bright, light)| {
        picked
            .as_deref()
            .is_some_and(|c| [*name, *bright, *light].contains(&c))
    });
    let (.., light) = named
        .or_else(|| {
            let hue = hex.and_then(hue)?;
            let distance = |at: f64| (hue - at).abs().min(360.0 - (hue - at).abs());
            ORBS.iter()
                .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)))
        })
        .unwrap_or(&ORBS[0]);
    let disc = outline::circle((50.0, 50.0), 50.0);
    (light.to_string(), vec![path(disc, light)])
}

/// The hue of `#rrggbb`, in degrees. A grey has none.
fn hue(colour: &str) -> Option<f64> {
    let [r, g, b] = channels(colour).map(f64::from);
    let most = r.max(g).max(b);
    let span = most - r.min(g).min(b);
    if span == 0.0 {
        return None;
    }
    let sixth = match most {
        m if m == r => ((g - b) / span + 6.0) % 6.0,
        m if m == g => (b - r) / span + 2.0,
        _ => (r - g) / span + 4.0,
    };
    Some(sixth * 60.0)
}

/// The numbers in [0, 1) that a sigil is made from (xorshift from a hash of `text`).
struct Draws(u32);

impl Draws {
    fn new(text: &str) -> Self {
        let hash = text.encode_utf16().fold(2_166_136_261_u32, |hash, unit| {
            (hash ^ u32::from(unit)).wrapping_mul(16_777_619)
        });
        Self(if hash == 0 { 88_675_123 } else { hash })
    }

    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / 4_294_967_296.0
    }

    fn below(&mut self, count: i32) -> i32 {
        (self.next() * f64::from(count)) as i32
    }
}

/// Strokes on the left half of a grid of five columns, mirrored to the right, a spine, perhaps a
/// faint diamond around them, and two eyes.
pub(super) fn sigil(name: &str, number: u32, colour: &str) -> Vec<FacePath> {
    let mut draws = Draws::new(&format!("{name}::{number}"));
    let at = |column: i32, row: i32| scaled(f64::from(6 + column * 7), f64::from(8 + row * 6));
    let mut strokes = Vec::new();
    let mut add = |from: Point, to: Point| strokes.push(outline::stroke(from, to, 2.2 * SCALE));
    for _ in 0..4 + draws.below(3) {
        let (x, y) = (draws.below(3), draws.below(5));
        let step = if draws.next() > 0.5 { 1 } else { -1 };
        let to_x = (x + step).clamp(0, 2);
        let to_y = (y + draws.below(3) - 1).clamp(0, 4);
        add(at(x, y), at(to_x, to_y));
        add(at(4 - x, y), at(4 - to_x, to_y));
        if draws.next() > 0.6 {
            add(at(to_x, to_y), at(4 - to_x, to_y));
        }
    }
    add(at(2, 0), at(2, 4));

    let mut paths = Vec::new();
    if draws.next() > 0.45 {
        let faint = blend(channels(colour), WHITE, 50);
        let corners = [(20.0, 4.0), (36.0, 20.0), (20.0, 36.0), (4.0, 20.0)];
        for (index, from) in corners.iter().enumerate() {
            let to = corners[(index + 1) % corners.len()];
            let side = outline::stroke(scaled(from.0, from.1), scaled(to.0, to.1), 1.2 * SCALE);
            paths.push(path(side, &faint));
        }
    }
    paths.extend(strokes.into_iter().map(|d| path(d, colour)));
    for x in [16.0, 24.0] {
        paths.push(path(outline::circle(scaled(x, 14.0), 2.4 * SCALE), colour));
    }
    paths
}

/// A lumpy disc with two eyes and the light in each.
pub(super) fn blob(colour: &str) -> Vec<FacePath> {
    let corners: Vec<Point> = (0..24)
        .map(|index| {
            let angle = TAU * f64::from(index) / 24.0 - FRAC_PI_2;
            let reach = 16.0 + 1.7 * (3.0 * angle).sin() + 0.7 * (5.0 * angle).cos();
            scaled(20.0 + reach * angle.cos(), 20.0 + reach * angle.sin())
        })
        .collect();
    let body = channels(colour);
    let [r, g, b] = body.map(f64::from);
    let (eye, light) = match 0.2126 * r + 0.7152 * g + 0.0722 * b < DARK_BELOW {
        true => {
            let eye = blend(body, CREAM, 95);
            let light = blend(channels(&eye), BLACK, 60);
            (eye, light)
        }
        false => {
            let eye = blend(body, BLACK, 85);
            let light = blend(channels(&eye), WHITE, 85);
            (eye, light)
        }
    };
    let mut paths = vec![path(outline::smooth(&corners), colour)];
    for x in [15.4, 24.6] {
        let (rx, ry) = (2.2 * SCALE, 2.3 * SCALE);
        let d = outline::superellipse(scaled(x, 17.2), rx, ry, 2.0, 0.0);
        paths.push(path(d, &eye));
    }
    for x in [14.8, 24.0] {
        paths.push(path(outline::circle(scaled(x, 16.5), 0.65 * SCALE), &light));
    }
    paths
}
