//! What the conversations know of the files and pictures that their messages name.

use super::{Sessions, Thread};
use crate::backend::Attached;
use crate::chat_files::{Told, Wanted, id_of};
use crate::gateway::attach;
use crate::gateway::map::USER;
use crate::parts::Source;
use crate::state::World;

/// Whose files they are: the gateway is asked for each with it.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    pub profile: String,
    pub session_id: String,
}

impl Thread {
    fn place(&self, id: &str) -> Place {
        Place {
            profile: self.profile.clone(),
            session_id: self.resolved_id.as_deref().unwrap_or(id).to_string(),
        }
    }

    /// Takes in the files that his stored messages name.
    pub(super) fn find_his_files(&mut self) {
        for row in self.rows.values().filter(|row| row.role == USER) {
            let (_, named) = attach::parts(row.text.as_deref().unwrap_or_default());
            for file in named {
                self.files.his(&id_of(file.key()), &file.path, file.picture);
            }
        }
    }

    /// He sends these from here.
    pub(super) fn knows(&mut self, attached: &Attached) {
        self.kept.knows(attached);
        let pictures = attached.carried.pictures.iter();
        let pictures = pictures.map(|(path, _)| path.as_str());
        let others = attached.carried.references.iter();
        let others = others.map(|reference| attach::referred(reference).unwrap_or(reference));
        for (file, path) in attached.files.iter().zip(pictures.chain(others)) {
            self.files.sent(file, path);
        }
    }
}

impl Sessions {
    /// The files of a conversation that are to be asked for.
    pub fn wanted_files(&mut self, id: &str) -> Option<(Place, Vec<Wanted>)> {
        let thread = self.threads.get_mut(id)?;
        let wanted = thread.files.take_wanted();
        (!wanted.is_empty()).then(|| (thread.place(id), wanted))
    }

    /// What came of asking for one of them.
    pub fn file_told(&mut self, world: &mut World, id: &str, file_id: &str, told: &Told) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        let changed = thread.files.told(file_id, told);
        // Let go meanwhile, it shows nothing.
        if !world.conv(id).is_some_and(|conv| conv.loaded) {
            return;
        }
        if let Told::Picture(picture) = told {
            world.held.put(picture.clone());
        }
        if changed {
            self.compose(world, id);
        }
    }

    pub fn show_picture(&mut self, world: &mut World, id: &str, file_id: &str) {
        if let Some(thread) = self.threads.get_mut(id) {
            thread.files.show(file_id);
            self.compose(world, id);
        }
    }

    /// Where a file of a conversation is.
    pub fn file_source(&self, id: &str, file_id: &str) -> Option<(Place, Source)> {
        let thread = self.threads.get(id)?;
        let source = thread.files.source(file_id)?.clone();
        Some((thread.place(id), source))
    }

    /// The conversation that shows a picture, and what to ask for to have it again.
    pub fn with_image(&self, image_id: &str) -> Option<(String, Place, Wanted)> {
        // One that was let go shows nothing.
        let mut shown = self.threads.iter().filter(|(_, t)| !t.rows.is_empty());
        shown.find_map(|(id, thread)| {
            let file_id = thread.files.with_image(image_id)?;
            let wanted = Wanted {
                id: file_id.to_string(),
                source: thread.files.source(file_id)?.clone(),
                picture: true,
                shown_bytes: None,
            };
            Some((id.clone(), thread.place(id), wanted))
        })
    }
}
