//! The files that he attaches: the limits, and what his message shows of them.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::OrtziError;
use crate::handle::refused;
use crate::picture::{self, Picture};
use crate::view::{Attachment, FileKind, FileRef};

/// A picture of at most this many bytes is shown: its content can be asked for.
pub(crate) const SHOWN_IMAGE_BYTES: u64 = 8 * MEGABYTE as u64;
/// The limits of a stock gateway: the files of one message, the bytes of one picture, and the
/// bytes of one message.
const MOST_FILES: usize = 10;
const LARGEST_PICTURE: usize = 25 * MEGABYTE;
const LARGEST_MESSAGE: usize = 128 * MEGABYTE;
const MEGABYTE: usize = 1024 * 1024;
pub(crate) const UNNAMED: &str = "file";
/// How much of the content says what kind of picture it is, in base64.
const HEAD: usize = 16;

const UNKNOWN_TYPE: &str = "application/octet-stream";

/// The files that the system's app may open, by their ending: documents, pictures, sound, video,
/// plain data, archives and pages. None of them runs when it is opened.
const OPENS: [(&str, &str); 67] = [
    ("pdf", "application/pdf"),
    ("doc", "application/msword"),
    (
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    ("odt", "application/vnd.oasis.opendocument.text"),
    ("rtf", "application/rtf"),
    ("pages", "application/vnd.apple.pages"),
    ("epub", "application/epub+zip"),
    ("xls", "application/vnd.ms-excel"),
    (
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    ("ods", "application/vnd.oasis.opendocument.spreadsheet"),
    ("numbers", "application/vnd.apple.numbers"),
    ("ppt", "application/vnd.ms-powerpoint"),
    (
        "pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
    ("odp", "application/vnd.oasis.opendocument.presentation"),
    ("key", "application/vnd.apple.keynote"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("bmp", "image/bmp"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("svg", "image/svg+xml"),
    ("heic", "image/heic"),
    ("heif", "image/heif"),
    ("avif", "image/avif"),
    ("mp3", "audio/mpeg"),
    ("m2a", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("aac", "audio/aac"),
    ("wav", "audio/wav"),
    ("aiff", "audio/aiff"),
    ("ogg", "audio/ogg"),
    ("oga", "audio/ogg"),
    ("opus", "audio/ogg"),
    ("flac", "audio/flac"),
    ("mp4", "video/mp4"),
    ("m4v", "video/mp4"),
    ("mov", "video/quicktime"),
    ("avi", "video/x-msvideo"),
    ("mkv", "video/x-matroska"),
    ("webm", "video/webm"),
    ("3gp", "video/3gpp"),
    ("txt", "text/plain"),
    ("log", "text/plain"),
    ("md", "text/markdown"),
    ("csv", "text/csv"),
    ("tsv", "text/tab-separated-values"),
    ("json", "application/json"),
    ("xml", "application/xml"),
    ("yaml", "application/yaml"),
    ("yml", "application/yaml"),
    ("geojson", "application/geo+json"),
    ("gpx", "application/gpx+xml"),
    ("kml", "application/vnd.google-earth.kml+xml"),
    ("kmz", "application/vnd.google-earth.kmz"),
    ("zip", "application/zip"),
    ("tar", "application/x-tar"),
    ("gz", "application/gzip"),
    ("tgz", "application/gzip"),
    ("bz2", "application/x-bzip2"),
    ("xz", "application/x-xz"),
    ("7z", "application/x-7z-compressed"),
    ("rar", "application/vnd.rar"),
    ("html", "text/html"),
    ("htm", "text/html"),
];

/// Endings that say where a path with spaces ends, of files that are only saved.
const STAYS: [&str; 35] = [
    "sh", "bash", "zsh", "command", "py", "ipynb", "js", "mjs", "ts", "tsx", "jsx", "rs", "go",
    "rb", "pl", "php", "c", "h", "cpp", "java", "kt", "swift", "css", "sql", "toml", "ini", "conf",
    "apk", "ipa", "dmg", "pkg", "exe", "bat", "ps1", "jar",
];

/// The ending of the last part of a path, as it is written. A name that only starts with a dot
/// has none.
pub(crate) fn ending(path: &str) -> Option<&str> {
    let (name, ending) = path.rsplit_once('.')?;
    let named = !name.is_empty() && !name.ends_with(['/', '\\']);
    let is_word = ending.len() <= LONGEST_ENDING
        && ending.bytes().all(|b| b.is_ascii_alphanumeric())
        && ending.bytes().any(|b| b.is_ascii_alphabetic());
    (named && is_word).then_some(ending)
}

/// Longer than this, what follows a dot is no ending.
const LONGEST_ENDING: usize = 10;

fn type_by_ending(name: &str) -> Option<&'static str> {
    let ending = ending(name)?;
    let known = OPENS
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(ending));
    known.map(|(_, mime)| *mime)
}

/// Whether the ending of a path is one that files have.
pub(crate) fn is_known(path: &str) -> bool {
    let known = |ending: &str| STAYS.iter().any(|stays| stays.eq_ignore_ascii_case(ending));
    type_by_ending(path).is_some() || ending(path).is_some_and(known)
}

pub(crate) fn type_of(name: &str) -> &'static str {
    type_by_ending(name).unwrap_or(UNKNOWN_TYPE)
}

/// Whether the system's app may open a file of this name. Every other file is only saved: it can
/// be a program.
pub(crate) fn opens(name: &str) -> bool {
    type_by_ending(name).is_some()
}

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
    head.is_some_and(|head| picture::kind(&head).is_some())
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

/// The name without the folders that it may come with, and without what could hide its ending:
/// signs that do not show or that turn the writing around.
pub(crate) fn shown_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let last: String = last.chars().filter(|c| !hides(*c)).collect();
    let last = last.trim();
    if last.is_empty() {
        UNNAMED.to_string()
    } else {
        last.to_string()
    }
}

fn hides(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}'
        )
}

/// The pictures that a chat draws, by their ending.
const SHOWS: [(&str, &str); 5] = [
    ("png", picture::PNG),
    ("jpg", picture::JPEG),
    ("jpeg", picture::JPEG),
    ("gif", picture::GIF),
    ("webp", picture::WEBP),
];

/// Whether a file of this name is drawn as a picture, if it turns out to be one.
pub(crate) fn shows(name: &str) -> bool {
    let ending = ending(name).unwrap_or_default();
    SHOWS
        .iter()
        .any(|(shows, _)| shows.eq_ignore_ascii_case(ending))
}

/// The ending of a picture of this type.
pub(crate) fn ending_of(mime_type: &str) -> Option<&'static str> {
    let found = SHOWS.iter().find(|(_, shows)| *shows == mime_type);
    found.map(|(ending, _)| *ending)
}

/// What his item shows of a file whose content is at hand, and the picture to hold for it. It
/// is a picture when its content is one, whatever it was said to be. Its `id` is given when it is
/// known where the gateway put it.
pub(crate) fn file_ref(
    name: &str,
    mime_type: &str,
    content: Vec<u8>,
) -> (FileRef, Option<Arc<Picture>>) {
    let found = picture::kind(&content);
    let kind = found.map_or(FileKind::File, |_| FileKind::Image);
    let mime_type = found.unwrap_or(mime_type).to_string();
    let size = content.len() as u64;
    let shown = found.is_some() && size <= SHOWN_IMAGE_BYTES;
    let picture = shown.then(|| Picture::read(content)).flatten();
    let name = shown_name(name);
    let file = FileRef {
        id: String::new(),
        opens: opens(&name),
        name,
        kind,
        size_bytes: Some(size),
        image: picture.as_deref().map(Picture::image_ref),
        mime_type,
        gone: None,
    };
    (file, picture)
}

/// The names of the files, for a place that has room for text only.
pub(crate) fn names(files: &[FileRef]) -> String {
    let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    names.join(", ")
}
