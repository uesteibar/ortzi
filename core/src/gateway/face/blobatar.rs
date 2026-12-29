//! The soft faces that the official apps draw from a seed. The rules (the hash of the seed, the
//! names and ranges of its traits, the silhouettes and their weights, the colours) are those of
//! the library that they use, blobatar 2.7.0 (MIT, © 2026 Alain). The code is our own.

use std::f64::consts::{PI, TAU};

use super::outline::{self, Outline, Point};
use crate::view::FacePath;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Round,
    Organic,
    Boxy,
    Capsule,
    Nub,
    Cloud,
    Droplet,
    Hexagon,
    Sun,
    Triangle,
}

/// The silhouettes: their saved name, the upper edge of their share of the seeds, and how much of
/// the square their body takes.
const KINDS: [(&str, Kind, f64, f64); 10] = [
    ("round", Kind::Round, 0.22, 1.0),
    ("organic", Kind::Organic, 0.48, 0.98),
    ("boxy", Kind::Boxy, 0.6, 0.86),
    ("capsule", Kind::Capsule, 0.7, 1.02),
    ("nub", Kind::Nub, 0.79, 0.88),
    ("cloud", Kind::Cloud, 0.86, 0.78),
    ("droplet", Kind::Droplet, 0.915, 0.78),
    ("hexagon", Kind::Hexagon, 0.95, 1.05),
    ("sun", Kind::Sun, 0.98, 0.7),
    ("triangle", Kind::Triangle, 1.0, 1.15),
];

/// The lightness and the chroma of the body, by the upper edge of its share of the seeds.
const TONES: [(f64, f64, f64); 6] = [
    (0.2, 0.86, 0.085),
    (0.36, 0.9, 0.028),
    (0.62, 0.73, 0.135),
    (0.8, 0.62, 0.165),
    (0.93, 0.87, 0.16),
    (1.0, 0.34, 0.035),
];

/// The traits of a seed: each is a number in [0, 1) of its own name.
struct Traits(u32);

impl Traits {
    fn new(seed: &str) -> Self {
        let seed = seed.trim().to_lowercase();
        let length = seed.encode_utf16().count() as u32;
        Self(feed(1_779_033_703 ^ length, seed.as_bytes()))
    }

    fn at(&self, key: &str) -> f64 {
        let mut hash = feed(feed(self.0, &[0xff]), key.as_bytes());
        hash = (hash ^ (hash >> 16)).wrapping_mul(2_246_822_507);
        hash = (hash ^ (hash >> 13)).wrapping_mul(3_266_489_909);
        f64::from(hash ^ (hash >> 16)) / 4_294_967_296.0
    }

    fn num(&self, key: &str, min: f64, max: f64) -> f64 {
        min + self.at(key) * (max - min)
    }

    fn int(&self, key: &str, min: u32, max: u32) -> u32 {
        min + (self.at(key) * f64::from(max - min + 1)) as u32
    }

    fn jitter(&self, key: &str, amount: f64) -> f64 {
        (self.at(key) * 2.0 - 1.0) * amount
    }
}

fn feed(hash: u32, bytes: &[u8]) -> u32 {
    bytes.iter().fold(hash, |hash, byte| {
        (hash ^ u32::from(*byte))
            .wrapping_mul(3_432_918_353)
            .rotate_left(13)
    })
}

struct Body {
    centre: Point,
    rx: f64,
    ry: f64,
    /// How square it is.
    n: f64,
    tilt: f64,
    /// How far each corner of a lopsided body is, against `rx` and `ry`.
    radii: Vec<f64>,
}

/// The part of the body that the eyes stay inside.
struct Room {
    centre: Point,
    rx: f64,
    ry: f64,
}

/// The face of `seed`, with the silhouette `pinned` when he chose one. Returns the colour of its
/// body and its paths.
pub(super) fn draw(seed: &str, pinned: Option<&str>) -> (String, Vec<FacePath>) {
    let traits = Traits::new(seed);
    let share = traits.at("shape");
    let &(_, kind, _, core) = pinned
        .and_then(|pinned| KINDS.iter().find(|(name, ..)| *name == pinned))
        .or_else(|| KINDS.iter().find(|(_, _, upper, _)| share < *upper))
        .unwrap_or(&KINDS[0]);
    let mut body = body(&traits, core);
    match kind {
        Kind::Boxy => {
            body.n = traits.num("body.n", 3.4, 6.0);
            body.tilt = traits.num("body.rot", -20.0, 20.0);
        }
        Kind::Capsule => body.ry *= traits.num("capsule.squat", 0.55, 0.68),
        Kind::Droplet => {
            body.centre.1 += 0.22 * body.ry;
            body.n = 2.0;
        }
        _ => {}
    }

    let (skin, ink) = colours(traits.num("hue", 0.0, 360.0), traits.at("tone"));
    let mut outlines = extras(&traits, kind, &body);
    outlines.push(silhouette(&traits, kind, &body));
    let mut paths = filled(outlines, &skin);
    paths.extend(filled(eyes(&traits, &body, &room(kind, &body)), &ink));
    (skin, paths)
}

fn filled(outlines: Vec<String>, fill: &str) -> Vec<FacePath> {
    outlines
        .into_iter()
        .map(|d| FacePath {
            d,
            fill: fill.to_string(),
        })
        .collect()
}

fn body(traits: &Traits, core: f64) -> Body {
    let radius = traits.num("body.r", 31.0, 38.0) * core;
    Body {
        centre: (
            50.0 + traits.jitter("body.x", 1.5),
            50.0 + traits.jitter("body.y", 1.5),
        ),
        rx: radius,
        ry: radius * traits.num("body.ratio", 0.92, 1.08),
        n: traits.num("body.n", 1.9, 2.5),
        tilt: 0.0,
        radii: (0..traits.int("body.pts", 6, 8))
            .map(|index| 1.0 + traits.jitter(&format!("body.r{index}"), 0.16))
            .collect(),
    }
}

/// What a silhouette adds around its body.
fn extras(traits: &Traits, kind: Kind, body: &Body) -> Vec<String> {
    let (x, y) = body.centre;
    let (rx, ry) = (body.rx, body.ry);
    match kind {
        Kind::Capsule => [-1.0, 1.0]
            .iter()
            .map(|side| outline::circle((x + side * (rx - ry), y), ry))
            .collect(),
        Kind::Nub => (0..traits.int("nub.n", 1, 2))
            .map(|index| {
                let angle = traits.num(&format!("nub.a{index}"), 0.0, TAU);
                let at = (x + angle.cos() * rx * 0.88, y + angle.sin() * rx * 0.88);
                outline::circle(at, rx * traits.num(&format!("nub.r{index}"), 0.24, 0.4))
            })
            .collect(),
        Kind::Cloud => {
            let count = traits.int("cloud.n", 4, 6);
            (0..count)
                .map(|index| {
                    let angle = PI + PI * (f64::from(index) + 0.5) / f64::from(count);
                    let at = (x + angle.cos() * rx * 0.8, y + angle.sin() * rx * 0.5);
                    outline::circle(at, rx * traits.num(&format!("cloud.r{index}"), 0.44, 0.62))
                })
                .collect()
        }
        Kind::Sun => {
            let count = traits.int("sun.n", 6, 9);
            let distance = rx * traits.num("sun.dist", 1.0, 1.08);
            let radius = rx * traits.num("sun.r", 0.2, 0.26);
            let start = traits.num("sun.rot", 0.0, TAU);
            (0..count)
                .map(|index| {
                    let angle = start + TAU * f64::from(index) / f64::from(count);
                    let at = (x + angle.cos() * distance, y + angle.sin() * distance);
                    outline::circle(at, radius)
                })
                .collect()
        }
        Kind::Droplet => vec![point_of_a_drop(traits, body)],
        _ => Vec::new(),
    }
}

/// The two tangents from the tip of a drop down to its round body.
fn point_of_a_drop(traits: &Traits, body: &Body) -> String {
    let (x, y) = body.centre;
    let height = traits.num("droplet.tip", 1.4, 1.65);
    let half = body.rx * (1.0 - 1.0 / (height * height)).sqrt();
    let touch = y - body.ry / height;
    let tip = y - height * body.ry;
    // The tip is eased: the straight sides stop short of it.
    let (narrow, high) = (half * 0.14, touch + 0.86 * (tip - touch));
    let mut drop = Outline::start((x - half, touch));
    drop.line((x - narrow, high));
    drop.quad((x, tip), (x + narrow, high));
    drop.line((x + half, touch));
    drop.close()
}

fn silhouette(traits: &Traits, kind: Kind, body: &Body) -> String {
    let (x, y) = body.centre;
    let (rx, ry) = (body.rx, body.ry);
    match kind {
        Kind::Organic | Kind::Cloud => {
            let count = body.radii.len() as f64;
            let corners: Vec<Point> = body
                .radii
                .iter()
                .enumerate()
                .map(|(index, reach)| {
                    let (sin, cos) = (TAU * index as f64 / count).sin_cos();
                    (x + rx * reach * cos, y + ry * reach * sin)
                })
                .collect();
            outline::smooth(&corners)
        }
        Kind::Capsule => {
            let half = rx - ry;
            let mut middle = Outline::start((x - half, y - ry));
            middle.line((x + half, y - ry));
            middle.line((x + half, y + ry));
            middle.line((x - half, y + ry));
            middle.close()
        }
        Kind::Hexagon | Kind::Triangle => {
            let (sides, tilt) = match kind {
                Kind::Hexagon => (6, 12.0),
                _ => (3, 5.0),
            };
            let tilt = traits.num("body.rot", -tilt, tilt);
            let round = traits.num("poly.round", 0.24, 0.5);
            outline::rounded_polygon(body.centre, rx, ry, sides, round, tilt)
        }
        _ => outline::superellipse(body.centre, rx, ry, body.n, body.tilt),
    }
}

fn room(kind: Kind, body: &Body) -> Room {
    let (x, y) = body.centre;
    let (rx, ry) = (body.rx, body.ry);
    let shrunk = |by: f64| Room {
        centre: (x, y),
        rx: rx * by,
        ry: ry * by,
    };
    match kind {
        Kind::Organic | Kind::Cloud => {
            shrunk(body.radii.iter().copied().fold(f64::INFINITY, f64::min) * 0.95)
        }
        Kind::Capsule => shrunk(0.94),
        Kind::Hexagon => shrunk(0.84),
        Kind::Droplet => Room {
            centre: (x, y + ry * 0.05),
            rx: rx * 0.88,
            ry: ry * 0.88,
        },
        Kind::Triangle => Room {
            centre: (x, y + ry * 0.1),
            rx: rx * 0.54,
            ry: ry * 0.36,
        },
        _ => shrunk(1.0),
    }
}

/// Two eyes that are never quite alike, shrunk until both fit inside `room`.
fn eyes(traits: &Traits, body: &Body, room: &Room) -> Vec<String> {
    let width = traits.num("eye.rx", 0.075, 0.105) * body.rx;
    let ratio = traits.num("eye.ratio", 1.9, 3.2);
    // The second eye against the first.
    let scale = traits.num("eye.scale", 0.78, 1.24);
    let stretch = traits.num("eye.stretch", 0.85, 1.18);
    let clearance = traits.num("eye.gap", 0.1, 0.24) * body.rx;
    let wide = width * scale.max(1.0);
    let tall = width * ratio * (scale * stretch).max(1.0);
    let apart = wide + body.rx * 0.03 + clearance;
    let gaze = (
        traits.jitter("gaze.x", 0.09) * room.rx,
        traits.num("gaze.y", -0.2, 0.08) * room.ry,
    );
    let lower = traits.jitter("eye.dy", 0.04) * room.ry;
    let reach = wide.hypot(tall);
    let need = ((gaze.0.abs() + apart + reach) / room.rx)
        .hypot((gaze.1.abs() + lower.abs() + reach) / room.ry);
    let fit = if need > 0.9 { 0.9 / need } else { 1.0 };

    let (width, apart) = (width * fit, apart * fit);
    let height = width * ratio;
    let most = (clearance / tall)
        .clamp(0.0, 1.0)
        .asin()
        .to_degrees()
        .min(12.0);
    let lean = traits.num("eye.lean", -1.0, 1.0) * most;
    let other_lean = (lean + traits.jitter("eye.lean2", 3.5)).clamp(-12.0, 12.0);
    let squareness = traits.num("eye.n", 3.5, 6.0);
    let (x, y) = (room.centre.0 + gaze.0 * fit, room.centre.1 + gaze.1 * fit);
    vec![
        outline::superellipse((x - apart, y), width, height, squareness, lean),
        outline::superellipse(
            (x + apart, y + lower * fit),
            width * scale,
            height * scale * stretch,
            squareness,
            other_lean,
        ),
    ]
}

/// A colour as lightness, chroma and hue in degrees (OKLCh).
#[derive(Clone, Copy)]
struct Colour {
    l: f64,
    c: f64,
    h: f64,
}

/// The colour of the body and of the eyes: the body shows on the dark and on the light ground of
/// the library, and the eyes show on the body.
fn colours(hue: f64, tone: f64) -> (String, String) {
    let &(_, l, c) = TONES
        .iter()
        .find(|(upper, ..)| tone < *upper)
        .unwrap_or(&TONES[0]);
    let dark = Colour {
        l: 0.145,
        c: 0.0,
        h: 0.0,
    };
    let light = Colour {
        l: 0.965,
        c: 0.01,
        h: hue,
    };
    let skin = shown(Colour { l, c, h: hue }, dark, 1.5);
    let ink = match skin.l >= 0.5 {
        true => Colour {
            l: 0.17,
            c: 0.02,
            h: hue,
        },
        false => Colour {
            l: 0.97,
            c: 0.012,
            h: hue,
        },
    };
    let skin = shown(skin, light, 1.25);
    (hex(skin), hex(shown(ink, skin, 4.5)))
}

/// `colour`, made lighter or darker until its contrast with `ground` is `least`.
fn shown(colour: Colour, ground: Colour, least: f64) -> Colour {
    if contrast(colour, ground) >= least {
        return colour;
    }
    let away = if colour.l >= ground.l { 1.0 } else { -1.0 };
    for direction in [away, -away] {
        let mut probe = colour;
        for _ in 0..60 {
            probe.l = (probe.l + direction * 0.02).clamp(0.0, 1.0);
            if contrast(probe, ground) >= least {
                return probe;
            }
            if probe.l == 0.0 || probe.l == 1.0 {
                break;
            }
        }
    }
    let end = |l: f64| Colour {
        l,
        c: 0.0,
        ..colour
    };
    match contrast(end(0.0), ground) >= contrast(end(1.0), ground) {
        true => end(0.0),
        false => end(1.0),
    }
}

/// Of WCAG.
fn contrast(a: Colour, b: Colour) -> f64 {
    let luminance = |colour| {
        let [r, g, b] = linear_srgb(colour);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Linear sRGB, with less chroma where the screen cannot show the colour.
fn linear_srgb(colour: Colour) -> [f64; 3] {
    let inside = |rgb: &[f64; 3]| rgb.iter().all(|v| (-1e-4..=1.0 + 1e-4).contains(v));
    let mut rgb = oklab_to_linear(colour);
    if !inside(&rgb) {
        let (mut low, mut high) = (0.0, colour.c);
        for _ in 0..12 {
            let middle = (low + high) / 2.0;
            match inside(&oklab_to_linear(Colour {
                c: middle,
                ..colour
            })) {
                true => low = middle,
                false => high = middle,
            }
        }
        rgb = oklab_to_linear(Colour { c: low, ..colour });
    }
    rgb.map(|v| v.clamp(0.0, 1.0))
}

/// The published matrices of OKLab.
fn oklab_to_linear(colour: Colour) -> [f64; 3] {
    let (sin, cos) = colour.h.to_radians().sin_cos();
    let (a, b) = (colour.c * cos, colour.c * sin);
    let cubed = |to_a: f64, to_b: f64| (colour.l + to_a * a + to_b * b).powi(3);
    let l = cubed(0.396_337_777_4, 0.215_803_757_3);
    let m = cubed(-0.105_561_345_8, -0.063_854_172_8);
    let s = cubed(-0.089_484_177_5, -1.291_485_548);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s,
    ]
}

fn hex(colour: Colour) -> String {
    let [r, g, b] = linear_srgb(colour).map(|v| {
        let encoded = match v <= 0.003_130_8 {
            true => 12.92 * v,
            false => 1.055 * v.powf(1.0 / 2.4) - 0.055,
        };
        (encoded * 255.0).round() as u8
    });
    format!("#{r:02x}{g:02x}{b:02x}")
}
