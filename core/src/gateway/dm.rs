//! The side of the bot that writes to another one. Its tool `message_agent` starts a background
//! process that delivers the message, and the gateway hands what that process printed back as
//! the end of a process (Hermes 1.0.5 and 1.1.2, `bots/dm_delivery.py`). Also the rule of the
//! official app for when an answer says who it replies to.

use std::collections::HashSet;

use serde_json::Value;

use super::notes::Peer;
use crate::state::Bot;

/// The tool by which a bot writes to another one, and the argument that names it.
pub(super) const MESSAGE_TOOL: &str = "message_agent";
pub(super) const TARGET: &str = "target";

/// The script that delivers, under its name and the one an older gateway gave it.
const RUNNERS: [&str; 2] = ["dm_delivery.py", "bot_mode_dm.py"];
/// Its three jobs: one delivery, the wait for another machine, and several deliveries.
const RUN_DELIVERY: &str = " --run-delivery ";
const WAIT_REPLY: &str = " --wait-reply ";
const FAN_OUT: &str = " --fan-out ";

/// What stands before the command and before the output in the end of a process.
const COMMAND: &str = "Command: ";
const OUTPUT: &str = "\nOutput:\n";
/// What stands before an output of which only the end is left.
const CUT: &str = "...(first ";

/// The command of a delivery to a registered gateway of another install, which prints the answer
/// as it is.
const PEER_DELIVERY: &str = " peer dm ";
/// What such a command prints in the place of an answer.
const NO_PEER_REPLY: &str = "(no reply)";
const PEER_NOTICE: &str = "Peer '";
/// What the wait for another machine prints before the answer, and in the place of an empty one.
const REPLY_FROM: &str = "Reply from ";
const EMPTY_REPLY: &str = "(empty reply)";

/// The handle of the bot whose profile is `default`.
const DEFAULT_HANDLE: &str = "hermes";
const DEFAULT_PROFILE: &str = "default";

/// What came of one message to another bot.
pub(super) struct Answer {
    /// Whom it was sent to, as the delivery names it.
    pub to: String,
    /// `None`: no answer came back.
    pub reply: Option<String>,
}

/// The job of the runner that a command starts, and what follows it.
fn job(command: &str) -> Option<(&'static str, &str)> {
    [RUN_DELIVERY, WAIT_REPLY, FAN_OUT].iter().find_map(|job| {
        let (runner, args) = command.split_once(job)?;
        let runner = runner.trim_end_matches(['\'', '"']);
        let runs = RUNNERS.iter().any(|name| runner.ends_with(name));
        runs.then_some((*job, args))
    })
}

/// The last line of an output that is a JSON object: what else the process wrote comes before it.
fn report(output: &str) -> Option<Value> {
    output.lines().rev().find_map(|line| {
        let value: Value = serde_json::from_str(line.trim()).ok()?;
        value.is_object().then_some(value)
    })
}

fn said(reply: &str) -> Option<String> {
    Some(reply.trim().to_string()).filter(|r| !r.is_empty())
}

/// What one end of a background process says about messages to other bots. `None`: it was no
/// delivery, or too little of its output is left to tell. `ok`: it exited with 0.
pub(super) fn answers(end: &str, ok: bool) -> Option<Vec<Answer>> {
    let (head, output) = end.split_once(OUTPUT)?;
    let command = head.lines().find_map(|line| line.strip_prefix(COMMAND))?;
    let (job, args) = job(command)?;
    let output = output.trim_end();
    let output = output.strip_suffix(']').unwrap_or(output).trim();
    if output.starts_with(CUT) {
        return None;
    }
    let one = |to: &str, reply| {
        Some(vec![Answer {
            to: to.to_string(),
            reply,
        }])
    };
    match job {
        RUN_DELIVERY => match args.split_once(PEER_DELIVERY) {
            Some((_, to)) => {
                let answered = ok && output != NO_PEER_REPLY && !output.starts_with(PEER_NOTICE);
                one(to.trim(), said(output).filter(|_| answered))
            }
            None => {
                let (_, to) = args.rsplit_once(" -p ")?;
                let report = report(output);
                let reply = report.as_ref().and_then(|r| r["reply"].as_str());
                one(to.trim(), reply.and_then(said))
            }
        },
        WAIT_REPLY => {
            // `<file> '<whom>' <seconds>`.
            let to = args.rsplit('\'').nth(1)?;
            let reply = output
                .strip_prefix(REPLY_FROM)
                .and_then(|rest| rest.split_once(":\n"))
                .map(|(_, reply)| reply)
                .filter(|reply| ok && reply.trim() != EMPTY_REPLY);
            one(to, reply.and_then(said))
        }
        _ => {
            let report = report(output)?;
            let entries = report["replies"].as_array()?;
            let answers = entries.iter().filter_map(|entry| {
                Some(Answer {
                    to: entry["to"].as_str()?.to_string(),
                    reply: entry["reply"].as_str().and_then(said),
                })
            });
            Some(answers.collect())
        }
    }
}

/// The bot that a delivery names, as this app shows it; else its name in the delivery.
pub(super) fn shown(bots: &[Bot], to: &str) -> String {
    // `@name`, `@name on <machine>` or `<peer>/<name>`.
    let name = to.trim().trim_start_matches('@');
    let name = name.split(" on ").next().unwrap_or(name);
    let name = name.rsplit('/').next().unwrap_or(name);
    let find = |id: &str| bots.iter().find(|b| b.id.eq_ignore_ascii_case(id));
    let default = || find(DEFAULT_PROFILE).filter(|_| name == DEFAULT_HANDLE);
    find(name)
        .or_else(default)
        .map_or_else(|| name.to_string(), |b| b.name.clone())
}

/// The name of the bot that sent a message: the one the gateway signed it with, which is the
/// sender's title or display name. A bot with neither signs with its handle, and shows under the
/// name it has here.
pub(super) fn sender(bots: &[Bot], peer: &Peer) -> String {
    match peer.handle {
        Some(handle) if handle != peer.from => peer.from.to_string(),
        _ => shown(bots, peer.from),
    }
}

/// A name of a bot in the form in which two of them are compared.
fn key(agent: &str) -> String {
    let agent = agent.trim();
    let agent = agent.strip_prefix('@').unwrap_or(agent);
    // Without the machine of a bot of another one.
    let agent = agent.split('@').next().unwrap_or(agent);
    agent.rsplit('/').next().unwrap_or(agent).to_lowercase()
}

fn keys(peer: &Peer) -> impl Iterator<Item = String> {
    [Some(peer.from), peer.handle]
        .into_iter()
        .flatten()
        .map(key)
}

/// The bots that this one wrote to, and has not heard from since, after he last spoke.
#[derive(Default)]
pub(super) struct Asked(HashSet<String>);

impl Asked {
    /// A call of `message_agent`. A target may be a list.
    pub fn wrote_to(&mut self, target: &str) {
        let all = std::iter::once(target).chain(target.split(','));
        self.0.extend(all.map(key));
    }

    pub fn he_spoke(&mut self) {
        self.0.clear();
    }

    /// Who the answer to a message of another bot says it replies to: nobody, when it is the
    /// other one that answers.
    pub fn replies_to(&self, peer: &Peer, bots: &[Bot]) -> Option<String> {
        (!keys(peer).any(|k| self.0.contains(&k))).then(|| sender(bots, peer))
    }

    /// [`Self::replies_to`], and that bot has now been heard from.
    pub fn hear(&mut self, peer: &Peer, bots: &[Bot]) -> Option<String> {
        let to = self.replies_to(peer, bots);
        for key in keys(peer) {
            self.0.remove(&key);
        }
        to
    }
}
