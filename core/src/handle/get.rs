//! The files that messages show: got for the shell, and the pictures that he wants to see.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::mpsc::{Receiver, WeakSender, channel};

use super::{Inner, OrtziCore, lock, not_found};
use crate::OrtziError;
use crate::backend::{Chunk, Command};
use crate::chat_files::{has_unloaded, of_item};
use crate::handle::refused;
use crate::view::{FileRef, Item};

/// How many pieces of a file wait to be written at most.
const WAITING: usize = 8;
const NOT_LOADED: &str = "It did not load";
const NOT_WRITTEN: &str = "It could not be written here";
const STOPPED: &str = "Stopped";

/// A file on its way to a shell.
pub(super) struct Getting {
    number: u64,
    file_id: String,
    stopped: Arc<AtomicBool>,
    chunks: WeakSender<Chunk>,
}

impl Inner {
    fn item(&self, conversation_id: &str, item_id: &str) -> Result<&Item, OrtziError> {
        let conv = self.world.conv(conversation_id);
        let conv = conv.ok_or_else(|| not_found(conversation_id))?;
        let item = conv.items.iter().find(|item| item.id == item_id);
        item.ok_or_else(|| not_found(item_id))
    }
}

/// Writes what comes into `file`, until it ends.
fn write(
    mut chunks: Receiver<Chunk>,
    stopped: &AtomicBool,
    file: &mut File,
) -> Result<(), &'static str> {
    while !stopped.load(Ordering::Acquire) {
        match chunks.blocking_recv() {
            Some(Chunk::Bytes(bytes)) => file.write_all(&bytes).map_err(|_| NOT_WRITTEN)?,
            Some(Chunk::End) => return Ok(()),
            Some(Chunk::Failed(why)) => return Err(why),
            Some(Chunk::Stopped) => break,
            None => return Err(NOT_LOADED),
        }
    }
    Err(STOPPED)
}

#[uniffi::export]
impl OrtziCore {
    /// Gets a file that an item shows and writes it to `path`, where nothing may be yet. It blocks
    /// until the file is whole. When it does not come, there is nothing at `path`, and the reason
    /// can be shown to him.
    ///
    /// For the shell itself: `path` is never to come from a page.
    pub fn get_file(
        &self,
        conversation_id: String,
        item_id: String,
        file_id: String,
        path: String,
    ) -> Result<(), OrtziError> {
        let stopped = Arc::new(AtomicBool::new(false));
        let (number, chunks) = self.run(|inner, _| {
            let file = of_item(inner.item(&conversation_id, &item_id)?, &file_id);
            let file = file.ok_or_else(|| not_found(&file_id))?;
            if let Some(gone) = &file.gone {
                return Err(refused(gone));
            }
            let (sender, chunks) = channel(WAITING);
            inner.calls += 1;
            inner.getting.push(Getting {
                number: inner.calls,
                file_id: file_id.clone(),
                stopped: stopped.clone(),
                chunks: sender.downgrade(),
            });
            inner.backend.get_file(&conversation_id, &file_id, sender);
            Ok((inner.calls, chunks))
        })?;
        let path = Path::new(&path);
        let got = match File::create_new(path) {
            Ok(mut file) => {
                let written = write(chunks, &stopped, &mut file);
                if written.is_err() {
                    let _ = fs::remove_file(path);
                }
                written
            }
            Err(_) => Err(NOT_WRITTEN),
        };
        let mut inner = lock(&self.inner);
        inner.getting.retain(|getting| getting.number != number);
        got.map_err(refused)
    }

    /// Stops what `get_file` is getting of a file. That call ends with a refusal.
    pub fn stop_file(&self, file_id: String) {
        let inner = lock(&self.inner);
        for getting in inner.getting.iter().filter(|g| g.file_id == file_id) {
            getting.stopped.store(true, Ordering::Release);
            if let Some(chunks) = getting.chunks.upgrade() {
                // Full, it is read at once, and the flag is seen.
                let _ = chunks.try_send(Chunk::Stopped);
            }
        }
    }

    /// He wants to see a picture that is not there. A picture of the web is asked for only now.
    /// It returns at once; what came of it comes with the item.
    pub fn show_picture(
        &self,
        conversation_id: String,
        item_id: String,
        file_id: String,
    ) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            if !has_unloaded(inner.item(&conversation_id, &item_id)?, &file_id) {
                return Err(not_found(&file_id));
            }
            let conv = inner.world.conv(&conversation_id);
            let conv = conv.ok_or_else(|| not_found(&conversation_id))?;
            inner.backend.accepts(&inner.world, conv)?;
            let shown = Command::ShowPicture {
                conversation_id,
                file_id,
            };
            inner.command(shown, now_ms);
            Ok(())
        })
    }
}

impl OrtziCore {
    /// For a test: how many bytes of pictures are held at most, so that small ones are enough.
    pub fn hold_at_most(&self, bytes: usize) {
        lock(&self.inner).world.held.limit = bytes;
    }

    /// The file that an item shows under this id.
    pub(crate) fn file(
        &self,
        conversation_id: &str,
        item_id: &str,
        file_id: &str,
    ) -> Result<FileRef, OrtziError> {
        let inner = lock(&self.inner);
        let file = of_item(inner.item(conversation_id, item_id)?, file_id);
        file.cloned().ok_or_else(|| not_found(file_id))
    }

    /// For a backend: whether he looks at a conversation.
    pub(crate) fn is_open(&self, conversation_id: &str) -> bool {
        lock(&self.inner).open.contains_key(conversation_id)
    }
}
