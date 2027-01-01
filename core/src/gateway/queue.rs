//! The messages that wait for their turn. The gateway runs them; this keeps what he sees of
//! them, in his order and under ids that stay.

use super::attach;
use super::notes;
use super::wire::PendingInput;
use super::words::words;
use crate::backend::{Attached, Carried};
use crate::files;
use crate::view::{Queue, QueuedMessage};

const QUEUED: &str = "queued";

struct Entry {
    /// What a shell names it by. It stays when the message is edited.
    id: String,
    /// The submission id that the gateway holds it under. An edit gives it a new one.
    input_id: String,
    text: String,
    /// Its files, which an edit of the words keeps.
    attached: Attached,
    /// The gateway has listed it, so that its absence means that it is gone.
    seen: bool,
    /// He queued it from this device.
    mine: bool,
    /// What an edit replaces, until the gateway lists the new one. The old one may still run.
    before: Option<Before>,
}

struct Before {
    input_id: String,
    text: String,
}

impl Entry {
    fn new(input_id: String, text: String, attached: Attached, seen: bool) -> Self {
        Self {
            id: input_id.clone(),
            input_id,
            text,
            attached,
            seen,
            mine: false,
            before: None,
        }
    }

    fn replaces(&self, input_id: &str) -> bool {
        self.before.as_ref().is_some_and(|b| b.input_id == input_id)
    }

    fn is_held_as(&self, input_id: &str) -> bool {
        self.input_id == input_id || self.replaces(input_id)
    }
}

/// One queued message to be put in the place of another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Replacement {
    /// The submission id that the gateway holds it under now.
    pub old: String,
    pub input_id: String,
    pub text: String,
    pub carried: Carried,
}

#[derive(Default)]
pub(super) struct Waiting {
    entries: Vec<Entry>,
    held: bool,
}

impl Waiting {
    pub fn view(&self) -> Queue {
        Queue {
            held: self.held(),
            messages: self
                .entries
                .iter()
                .map(|e| {
                    let text = words(&e.text);
                    let text = if text.is_empty() {
                        files::names(&e.attached.files)
                    } else {
                        text
                    };
                    QueuedMessage {
                        id: e.id.clone(),
                        text,
                    }
                })
                .collect(),
        }
    }

    /// Whether the gateway takes the next one as soon as it is free.
    pub fn next_comes(&self) -> bool {
        !self.held && !self.entries.is_empty()
    }

    pub fn held(&self) -> bool {
        self.held && !self.entries.is_empty()
    }

    /// He added one. Any new message resumes a held queue.
    pub fn add(&mut self, id: String, text: String, attached: Attached) {
        self.held = false;
        let entry = Entry::new(id, text, attached, false);
        self.entries.push(Entry {
            mine: true,
            ..entry
        });
    }

    /// Whether a message that he queued from this device waits.
    pub fn has_his(&self) -> bool {
        self.entries.iter().any(|e| e.mine)
    }

    /// Whether he queued the message that the gateway holds under this id from this device.
    pub fn is_his(&self, input_id: &str) -> bool {
        self.entries
            .iter()
            .any(|e| e.mine && e.is_held_as(input_id))
    }

    pub fn resume(&mut self) {
        self.held = false;
    }

    pub fn hold(&mut self) {
        self.held = !self.entries.is_empty();
    }

    /// The message that was sent under this id waits no more: it runs, or it failed.
    /// The gateway took this one: what was attached is not needed again.
    pub fn taken(&mut self, input_id: &str) {
        for entry in self.entries.iter_mut().filter(|e| e.input_id == input_id) {
            entry.attached.originals = Default::default();
        }
    }

    pub fn take(&mut self, input_id: &str) -> Option<(String, Attached)> {
        let at = self.entries.iter().position(|e| e.is_held_as(input_id))?;
        let entry = self.entries.remove(at);
        let text = match entry.before {
            Some(before) if before.input_id == input_id => before.text,
            _ => entry.text,
        };
        Some((text, entry.attached))
    }

    /// Takes a message out, and says what the gateway holds it under. The second id is the one
    /// that an edit still replaces.
    pub fn remove(&mut self, id: &str) -> Option<(String, Option<String>)> {
        let at = self.entries.iter().position(|e| e.id == id)?;
        let entry = self.entries.remove(at);
        Some((entry.input_id, entry.before.map(|b| b.input_id)))
    }

    /// Changes one message. The gateway moves an edited message to the end, so every message
    /// after it is put there again, in order.
    pub fn edit(
        &mut self,
        id: &str,
        text: String,
        mut new_id: impl FnMut() -> String,
    ) -> Vec<Replacement> {
        let Some(at) = self.entries.iter().position(|e| e.id == id) else {
            return Vec::new();
        };
        let mut text = Some(text);
        self.entries[at..]
            .iter_mut()
            .map(|entry| {
                let old = Before {
                    input_id: std::mem::replace(&mut entry.input_id, new_id()),
                    text: entry.text.clone(),
                };
                if let Some(text) = text.take() {
                    entry.text = text;
                }
                entry.seen = false;
                let replacement = Replacement {
                    old: old.input_id.clone(),
                    input_id: entry.input_id.clone(),
                    text: entry.text.clone(),
                    carried: entry.attached.carried.clone(),
                };
                entry.before = Some(old);
                replacement
            })
            .collect()
    }

    /// The gateway did not put the new message in: the old one is still the one it holds.
    pub fn keep_old(&mut self, input_id: &str) {
        let entry = self.entries.iter_mut().find(|e| e.input_id == input_id);
        let Some(entry) = entry else { return };
        if let Some(before) = entry.before.take() {
            entry.input_id = before.input_id;
            entry.text = before.text;
            entry.seen = true;
        }
    }

    /// Takes what the gateway has taken in and not finished. `busy` says whether it runs a turn,
    /// `known` whether a message is one that this core shows elsewhere or has removed.
    pub fn update(
        &mut self,
        pending: &[PendingInput],
        held: Option<bool>,
        busy: bool,
        known: impl Fn(&str) -> bool,
    ) {
        self.held = held.unwrap_or(self.held);
        let listed = |id: &str| pending.iter().find(|p| p.input_id.as_deref() == Some(id));
        self.entries
            .retain_mut(|entry| match listed(&entry.input_id) {
                Some(input) if input.status == QUEUED => {
                    entry.seen = true;
                    entry.before = None;
                    true
                }
                Some(_) => false,
                None => !entry.seen,
            });
        // A message of another client. When nothing runs and nothing is held, a queued input is
        // only about to start.
        if !busy && !self.held {
            return;
        }
        for input in pending {
            let Some(id) = &input.input_id else { continue };
            let waits = input.status == QUEUED && !input.steering;
            let new = waits && !known(id) && notes::is_his(input);
            if new && !self.entries.iter().any(|e| e.is_held_as(id)) {
                let text = input.text.as_deref().unwrap_or_default();
                let (text, attached) = attach::of_another_client(text);
                self.entries
                    .push(Entry::new(id.clone(), text, attached, true));
            }
        }
    }
}
