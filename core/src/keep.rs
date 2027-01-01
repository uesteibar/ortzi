//! Where a shell puts the files that it gets. Their names come from outside: none of them leads to
//! another folder, hides, or takes the place of a file that is there.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Deserialize;

use crate::files::{self, ending};
use crate::handle::refused;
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

/// The file that a page names, when a message has it.
fn file(core: &OrtziCore, of: &FileOf) -> Result<FileRef, OrtziError> {
    core.file(&of.conversation_id, &of.item_id, &of.file_id)
}

#[cfg(test)]
mod tests {
    use super::*;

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
