//! Where a shell puts the files that it gets. Their names come from outside: none of them leads to
//! another folder, hides, or takes the place of a file that is there.

use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ring::rand::{SecureRandom, SystemRandom};

use serde::Deserialize;

use crate::files::{self, ending};
use crate::handle::refused;
use crate::locked::{LockedPage, WidgetTheme, locked_page};
use crate::view::WIDGET_MOST_BYTES;
use crate::{FileRef, OrtziCore, OrtziError};

const NOT_WRITTEN: &str = "It could not be written here";
const ONLY_SAVED: &str = "It can only be saved";
/// A file system takes names of 255 bytes: there is room left for a number.
const LONGEST_NAME: usize = 240;

/// The name under which a shell keeps a file that an item names.
#[uniffi::export]
pub fn name_to_keep(name: String) -> String {
    let name = files::shown_name(&name).replace(':', "-");
    let name = name.trim_start_matches(['.', ' ']);
    let (stem, dot, ending) = parted(name);
    let mut end = stem.len().min(LONGEST_NAME - dot.len() - ending.len());
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    match &stem[..end] {
        "" => format!("{}{dot}{ending}", files::UNNAMED),
        stem => format!("{stem}{dot}{ending}"),
    }
}

/// A name without its ending, the dot, and the ending.
fn parted(name: &str) -> (&str, &str, &str) {
    match ending(name) {
        Some(ending) => (&name[..name.len() - ending.len() - 1], ".", ending),
        None => (name, "", ""),
    }
}

/// Moves a file into `folder`, next to what is there: "report (1).pdf".
pub fn put(from: &Path, folder: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let name = from.file_name().unwrap_or_default().to_string_lossy();
    let (stem, dot, ending) = parted(&name);
    let mut number = 0;
    let to = loop {
        let to = match number {
            0 => folder.join(&*name),
            _ => folder.join(format!("{stem} ({number}){dot}{ending}")),
        };
        // Takes the name, so that nothing else can.
        match File::create_new(&to) {
            Ok(_) => break to,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    };
    let moved = fs::rename(from, &to).or_else(|_| {
        // Another disk.
        fs::copy(from, &to)?;
        fs::remove_file(from)
    });
    match moved {
        Ok(()) => Ok(to),
        Err(error) => {
            let _ = fs::remove_file(&to);
            Err(error)
        }
    }
}

/// A file of a message, as a page names it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileOf {
    pub conversation_id: String,
    pub item_id: String,
    pub file_id: String,
}

/// The folder of the files that were got. It is the shell's own, and nothing else is in it.
pub struct Kept {
    folder: PathBuf,
    made: AtomicU64,
}

impl Kept {
    /// What an earlier run left there goes.
    pub fn new(folder: PathBuf) -> Self {
        let _ = fs::remove_dir_all(&folder);
        Self {
            folder,
            made: AtomicU64::new(0),
        }
    }

    /// Gets a file that the system's app may open. Any other is refused before it is asked for.
    pub fn get_to_open(&self, core: &OrtziCore, of: &FileOf) -> Result<PathBuf, OrtziError> {
        if !file(core, of)?.opens {
            return Err(refused(ONLY_SAVED));
        }
        self.get(core, of)
    }

    /// Gets a file of a message into a folder of its own, and says where it is.
    pub fn get(&self, core: &OrtziCore, of: &FileOf) -> Result<PathBuf, OrtziError> {
        let file = file(core, of)?;
        let number = self.made.fetch_add(1, Ordering::Relaxed);
        let folder = self.folder.join(number.to_string());
        fs::create_dir_all(&folder).map_err(|_| refused(NOT_WRITTEN))?;
        let path = folder.join(name_to_keep(file.name));
        let of = of.clone();
        let got = core.get_file(
            of.conversation_id,
            of.item_id,
            of.file_id,
            path.to_string_lossy().into_owned(),
        );
        if got.is_err() {
            let _ = fs::remove_dir(&folder);
        }
        got.map(|()| path)
    }
}

/// The files that play in the chat. Each is got once into the shell's cache, and the page names it
/// by a token that says nothing of it. The page asks for its bytes by the token, a piece at a time.
pub struct Played {
    kept: Kept,
    /// By the file of a message. An entry and its token come with the first ask, and stay.
    got: Mutex<HashMap<(String, String, String), Arc<Got>>>,
}

struct Got {
    token: String,
    /// Held while the file is got: a second ask waits for the first.
    getting: Mutex<()>,
    /// Where it is, and its type, once it is got.
    file: Mutex<Option<(PathBuf, String)>>,
}

impl Played {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            kept: Kept::new(folder),
            got: Mutex::default(),
        }
    }

    /// Gets a file of a message, once, and gives its token: one token for one file, however
    /// many ask at once.
    pub fn get(&self, core: &OrtziCore, of: &FileOf) -> Result<String, OrtziError> {
        let key = (
            of.conversation_id.clone(),
            of.item_id.clone(),
            of.file_id.clone(),
        );
        let got = {
            let mut all = self.got.lock().expect("the played files");
            match all.get(&key) {
                Some(got) => got.clone(),
                None => {
                    let got = Arc::new(Got {
                        token: token().ok_or_else(|| refused(NOT_WRITTEN))?,
                        getting: Mutex::default(),
                        file: Mutex::default(),
                    });
                    all.insert(key, got.clone());
                    got
                }
            }
        };
        let _getting = got.getting.lock().expect("a played file");
        let here = got.file.lock().expect("a played file").clone();
        if here.is_some_and(|(path, _)| path.exists()) {
            return Ok(got.token.clone());
        }
        let mime_type = file(core, of)?.mime_type;
        let path = self.kept.get(core, of)?;
        *got.file.lock().expect("a played file") = Some((path, mime_type));
        Ok(got.token.clone())
    }

    /// Where the file of a token is, and its type.
    pub fn file(&self, token: &str) -> Option<(PathBuf, String)> {
        let all = self.got.lock().expect("the played files");
        let got = all.values().find(|got| got.token == token)?;
        got.file.lock().expect("a played file").clone()
    }
}

/// The widgets and pages of bots that run in the chat, locked. Each ask gets the file anew, and
/// the page names what it got by a token that says nothing of it.
pub struct Widgets {
    kept: Kept,
    /// The newest last. Only so many are held: a page asks for its own at once.
    pages: Mutex<VecDeque<(String, Arc<LockedPage>)>>,
}

/// What a widget is shown by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub token: String,
    /// The same for the same file: a widget is drawn again only when it changed.
    pub digest: String,
}

/// How many locked pages are held.
const MOST_PAGES: usize = 64;
const NOT_A_PAGE: &str = "It is not a page";
const TOO_LARGE: &str = "It is larger than 2 MB";

impl Widgets {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            kept: Kept::new(folder),
            pages: Mutex::default(),
        }
    }

    /// Gets the HTML file of an item anew and locks it, with the hosts that he allowed for it.
    pub fn get(
        &self,
        core: &OrtziCore,
        of: &FileOf,
        theme: WidgetTheme,
        allowed: Vec<String>,
    ) -> Result<Shown, OrtziError> {
        let file = file(core, of)?;
        if !files::is_html(&file.name) {
            return Err(refused(NOT_A_PAGE));
        }
        if file.size_bytes.is_some_and(|size| size > WIDGET_MOST_BYTES) {
            return Err(refused(TOO_LARGE));
        }
        let path = self.kept.get(core, of)?;
        let read = fs::read(&path);
        let _ = fs::remove_file(&path);
        let bytes = read.map_err(|_| refused(NOT_WRITTEN))?;
        if bytes.len() as u64 > WIDGET_MOST_BYTES {
            return Err(refused(TOO_LARGE));
        }
        let digest = ring::digest::digest(&ring::digest::SHA256, &bytes);
        let digest = digest.as_ref()[..12]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let html = String::from_utf8_lossy(&bytes).into_owned();
        let page = Arc::new(locked_page(html, theme, allowed));
        let token = token().ok_or_else(|| refused(NOT_WRITTEN))?;
        let mut pages = self.pages.lock().expect("the locked pages");
        pages.push_back((token.clone(), page));
        while pages.len() > MOST_PAGES {
            pages.pop_front();
        }
        Ok(Shown { token, digest })
    }

    /// The locked page of a token.
    pub fn page(&self, token: &str) -> Option<Arc<LockedPage>> {
        let pages = self.pages.lock().expect("the locked pages");
        let found = pages.iter().find(|(held, _)| held == token);
        found.map(|(_, page)| page.clone())
    }
}

fn token() -> Option<String> {
    let mut bytes = [0u8; 16];
    SystemRandom::new().fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The most bytes of one answer: a player asks for the next piece.
const MOST_BYTES: u64 = 1024 * 1024;

/// What a shell answers a player that asks for the bytes of a file.
#[derive(Debug, PartialEq, Eq)]
pub struct Piece {
    /// 200, 206, or 416 for a range that the file does not have.
    pub status: u16,
    /// `bytes first-last/length`, or `bytes */length` with 416.
    pub content_range: Option<String>,
    pub body: Vec<u8>,
}

/// The bytes that a `Range` header asks of a file: at most a megabyte of them. Without the header,
/// all of a small file, or the start of a large one as though the header asked for it.
pub fn piece_of(path: &Path, range: Option<&str>) -> io::Result<Piece> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let asked = match range {
        Some(range) => asked_range(range, length),
        None if length <= MOST_BYTES => {
            let mut body = Vec::with_capacity(length as usize);
            file.read_to_end(&mut body)?;
            return Ok(Piece {
                status: 200,
                content_range: None,
                body,
            });
        }
        None => Some((0, length - 1)),
    };
    let Some((first, last)) = asked else {
        return Ok(Piece {
            status: 416,
            content_range: Some(format!("bytes */{length}")),
            body: Vec::new(),
        });
    };
    let last = last.min(first + MOST_BYTES - 1);
    file.seek(SeekFrom::Start(first))?;
    let mut body = Vec::with_capacity((last - first + 1) as usize);
    file.take(last - first + 1).read_to_end(&mut body)?;
    Ok(Piece {
        status: 206,
        content_range: Some(format!("bytes {first}-{last}/{length}")),
        body,
    })
}

/// The first and the last byte that `bytes=a-b`, `bytes=a-` or `bytes=-n` asks for. Of several
/// ranges the first. `None`: the file does not have them.
fn asked_range(range: &str, length: u64) -> Option<(u64, u64)> {
    let first = range
        .trim()
        .strip_prefix("bytes=")?
        .split(',')
        .next()?
        .trim();
    let (from, to) = first.split_once('-')?;
    let (from, to) = match (from.trim(), to.trim()) {
        ("", suffix) => {
            let suffix: u64 = suffix.parse().ok()?;
            (
                length.checked_sub(suffix.min(length))?,
                length.checked_sub(1)?,
            )
        }
        (from, "") => (from.parse().ok()?, length.checked_sub(1)?),
        (from, to) => (
            from.parse().ok()?,
            to.parse::<u64>().ok()?.min(length.checked_sub(1)?),
        ),
    };
    (from <= to && from < length).then_some((from, to))
}

/// The file that a page names, when a message has it.
fn file(core: &OrtziCore, of: &FileOf) -> Result<FileRef, OrtziError> {
    core.file(&of.conversation_id, &of.item_id, &of.file_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_gets_the_range_that_it_asks_for_and_no_more_than_a_megabyte() {
        let folder = std::env::temp_dir().join(format!("ortzi-piece-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let small = folder.join("small.ogg");
        fs::write(&small, b"0123456789").unwrap();
        let piece = |range| piece_of(&small, range).unwrap();
        let seen = |piece: Piece| (piece.status, piece.content_range, piece.body);

        assert_eq!(seen(piece(None)), (200, None, b"0123456789".to_vec()));
        let range = |text: &str| Some(text.to_string());
        assert_eq!(
            seen(piece(Some("bytes=2-4"))),
            (206, range("bytes 2-4/10"), b"234".to_vec())
        );
        assert_eq!(
            seen(piece(Some("bytes=7-"))),
            (206, range("bytes 7-9/10"), b"789".to_vec())
        );
        assert_eq!(
            seen(piece(Some("bytes=-2"))),
            (206, range("bytes 8-9/10"), b"89".to_vec())
        );
        assert_eq!(
            seen(piece(Some("bytes=8-99"))),
            (206, range("bytes 8-9/10"), b"89".to_vec())
        );
        assert_eq!(
            seen(piece(Some("bytes=10-"))),
            (416, range("bytes */10"), Vec::new())
        );
        assert_eq!(piece(Some("lines=1-2")).status, 416);

        let large = folder.join("large.mp4");
        fs::write(&large, vec![7u8; 3 * MOST_BYTES as usize]).unwrap();
        let start = piece_of(&large, None).unwrap();
        assert_eq!(start.status, 206);
        assert_eq!(start.body.len() as u64, MOST_BYTES);
        let all = piece_of(&large, Some("bytes=0-")).unwrap();
        let last = MOST_BYTES - 1;
        let total = 3 * MOST_BYTES;
        assert_eq!(all.content_range, Some(format!("bytes 0-{last}/{total}")));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_name_from_outside_stays_in_its_folder_and_in_sight() {
        let long = format!("{}é.pdf", "a".repeat(400));
        let cases = [
            ("report.pdf", "report.pdf"),
            ("../../etc/passwd", "passwd"),
            ("..\\..\\run.bat", "run.bat"),
            ("/", "file"),
            ("..", "file"),
            ("", "file"),
            (".env", "env"),
            ("...hidden.pdf", "hidden.pdf"),
            (" . a.pdf", "a.pdf"),
            ("a\u{202E}fdp.command", "afdp.command"),
            ("a\n\u{200B}b.pdf", "ab.pdf"),
            ("Monday 09:41.png", "Monday 09-41.png"),
            (&long, &format!("{}.pdf", "a".repeat(236))),
        ];
        for (name, kept) in cases {
            assert_eq!(name_to_keep(name.to_string()), kept, "{name:?}");
        }
        assert!(name_to_keep("é".repeat(300)).len() <= LONGEST_NAME);
    }

    #[test]
    fn a_file_never_takes_the_place_of_another_one() {
        let folder = std::env::temp_dir().join(format!("ortzi-keep-{}", std::process::id()));
        let (got, saved) = (folder.join("got"), folder.join("saved"));
        fs::create_dir_all(&got).unwrap();
        fs::create_dir_all(&saved).unwrap();
        fs::write(saved.join("a.tar.gz"), "his").unwrap();

        let mut names = Vec::new();
        for content in ["first", "second"] {
            fs::write(got.join("a.tar.gz"), content).unwrap();
            let to = put(&got.join("a.tar.gz"), &saved).unwrap();
            assert_eq!(fs::read_to_string(&to).unwrap(), content);
            names.push(to.file_name().unwrap().to_str().unwrap().to_string());
        }

        assert_eq!(names, ["a.tar (1).gz", "a.tar (2).gz"]);
        assert_eq!(fs::read_to_string(saved.join("a.tar.gz")).unwrap(), "his");
        assert!(fs::read_dir(&got).unwrap().next().is_none());
        fs::remove_dir_all(&folder).unwrap();
    }
}
