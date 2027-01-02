//! What a turn waits for him with. The gateway asks in two forms: a prompt, which an event brings and
//! a call answers, and a request of its own, which is answered by the response to it. Here both
//! become one thing, with the card that shows it and the way that its answer goes back.
//!
//! What cannot be read becomes a card that says so. Ortzi does not answer it, so another client can.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::wire::{PendingPrompt, Question};
use super::{ALLOW_ONCE, ALLOW_SESSION, DENY};
use crate::view::{
    ApprovalDecision, ConnectionField, ConnectionPhase, QuestionStep, Request, SecretKind,
};

/// The kind of a prompt that is a question. Every other one is an approval.
const CLARIFY: &str = "clarify";
/// What the gateway puts in place of a command when a tool wants to write to a guarded file.
const GUARDED_WRITE: &str = "<write to ";
const SCHEDULE: &str = "schedule";
const SCHEDULE_EDIT: &str = "schedule_edit";
/// The unchanged lines that show around a change of a file, and what stands for the others.
const CONTEXT_LINES: usize = 3;
const LEFT_OUT: &str = "  ⋯";

/// What only the desktop app of Hermes can do: it reads or steers its own windows, or acts on the
/// computer that it runs on.
const FOR_THE_DESKTOP_APP: [&str; 13] = [
    "device.authorize",
    "device.cancel",
    "device.exec",
    "device.release",
    "plugin.request",
    "preview.act",
    "preview.read",
    "setup_beat",
    "terminal.read",
    "theme.apply",
    "theme.pick",
    "tour",
    "window.read",
];

pub(crate) fn is_for_the_desktop_app(method: &str) -> bool {
    FOR_THE_DESKTOP_APP.contains(&method)
}

/// A request of the gateway's own, as its frame has it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct OpenRequest {
    pub id: String,
    pub method: String,
    pub params: Value,
}

/// One env var field an MCP connection row asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct ConnectionEnvField {
    pub name: String,
    pub required: Option<bool>,
    pub secret: Option<bool>,
    pub default: Option<String>,
    pub prompt: Option<String>,
}

/// What an MCP row runs or contacts, scrubbed by the gateway.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct ConnectionLaunch {
    pub kind: Option<String>,
    pub target: Option<String>,
    pub previous_target: Option<String>,
}

/// One target row in `connection.request`, `connection.update` or `pending_connection`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct ConnectionTarget {
    pub name: String,
    pub kind: String,
    pub action: String,
    pub state: String,
    pub resolved: Option<bool>,
    pub detail: Option<String>,
    pub connect_url: Option<String>,
    pub required_env: Option<Vec<ConnectionEnvField>>,
    pub launch: Option<ConnectionLaunch>,
    pub tools: Option<Vec<String>>,
    pub tool_count: Option<u32>,
    pub update: Option<bool>,
    pub disabled: Option<bool>,
    pub removed: Option<bool>,
}

/// Full snapshot of a connection operation (`connection.request`, `connection.update`,
/// or `pending_connection` on `session.resume`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub(crate) struct ConnectionSnapshot {
    pub op_id: String,
    pub seq: u64,
    pub targets: Option<Vec<ConnectionTarget>>,
    pub display: Option<Value>,
    pub settled: Option<bool>,
    pub settled_by: Option<String>,
}

/// In-core state of one open `manage_connections` operation.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ConnectionOp {
    pub op_id: String,
    pub seq: u64,
    pub targets: Vec<ConnectionTarget>,
    pub display: bool,
    /// Per-target attempt counter, incremented each time a target returns to Failed.
    pub attempts: HashMap<String, u32>,
    /// Targets optimistically marked Connecting before `connection.update` arrives.
    pub connecting: HashSet<String>,
    /// Targets optimistically skipped by this device.
    pub local_skipped: HashSet<String>,
    /// Targets for which a receipt has already been emitted.
    pub receipted: HashSet<String>,
    /// Saved `required_env` per target so retries always have the fields.
    pub saved_env: HashMap<String, Vec<ConnectionEnvField>>,
}

impl ConnectionOp {
    pub fn from_snapshot(snap: ConnectionSnapshot) -> Self {
        let targets = snap.targets.unwrap_or_default();
        let mut saved_env = HashMap::new();
        let mut attempts = HashMap::new();
        for t in &targets {
            if let Some(env) = &t.required_env
                && !env.is_empty()
            {
                saved_env.insert(t.name.clone(), env.clone());
            }
            if t.state == "failed" || t.state == "expired" {
                attempts.insert(t.name.clone(), 1);
            }
        }
        Self {
            op_id: snap.op_id,
            seq: snap.seq,
            targets,
            display: snap.display.is_some(),
            attempts,
            connecting: HashSet::new(),
            local_skipped: HashSet::new(),
            receipted: HashSet::new(),
            saved_env,
        }
    }

    fn env_of<'a>(&'a self, t: &'a ConnectionTarget) -> &'a [ConnectionEnvField] {
        if let Some(env) = &t.required_env
            && !env.is_empty()
        {
            return env.as_slice();
        }
        self.saved_env.get(&t.name).map_or(&[], Vec::as_slice)
    }

    /// Whether every row of this operation is an MCP step Ortzi handles. If any row is out of
    /// scope (hosted connector, catalog plugin/skill, OAuth sign-in, display op), the whole
    /// operation stays `Unsupported` so the official app can answer it.
    pub fn in_scope(&self) -> bool {
        if self.display || self.targets.is_empty() {
            return false;
        }
        self.targets.iter().all(|t| {
            if t.kind != "mcp" {
                return false;
            }
            if !t.connect_url.as_deref().unwrap_or("").is_empty() {
                return false;
            }
            match t.action.as_str() {
                "install" | "enable" | "disable" | "remove" => true,
                "authorize" => !self.env_of(t).is_empty(),
                _ => false,
            }
        })
    }

    fn is_resolved(&self, t: &ConnectionTarget) -> bool {
        self.local_skipped.contains(&t.name)
            || t.resolved == Some(true)
            || matches!(t.state.as_str(), "connected" | "skipped" | "not_connected")
    }

    pub fn card(&self, bot_name: &str, before: Option<&Request>, now_ms: i64) -> Option<Request> {
        if !self.in_scope() {
            let since_ms = before
                .filter(|b| b.id() == self.op_id)
                .map_or(now_ms, Request::since_ms);
            return Some(Request::Unsupported {
                id: self.op_id.clone(),
                title: format!("{bot_name} is waiting for you"),
                since_ms,
            });
        }
        let index = self.targets.iter().position(|t| !self.is_resolved(t))?;
        let t = &self.targets[index];
        let id = format!("{}/{}", self.op_id, t.name);
        let since_ms = before
            .filter(|b| b.id() == id)
            .map_or(now_ms, Request::since_ms);
        let step = (self.targets.len() > 1).then_some(QuestionStep {
            number: index as u32 + 1,
            count: self.targets.len() as u32,
        });
        let phase = if self.connecting.contains(&t.name) || t.state == "initiated" {
            ConnectionPhase::Connecting
        } else if t.state == "failed" || t.state == "expired" {
            ConnectionPhase::Failed
        } else {
            ConnectionPhase::Pending
        };
        let env = self.env_of(t);
        let fields: Vec<ConnectionField> = if phase == ConnectionPhase::Connecting {
            Vec::new()
        } else {
            env.iter()
                .map(|f| ConnectionField {
                    name: f.name.clone(),
                    required: f.required.unwrap_or(true),
                    secret: f.secret.unwrap_or(true),
                    default: if f.secret.unwrap_or(true) {
                        String::new()
                    } else {
                        f.default.clone().unwrap_or_default()
                    },
                })
                .collect()
        };
        let title = connection_title(bot_name, t);
        let target = connection_target(t);
        let detail = connection_detail(t, phase, env);
        let action = connection_action(t, phase, env).to_string();
        let attempt = self.attempts.get(&t.name).copied().unwrap_or(0);
        Some(Request::Connection {
            id,
            title,
            target,
            detail,
            fields,
            action,
            phase,
            attempt,
            step,
            since_ms,
        })
    }

    /// Applies a `connection.update` (or newer `pending_connection`) if its `seq` is higher.
    /// Returns any receipt texts to add to the transcript.
    pub fn apply_update(&mut self, snap: ConnectionSnapshot) -> Vec<String> {
        if snap.op_id != self.op_id || snap.seq <= self.seq {
            return Vec::new();
        }
        self.seq = snap.seq;
        let new_targets = snap.targets.unwrap_or_default();
        for t in &new_targets {
            if let Some(env) = &t.required_env
                && !env.is_empty()
            {
                self.saved_env.insert(t.name.clone(), env.clone());
            }
            if t.state != "pending" {
                self.connecting.remove(&t.name);
            }
        }
        let was_in_scope = self.in_scope();
        let mut receipts = Vec::new();
        for new_t in &new_targets {
            let old_t = self.targets.iter().find(|o| o.name == new_t.name);
            if new_t.state == "failed" || new_t.state == "expired" {
                let was_failed = old_t.is_some_and(|o| o.state == "failed" || o.state == "expired");
                let detail_changed = old_t.is_some_and(|o| o.detail != new_t.detail);
                if !was_failed || detail_changed {
                    *self.attempts.entry(new_t.name.clone()).or_insert(0) += 1;
                }
            }
            if new_t.state == "connected" && !self.receipted.contains(&new_t.name) {
                self.receipted.insert(new_t.name.clone());
                if was_in_scope {
                    receipts.push(connected_receipt(new_t, self.env_of(new_t)));
                }
            } else if new_t.state == "skipped" {
                self.receipted.insert(new_t.name.clone());
            }
        }
        if !new_targets.is_empty() {
            self.targets = new_targets;
        }
        if snap.settled == Some(true)
            && snap.settled_by.as_deref() == Some("deadline")
            && was_in_scope
            && self
                .targets
                .iter()
                .any(|t| !self.receipted.contains(&t.name))
        {
            receipts.push("Timed out".to_string());
        }
        receipts
    }

    pub fn mark_connecting(&mut self, target_name: &str) {
        self.connecting.insert(target_name.to_string());
    }

    pub fn unmark_connecting(&mut self, target_name: &str) {
        self.connecting.remove(target_name);
    }

    pub fn mark_skipped(&mut self, target_name: &str) {
        self.connecting.remove(target_name);
        self.local_skipped.insert(target_name.to_string());
        self.receipted.insert(target_name.to_string());
    }

    pub fn unmark_skipped(&mut self, target_name: &str) {
        self.local_skipped.remove(target_name);
        self.receipted.remove(target_name);
    }
}

fn connection_title(bot_name: &str, t: &ConnectionTarget) -> String {
    let name = &t.name;
    match t.action.as_str() {
        "install" if t.update == Some(true) => format!("{bot_name} wants to update {name}"),
        "install" => format!("{bot_name} wants to add {name}"),
        "authorize" => format!("{bot_name} wants to replace the key of {name}"),
        "enable" => format!("{bot_name} wants to turn on {name}"),
        "disable" => format!("{bot_name} wants to turn off {name}"),
        "remove" => format!("{bot_name} wants to remove {name}"),
        _ => format!("{bot_name} is waiting for you"),
    }
}

fn connection_target(t: &ConnectionTarget) -> String {
    let Some(launch) = &t.launch else {
        return String::new();
    };
    let current = launch.target.as_deref().unwrap_or("").trim();
    let previous = launch
        .previous_target
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty() && *p != current);
    match (t.update == Some(true), previous) {
        (true, Some(prev)) if !current.is_empty() => format!("{prev}\n→ {current}"),
        _ => current.to_string(),
    }
}

fn connection_detail(
    t: &ConnectionTarget,
    phase: ConnectionPhase,
    env: &[ConnectionEnvField],
) -> String {
    match phase {
        ConnectionPhase::Connecting => "Connecting…".to_string(),
        ConnectionPhase::Failed => {
            let reason = t.detail.as_deref().unwrap_or("").trim();
            if reason.is_empty() {
                "It did not connect.".to_string()
            } else if reason.ends_with('.') {
                format!("It did not connect: {reason}")
            } else {
                format!("It did not connect: {reason}.")
            }
        }
        ConnectionPhase::Pending => {
            if t.action == "authorize" {
                "Its settings stay. The old key goes.".to_string()
            } else if env.len() == 1 {
                if env[0].secret.unwrap_or(true) {
                    "A tool server on the gateway. It gets this key.".to_string()
                } else {
                    "A tool server on the gateway. It gets this value.".to_string()
                }
            } else if env.len() > 1 {
                "A tool server on the gateway. It gets these values.".to_string()
            } else {
                String::new()
            }
        }
    }
}

fn connection_action(
    t: &ConnectionTarget,
    phase: ConnectionPhase,
    env: &[ConnectionEnvField],
) -> &'static str {
    match phase {
        ConnectionPhase::Connecting => "",
        ConnectionPhase::Failed => "Try again",
        ConnectionPhase::Pending => {
            if env.is_empty() {
                "Allow"
            } else if t.action == "authorize" {
                "Replace"
            } else if t.update == Some(true) {
                "Update"
            } else {
                "Add"
            }
        }
    }
}

fn connected_receipt(t: &ConnectionTarget, env: &[ConnectionEnvField]) -> String {
    let count = t
        .tool_count
        .or_else(|| t.tools.as_ref().map(|tools| tools.len() as u32))
        .filter(|&n| n > 0);
    let suffix = match count {
        Some(1) => ", 1 tool".to_string(),
        Some(n) => format!(", {n} tools"),
        None => String::new(),
    };
    let name = &t.name;
    match t.action.as_str() {
        "install" => {
            let is_update = t.update == Some(true);
            if !env.is_empty() {
                let lead = if env.iter().any(|f| f.secret.unwrap_or(true)) {
                    "Key sent"
                } else {
                    "Values sent"
                };
                let verb = if is_update { "updated" } else { "added" };
                format!("{lead} · {name} {verb}{suffix}")
            } else {
                let verb = if is_update { "Updated" } else { "Added" };
                format!("{verb} {name}{suffix}")
            }
        }
        "authorize" => format!("Key replaced · {name}{suffix}"),
        "enable" => format!("Turned on {name}{suffix}"),
        "disable" => format!("Turned off {name}"),
        "remove" => format!("Removed {name}"),
        _ => format!("Connected {name}{suffix}"),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Asked {
    pub id: String,
    what: What,
}

#[derive(Debug, Clone, PartialEq)]
enum What {
    Approval {
        purpose: Purpose,
        command: String,
        reason: String,
        choices: Vec<ApprovalDecision>,
        /// The numbers of the jobs that it is about.
        jobs: Vec<u64>,
    },
    Question(Question),
    /// Questions that are answered one after another, and those that have an answer.
    Questions(Vec<Question>, HashSet<String>),
    Secret {
        kind: SecretKind,
        /// What the kind is asked for: the name of the password manager.
        of: String,
        detail: String,
        prompt: String,
    },
    Login {
        site: String,
    },
    Connection(Box<ConnectionOp>),
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Purpose {
    Command,
    File,
    Job,
    JobChange,
    Other,
}

/// How an answer goes back.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Way {
    /// A call that names the prompt, and the jobs that it is about.
    Prompt { jobs: Vec<u64> },
    /// The answer to one of the questions of a request.
    Lock {
        request_id: String,
        question_id: String,
    },
    /// The response to the request.
    Response,
}

#[derive(Default, Deserialize)]
struct KeyParams {
    env_var: String,
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    metadata: Option<KeyMetadata>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KeyMetadata {
    help: Option<String>,
}

#[derive(Deserialize)]
struct SudoParams {
    command: String,
}

#[derive(Deserialize)]
struct UnlockParams {
    display_name: String,
}

#[derive(Deserialize)]
struct CodeParams {
    site: Option<String>,
    hint: Option<String>,
}

#[derive(Deserialize)]
struct LoginParams {
    origin: String,
}

#[derive(Deserialize)]
struct QuestionsParams {
    questions: Vec<Question>,
    #[serde(default)]
    answers: Option<HashMap<String, Value>>,
}

fn read<T: DeserializeOwned>(params: &Value) -> Option<T> {
    T::deserialize(params).ok()
}

/// The texts that say something, one below another.
fn lines<'a>(texts: impl IntoIterator<Item = Option<&'a str>>) -> String {
    let texts = texts.into_iter().flatten().map(str::trim);
    texts
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

impl Asked {
    pub fn by_prompt(prompt: PendingPrompt) -> Self {
        let id = prompt.prompt_id.clone();
        let what = if prompt.kind == CLARIFY {
            question(prompt)
        } else {
            approval(prompt)
        };
        Self {
            id,
            what: what.unwrap_or(What::Unsupported),
        }
    }

    pub fn by_request(request: OpenRequest) -> Self {
        let params = &request.params;
        let secret = |kind, of: &str, detail: &str, prompt| What::Secret {
            kind,
            of: of.to_string(),
            detail: detail.to_string(),
            prompt,
        };
        let what = match request.method.as_str() {
            "secret" => read(params).map(|asked: KeyParams| {
                let help = asked.metadata.and_then(|m| m.help);
                let prompt = lines([asked.prompt.as_deref(), help.as_deref()]);
                secret(SecretKind::Key, "", &asked.env_var, prompt)
            }),
            "sudo" => read(params).map(|asked: SudoParams| {
                secret(SecretKind::Sudo, "", &asked.command, String::new())
            }),
            "vault.unlock_prompt" => read(params).map(|asked: UnlockParams| {
                secret(SecretKind::Unlock, &asked.display_name, "", String::new())
            }),
            "vault.code" => read(params).map(|asked: CodeParams| {
                let site = asked.site.unwrap_or_default();
                let hint = asked.hint.unwrap_or_default();
                secret(SecretKind::Code, "", &site, hint)
            }),
            "vault.save_login" => {
                read(params).map(|asked: LoginParams| What::Login { site: asked.origin })
            }
            "clarify" => read(params)
                .filter(|asked: &QuestionsParams| !asked.questions.is_empty())
                .map(|asked| {
                    let answered = asked.answers.unwrap_or_default().into_keys().collect();
                    What::Questions(asked.questions, answered)
                }),
            _ => None,
        };
        Self {
            id: request.id,
            what: what.unwrap_or(What::Unsupported),
        }
    }

    /// A `connection.request` event or `pending_connection` snapshot.
    pub fn by_connection(snapshot: ConnectionSnapshot) -> Self {
        let id = snapshot.op_id.clone();
        Self {
            id,
            what: What::Connection(Box::new(ConnectionOp::from_snapshot(snapshot))),
        }
    }

    pub fn is_connection(&self) -> bool {
        matches!(self.what, What::Connection(_))
    }

    pub fn connection(&self) -> Option<&ConnectionOp> {
        match &self.what {
            What::Connection(op) => Some(op),
            _ => None,
        }
    }

    pub fn connection_mut(&mut self) -> Option<&mut ConnectionOp> {
        match &mut self.what {
            What::Connection(op) => Some(op),
            _ => None,
        }
    }

    /// Something waits, and the gateway did not say what.
    pub fn unknown(id: String) -> Self {
        Self {
            id,
            what: What::Unsupported,
        }
    }

    /// The card, or nothing when all of it is among what is settled.
    pub fn card(
        &self,
        bot_name: &str,
        settled: &HashSet<String>,
        before: Option<&Request>,
        now_ms: i64,
    ) -> Option<Request> {
        if settled.contains(&self.id) {
            return None;
        }
        if let What::Connection(op) = &self.what {
            return op.card(bot_name, before, now_ms);
        }
        let place = match &self.what {
            What::Questions(questions, answered) => {
                Some(questions.iter().position(|question| {
                    !answered.contains(&question.qid) && !settled.contains(&self.id_of(question))
                })?)
            }
            _ => None,
        };
        let id = match (&self.what, place) {
            (What::Questions(questions, _), Some(place)) => self.id_of(&questions[place]),
            _ => self.id.clone(),
        };
        let since_ms = before
            .filter(|before| before.id() == id)
            .map_or(now_ms, Request::since_ms);
        let ask = |question: &Question, step| Request::Question {
            id: id.clone(),
            title: question.question.clone(),
            choices: question.choices.clone().unwrap_or_default(),
            multi_select: question.multi_select,
            step,
            since_ms,
        };
        Some(match &self.what {
            What::Approval {
                purpose,
                command,
                reason,
                choices,
                ..
            } => Request::Approval {
                id: id.clone(),
                title: purpose.title(bot_name),
                command: command.clone(),
                reason: reason.clone(),
                choices: choices.clone(),
                since_ms,
            },
            What::Question(question) => ask(question, None),
            What::Questions(questions, _) => {
                let place = place.unwrap_or_default();
                let step = (questions.len() > 1).then_some(QuestionStep {
                    number: place as u32 + 1,
                    count: questions.len() as u32,
                });
                ask(&questions[place], step)
            }
            What::Secret {
                kind,
                of,
                detail,
                prompt,
            } => Request::Secret {
                id: id.clone(),
                title: match kind {
                    SecretKind::Key => format!("{bot_name} needs an API key"),
                    SecretKind::Sudo => format!("{bot_name} needs the sudo password"),
                    SecretKind::Unlock => format!("Unlock {of}"),
                    SecretKind::Code => format!("{bot_name} needs a one-time code"),
                },
                kind: *kind,
                detail: detail.clone(),
                prompt: prompt.clone(),
                since_ms,
            },
            What::Login { site } => Request::Login {
                id: id.clone(),
                title: format!("{bot_name} wants to save a login"),
                site: site.clone(),
                since_ms,
            },
            What::Connection(_) => unreachable!(),
            What::Unsupported => Request::Unsupported {
                id: id.clone(),
                title: format!("{bot_name} is waiting for you"),
                since_ms,
            },
        })
    }

    /// The id of the card of one of its questions.
    fn id_of(&self, question: &Question) -> String {
        format!("{}/{}", self.id, question.qid)
    }

    /// The way back for the answer to the card with this id.
    pub fn way(&self, card_id: &str) -> Way {
        match &self.what {
            What::Approval { jobs, .. } => Way::Prompt { jobs: jobs.clone() },
            What::Question(_) => Way::Prompt { jobs: Vec::new() },
            What::Questions(questions, _) => questions
                .iter()
                .find(|question| self.id_of(question) == card_id)
                .map_or(Way::Response, |question| Way::Lock {
                    request_id: self.id.clone(),
                    question_id: question.qid.clone(),
                }),
            What::Secret { .. } | What::Login { .. } | What::Connection(_) | What::Unsupported => {
                Way::Response
            }
        }
    }
}

impl Purpose {
    fn title(self, bot_name: &str) -> String {
        match self {
            Purpose::Command => format!("{bot_name} wants to run a command"),
            Purpose::File => format!("{bot_name} wants to edit a file"),
            Purpose::Job => format!("{bot_name} wants to schedule a job"),
            Purpose::JobChange => format!("{bot_name} wants to change a job"),
            Purpose::Other => format!("{bot_name} asks for your approval"),
        }
    }
}

fn question(prompt: PendingPrompt) -> Option<What> {
    Some(What::Question(Question {
        qid: String::new(),
        question: prompt.question.filter(|text| !text.trim().is_empty())?,
        choices: prompt.choices,
        multi_select: prompt.multi_select,
    }))
}

fn approval(prompt: PendingPrompt) -> Option<What> {
    let command = prompt.command.unwrap_or_default();
    let edits_a_file =
        prompt.edit.is_some() || prompt.file_diff.is_some() || command.starts_with(GUARDED_WRITE);
    let purpose = match prompt.approval_kind.as_deref() {
        _ if edits_a_file => Purpose::File,
        None => Purpose::Command,
        Some(SCHEDULE) => Purpose::Job,
        Some(SCHEDULE_EDIT) => Purpose::JobChange,
        Some(_) => Purpose::Other,
    };
    let shown = if let Some(edit) = &prompt.edit {
        let new = edit.new_text.as_deref().unwrap_or_default();
        let old = edit.old_text.as_deref().unwrap_or_default();
        format!("{}\n{}", edit.path, changed_lines(old, new))
    } else if let Some(file) = &prompt.file_diff {
        format!("{}\n{}", file.path, file.diff)
    } else if !prompt.jobs.is_empty() {
        let jobs = prompt.jobs.iter();
        jobs.map(|job| lines([Some(job.name.as_str()), Some(job.summary.as_str())]))
            .collect::<Vec<_>>()
            .join("\n\n")
    } else if let Some(file) = command.strip_prefix(GUARDED_WRITE) {
        file.strip_suffix('>').unwrap_or(file).to_string()
    } else {
        command
    };
    // He is never asked to allow something that the card does not say.
    if shown.trim().is_empty() {
        return None;
    }
    let offered = prompt.choices.as_deref();
    let offers = |choice: &str| match offered {
        Some(offered) => offered.iter().any(|one| one == choice),
        None => choice != ALLOW_SESSION,
    };
    let known = [
        (DENY, ApprovalDecision::Deny),
        (ALLOW_SESSION, ApprovalDecision::AllowSession),
        (ALLOW_ONCE, ApprovalDecision::AllowOnce),
    ];
    let choices: Vec<_> = known
        .into_iter()
        .filter_map(|(name, decision)| offers(name).then_some(decision))
        .collect();
    if choices.is_empty() {
        return None;
    }
    Some(What::Approval {
        purpose,
        command: shown,
        reason: prompt.description.unwrap_or_default(),
        choices,
        jobs: prompt.jobs.iter().map(|job| job.index).collect(),
    })
}

/// What changes between two texts, from the first line that differs to the last one, with a few
/// lines around it.
fn changed_lines(old: &str, new: &str) -> String {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let same = |pair: &(&&str, &&str)| pair.0 == pair.1;
    let head = old.iter().zip(&new).take_while(same).count();
    let shorter = old.len().min(new.len()) - head;
    let tail = old.iter().rev().zip(new.iter().rev());
    let tail = tail.take_while(same).count().min(shorter);
    let first = head.saturating_sub(CONTEXT_LINES);
    let end = old.len() - tail;
    let last = (end + CONTEXT_LINES).min(old.len());

    let mut lines = Vec::new();
    if first > 0 {
        lines.push(LEFT_OUT.to_string());
    }
    let mut add = |sign: &str, some: &[&str]| {
        lines.extend(some.iter().map(|line| format!("{sign} {line}")));
    };
    add(" ", &old[first..head]);
    add("-", &old[head..end]);
    add("+", &new[head..new.len() - tail]);
    add(" ", &old[end..last]);
    if last < old.len() {
        lines.push(LEFT_OUT.to_string());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::changed_lines;

    #[test]
    fn a_change_shows_with_the_lines_around_it() {
        let numbers = |changed: &str| {
            let line = |n: u32| match n {
                6 => changed.to_string(),
                n => n.to_string(),
            };
            (1..=12)
                .map(line)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let around = |middle: &str| format!("  ⋯\n  3\n  4\n  5\n{middle}\n  7\n  8\n  9\n  ⋯");
        let cases = [
            (numbers("6"), numbers("six"), around("- 6\n+ six")),
            (numbers("6"), numbers(""), around("- 6")),
            (numbers(""), numbers("6"), around("+ 6")),
            (String::new(), "a\nb".into(), "+ a\n+ b".into()),
            ("a\na".into(), "a\na\na".into(), "  a\n  a\n+ a".into()),
        ];
        for (old, new, wanted) in cases {
            assert_eq!(changed_lines(&old, &new), wanted);
        }
    }
}
