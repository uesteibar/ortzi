//! The files that he attaches: the limits, and what his message shows of them.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::OrtziError;
use crate::handle::refused;
use crate::view::{Attachment, FileKind, FileRef};

/// A picture of at most this many bytes comes with its content, as a `data:` URL.
pub(crate) const SHOWN_IMAGE_BYTES: u64 = 8 * MEGABYTE as u64;
/// The limits of a stock gateway: the files of one message, the bytes of one picture, and the
/// bytes of one message.
const MOST_FILES: usize = 10;
const LARGEST_PICTURE: usize = 25 * MEGABYTE;
const LARGEST_MESSAGE: usize = 128 * MEGABYTE;
const MEGABYTE: usize = 1024 * 1024;
const UNNAMED: &str = "file";
/// How much of the content says what kind of picture it is, in base64.
const HEAD: usize = 16;

/// Refuses, before anything goes up, files that the gateway would not take.
pub(crate) fn check(attachments: &[Attachment]) -> Result<(), OrtziError> {
    if attachments.len() > MOST_FILES {
        return Err(refused(format!(
            "A message takes at most {MOST_FILES} files"
        )));
    }
    let mut all = 0;
    for attachment in attachments {
        let size = decoded_length(&attachment.data_base64);
        if size > LARGEST_PICTURE && starts_as_a_picture(&attachment.data_base64) {
            return Err(refused(format!(
                "{} is too large: a picture may have {} MB at most",
                shown_name(&attachment.name),
                LARGEST_PICTURE / MEGABYTE
            )));
        }
        all += size;
    }
    if all > LARGEST_MESSAGE {
        return Err(refused(format!(
            "The files are too large: one message takes {} MB at most",
            LARGEST_MESSAGE / MEGABYTE
        )));
    }
    Ok(())
}

/// How many bytes this base64 text stands for.
pub(crate) fn decoded_length(data: &str) -> usize {
    let padding = data.bytes().rev().take_while(|&b| b == b'=').count();
    (data.len() / 4 * 3).saturating_sub(padding)
}

fn starts_as_a_picture(data: &str) -> bool {
    let head = data.get(..HEAD).and_then(|head| STANDARD.decode(head).ok());
    head.is_some_and(|head| picture_type(&head).is_some())
}

/// The type of a picture that the gateway shows a model, as its content says it.
fn picture_type(content: &[u8]) -> Option<&'static str> {
    let starts = |mark: &[u8]| content.starts_with(mark);
    if starts(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if starts(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if starts(b"GIF87a") || starts(b"GIF89a") {
        Some("image/gif")
    } else if starts(b"RIFF") && content.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

/// The content of an attached file.
pub(crate) fn content(attachment: &Attachment) -> Result<Vec<u8>, OrtziError> {
    STANDARD.decode(&attachment.data_base64).map_err(|_| {
        refused(format!(
            "{} could not be read",
            shown_name(&attachment.name)
        ))
    })
}

/// The name without the folders that it may come with.
pub(crate) fn shown_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    if last.is_empty() {
        UNNAMED.to_string()
    } else {
        last.to_string()
    }
}

/// What his item shows of a file whose content is at hand. It is a picture when its content is
/// one, whatever it was said to be.
pub(crate) fn file_ref(name: &str, mime_type: &str, content: &[u8]) -> FileRef {
    let picture = picture_type(content);
    let kind = picture.map_or(FileKind::File, |_| FileKind::Image);
    let mime_type = picture.unwrap_or(mime_type).to_string();
    let size = content.len() as u64;
    let shown = picture.is_some() && size <= SHOWN_IMAGE_BYTES;
    FileRef {
        name: shown_name(name),
        kind,
        size_bytes: Some(size),
        image: shown.then(|| format!("data:{mime_type};base64,{}", STANDARD.encode(content))),
        mime_type,
    }
}

/// The names of the files, for a place that has room for text only.
pub(crate) fn names(files: &[FileRef]) -> String {
    let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    names.join(", ")
}
