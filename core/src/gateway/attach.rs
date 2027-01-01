//! The files of a message on a gateway (Hermes 1.0.5 and 1.1.2): how the message that is sent
//! refers to them, and how a stored one is read back into his words and his files.
//!
//! A picture is uploaded to the image cache of the bot and goes in the `attachments` of the
//! message. Any other file is staged for the session and goes as a `@file:` reference, on lines of
//! their own before his words. The stored message names each by its path.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use super::words::{whole_reference, whole_value, without_added};
use crate::OrtziError;
use crate::backend::{Attached, Carried};
use crate::files::{self, SHOWN_IMAGE_BYTES};
use crate::picture::Picture;
use crate::view::{Attachment, FileKind, FileRef};

pub(super) const IMAGE_UPLOAD_PATH: &str = "api/chat/image-upload";
pub(super) const READ_PATH: &str = "api/fs/read-data-url";

const FILE_MARK: &str = "@file:";
const IMAGE_MARK: &str = "@image:";
const IMAGE_HINT: &str = "[Image attached at: ";
const SCREENSHOT: &str = "[screenshot]";
/// What the gateway writes for him when a message is pictures only.
const CAPTIONS: [&str; 2] = [
    "What do you see in this image?",
    "What's in this attachment?",
];
/// What the gateway puts before the name of an uploaded picture: `dashboard_<day>_<time>_<hex>_`.
const UPLOADED: &str = "dashboard_";
const UPLOADED_PARTS: [usize; 3] = [8, 6, 8];
const UNKNOWN_TYPE: &str = "application/octet-stream";
const TYPES: [(&str, &str); 14] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("heic", "image/heic"),
    ("svg", "image/svg+xml"),
    ("pdf", "application/pdf"),
    ("txt", "text/plain"),
    ("md", "text/markdown"),
    ("csv", "text/csv"),
    ("html", "text/html"),
    ("json", "application/json"),
    ("zip", "application/zip"),
];

/// A file on its way to the gateway.
pub(super) struct Upload {
    pub data_url: String,
    /// As his item shows it.
    pub shown: FileRef,
    /// The content, when it is shown as a picture.
    pub picture: Option<Arc<Picture>>,
}

/// The files of a message as they go up: the pictures first, which is the order in which a stored
/// message gives them back.
pub(super) fn uploads(attachments: Vec<Attachment>) -> Result<Vec<Upload>, OrtziError> {
    let mut uploads = attachments
        .iter()
        .map(|attachment| {
            let content = files::content(attachment)?;
            let data = STANDARD.encode(&content);
            let (shown, picture) =
                files::file_ref(&attachment.name, &attachment.mime_type, content);
            let data_url = format!("data:{};base64,{data}", shown.mime_type);
            Ok(Upload {
                data_url,
                shown,
                picture,
            })
        })
        .collect::<Result<Vec<_>, OrtziError>>()?;
    uploads.sort_by_key(|upload| upload.shown.kind != FileKind::Image);
    Ok(uploads)
}

/// The text of the message that goes to the gateway: the references to his files, then his words,
/// as the official apps compose it.
pub(super) fn composed(references: &[String], text: &str) -> String {
    let references = references.join("\n");
    match (references.is_empty(), text.is_empty()) {
        (true, _) => text.to_string(),
        (false, true) => references,
        (false, false) => format!("{references}\n\n{text}"),
    }
}

/// A file that a stored message names.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Named {
    pub path: String,
    pub picture: bool,
}

impl Named {
    pub fn key(&self) -> &str {
        key(&self.path, self.picture)
    }

    /// What can be shown of it from its path alone.
    pub fn file_ref(&self) -> FileRef {
        let name = name_of(&self.path);
        let kind = if self.picture {
            FileKind::Image
        } else {
            FileKind::File
        };
        FileRef {
            mime_type: type_of(&name).to_string(),
            name,
            kind,
            size_bytes: None,
            image: None,
        }
    }
}

/// What a file is known by. The gateway may move a picture to another folder, and its name is one
/// of its own.
pub(super) fn key(path: &str, picture: bool) -> &str {
    if picture { base_of(path) } else { path }
}

/// The path that a reference to a staged file names.
pub(super) fn referred(reference: &str) -> Option<&str> {
    whole_reference(reference, FILE_MARK)
}

/// A message of his apart: what he typed, and the files that it names.
pub(super) fn parts(stored: &str) -> (String, Vec<Named>) {
    let (body, pictures) = trailing_pictures(stored);
    let body = without_added(body);
    let (references, typed) = leading_references(&body);
    let mut files = pictures;
    let mut typed = typed.trim_start_matches('\n');
    files.extend(references.iter().filter_map(|line| {
        let path = referred(line)?.to_string();
        Some(Named {
            path,
            picture: false,
        })
    }));
    if files.iter().any(|file| file.picture) && CAPTIONS.contains(&typed.trim()) {
        typed = "";
    }
    if files.is_empty() {
        (stored.to_string(), files)
    } else {
        (typed.to_string(), files)
    }
}

/// A message that another client queued: its words apart from the references to its files,
/// which an edit of it keeps. The gateway does not list its pictures.
pub(super) fn of_another_client(text: &str) -> (String, Attached) {
    let (references, typed) = leading_references(text);
    let paths = references.iter().filter_map(|line| referred(line));
    let files = paths
        .map(|path| {
            let path = path.to_string();
            let named = Named {
                path,
                picture: false,
            };
            named.file_ref()
        })
        .collect();
    let carried = Carried {
        pictures: Vec::new(),
        references: references.iter().map(|r| r.to_string()).collect(),
    };
    let attached = Attached {
        files,
        carried,
        ..Attached::default()
    };
    (typed.to_string(), attached)
}

/// The preview that the gateway lists for a session, without the paths of files. It is the
/// start of a message with its lines run together, and may be cut anywhere.
pub(super) fn listed(preview: &str) -> &str {
    let marks = [IMAGE_HINT, IMAGE_MARK];
    let pictures = marks.iter().filter_map(|mark| preview.find(mark)).min();
    let mut text = preview[..pictures.unwrap_or(preview.len())].trim();
    while let Some(value) = text.strip_prefix(FILE_MARK) {
        let end = whole_value(value).unwrap_or(value.len());
        text = value[end..].trim_start();
    }
    if pictures.is_some() && CAPTIONS.contains(&text) {
        ""
    } else {
        text
    }
}

/// The lines at the end that say where his pictures are, taken off.
fn trailing_pictures(stored: &str) -> (&str, Vec<Named>) {
    let mut pictures = Vec::new();
    let mut body = stored.trim_end();
    let mut rest = body;
    while !rest.is_empty() {
        let (head, line) = rest.rsplit_once('\n').unwrap_or(("", rest));
        if line != SCREENSHOT {
            let hinted = line
                .strip_prefix(IMAGE_HINT)
                .and_then(|path| path.strip_suffix(']'));
            let Some(path) = hinted.or_else(|| whole_reference(line, IMAGE_MARK)) else {
                break;
            };
            pictures.push(Named {
                path: path.to_string(),
                picture: true,
            });
            body = head.trim_end();
        }
        rest = head.trim_end();
    }
    pictures.reverse();
    (body, pictures)
}

/// The references that stand on lines of their own before his words, and the words. A reference
/// that his sentence follows at once is part of what he typed.
fn leading_references(text: &str) -> (Vec<&str>, &str) {
    let mut references = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (line, after) = rest.split_once('\n').unwrap_or((rest, ""));
        if referred(line).is_none() {
            break;
        }
        references.push(line);
        rest = after;
    }
    let apart = rest.is_empty() || rest.starts_with('\n');
    if apart {
        (references, rest.trim_start_matches('\n'))
    } else {
        (Vec::new(), text)
    }
}

fn base_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The name that he gave the file, as far as the path tells it.
fn name_of(path: &str) -> String {
    let base = base_of(path);
    let uploaded = base.strip_prefix(UPLOADED).and_then(|rest| {
        UPLOADED_PARTS.iter().try_fold(rest, |rest, &length| {
            let (part, rest) = rest.split_once('_')?;
            (part.len() == length && part.bytes().all(|b| b.is_ascii_hexdigit())).then_some(rest)
        })
    });
    files::shown_name(uploaded.unwrap_or(base))
}

fn type_of(name: &str) -> &'static str {
    let extension = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    let known = TYPES
        .iter()
        .find(|(known, _)| Some(*known) == extension.as_deref());
    known.map_or(UNKNOWN_TYPE, |(_, mime)| mime)
}

/// The picture that the gateway served, if it is one that a message can show.
pub(super) fn shown_picture(data_url: &str) -> Option<Arc<Picture>> {
    let (head, data) = data_url.split_once(',')?;
    if !head.starts_with("data:image/") {
        return None;
    }
    // Asked before it is decoded, so that a large one takes no memory.
    if files::decoded_length(data) as u64 > SHOWN_IMAGE_BYTES {
        return None;
    }
    Picture::read(STANDARD.decode(data).ok()?)
}

#[cfg(test)]
mod tests {
    use super::listed;

    /// The gateway lists a session by its first message, on one line and cut short.
    #[test]
    fn a_listed_line_keeps_what_he_typed_and_not_where_his_files_are() {
        for (preview, typed) in [
            ("@file:`/c/the notes.md`  Read this.", "Read this."),
            ("@file:/c/a.txt @file:/c/b.txt  Both.", "Both."),
            ("And this. @image:/c/images/dashboard_2026...", "And this."),
            ("Look.  [Image attached at: /c/documents/nati...", "Look."),
            (
                "What do you see in this image?  [Image attached at: /c...",
                "",
            ),
            ("No files @ all.", "No files @ all."),
        ] {
            assert_eq!(listed(preview), typed, "{preview}");
        }
    }
}
