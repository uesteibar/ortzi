//! The subagents that a bot starts with `delegate_task`: which call started each, and how it ended.
//!
//! A stored call says what was asked for, and neither whom it started nor how that went. The rest
//! comes from three sides: the events of an attached session, the list of what runs, and the notes
//! that the gateway writes into the conversation when a delegation is over (`rendering.py` of
//! Hermes 1.0.5, 1.1.2 and 1.1.3). All of them name a delegation and the place of a task in its call.
//! Which call a delegation came of is said by the end of the call; a history that does not hold
//! that is matched by the goals.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;

use super::map::FAILED_TURN;
use super::map::millis;
use super::notes::FOOTER;
use super::tasks;
use super::wire::Row;
use crate::pages::{self, Opened};
use crate::project;
use crate::view::{Item, ItemBody, Subagent, SubagentState};

/// The tool whose calls start subagents.
const DELEGATE: &str = "delegate_task";
/// The action that gives a finished subagent its next task. The other ones start nothing.
const CONTINUE: &str = "continue";
const SPAWN: &str = "spawn";

/// The most characters of what a subagent found in the event of its end.
const TOLD: usize = 500;

const ASSISTANT: &str = "assistant";
/// The display kind of what stands in the place of an answer that failed.
/// What the gateway puts in the place of the answer of one that was stopped.
const INTERRUPTED: &str = "Operation interrupted";

/// How each of the three notes on delegations opens.
const TASK_FAILED: &str = "[ASYNC DELEGATION TASK FAILED — ";
const BATCH_COMPLETE: &str = "[ASYNC DELEGATION BATCH COMPLETE — ";
const ONE_COMPLETE: &str = "[ASYNC DELEGATION COMPLETE — ";

/// The signs that open the part of one task in the note of a batch.
const TASK_OPENINGS: [&str; 3] = ["--- ✓ TASK ", "--- ✗ TASK ", "--- ⚠ TASK "];
const TASK_CLOSING: &str = ") ---";
const STATUS_OF_TASK: &str = "  (status=";
const NO_SUMMARY: &str = "(no summary — status=";
const PARTIAL: &str = "Partial output:\n";
const RESULT: &str = "\n--- RESULT ---\n";

/// The lines of the gateway's own after what a subagent found: each begins with the first and
/// holds the second.
const AFTER_FOUND: [(&str, &str); 7] = [
    ("Full live transcript (complete tool/assistant trace): ", ""),
    ("Checks it ran — ", ""),
    ("Files it changed (", "): "),
    ("Handed off to you: ", "You own it now"),
    ("Child left ", " background process(es) running"),
    ("Child's process ", " finished (exit code "),
    // The next note, of the end of a process.
    ("[IMPORTANT: Background process ", ""),
];
/// The same after a failure: advice to the model.
const AFTER_FAILURE: [(&str, &str); 6] = [
    ("This failure (", " repeats for the same task "),
    ("This model's provider refused the task (", ""),
    ("Last transcript tail:", ""),
    ("Not resumed automatically any more;", ""),
    ("Subagent ", " Do not re-dispatch it: "),
    ("Last persisted unit status: ", ""),
];
/// What the gateway adds to the words of a subagent, from here to their end.
const ADDED: [&str; 4] = [
    "[subagent stopped before finishing (",
    "──────── [SUMMARY TRUNCATED] ────────",
    "[NOTE: subagent modified files the parent previously read",
    "[steer did not land — the subagent finished before",
];
/// Before the words of one that ran out of turns, or stopped before it was done, each on a line of
/// its own.
const CUT_SHORT: [&str; 2] = [
    "[TRUNCATED — subagent hit its iteration cap;",
    "[INCOMPLETE — subagent stopped before finishing;",
];
/// The frame that marks the words in a note as a report, from Hermes 1.1.3: how it opens, up to
/// the blank line before the words, and how it closes.
const FRAME: &str = "<subagent_result>\nSelf-reported output of a subagent; ";
const FRAME_END: &str = "\n</subagent_result>";
/// The line before the words of one whose answer broke the schema asked of it, and how the errors
/// begin that stand in a frame of their own after it.
const SCHEMA: &str = "SCHEMA: invalid — ";
const SCHEMA_ERRORS: &str = "Schema errors:\n";
/// What the gateway puts in the place of the words of a subagent that was stopped.
const IN_THEIR_PLACE: [&str; 8] = [
    INTERRUPTED,
    "Stopped by the user before it finished.",
    "Stopped by you (delegate_task action='stop') before it finished.",
    // One that never started.
    "Stopped before it started.",
    "Stopped while it was starting, before its first turn.",
    "Stopped while waiting for the batch's shared prompt cache",
    "Parent agent interrupted before this task started",
    "The delegation could not be launched",
];
/// In the middle of words that were too long for the bot.
const OMITTED: &str = "[... middle omitted — see footer ...]";

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn filled(text: &str) -> Option<String> {
    Some(text.trim().to_string()).filter(|text| !text.is_empty())
}

/// The id of the delegation that a unit of it belongs to: the gateway numbers the units of a call
/// that reports in parts.
fn delegation(unit: &str) -> &str {
    match unit.rsplit_once('-') {
        Some((whole, part)) if part.parse::<u32>().is_ok() => whole,
        _ => unit,
    }
}

/// One call that starts subagents.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Delegation {
    pub call_id: String,
    pub at_ms: i64,
    tasks: Vec<Given>,
    /// The finished subagent that this call gives its next task.
    continues: Option<String>,
    /// Set for a call that opens a page and starts nobody.
    pub opened: Option<Opened>,
}

/// What one subagent was given.
#[derive(Debug, Clone, PartialEq)]
struct Given {
    goal: String,
    context: Option<String>,
}

impl Given {
    fn of(goal: &Value, context: &Value) -> Option<Given> {
        Some(Given {
            goal: filled(goal.as_str()?)?,
            context: context.as_str().and_then(filled),
        })
    }
}

impl Delegation {
    pub fn of(tool: &str, args: &Value, call_id: Option<&str>, at_ms: i64) -> Option<Delegation> {
        let call_id = call_id.filter(|id| !id.is_empty())?;
        if let Some(opened) = pages::opened(tool, args) {
            return Some(Delegation {
                call_id: call_id.to_string(),
                at_ms,
                tasks: Vec::new(),
                continues: None,
                opened: Some(opened),
            });
        }
        if tool != DELEGATE {
            return None;
        }
        let action = args["action"].as_str().unwrap_or(SPAWN);
        let continues = (action == CONTINUE).then(|| args["subagent_id"].as_str());
        let tasks = match action {
            SPAWN => {
                // A small model writes the list as a text.
                let written = args["tasks"].as_str();
                let read = written.and_then(|text| serde_json::from_str::<Value>(text).ok());
                let listed = read.as_ref().unwrap_or(&args["tasks"]).as_array();
                match listed.filter(|tasks| !tasks.is_empty()) {
                    Some(tasks) => tasks
                        .iter()
                        .map(|task| Given::of(&task["goal"], &task["context"]))
                        .collect::<Option<Vec<_>>>()?,
                    None => vec![Given::of(&args["goal"], &args["context"])?],
                }
            }
            CONTINUE => vec![Given::of(&args["message"], &Value::Null)?],
            _ => return None,
        };
        Some(Delegation {
            call_id: call_id.to_string(),
            at_ms,
            tasks,
            continues: continues.flatten().map(str::to_string),
            opened: None,
        })
    }

    /// The call that a tool row holds.
    pub fn of_row(row: &Row) -> Option<Delegation> {
        let at_ms = row.timestamp.map(millis).unwrap_or_default();
        let args = row.args.as_ref()?;
        Self::of(
            row.name.as_deref()?,
            args,
            row.tool_call_id.as_deref(),
            at_ms,
        )
    }

    fn child(&self, index: usize) -> String {
        format!("{}:{index}", self.call_id)
    }

    /// Its subagents, with nothing said yet of how they are: [`Subagents::tell`] does.
    pub fn subagents(&self) -> Vec<Subagent> {
        let given = self.tasks.iter().enumerate();
        given
            .map(|(index, task)| Subagent {
                id: self.child(index),
                goal: one_line(&task.goal),
                task: match &task.context {
                    Some(context) => format!("{}\n\n{context}", task.goal),
                    None => task.goal.clone(),
                },
                state: SubagentState::Ended,
                started_ms: self.at_ms,
                ended_ms: None,
                found: None,
                parts: Vec::new(),
            })
            .collect()
    }

    /// The item of a place that begins with this call.
    pub fn item(&self) -> Item {
        if let Some(opened) = &self.opened {
            return Item {
                id: format!("p:{}", self.call_id),
                time_ms: self.at_ms,
                body: ItemBody::Page {
                    page: opened.page.clone(),
                },
            };
        }
        Item {
            id: format!("d:{}", self.call_id),
            time_ms: self.at_ms,
            body: project::subagents(self.subagents()),
        }
    }

    fn asks_for(&self, index: usize, goal: &str) -> bool {
        let given = self.tasks.get(index);
        given.is_some_and(|task| one_line(&task.goal) == one_line(goal))
    }
}

/// How a subagent ended.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct End {
    state: SubagentState,
    took_ms: Option<i64>,
    /// Why it failed.
    reason: Option<String>,
    found: Option<String>,
}

impl End {
    fn unknown() -> End {
        End {
            state: SubagentState::Ended,
            took_ms: None,
            reason: None,
            found: None,
        }
    }

    fn of(status: &str, seconds: Option<f64>, reason: Option<&str>, found: Option<&str>) -> End {
        let state = match status {
            "completed" | "success" => SubagentState::Finished,
            "interrupted" | "cancelled" => SubagentState::Stopped,
            "failed" | "error" | "timeout" | "stalled" | "rejected" | "blocked" => {
                SubagentState::Failed
            }
            _ => SubagentState::Ended,
        };
        End {
            state,
            took_ms: seconds.map(millis),
            reason: reason
                .and_then(filled)
                .filter(|_| state == SubagentState::Failed),
            found: found
                .and_then(|found| filled(&its_words(found)))
                .filter(|words| {
                    state != SubagentState::Stopped
                        || !IN_THEIR_PLACE.iter().any(|said| words.starts_with(said))
                }),
        }
    }

    /// The two together: what a note says counts more than what was heard.
    fn over(self, heard: Option<&End>) -> End {
        let Some(heard) = heard.cloned() else {
            return self;
        };
        End {
            state: match self.state {
                SubagentState::Ended => heard.state,
                state => state,
            },
            took_ms: self.took_ms.or(heard.took_ms),
            reason: self.reason.or(heard.reason),
            found: self.found.or(heard.found),
        }
    }

    /// What its row opens to.
    fn shown(&self) -> Option<String> {
        match (&self.reason, &self.found) {
            (Some(reason), Some(found)) if one_line(found).starts_with(&one_line(reason)) => {
                Some(found.clone())
            }
            (Some(reason), Some(found)) => Some(format!("{reason}\n\n{found}")),
            (reason, found) => found.clone().or_else(|| reason.clone()),
        }
    }
}

/// What stands in a frame that the text begins with, and what follows it.
fn framed(text: &str) -> Option<(&str, &str)> {
    let (_, inside) = text.strip_prefix(FRAME)?.split_once("\n\n")?;
    // The gateway changes a closing tag that a subagent writes: the first one is the frame's.
    Some(inside.split_once(FRAME_END).unwrap_or((inside, "")))
}

fn after_line(text: &str) -> &str {
    text.split_once('\n').map_or("", |(_, rest)| rest)
}

/// What a subagent wrote, without what the gateway put around and into it.
fn its_words(text: &str) -> String {
    let mut text = text.trim();
    if text.starts_with(SCHEMA) {
        text = after_line(text);
        if let Some((errors, rest)) = framed(text)
            && errors.starts_with(SCHEMA_ERRORS)
        {
            text = rest.trim_start();
        }
    }
    if CUT_SHORT.iter().any(|line| text.starts_with(line)) {
        text = after_line(text);
    }
    // What follows the frame is the gateway's.
    if let Some((words, _)) = framed(text) {
        text = words;
    }
    for added in ADDED {
        text = text.find(added).map_or(text, |at| &text[..at]);
    }
    text.trim().replace(OMITTED, "…")
}

/// What a note says of one subagent.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Report {
    delegation: String,
    /// Its place among the tasks of the call.
    index: usize,
    goal: String,
    end: End,
}

/// The part of a text before the first line that is one of these.
fn before<'a>(text: &'a str, lines: &[(&str, &str)]) -> &'a str {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let is_one =
            |(start, holds): &(&str, &str)| line.starts_with(start) && line.contains(holds);
        if lines.iter().any(is_one) {
            return &text[..at];
        }
        at += line.len();
    }
    text
}

/// What stands between two marks of a text.
fn between<'a>(text: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(from)?;
    Some(rest.split_once(to).map_or(rest, |(found, _)| found))
}

/// The number that a text begins with.
fn number(text: &str) -> Option<f64> {
    let end = text.find(|c: char| c != '.' && !c.is_ascii_digit());
    text[..end.unwrap_or(text.len())].parse().ok()
}

/// "2/3", as the place among the tasks.
fn place(text: &str) -> Option<usize> {
    text.split_once('/')?
        .0
        .parse::<usize>()
        .ok()?
        .checked_sub(1)
}

/// What the notes in a message of the gateway say of subagents. It can hold several, one after
/// another. Empty for every other message.
pub(crate) fn reports(text: &str) -> Vec<Report> {
    let text = text.trim();
    let text = text.strip_suffix(FOOTER).unwrap_or(text);
    let mut starts = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let openings = [TASK_FAILED, BATCH_COMPLETE, ONE_COMPLETE];
        if openings.iter().any(|opening| line.starts_with(opening)) {
            starts.push(at);
        }
        at += line.len();
    }
    let ends = starts.iter().skip(1).copied().chain([text.len()]);
    let notes = starts.iter().zip(ends).map(|(from, to)| &text[*from..to]);
    notes
        .flat_map(|note| {
            if let Some(note) = note.strip_prefix(TASK_FAILED) {
                failure(note).into_iter().collect()
            } else if let Some(note) = note.strip_prefix(BATCH_COMPLETE) {
                batch(note)
            } else if let Some(note) = note.strip_prefix(ONE_COMPLETE) {
                one(note).into_iter().collect()
            } else {
                Vec::new()
            }
        })
        .collect()
}

/// The early word on one that failed while the others of its unit still run.
fn failure(note: &str) -> Option<Report> {
    let (title, rest) = note.split_once("]\n")?;
    let (unit, task) = title.split_once(", task ")?;
    let status = between(rest, "\nStatus: ", "\n")?;
    let (status, took) = status.split_once("   Duration: ").unwrap_or((status, ""));
    let error = between(rest, "\nError: ", "\n");
    Some(Report {
        delegation: delegation(unit).to_string(),
        index: place(task)?,
        goal: between(rest, "\nTask: ", "\nStatus: ")?.to_string(),
        end: End::of(status, number(took), error, None),
    })
}

/// The results of a unit, a part for each of its subagents.
fn batch(note: &str) -> Vec<Report> {
    let Some((unit, _)) = note.split_once("]\n") else {
        return Vec::new();
    };
    // Where the part of each begins, by its place. A line that breaks the order is not the
    // gateway's: a subagent can quote such a note.
    let mut parts: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    for line in note.split_inclusive('\n') {
        let opened = TASK_OPENINGS.iter().find_map(|o| line.strip_prefix(o));
        if let Some(index) = opened.and_then(place)
            && parts.last().is_none_or(|(last, _)| *last < index)
        {
            parts.push((index, at));
        }
        at += line.len();
    }
    let ends = parts.iter().skip(1).map(|(_, at)| *at).chain([note.len()]);
    let parts = parts.iter().zip(ends);
    parts
        .filter_map(|((index, from), to)| {
            // The goal has as many lines as it was given.
            let (head, body) = note[*from..to].split_once(TASK_CLOSING)?;
            let (goal, told) = head.split_once(STATUS_OF_TASK)?;
            let mut told = told.split(", ");
            let status = told.next()?;
            let seconds = told.find_map(|word| number(word.strip_suffix('s')?));
            let done = End::of(status, None, None, None).state == SubagentState::Finished;
            let mut body = before(body.trim_start(), &AFTER_FOUND);
            if !done {
                body = before(body, &AFTER_FAILURE);
            }
            let (reason, found) = if let Some(error) = body.strip_prefix(NO_SUMMARY) {
                let error = error.trim_end().strip_suffix(')').unwrap_or(error);
                (error.split_once(": ").map(|(_, error)| error), None)
            } else if done {
                (None, Some(body))
            } else {
                let (error, found) = body.split_once(PARTIAL).unwrap_or((body, ""));
                let error = error.trim_end().strip_suffix(')');
                let error = error.and_then(|error| error.split_once(": "));
                (error.map(|(_, error)| error), Some(found))
            };
            Some(Report {
                delegation: delegation(unit).to_string(),
                index: *index,
                goal: goal
                    .split_once(": ")
                    .map_or("", |(_, goal)| goal)
                    .to_string(),
                end: End::of(status, seconds, reason, found),
            })
        })
        .collect()
}

/// The form that a single subagent has in an older history.
fn one(note: &str) -> Option<Report> {
    let (unit, rest) = note.split_once("]\n")?;
    let (head, body) = rest.split_once(RESULT)?;
    let goal = between(head, "\nOriginal goal: ", "\nRole: ")?;
    let goal = before(goal, &[("Context you provided: ", ""), ("Toolsets: ", "")]);
    let status = between(head, "\nStatus: ", "   ")?;
    let seconds = between(head, "   Duration: ", "s").and_then(number);
    let done = End::of(status, None, None, None).state == SubagentState::Finished;
    let (reason, found) = if done {
        (None, Some(body))
    } else {
        let (error, found) = body.split_once(PARTIAL).unwrap_or((body, ""));
        let error = before(error, &AFTER_FAILURE).split_once('\n');
        (error.map(|(_, error)| error), Some(found))
    };
    Some(Report {
        delegation: delegation(unit).to_string(),
        index: 0,
        goal: goal.to_string(),
        end: End::of(status, seconds, reason, found),
    })
}

/// What an event says of one subagent. The end of one has a status.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct News {
    subagent_id: String,
    delegation_id: Option<String>,
    parent_id: Option<String>,
    task_index: usize,
    goal: String,
    status: Option<String>,
    summary: Option<String>,
    preview: Option<String>,
    duration_seconds: Option<f64>,
}

impl News {
    /// A subagent of a subagent is none of this conversation.
    pub fn is_own(&self) -> bool {
        self.parent_id.is_none() && !self.subagent_id.is_empty()
    }
}

/// What the end of a call says: whom it started, or, when it waited for them, how they ended.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Dispatched {
    delegation_id: Option<String>,
    results: Vec<Joined>,
    /// The tasks that no subagent was started for.
    refused: Vec<Refused>,
    error: Option<Value>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Joined {
    task_index: usize,
    subagent_id: Option<String>,
    status: String,
    summary: Option<String>,
    error: Option<String>,
    duration_seconds: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Refused {
    task_index: usize,
}

impl Dispatched {
    /// `result`: as the event holds it, which is a text.
    pub fn of(result: Option<&Value>) -> Dispatched {
        let read = match result {
            Some(Value::String(text)) => serde_json::from_str(text).ok(),
            Some(value) => Dispatched::deserialize(value).ok(),
            None => None,
        };
        read.unwrap_or_default()
    }
}

/// `session.transcript` of a subagent.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Told {
    available: bool,
    running: bool,
    rows: Vec<Row>,
}

/// What this device heard of one subagent.
struct Heard {
    subagent_id: String,
    goal: String,
    started_ms: i64,
    /// When it last said that it runs.
    at: Instant,
    /// Since when the list of what runs is without it, though no end was heard.
    gone: Option<Instant>,
    end: Option<End>,
    /// What its end said is only the start of what it found.
    cut: bool,
    /// Its own conversation was asked for the rest.
    asked: bool,
}

impl Heard {
    fn new(subagent_id: &str, goal: &str, started_ms: i64, at: Instant) -> Heard {
        Heard {
            subagent_id: subagent_id.to_string(),
            goal: goal.to_string(),
            started_ms,
            at,
            gone: None,
            end: None,
            cut: false,
            asked: false,
        }
    }
}

/// One thing that a conversation holds about subagents, in its order.
pub(crate) enum Step<'a> {
    Called(&'a Delegation),
    Reported(&'a [Report]),
}

/// A delegation, and the place of a task in its call.
type Place = (String, usize);

/// What is known of the subagents of one conversation.
#[derive(Default)]
pub(crate) struct Subagents {
    /// Delegation → the call that it came of, as this device heard it. What is found once stays.
    calls: HashMap<String, String>,
    /// The same as the notes tell it. An older page can hold a call that fits better.
    noted: HashMap<String, String>,
    heard: HashMap<Place, Heard>,
    /// What the notes say.
    reported: HashMap<Place, End>,
    /// The subagents of calls that the gateway refused. A history holds such a call like any
    /// other one.
    refused: HashSet<String>,
    /// The calls that have not ended.
    under_way: HashSet<String>,
    /// The list of what runs was read on this connection.
    listed: bool,
}

impl Subagents {
    /// A new connection has read no list, and a call may have ended unheard.
    pub fn connected(&mut self) {
        self.under_way.clear();
        self.listed = false;
    }

    pub fn called(&mut self, call: &Delegation) {
        self.under_way.insert(call.call_id.clone());
    }

    /// The turn is over, and its calls with it.
    pub fn turn_ended(&mut self) {
        self.under_way.clear();
    }

    /// The call has ended. When it started nobody, its subagents are over with nothing to say.
    pub fn dispatched(&mut self, call: &Delegation, said: Dispatched) {
        self.under_way.remove(&call.call_id);
        let nobody = said.delegation_id.is_none() && said.results.is_empty();
        if nobody && said.error.is_some() {
            let all = 0..call.tasks.len();
            self.refused.extend(all.map(|index| call.child(index)));
            return;
        }
        let refused = said.refused.iter().map(|task| call.child(task.task_index));
        self.refused.extend(refused);
        // A call that waited for them does not name its delegation: their events did.
        let joined = said.results.iter().find_map(|result| {
            let id = result.subagent_id.as_ref()?;
            let mut heard = self.heard.iter();
            heard.find(|(_, heard)| heard.subagent_id == *id)
        });
        let joined = joined.map(|((of, _), _)| of.clone());
        let named = said.delegation_id.as_deref().map(delegation);
        let of = named.map(str::to_string).or(joined);
        let of = of.or_else(|| (!said.results.is_empty()).then(|| call.call_id.clone()));
        let Some(of) = of else {
            return;
        };
        for result in said.results {
            let id = result.subagent_id.unwrap_or_default();
            let place = (of.clone(), result.task_index);
            let new = || Heard::new(&id, "", call.at_ms, Instant::now());
            let heard = self.heard.entry(place).or_insert_with(new);
            heard.end = Some(End::of(
                &result.status,
                result.duration_seconds,
                result.error.as_deref(),
                result.summary.as_deref(),
            ));
            heard.cut = false;
        }
        self.calls.insert(of, call.call_id.clone());
    }

    /// An event told of one, heard at `at`.
    pub fn hear(&mut self, news: News, at: Instant, now_ms: i64) {
        let of = news.delegation_id.as_deref().unwrap_or(&news.subagent_id);
        let place = (delegation(of).to_string(), news.task_index);
        let seconds = news.duration_seconds;
        let since = seconds.filter(|_| news.status.is_some()).map(millis);
        let heard = self.heard.entry(place).or_insert_with(|| {
            let started_ms = now_ms - since.unwrap_or_default();
            Heard::new(&news.subagent_id, &news.goal, started_ms, at)
        });
        let Some(status) = news.status else {
            heard.at = heard.at.max(at);
            return;
        };
        let summary = news.summary.as_deref().filter(|text| !text.is_empty());
        let preview = news.preview.as_deref();
        let took = seconds.or(Some((now_ms - heard.started_ms) as f64 / 1000.0));
        let reason = preview.filter(|_| summary.is_none());
        heard.end = Some(End::of(&status, took, reason, summary));
        heard.cut = summary.is_some_and(|text| text.chars().count() >= TOLD);
        heard.asked = false;
    }

    /// The list of what runs, as it was asked for at `asked`. `None`: it could not be read.
    pub fn list(&mut self, list: Option<&tasks::Subagents>, asked: Instant) {
        self.listed = true;
        let Some(list) = list else {
            return;
        };
        for one in list.own() {
            let of = one.delegation_id.as_deref().unwrap_or(&one.subagent_id);
            let place = (delegation(of).to_string(), one.index());
            let heard = self.heard.entry(place).or_insert_with(|| {
                let started_ms = millis(one.started_at);
                Heard::new(&one.subagent_id, &one.goal, started_ms, asked)
            });
            heard.gone = None;
            // It was given up too soon.
            if heard.end == Some(End::unknown()) {
                heard.end = None;
                heard.asked = false;
            }
        }
        for heard in self.heard.values_mut() {
            let runs = list.own().any(|one| one.subagent_id == heard.subagent_id);
            if heard.end.is_none() && !runs && heard.at < asked {
                heard.gone.get_or_insert_with(Instant::now);
            }
        }
    }

    /// Whether one is not known to have ended.
    pub fn run(&self) -> bool {
        self.heard.values().any(|heard| heard.end.is_none())
    }

    /// The subagents whose own conversation is to be read: those that are gone for `patience`
    /// with no word of their end, and those of whose words only the start came. Each is given
    /// once.
    pub fn unclear(&mut self, patience: Duration) -> Vec<String> {
        let unclear = self.heard.values_mut().filter(|heard| {
            let gone = heard.gone.is_some_and(|since| since.elapsed() >= patience);
            !heard.asked && (heard.end.is_none() && gone || heard.cut)
        });
        unclear
            .map(|heard| {
                heard.asked = true;
                heard.subagent_id.clone()
            })
            .collect()
    }

    /// What the own conversation of one says. `None`: it could not be read.
    pub fn told(&mut self, subagent_id: &str, told: Option<Told>) {
        let mut heard = self.heard.values_mut();
        let Some(heard) = heard.find(|h| h.asked && h.subagent_id == subagent_id) else {
            return;
        };
        let told = told.filter(|told| told.available);
        let last = told.as_ref().and_then(|told| told.rows.last());
        let last = last.filter(|row| row.role == ASSISTANT);
        let words = last.and_then(|row| row.text.as_deref()).unwrap_or_default();
        if let Some(end) = &mut heard.end {
            // The start of them is known: other words are not of this end.
            let start = end.found.as_deref().unwrap_or_default();
            if !start.is_empty() && words.trim().starts_with(start) {
                end.found = filled(&its_words(words));
            }
            heard.cut = false;
            return;
        }
        if told.as_ref().is_some_and(|told| told.running) {
            heard.gone = None;
            heard.asked = false;
            return;
        }
        let ended_ms = last.and_then(|row| row.timestamp).map(millis);
        let took = ended_ms.map(|end| (end - heard.started_ms).max(0) as f64 / 1000.0);
        let failed = last.is_some_and(|row| row.display_kind.as_deref() == Some(FAILED_TURN));
        heard.end = Some(if failed {
            let about = last.and_then(|row| row.display_metadata.as_ref());
            let error = about.and_then(|about| about.error.as_deref());
            End::of("failed", took, error, None)
        } else if words.starts_with(INTERRUPTED) {
            End::of("interrupted", took, None, None)
        } else if words.trim().is_empty() {
            End::unknown()
        } else {
            End::of("completed", took, None, Some(words))
        });
    }

    /// Goes through what the conversation holds, from its start, and finds the call of each
    /// delegation that no event named one for.
    pub fn follow<'a>(&mut self, steps: impl Iterator<Item = Step<'a>>) {
        self.reported.clear();
        self.noted.clear();
        let mut calls: Vec<&Delegation> = Vec::new();
        for step in steps {
            match step {
                Step::Called(call) => {
                    if calls.iter().all(|held| held.call_id != call.call_id) {
                        calls.push(call);
                    }
                }
                Step::Reported(reports) => {
                    for report in reports {
                        // The first one that fits is the one that waits the longest.
                        let found = self.find(&report.delegation, calls.iter(), |call| {
                            call.asks_for(report.index, &report.goal)
                        });
                        self.noted.extend(found);
                        let place = (report.delegation.clone(), report.index);
                        let before = self.reported.get(&place);
                        let end = report.end.clone().over(before);
                        self.reported.insert(place, end);
                    }
                }
            }
        }
        let mut unfound: Vec<(i64, Place, String, String)> = self
            .heard
            .iter()
            .filter(|((of, _), _)| self.call(of).is_none())
            .map(|(place, heard)| {
                let (goal, id) = (heard.goal.clone(), heard.subagent_id.clone());
                (heard.started_ms, place.clone(), goal, id)
            })
            .collect();
        // What runs came of the newest call that fits.
        unfound.sort_by(|a, b| b.cmp(a));
        for (_, (of, index), goal, id) in unfound {
            let found = self.find(&of, calls.iter().rev(), |call| {
                call.continues.as_ref() == Some(&id) || call.asks_for(index, &goal)
            });
            self.calls.extend(found);
        }
    }

    /// The call that a delegation came of.
    fn call(&self, delegation: &str) -> Option<&String> {
        self.calls
            .get(delegation)
            .or_else(|| self.noted.get(delegation))
    }

    /// The delegation with the first of these calls that fits and that no other one came of.
    /// `None` also when its call is known.
    fn find<'a, 'b: 'a>(
        &self,
        delegation: &str,
        mut calls: impl Iterator<Item = &'a &'b Delegation>,
        fits: impl Fn(&Delegation) -> bool,
    ) -> Option<(String, String)> {
        if self.call(delegation).is_some() {
            return None;
        }
        let taken = |call: &Delegation| {
            let mut taken = self.calls.values().chain(self.noted.values());
            taken.any(|id| *id == call.call_id)
        };
        let call = calls.find(|call| !taken(call) && fits(call))?;
        Some((delegation.to_string(), call.call_id.clone()))
    }

    /// Says of each subagent of an item how it is.
    pub fn tell(&self, body: &mut ItemBody) {
        let ItemBody::Subagents { subagents, .. } = body else {
            return;
        };
        let mut subagents = std::mem::take(subagents);
        for subagent in &mut subagents {
            let Some((call, index)) = subagent.id.rsplit_once(':') else {
                continue;
            };
            let mut calls = self.calls.iter().chain(&self.noted);
            let place = calls
                .find(|(_, id)| *id == call)
                .and_then(|(of, _)| Some((of.clone(), index.parse().ok()?)));
            let heard = place.as_ref().and_then(|place| self.heard.get(place));
            let said = place.as_ref().and_then(|place| self.reported.get(place));
            let ended = heard.and_then(|heard| heard.end.as_ref());
            let end = match said {
                Some(said) => said.clone().over(ended),
                None => match ended {
                    Some(end) => end.clone(),
                    None if self.refused.contains(&subagent.id) => End::unknown(),
                    None if heard.is_some() || self.under_way.contains(call) || !self.listed => {
                        subagent.state = SubagentState::Running;
                        continue;
                    }
                    None => End::unknown(),
                },
            };
            subagent.state = end.state;
            subagent.found = end.shown();
            subagent.ended_ms = end
                .took_ms
                .filter(|_| end.state != SubagentState::Ended)
                .map(|took| subagent.started_ms + took);
        }
        *body = project::subagents(subagents);
    }
}
