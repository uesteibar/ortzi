//! The files that he attaches: the limits, and what his message shows of them.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::OrtziError;
use crate::handle::refused;
use crate::picture::{self, Picture};
use crate::view::{Attachment, FileKind, FileRef, FileSize, Fitting};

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
const OPENS: [(&str, &str); 68] = [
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
    ("wmv", "video/x-ms-wmv"),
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

/// Whether a file is a page of HTML, which runs in the chat.
pub(crate) fn is_html(path: &str) -> bool {
    ending(path).is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
}

pub(crate) fn type_of(name: &str) -> &'static str {
    type_by_ending(name).unwrap_or(UNKNOWN_TYPE)
}

/// Whether the system's app may open a file of this name. Every other file is only saved: it can
/// be a program.
pub(crate) fn opens(name: &str) -> bool {
    type_by_ending(name).is_some()
}

/// How many files one message takes.
#[uniffi::export]
pub fn most_files() -> u32 {
    MOST_FILES as u32
}

/// Refuses more files than one message takes.
pub(crate) fn fit(count: usize) -> Result<(), OrtziError> {
    if count > MOST_FILES {
        return Err(refused(too_many()));
    }
    Ok(())
}

/// Refuses, before anything goes up, files that the gateway would not take.
pub(crate) fn check(attachments: &[Attachment]) -> Result<(), OrtziError> {
    fit(attachments.len())?;
    let mut all = 0;
    for attachment in attachments {
        let size = decoded_length(&attachment.data_base64);
        let picture = starts_as_a_picture(&attachment.data_base64);
        if let Some(words) = over(&attachment.name, picture, size, all) {
            return Err(refused(words));
        }
        all += size;
    }
    Ok(())
}

/// What a composer takes of the files that he adds to those it holds, and why it leaves the
/// others. A picture counts as it will be sent.
#[uniffi::export]
pub fn fit_files(held: Vec<FileSize>, added: Vec<FileSize>) -> Fitting {
    let size = |file: &FileSize| usize::try_from(file.size_bytes).unwrap_or(usize::MAX);
    let mut count = held.len();
    let mut all = held.iter().map(size).fold(0, usize::saturating_add);
    let mut refusal = None;
    let taken = added.iter().map(|file| {
        let picture = SHOWS.iter().any(|(_, mime)| *mime == file.mime_type);
        let words = match count < MOST_FILES {
            true => over(&file.name, picture, size(file), all),
            false => Some(too_many()),
        };
        let taken = words.is_none();
        if taken {
            count += 1;
            all += size(file);
        }
        refusal = refusal.take().or(words);
        taken
    });
    let taken = taken.collect();
    Fitting { taken, refusal }
}

fn too_many() -> String {
    format!("A message takes at most {MOST_FILES} files")
}

/// Why a file of `size` bytes cannot join a message that holds `all` bytes.
fn over(name: &str, picture: bool, size: usize, all: usize) -> Option<String> {
    if picture && size > LARGEST_PICTURE {
        let limit = LARGEST_PICTURE / MEGABYTE;
        return Some(format!("{} is larger than {limit} MB", shown_name(name)));
    }
    let limit = LARGEST_MESSAGE / MEGABYTE;
    (all.saturating_add(size) > LARGEST_MESSAGE)
        .then(|| format!("A message takes at most {limit} MB"))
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
