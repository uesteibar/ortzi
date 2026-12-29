//! A bot's face: the one that the official apps of the gateway draw for it, as far as a [`Face`]
//! can say it. The gateway sends only what he picked, so their rules for the rest are applied here.

use serde_json::Value;

use crate::view::{Face, FaceShape};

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
/// Where the official apps keep a bot's look in its `ui_meta`.
const LOOK: &str = "hermes-bots";
/// The profile that they dress in one look of their own until he picks another.
const FIRST_PROFILE: &str = "default";
const FIRST_SHAPE: FaceShape = FaceShape::Squircle;
const FIRST_COLOR: &str = "#8b5cf6";
/// The saturation and the lightness of the colour that a name gives.
const SATURATION: f64 = 0.68;
const LIGHTNESS: f64 = 0.58;

pub(super) fn face(name: &str, ui_meta: Option<&Value>) -> Face {
    let look = ui_meta.and_then(|meta| meta.get(LOOK));
    let picked = |key: &str| look.and_then(|look| look.get(key));
    let first = name.trim() == FIRST_PROFILE;
    if first && picked("custom").and_then(Value::as_bool) != Some(true) {
        return Face {
            paths: Vec::new(),
            shape: FIRST_SHAPE,
            color: FIRST_COLOR.to_string(),
        };
    }
    let hash = name.encode_utf16().fold(0_u32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(u32::from(unit))
    });
    let shape = picked("shape")
        .and_then(Value::as_str)
        .and_then(|shape| SHAPES.iter().find(|(known, _)| *known == shape))
        .unwrap_or(&SHAPES[hash as usize % SHAPES.len()])
        .1;
    let color = picked("color")
        .and_then(Value::as_str)
        .and_then(hex)
        .unwrap_or_else(|| match first {
            true => FIRST_COLOR.to_string(),
            false => from_hsl(f64::from(hash % 360), SATURATION, LIGHTNESS),
        });
    Face {
        shape,
        color,
        paths: Vec::new(),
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
