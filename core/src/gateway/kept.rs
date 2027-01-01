//! The last roster of the gateway, kept on the device so that the next start shows it at once.
//! It holds what the list of bots needs and no more: no message, request, status, task, folder,
//! quota, model or credential, and of the address only what tells one gateway from another.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::session;
use crate::picture::Picture;
use crate::project;
use crate::state::{Bot, Conv, Project, World};
use crate::view::{ConversationKind, Effort, Face, Queue};

const FILE: &str = "roster.json";
/// What is written before it takes the place of the file.
const PART: &str = "roster.json.part";
/// The shape of the file. A file of another one is no file.
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
pub(super) struct Roster {
    version: u32,
    /// The gateway and user that it is of.
    of: String,
    bots: Vec<KeptBot>,
    projects: Vec<KeptProject>,
    convs: Vec<KeptConv>,
}

#[derive(Serialize, Deserialize)]
struct KeptBot {
    id: String,
    name: String,
    face: Face,
    /// What `face.image` names.
    #[serde(serialize_with = "encoded", deserialize_with = "decoded")]
    picture: Option<Arc<Picture>>,
    chat_id: String,
}

/// A picture is its content in base64. It is encoded as the file is written, not under the lock
/// of the core.
fn encoded<S: Serializer>(picture: &Option<Arc<Picture>>, to: S) -> Result<S::Ok, S::Error> {
    let data = picture
        .as_ref()
        .map(|picture| STANDARD.encode(&picture.bytes));
    data.serialize(to)
}

/// Content that is no picture is none: the bot has its drawn face.
fn decoded<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Arc<Picture>>, D::Error> {
    let Some(data) = Option::<String>::deserialize(from)? else {
        return Ok(None);
    };
    let bytes = STANDARD.decode(data).map_err(D::Error::custom)?;
    Ok(Picture::read(bytes))
}

#[derive(Serialize, Deserialize)]
struct KeptProject {
    id: String,
    bot_id: String,
    name: String,
}

#[derive(Serialize, Deserialize)]
struct KeptConv {
    id: String,
    bot_id: String,
    project_id: Option<String>,
    title: String,
    updated_ms: i64,
    unread: bool,
    archived: bool,
    pinned: Option<bool>,
    /// The last line, of a bot chat only.
    line: Option<String>,
}

#[derive(Default)]
struct Written {
    /// What the file holds, as far as this core wrote it.
    last: Vec<u8>,
    /// He disconnected: nothing is written from now on.
    forgotten: bool,
}

/// The file of the kept roster of one gateway and user.
pub(super) struct Keeper {
    folder: PathBuf,
    of: String,
    written: Mutex<Written>,
}

impl Keeper {
    pub fn new(folder: &str, of: String) -> Self {
        Self {
            folder: PathBuf::from(folder),
            of,
            written: Mutex::default(),
        }
    }

    /// What was kept. A file that is broken, of another version, or of another gateway or user is
    /// no file.
    pub fn read(&self) -> Option<Roster> {
        let bytes = fs::read(self.folder.join(FILE)).ok()?;
        let roster: Roster = serde_json::from_slice(&bytes).ok()?;
        (roster.version == VERSION && roster.of == self.of && roster.hangs_together())
            .then_some(roster)
    }

    /// What to keep of the state. `listed` says whether the gateway has listed a conversation.
    pub fn snapshot(&self, world: &World, listed: impl Fn(&str) -> bool) -> Roster {
        let bots = world.bots.iter().map(|bot| KeptBot {
            id: bot.id.clone(),
            name: bot.name.clone(),
            face: bot.face.clone(),
            picture: bot.picture.clone(),
            chat_id: bot.chat_id.clone(),
        });
        let projects = world.projects.iter().map(|project| KeptProject {
            id: project.id.clone(),
            bot_id: project.bot_id.clone(),
            name: project.name.clone(),
        });
        let convs = world.convs.iter().filter(|conv| listed(&conv.id));
        let convs = convs.map(|conv| KeptConv {
            id: conv.id.clone(),
            bot_id: conv.bot_id.clone(),
            project_id: conv.project_id.clone(),
            title: conv.title.clone(),
            updated_ms: conv.updated_ms,
            unread: conv.unread,
            archived: conv.archived,
            pinned: conv.pinned,
            line: (conv.kind == ConversationKind::BotChat).then(|| project::last_line(conv)),
        });
        Roster {
            version: VERSION,
            of: self.of.clone(),
            bots: bots.collect(),
            projects: projects.collect(),
            convs: convs.collect(),
        }
    }

    /// Takes the place of the file, whole or not at all.
    pub fn write(&self, roster: &Roster) {
        let Ok(bytes) = serde_json::to_vec(roster) else {
            return;
        };
        let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        if written.forgotten || written.last == bytes {
            return;
        }
        match replace(&self.folder, &bytes) {
            Ok(()) => written.last = bytes,
            Err(error) => log::warn!("the roster was not kept: {:?}", error.kind()),
        }
    }

    /// Deletes the file, also one that is on its way.
    pub fn forget(&self) {
        let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        written.forgotten = true;
        delete(&self.folder);
    }
}

/// Deletes the file of `folder` and what is on its way to it.
pub(crate) fn delete(folder: &Path) {
    for name in [FILE, PART] {
        if let Err(error) = fs::remove_file(folder.join(name))
            && error.kind() != io::ErrorKind::NotFound
        {
            log::warn!("the kept roster was not deleted: {:?}", error.kind());
        }
    }
}

/// Writes beside the file, then renames.
fn replace(folder: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let part = folder.join(PART);
    // One that was left behind may be readable by others.
    match fs::remove_file(&part) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    private(&part)?.write_all(bytes)?;
    fs::rename(part, folder.join(FILE))
}

/// A new file that only its owner reads.
fn private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

impl Roster {
    /// Every conversation is of a bot that is there, and every bot has its chat.
    fn hangs_together(&self) -> bool {
        let bots: HashSet<&str> = self.bots.iter().map(|bot| bot.id.as_str()).collect();
        let convs: HashSet<&str> = self.convs.iter().map(|conv| conv.id.as_str()).collect();
        self.convs
            .iter()
            .all(|conv| bots.contains(conv.bot_id.as_str()))
            && self
                .bots
                .iter()
                .all(|bot| convs.contains(bot.chat_id.as_str()))
    }

    /// Puts what was kept into the state of a core that has heard nothing yet. Nothing of it
    /// works or waits: what the gateway said of that may be over.
    pub fn restore(self, world: &mut World) {
        let chats: HashSet<String> = self.bots.iter().map(|bot| bot.chat_id.clone()).collect();
        world.bots = self
            .bots
            .into_iter()
            .map(|kept| {
                let mut bot = Bot {
                    id: kept.id,
                    name: kept.name,
                    face: kept.face,
                    picture: None,
                    chat_id: kept.chat_id,
                };
                bot.show(kept.picture);
                bot
            })
            .collect();
        world.projects = self
            .projects
            .into_iter()
            .map(|project| Project {
                id: project.id,
                bot_id: project.bot_id,
                name: project.name,
            })
            .collect();
        world.convs = self
            .convs
            .into_iter()
            .map(|kept| Conv {
                kind: if chats.contains(&kept.id) {
                    ConversationKind::BotChat
                } else {
                    ConversationKind::Session
                },
                // A bot without a chat has nothing to read.
                loaded: session::is_placeholder(&kept.id),
                id: kept.id,
                bot_id: kept.bot_id,
                project_id: kept.project_id,
                title: kept.title,
                updated_ms: kept.updated_ms,
                items: Vec::new(),
                status: None,
                queue: Queue::default(),
                request: None,
                model_id: String::new(),
                effort: Effort::High,
                unread: kept.unread,
                archived: kept.archived,
                pinned: kept.pinned,
                unread_before_archive: false,
                created: 0,
                first_new_item_id: None,
                revision: 0,
                partial: false,
                has_older: false,
                seen_ms: None,
                held: Vec::new(),
                held_queued: Vec::new(),
                stored_preview: kept.line.unwrap_or_default(),
                pictures: HashMap::new(),
                tasks: Vec::new(),
                subagents_run: false,
                unsaid: true,
            })
            .collect();
    }
}
