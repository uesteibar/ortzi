//! A picture that a bot or a conversation shows. It is held once and known by what it holds: a
//! view model carries its id and size, and a shell asks for the content by the id.

use std::sync::Arc;

use ring::digest::{SHA256, digest};

use crate::view::ImageRef;

pub(crate) const PNG: &str = "image/png";
pub(crate) const JPEG: &str = "image/jpeg";
pub(crate) const GIF: &str = "image/gif";
pub(crate) const WEBP: &str = "image/webp";

pub(crate) struct Picture {
    /// The SHA-256 of `bytes` in hex, so that it never stands for other bytes.
    pub id: String,
    /// As the content says it.
    pub mime_type: &'static str,
    pub bytes: Vec<u8>,
    /// As drawn: an EXIF turn of a JPEG is applied.
    pub width: u32,
    pub height: u32,
}

/// The content is never printed, so that it reaches no log.
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("id", &self.id)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

impl Picture {
    /// `None` when the content is no picture that says its size.
    pub fn read(bytes: Vec<u8>) -> Option<Arc<Picture>> {
        let mime_type = kind(&bytes)?;
        let (width, height) = size(mime_type, &bytes)?;
        if width == 0 || height == 0 {
            return None;
        }
        let hash = digest(&SHA256, &bytes);
        let id = hash.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        Some(Arc::new(Picture {
            id,
            mime_type,
            bytes,
            width,
            height,
        }))
    }

    /// What a view model carries of it.
    pub fn image_ref(&self) -> ImageRef {
        ImageRef {
            id: self.id.clone(),
            width: self.width,
            height: self.height,
        }
    }
}

/// The type of a picture that the gateway shows a model, as its content says it.
pub(crate) fn kind(content: &[u8]) -> Option<&'static str> {
    let starts = |mark: &[u8]| content.starts_with(mark);
    if starts(b"\x89PNG\r\n\x1a\n") {
        Some(PNG)
    } else if starts(b"\xff\xd8\xff") {
        Some(JPEG)
    } else if starts(b"GIF87a") || starts(b"GIF89a") {
        Some(GIF)
    } else if starts(b"RIFF") && content.get(8..12) == Some(b"WEBP") {
        Some(WEBP)
    } else {
        None
    }
}

/// The width and the height that the head of a picture of this kind says, without decoding it.
fn size(mime_type: &str, bytes: &[u8]) -> Option<(u32, u32)> {
    match mime_type {
        PNG => png_size(bytes),
        JPEG => jpeg_size(bytes),
        GIF => Some((number(bytes, 6, 2, LE)?, number(bytes, 8, 2, LE)?)),
        WEBP => webp_size(bytes),
        _ => None,
    }
}

const BE: bool = false;
const LE: bool = true;

/// The number in the `length` bytes from `at`, at most four of them.
fn number(bytes: &[u8], at: usize, length: usize, little: bool) -> Option<u32> {
    let bytes = bytes.get(at..at.checked_add(length)?)?;
    let add = |n: u32, &b: &u8| n << 8 | u32::from(b);
    Some(if little {
        bytes.iter().rev().fold(0, add)
    } else {
        bytes.iter().fold(0, add)
    })
}

/// The first chunk is the header: the width and the height are at its start.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    if png.get(12..16) != Some(b"IHDR") {
        return None;
    }
    Some((number(png, 16, 4, BE)?, number(png, 20, 4, BE)?))
}

/// The frame says the size. Before it are the segments, each with its length, and among them
/// the EXIF block that says how a camera was held.
fn jpeg_size(jpeg: &[u8]) -> Option<(u32, u32)> {
    let mut turned = None;
    let mut at = 2;
    loop {
        if *jpeg.get(at)? != 0xff {
            return None;
        }
        let marker = *jpeg.get(at + 1)?;
        match marker {
            // A fill byte, and the markers that stand alone.
            0xff => at += 1,
            0x01 | 0xd0..=0xd8 => at += 2,
            // The end, or a scan before any frame.
            0xd9 | 0xda => return None,
            _ => {
                let length = number(jpeg, at + 2, 2, BE)? as usize;
                // Three of the markers in the range of the frames are tables.
                if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
                    let height = number(jpeg, at + 5, 2, BE)?;
                    let width = number(jpeg, at + 7, 2, BE)?;
                    return Some(match turned {
                        Some(true) => (height, width),
                        _ => (width, height),
                    });
                }
                let end = at + 2 + length;
                let body = jpeg.get(at + 4..end)?;
                if marker == 0xe1 {
                    turned = turned.or_else(|| exif_turns(body));
                }
                at = end;
            }
        }
    }
}

/// Whether the orientation of an EXIF block lays the picture on its side. `None` when the block
/// does not say one.
fn exif_turns(body: &[u8]) -> Option<bool> {
    const ORIENTATION: u32 = 0x0112;
    let tiff = body.strip_prefix(b"Exif\0\0")?;
    let little = match tiff.get(..2)? {
        b"II" => LE,
        b"MM" => BE,
        _ => return None,
    };
    let directory = number(tiff, 4, 4, little)? as usize;
    let count = number(tiff, directory, 2, little)? as usize;
    (0..count)
        .map(|entry| directory.saturating_add(2 + entry * 12))
        .find(|&entry| number(tiff, entry, 2, little) == Some(ORIENTATION))
        .and_then(|entry| number(tiff, entry.saturating_add(8), 2, little))
        // The four orientations from 5 on are a quarter turn.
        .map(|orientation| (5..=8).contains(&orientation))
}

/// The three forms of a WebP: lossy, lossless, and extended, which says the size of its canvas.
fn webp_size(webp: &[u8]) -> Option<(u32, u32)> {
    match webp.get(12..16)? {
        b"VP8 " if webp.get(23..26) == Some(&[0x9d, 0x01, 0x2a]) => {
            let side = |at| number(webp, at, 2, LE).map(|n| n & 0x3fff);
            Some((side(26)?, side(28)?))
        }
        b"VP8L" if webp.get(20) == Some(&0x2f) => {
            let bits = number(webp, 21, 4, LE)?;
            Some(((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1))
        }
        b"VP8X" => {
            let side = |at| number(webp, at, 3, LE).map(|n| n + 1);
            Some((side(24)?, side(27)?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(bytes: &[u8]) -> Option<(u32, u32)> {
        Picture::read(bytes.to_vec()).map(|p| (p.width, p.height))
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend(width.to_be_bytes());
        png.extend(height.to_be_bytes());
        png.extend([8, 2, 0, 0, 0]);
        png
    }

    fn gif(width: u16, height: u16) -> Vec<u8> {
        let mut gif = b"GIF89a".to_vec();
        gif.extend(width.to_le_bytes());
        gif.extend(height.to_le_bytes());
        gif.extend([0, 0, 0]);
        gif
    }

    fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
        let mut segment = vec![0xff, marker];
        segment.extend((body.len() as u16 + 2).to_be_bytes());
        segment.extend(body);
        segment
    }

    /// The EXIF block of a camera: a TIFF header and one tag, the orientation.
    fn exif(orientation: u16, little: bool) -> Vec<u8> {
        let short = |n: u16| {
            if little {
                n.to_le_bytes()
            } else {
                n.to_be_bytes()
            }
        };
        let long = |n: u32| {
            if little {
                n.to_le_bytes()
            } else {
                n.to_be_bytes()
            }
        };
        let mut body = b"Exif\0\0".to_vec();
        body.extend(if little { b"II" } else { b"MM" });
        body.extend(short(42));
        body.extend(long(8));
        body.extend(short(1));
        body.extend(short(0x0112));
        body.extend(short(3));
        body.extend(long(1));
        body.extend(short(orientation));
        body.extend([0, 0]);
        body.extend(long(0));
        segment(0xe1, &body)
    }

    /// The start of a JPEG: the segments before the frame, then the frame of this kind.
    fn jpeg(before: &[Vec<u8>], frame: u8, width: u16, height: u16) -> Vec<u8> {
        let mut jpeg = vec![0xff, 0xd8];
        jpeg.extend(before.concat());
        let mut body = vec![8];
        body.extend(height.to_be_bytes());
        body.extend(width.to_be_bytes());
        body.extend([1, 1, 0x11, 0]);
        jpeg.extend(segment(frame, &body));
        jpeg
    }

    fn webp(chunk: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut webp = b"RIFF".to_vec();
        webp.extend((body.len() as u32 + 12).to_le_bytes());
        webp.extend(b"WEBP");
        webp.extend(chunk);
        webp.extend((body.len() as u32).to_le_bytes());
        webp.extend(body);
        webp
    }

    fn lossy(width: u16, height: u16) -> Vec<u8> {
        let mut body = vec![0, 0, 0, 0x9d, 0x01, 0x2a];
        // The two high bits of each are a scale, not a part of the size.
        body.extend((width | 0xc000).to_le_bytes());
        body.extend((height | 0x4000).to_le_bytes());
        webp(b"VP8 ", &body)
    }

    fn lossless(width: u32, height: u32) -> Vec<u8> {
        let bits = (width - 1) | (height - 1) << 14;
        let mut body = vec![0x2f];
        body.extend(bits.to_le_bytes());
        webp(b"VP8L", &body)
    }

    fn extended(width: u32, height: u32) -> Vec<u8> {
        let mut body = vec![0x10, 0, 0, 0];
        body.extend(&(width - 1).to_le_bytes()[..3]);
        body.extend(&(height - 1).to_le_bytes()[..3]);
        webp(b"VP8X", &body)
    }

    fn examples() -> Vec<Vec<u8>> {
        let app0 = segment(0xe0, b"JFIF\0\x01\x02\0\0\x01\0\x01\0\0");
        vec![
            png(640, 480),
            gif(640, 480),
            jpeg(&[app0, exif(1, true)], 0xc0, 640, 480),
            lossy(640, 480),
            lossless(640, 480),
            extended(640, 480),
        ]
    }

    #[test]
    fn the_size_is_read_from_the_head_of_each_kind() {
        for picture in examples() {
            assert_eq!(size(&picture), Some((640, 480)), "{:02x?}", &picture[..12]);
        }
        // A progressive JPEG, after tables whose markers look like those of a frame.
        let tables = [segment(0xc4, &[0; 20]), segment(0xdb, &[0; 65])];
        assert_eq!(size(&jpeg(&tables, 0xc2, 3000, 2000)), Some((3000, 2000)));
        assert_eq!(size(&extended(20_000, 70_000)), Some((20_000, 70_000)));
        assert_eq!(size(&lossless(16_384, 1)), Some((16_384, 1)));
    }

    #[test]
    fn a_jpeg_that_its_exif_turns_has_its_sides_swapped() {
        for orientation in 1..=8 {
            let turned = orientation >= 5;
            let expected = if turned { (3000, 4000) } else { (4000, 3000) };
            for little in [true, false] {
                let photo = jpeg(&[exif(orientation, little)], 0xc0, 4000, 3000);

                assert_eq!(size(&photo), Some(expected), "{orientation} {little}");
            }
        }
    }

    #[test]
    fn a_head_that_does_not_say_a_size_is_no_picture_and_nothing_panics() {
        for picture in examples() {
            for end in 0..picture.len() {
                size(&picture[..end]);
            }
            for at in 0..picture.len() {
                for wrong in [0, 1, 0xff] {
                    let mut broken = picture.clone();
                    broken[at] = wrong;
                    size(&broken);
                }
            }
        }
        let none = [
            png(0, 480),
            png(640, 0),
            gif(0, 480),
            jpeg(&[], 0xc0, 0, 480),
            lossy(640, 0),
            b"\x89PNG\r\n\x1a\nnot really a picture".to_vec(),
            // A scan without a frame before it.
            [&[0xff, 0xd8][..], &segment(0xda, &[0; 8])].concat(),
            // A segment that says that it is shorter than its own length field.
            vec![0xff, 0xd8, 0xff, 0xe0, 0, 0, 0xff, 0xc0],
            webp(b"ALPH", &[0; 20]),
            b"a text".to_vec(),
        ];
        for bytes in none {
            assert_eq!(size(&bytes), None, "{:02x?}", &bytes[..bytes.len().min(24)]);
        }
    }

    #[test]
    fn the_id_says_the_content() {
        let id = |bytes: Vec<u8>| Picture::read(bytes).map(|p| p.id.clone());

        assert_eq!(id(png(2, 2)), id(png(2, 2)));
        assert_ne!(id(png(2, 2)), id(png(2, 3)));
        assert_eq!(id(png(2, 2)).map(|id| id.len()), Some(64));
    }
}
