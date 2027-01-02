//! The messages of the gateway that Ortzi uses, written by hand. Every type takes unknown fields
//! and missing optional ones: the gateway grows.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use super::asked::{Asked, ConnectionSnapshot, OpenRequest};
use super::dm;
use super::engine::roster::Bots;
use super::map::millis;
use super::session::Change;
use super::subagents::{self, Delegation, Dispatched, News, Report};
use super::tasks::Call;
use crate::slash::{Catalog, Skill};
use crate::steps::Work;

/// The role of the row of a tool.
const TOOL: &str = "tool";
/// The role of the row of a message of his, and of a note of the gateway.
const USER: &str = "user";
const ASSISTANT: &str = "assistant";

/// Every JSON-RPC method the core calls. `contract/` is checked against this list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Hello,
    Capabilities,
    Profiles,
    Picture,
    ActiveSessions,
    Resume,
    Transcript,
    Submit,
    Redirect,
    Steer,
    ReplaceQueued,
    Cancel,
    ResumeQueue,
    Interrupt,
    ApprovalRespond,
    ClarifyRespond,
    ClarifyLock,
    ConnectionRespond,
    Create,
    Mutate,
    ModelOptions,
    EventsSince,
    Processes,
    Subagents,
    SubagentRoster,
    StopProcess,
    StopSubagent,
    FileAttach,
    ConfigGet,
    ConfigSet,
    CommandsCatalog,
}

impl Method {
    #[cfg(test)]
    pub const ALL: [Method; 31] = [
        Method::Hello,
        Method::Capabilities,
        Method::Profiles,
        Method::Picture,
        Method::ActiveSessions,
        Method::Resume,
        Method::Transcript,
        Method::Submit,
        Method::Redirect,
        Method::Steer,
        Method::ReplaceQueued,
        Method::Cancel,
        Method::ResumeQueue,
        Method::Interrupt,
        Method::ApprovalRespond,
        Method::ClarifyRespond,
        Method::ClarifyLock,
        Method::ConnectionRespond,
        Method::Create,
        Method::Mutate,
        Method::ModelOptions,
        Method::EventsSince,
        Method::Processes,
        Method::Subagents,
        Method::SubagentRoster,
        Method::StopProcess,
        Method::StopSubagent,
        Method::FileAttach,
        Method::ConfigGet,
        Method::ConfigSet,
        Method::CommandsCatalog,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Method::Hello => "client.hello",
            Method::Capabilities => "client.capabilities",
            Method::Profiles => "profiles.list",
            Method::Picture => "profiles.get_asset",
            Method::ActiveSessions => "session.active_list",
            Method::Resume => "session.resume",
            Method::Transcript => "session.transcript",
            Method::Submit => "prompt.submit",
            Method::Redirect => "session.redirect",
            Method::Steer => "session.steer",
            Method::ReplaceQueued => "prompt.replace_queued",
            Method::Cancel => "prompt.cancel",
            Method::ResumeQueue => "prompt.resume_queue",
            Method::Interrupt => "session.interrupt",
            Method::ApprovalRespond => "approval.respond",
            Method::ClarifyRespond => "clarify.respond",
            Method::ClarifyLock => "clarify.lock",
            Method::ConnectionRespond => "connection.respond",
            Method::Create => "session.create",
            Method::Mutate => "session.mutate",
            Method::ModelOptions => "model.options",
            Method::EventsSince => "session.events.since",
            Method::Processes => "process.list",
            Method::Subagents => "subagent.list",
            Method::SubagentRoster => "subagent.roster",
            Method::StopProcess => "process.kill",
            Method::StopSubagent => "subagent.interrupt",
            Method::FileAttach => "file.attach",
            Method::ConfigGet => "config.get",
            Method::ConfigSet => "config.set",
            Method::CommandsCatalog => "commands.catalog",
        }
    }
}

/// The signal that the skills of the gateway changed.
pub(crate) const SKILLS_CHANGED: &str = "skills.changed";

/// The origin of a skill that came with Hermes.
const BUNDLED: &str = "bundled";

/// The answer of `commands.catalog`.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct CommandsCatalog {
    /// `[name, what it does]` of every command and skill that is offered.
    #[serde(default)]
    pairs: Vec<Vec<String>>,
    /// Every name and other name, to the name that it stands for.
    #[serde(default)]
    canon: HashMap<String, String>,
    /// The commands, also those that are not offered.
    #[serde(default)]
    commands: HashMap<String, Value>,
    #[serde(default)]
    skills: HashMap<String, SkillEntry>,
}

#[derive(Debug, Default, Deserialize)]
struct SkillEntry {
    #[serde(default)]
    usage: u64,
    #[serde(default)]
    origin: String,
}

impl From<CommandsCatalog> for Catalog {
    fn from(answer: CommandsCatalog) -> Self {
        let mut abouts = HashMap::new();
        let mut commands = Vec::new();
        for pair in answer.pairs {
            let mut pair = pair.into_iter();
            if let Some(name) = pair.next() {
                commands.push(name.clone());
                abouts.insert(name, pair.next().unwrap_or_default());
            }
        }
        commands.extend(answer.canon.into_keys());
        commands.extend(answer.commands.into_keys());
        let skills = answer.skills.into_iter().map(|(key, entry)| Skill {
            about: abouts.remove(&key).unwrap_or_default(),
            name: key.trim_start_matches('/').to_string(),
            usage: entry.usage,
            bundled: entry.origin == BUNDLED,
        });
        Catalog::new(skills.collect(), commands)
    }
}

/// One frame from the gateway: a response, an event, or a request of its own.
#[derive(Debug, Deserialize)]
pub(crate) struct Frame {
    pub id: Option<Value>,
    pub method: Option<String>,
    pub params: Option<Value>,
    pub result: Option<Value>,
    pub error: Option<RpcError>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct RpcError {
    pub data: Option<Value>,
}

pub(crate) const EVENT: &str = "event";
/// The kind of the event that the core makes of a request of the gateway's own, so that it takes its
/// place among the events of the session.
const REQUEST: &str = "(request)";

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Event {
    #[serde(rename = "type")]
    pub kind: String,
    /// The live id of the session, not the stored one. Absent on global events.
    pub session_id: Option<String>,
    /// The submission that the event is about.
    pub admission_id: Option<String>,
    /// Its place among the events of the session, and the epoch that the number belongs to.
    pub seq: Option<u64>,
    pub replay_epoch: Option<String>,
    #[serde(default)]
    pub payload: Value,
}

/// What an event says, for the kinds that Ortzi reads.
#[derive(Debug)]
pub(crate) enum Signal {
    /// Something in the roster of these bots changed.
    RosterChanged(Bots),
    TurnStarted {
        admission_id: Option<String>,
        turn_id: Option<String>,
    },
    Delta(TextPlace),
    /// The message that streams is complete: a delta with no text.
    MessageEnd,
    /// Events of the session are gone for good: the gateway no longer has them to replay.
    Lost,
    /// The full text of a segment that is not the last one.
    Interim(TextPlace),
    /// The bot writes a call.
    ToolComing,
    ToolStarted {
        /// `None`: the chat shows this call in a way of its own.
        step: Option<Box<Work>>,
        /// Of a terminal call.
        call: Option<Call>,
        /// Of a call that starts subagents.
        delegation: Option<Delegation>,
    },
    ToolEnded {
        step: Option<Box<Work>>,
        took_ms: Option<i64>,
        failed: bool,
        call: Option<Call>,
        delegation: Option<(Delegation, Box<Dispatched>)>,
    },
    /// A subagent that the bot of the session started has begun, or ended.
    Subagent(Box<News>),
    /// The turn waits for him.
    Asked(Box<Asked>),
    /// One transition or the settlement of an open connection operation.
    ConnectionUpdate(Box<ConnectionSnapshot>),
    /// Somebody settled it, or the gateway gave up waiting.
    Settled(String),
    Complete(Complete),
    /// A message left the queue and will have no turn of its own: removed, refused, or taken as
    /// a steer.
    Unrun {
        admission_id: Option<String>,
    },
    /// The state of the session: whether it runs, and what it has taken in.
    Info(Info),
    /// The session has a new title, which somebody gave it.
    Renamed(String),
    /// A subagent of a subagent started or ended, or the gateway told of a background process.
    TasksStirred,
    Guarded(Box<Guarded>),
    /// The session holds another model now, or another provider of it.
    Switched {
        model: String,
        provider: Option<String>,
    },
    /// The model that the session holds does not answer: another one does.
    FellBack(Box<Notice>),
    /// A compaction of the context runs, or is over.
    Compacting(bool),
    /// The model is asked again. What was said to the turn meanwhile is stored by then.
    Stepped,
    Other,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Info {
    pub running: Option<bool>,
    pub execution_generation: Option<u64>,
    pub pending: Option<Vec<PendingInput>>,
    pub queue_held: Option<bool>,
    /// How many times the settings of the session changed. A change has to name it.
    pub revision: Option<u64>,
    pub model: Option<String>,
    pub provider: Option<String>,
    /// Empty when the session has the effort of its bot.
    pub reasoning_effort: Option<String>,
}

/// A message that the gateway has taken in and not finished.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct PendingInput {
    /// What the events of its turn and the queue calls name it by.
    pub admission_id: Option<String>,
    /// The submission id that it was sent with.
    pub input_id: Option<String>,
    pub text: Option<String>,
    /// The gateway sent it of its own accord.
    pub automation: bool,
    pub display_kind: Option<String>,
    pub status: String,
    pub steering: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct TextPlace {
    pub text: String,
    pub turn_id: Option<String>,
    pub segment: u32,
    /// Where the text goes in its segment, in UTF-16 units.
    pub offset: usize,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Complete {
    pub text: Option<String>,
    pub status: Option<String>,
    /// What the turn of the bot used. Absent when no turn ran: the gateway answered by itself.
    pub usage: Option<Value>,
    pub persisted_turn: Option<PersistedTurn>,
    /// Of a turn that failed.
    #[serde(deserialize_with = "if_known")]
    pub failure_reason: Option<String>,
    #[serde(deserialize_with = "if_known")]
    pub error_surface: Option<ErrorSurface>,
}

/// What the gateway says of the error of a turn that failed.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct ErrorSurface {
    pub code: Option<String>,
    pub provider_label: Option<String>,
    /// Seconds: when the limit resets.
    pub resets_at: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct PersistedTurn {
    pub submission_id: Option<String>,
    pub final_assistant_row_id: Option<i64>,
    /// The row of the message that started the turn.
    pub user_row_id: Option<i64>,
    /// That row and the ones of the steers.
    pub user_row_ids: Vec<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Tool {
    name: Option<String>,
    tool_name: Option<String>,
    tool_call_id: Option<String>,
    args: Option<Value>,
    result: Option<Value>,
    is_error: Option<bool>,
    /// Seconds. Not every end has it.
    duration_s: Option<f64>,
}

impl Tool {
    fn step(&self) -> Option<Box<Work>> {
        let id = self.tool_call_id.as_deref();
        Work::of(self.name(), self.args.as_ref(), id).map(Box::new)
    }

    fn name(&self) -> &str {
        let name = self.name.as_deref().or(self.tool_name.as_deref());
        name.unwrap_or_default()
    }

    fn call(&self) -> Option<Call> {
        Call::of(self.name(), self.args.as_ref(), self.result.as_ref())
    }

    /// Who hears it says when it was.
    fn delegation(&self) -> Option<Delegation> {
        let id = self.tool_call_id.as_deref();
        Delegation::of(self.name(), self.args.as_ref()?, id, 0)
    }
}

/// What a change of a session, made on any device, says of it.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Updated {
    operation: Option<String>,
    title: Option<String>,
    payload: Value,
    /// A change that was taken has none.
    status: Option<String>,
    model: Option<String>,
    provider: Option<String>,
}

/// A line that the gateway shows while a turn runs.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Status {
    kind: String,
    text: String,
}

/// The status of a change that a guard stops: nothing is changed until it carries the token.
const CONFIRMATION_REQUIRED: &str = "confirmation_required";

/// A selection guard of the gateway: on a price, on terms, or on a long context.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Guard {
    pub confirm: Option<String>,
    pub confirm_message: Option<String>,
    pub target_model: Option<String>,
    pub target_provider: Option<String>,
}

impl Guard {
    /// The guard that the answer to a change, or an event about one, holds.
    pub fn of(said: &Value) -> Option<Guard> {
        (said["status"] == CONFIRMATION_REQUIRED)
            .then(|| Guard::deserialize(said).unwrap_or_default())
    }
}

/// The kind of the status that tells of a switch to a fallback model.
const FALLBACK_STATUS: &str = "fallback";
/// The kinds of the status of a compaction: the gateway repeats the first one while it runs, and
/// sends the second one at its end, also after a failure.
const COMPACTING: &str = "compacting";
const COMPACTED: &str = "compacted";

/// A switch to a fallback model, as the gateway words it: "Model fallback: <from> via <provider>
/// could not respond (<reason>[: <detail>]); using <to> via <provider>."
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Notice {
    pub from: (String, String),
    pub to: (String, String),
    pub reason: String,
}

impl Notice {
    fn of(text: &str) -> Option<Notice> {
        let (_, told) = text.split_once("Model fallback: ")?;
        let (from, told) = told.split_once(" via ")?;
        let (from_provider, why) = told.split_once(" could not respond (")?;
        // The provider's own words can follow the reason, and hold anything.
        let (why, using) = why.rsplit_once("; using ")?;
        let (to, to_provider) = using.split_once(" via ")?;
        let to_provider = to_provider.split(" Primary retry").next()?;
        Some(Notice {
            from: (from.into(), from_provider.into()),
            to: (to.into(), to_provider.trim_end_matches('.').into()),
            reason: why.split([':', ')']).next()?.into(),
        })
    }
}

/// A guard on a pick that waited for a turn to end, with what the pick asked for.
#[derive(Debug, Clone)]
pub(crate) struct Guarded {
    pub guard: Guard,
    pub payload: Value,
}

impl Event {
    /// A request of the gateway's own, as an event of its session.
    pub fn of_request(id: String, method: String, params: Value) -> Self {
        Self {
            kind: REQUEST.to_string(),
            session_id: params["session_id"].as_str().map(str::to_string),
            admission_id: None,
            seq: None,
            replay_epoch: None,
            payload: json!({"id": id, "method": method, "params": params}),
        }
    }

    pub fn signal(&self) -> Signal {
        fn read<T: for<'de> Deserialize<'de> + Default>(payload: &Value) -> T {
            T::deserialize(payload).unwrap_or_default()
        }
        let kind = self.kind.as_str();
        match kind {
            "sessions.changed" | "projects.changed" => {
                Signal::RosterChanged(Bots::changed(&self.payload))
            }
            "session.updated" => {
                let updated: Updated = read(&self.payload);
                let renamed = updated.operation.as_deref() == Some(Change::RENAME);
                let picked = updated.operation.as_deref() == Some(Change::MODEL);
                match updated.title.filter(|title| renamed && !title.is_empty()) {
                    Some(title) => Signal::Renamed(title),
                    None => match Guard::of(&self.payload).filter(|_| picked) {
                        Some(guard) => Signal::Guarded(Box::new(Guarded {
                            guard,
                            payload: updated.payload,
                        })),
                        None => {
                            match updated.model.filter(|_| picked && updated.status.is_none()) {
                                Some(model) => Signal::Switched {
                                    model,
                                    provider: updated.provider,
                                },
                                None => Signal::Other,
                            }
                        }
                    },
                }
            }
            "message.start" => Signal::TurnStarted {
                admission_id: self.admission_id.clone(),
                turn_id: read::<TextPlace>(&self.payload).turn_id,
            },
            "message.delta" if self.payload.get("text").is_some_and(Value::is_null) => {
                Signal::MessageEnd
            }
            "message.delta" => Signal::Delta(read(&self.payload)),
            "message.interim" => Signal::Interim(read(&self.payload)),
            // A message that leaves the queue unrun says how it went and no status. No turn ends.
            "message.complete"
                if self.payload.get("outcome").is_some()
                    && self.payload.get("status").is_none() =>
            {
                let admission_id = self.payload.get("admission_id").and_then(Value::as_str);
                Signal::Unrun {
                    admission_id: admission_id.map(str::to_string),
                }
            }
            "message.complete" => Signal::Complete(read(&self.payload)),
            "agent.step" => Signal::Stepped,
            "tool.generating" => Signal::ToolComing,
            "tool.start" => {
                let tool: Tool = read(&self.payload);
                Signal::ToolStarted {
                    step: tool.step(),
                    call: tool.call(),
                    delegation: tool.delegation(),
                }
            }
            "tool.complete" => {
                let tool: Tool = read(&self.payload);
                let result = || Box::new(Dispatched::of(tool.result.as_ref()));
                Signal::ToolEnded {
                    step: tool.step(),
                    took_ms: tool.duration_s.map(millis),
                    failed: tool.is_error.unwrap_or_default(),
                    call: tool.call(),
                    delegation: tool.delegation().map(|delegation| (delegation, result())),
                }
            }
            "subagent.start" | "subagent.complete" => {
                let news: News = read(&self.payload);
                match news.is_own() {
                    true => Signal::Subagent(Box::new(news)),
                    false => Signal::TasksStirred,
                }
            }
            "status.update" => {
                let status: Status = read(&self.payload);
                match status.kind.as_str() {
                    COMPACTING => Signal::Compacting(true),
                    COMPACTED => Signal::Compacting(false),
                    FALLBACK_STATUS => match Notice::of(&status.text) {
                        Some(notice) => Signal::FellBack(Box::new(notice)),
                        None => Signal::TasksStirred,
                    },
                    _ => Signal::TasksStirred,
                }
            }
            "session.info" => Signal::Info(read(&self.payload)),
            "approval.request" | "clarify.request" => {
                Signal::Asked(Box::new(Asked::by_prompt(read(&self.payload))))
            }
            "connection.request" => {
                Signal::Asked(Box::new(Asked::by_connection(read(&self.payload))))
            }
            "connection.update" => Signal::ConnectionUpdate(Box::new(read(&self.payload))),
            REQUEST => Signal::Asked(Box::new(Asked::by_request(read(&self.payload)))),
            "request.cancel" => Signal::Settled(read::<OpenRequest>(&self.payload).id),
            "approval.settled" | "clarify.settled" => {
                Signal::Settled(read::<PendingPrompt>(&self.payload).prompt_id)
            }
            _ => Signal::Other,
        }
    }
}

// ---- results

#[derive(Debug, Deserialize)]
pub(crate) struct Profiles {
    pub profiles: Vec<Profile>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Profile {
    pub name: String,
    pub display_name: Option<String>,
    pub canonical_session: Option<CanonicalSession>,
    /// What the official apps keep about the bot; its look is in here.
    pub ui_meta: Option<Value>,
    /// The gateway stores a picture of it.
    #[serde(default)]
    pub has_avatar: bool,
}

/// The stored picture of a bot. Not `Debug`: it is never written to a log.
#[derive(Deserialize)]
pub(crate) struct Asset {
    /// A `data:` URL.
    pub data: Option<String>,
}

/// A file that the gateway serves. Not `Debug`: it is never written to a log.
#[derive(Deserialize)]
pub(crate) struct ServedFile {
    #[serde(rename = "dataUrl")]
    pub data_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct CanonicalSession {
    pub id: String,
    /// The session that carries it on after a compression.
    pub resolved_id: Option<String>,
    pub preview: Option<String>,
    pub last_active: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ActiveSessions {
    pub sessions: Vec<ActiveSession>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ActiveSession {
    pub id: String,
    pub session_key: Option<String>,
    pub status: Option<String>,
}

/// `subagent.roster`: the sessions of a profile that something runs for.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct SubagentRoster {
    sessions: Vec<AtWork>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct AtWork {
    session_id: String,
    /// How many subagents. A session with background processes only has 0.
    subagents: u32,
}

impl SubagentRoster {
    /// The stored ids of the sessions that subagents run for.
    pub fn sessions(self) -> HashSet<String> {
        let sessions = self.sessions.into_iter().filter(|s| s.subagents > 0);
        sessions.map(|s| s.session_id).collect()
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct Resumed {
    /// The live id, which events carry.
    pub session_id: String,
    #[serde(default)]
    pub prompts: Vec<PendingPrompt>,
    #[serde(default)]
    pub open_requests: Vec<OpenRequest>,
    /// Open `manage_connections` operation, restored when opening a chat or reconnecting.
    #[serde(default)]
    pub pending_connection: Option<ConnectionSnapshot>,
    pub info: Option<SessionInfo>,
    /// The epoch of the event numbers. It changes when the gateway starts anew.
    pub replay_epoch: Option<String>,
    #[serde(flatten)]
    pub state: Info,
}

/// `session.events.since`: what was said after an event.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Replay {
    pub events: Vec<Event>,
    /// Its ring did not hold all of them: then it replays none.
    pub truncated: bool,
    pub snapshot_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct SessionInfo {
    pub model: Option<String>,
    pub provider: Option<String>,
    pub reasoning_effort: Option<String>,
}

impl Resumed {
    /// Everything that the session waits for him with.
    pub fn asked(&mut self) -> Vec<Asked> {
        let prompts = std::mem::take(&mut self.prompts).into_iter();
        let requests = std::mem::take(&mut self.open_requests).into_iter();
        let connection = self
            .pending_connection
            .take()
            .filter(|c| !c.op_id.is_empty() && c.settled != Some(true))
            .map(Asked::by_connection);
        let prompts = prompts.map(Asked::by_prompt);
        prompts
            .chain(requests.map(Asked::by_request))
            .chain(connection)
            .collect()
    }

    /// The state of the session, with what the answer says about it in `info`.
    pub fn whole_state(&self) -> Info {
        let mut state = self.state.clone();
        if let Some(info) = &self.info {
            state.model = info.model.clone();
            state.provider = info.provider.clone();
            state.reasoning_effort = info.reasoning_effort.clone();
        }
        state
    }
}

/// `model.options`
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct ModelOptions {
    pub providers: Vec<ProviderModels>,
    /// What the bot uses when nothing else is chosen.
    pub model: Option<String>,
    pub provider: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct ProviderModels {
    pub slug: String,
    pub name: String,
    /// The other names that the gateway gives this provider.
    pub aliases: Vec<String>,
    /// Where the gateway has it from, such as [`ProviderModels::DEFAULT_ENDPOINT`].
    pub source: String,
    pub models: Vec<String>,
    /// Per model name. A model with no entry has nothing said about it.
    pub capabilities: HashMap<String, Capability>,
    /// The part that shows by default, of a provider that routes to many makers.
    pub featured_models: Vec<String>,
    /// He added it in his own settings.
    pub is_user_defined: bool,
    /// It is the provider of the bot's model.
    pub is_current: bool,
    /// Per model name.
    pub pricing: HashMap<String, Price>,
    /// Whether he is signed in to it. Not every row says so.
    pub authenticated: Option<bool>,
    // What is left of its quota. A form that is not known here must not cost the list of models.
    #[serde(deserialize_with = "if_known")]
    pub usage: Option<Usage>,
    #[serde(deserialize_with = "if_known")]
    pub plan_usage: Option<PlanUsage>,
    #[serde(deserialize_with = "if_known")]
    pub limit: Option<ProviderLimit>,
}

/// How much of the limits of a provider is spent, as the gateway read it last.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Usage {
    pub windows: Vec<UsageWindow>,
    /// Several logins: then `windows` is empty.
    pub accounts: Option<Vec<UsageAccount>>,
    /// The last good reading, when a later read failed.
    pub last_known: Option<LastKnown>,
    /// It is only read when `picker_usage` asks for it.
    pub on_demand: Option<bool>,
    /// It was read, and there is nothing.
    pub unavailable: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UsageWindow {
    pub label: String,
    pub used_percent: f64,
    #[serde(default)]
    pub resets_at: Option<String>,
    /// `account`, or `model` for a limit of some models only.
    #[serde(default)]
    pub scope: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UsageAccount {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub windows: Vec<UsageWindow>,
    pub state: String,
    #[serde(default)]
    pub resets_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct LastKnown {
    pub windows: Vec<UsageWindow>,
    pub as_of: String,
    pub expires_at: String,
}

/// The limits of a plan that the gateway shows as gauges.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct PlanUsage {
    pub gauges: Vec<Gauge>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Gauge {
    pub label: String,
    pub left_fraction: f64,
    #[serde(default)]
    pub resets_at_ms: Option<i64>,
    /// `all`, or the models that it is for.
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub title: String,
}

/// A login that the provider refuses for its rate.
#[derive(Debug, Deserialize)]
pub(crate) struct ProviderLimit {
    /// `account`, or `models` when only some are refused.
    pub scope: String,
    #[serde(default)]
    pub resets_at: Option<String>,
}

fn if_known<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

impl ProviderModels {
    /// The `source` of the endpoint that the profile sets for its own model, with no name of its own.
    pub const DEFAULT_ENDPOINT: &str = "model-config";
    /// What an alias of an endpoint that he named starts with.
    pub const NAMED_ENDPOINT: &str = "custom:";

    /// Whether it is an endpoint of his that has a name.
    pub fn is_named_endpoint(&self) -> bool {
        self.source != Self::DEFAULT_ENDPOINT
            && std::iter::once(&self.slug)
                .chain(&self.aliases)
                .any(|name| name.starts_with(Self::NAMED_ENDPOINT))
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Price {
    pub input: Option<String>,
    pub output: Option<String>,
    pub free: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Capability {
    /// Whether it has an effort setting. Absent means it has.
    pub reasoning: Option<bool>,
    /// The levels that the model declares.
    pub reasoning_efforts: Option<Vec<String>>,
    pub persistent_reasoning: Option<bool>,
    pub can_disable_reasoning: Option<bool>,
}

/// What a waiting session asks.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct PendingPrompt {
    pub kind: String,
    pub prompt_id: String,
    pub command: Option<String>,
    pub description: Option<String>,
    pub question: Option<String>,
    pub choices: Option<Vec<String>>,
    pub multi_select: bool,
    /// What an approval is for, when it is not a command.
    pub approval_kind: Option<String>,
    /// The change of a file that waits for him: both texts, or the difference between them.
    pub edit: Option<FileEdit>,
    pub file_diff: Option<FileDiff>,
    /// The jobs that an approval is about. To allow them is to name them.
    pub jobs: Vec<Job>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct FileEdit {
    pub path: String,
    pub old_text: Option<String>,
    pub new_text: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct FileDiff {
    pub path: String,
    pub diff: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Job {
    pub index: u64,
    pub name: String,
    pub summary: String,
}

/// One of the questions of a request of the gateway's own.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub(crate) struct Question {
    pub qid: String,
    pub question: String,
    #[serde(default)]
    pub choices: Option<Vec<String>>,
    #[serde(default)]
    pub multi_select: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Transcript {
    pub rows: Vec<Row>,
    /// The page replaces what was read before.
    #[serde(default)]
    pub reset: bool,
    /// Where the rows before these are read from. `None`: there are none.
    #[serde(default)]
    pub next_cursor: Option<String>,
}

impl Transcript {
    /// The id of its first row that has one.
    pub fn first_row_id(&self) -> Option<i64> {
        self.rows.iter().find_map(|row| row.row_id)
    }

    /// Puts the page of the rows before its own in front of them.
    pub fn prepend(&mut self, older: Transcript) {
        let newer = std::mem::replace(&mut self.rows, older.rows);
        self.rows.extend(newer);
        self.next_cursor = older.next_cursor;
    }

    /// The terminal calls of its tool rows.
    pub fn calls(&self) -> impl Iterator<Item = Call> {
        let tools = self.rows.iter().filter(|row| row.role == TOOL);
        tools.filter_map(|row| Call::of(row.name.as_deref()?, row.args.as_ref(), None))
    }

    /// The steps before its first row, and its rows by their id. A tool row has none and is not
    /// kept: the row before it says that tools ran, what they did, to which bots they wrote, and
    /// which subagents they started. A long turn can fill a page with tool rows alone.
    pub fn into_rows(self) -> (Vec<Work>, Vec<(i64, Row)>) {
        let mut rows: Vec<(i64, Row)> = Vec::with_capacity(self.rows.len());
        let mut first: Vec<Delegation> = Vec::new();
        let mut steps_before = Vec::new();
        for mut row in self.rows {
            if row.role == TOOL {
                let steps = rows
                    .last_mut()
                    .map_or(&mut steps_before, |(_, row)| &mut row.steps);
                steps.extend(row.step());
            }
            let called = (row.role == TOOL).then(|| Delegation::of_row(&row));
            if row.role == TOOL
                && let Some((_, before)) = rows.last_mut()
            {
                let targets = before.ran_after.get_or_insert_default();
                let writes = row.name.as_deref() == Some(dm::MESSAGE_TOOL);
                let args = row.args.as_ref().filter(|_| writes);
                if let Some(target) = args.and_then(|a| a[dm::TARGET].as_str()) {
                    targets.push(target.to_string());
                }
            }
            let calls = rows
                .last_mut()
                .map_or(&mut first, |(_, row)| &mut row.called);
            calls.extend(called.flatten());
            if let Some(id) = row.row_id {
                // The hidden message has a row of its own between them: the ids have a gap. A
                // turn of several messages, or a marker after a reply, has none.
                let last = rows.last();
                let after_a_reply = last.is_some_and(|(last_id, last)| {
                    last.role == ASSISTANT && last.ran_after.is_none() && id > last_id + 1
                });
                row.starts_hidden = row.role == ASSISTANT && after_a_reply;
                row.called_before = std::mem::take(&mut first);
                if row.role == USER {
                    row.reports = subagents::reports(row.text.as_deref().unwrap_or_default());
                }
                rows.push((id, row));
            }
        }
        (steps_before, rows)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Row {
    /// The order of the conversation. Tool rows have none.
    pub row_id: Option<i64>,
    pub role: String,
    pub text: Option<String>,
    /// Seconds. It does not give the order.
    pub timestamp: Option<f64>,
    pub display_kind: Option<String>,
    pub display_metadata: Option<DisplayMetadata>,
    /// The tool and its arguments, of a tool row.
    pub name: Option<String>,
    pub args: Option<Value>,
    /// Set by [`Transcript::into_rows`] when tools ran after this row, before the next one:
    /// whom this bot wrote to with them.
    #[serde(skip)]
    pub ran_after: Option<Vec<String>>,
    /// The id of the call, of a tool row.
    pub tool_call_id: Option<String>,
    /// Set by [`Transcript::into_rows`]: the calls after this row that started subagents, and
    /// those before it, of a page that begins with them.
    #[serde(skip)]
    pub called: Vec<Delegation>,
    #[serde(skip)]
    pub called_before: Vec<Delegation>,
    /// Set by [`Transcript::into_rows`]: what the bot did after this row, before the next one.
    #[serde(skip)]
    pub steps: Vec<Work>,
    /// Set by [`Transcript::into_rows`]: what a note of the gateway says of subagents.
    #[serde(skip)]
    pub reports: Vec<Report>,
    /// Set by [`Transcript::into_rows`]: a message of the bot that follows one after which no
    /// tool ran, with a row between them that the transcript does not show. A turn began with a
    /// message that the gateway keeps hidden, such as one that a widget asked.
    #[serde(skip)]
    pub starts_hidden: bool,
}

impl Row {
    /// What a tool row says that the bot did. It has the time of its end only.
    fn step(&self) -> Option<Work> {
        let id = self.tool_call_id.as_deref();
        let mut step = Work::of(self.name.as_deref()?, self.args.as_ref(), id)?;
        step.end(self.timestamp.map(millis).unwrap_or_default(), None, false);
        Some(step)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct DisplayMetadata {
    pub submission_id: Option<String>,
    /// Who sent the message that started a turn.
    pub gateway_input_owner: Option<String>,
    /// Of a turn that failed.
    #[serde(default, deserialize_with = "if_known")]
    pub error: Option<String>,
    #[serde(default, deserialize_with = "if_known")]
    pub error_surface: Option<ErrorSurface>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Submitted {
    pub status: Option<String>,
    /// How an admission that is over ended.
    pub outcome: Option<String>,
    pub admission_id: Option<String>,
}

// ---- REST

/// `GET /api/profiles/sessions`
#[derive(Debug, Deserialize)]
pub(crate) struct SessionList {
    pub sessions: Vec<StoredSession>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct StoredSession {
    pub id: String,
    pub profile: String,
    pub source: Option<String>,
    pub title: Option<String>,
    pub preview: Option<String>,
    #[serde(default, deserialize_with = "flag")]
    pub hidden: bool,
    #[serde(default, deserialize_with = "flag")]
    pub archived: bool,
    /// Missing: the gateway has no pins.
    #[serde(default, deserialize_with = "maybe_flag")]
    pub pinned: Option<bool>,
    pub last_active: Option<f64>,
    pub model: Option<String>,
    /// What a write of the session has to name.
    pub runtime_revision: Option<u64>,
    pub runtime_generation: Option<u64>,
    #[serde(flatten)]
    pub read: ReadState,
}

/// The read mark of a session, as the list and `GET /api/sessions/{id}` give it.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub(crate) struct ReadState {
    pub unread: Option<bool>,
    /// When it was read last. 0: marked unread. Missing: never marked.
    pub last_read_at: Option<f64>,
}

/// `GET /api/analytics/models`: the models that the sessions of a profile talked with.
#[derive(Debug, Deserialize)]
pub(crate) struct ModelUsage {
    pub models: Vec<UsedModel>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UsedModel {
    pub model: String,
    /// The provider that billed it, empty when the gateway does not know.
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    input_tokens: Option<f64>,
    #[serde(default)]
    output_tokens: Option<f64>,
    #[serde(default)]
    avg_tokens_per_session: Option<f64>,
}

impl UsedModel {
    /// Whether a conversation was held with it. The gateway also lists a model that only did
    /// errands, such as naming sessions, and gives that row tokens and no average.
    pub fn chosen(&self) -> bool {
        let tokens = self.input_tokens.unwrap_or_default() + self.output_tokens.unwrap_or_default();
        self.avg_tokens_per_session.unwrap_or_default() > 0.0 || tokens == 0.0
    }
}

/// `GET /api/profiles/projects/tree`
#[derive(Debug, Deserialize)]
pub(crate) struct ProjectTree {
    pub projects: Vec<TreeProject>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TreeProject {
    pub id: String,
    pub label: String,
    /// The folder of the project.
    pub path: Option<String>,
    #[serde(default)]
    pub is_no_project: bool,
    /// Made from the folder of a session: nobody created it.
    #[serde(default)]
    pub is_auto: bool,
    #[serde(default)]
    pub session_ids: Vec<String>,
    #[serde(default)]
    pub preview_sessions: Vec<TreeSession>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct TreeSession {
    pub id: String,
}

/// A flag that a gateway may not have at all.
fn maybe_flag<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<bool>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok((!value.is_null()).then(|| value.as_bool().unwrap_or(value.as_i64() != Some(0))))
}

/// The store writes its flags as 0 and 1.
fn flag<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value.as_bool().unwrap_or(value.as_i64().unwrap_or(0) != 0))
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::gateway::recorded::{self, Line};

    fn parses<T: for<'de> Deserialize<'de>>(value: &Value, what: &str) {
        if let Err(error) = T::deserialize(value) {
            panic!("{what}: {error}");
        }
    }

    #[test]
    fn the_recorded_traffic_of_both_versions_parses() {
        for version in recorded::VERSIONS {
            let mut read = BTreeSet::new();
            for scenario in recorded::scenarios(version) {
                let mut asked = BTreeMap::new();
                for line in scenario {
                    match line {
                        Line::Sent { id, method } => {
                            asked.insert(id, method);
                        }
                        Line::Rest { path, response } if path.contains("/sessions?") => {
                            parses::<SessionList>(&response, &path);
                            read.insert("sessions".to_string());
                        }
                        Line::Rest { path, response } => {
                            parses::<ProjectTree>(&response, &path);
                            read.insert("tree".to_string());
                        }
                        Line::Event(event) => {
                            let what = format!("{version} {}", event.kind);
                            match event.signal() {
                                Signal::Delta(place) | Signal::Interim(place) => {
                                    assert!(!place.text.is_empty(), "{what}");
                                    assert!(place.turn_id.is_some(), "{what}");
                                }
                                Signal::Complete(complete) => {
                                    assert!(complete.text.is_some(), "{what}");
                                }
                                Signal::ToolStarted {
                                    step: Some(step), ..
                                } => assert!(!step.step.line.is_empty(), "{what}"),
                                _ => {}
                            }
                            read.insert(event.kind.clone());
                        }
                        Line::Response { id, result } => {
                            let Some(method) = asked.get(&id) else {
                                continue;
                            };
                            let what = format!("{version} {method}");
                            let used = Method::ALL.into_iter().find(|m| m.name() == method);
                            match used {
                                Some(Method::Profiles) => parses::<Profiles>(&result, &what),
                                Some(Method::ActiveSessions) => {
                                    parses::<ActiveSessions>(&result, &what);
                                }
                                Some(Method::Resume) => parses::<Resumed>(&result, &what),
                                Some(Method::EventsSince) => parses::<Replay>(&result, &what),
                                Some(Method::Transcript) => parses::<Transcript>(&result, &what),
                                Some(
                                    Method::Submit
                                    | Method::Redirect
                                    | Method::Steer
                                    | Method::ReplaceQueued
                                    | Method::Cancel
                                    | Method::ResumeQueue
                                    | Method::Interrupt
                                    | Method::ApprovalRespond
                                    | Method::ClarifyRespond
                                    | Method::Create
                                    | Method::Mutate,
                                ) => {
                                    parses::<Submitted>(&result, &what);
                                }
                                _ => continue,
                            }
                            read.insert(method.clone());
                        }
                    }
                }
            }
            for wanted in [
                "profiles.list",
                "session.active_list",
                "session.resume",
                "session.events.since",
                "session.transcript",
                "prompt.submit",
                "message.delta",
                "message.interim",
                "message.complete",
                "tool.start",
                "sessions",
                "tree",
            ] {
                assert!(read.contains(wanted), "{version} never showed {wanted}");
            }
        }
    }

    #[test]
    fn the_pinned_contract_has_every_method_that_the_core_calls() {
        let contract: Value = serde_json::from_str(include_str!(
            "../../../contract/gateway-contract.openrpc.json"
        ))
        .unwrap();
        // The file declares methods in two lists. A method may stand in either.
        let known: BTreeSet<&str> = ["methods", "x-canonical-methods"]
            .iter()
            .flat_map(|list| contract[list].as_array().unwrap())
            .filter_map(|m| m["name"].as_str())
            .collect();
        for method in Method::ALL {
            assert!(known.contains(method.name()), "{} is gone", method.name());
        }
    }
}
