//! The content of the pictures that messages show. It is held for a while only: a shell keeps what
//! it draws, and what it asks for again can be read from the gateway again.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::picture::Picture;

/// The bytes that are held at most: a few screens of large pictures.
pub(crate) const HELD_BYTES: usize = 32 * 1024 * 1024;

pub(crate) struct Held {
    /// Picture id → when it was last of use, and the picture.
    pictures: HashMap<String, (u64, Arc<Picture>)>,
    uses: u64,
    bytes: usize,
    pub limit: usize,
}

impl Default for Held {
    fn default() -> Self {
        Self {
            pictures: HashMap::new(),
            uses: 0,
            bytes: 0,
            limit: HELD_BYTES,
        }
    }
}

impl Held {
    /// Holds a picture. Those that nobody asked for the longest make room for it.
    pub fn put(&mut self, picture: Arc<Picture>) {
        self.uses += 1;
        let bytes = picture.bytes.len();
        let held = self
            .pictures
            .insert(picture.id.clone(), (self.uses, picture));
        if held.is_none() {
            self.bytes += bytes;
        }
        while self.bytes > self.limit && self.pictures.len() > 1 {
            let oldest = self.pictures.iter().min_by_key(|(_, (used, _))| *used);
            let Some(id) = oldest.map(|(id, _)| id.clone()) else {
                return;
            };
            self.let_go(&id);
        }
    }

    pub fn get(&mut self, id: &str) -> Option<Arc<Picture>> {
        self.uses += 1;
        let (used, picture) = self.pictures.get_mut(id)?;
        *used = self.uses;
        Some(picture.clone())
    }

    /// Lets go of every picture but these.
    pub fn keep_only(&mut self, shown: &HashSet<&str>) {
        self.pictures.retain(|id, _| shown.contains(id.as_str()));
        let held = self.pictures.values().map(|(_, p)| p.bytes.len());
        self.bytes = held.sum();
    }

    fn let_go(&mut self, id: &str) {
        if let Some((_, picture)) = self.pictures.remove(id) {
            self.bytes -= picture.bytes.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of `megabytes`, each of another content.
    fn picture(number: u8, megabytes: usize) -> Arc<Picture> {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x01".to_vec();
        png.resize(megabytes * 1024 * 1024, number);
        Picture::read(png).expect("a picture")
    }

    #[test]
    fn what_was_asked_for_lately_stays_and_the_rest_makes_room() {
        let pictures: Vec<_> = (0..9).map(|number| picture(number, 4)).collect();
        let mut held = Held::default();
        for picture in &pictures[..8] {
            held.put(picture.clone());
        }
        assert!(held.get(&pictures[0].id).is_some());

        held.put(pictures[8].clone());

        assert!(held.get(&pictures[0].id).is_some());
        assert!(held.get(&pictures[1].id).is_none());
        assert!(held.get(&pictures[8].id).is_some());
        assert_eq!(held.bytes, HELD_BYTES);
    }

    #[test]
    fn an_equal_picture_is_held_once() {
        let mut held = Held::default();
        held.put(picture(1, 4));
        held.put(picture(1, 4));
        held.put(picture(2, 1));
        assert_eq!(held.bytes, 5 * 1024 * 1024);

        held.keep_only(&[picture(2, 1).id.as_str()].into());
        assert_eq!(held.bytes, 1024 * 1024);
    }
}
