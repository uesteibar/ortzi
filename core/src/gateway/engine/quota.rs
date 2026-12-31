//! When the quota is read, and from which bots. An ask only starts the gateway's reading and gives
//! what it read before, so a round has more than one ask of the same bots. The gateway asks the
//! real provider for each bot, which is why no bot is asked that has nothing of its own to tell.

use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::json;

use super::{Engine, Gateway, Note};
use crate::OrtziCore;
use crate::gateway::usage;
use crate::gateway::wire::{Method, ModelOptions};
use crate::quota::Said;

pub(in crate::gateway) const AGAIN: Duration = Duration::from_secs(2);
pub(in crate::gateway) const LAST: Duration = Duration::from_secs(5);
/// The gateway reads a provider no more often than this.
pub(in crate::gateway) const GAP: Duration = Duration::from_secs(120);

/// The asks of a round.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// A new connection has it in its ask for the models.
    First,
    /// Brings what the first one started.
    Again,
    /// Only for the providers that still have no reading.
    Last,
}

#[derive(Default)]
pub(in crate::gateway) struct Reads {
    /// The next ask of the round, and when it is due.
    next: Option<(Step, i64)>,
    /// The ask that is under way.
    asking: Option<Step>,
    /// The number of the last ask: an answer to one before it is dropped.
    number: u64,
    /// When the last round began.
    began_ms: i64,
    /// The bots as of the last time that all were asked. Empty: not on this connection.
    known: BTreeSet<String>,
    /// When the blocks change with nothing but the time.
    ages_ms: Option<i64>,
}

impl Reads {
    /// Forgets a round, and that the bots were asked: the connection is gone.
    pub fn stop(&mut self) {
        self.next = None;
        self.asking = None;
        self.number += 1;
        self.known.clear();
    }
}

impl Gateway {
    /// What these bots say of their quota, asked one after another. A bot that gives no answer is
    /// left out. `on_demand`: have what is only read on demand too.
    async fn quota(&self, bots: &[String], on_demand: bool) -> Vec<(String, ModelOptions)> {
        let mut answers = self.model_options(bots).await;
        let demanded = answers
            .iter_mut()
            .filter(|(_, options)| on_demand && options.providers.iter().any(usage::on_demand));
        for (bot, options) in demanded {
            let params = json!({"profile": bot, "explicit_only": true, "picker_usage": true});
            let read = self.rpc.call(Method::ModelOptions, params).await;
            let read: ModelOptions = read.unwrap_or_default();
            for read in read.providers {
                let mut known = options.providers.iter_mut();
                if let Some(known) = known.find(|known| known.slug == read.slug) {
                    known.usage = read.usage;
                }
            }
        }
        answers
    }
}

impl Engine {
    /// There is a reason to read the quota anew: does so, unless that was done a moment ago.
    pub(super) fn wish_quota(&mut self, core: &OrtziCore) {
        let now_ms = core.now_ms();
        let reads = &mut self.quota;
        let busy = reads.next.is_some() || reads.asking.is_some();
        // The clock of the system can be set back.
        let gap = self.timing.quota_gap.as_millis();
        let soon = u128::try_from(now_ms - reads.began_ms).is_ok_and(|ms| ms < gap);
        if !busy && !soon && !reads.known.is_empty() {
            reads.began_ms = now_ms;
            reads.next = Some((Step::First, now_ms));
        }
    }

    /// All the bots answered to the ask for their models, which is the first of a round.
    pub(super) fn begin_quota(&mut self, core: &OrtziCore, said: Vec<(String, Vec<Said>)>) {
        self.quota.stop();
        self.quota.began_ms = core.now_ms();
        self.quota.known = self.profiles.iter().cloned().collect();
        self.quota.asking = Some(Step::First);
        self.told_quota(core, self.quota.number, said);
    }

    /// Asks when it is time to, and has the blocks grow old when nothing else happens.
    pub(super) fn read_quota(&mut self, core: &OrtziCore, gateway: Option<&Gateway>) {
        let now_ms = core.now_ms();
        if self.quota.ages_ms.is_some_and(|at| at <= now_ms) {
            self.age_quota(core);
        }
        let due = self.quota.next.filter(|(_, due_ms)| *due_ms <= now_ms);
        let (Some((step, _)), Some(gateway)) = (due, gateway) else {
            return;
        };
        let every: BTreeSet<String> = self.profiles.iter().cloned().collect();
        let bots = if step == Step::First && every != self.quota.known {
            self.quota.known = every;
            self.profiles.clone()
        } else {
            core.update(|world, _, now_ms| match step {
                Step::Last => world.quotas.waiting(),
                _ => world.quotas.whom(now_ms),
            })
        };
        self.quota.next = None;
        self.quota.asking = Some(step);
        self.quota.number += 1;
        let number = self.quota.number;
        let gateway = gateway.clone();
        tokio::spawn(async move {
            let answers = gateway.quota(&bots, step == Step::Again).await;
            gateway.note(Note::Quota(number, answers));
        });
    }

    /// Takes in the answers to one ask, and says when the next one is due.
    pub(super) fn told_quota(
        &mut self,
        core: &OrtziCore,
        number: u64,
        said: Vec<(String, Vec<Said>)>,
    ) {
        let Some(step) = self.quota.asking.filter(|_| number == self.quota.number) else {
            return;
        };
        self.quota.asking = None;
        // Read before the shells hear of the answers.
        let asked_ms = core.now_ms();
        let waits = core.update(|world, _, _| {
            world.quotas.take(&self.profiles, said);
            if step == Step::Last {
                world.quotas.give_up();
            }
            !world.quotas.waiting().is_empty()
        });
        let after = match step {
            Step::First => Some((Step::Again, self.timing.quota_again)),
            Step::Again if waits => Some((Step::Last, self.timing.quota_last)),
            Step::Again | Step::Last => None,
        };
        self.quota.next = after.map(|(step, wait)| (step, asked_ms + wait.as_millis() as i64));
        self.age_quota(core);
    }

    fn age_quota(&mut self, core: &OrtziCore) {
        self.quota.ages_ms = core.update(|world, _, now_ms| world.quotas.next_change(now_ms));
    }
}
