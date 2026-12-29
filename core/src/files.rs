//! The files that he attaches: what his message shows of them.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::OrtziError;
use crate::handle::refused;
use crate::view::{Attachment, FileKind, FileRef};

/// A picture of at most this many bytes comes with its content, as a `data:` URL.
pub(crate) const SHOWN_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
const UNNAMED: &str = "file";

pub(crate) fn kind_of(mime_type: &str) -> FileKind {
    if mime_type.starts_with("image/") {
        FileKind::Image
    } else {
        FileKind::File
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

/// What his item shows of a file whose content is at hand.
pub(crate) fn file_ref(name: &str, mime_type: &str, content: &[u8]) -> FileRef {
    let kind = kind_of(mime_type);
    let size = content.len() as u64;
    let shown = kind == FileKind::Image && size <= SHOWN_IMAGE_BYTES;
    FileRef {
        name: shown_name(name),
        mime_type: mime_type.to_string(),
        kind,
        size_bytes: Some(size),
        image: shown.then(|| format!("data:{mime_type};base64,{}", STANDARD.encode(content))),
    }
}

/// The names of the files, for a place that has room for text only.
pub(crate) fn names(files: &[FileRef]) -> String {
    let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    names.join(", ")
}
