//! Patches: what changed in an open conversation, and how to apply it.

use crate::project;
use crate::state::{Conv, World};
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
                    body: ItemBody::Reply { markdown, .. },
                    ..
                }) = self.items.iter_mut().rev().find(|i| i.id == *item_id)
                else {
                    return false;
                };
                markdown.push_str(text);
            }
            Change::ItemReplaced { item } => {
                let Some(old) = self.items.iter_mut().rev().find(|i| i.id == item.id) else {
                    return false;
                };
                *old = item.clone();
            }
            Change::StatusChanged { status } => self.status = status.clone(),
            Change::QueueChanged { queue } => self.queue = queue.clone(),
            Change::RequestChanged { request } => self.request = request.clone(),
            Change::ComposerChanged { composer } => self.composer = composer.clone(),
            Change::ArchiveChanged { archive } => self.archive = archive.clone(),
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
            streaming: was,
        },
        ItemBody::Reply {
            markdown: after,
            streaming: is,
        },
    ) = (&old.body, &new.body)
    else {
        return None;
    };
    if old.id != new.id || old.time_ms != new.time_ms || was != is {
        return None;
    }
    after.strip_prefix(before.as_str()).map(str::to_string)
}

fn set<T: PartialEq + Clone>(old: &mut T, new: T) -> Option<T> {
    (*old != new).then(|| {
        *old = new.clone();
        new
    })
}

/// Brings `shadow`, what the shell has, up to the state of `conv`, and returns the changes in
/// the order to apply them. Patches only add and change items. `None` when an item went away or
/// moved: the shell then needs a new snapshot.
pub(crate) fn changes(
    shadow: &mut Conversation,
    world: &World,
    conv: &Conv,
) -> Option<Vec<Change>> {
    let kept = shadow.items.len() <= conv.items.len()
        && shadow
            .items
            .iter()
            .zip(&conv.items)
            .all(|(old, new)| old.id == new.id);
    if !kept {
        return None;
    }
    let mut changes = Vec::new();
    for (index, item) in conv.items.iter().enumerate() {
        match shadow.items.get_mut(index) {
            None => {
                shadow.items.push(item.clone());
                changes.push(Change::ItemAdded { item: item.clone() });
            }
            Some(old) if old == item => {}
            Some(old) => {
                changes.push(match appended(old, item) {
                    Some(text) => Change::TextAppended {
                        item_id: item.id.clone(),
                        text,
                    },
                    None => Change::ItemReplaced { item: item.clone() },
                });
                *old = item.clone();
            }
        }
    }
    changes.extend(
        set(&mut shadow.status, project::status(conv))
            .map(|status| Change::StatusChanged { status }),
    );
    changes.extend(
        set(&mut shadow.queue, conv.queue.clone()).map(|queue| Change::QueueChanged { queue }),
    );
    changes.extend(
        set(&mut shadow.request, conv.request.clone())
            .map(|request| Change::RequestChanged { request }),
    );
    changes.extend(
        set(&mut shadow.composer, project::composer(world, conv))
            .map(|composer| Change::ComposerChanged { composer }),
    );
    changes.extend(
        set(&mut shadow.archive, conv.archive_state())
            .map(|archive| Change::ArchiveChanged { archive }),
    );
    Some(changes)
}
