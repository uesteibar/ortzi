//! Which conversations the core takes up again, so that a return costs what is in use and not
//! all that was ever opened.

use super::Engine;
use crate::OrtziCore;

impl Engine {
    /// The followed conversations that are in use: the open ones, and those in which this device
    /// has something under way.
    pub(super) fn in_use(&self, core: &OrtziCore) -> Vec<String> {
        core.update(|world, is_open, _| {
            let sessions = self.sessions();
            let followed = self.followed.iter().filter(|id| {
                is_open(id)
                    || sessions.owes(id)
                    // A message that waits here for a voice note or a file that goes before it.
                    || world
                        .conv(id)
                        .is_some_and(|c| !c.held.is_empty() || !c.held_queued.is_empty())
            });
            followed.cloned().collect()
        })
    }
}
