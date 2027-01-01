//! Patches: what changed in an open conversation, and how to apply it.

use crate::project;
use crate::state::{Conv, World};
use crate::steps::{Doing, Work};
use crate::view::*;

impl Conversation {
    /// Applies a patch of this conversation. An old patch is ignored. `false` means a gap: the
    /// shell opens the conversation again for a new snapshot.
    pub fn apply(&mut self, patch: &ConversationPatch) -> bool {
        if patch.revision <= self.revision {
            return true;
        }
        if patch.revision != self.revision + 1 {
            return false;
        }
        match &patch.change {
            Change::ItemAdded { item } => self.items.push(item.clone()),
            Change::TextAppended { item_id, text } => {
                let Some(Item {
                    body:
                        ItemBody::Reply {
                            markdown, parts, ..
                        },
                    ..
                }) = self.items.iter_mut().rev().find(|i| i.id == *item_id)
                else {
                    return false;
                };
                markdown.push_str(text);
                if let Some(Part::Markdown { text: last }) = parts.last_mut() {
                    last.push_str(text);
                }
            }
            Change::ItemReplaced { item } => {
                let Some(old) = self.items.iter_mut().rev().find(|i| i.id == item.id) else {
                    return false;
                };
                *old = item.clone();
            }
            Change::ItemsInserted {
                items,
                before_item_id,
            } => {
                let at = match before_item_id {
                    None => Some(self.items.len()),
                    Some(id) => self.items.iter().position(|i| i.id == *id),
                };
                let Some(at) = at else {
                    return false;
                };
                self.items.splice(at..at, items.iter().cloned());
            }
            Change::OlderChanged { has_older } => self.has_older = *has_older,
            Change::StatusChanged { status } => self.status = status.clone(),
            Change::StatusSaid {
                text,
                command,
                open_text,
            } => {
                let Some(status) = &mut self.status else {
                    return false;
                };
                status.text.clone_from(text);
                status.command = *command;
                status.open_text.clone_from(open_text);
            }
            Change::StepsChanged { steps } => {
                let Some(status) = &mut self.status else {
                    return false;
                };
                for step in steps {
                    match status.steps.iter_mut().find(|held| held.id == step.id) {
                        Some(held) => *held = step.clone(),
                        None => status.steps.push(step.clone()),
                    }
                }
            }
            Change::QueueChanged { queue } => self.queue = queue.clone(),
            Change::RequestChanged { request, folded } => {
                self.request = request.clone();
                self.request_folded = *folded;
            }
            Change::ComposerChanged { composer } => self.composer = composer.clone(),
            Change::ArchiveChanged { archive } => self.archive = archive.clone(),
            Change::PinChanged { pin } => self.pin = *pin,
            Change::TitleChanged { title } => self.title = title.clone(),
            Change::TasksChanged { tasks } => self.tasks = tasks.clone(),
            Change::CameChanged { came } => self.came = came.clone(),
        }
        self.revision = patch.revision;
        true
    }
}

/// The reply text that `new` adds to `old`, when that is the only difference.
fn appended(old: &Item, new: &Item) -> Option<String> {
    let (
        ItemBody::Reply {
            markdown: before,
            parts: old_parts,
            streaming: was,
            to: whom,
        },
        ItemBody::Reply {
            markdown: after,
            parts: new_parts,
            streaming: is,
            to,
        },
    ) = (&old.body, &new.body)
    else {
        return None;
    };
    if old.id != new.id || old.time_ms != new.time_ms || was != is || whom != to {
        return None;
    }
    let text = after.strip_prefix(before.as_str())?;
    let grew = match (old_parts.split_last(), new_parts.split_last()) {
        (None, None) => true,
        (
            Some((Part::Markdown { text: before }, held)),
            Some((Part::Markdown { text: after }, rest)),
        ) => held == rest && after.strip_prefix(before.as_str()) == Some(text),
        _ => false,
    };
    grew.then(|| text.to_string())
}

fn set<T: PartialEq + Clone>(old: &mut T, new: T) -> Option<T> {
    (*old != new).then(|| {
        *old = new.clone();
        new
    })
}

/// Items that are new to the shell and stand together: one patch, whatever their number. One
/// item below the last is `ItemAdded`.
fn inserted(mut items: Vec<Item>, before_item_id: Option<String>) -> Change {
    match (items.len(), &before_item_id) {
        (1, None) => Change::ItemAdded {
            item: items.remove(0),
        },
        _ => Change::ItemsInserted {
            items,
            before_item_id,
        },
    }
}

/// What changed in the status line. A turn can have hundreds of steps, so only those that are new
/// or say something else are sent.
fn status_changes(shadow: &mut Option<StatusLine>, now: Option<&Doing>) -> Vec<Change> {
    let same_turn = |old: &StatusLine, new: &Doing| {
        let ids = new.steps.iter().map(Work::id);
        old.started_at_ms == new.started_at_ms
            && old.steps.len() <= new.steps.len()
            && old
                .steps
                .iter()
                .map(|step| step.id.as_str())
                .zip(ids)
                .all(|(old, new)| old == new)
    };
    let (old, new) = match (shadow.as_mut(), now) {
        (None, None) => return Vec::new(),
        (Some(old), Some(new)) if same_turn(old, new) => (old, new),
        (_, now) => {
            let status = now.map(Doing::line);
            shadow.clone_from(&status);
            return vec![Change::StatusChanged { status }];
        }
    };
    let mut changes = Vec::new();
    let mut steps = Vec::new();
    for (at, work) in new.steps.iter().enumerate() {
        match old.steps.get_mut(at) {
            Some(held) if *held == work.step => continue,
            Some(held) => *held = work.step.clone(),
            None => old.steps.push(work.step.clone()),
        }
        steps.push(work.step.clone());
    }
    if !steps.is_empty() {
        changes.push(Change::StepsChanged { steps });
    }
    let said = new.said();
    if (&old.text, old.command, &old.open_text) != (&said.text, said.command, &said.open_text) {
        old.text.clone_from(&said.text);
        old.command = said.command;
        old.open_text.clone_from(&said.open_text);
        changes.push(Change::StatusSaid {
            text: said.text,
            command: said.command,
            open_text: said.open_text,
        });
    }
    changes
}

/// Brings `shadow`, what the shell has, up to the state of `conv`, and returns the changes in
/// the order to apply them. Patches only add and change items. `None` when an item went away or
/// moved: the shell then needs a new snapshot.
pub(crate) fn changes(
    shadow: &mut Conversation,
    world: &World,
    conv: &Conv,
) -> Option<Vec<Change>> {
    let mut old = shadow.items.iter().peekable();
    for item in project::items(conv) {
        old.next_if(|old| old.id == item.id);
    }
    // Not all of what the shell has is still there, in its order.
    if old.next().is_some() {
        return None;
    }
    let mut changes = Vec::new();
    // Only what differs is copied: this runs for every piece of a reply.
    let mut new = Vec::new();
    let mut at = 0;
    for item in project::items(conv) {
        if shadow.items.get(at).is_none_or(|old| old.id != item.id) {
            new.push(item.clone());
            continue;
        }
        if !new.is_empty() {
            let run = std::mem::take(&mut new);
            shadow.items.splice(at..at, run.iter().cloned());
            at += run.len();
            changes.push(inserted(run, Some(item.id.clone())));
        }
        let old = &mut shadow.items[at];
        if old != item {
            changes.push(match appended(old, item) {
                Some(text) => Change::TextAppended {
                    item_id: item.id.clone(),
                    text,
                },
                None => Change::ItemReplaced { item: item.clone() },
            });
            *old = item.clone();
        }
        at += 1;
    }
    if !new.is_empty() {
        shadow.items.extend(new.iter().cloned());
        changes.push(inserted(new, None));
    }
    changes.extend(
        set(&mut shadow.title, conv.title.clone()).map(|title| Change::TitleChanged { title }),
    );
    changes.extend(
        set(&mut shadow.tasks, conv.tasks.clone()).map(|tasks| Change::TasksChanged { tasks }),
    );
    changes.extend(
        set(&mut shadow.has_older, conv.has_older)
            .map(|has_older| Change::OlderChanged { has_older }),
    );
    changes.extend(status_changes(&mut shadow.status, project::status(conv)));
    changes.extend(
        set(&mut shadow.queue, project::queue(conv)).map(|queue| Change::QueueChanged { queue }),
    );
    let folded = project::folded(world, conv);
    if shadow.request != conv.request || shadow.request_folded != folded {
        shadow.request = conv.request.clone();
        shadow.request_folded = folded;
        changes.push(Change::RequestChanged {
            request: conv.request.clone(),
            folded,
        });
    }
    changes.extend(
        set(&mut shadow.composer, project::composer(world, conv))
            .map(|composer| Change::ComposerChanged { composer }),
    );
    changes.extend(
        set(&mut shadow.archive, conv.archive_state())
            .map(|archive| Change::ArchiveChanged { archive }),
    );
    changes.extend(set(&mut shadow.pin, conv.pin_state()).map(|pin| Change::PinChanged { pin }));
    Some(changes)
}
