//! What runs in the background for a conversation: the processes and the sub-agents that the
//! gateway lists for an attached session. No event tells how a process ends, so the lists are read
//! again when something may have changed, and on a timer while an open chat has tasks.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;

use crate::view::{Task, TaskKind};

/// How long an open chat with tasks goes without a reading. The official app takes the same.
pub(super) const POLL: Duration = Duration::from_secs(5);
/// The least time between two readings of one conversation: a turn can end many tools in a row.
pub(super) const GAP: Duration = Duration::from_secs(1);
/// The most characters of a title.
const TITLE: usize = 80;
/// The most characters of a command in `process.list`: one that is this long may be cut.
const LISTED: usize = 200;
const CUT: char = '…';
/// The tool whose calls start processes.
const TERMINAL: &str = "terminal";
const RUNNING: &str = "running";
/// The status with which the gateway answers a kill that did not work.
const FAILED: &str = "error";
/// A sub-agent that waits for its turn is work that is not over.
const QUEUED: &str = "queued";

/// One call of the terminal tool, as a transcript row or a tool event tells it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Call {
    pub command: String,
    /// The process that it left running, which only the end of the call names.
    pub process_id: Option<String>,
}

impl Call {
    pub fn of(tool: &str, args: Option<&Value>, result: Option<&Value>) -> Option<Call> {
        let command = args.filter(|_| tool == TERMINAL)?["command"].as_str()?;
        let process_id = result.and_then(|result| result["session_id"].as_str());
        Some(Call {
            command: command.to_string(),
            process_id: process_id.map(str::to_string),
        })
    }
}

/// The commands of one conversation that the list of processes would cut.
#[derive(Default)]
pub(crate) struct Commands {
    known: BTreeSet<String>,
    /// Process id → its command.
    of_process: HashMap<String, String>,
}

impl Commands {
    pub fn learn(&mut self, call: Call) {
        if call.command.chars().count() < LISTED {
            return;
        }
        if let Some(id) = call.process_id {
            self.of_process.insert(id, call.command.clone());
        }
        self.known.insert(call.command);
    }

    /// Gives the processes their whole command, where it is known.
    pub fn complete(&self, tasks: &mut [Task]) {
        for task in tasks.iter_mut().filter(|t| t.kind == TaskKind::Process) {
            let found = self.of_process.get(&task.id).or_else(|| {
                let start = task.detail.strip_suffix(CUT).filter(|_| task.detail_cut)?;
                let mut fits = self.known.iter().filter(|c| c.starts_with(start));
                // Two that fit: which of them runs is not known.
                fits.next().filter(|_| fits.next().is_none())
            });
            if let Some(command) = found {
                task.detail.clone_from(command);
                task.detail_cut = false;
            }
        }
    }
}

/// What came of the order to stop a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stopped {
    /// The gateway took the order, or the task has ended already.
    Taken,
    Failed,
    /// The task runs and the gateway does not let this connection stop it.
    NotHere,
}

/// What `process.kill` and `subagent.interrupt` answer, together.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct Ordered {
    /// Of a process.
    status: String,
    /// Of a sub-agent.
    found: bool,
}

impl Ordered {
    pub fn taken(&self, kind: TaskKind) -> bool {
        match kind {
            TaskKind::Process => self.status != FAILED,
            TaskKind::Subagent => self.found,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct Processes {
    processes: Vec<Process>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Process {
    session_id: String,
    command: String,
    status: String,
    uptime_seconds: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct Subagents {
    subagents: Vec<Subagent>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct Subagent {
    pub subagent_id: String,
    pub goal: String,
    status: String,
    /// Seconds since 1970.
    pub started_at: f64,
    /// The subagent that started it. One that the bot of the conversation started has none.
    parent_id: Option<String>,
    pub delegation_id: Option<String>,
}

impl Processes {
    pub fn runs(&self, id: &str) -> bool {
        let mut running = self.processes.iter().filter(|p| p.status == RUNNING);
        running.any(|p| p.session_id == id)
    }
}

impl Subagents {
    pub fn runs(&self, id: &str) -> bool {
        let mut running = self.subagents.iter().filter(|s| s.runs());
        running.any(|s| s.subagent_id == id)
    }

    /// Those that the bot of the conversation started itself, and that run.
    pub fn own(&self) -> impl Iterator<Item = &Subagent> {
        let own = self.subagents.iter().filter(|s| s.parent_id.is_none());
        own.filter(|s| s.runs())
    }
}

impl Subagent {
    /// Its place among the tasks of its call, which only its id says on every gateway.
    pub fn index(&self) -> usize {
        let place = self.subagent_id.split('-').nth(1);
        place.and_then(|n| n.parse().ok()).unwrap_or_default()
    }

    fn runs(&self) -> bool {
        matches!(self.status.as_str(), "" | RUNNING | QUEUED)
    }
}

/// The tasks of one reading, the oldest first. `held` are those shown: a list that could not be
/// read keeps its own, and a process keeps the start that was first worked out for it, and its
/// whole command once that was found.
pub(crate) fn read(
    processes: Option<Processes>,
    subagents: Option<Subagents>,
    held: &[Task],
    now_ms: i64,
) -> Vec<Task> {
    let kept = |kind: TaskKind| held.iter().filter(move |t| t.kind == kind).cloned();
    let mut tasks: Vec<Task> = match processes {
        None => kept(TaskKind::Process).collect(),
        Some(listed) => listed
            .processes
            .into_iter()
            .filter(|p| p.status == RUNNING)
            .map(|p| {
                let first = kept(TaskKind::Process).find(|t| t.id == p.session_id);
                let worked_out = || now_ms - (p.uptime_seconds * 1000.0) as i64;
                let started_ms = first.as_ref().map_or_else(worked_out, |t| t.started_ms);
                let found = first.filter(|t| !t.detail_cut && t.detail.starts_with(&p.command));
                let cut = found.is_none() && p.command.chars().count() >= LISTED;
                Task {
                    started_ms,
                    title: title(&p.command),
                    detail: match found {
                        Some(found) => found.detail,
                        None if cut => format!("{}{CUT}", p.command),
                        None => p.command,
                    },
                    detail_cut: cut,
                    kind: TaskKind::Process,
                    id: p.session_id,
                    can_stop: true,
                }
            })
            .collect(),
    };
    match subagents {
        None => tasks.extend(kept(TaskKind::Subagent)),
        Some(listed) => tasks.extend(listed.subagents.into_iter().filter(Subagent::runs).map(
            |s| {
                Task {
                    started_ms: super::map::millis(s.started_at),
                    title: title(&s.goal),
                    detail: s.goal,
                    detail_cut: false,
                    kind: TaskKind::Subagent,
                    // One that the gateway would not stop before stays so.
                    can_stop: kept(TaskKind::Subagent)
                        .find(|t| t.id == s.subagent_id)
                        .is_none_or(|t| t.can_stop),
                    id: s.subagent_id,
                }
            },
        )),
    }
    tasks.sort_by(|a, b| (a.started_ms, &a.id).cmp(&(b.started_ms, &b.id)));
    tasks
}

fn title(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    if line.chars().count() <= TITLE {
        return line.to_string();
    }
    let mut cut: String = line.chars().take(TITLE - 1).collect();
    cut.push(CUT);
    cut
}

/// Which conversations are to be read, and when. The same goes for the bots, of which it is read
/// where their subagents run.
#[derive(Default)]
pub(crate) struct Reads {
    /// Conversation → the live session that carries it on this connection.
    live: HashMap<String, String>,
    /// Something happened that may have started or ended a task.
    due: HashSet<String>,
    /// Asked and not answered.
    out: HashSet<String>,
    asked: HashMap<String, Instant>,
    /// Their last reading found something.
    running: HashSet<String>,
}

impl Reads {
    /// A new connection knows nothing of the sessions of the one before.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn attached(&mut self, conversation_id: &str, live_id: &str) {
        self.live
            .insert(conversation_id.to_string(), live_id.to_string());
    }

    /// A conversation that is let go is read no more.
    pub fn forget(&mut self, conversation_id: &str) {
        self.live.remove(conversation_id);
        self.due.remove(conversation_id);
        self.out.remove(conversation_id);
        self.asked.remove(conversation_id);
        self.running.remove(conversation_id);
    }

    /// The live session under which the tasks of this conversation are listed.
    pub fn live_id(&self, conversation_id: &str) -> Option<&str> {
        self.live.get(conversation_id).map(String::as_str)
    }

    pub fn stirred(&mut self, conversation_id: &str) {
        self.due.insert(conversation_id.to_string());
    }

    /// The conversations that something happened to and that can be asked now.
    pub fn changed(&mut self, now: Instant, gap: Duration) -> Vec<String> {
        let ready: Vec<String> = self
            .due
            .iter()
            .filter(|id| !self.out.contains(*id) && self.waited(id, now, gap))
            .cloned()
            .collect();
        for id in &ready {
            self.due.remove(id);
        }
        ready
    }

    /// The conversations with tasks whose turn has come again.
    pub fn polled(&mut self, now: Instant, poll: Duration) -> Vec<String> {
        let ready: Vec<String> = self
            .running
            .iter()
            .filter(|id| !self.out.contains(*id) && self.waited(id, now, poll))
            .cloned()
            .collect();
        // Also one that nobody looks at waits this long to be considered again.
        for id in &ready {
            self.asked.insert(id.clone(), now);
        }
        ready
    }

    /// The live session to ask; the conversation counts as asked from here.
    pub fn ask(&mut self, conversation_id: &str, now: Instant) -> Option<String> {
        let live_id = self.live.get(conversation_id)?.clone();
        self.asked(conversation_id, now);
        Some(live_id)
    }

    /// It counts as asked from here.
    pub fn asked(&mut self, id: &str, now: Instant) {
        self.out.insert(id.to_string());
        self.asked.insert(id.to_string(), now);
    }

    /// The reading failed: what the last one found stands.
    pub fn failed(&mut self, id: &str) {
        self.out.remove(id);
    }

    pub fn answered(&mut self, conversation_id: &str, running: bool) {
        self.out.remove(conversation_id);
        if running {
            self.running.insert(conversation_id.to_string());
        } else {
            self.running.remove(conversation_id);
        }
    }

    fn waited(&self, conversation_id: &str, now: Instant, gap: Duration) -> bool {
        let asked = self.asked.get(conversation_id);
        asked.is_none_or(|at| now.duration_since(*at) >= gap)
    }
}
