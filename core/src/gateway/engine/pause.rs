//! A pause: the app is not in front of him. The core then makes no call of its own: no timer runs,
//! an event starts none, and a lost link stays lost. What he asks for still goes out, what is
//! under way finishes, and the events of the attached conversations still apply.

use std::collections::HashMap;
use std::time::Instant;

use tokio::sync::mpsc;

use super::{Bots, Engine, Gateway, Note};
use crate::OrtziCore;

/// What the events of a conversation ask of the gateway, besides what they say.
#[derive(Default, Clone, Copy)]
pub(super) struct Asks {
    /// Its rows are to be read.
    pub read: bool,
    /// A turn ended there.
    pub ended: bool,
    /// Something was heard of its sub-agents.
    pub subagents: bool,
}

#[derive(Default)]
pub(super) struct Pause {
    pub on: bool,
    /// What was left for when he is back, by conversation.
    left: HashMap<String, Asks>,
}

impl Pause {
    pub fn leave(&mut self, conversation_id: String, asks: Asks) {
        let left = self.left.entry(conversation_id).or_default();
        left.read |= asks.read;
        left.ended |= asks.ended;
        left.subagents |= asks.subagents;
    }

    /// The connection is gone: the next one reads what is in use.
    pub fn forget(&mut self) {
        self.left.clear();
    }
}

impl Engine {
    pub(super) fn pause(&mut self, core: &OrtziCore) {
        self.pause.on = true;
        let waited_for = self.gap.as_ref().is_some_and(|gap| !gap.held.is_empty());
        if !self.online && !waited_for {
            // Without a gap no timer runs: what the connection said last stays. Not so after a
            // press: it must not go on saying "Connecting…".
            if self.gap.as_ref().is_some_and(|gap| gap.pressed.is_some()) {
                self.end_gap(core);
            }
            self.gap = None;
            self.stop_dialing();
        }
    }

    /// He is back: what a wake does, and the roster once, at once. Without a pause it is a wake.
    pub(super) fn resume(
        &mut self,
        core: &OrtziCore,
        gateway: Option<&Gateway>,
        notes: &mpsc::UnboundedSender<Note>,
    ) {
        if !std::mem::take(&mut self.pause.on) {
            self.wake(core, gateway);
            return;
        }
        // The time away is no sleep to be woken from.
        self.ticked_ms = None;
        match gateway {
            Some(gateway) => {
                self.wake(core, Some(gateway));
                for (conversation_id, asks) in std::mem::take(&mut self.pause.left) {
                    self.follow_up(core, gateway, conversation_id, asks);
                }
                let now = Instant::now();
                self.stale = Bots::All;
                self.refreshed = now.checked_sub(self.timing.refresh_gap).unwrap_or(now);
                // The listing brings the statuses.
                self.polled = now;
                self.tick(gateway);
            }
            None if self.refused => {}
            None if self.dialing.is_none() => {
                self.dial(notes);
                if self.has_roster() {
                    self.begin_gap(core, true, None);
                }
            }
            None => self.wake(core, None),
        }
    }

    /// He asks for something while paused and cut off: a connection is tried for it, and what he
    /// asked for waits for it as in any gap.
    pub(super) fn reach_out(&mut self, core: &OrtziCore, notes: &mpsc::UnboundedSender<Note>) {
        if self.refused || !self.has_roster() {
            return;
        }
        if self.dialing.is_none() {
            self.dial(notes);
        }
        if self.gap.is_none() {
            self.begin_gap(core, false, None);
        }
    }

    /// Gives up the try to connect, if there is one.
    pub(super) fn stop_dialing(&mut self) {
        if let Some(dialing) = self.dialing.take() {
            dialing.abort();
            // It may have connected a moment ago: that counts no more.
            self.link += 1;
        }
    }
}
