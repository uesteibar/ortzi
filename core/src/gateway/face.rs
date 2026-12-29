//! A bot's name and face: the ones that the official apps of the gateway show for it. The gateway
//! sends only what he picked, so their rules for the rest are applied here. A face that is not one
//! of the flat shapes comes as paths. A picture that he uploaded comes apart (`pictures`), and
//! wins.

mod blobatar;
mod marks;
mod outline;

use serde_json::Value;

use crate::view::{Face, FacePath, FaceShape};

/// The names that the official apps save, in their order: a bot's name picks one by position.
const SHAPES: [(&str, FaceShape); 7] = [
    ("circle", FaceShape::Circle),
    ("squircle", FaceShape::Squircle),
    ("pill", FaceShape::Pill),
    ("triangle", FaceShape::Triangle),
    ("hexagon", FaceShape::Hexagon),
    ("cloud", FaceShape::Cloud),
    ("drop", FaceShape::Drop),
];
/// Outlines of older versions that a bot can still have, and the flat shape nearest to each. A
/// name that is in neither list is drawn as a circle, as the official apps do.
const OLD_SHAPES: [(&str, FaceShape); 9] = [
    ("tetrahedron", FaceShape::Triangle),
    ("wedge", FaceShape::Triangle),
    ("hex", FaceShape::Hexagon),
    ("icosahedron", FaceShape::Hexagon),
    ("dodecahedron", FaceShape::Hexagon),
    ("cube", FaceShape::Squircle),
    ("octahedron", FaceShape::Squircle),
    ("teardrop", FaceShape::Drop),
    ("pebble", FaceShape::Circle),
];
/// Where the official apps keep a bot's look and its title in its `ui_meta`.
pub(super) const LOOK: &str = "hermes-bots";
const TITLE: &str = "title";
/// The profile that they dress in one look of their own until he picks another, and what they
/// call it until he names it.
const FIRST_PROFILE: &str = "default";
const FIRST_NAME: &str = "Hermes";
const FIRST_SHAPE: FaceShape = FaceShape::Squircle;
const FIRST_COLOR: &str = "#8b5cf6";
/// The saturation and the lightness of the colour that a name gives.
const SATURATION: f64 = 0.68;
const LIGHTNESS: f64 = 0.58;

/// What the official apps call a bot, in their order (their list of bots, and how the gateway signs
/// a message of one bot to another): the title of the bot, else the display name of its profile,
/// else a name made from the profile's. Gateway 1.1.2 gives the first profile the machine's name
/// as its display name when it has neither.
pub(super) fn name(profile: &str, display_name: Option<&str>, ui_meta: Option<&Value>) -> String {
    let title = ui_meta.and_then(|meta| meta.get(LOOK)?.get(TITLE)?.as_str());
    let mut own = [title, display_name].into_iter().flatten().map(str::trim);
    match own.find(|name| !name.is_empty()) {
        Some(name) => name.to_string(),
        None if profile == FIRST_PROFILE => FIRST_NAME.to_string(),
        None => title_case(profile),
    }
}

/// `data-lab` reads "Data Lab".
fn title_case(profile: &str) -> String {
    let words = profile.split(['-', '_']).filter(|word| !word.is_empty());
    let capitalized = words.map(|word| {
        let mut letters = word.chars();
        let first = letters.next().map(|letter| letter.to_ascii_uppercase());
        first.into_iter().chain(letters).collect::<String>()
    });
    capitalized.collect::<Vec<_>>().join(" ")
}

pub(super) fn face(name: &str, ui_meta: Option<&Value>) -> Face {
    let look = ui_meta.and_then(|meta| meta.get(LOOK));
    let picked = |key: &str| look.and_then(|look| look.get(key));
    let first = name.trim() == FIRST_PROFILE;
    if first && picked("custom").and_then(Value::as_bool) != Some(true) {
        return Face {
            paths: Vec::new(),
            image: None,
            shape: FIRST_SHAPE,
            color: FIRST_COLOR.to_string(),
        };
    }
    let hash = name.encode_utf16().fold(0_u32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(u32::from(unit))
    });
    let saved = picked("shape")
        .and_then(Value::as_str)
        .filter(|shape| !shape.is_empty());
    let picked_color = picked("color").and_then(Value::as_str);
    let color = picked_color.and_then(hex).unwrap_or_else(|| match first {
        true => FIRST_COLOR.to_string(),
        false => from_hsl(f64::from(hash % 360), SATURATION, LIGHTNESS),
    });
    let drawn = saved.and_then(|shape| {
        // An orb with no colour of its own takes the name's, and the first profile the default.
        let orb_color = match picked_color {
            Some(picked) => hex(picked),
            None => (!first).then(|| color.clone()),
        };
        drawn(shape, name, &color, picked_color, orb_color.as_deref())
    });
    if let Some((color, paths)) = drawn {
        return Face {
            shape: FaceShape::Circle,
            color,
            paths,
            image: None,
        };
    }
    let shape = match saved {
        Some(saved) => SHAPES
            .iter()
            .chain(&OLD_SHAPES)
            .find(|(known, _)| *known == saved)
            .map_or(FaceShape::Circle, |(_, shape)| *shape),
        None => SHAPES[hash as usize % SHAPES.len()].1,
    };
    Face {
        shape,
        color,
        paths: Vec::new(),
        image: None,
    }
}

/// The colour and the paths of a `shape` that is not a flat one.
fn drawn(
    shape: &str,
    name: &str,
    color: &str,
    picked_color: Option<&str>,
    orb_color: Option<&str>,
) -> Option<(String, Vec<FacePath>)> {
    let mut parts = shape.split(':');
    match parts.next()? {
        // `blobatar[:seed[:silhouette]]`, where no seed means the name.
        "blobatar" => {
            let seed = parts.next().filter(|seed| !seed.is_empty());
            Some(blobatar::draw(seed.unwrap_or(name), parts.next()))
        }
        // `orb:<artwork>[:inv]`
        "orb" => Some(marks::orb(picked_color, orb_color)),
        "blob" => Some((color.to_string(), marks::blob(color))),
        sigil => {
            let number = sigil.strip_prefix("sigil-")?.parse().unwrap_or(0);
            Some((color.to_string(), marks::sigil(name, number, color)))
        }
    }
}

/// `#rrggbb` of a colour as the official apps save one: that, or `hsl(h s% l%)`.
fn hex(color: &str) -> Option<String> {
    if let Some(digits) = color.strip_prefix('#') {
        let six = digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit());
        return six.then(|| color.to_ascii_lowercase());
    }
    let parts = color.strip_prefix("hsl(")?.strip_suffix(')')?;
    let mut parts = parts
        .split_whitespace()
        .map(|part| part.trim_end_matches('%').parse::<f64>().ok());
    let (hue, saturation, lightness) = (parts.next()??, parts.next()??, parts.next()??);
    Some(from_hsl(hue, saturation / 100.0, lightness / 100.0))
}

fn from_hsl(hue: f64, saturation: f64, lightness: f64) -> String {
    let chroma = saturation * lightness.min(1.0 - lightness);
    let channel = |offset: f64| {
        let k = (offset + hue / 30.0) % 12.0;
        let value = lightness - chroma * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (value * 255.0).round() as u8
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(0.0),
        channel(8.0),
        channel(4.0)
    )
}
