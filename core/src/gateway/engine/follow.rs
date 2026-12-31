//! Which conversations the core takes up again and which it lets go, so that a return costs what
//! is in use and not all that was ever opened.
//!
//! The gateway has no detach: the events of a session that was let go can still arrive. They are
//! of a live id that the core does not know any more, so they change nothing. A request of one
//! still shows, because the listing says which sessions wait.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use super::Engine;
use crate::OrtziCore;

/// How long a closed conversation with nothing of his under way is kept.
pub(in crate::gateway) const LET_GO: Duration = Duration::from_secs(600);
/// How many looks for what to let go fit in that time.
const LOOKS: u32 = 10;

/// Since when the followed conversations are not in use.
#[derive(Default)]
pub(super) struct Idle {
    since: HashMap<String, Instant>,
    looked: Option<Instant>,
}

impl Engine {
    /// The followed conversations that a new connection takes up. The others are let go at once:
    /// they are attached no more, so what is held of their turns can be out of date.
    pub(super) fn take_stock(&mut self, core: &OrtziCore) -> Vec<String> {
        let used = self.in_use(core);
        let unused = self.followed.iter().filter(|id| !used.contains(id));
        let unused: Vec<String> = unused.cloned().collect();
        self.let_go(core, &unused);
        used
    }

    /// Lets go what was not in use for long enough.
    pub(super) fn let_go_idle(&mut self, core: &OrtziCore) {
        let now = Instant::now();
        let pause = self.timing.let_go / LOOKS;
        if self
            .idle
            .looked
            .is_some_and(|at| now.duration_since(at) < pause)
        {
            return;
        }
        self.idle.looked = Some(now);

        let mut used: HashSet<String> = self.in_use(core).into_iter().collect();
        // One that asks him something has its card on screen, and one that is being taken up is
        // about to hold its rows.
        core.update(|world, _, _| {
            let asks = world.convs.iter().filter(|c| c.request.is_some());
            used.extend(asks.map(|c| c.id.clone()));
        });
        used.extend(self.joining.keys().cloned());

        let unused: Vec<String> = self.followed.difference(&used).cloned().collect();
        self.idle.since.retain(|id, _| unused.contains(id));
        let mut over = Vec::new();
        for id in unused {
            let since = *self.idle.since.entry(id.clone()).or_insert(now);
            if now.duration_since(since) >= self.timing.let_go {
                over.push(id);
            }
        }
        self.let_go(core, &over);
    }

    /// The followed conversations that are in use: the open ones, and those in which this device
    /// has something under way.
    fn in_use(&self, core: &OrtziCore) -> Vec<String> {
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

    /// Follows these no more and drops their rows. Opening one takes a new snapshot.
    fn let_go(&mut self, core: &OrtziCore, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        for id in ids {
            self.followed.remove(id);
            self.idle.since.remove(id);
            // With no rows there is no place to replay from.
            self.marks.remove(id);
            self.tasks.forget(id);
        }
        self.attached.retain(|_, held| !ids.contains(held));
        core.update(|world, _, now_ms| {
            let mut sessions = self.sessions();
            for id in ids {
                sessions.release(world, id, now_ms);
            }
        });
    }
}
