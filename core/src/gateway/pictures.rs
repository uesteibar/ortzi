//! The avatar pictures of the bots. The gateway stores one per profile and says in the list that
//! it has it; it is fetched apart, so that the roster never waits, and kept while the core lives.
//! Apps before that kept the picture with the look, in the list itself.

use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use super::face::LOOK;
use super::wire::Profile;
use crate::picture::Picture;

/// The largest picture that is taken.
const MOST_BYTES: usize = 512 * 1024;
/// The kinds that are taken: how their data URL starts, and how their bytes do.
const KINDS: [(&str, &[u8]); 3] = [
    (PNG_URL, b"\x89PNG\r\n\x1a\n"),
    ("data:image/jpeg;base64,", b"\xff\xd8\xff"),
    ("data:image/webp;base64,", b"RIFF"),
];
const PNG_URL: &str = "data:image/png;base64,";
/// The official desktop stores a PNG copy of a face that it drew, at this width and height, for
/// its own notices. It is not a picture of his, and it goes stale when the face changes.
const FACE_COPY_EDGE: u32 = 160;

enum Slot {
    Asked,
    /// The call failed: a new connection may ask again.
    Failed,
    /// What is stored, or `None` when that is nothing that can be used.
    Answered(Option<Arc<Picture>>),
}

#[derive(Default)]
pub(super) struct Pictures(HashMap<String, Slot>);

impl Pictures {
    /// The picture of a bot, if it is known by now.
    pub fn of(&self, profile: &Profile) -> Option<Arc<Picture>> {
        if let Some(inline) = inline(profile) {
            return Some(inline);
        }
        match self.0.get(&profile.name) {
            Some(Slot::Answered(picture)) if profile.has_avatar => picture.clone(),
            _ => None,
        }
    }

    /// Whether the gateway stores a picture of a bot that is not in yet.
    pub fn pending(&self, profile: &Profile) -> bool {
        let answered = matches!(self.0.get(&profile.name), Some(Slot::Answered(_)));
        profile.has_avatar && !answered
    }

    /// The bots whose stored picture is to be fetched now. Each is given once. The picture of a
    /// bot that is not listed with one any more is let go.
    pub fn wanted(&mut self, profiles: &[Profile]) -> Vec<String> {
        self.0.retain(|name, _| {
            profiles
                .iter()
                .any(|profile| profile.has_avatar && profile.name == *name)
        });
        let mut wanted = Vec::new();
        for profile in profiles {
            if profile.has_avatar
                && inline(profile).is_none()
                && !self.0.contains_key(&profile.name)
            {
                self.0.insert(profile.name.clone(), Slot::Asked);
                wanted.push(profile.name.clone());
            }
        }
        wanted
    }

    /// Takes what the gateway stores for a bot, and returns the picture if it can be used.
    pub fn answered(&mut self, bot: &str, stored: Option<String>) -> Option<Arc<Picture>> {
        let picture = stored.and_then(|url| usable(&url));
        self.0
            .insert(bot.to_string(), Slot::Answered(picture.clone()));
        picture
    }

    pub fn failed(&mut self, bot: &str) {
        self.0.insert(bot.to_string(), Slot::Failed);
    }

    /// Lets the failed ones be fetched again.
    pub fn retry(&mut self) {
        self.0.retain(|_, slot| !matches!(slot, Slot::Failed));
    }
}

/// The picture in the look itself.
fn inline(profile: &Profile) -> Option<Arc<Picture>> {
    let look = profile.ui_meta.as_ref()?.get(LOOK)?;
    // He went back to a drawn face, and the stored picture is gone.
    let drawn = look.get("imageKind").and_then(Value::as_str) == Some("shape");
    if drawn && !profile.has_avatar {
        return None;
    }
    usable(look.get("image")?.as_str()?)
}

/// The picture of a data URL of a png, jpeg or webp that is small enough, and is not a copy of a
/// drawn face.
fn usable(url: &str) -> Option<Arc<Picture>> {
    let (data, magic) = KINDS
        .iter()
        .find_map(|(start, magic)| Some((url.strip_prefix(start)?, magic)))?;
    // Base64 takes four characters for three bytes: more cannot be small enough.
    if data.len() > MOST_BYTES.div_ceil(3) * 4 {
        return None;
    }
    let bytes = STANDARD.decode(data).ok()?;
    let taken = bytes.len() <= MOST_BYTES
        && bytes.starts_with(magic)
        && !(url.starts_with(PNG_URL) && is_face_copy(&bytes));
    taken.then(|| Picture::read(bytes)).flatten()
}

/// The width and the height of a PNG follow its signature and the header of its first chunk.
fn is_face_copy(png: &[u8]) -> bool {
    let edge = FACE_COPY_EDGE.to_be_bytes();
    png.get(16..20) == Some(&edge[..]) && png.get(20..24) == Some(&edge[..])
}
