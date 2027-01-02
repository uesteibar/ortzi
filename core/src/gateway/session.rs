//! What the gateway said, applied to the state of the core: the roster, the stored rows and the
//! order of a live turn. No network here.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::asked::{Asked, Way};
use super::attach;
use super::catalog;
use super::engine::roster::Bots;
use super::face::{self, face};
use super::failed;
use super::map::{self, Kept};
use super::notes;
use super::pictures::Pictures;
use super::queue::{Replacement, Waiting};
use super::silent;
use super::subagents::{self, Delegation, Step, Subagents, Told};
use super::tasks::{self, Commands};
use super::turn::Turn;
use super::unsent::{self, Failure, Payload};
use super::wire::{
    Capability, Complete, Guard, Info, ModelOptions, Notice, PendingInput, Profile, ProviderModels,
    ReadState, Row, Signal, StoredSession, TextPlace, Transcript, TreeProject, UsedModel,
};
use super::words::words;
use crate::backend::{Attached, Unsent};
use crate::chat_files::{ChatFiles, cut_in_words, id_of};
use crate::project;
use crate::state::{Bot, Conv, Fallback, Model, Offer, Project, Question, World};
use crate::steps::{self, Doing, WORKING, WRITING, Work};
use crate::view::*;

mod files;
pub(super) use files::Place;

/// How the gateway answered a change: taken, stopped by a guard, or refused, with the reason when
/// it gave one.
pub(crate) type Outcome = Result<Option<Guard>, Option<String>>;

/// The sessions that he starts himself. Cron, chat platforms and subagents stay out.
pub(crate) const KEPT_SOURCES: [&str; 6] = ["local", "desktop", "gui", "tui", "cli", "acp"];
const PLACEHOLDER_CHAT: &str = "chat:";
pub(super) const BOT_CHAT: &str = "Bot chat";
pub(super) const UNTITLED: &str = "Untitled";
pub(super) const WAITING: &str = "waiting";
/// The status of a session with a message that waits to run and no turn yet. A held queue keeps
/// it for as long as it is held.
pub(super) const ABOUT_TO_START: &str = "starting";
const BUSY: [&str; 2] = ["working", ABOUT_TO_START];
/// The status of a pending input that the running turn answers.
const STARTED: &str = "started";
/// How a turn ends that was not stopped and did not fail.
const COMPLETED: &str = "complete";

/// Stored session id → the status that the gateway gives it.
pub(crate) type Statuses = BTreeMap<String, String>;

/// One reading of what the roster shows: of all bots, or of some.
pub(crate) struct Listing {
    /// All that there are, whatever was read.
    pub profiles: Vec<Profile>,
    /// The bots that were read. What follows is theirs: of the others, everything stays.
    pub read: Bots,
    pub sessions: Vec<StoredSession>,
    /// Bot → its projects. A bot is missing when its reading fails: then none of its sessions
    /// has a project.
    pub trees: HashMap<String, Vec<TreeProject>>,
    /// Bot → what of it works and waits.
    pub statuses: BTreeMap<String, Statuses>,
    /// What the waiting sessions ask, by conversation id.
    pub asked: HashMap<String, Vec<Asked>>,
    /// The conversations that are listed as starting only because their queue is held.
    pub held: HashSet<String>,
    /// Bot → the sessions that subagents run for, and when that was asked. One whose reading
    /// failed is missing: the gateway may have no such list.
    pub at_work: Vec<(String, Instant, HashSet<String>)>,
    /// The newest rows of the bot chats that changed, by conversation id.
    pub pages: Vec<(String, Transcript)>,
    /// When the reading began.
    pub started: Instant,
    /// Everything is in it. A first roster has only the bots, their projects and sessions: what
    /// works, what is asked and the rows follow in the same reading.
    pub whole: bool,
}

impl Listing {
    pub fn first(
        profiles: Vec<Profile>,
        sessions: Vec<StoredSession>,
        trees: HashMap<String, Vec<TreeProject>>,
        started: Instant,
    ) -> Self {
        Self {
            profiles,
            read: Bots::All,
            sessions,
            trees,
            statuses: BTreeMap::new(),
            asked: HashMap::new(),
            held: HashSet::new(),
            at_work: Vec::new(),
            pages: Vec::new(),
            started,
            whole: false,
        }
    }
}

/// A change of a setting of a session.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Change {
    pub operation: &'static str,
    pub payload: Value,
    /// For a level that he chose: the model that the conversation showed when he did.
    pub for_model: Option<String>,
}

impl Change {
    pub const MODEL: &str = "model";
    pub const ARCHIVE: &str = "archive";
    pub const EFFORT: &str = "reasoning";
    /// The effort in the payload of a change of the model.
    const MODEL_EFFORT: &str = "reasoning";
    /// His yes to a guard, in the payload of a change of the model.
    const CONFIRM: &str = "confirm";
    /// What the gateway files next to a session in its list: here, whether it is read.
    pub const SIDEBAR: &str = "sidebar";
    /// A new title. It is never held for later, and its answer is waited for.
    pub const RENAME: &str = "rename";

    /// Whether it is a pick for the agent that the session runs with, and not something that the
    /// gateway stores with the session.
    pub fn picks(&self) -> bool {
        self.operation == Self::MODEL || self.operation == Self::EFFORT
    }

    pub fn rename(title: &str) -> Self {
        Change {
            operation: Self::RENAME,
            payload: json!({"title": title}),
            for_model: None,
        }
    }

    pub fn unread(unread: bool) -> Self {
        Change {
            operation: Self::SIDEBAR,
            payload: json!({"unread": unread}),
            for_model: None,
        }
    }

    pub fn pinned(pinned: bool) -> Self {
        Change {
            operation: Self::SIDEBAR,
            payload: json!({"pinned": pinned}),
            for_model: None,
        }
    }

    pub fn archived(archived: bool) -> Self {
        Change {
            operation: Self::ARCHIVE,
            payload: json!({"archived": archived}),
            for_model: None,
        }
    }

    /// To a model that is named as [`model_id`] names it.
    /// The model, and the effort to use it with. The gateway takes both or none.
    pub fn model(id: &str, effort: Option<Effort>) -> Self {
        let (provider, model) = id.split_once('/').unwrap_or(("", id));
        let mut payload = json!({"model": model, "provider": provider});
        if let Some(effort) = effort {
            payload[Self::MODEL_EFFORT] = json!(effort);
        }
        Change {
            operation: Self::MODEL,
            payload,
            for_model: None,
        }
    }

    /// A change of the model that carries his yes to a guard.
    pub fn confirmed(payload: Value) -> Self {
        Change {
            operation: Self::MODEL,
            payload,
            for_model: None,
        }
    }

    pub fn effort(effort: Effort) -> Self {
        Change {
            operation: Self::EFFORT,
            payload: json!({"effort": effort}),
            for_model: None,
        }
    }

    pub fn chosen_for(mut self, model_id: Option<String>) -> Self {
        self.for_model = model_id.filter(|id| !id.is_empty());
        self
    }

    /// The model or the level that he asked for, without what comes along with it.
    fn choice(&self) -> Value {
        match self.operation {
            Self::MODEL => json!([self.payload["model"], self.payload["provider"]]),
            _ => self.payload["effort"].clone(),
        }
    }

    /// Whether it carries his yes to a guard.
    fn is_yes(&self) -> bool {
        self.payload.get(Self::CONFIRM).is_some()
    }

    /// The level that a change of the level asks for.
    fn level(&self) -> Option<Effort> {
        serde_json::from_value(self.payload["effort"].clone()).ok()
    }

    /// What one sentence calls it: a model or a level.
    fn called(&self) -> Option<String> {
        match self.operation {
            Self::MODEL => Some(format!("model {}", self.payload["model"].as_str()?)),
            Self::EFFORT => Some(format!("effort {}", self.level()?.label())),
            _ => None,
        }
    }
}

/// The id by which Ortzi names a model of a provider.
pub(crate) fn model_id(provider: &str, model: &str) -> String {
    format!("{provider}/{model}")
}

/// Whether a bot has no chat yet.
pub(crate) fn is_placeholder(conversation_id: &str) -> bool {
    conversation_id.starts_with(PLACEHOLDER_CHAT)
}

/// What a write of a session has to name. The gateway only counts them up.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Fences {
    pub revision: u64,
    pub generation: u64,
}

impl Fences {
    /// Takes in what is said of them. Word that is older takes nothing back.
    fn hear(&mut self, revision: Option<u64>, generation: Option<u64>) {
        self.revision = self.revision.max(revision.unwrap_or_default());
        self.generation = self.generation.max(generation.unwrap_or_default());
    }
}

/// What `session.resume` or `session.create` answered. The answer can arrive after newer news.
#[derive(Clone)]
pub struct Reported {
    /// When it was asked: the gateway knew at least what had happened by then.
    pub asked: Instant,
    pub state: Info,
    /// Open `manage_connections` operation reported by `session.resume`, if any.
    pub pending_connection: Option<Asked>,
}

#[derive(Default)]
struct Thread {
    profile: String,
    /// The session that carries the bot chat on after a compression.
    resolved_id: Option<String>,
    rows: BTreeMap<i64, Row>,
    /// What the bot did between the row before them and the first of them.
    before: Vec<Work>,
    /// The long commands that the rows and the tool events told of.
    commands: Commands,
    /// The subagents that its bot started, and how each is.
    subagents: Subagents,
    /// The turns that the rows do not stand for yet, oldest first.
    turns: Vec<Turn>,
    /// The steps that the status line has shown, as long as the conversation is held.
    watched: HashSet<String>,
    /// What this device saw of the finished turns and the rows do not say.
    kept: Kept,
    /// The submissions whose turns are over, so that late news does not bring them back.
    done: HashSet<String>,
    /// What the gateway has taken in and not finished.
    pending: Vec<PendingInput>,
    queue: Waiting,
    /// Bubble id → what a message that did not go was sent with.
    unsent: HashMap<String, Payload>,
    /// Submission id → what the queue calls name it by.
    admissions: HashMap<String, String>,
    /// Which run of the session the gateway is at: calls that act on it name it.
    generation: Option<u64>,
    /// What a write of the session names: the latest from the list and from the gateway's words.
    fences: Fences,
    /// The turn id of the last turn that started.
    turn_id: Option<String>,
    /// The requests that are answered or over: news that is older must not show them again.
    settled: HashSet<String>,
    /// What the card on screen comes from.
    open: Option<Asked>,
    /// When a request was last asked or settled: a listing that is older knows nothing of it.
    asked: Option<Instant>,
    /// When the running turn, or the last one, began, and when the last one ended: an answer
    /// that was asked before knows nothing of it.
    began: Option<Instant>,
    /// When the gateway last said what the session runs with and what waits in it.
    told: Option<Instant>,
    /// When the title was last changed: a listing that was asked before has the old one.
    renamed: Option<Instant>,
    /// When the newest page of rows that is applied was asked for.
    paged: Option<Instant>,
    /// Where the rows before the held ones are read from, and whether that read is under way.
    older: Option<String>,
    reading_older: bool,
    /// The newest row that ends a turn which is over: what comes after it is of a later one.
    settled_row: i64,
    /// The gateway runs a turn.
    busy: bool,
    /// When the last one ended, by the clock of this device.
    free_ms: i64,
    /// What is applied now happened before, at a time that nothing says.
    replays: bool,
    /// The newest reply he saw, or the last activity at start.
    seen_ms: Option<i64>,
    /// The gateway's read mark as it was heard last.
    mark: Option<Mark>,
    /// When the gateway last took a mark of his.
    mark_written: Option<Instant>,
    /// The next rows are the first of a bot chat that was there at start: he has read them.
    read_at_start: bool,
    /// The last activity that was read.
    listed_ms: i64,
    ended: Option<Instant>,
    /// The model, its provider and the effort that the gateway last named. A report counts when
    /// it says something new: an old one does not undo his choice.
    heard_model: Option<String>,
    heard_provider: Option<String>,
    heard_effort: Option<String>,
    /// The model and provider that the session holds, as a resume, a change or a fallback notice
    /// said. A turn can run on another one.
    holds: Option<(String, Option<String>)>,
    /// The model that the listing names: the one that ran the last turn.
    row: Option<String>,
    /// What the gateway said when the last turn switched to a fallback model.
    fell: Option<Notice>,
    heard_archived: Option<bool>,
    /// When the gateway last took an archive or a restore of his.
    archive_answered: Option<Instant>,
    /// The pin as the gateway last gave it, or as it was before he first asked for another.
    heard_pinned: Option<Option<bool>>,
    /// The pins of his that the gateway has not answered.
    pinning: usize,
    /// When it last answered one.
    pin_answered: Option<Instant>,
    /// The changes of settings that the gateway has not answered.
    changing: usize,
    /// His yes to a guard is on its way. An ask that passes it is the one that it answers.
    saying_yes: bool,
    /// When the gateway answered the last choice of a model or a level. What was asked before
    /// that says nothing about them.
    answered: Option<Instant>,
    /// A choice of them was refused, or what runs was read after one, and the conversation does
    /// not show it yet.
    refused: bool,
    read_back: bool,
    /// The choices that he made during a turn, to send again when it ends.
    held: Vec<Change>,
    /// Operation → what he asked for last. The refusal of an older choice is not news.
    chose: HashMap<&'static str, Value>,
    /// Bubble id → the seconds of the voice note that it was. The gateway stores the words only,
    /// so this core alone knows.
    voices: HashMap<String, u32>,
    /// The files and pictures that its messages name.
    files: ChatFiles,
    /// A listing of this run had it.
    listed: bool,
    /// When its rows were let go, and how new the listing knew the chat to be then. What was read
    /// before that does not bring them back, and the roster keeps the line that they gave until
    /// the chat changes: the gateway's line can differ from it.
    released: Option<(Instant, i64)>,
}

impl Thread {
    /// Takes the gateway's read mark, which counts when it says something new: it can be from
    /// before he read here.
    fn hear_mark(&mut self, conv: &mut Conv, mark: Mark) {
        if self.mark == Some(mark) {
            return;
        }
        self.mark = Some(mark);
        conv.unread = mark.unread && !conv.archived;
        conv.seen_ms = (mark.read_ms > 0).then_some(mark.read_ms);
        if conv.seen_ms.is_some() {
            self.seen_ms = conv.seen_ms;
            self.read_at_start = false;
        }
        self.discount_silence(conv);
    }

    /// The gateway counts a reply that is the marker as news. It is none. One that he marked
    /// unread himself stays so.
    fn discount_silence(&self, conv: &mut Conv) {
        if let Some(mark) = self.mark
            && mark.unread
            && mark.read_ms > 0
            && map::only_silent_since(&self.rows, self.live_from(), mark.read_ms)
        {
            conv.unread = false;
        }
    }

    /// Takes what the gateway says that the session runs with, as it was asked for or heard at
    /// `asked`.
    fn hear(
        &mut self,
        models: &[Model],
        conv: Option<&mut Conv>,
        asked: Instant,
        model: Option<&str>,
        provider: Option<&str>,
        effort: Option<&str>,
    ) {
        if self.answered.is_some_and(|answered| asked < answered) {
            return;
        }
        // Two providers can offer a model of one name, so the provider is news on its own.
        let renamed = model.is_some_and(|m| self.heard_model.as_deref() != Some(m));
        let moved = provider.is_some_and(|p| self.heard_provider.as_deref() != Some(p));
        let effort = effort.filter(|e| self.heard_effort.as_deref() != Some(e));
        if renamed {
            self.heard_model = model.map(str::to_string);
            self.heard_provider = None;
        }
        if let Some(provider) = provider {
            self.heard_provider = Some(provider.to_string());
        }
        if let Some(effort) = effort {
            self.heard_effort = Some(effort.to_string());
        }
        // While his change is on the way, what the gateway says is from before it.
        let Some(conv) = conv.filter(|_| self.changing == 0) else {
            return;
        };
        if renamed || moved {
            self.show_model(models, conv);
        }
        if let Some(effort) = effort.and_then(effort_named) {
            conv.effort = effort;
        }
    }

    /// Takes the model that a resume names, asked for at `asked`: the one the session holds.
    fn hold(&mut self, asked: Instant, state: &Info) {
        if self.answered.is_none_or(|answered| answered <= asked)
            && let Some(model) = &state.model
        {
            self.holds = Some((model.clone(), state.provider.clone()));
        }
    }

    /// Whether a choice of a model waits for the turn to end.
    fn waits(&self) -> bool {
        self.held.iter().any(|held| held.operation == Change::MODEL)
    }

    /// Whether the session runs this model and no other choice of one is on its way.
    fn settled_on(&self, models: &[Model], model_id: &str) -> bool {
        // A turn that fell back does not change what the session holds.
        let held = self.holds.as_ref().filter(|_| self.fallen().is_some());
        let (model, provider) = match held {
            Some((model, provider)) => (Some(model), provider.as_deref()),
            None => (self.heard_model.as_ref(), self.heard_provider.as_deref()),
        };
        self.changing == 0
            && !self.waits()
            && provider.is_some()
            && model.is_some_and(|model| listed(models, model, provider) == model_id)
    }

    /// The last turn, when it ran on another model than the one held. The live notice says more
    /// than the listing, which names the model only.
    fn fallen(&self) -> Option<Fallen<'_>> {
        if self.changing > 0 || self.waits() {
            return None;
        }
        if let Some(notice) = &self.fell {
            return Some(Fallen {
                held: (&notice.from.0, Some(&notice.from.1)),
                ran: (&notice.to.0, Some(&notice.to.1)),
                reason: Some(&notice.reason),
            });
        }
        let (model, provider) = self.holds.as_ref()?;
        let ran = self.row.as_ref().filter(|ran| *ran != model)?;
        Some(Fallen {
            held: (model, provider.as_deref()),
            ran: (ran, None),
            reason: None,
        })
    }

    /// The model that the gateway last named, if it named one.
    fn runs(&self, models: &[Model]) -> Option<String> {
        let model = self.heard_model.as_ref()?;
        Some(listed(models, model, self.heard_provider.as_deref()))
    }

    fn show_model(&self, models: &[Model], conv: &mut Conv) {
        if let Some(model) = self.runs(models) {
            conv.model_id = model;
            conv.provider = self.heard_provider.clone();
        }
    }

    /// Shows what the gateway runs, in place of a choice of his. `refused`: that choice was not
    /// taken.
    fn show_runs(&self, models: &[Model], conv: &mut Conv, refused: bool) {
        self.show_model(models, conv);
        match self.heard_effort.as_deref().map(effort_named) {
            Some(Some(effort)) => conv.effort = effort,
            // The gateway names no level: after a refusal that is its default.
            Some(None) if refused => conv.effort = Effort::High,
            _ => {}
        }
    }
}

/// A turn that ran on another model than the one the session holds: each as name and provider.
struct Fallen<'a> {
    held: (&'a str, Option<&'a str>),
    ran: (&'a str, Option<&'a str>),
    reason: Option<&'a str>,
}

/// Puts the gateway's question on a change of the model to him. `payload`: the change it is about.
fn ask(world: &mut World, id: &str, payload: &Value, guard: &Guard) {
    let Some(token) = &guard.confirm else {
        return;
    };
    let named = |field: &str| payload[field].as_str();
    let model = guard.target_model.as_deref().or_else(|| named("model"));
    let provider = guard
        .target_provider
        .as_deref()
        .or_else(|| named("provider"));
    let model_id = listed(&world.models, model.unwrap_or_default(), provider);
    let mut yes = payload.clone();
    yes[Change::CONFIRM] = json!(token);
    let before = world.questions.get(id);
    let dropped = before.is_some_and(|before| before.dropped && before.model_id == model_id);
    let question = Question {
        model_id,
        provider: provider.map(str::to_string),
        effort: serde_json::from_value(payload[Change::MODEL_EFFORT].clone()).ok(),
        text: plain(guard.confirm_message.as_deref().unwrap_or_default()),
        payload: yes,
        dropped,
    };
    world.questions.insert(id.to_string(), question);
}

/// The gateway's warning without the marks of its banners and its blank lines. Its words stay.
fn plain(message: &str) -> String {
    let lines = message.lines().map(|line| match line.trim() {
        banner if banner.starts_with("!!!") => banner.trim_matches('!').trim(),
        line => line,
    });
    let lines: Vec<_> = lines.filter(|line| !line.is_empty()).collect();
    lines.join("\n")
}

/// The listed model that the gateway means by a name, and by a provider when it names one. A model
/// of another provider is never taken for it: one that is not listed keeps its bare name.
fn listed(models: &[Model], name: &str, provider: Option<&str>) -> String {
    let provider = provider.filter(|provider| !provider.is_empty());
    let of_provider =
        |m: &&Model| provider.is_none_or(|p| m.group == p || m.spellings.iter().any(|s| s == p));
    models
        .iter()
        .filter(|m| m.name == name)
        .find(of_provider)
        .map_or_else(|| name.to_string(), |m| m.id.clone())
}

/// Keeps a model that the gateway named, unless it is known already.
fn learn(world: &mut World, provider: &ProviderModels, name: &str) {
    let id = model_id(&provider.slug, name);
    if world.model(&id).is_some() {
        return;
    }
    let price = provider.pricing.get(name).and_then(|price| {
        Some(ModelPrice {
            input: price.input.clone()?,
            output: price.output.clone()?,
            free: price.free,
        })
    });
    world.models.push(Model {
        id,
        name: name.to_string(),
        provider: provider.name.clone(),
        group: provider.slug.clone(),
        spellings: provider.aliases.clone(),
        efforts: levels(provider.capabilities.get(name)),
        price,
    });
}

/// The levels that a model offers, from least to most, by what the gateway says about it.
fn levels(said: Option<&Capability>) -> Vec<Effort> {
    let Some(said) = said else {
        return Effort::ALL.to_vec();
    };
    if said.reasoning == Some(false) {
        return Vec::new();
    }
    let declared = said.reasoning_efforts.as_deref().unwrap_or_default();
    Effort::ALL
        .into_iter()
        .filter(|level| match level {
            // Thinking turned off. It is not one of the levels that a model declares.
            Effort::None => said.can_disable_reasoning != Some(false),
            // The gateway refuses it where it does not offer it.
            Effort::Persistent => said.persistent_reasoning == Some(true),
            level => declared.is_empty() || declared.iter().any(|word| word == level.word()),
        })
        .collect()
}

/// A session that names no effort has the one of its bot, which the gateway does not tell.
fn effort_named(name: &str) -> Option<Effort> {
    // A level that a later gateway adds is shown as high.
    (!name.is_empty()).then(|| Effort::named(name).unwrap_or(Effort::High))
}

impl Thread {
    /// The row from which on the live turns stand for the rows.
    fn live_from(&self) -> Option<i64> {
        self.turns.first().and_then(|turn| self.begins_at(turn))
    }

    /// The row of the message that started a turn: the held one, else the one that the gateway
    /// named when the turn ended, which may be older than the held rows.
    fn message_row(&self, turn: &Turn) -> Option<i64> {
        map::message_row(&self.rows, &turn.sent(), &self.kept).or(turn.row)
    }

    /// Where the rows of a turn begin: with its message, or what stands for it.
    fn begins_at(&self, turn: &Turn) -> Option<i64> {
        self.message_row(turn).or_else(|| self.above_held(turn))
    }

    /// For a turn whose message is before all the held rows: no turn begins in them, and they
    /// reach past what was there before this one.
    fn above_held(&self, turn: &Turn) -> Option<i64> {
        let first = *self.rows.keys().next()?;
        let reaches_into = self.newest_held() > turn.after_row.max(self.settled_row);
        let begins = |(id, row): (&i64, &Row)| map::begins_turn(*id, row, true, &self.kept);
        let all_its =
            turn.started && self.older.is_some() && reaches_into && !self.rows.iter().any(begins);
        all_its.then_some(first - 1)
    }

    /// Lets the files know the files of the pages that the bot opened.
    fn learn_pages(&mut self) {
        let rows = self.rows.values();
        let calls = rows.flat_map(|row| row.called.iter().chain(&row.called_before));
        let calls = calls.chain(self.turns.iter().flat_map(Turn::calls));
        let opened = calls.filter_map(|call| call.opened.as_ref());
        let files: Vec<(String, String)> = opened
            .filter_map(|opened| {
                let path = opened.path.clone()?;
                Some((id_of(&path), path))
            })
            .collect();
        for (id, path) in files {
            self.files.page(&id, &path);
        }
    }

    fn newest_held(&self) -> i64 {
        self.rows.keys().next_back().copied().unwrap_or(0)
    }

    /// Whether taking this newest page by itself would take off the screen something of a turn
    /// that is over: its own message and replies, or held rows that the page does not reach.
    fn would_lose(&self, page: &Transcript) -> bool {
        let over = |t: &&Turn| {
            let seen = t.started || t.final_row.is_some();
            seen && (t.ended.is_some() || t.over) && t.ran.is_none()
        };
        let mut over = self.turns.iter().filter(over).peekable();
        if over.peek().is_none() {
            return false;
        }
        let first = page.first_row_id().unwrap_or(i64::MAX);
        let reaches = self.rows.range(first..).next().is_some();
        if !reaches && !self.rows.is_empty() {
            return true;
        }
        let rows = page.rows.iter();
        let rows: BTreeMap<i64, Row> = rows
            .filter_map(|row| Some((row.row_id?, row.clone())))
            .collect();
        let begins = |(id, row): (&i64, &Row)| map::begins_turn(*id, row, true, &self.kept);
        over.any(|turn| {
            let found = map::message_row(&rows, &turn.sent(), &self.kept).is_some();
            // Whether these rows reach the end of the turn, which then takes its place.
            let takes = match turn.final_row {
                Some(row) => row >= first,
                None => found || turn.row.is_some() || !rows.iter().any(begins),
            };
            let has_message = match turn.row {
                Some(row) => row >= first || (reaches && self.rows.contains_key(&row)),
                None => found || (reaches && self.message_row(turn).is_some()),
            };
            takes && !has_message
        })
    }

    /// What the rows hold of the reply of a turn.
    fn saved(&self, turn: &Turn) -> Vec<map::Stored<'_>> {
        let own = self.begins_at(turn);
        own.map_or_else(Vec::new, |own| {
            map::stored_after(&self.rows, own, &self.kept)
        })
    }

    /// Splits the replies of the live turns where their rows show a steer that was not sent from
    /// here. No event names one.
    fn take_steers(&mut self) {
        for index in 0..self.turns.len() {
            let Some(own) = self.begins_at(&self.turns[index]) else {
                continue;
            };
            let turn = &mut self.turns[index];
            for steer in map::steers_after(&self.rows, own, &self.kept) {
                turn.take_steer(&steer, &self.kept);
            }
        }
    }

    /// Splits the reply of the turn that the events are about, if there is one.
    fn split_reply(&mut self, item: Item) -> bool {
        let Some(at) = self.receiving_at() else {
            return false;
        };
        let above_row = self.newest_held();
        self.turns[at].cut(item, above_row);
        true
    }

    /// The turn that the status line is about: the one that runs, or waits to, else the last one
    /// that waits for its rows. One that he stopped, or that failed, is none of these: what it did
    /// is its "Worked" line at once.
    fn at_work(&self) -> Option<&Turn> {
        let mut turns = self
            .turns
            .iter()
            .filter(|turn| turn.live() && !turn.stopped && turn.failed.is_none());
        let receives = |turn: &&Turn| turn.receives();
        let started = turns.clone().find(|turn| turn.receives() && turn.started);
        started
            .or_else(|| turns.clone().find(receives))
            .or_else(|| turns.next_back())
    }

    /// Whether a turn began before the held rows: it was taken up in its middle, and they do not
    /// have its message.
    fn cut_off(&self, turn: &Turn) -> bool {
        let held = |row: i64| self.rows.contains_key(&row);
        turn.began_ms.is_none() && !self.message_row(turn).is_some_and(held)
    }

    /// What the rows say that the bot did in a turn.
    fn stored_steps(&self, turn: &Turn) -> Vec<Work> {
        let own = self.begins_at(turn);
        if own.is_none() && !self.cut_off(turn) {
            return Vec::new();
        }
        map::stored_steps(&self.rows, own, &self.before, &self.kept)
    }

    /// When the turn of the status line began, and its steps.
    fn doing(&self) -> Option<(i64, Vec<Work>)> {
        let turn = self.at_work()?;
        let own = self.begins_at(turn).and_then(|own| self.rows.get(&own));
        let stored_ms = || own?.timestamp.map(map::millis);
        let began_ms = turn.began_ms.or_else(stored_ms);
        let steps = turn.did(self.stored_steps(turn));
        Some((began_ms.unwrap_or(turn.bubble.time_ms), steps))
    }

    fn items(&self, bots: &[Bot]) -> Vec<Item> {
        let at_work = self.at_work();
        let live_from = self.live_from();
        // A live turn that all the held rows are of: its own line counts what is before them.
        let first = self.rows.keys().next();
        let all_live = live_from
            .zip(first)
            .is_some_and(|(from, first)| from < *first);
        let before = map::Before {
            steps: &self.before,
            more: self.older.is_some(),
            runs: all_live || at_work.is_some_and(|turn| self.cut_off(turn)),
        };
        let (mut items, asked) = map::items(&self.rows, &before, live_from, &self.kept, bots);
        for turn in &self.turns {
            let stored = match turn.missed() {
                true => self.saved(turn),
                false => Vec::new(),
            };
            let from = items.len();
            items.extend(turn.items(&asked, bots, &stored));
            let waits = at_work.is_some_and(|at_work| std::ptr::eq(at_work, turn));
            if turn.over || turn.stopped || turn.ended.is_some() && !waits {
                let worked = turn.worked(self.stored_steps(turn), !self.cut_off(turn));
                worked.put(&mut items, from);
            }
        }
        for item in &mut items {
            if let ItemBody::User { voice_seconds, .. } = &mut item.body {
                *voice_seconds = self.voices.get(&item.id).copied();
            }
            self.subagents.tell(&mut item.body);
        }
        items
    }

    /// Finds out which call each subagent came of, from the rows and the live turns.
    fn follow_subagents(&mut self) {
        let rows = self.rows.values().flat_map(|row| {
            let before = row.called_before.iter().map(Step::Called);
            let reported = std::iter::once(Step::Reported(&row.reports));
            let after = row.called.iter().map(Step::Called);
            before.chain(reported).chain(after)
        });
        let turns = self.turns.iter().flat_map(|turn| {
            let reported = std::iter::once(Step::Reported(&turn.reports));
            reported.chain(turn.calls().map(Step::Called))
        });
        self.subagents.follow(rows.chain(turns));
    }

    /// Whether an item is the line of a turn whose steps the status line has shown.
    fn watched_line(&self, item: &Item) -> bool {
        let ItemBody::Worked { steps, .. } = &item.body else {
            return false;
        };
        steps.iter().any(|step| self.watched.contains(&step.id))
    }

    fn running(&self) -> Option<&Turn> {
        self.turns.iter().find(|t| t.live())
    }

    /// Whether a turn is still to come to an end: a queued message, or one that was sent.
    fn goes_on(&self) -> bool {
        self.queue.next_comes() || self.turns.iter().any(Turn::receives)
    }

    /// The turn that the events are about: the one that started, else the one that waits to.
    fn receiving(&mut self) -> Option<&mut Turn> {
        let at = self.receiving_at()?;
        self.turns.get_mut(at)
    }

    fn receiving_at(&self) -> Option<usize> {
        let started = self.turns.iter().position(|t| t.receives() && t.started);
        started.or_else(|| self.turns.iter().position(Turn::receives))
    }

    /// Whether the rows reach the end of a turn.
    fn stored(&self, turn: &Turn) -> bool {
        // A command that was answered by itself has no row: it waits only for what is before it.
        if turn.ran.is_some() {
            let first = self.turns.first();
            return first.is_some_and(|first| first.submission_id == turn.submission_id);
        }
        match turn.final_row {
            Some(row) => self.rows.contains_key(&row),
            None => self.begins_at(turn).is_some(),
        }
    }

    /// Takes a turn out of the live ones, and keeps what its rows do not say.
    fn retire(&mut self, index: usize) {
        let turn = self.turns.remove(index);
        self.done.insert(turn.submission_id.clone());
        if turn.ran.is_none() {
            let own = self.begins_at(&turn);
            self.kept.keep(&self.rows, own, &turn);
            self.settled_row = self.settled_row.max(turn.final_row.unwrap_or(0));
            return;
        }
        // It stays where it came: after what is stored, and before what was sent after it.
        let next = self.turns.get(index).and_then(|t| self.message_row(t));
        let mut before = self.rows.range(..next.unwrap_or(i64::MAX));
        let after = before.next_back().map_or(0, |(row, _)| *row);
        self.kept.keep_ran(after, &turn);
    }

    /// The turns that will get no more make room for a new one. One that the gateway has stored
    /// rows of, which are still to be read, stays: only they can take its place.
    fn retire_the_over(&mut self) {
        let newest = self.newest_held();
        let owed = |t: &Turn| t.final_row.is_some_and(|row| row > newest);
        while let Some(index) = self.turns.iter().position(|t| !t.live() && !owed(t)) {
            self.retire(index);
        }
    }

    /// Whether this core shows the message of this submission, or has dropped it.
    fn known(&self, submission_id: &str) -> bool {
        self.done.contains(submission_id)
            || self.turns.iter().any(|t| t.submission_id == submission_id)
    }

    /// Takes the word of the gateway on what runs and what waits.
    fn take_in(&mut self, info: Info) {
        self.generation = info.execution_generation.or(self.generation);
        self.fences.hear(info.revision, info.execution_generation);
        self.busy = info.running.unwrap_or(self.busy);
        if let Some(pending) = info.pending {
            let named = pending
                .iter()
                .filter_map(|p| Some((p.input_id.clone()?, p.admission_id.clone()?)));
            self.admissions.extend(named);
            self.pending = pending;
        }
        // While a turn that he stopped winds down, the queue is as he left it: what the gateway
        // said before it had the stop may still arrive.
        let winds_down = self
            .turns
            .iter()
            .any(|turn| turn.stopped && turn.receives());
        let held = info.queue_held.filter(|_| !winds_down);
        let mut queue = std::mem::take(&mut self.queue);
        queue.update(&self.pending, held, self.busy, |id| self.known(id));
        self.queue = queue;
    }

    /// Closes the turn that waits for the message of this admission, which will not run. True
    /// when there is one.
    fn drop_waiting(&mut self, admission_id: &str) -> bool {
        let admissions = &self.admissions;
        let its = |turn: &&mut Turn| {
            let admission = admissions.get(&turn.submission_id);
            turn.receives() && !turn.started && admission.is_some_and(|id| id == admission_id)
        };
        let turn = self.turns.iter_mut().find(its);
        turn.map(|turn| turn.over = true).is_some()
    }

    /// The gateway has started this input. Its turn comes before the ones that wait; one that
    /// this core did not send as a turn is taken up.
    fn start(&mut self, input: &PendingInput, now_ms: i64) {
        let Some(id) = input.input_id.clone() else {
            return;
        };
        let mine = self.queue.is_his(&id);
        let queued = self.queue.take(&id);
        if self.done.contains(&id) {
            return;
        }
        let at = match self.turns.iter().position(|t| t.submission_id == id) {
            Some(at) => at,
            None => {
                let (typed, attached) = queued.unzip();
                let text = input.text.clone().or(typed).unwrap_or_default();
                let mut bubble = map::user_item(map::bubble_id(&id), now_ms, &text, false);
                // The text of a waiting input does not name its pictures.
                map::show_files(&mut bubble, attached.unwrap_or_default().files);
                self.retire_the_over();
                let mut turn = Turn::new(bubble, id.clone());
                turn.mine = mine;
                turn.unsaid = !notes::is_his(input);
                if self.replays {
                    turn.began_ms = None;
                }
                if turn.unsaid {
                    turn.reports = subagents::reports(&text);
                }
                self.turns.push(turn);
                self.turns.len() - 1
            }
        };
        if self.turns[at].started {
            return;
        }
        self.turns[at].start(self.free_ms);
        self.turns[at].turn_id = self.turn_id.clone();
        let waiting = self.turns[..at]
            .iter()
            .position(|t| t.receives() && !t.started);
        if let Some(first) = waiting {
            self.turns[first..=at].rotate_right(1);
        }
    }

    /// The bot starts subagents where the reply is now.
    fn start_subagents(&mut self, mut call: Delegation, now_ms: i64) {
        call.at_ms = now_ms;
        if let Some(turn) = self.receiving() {
            turn.call(call);
        }
    }

    /// Takes up the turn that the gateway says it runs.
    fn adopt(&mut self, now_ms: i64) {
        let started = self
            .pending
            .iter()
            .find(|p| p.status == STARTED && !p.steering);
        if let Some(input) = started.cloned() {
            self.start(&input, now_ms);
        }
    }
}

#[derive(Default)]
pub(crate) struct Sessions {
    threads: HashMap<String, Thread>,
    /// The conversations that may name files that the gateway was not asked about.
    pub wanting: HashSet<String>,
    /// The newest activity at the first reading. What comes after it is new to him.
    start_ms: Option<i64>,
    /// Project id → its folder.
    folders: HashMap<String, String>,
    /// Bot → when it was last asked which of its sessions subagents run for.
    at_work: HashMap<String, Instant>,
    pub pictures: Pictures,
    /// Profile → its default endpoint, where the gateway has named ones too. It then takes a
    /// request for the default one by its name to the first of those.
    unaskable: HashMap<String, String>,
    pub approval: super::engine::Changing,
}

/// A turn that is not told to its end.
pub(crate) struct Unfinished {
    /// Whether the gateway was heard to run it.
    pub started: bool,
    pub heard: bool,
    pub admission_id: Option<String>,
}

/// One row of the listing that becomes a conversation.
struct Wanted {
    id: String,
    resolved_id: Option<String>,
    profile: String,
    kind: ConversationKind,
    project_id: Option<String>,
    title: String,
    preview: String,
    last_ms: i64,
    model: Option<String>,
    archived: bool,
    pinned: Option<bool>,
    mark: Option<Mark>,
}

/// The gateway's read mark of a session. A session that was never marked has none, and counts
/// as read there.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Mark {
    unread: bool,
    /// When it was read last. 0: it was marked unread.
    read_ms: i64,
}

impl Mark {
    fn of(state: ReadState) -> Option<Mark> {
        state.last_read_at.map(|at| Mark {
            unread: state.unread.unwrap_or_default(),
            read_ms: map::millis(at),
        })
    }
}

fn one_line(text: &str) -> String {
    text.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// When something was last said. What a turn did is no news of its own.
fn last_ms(items: &[Item]) -> Option<i64> {
    let said = |item: &&Item| !matches!(item.body, ItemBody::Worked { .. });
    items.iter().rfind(said).map(|item| item.time_ms)
}

/// The first line of a preview or a name of the gateway, which it may have cut from a note.
pub(super) fn listed_line(text: Option<&str>) -> String {
    let text = words(attach::listed(text.unwrap_or_default()));
    let line = one_line(&cut_in_words(&text, false));
    if notes::opens_note(&line) {
        String::new()
    } else {
        line
    }
}

impl Sessions {
    pub fn profile(&self, conversation_id: &str) -> Option<&str> {
        self.threads
            .get(conversation_id)
            .map(|t| t.profile.as_str())
    }

    /// What a write of the conversation's session names.
    pub fn fences(&self, conversation_id: &str) -> Fences {
        let thread = self.threads.get(conversation_id);
        thread.map(|t| t.fences).unwrap_or_default()
    }

    /// The gateway has said where a session is.
    pub fn hear_fences(
        &mut self,
        conversation_id: &str,
        revision: Option<u64>,
        generation: Option<u64>,
    ) {
        if let Some(thread) = self.threads.get_mut(conversation_id) {
            thread.fences.hear(revision, generation);
        }
    }

    /// What a pick asks of the gateway, if anything.
    ///
    /// A pick of the model that runs changes the effort alone: asking for that model again can take
    /// the session to another provider that offers it. Within a default endpoint that cannot be
    /// asked for by its name, a change names the model alone, so that the gateway stays on it.
    pub fn model_change(
        &self,
        models: &[Model],
        id: &str,
        model_id: &str,
        effort: Option<Effort>,
    ) -> Option<Change> {
        let thread = self.threads.get(id);
        if thread.is_some_and(|thread| thread.settled_on(models, model_id)) {
            return effort.map(Change::effort);
        }
        let mut change = Change::model(model_id, effort);
        let on_unaskable = thread.is_some_and(|thread| {
            self.unaskable.get(&thread.profile).is_some_and(|slug| {
                thread.heard_provider.as_ref() == Some(slug)
                    && change.payload["provider"] == slug.as_str()
            })
        });
        if on_unaskable && let Some(payload) = change.payload.as_object_mut() {
            payload.remove("provider");
        }
        Some(change)
    }

    /// Gives the running processes of a conversation their whole command, where it is known.
    pub fn complete_tasks(&self, id: &str, tasks: &mut [Task]) {
        if let Some(thread) = self.threads.get(id) {
            thread.commands.complete(tasks);
        }
    }

    /// The last activity that was read, per conversation.
    pub fn listed(&self) -> HashMap<String, i64> {
        // Nothing was read until a whole listing was in: a first roster reads no rows.
        let read = self.start_ms.map(|_| self.threads.iter());
        read.into_iter()
            .flatten()
            .map(|(id, t)| (id.clone(), t.listed_ms))
            .collect()
    }

    /// Takes the items of the stored rows and the live turns into the conversation.
    fn compose(&mut self, world: &mut World, id: &str) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        thread.follow_subagents();
        let mut items = thread.items(&world.bots);
        thread.learn_pages();
        thread.files.dress(&mut items);
        if thread.files.wants() {
            self.wanting.insert(id.to_string());
        }
        let Some(conv) = world.conv_mut(id) else {
            return;
        };
        // The line of what a turn did comes live where he saw the turn at work. Lines that a
        // read of the rows brings are history.
        let came: Vec<String> = items
            .iter()
            .filter(|item| conv.loaded && thread.watched_line(item))
            .filter(|item| conv.items.iter().all(|old| old.id != item.id))
            .map(|item| item.id.clone())
            .collect();
        conv.items = items;
        if let Some(status) = &mut conv.status {
            let (began_ms, steps) = thread
                .doing()
                .unwrap_or_else(|| (status.started_at_ms, Vec::new()));
            status.started_at_ms = began_ms;
            thread
                .watched
                .extend(steps.iter().map(|work| work.id().to_string()));
            status.steps = steps;
            status.compresses = thread.at_work().is_some_and(Turn::compresses);
        }
        thread.commands.complete(&mut conv.tasks);
        // The gateway gives a cursor as long as there is a row before the ones it has given.
        conv.has_older = thread.older.is_some();
        conv.queue = thread.queue.view();
        conv.updated_ms = conv.updated_ms.max(last_ms(&conv.items).unwrap_or(0));
        world
            .came
            .extend(came.into_iter().map(|line| (id.to_string(), line)));
    }

    /// Says, or stops saying, that the last turn of a conversation ran on another model than the
    /// one its session holds. The conversation shows the model that ran.
    fn say_fallback(&self, world: &mut World, id: &str) {
        // Until his change is answered, the conversation shows his choice.
        let Some(thread) = self.threads.get(id).filter(|thread| thread.changing == 0) else {
            return;
        };
        let Some(conv) = world.convs.iter_mut().find(|c| c.id == id) else {
            return;
        };
        let models = &world.models;
        let Some(Fallen { held, ran, reason }) = thread.fallen() else {
            if world.fallbacks.remove(id).is_some() {
                match &thread.holds {
                    Some((model, provider)) => {
                        conv.model_id = listed(models, model, provider.as_deref());
                        conv.provider = provider.clone();
                    }
                    None => thread.show_model(models, conv),
                }
            }
            return;
        };
        conv.model_id = listed(models, ran.0, ran.1);
        conv.provider = ran.1.map(str::to_string);
        let unsure = ran.1.is_none() && models.iter().filter(|m| m.name == ran.0).count() > 1;
        let line = match reason {
            Some(reason) => {
                let answers = if thread.busy {
                    "is answering"
                } else {
                    "answered"
                };
                format!(
                    "{} could not respond ({reason}). {} {answers}.",
                    held.0, ran.0
                )
            }
            None => format!("{} answered in place of {}.", ran.0, held.0),
        };
        let held_id = listed(models, held.0, held.1);
        world.fallbacks.insert(
            id.to_string(),
            Fallback {
                held_id,
                line,
                unsure,
            },
        );
    }

    pub fn folder(&self, project_id: &str) -> Option<String> {
        self.folders.get(project_id).cloned()
    }

    /// A session that he has just made: its bot is known before the gateway lists it.
    pub fn created(&mut self, id: &str, profile: String) {
        self.threads.entry(id.to_string()).or_default().profile = profile;
    }

    /// The bubble with this id is a voice note, if it has seconds.
    pub fn voiced(&mut self, id: &str, item_id: &str, voice_seconds: Option<u32>) {
        if let Some(seconds) = voice_seconds {
            let thread = self.threads.entry(id.to_string()).or_default();
            thread.voices.insert(item_id.to_string(), seconds);
        }
    }

    /// He sent a message. Its bubble is in the conversation already.
    pub fn begin(&mut self, id: &str, submission_id: &str, bubble: Item, sent_as: Payload) {
        let thread = self.threads.entry(id.to_string()).or_default();
        thread.retire_the_over();
        let mut turn = Turn::new(bubble, submission_id.to_string());
        turn.mine = true;
        turn.sent_as = sent_as;
        turn.after_row = thread.newest_held();
        thread.turns.push(turn);
    }

    /// A widget asked something: a turn whose message does not show.
    pub fn begin_hidden(&mut self, id: &str, submission_id: &str, now_ms: i64) {
        let thread = self.threads.entry(id.to_string()).or_default();
        thread.retire_the_over();
        let stand_in = Item {
            id: map::hidden_id(submission_id),
            time_ms: now_ms,
            body: ItemBody::Receipt {
                text: String::new(),
            },
        };
        let mut turn = Turn::new(stand_in, submission_id.to_string());
        turn.mine = true;
        turn.unsaid = true;
        turn.hidden = true;
        turn.after_row = thread.newest_held();
        thread.turns.push(turn);
    }

    /// Whether a new message is to wait in the queue: it is held, so that the message goes after
    /// what was held, or the gateway is between two queued turns.
    pub fn sends_to_queue(&self, id: &str) -> bool {
        self.threads.get(id).is_some_and(|thread| {
            let between = !thread.turns.iter().any(Turn::receives);
            thread.queue.held() || (between && thread.queue.next_comes())
        })
    }

    /// He steers the running turn: the reply splits here. Returns the run that the steer is for.
    pub fn steer(&mut self, world: &mut World, id: &str, bubble: Item) -> Option<u64> {
        let thread = self.threads.get_mut(id)?;
        let generation = thread.generation;
        if let Some(turn) = thread.receiving() {
            turn.mine = true;
            thread.split_reply(bubble);
            self.compose(world, id);
        }
        generation
    }

    /// The turn took a steer. See `Note::Steered`.
    pub fn steered(
        &mut self,
        world: &mut World,
        id: &str,
        item_id: &str,
        stored_as: Option<String>,
        at_once: bool,
    ) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        for turn in &mut thread.turns {
            turn.name_cut(item_id, stored_as.as_deref());
            if at_once {
                turn.end_above(item_id);
            }
        }
        self.compose(world, id);
    }

    /// Notes what his files show, under the names by which a stored copy of the message gives
    /// them back.
    pub fn files_sent(&mut self, id: &str, attached: &Attached) {
        if !attached.files.is_empty() {
            let thread = self.threads.entry(id.to_string()).or_default();
            thread.knows(attached);
        }
    }

    pub fn queue(
        &mut self,
        world: &mut World,
        id: &str,
        message_id: String,
        text: String,
        attached: Attached,
    ) {
        let thread = self.threads.entry(id.to_string()).or_default();
        thread.queue.add(message_id, text, attached);
        self.compose(world, id);
    }

    pub fn edit_queued(
        &mut self,
        world: &mut World,
        id: &str,
        message_id: &str,
        text: String,
        new_id: impl FnMut() -> String,
    ) -> Vec<Replacement> {
        let Some(thread) = self.threads.get_mut(id) else {
            return Vec::new();
        };
        let replacements = thread.queue.edit(message_id, text, new_id);
        // The messages after the edited one are put in again under new ids, as they were.
        for moved in replacements.iter().skip(1) {
            if let Some(&seconds) = thread.voices.get(&map::bubble_id(&moved.old)) {
                let item_id = map::bubble_id(&moved.input_id);
                thread.voices.insert(item_id, seconds);
            }
        }
        self.compose(world, id);
        replacements
    }

    /// Returns the submission id that the gateway holds the message under.
    pub fn remove_queued(
        &mut self,
        world: &mut World,
        id: &str,
        message_id: &str,
    ) -> Option<String> {
        let thread = self.threads.get_mut(id)?;
        let (held, replaced) = thread.queue.remove(message_id)?;
        thread.done.insert(held.clone());
        thread.done.extend(replaced);
        self.compose(world, id);
        Some(held)
    }

    /// The gateway did not take the removal: it has started the message, or it still waits.
    pub fn removal_failed(
        &mut self,
        world: &mut World,
        id: &str,
        submission_id: &str,
        now_ms: i64,
    ) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        thread.done.remove(submission_id);
        let info = Info {
            pending: Some(thread.pending.clone()),
            ..Info::default()
        };
        thread.take_in(info);
        thread.adopt(now_ms);
        self.compose(world, id);
    }

    /// The gateway did not take an edit: it still has the old message.
    pub fn edit_failed(&mut self, world: &mut World, id: &str, edit: &Replacement) {
        if let Some(thread) = self.threads.get_mut(id) {
            thread.queue.keep_old(&edit.input_id);
            self.compose(world, id);
        }
    }

    pub fn admitted(&mut self, id: &str, submission_id: &str, admission_id: String) {
        if let Some(thread) = self.threads.get_mut(id) {
            thread
                .admissions
                .insert(submission_id.to_string(), admission_id);
        }
    }

    /// The gateway took his message: its files are not needed to attach them again.
    pub fn taken(&mut self, id: &str, submission_id: &str) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        let its = |turn: &&mut Turn| turn.submission_id == submission_id;
        for turn in thread.turns.iter_mut().filter(its) {
            turn.sent_as = Payload::default();
        }
        thread.queue.taken(submission_id);
    }

    pub fn admission(&self, id: &str, submission_id: &str) -> Option<String> {
        let thread = self.threads.get(id)?;
        thread.admissions.get(submission_id).cloned()
    }

    /// A queued message did not reach the gateway: it becomes a bubble that says so.
    pub fn queue_failed(
        &mut self,
        world: &mut World,
        id: &str,
        submission_id: &str,
        failure: Failure,
        now_ms: i64,
    ) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        let Some((text, attached)) = thread.queue.take(submission_id) else {
            return;
        };
        let mut bubble = map::user_item(map::bubble_id(submission_id), now_ms, &text, false);
        map::show_files(&mut bubble, attached.files.clone());
        unsent::mark(&mut bubble, Some(failure.reason));
        let payload = Payload {
            text,
            attached,
            spent: failure.spent,
        };
        thread.unsent.insert(bubble.id.clone(), payload);
        let mut turn = Turn::new(bubble, submission_id.to_string());
        turn.over = true;
        thread.turns.push(turn);
        self.compose(world, id);
    }

    /// Takes a message that did not go out of the conversation, with what it was sent with.
    /// `None` when there is no such message.
    pub fn take_unsent(&mut self, world: &mut World, id: &str, item_id: &str) -> Option<Unsent> {
        let thread = self.threads.get_mut(id)?;
        let is_it = |item: &Item| item.id == item_id && unsent::is_marked(item);
        let mut found = thread.kept.forget_unsent(item_id);
        if let Some(at) = thread.turns.iter().position(|t| is_it(&t.bubble)) {
            thread.turns.remove(at);
            found = true;
        }
        let steered = |turn: &&mut Turn| turn.cuts.iter().any(|cut| is_it(&cut.item));
        for turn in thread.turns.iter_mut().filter(steered) {
            turn.uncut(item_id);
            found = true;
        }
        if !found {
            return None;
        }
        let payload = thread.unsent.remove(item_id);
        let spent = payload.as_ref().is_some_and(|payload| payload.spent);
        let submission_id = map::submission_of(item_id);
        if !spent {
            // It may go under this id again: news of it is news once more.
            thread.done.remove(submission_id);
        }
        self.compose(world, id);
        let message_id = (!spent).then(|| submission_id.to_string());
        Some(match payload {
            Some(payload) => Unsent {
                text: Some(payload.text),
                attached: payload.attached,
                message_id,
            },
            None => Unsent {
                text: None,
                attached: Attached::default(),
                message_id,
            },
        })
    }

    pub fn resume_queue(&mut self, world: &mut World, id: &str) {
        if let Some(thread) = self.threads.get_mut(id) {
            thread.queue.resume();
            self.compose(world, id);
        }
    }

    pub fn hold_queue(&mut self, world: &mut World, id: &str) {
        if let Some(thread) = self.threads.get_mut(id) {
            thread.queue.hold();
            self.compose(world, id);
        }
    }

    pub fn steer_failed(&mut self, world: &mut World, id: &str, item_id: &str, failure: Failure) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        let cuts = thread.turns.iter_mut().flat_map(|t| t.cuts.iter_mut());
        for cut in cuts.filter(|c| c.item.id == item_id) {
            unsent::mark(&mut cut.item, Some(failure.reason.clone()));
        }
        self.compose(world, id);
    }

    /// The turn that he steered was over: his text is a message of its own.
    pub fn steer_to_prompt(
        &mut self,
        world: &mut World,
        id: &str,
        submission_id: &str,
        text: &str,
        now_ms: i64,
    ) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        let item_id = map::bubble_id(submission_id);
        for turn in &mut thread.turns {
            turn.uncut(&item_id);
        }
        let bubble = map::user_item(item_id, now_ms, text, false);
        let sent_as = Payload {
            text: text.to_string(),
            ..Payload::default()
        };
        self.begin(id, submission_id, bubble, sent_as);
        if let Some(conv) = world.conv_mut(id) {
            conv.set_status(now_ms, WORKING);
        }
        self.compose(world, id);
    }

    /// Closes the turns that `which` picks: no more comes for them.
    fn give_up(&mut self, world: &mut World, id: &str, which: impl Fn(&Turn) -> bool) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        let mut any = false;
        for turn in thread.turns.iter_mut().filter(|t| t.live() && which(t)) {
            turn.over = true;
            any = true;
        }
        if !any {
            return;
        }
        thread.ended = Some(Instant::now());
        if thread.running().is_none()
            && let Some(conv) = world.conv_mut(id)
        {
            conv.status = None;
        }
        self.compose(world, id);
    }

    pub fn submit_failed(
        &mut self,
        world: &mut World,
        id: &str,
        submission_id: &str,
        failure: Failure,
    ) {
        let its = |turn: &Turn| turn.submission_id == submission_id;
        if let Some(thread) = self.threads.get_mut(id) {
            // Its turn began, so the gateway has it: only the answer was lost.
            if failure.unheard && thread.turns.iter().any(|t| its(t) && t.started) {
                return;
            }
            // One that is over already keeps what it shows.
            if let Some(turn) = thread.turns.iter_mut().find(|t| t.live() && its(t)) {
                unsent::mark(&mut turn.bubble, Some(failure.reason));
                let mut payload = std::mem::take(&mut turn.sent_as);
                payload.spent = failure.spent;
                thread.unsent.insert(turn.bubble.id.clone(), payload);
            }
        }
        self.give_up(world, id, its);
    }

    /// The gateway says that it ran this message already: no more comes of it, and what it did
    /// is in the rows.
    pub fn ran_already(&mut self, world: &mut World, id: &str, submission_id: &str) {
        self.give_up(world, id, |turn| turn.submission_id == submission_id);
    }

    /// The rows asked for at `asked` were read, or could not be. A turn that had ended by then
    /// and is still not among them keeps what it showed.
    pub fn settle(&mut self, world: &mut World, id: &str, asked: Instant) {
        self.give_up(world, id, |turn| {
            turn.ended.is_some_and(|ended| ended <= asked)
        });
    }

    /// The connection is gone: nothing works that this device can see. The conversations keep
    /// what they show; the next connection says how their turns went on.
    pub fn connection_lost(&mut self, world: &mut World) {
        for conv in &mut world.convs {
            conv.status = None;
            conv.tasks.clear();
        }
    }

    /// There is a new connection. A reason that was heard on the one before may be of an older
    /// turn by now.
    pub fn connected(&mut self) {
        for thread in self.threads.values_mut() {
            thread.fell = None;
            thread.subagents.connected();
        }
    }

    /// The subagents that run for a conversation, as they were asked for at `asked`. `None`: the
    /// list could not be read. True while one is not known to have ended.
    pub fn list_subagents(
        &mut self,
        world: &mut World,
        id: &str,
        list: Option<&tasks::Subagents>,
        asked: Instant,
    ) -> bool {
        let Some(thread) = self.threads.get_mut(id) else {
            return false;
        };
        thread.subagents.list(list, asked);
        let run = thread.subagents.run();
        self.compose(world, id);
        run
    }

    /// The subagents of a conversation whose own words are to be read, with the bot that it is
    /// of. See [`Subagents::unclear`].
    pub fn unclear_subagents(
        &mut self,
        id: &str,
        patience: Duration,
    ) -> Option<(String, Vec<String>)> {
        let thread = self.threads.get_mut(id)?;
        let unclear = thread.subagents.unclear(patience);
        (!unclear.is_empty()).then(|| (thread.profile.clone(), unclear))
    }

    /// What the own conversation of a subagent says. `None`: it could not be read.
    pub fn subagent_told(
        &mut self,
        world: &mut World,
        id: &str,
        subagent_id: &str,
        told: Option<Told>,
    ) {
        if let Some(thread) = self.threads.get_mut(id) {
            thread.subagents.told(subagent_id, told);
            self.compose(world, id);
        }
    }

    /// The sessions of a bot that subagents run for, as they were asked for at `asked`. An
    /// answer that was asked for before the last one says nothing.
    pub fn apply_at_work(
        &mut self,
        world: &mut World,
        profile: &str,
        asked: Instant,
        sessions: &HashSet<String>,
    ) {
        let last = self.at_work.get(profile);
        if last.is_some_and(|last| *last > asked) {
            return;
        }
        self.at_work.insert(profile.to_string(), asked);
        for conv in world.convs.iter_mut().filter(|c| c.bot_id == profile) {
            let thread = self.threads.get(&conv.id);
            let resolved = thread.and_then(|thread| thread.resolved_id.as_ref());
            conv.subagents_run =
                sessions.contains(&conv.id) || resolved.is_some_and(|id| sessions.contains(id));
        }
    }

    /// Drops what is held of a conversation that is not followed any more: its rows, its turns,
    /// its pictures and what waits in it. What only this device or the listing knows stays.
    pub fn release(&mut self, world: &mut World, id: &str) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        let held = std::mem::take(thread);
        *thread = Thread {
            released: Some((Instant::now(), held.listed_ms)),
            listed: held.listed,
            profile: held.profile,
            resolved_id: held.resolved_id,
            kept: held.kept,
            voices: held.voices,
            files: held.files,
            done: held.done,
            settled: held.settled,
            open: held.open,
            asked: held.asked,
            began: held.began,
            ended: held.ended,
            renamed: held.renamed,
            seen_ms: held.seen_ms,
            mark: held.mark,
            mark_written: held.mark_written,
            read_at_start: held.read_at_start,
            listed_ms: held.listed_ms,
            heard_model: held.heard_model,
            heard_provider: held.heard_provider,
            heard_effort: held.heard_effort,
            holds: held.holds,
            row: held.row,
            fell: held.fell,
            heard_archived: held.heard_archived,
            archive_answered: held.archive_answered,
            heard_pinned: held.heard_pinned,
            pinning: held.pinning,
            pin_answered: held.pin_answered,
            changing: held.changing,
            answered: held.answered,
            refused: held.refused,
            read_back: held.read_back,
            chose: held.chose,
            ..Thread::default()
        };
        thread.files.ask_again();
        let Some(conv) = world.conv_mut(id) else {
            return;
        };
        if conv.loaded {
            conv.stored_preview = project::last_said(conv);
        }
        conv.items = Vec::new();
        conv.loaded = false;
        conv.partial = false;
        conv.has_older = false;
        conv.first_new_item_id = None;
        conv.queue = Queue::default();
        conv.tasks = Vec::new();
        // Whether it still works is the listing's to say from here on. No step of it is heard
        // any more, so its line has none.
        if let Some(status) = &mut conv.status {
            *status = Doing::since(status.started_at_ms);
            status.say(WORKING);
        }
        world.drop_pictures();
    }

    /// Whether this device has something under way in a conversation: a turn that he started or
    /// steered here and that is not over, a message that he queued here, or a choice that is
    /// still to be sent.
    pub fn owes(&self, id: &str) -> bool {
        self.threads.get(id).is_some_and(|thread| {
            thread.turns.iter().any(|turn| turn.mine && turn.receives())
                || thread.queue.has_his()
                || !thread.held.is_empty()
        })
    }

    /// The oldest turn of a conversation that is not told to its end.
    pub fn unfinished(&self, id: &str) -> Option<Unfinished> {
        let thread = self.threads.get(id)?;
        let turn = thread.running()?;
        Some(Unfinished {
            started: turn.started,
            heard: turn.heard_from_start(),
            admission_id: thread.admissions.get(&turn.submission_id).cloned(),
        })
    }

    /// Takes up a session that this core was away from: what the gateway says now, and what was
    /// said meanwhile. True when its rows are to be read again.
    pub fn catch_up(
        &mut self,
        world: &mut World,
        id: &str,
        answer: Option<Reported>,
        events: Vec<(Instant, Signal)>,
        now_ms: i64,
    ) -> bool {
        self.threads.entry(id.to_string()).or_default().replays = true;
        let read = self.replay(world, id, answer, events, now_ms);
        if let Some(thread) = self.threads.get_mut(id) {
            thread.replays = false;
        }
        self.say_fallback(world, id);
        read
    }

    fn replay(
        &mut self,
        world: &mut World,
        id: &str,
        answer: Option<Reported>,
        events: Vec<(Instant, Signal)>,
        now_ms: i64,
    ) -> bool {
        let mut read = false;
        // First what the replayed events build on: the inputs, and that a turn runs. That none
        // runs is for after them, or the turn would end before its last words.
        let pending_connection = answer.as_ref().and_then(|a| a.pending_connection.clone());
        let resume_asked = answer.as_ref().map(|a| a.asked);
        if let Some(answer) = &answer {
            let mut before = answer.clone();
            before.state.running = before.state.running.filter(|running| *running);
            before.pending_connection = None;
            read |= self.apply_answer(world, id, before, now_ms);
        }
        if let Some(pending) = pending_connection.clone() {
            read |= self.apply_at(
                world,
                id,
                Signal::Asked(Box::new(pending)),
                resume_asked.unwrap_or_else(Instant::now),
                now_ms,
            );
        }
        let under_way = self.started(id);
        let mut told = false;
        for (at, signal) in events {
            told |= matches!(&signal, Signal::Info(info) if info.running.is_some());
            read |= self.apply_at(world, id, signal, at, now_ms);
        }
        if let Some(asked_at) = resume_asked
            && pending_connection.is_none()
            && let Some(thread) = self.threads.get_mut(id)
            && thread.open.as_ref().is_some_and(Asked::is_connection)
            && thread.asked.is_none_or(|a| a < asked_at)
        {
            thread.open = None;
            if let Some(conv) = world.conv_mut(id) {
                conv.request = None;
            }
        }
        let taken_in = answer
            .as_ref()
            .and_then(|answer| answer.state.pending.as_ref())
            .map(|pending| pending.iter().filter_map(|p| p.input_id.clone()));
        if let Some(taken_in) = taken_in {
            read |= self.end_the_gone(id, under_way, &taken_in.collect());
        }
        if let Some(mut answer) = answer.filter(|_| !told) {
            answer.pending_connection = None;
            read |= self.apply_answer(world, id, answer, now_ms);
        }
        read
    }

    /// The line has said a step that is over for long enough.
    pub fn step_rests(&self, world: &mut World, id: &str, step_id: &str) {
        let conv = world.conv_mut(id);
        if let Some(status) = conv.and_then(|conv| conv.status.as_mut()) {
            status.rest(step_id);
        }
    }

    /// What the gateway answered about a session. What it says of anything that changed since
    /// it was asked is left out. True when the rows are to be read again.
    pub fn apply_answer(
        &mut self,
        world: &mut World,
        id: &str,
        answer: Reported,
        now_ms: i64,
    ) -> bool {
        let Reported {
            asked,
            mut state,
            pending_connection,
        } = answer;
        let thread = self.threads.entry(id.to_string()).or_default();
        thread.hold(asked, &state);
        if let Some(thread) = self.threads.get(id) {
            let since = |at: Option<Instant>| at.is_some_and(|at| at > asked);
            let began = since(thread.began);
            let ended = since(thread.ended);
            state.running = state
                .running
                .filter(|running| !if *running { ended } else { began });
            if since(thread.told) {
                state = Info {
                    running: state.running,
                    execution_generation: state
                        .execution_generation
                        .filter(|_| thread.generation.is_none()),
                    ..Info::default()
                };
            }
        }
        // A turn that it names began some time before.
        let replays = |sessions: &mut Self, replays: bool| {
            let thread = sessions.threads.get_mut(id);
            thread.is_some_and(|thread| std::mem::replace(&mut thread.replays, replays))
        };
        let before = replays(self, true);
        let mut read = self.apply_at(world, id, Signal::Info(state), asked, now_ms);
        if let Some(pending) = pending_connection {
            read |= self.apply_at(world, id, Signal::Asked(Box::new(pending)), asked, now_ms);
        }
        replays(self, before);
        read
    }

    /// The submissions whose turns have started and not ended.
    fn started(&self, id: &str) -> Vec<String> {
        let turns = self.threads.get(id).into_iter().flat_map(|t| &t.turns);
        let started = turns.filter(|t| t.started && t.receives());
        started.map(|t| t.submission_id.clone()).collect()
    }

    /// Ends the turns among `under_way` that the gateway no longer has: it ran them to their end
    /// unheard, and the rows say how.
    fn end_the_gone(
        &mut self,
        id: &str,
        under_way: Vec<String>,
        taken_in: &HashSet<String>,
    ) -> bool {
        let Some(thread) = self.threads.get_mut(id) else {
            return false;
        };
        let mut ended = false;
        for turn in thread.turns.iter_mut().filter(|t| t.receives()) {
            let id = &turn.submission_id;
            if under_way.contains(id) && !taken_in.contains(id) {
                turn.ended = Some(Instant::now());
                ended = true;
            }
        }
        ended
    }

    /// The id of the newest row that is held.
    pub fn newest_row(&self, id: &str) -> Option<i64> {
        let thread = self.threads.get(id)?;
        thread.rows.keys().next_back().copied()
    }

    /// The cursor to the rows before the held ones, when there are some and nobody reads them.
    pub fn read_older(&mut self, id: &str) -> Option<String> {
        let thread = self.threads.get_mut(id)?;
        if thread.reading_older {
            return None;
        }
        let cursor = thread.older.clone()?;
        thread.reading_older = true;
        Some(cursor)
    }

    /// Whether the rows before the held ones are on their way.
    pub fn reads_older(&self, id: &str) -> bool {
        self.threads.get(id).is_some_and(|t| t.reading_older)
    }

    /// The conversation of a bot that this session carries, or carries on.
    pub fn chat_of(&self, profile: &str, session: &str) -> Option<String> {
        let own = |thread: &Thread| thread.profile == profile;
        if self.threads.get(session).is_some_and(own) {
            return Some(session.to_string());
        }
        let resolved = |thread: &Thread| thread.resolved_id.as_deref() == Some(session);
        let mut threads = self.threads.iter();
        let found = threads.find(|(_, thread)| own(thread) && resolved(thread));
        found.map(|(id, _)| id.clone())
    }

    /// The rows that were read from `cursor`. `None`: the read failed. `true`: the chat still
    /// begins with the same item, and there are rows before.
    pub fn apply_older(
        &mut self,
        world: &mut World,
        id: &str,
        cursor: &str,
        page: Option<Transcript>,
    ) -> bool {
        let top = |world: &World| world.conv(id)?.items.first().map(|item| item.id.clone());
        let was = top(world);
        let Some(thread) = self.threads.get_mut(id) else {
            return false;
        };
        thread.reading_older = false;
        let Some(page) = page else {
            return false;
        };
        // What is held was replaced meanwhile: these rows are not the ones before it. Those
        // are read at once, as the top of the chat can be as it was, and no app asks again.
        if thread.older.as_deref() != Some(cursor) {
            return thread.older.is_some();
        }
        thread.older = page.next_cursor.clone();
        let more = thread.older.is_some();
        page.calls().for_each(|call| thread.commands.learn(call));
        let first = thread.rows.keys().next().copied();
        let (steps, mut rows) = page.into_rows();
        rows.retain(|(row, _)| first.is_none_or(|first| *row < first));
        let mut before = steps;
        // What the bot did after the last of these rows was held as what came before the first.
        let last = rows.last_mut().map(|(_, row)| &mut row.steps);
        let held = std::mem::take(&mut thread.before);
        steps::join(last.unwrap_or(&mut before), held);
        thread.before = before;
        thread.rows.extend(rows);
        thread.find_his_files();
        thread.take_steers();
        self.compose(world, id);
        more && top(world) == was
    }

    /// The cursor of the rows before a newest page, where the page is to be taken only with them:
    /// by itself it would take something of an ended turn off the screen.
    pub fn short_of(&self, id: &str, page: &Transcript, asked: Instant) -> Option<String> {
        let thread = self.threads.get(id)?;
        let cursor = page.next_cursor.as_ref().filter(|_| page.reset)?;
        // Such a page is not taken at all.
        let stale = thread.paged.is_some_and(|newest| newest > asked)
            || thread.released.is_some_and(|(at, _)| asked < at);
        (!stale && thread.would_lose(page)).then(|| cursor.clone())
    }

    /// The newest rows of a conversation, as they were asked for at `asked`. A `whole` page is as
    /// long as an opened conversation starts; a shorter one is only its end.
    pub fn apply_page(
        &mut self,
        world: &mut World,
        id: &str,
        page: Transcript,
        whole: bool,
        asked: Instant,
        is_open: &dyn Fn(&str) -> bool,
    ) {
        let started = Instant::now();
        let brought = page.rows.len();
        let thread = self.threads.entry(id.to_string()).or_default();
        if thread.released.is_some_and(|(at, _)| asked < at) {
            return;
        }
        page.calls().for_each(|call| thread.commands.learn(call));
        // An older page does not take away what a newer one brought.
        if thread.paged.is_none_or(|newest| newest <= asked) {
            thread.paged = Some(asked);
            let first = page.first_row_id();
            let last = thread.rows.keys().next_back().copied();
            // A page that reaches what is held stands for everything from its first row on: what
            // is before it stays. One that does not reach it takes its place.
            let reaches = first.is_some_and(|first| thread.rows.range(first..).next().is_some());
            let same_first = first.is_some() && first == thread.rows.keys().next().copied();
            if page.reset && !reaches {
                thread.rows.clear();
            } else if let Some(first) = first {
                thread.rows.split_off(&first);
            }
            let reset = page.reset;
            let cursor = page.next_cursor.clone();
            let (steps, rows) = page.into_rows();
            // In a long turn a shorter read can begin at the same message as the held rows:
            // those go further back, to a step that it does not have.
            let further = same_first
                && thread.before.first().is_some_and(|oldest| {
                    let mut read = steps.iter();
                    read.all(|step| step.id() != oldest.id())
                });
            if thread.rows.is_empty() && !further {
                thread.older = cursor;
                thread.before.clear();
            }
            let last_held = thread.rows.values_mut().next_back();
            let held = last_held.map_or(&mut thread.before, |row| &mut row.steps);
            steps::join(held, steps);
            thread.rows.extend(rows);
            if reset {
                let more = thread.older.is_some();
                thread.kept.forget_the_gone(&thread.rows, last, more);
            }
            thread.find_his_files();
        }
        thread.files.retry();
        thread.take_steers();

        // The stored rows take the place of a turn once they reach its end.
        let mut settled = false;
        let mut read = false;
        while let Some(index) = thread
            .turns
            .iter()
            // Also one that was given up, such as a message whose answer was lost.
            .position(|t| (t.ended.is_some() || t.over) && thread.stored(t))
        {
            read |= thread.turns[index].read;
            thread.retire(index);
            settled = true;
        }
        if settled {
            thread.ended = Some(Instant::now());
            if !thread.busy
                && !thread.queue.next_comes()
                && thread.running().is_none()
                && let Some(conv) = world.conv_mut(id)
            {
                conv.status = None;
            }
        }
        self.compose(world, id);

        let (Some(thread), Some(conv)) = (self.threads.get_mut(id), world.conv_mut(id)) else {
            return;
        };
        conv.partial = !whole && (conv.partial || !conv.loaded);
        conv.loaded = true;
        let read_at_start = std::mem::take(&mut thread.read_at_start);
        if let Some(newest) = map::last_reply_ms(&thread.rows, thread.live_from()) {
            let new = thread.seen_ms.is_some_and(|seen| newest > seen) && !read_at_start && !read;
            if new && !is_open(id) {
                conv.unread = true;
                conv.unsaid = false;
                conv.seen_ms = conv.seen_ms.or(thread.seen_ms);
            }
            thread.seen_ms = thread.seen_ms.max(Some(newest));
        }
        thread.discount_silence(conv);
        log::debug!(
            "page applied: {brought} rows in {} us",
            started.elapsed().as_micros(),
        );
    }

    /// One event of a session. True when its rows are to be read again.
    pub fn apply_signal(
        &mut self,
        world: &mut World,
        id: &str,
        signal: Signal,
        now_ms: i64,
    ) -> bool {
        self.apply_at(world, id, signal, Instant::now(), now_ms)
    }

    /// Applies what the gateway said at `at`, or later than that.
    fn apply_at(
        &mut self,
        world: &mut World,
        id: &str,
        signal: Signal,
        at: Instant,
        now_ms: i64,
    ) -> bool {
        let thread = self.threads.entry(id.to_string()).or_default();
        let conv = world.convs.iter_mut().find(|c| c.id == id);
        match &signal {
            Signal::Info(info) => thread.hear(
                &world.models,
                conv,
                at,
                info.model.as_deref(),
                info.provider.as_deref(),
                info.reasoning_effort.as_deref(),
            ),
            // Somebody changed it: what was listed or said about a fallback is from before.
            Signal::Switched { model, provider } => {
                thread.holds = Some((model.clone(), provider.clone()));
                thread.row = None;
                thread.fell = None;
                thread.answered = thread.answered.max(Some(at));
                let provider = provider.as_deref();
                thread.hear(&world.models, conv, at, Some(model), provider, None);
            }
            _ => {}
        }
        let bot_name = world.bot_name(id);
        let Some(conv) = world.conv_mut(id) else {
            return false;
        };
        // A turn has ended and waits for its rows: the status line stays until they are there.
        let settling = thread.turns.iter().any(|t| t.live() && t.ended.is_some());
        let ours = |turn: &Turn, place: &TextPlace| {
            turn.turn_id.is_none() || turn.turn_id == place.turn_id
        };
        let free_ms = thread.free_ms;
        let mut read = false;
        let mut guard = None;
        let mut failed_live = false;
        let mut connection_receipts: Vec<String> = Vec::new();
        match signal {
            Signal::TurnStarted {
                admission_id,
                turn_id,
            } => {
                thread.busy = true;
                thread.fell = None;
                thread.began = thread.began.max(Some(at));
                thread.turn_id.clone_from(&turn_id);
                let input = thread
                    .pending
                    .iter()
                    .find(|p| admission_id.is_some() && p.admission_id == admission_id);
                match input.cloned() {
                    Some(input) => {
                        thread.start(&input, now_ms);
                        // It may have been taken up before its start was heard.
                        let of = |t: &&mut Turn| Some(&t.submission_id) == input.input_id.as_ref();
                        if let Some(turn) = thread.turns.iter_mut().find(of) {
                            turn.turn_id = turn_id;
                        }
                    }
                    None => match thread.receiving() {
                        Some(turn) if !turn.started => {
                            turn.start(free_ms);
                            turn.turn_id = turn_id;
                        }
                        Some(_) => {}
                        None => read = true,
                    },
                }
                // Heard as it begins: the rows held now were there before it.
                let newest = thread.newest_held();
                let replays = thread.replays;
                if let Some(turn) = thread.receiving().filter(|_| !replays) {
                    turn.after_row = turn.after_row.max(newest);
                }
                conv.set_status(now_ms, WORKING);
            }
            Signal::Delta(place) => {
                conv.set_status(now_ms, WRITING);
                if let Some(turn) = thread.receiving().filter(|t| ours(t, &place)) {
                    turn.place(&place, now_ms);
                }
            }
            Signal::MessageEnd => {
                if let Some(turn) = thread.receiving() {
                    turn.end_message();
                }
            }
            Signal::Lost => {
                if let Some(turn) = thread.receiving() {
                    turn.lose();
                }
            }
            Signal::Interim(place) => {
                // It has said that. What comes next is not known yet.
                if conv.status.is_some() {
                    conv.set_status(now_ms, WORKING);
                }
                if let Some(turn) = thread.receiving().filter(|t| ours(t, &place)) {
                    turn.whole(place, now_ms);
                }
            }
            // A steer that another device sent shows only in the rows.
            Signal::Stepped => read = thread.receiving().is_some(),
            Signal::ToolComing => {
                conv.set_status(now_ms, WORKING);
                read = thread.receiving().is_some_and(|turn| turn.needs_rows());
            }
            Signal::ToolStarted {
                step,
                call,
                delegation,
            } => {
                conv.set_status(now_ms, WORKING);
                let live = !thread.replays;
                if let (Some(step), Some(turn)) = (step, thread.receiving()) {
                    turn.step(*step, live, now_ms);
                }
                call.into_iter()
                    .for_each(|call| thread.commands.learn(call));
                if let Some(call) = delegation {
                    if call.opened.is_none() {
                        thread.subagents.called(&call);
                    }
                    thread.start_subagents(call, now_ms);
                }
                // The row of the message that runs it is saved by now.
                read = thread.receiving().is_some_and(|turn| turn.needs_rows());
            }
            Signal::ToolEnded {
                step,
                took_ms,
                failed,
                call,
                delegation,
            } => {
                conv.set_status(now_ms, WORKING);
                if let Some(step) = step {
                    let live = conv.status.as_mut().filter(|_| !thread.replays);
                    if let Some(status) = live {
                        status.ended(step.id());
                    }
                    if let Some(turn) = thread.receiving() {
                        turn.end_step(*step, took_ms, failed, now_ms);
                    }
                }
                call.into_iter()
                    .for_each(|call| thread.commands.learn(call));
                if let Some((call, said)) = delegation {
                    if call.opened.is_none() {
                        thread.subagents.dispatched(&call, *said);
                    }
                    // Its start may not have been heard.
                    thread.start_subagents(call, now_ms);
                }
            }
            Signal::Subagent(news) => {
                thread.subagents.hear(*news, at, now_ms);
                // What was asked for before it does not know of it.
                self.at_work.insert(conv.bot_id.clone(), at);
                conv.subagents_run = thread.subagents.run();
            }
            Signal::Asked(asked) => {
                // For a connection operation we already hold, ignore snapshots whose `seq` is not
                // higher, and otherwise merge so local attempt/receipt state is kept.
                let same_connection = thread
                    .open
                    .as_ref()
                    .is_some_and(|open| open.id == asked.id && open.is_connection())
                    && asked.is_connection();
                if same_connection {
                    if let (Some(current), Some(incoming)) = (
                        thread.open.as_mut().and_then(Asked::connection_mut),
                        asked.connection(),
                    ) && incoming.seq > current.seq
                    {
                        let snap = super::asked::ConnectionSnapshot {
                            op_id: incoming.op_id.clone(),
                            seq: incoming.seq,
                            targets: Some(incoming.targets.clone()),
                            display: incoming.display.then_some(Value::Bool(true)),
                            settled: Some(false),
                            settled_by: None,
                        };
                        connection_receipts.extend(current.apply_update(snap));
                        conv.request = current.card(&bot_name, conv.request.as_ref(), now_ms);
                        thread.asked = Some(Instant::now());
                    }
                } else {
                    // The card that is there stays: he may be typing into it. The listing that this
                    // signal asks for brings the next one when it goes.
                    let other = |open: &Asked| open.id != asked.id;
                    if conv.request.is_none() || !thread.open.as_ref().is_some_and(other) {
                        let before = conv.request.as_ref();
                        if let Some(card) = asked.card(&bot_name, &thread.settled, before, now_ms) {
                            conv.request = Some(card);
                            thread.open = Some(*asked);
                            thread.asked = Some(Instant::now());
                        }
                    }
                }
            }
            Signal::ConnectionUpdate(update) => {
                if !update.op_id.is_empty() && !thread.settled.contains(&update.op_id) {
                    let settled = update.settled == Some(true);
                    let matches_open = thread
                        .open
                        .as_ref()
                        .is_some_and(|open| open.id == update.op_id && open.is_connection());
                    if matches_open {
                        let receipts = thread
                            .open
                            .as_mut()
                            .and_then(Asked::connection_mut)
                            .map(|op| op.apply_update(*update.clone()))
                            .unwrap_or_default();
                        connection_receipts.extend(receipts);
                        let next_card = if settled {
                            thread.settled.insert(update.op_id.clone());
                            thread.open = None;
                            None
                        } else {
                            let before = conv.request.as_ref();
                            thread.open.as_ref().and_then(|open| {
                                open.card(&bot_name, &thread.settled, before, now_ms)
                            })
                        };
                        let receives = thread.receiving().is_some();
                        conv.request = next_card;
                        if conv.request.is_none() && receives {
                            conv.set_status(now_ms, WORKING);
                        }
                        thread.asked = Some(Instant::now());
                    } else if settled {
                        thread.settled.insert(update.op_id);
                    } else if conv.request.is_none() {
                        let asked = Asked::by_connection(*update);
                        if let Some(card) = asked.card(&bot_name, &thread.settled, None, now_ms) {
                            conv.request = Some(card);
                            thread.open = Some(asked);
                            thread.asked = Some(Instant::now());
                        }
                    }
                }
            }
            Signal::Settled(asked_id) => {
                if thread.open.as_ref().is_some_and(|open| open.id == asked_id) {
                    conv.request = None;
                    thread.open = None;
                }
                thread.settled.insert(asked_id);
                thread.asked = Some(Instant::now());
            }
            Signal::Complete(end) => {
                if thread.open.as_ref().is_some_and(Asked::is_connection) {
                    conv.request = None;
                    thread.open = None;
                }
                let mut line = failed::of(&end);
                let failed = line.is_some();
                let Complete {
                    text,
                    status,
                    usage,
                    persisted_turn,
                    ..
                } = end;
                thread.busy = false;
                thread.free_ms = now_ms;
                thread.ended = thread.ended.max(Some(at));
                thread.subagents.turn_ended();
                thread.files.turn_ended();
                // The words of a compaction do not outlive the turn, whatever comes next.
                if let Some(status) = &mut conv.status {
                    status.compacting = false;
                }
                // The turn of a bot says what it used, or what it saved. Neither: no turn ran.
                let alone = status.as_deref() == Some(COMPLETED)
                    && usage.is_none()
                    && persisted_turn.is_none();
                // Of a turn that is not followed here, the last row is all there is to keep.
                let final_row = persisted_turn
                    .as_ref()
                    .and_then(|p| p.final_assistant_row_id);
                match thread.receiving() {
                    Some(turn) if alone && turn.may_have_run_alone() => {
                        turn.ran = Some(text.unwrap_or_default());
                        turn.ended = Some(Instant::now());
                        let id = turn.submission_id.clone();
                        let first = thread.turns.first();
                        if first.is_some_and(|first| first.submission_id == id) {
                            thread.retire(0);
                        }
                        if !thread.goes_on() {
                            conv.status = None;
                        }
                        // The command may have changed the session.
                        read = true;
                    }
                    Some(turn) => {
                        let persisted = persisted_turn.unwrap_or_default();
                        let of = persisted.submission_id;
                        if of.is_none_or(|of| of == turn.submission_id) {
                            turn.final_row = persisted.final_assistant_row_id;
                            turn.row = persisted.user_row_id;
                            turn.user_rows = persisted.user_row_ids;
                            match line.take().filter(|_| !turn.stopped) {
                                // The text of a failure is Hermes's sentence of it, no reply.
                                Some(line) => {
                                    turn.failed = Some(line);
                                    turn.heard_ms = now_ms;
                                    failed_live = true;
                                }
                                None => turn.finish(&text.unwrap_or_default(), now_ms),
                            }
                            turn.ended = Some(Instant::now());
                            read = true;
                        }
                        // Its line says how it ended. Nothing says that it works on while the
                        // gateway has not yet said that the session is idle.
                        if failed_live && !thread.goes_on() {
                            conv.status = None;
                        }
                    }
                    None => {
                        if !settling && !thread.queue.next_comes() {
                            conv.status = None;
                        }
                        thread.settled_row = thread.settled_row.max(final_row.unwrap_or(0));
                        read = true;
                    }
                }
                // A status line that stays over a failed turn is about what comes: it counts
                // from here, unless a turn says when it began.
                if failed && thread.at_work().is_none() && conv.status.is_some() {
                    let mut status = Doing::since(now_ms);
                    status.say(WORKING);
                    conv.status = Some(status);
                }
            }
            Signal::Unrun { admission_id } => {
                let dropped = admission_id.is_some_and(|id| thread.drop_waiting(&id));
                if dropped && !thread.busy && !thread.goes_on() && !settling {
                    conv.status = None;
                }
            }
            Signal::Info(info) => {
                let running = info.running;
                if running == Some(true) && !thread.busy {
                    thread.began = thread.began.max(Some(at));
                }
                if running == Some(false) && thread.busy {
                    thread.free_ms = now_ms;
                    thread.ended = thread.ended.max(Some(at));
                }
                thread.told = thread.told.max(Some(at));
                thread.take_in(info);
                if thread.busy {
                    thread.adopt(now_ms);
                    if conv.status.is_none() {
                        conv.set_status(now_ms, WORKING);
                    }
                }
                if running == Some(false) {
                    thread.subagents.turn_ended();
                    let next = thread.queue.next_comes();
                    match thread.receiving() {
                        Some(turn) if turn.started || turn.stopped => {
                            turn.ended = Some(Instant::now());
                            read = true;
                        }
                        Some(_) => {}
                        // The status line stays for the queued message that runs next.
                        None => read = settling || (!next && conv.status.take().is_some()),
                    }
                }
            }
            Signal::Renamed(title) => {
                thread.renamed = Some(at);
                conv.title = title;
            }
            Signal::Guarded(guarded) => guard = Some(guarded),
            Signal::FellBack(notice) => {
                thread.holds = Some((notice.from.0.clone(), Some(notice.from.1.clone())));
                thread.fell = Some(*notice);
            }
            Signal::Compacting(runs) => {
                if let Some(status) = &mut conv.status {
                    status.compacting = runs;
                }
            }
            // The engine reads the tasks again. A switch was taken above.
            Signal::RosterChanged(_)
            | Signal::TasksStirred
            | Signal::Switched { .. }
            | Signal::Other => {}
        }
        // He stopped it: nothing that still arrives for it brings the status line back.
        if thread.receiving().is_some_and(|turn| turn.stopped) {
            conv.status = None;
        }
        // Any receipts emitted by `connection.update` take their place in the live turn, or in
        // `kept` when the chat was opened mid-turn without a local live turn.
        for text in connection_receipts {
            let item_id = world.mint("i");
            let receipt = Item {
                id: item_id.clone(),
                time_ms: now_ms,
                body: ItemBody::Receipt { text },
            };
            if !thread.split_reply(receipt.clone()) {
                let after = thread.newest_held();
                thread.kept.keep_receipt(after, receipt);
            }
            world.came.push((id.to_string(), item_id));
        }
        // The guard on a pick that waited for a turn to end comes by itself.
        if let Some(guarded) = guard {
            let change = Change::confirmed(guarded.payload);
            // Not on a pick that he has replaced since.
            let chosen = thread.chose.get(Change::MODEL);
            if !thread.saying_yes && chosen.is_none_or(|chosen| *chosen == change.choice()) {
                // The gateway has judged a pick that was held for the turn's end. Sent again it
                // would only be asked about again.
                thread.held.retain(|held| held.operation != Change::MODEL);
                let level_waits = thread
                    .held
                    .iter()
                    .any(|held| held.operation == Change::EFFORT);
                let conv = world.convs.iter_mut().find(|c| c.id == id);
                if let Some(conv) = conv.filter(|_| thread.changing == 0) {
                    if level_waits {
                        thread.show_model(&world.models, conv);
                    } else {
                        thread.show_runs(&world.models, conv, true);
                    }
                }
                ask(world, id, &change.payload, &guarded.guard);
            }
        }
        self.compose(world, id);
        // The line of the turn that failed just now: the last one, in the reply that ran.
        if failed_live && let Some(conv) = world.conv(id) {
            let line = conv
                .items
                .iter()
                .rfind(|i| matches!(i.body, ItemBody::Failed { .. }));
            if let Some(line) = line.map(|line| line.id.clone()) {
                world.came.push((id.to_string(), line));
            }
        }
        self.say_fallback(world, id);
        read
    }

    /// He answered what the turn waited for: the receipt stands where the reply is now, and the
    /// turn goes on, or asks its next question. Returns the run that waits and the way back.
    pub fn answered(
        &mut self,
        world: &mut World,
        id: &str,
        request_id: &str,
        receipt: Item,
    ) -> (Option<u64>, Way) {
        let thread = self.threads.entry(id.to_string()).or_default();
        thread.settled.insert(request_id.to_string());
        thread.asked = Some(Instant::now());
        let now_ms = receipt.time_ms;
        let open = thread.open.take();
        let way = open
            .as_ref()
            .map_or(Way::Prompt { jobs: Vec::new() }, |o| o.way(request_id));
        let bot_name = world.bot_name(id);
        let next = open
            .as_ref()
            .and_then(|open| open.card(&bot_name, &thread.settled, None, now_ms));
        if next.is_some() {
            thread.open = open;
        }
        let receives = thread.split_reply(receipt.clone());
        if !receives {
            let after = thread.newest_held();
            thread.kept.keep_receipt(after, receipt);
        }
        if let Some(conv) = world.conv_mut(id) {
            if next.is_some() {
                conv.status = None;
                conv.request = next;
            } else if receives {
                conv.set_status(now_ms, WORKING);
            }
        }
        let generation = thread.generation;
        self.compose(world, id);
        (generation, way)
    }

    /// The answer did not reach the gateway. The next listing says whether it still asks.
    pub fn answer_failed(&mut self, world: &mut World, id: &str, request_id: &str, receipt: &str) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        thread.settled.remove(request_id);
        for turn in &mut thread.turns {
            turn.uncut(receipt);
        }
        thread.kept.forget_receipt(receipt);
        self.compose(world, id);
    }

    /// Marks the target of an open connection card as optimistically connecting, returning
    /// `(op_id, target_name)`.
    pub fn approve_connection(&mut self, id: &str, request_id: &str) -> Option<(String, String)> {
        let (op_id, target_name) = request_id.split_once('/')?;
        let thread = self.threads.get_mut(id)?;
        let op = thread
            .open
            .as_mut()
            .filter(|open| open.id == op_id)
            .and_then(Asked::connection_mut)?;
        op.mark_connecting(target_name);
        thread.asked = Some(Instant::now());
        Some((op_id.to_string(), target_name.to_string()))
    }

    /// Marks the target of an open connection card as optimistically skipped, places its receipt,
    /// and advances to the next unresolved row if any. Returns `(op_id, target_name)`.
    pub fn skip_connection(
        &mut self,
        world: &mut World,
        id: &str,
        request_id: &str,
        receipt: Item,
    ) -> Option<(String, String)> {
        let (op_id, target_name) = request_id.split_once('/')?;
        let now_ms = receipt.time_ms;
        let thread = self.threads.entry(id.to_string()).or_default();
        if let Some(op) = thread
            .open
            .as_mut()
            .filter(|open| open.id == op_id)
            .and_then(Asked::connection_mut)
        {
            op.mark_skipped(target_name);
        }
        thread.asked = Some(Instant::now());
        let bot_name = world.bot_name(id);
        let next = thread
            .open
            .as_ref()
            .and_then(|open| open.card(&bot_name, &thread.settled, None, now_ms));
        let receives = thread.split_reply(receipt.clone());
        if !receives {
            let after = thread.newest_held();
            thread.kept.keep_receipt(after, receipt);
        }
        if let Some(conv) = world.conv_mut(id) {
            if next.is_some() {
                conv.status = None;
                conv.request = next;
            } else if receives {
                conv.set_status(now_ms, WORKING);
            }
        }
        self.compose(world, id);
        Some((op_id.to_string(), target_name.to_string()))
    }

    /// A `connection.respond` RPC failed to reach the gateway: restore the card from the last
    /// snapshot and undo any optimistic skip receipt.
    pub fn connection_answer_failed(
        &mut self,
        world: &mut World,
        id: &str,
        op_id: &str,
        target_name: &str,
        receipt: Option<&str>,
        now_ms: i64,
    ) {
        let bot_name = world.bot_name(id);
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        if let Some(op) = thread
            .open
            .as_mut()
            .filter(|open| open.id == op_id)
            .and_then(Asked::connection_mut)
        {
            if receipt.is_some() {
                op.unmark_skipped(target_name);
            } else {
                op.unmark_connecting(target_name);
            }
        }
        if let Some(receipt) = receipt {
            for turn in &mut thread.turns {
                turn.uncut(receipt);
            }
            thread.kept.forget_receipt(receipt);
        }
        let card = thread
            .open
            .as_ref()
            .and_then(|open| open.card(&bot_name, &thread.settled, None, now_ms));
        if let Some(conv) = world.conv_mut(id)
            && card.is_some()
        {
            conv.request = card;
        }
        self.compose(world, id);
    }

    /// He stops the turn: what was said stays, and what waits is held. Returns the run to stop.
    pub fn stop(&mut self, world: &mut World, id: &str, now_ms: i64) -> Option<u64> {
        let thread = self.threads.get_mut(id)?;
        if let Some(turn) = thread.receiving() {
            turn.stopped = true;
            turn.heard_ms = now_ms;
        }
        thread.queue.hold();
        let generation = thread.generation;
        self.compose(world, id);
        generation
    }

    /// A bot's stored picture arrived. The roster was told without it.
    pub fn pictured(&mut self, world: &mut World, bot: &str, stored: Option<String>) {
        let Some(picture) = self.pictures.answered(bot, stored) else {
            return;
        };
        if let Some(shown) = world.bots.iter_mut().find(|b| b.id == bot) {
            shown.show(Some(picture));
        }
    }

    /// The models that the bots offer, and what each uses when nothing else is chosen.
    pub fn apply_models(
        &mut self,
        world: &mut World,
        offered: Vec<(String, ModelOptions)>,
        used: &[UsedModel],
    ) {
        world.models_listed += 1;
        world.models.clear();
        world.bot_offers.clear();
        world.bot_model_ids.clear();
        self.unaskable.clear();
        for (profile, options) in offered {
            let providers = &options.providers;
            let default = providers
                .iter()
                .find(|p| p.source == ProviderModels::DEFAULT_ENDPOINT);
            if let Some(default) = default
                && providers.iter().any(ProviderModels::is_named_endpoint)
            {
                self.unaskable.insert(profile.clone(), default.slug.clone());
            }
            let mut offers = Vec::new();
            for provider in &options.providers {
                let current = options.model.as_deref().filter(|_| {
                    provider.is_current || options.provider.as_deref() == Some(&provider.slug)
                });
                let picked = catalog::offered(provider, current);
                // A session may use one that the picker leaves out, so all of them are known.
                let listed = provider.models.iter().map(String::as_str);
                for name in picked.iter().map(|o| o.name).chain(listed) {
                    learn(world, provider, name);
                }
                offers.extend(picked.iter().map(|o| Offer {
                    model_id: model_id(&provider.slug, o.name),
                    shown: o.shown,
                }));
            }
            world.bot_offers.insert(profile.clone(), offers);
            if let Some(model) = options.model {
                let id = listed(&world.models, &model, options.provider.as_deref());
                world.bot_model_ids.insert(profile, id);
            }
        }
        let used = used.iter();
        world.used_model_ids = used
            .map(|u| {
                let billed = listed(&world.models, &u.model, Some(&u.provider));
                // What billed it does not have to be a provider of the list.
                match world.model(&billed) {
                    Some(_) => billed,
                    None => listed(&world.models, &u.model, None),
                }
            })
            .collect();
        // The conversations that were read before this name their models as the gateway does.
        for conv in &mut world.convs {
            if conv.model_id.is_empty() {
                let default = world.bot_model_ids.get(&conv.bot_id);
                conv.model_id = default.cloned().unwrap_or_default();
            } else {
                let provider = self.threads.get(&conv.id);
                let provider = provider.and_then(|t| t.heard_provider.as_deref());
                conv.model_id = listed(&world.models, &conv.model_id, provider);
            }
        }
        // Any fallback or guard recorded before `world.models` arrived still holds bare names.
        for id in self.threads.keys() {
            self.say_fallback(world, id);
        }
        for question in world.questions.values_mut() {
            if world.models.iter().all(|m| m.id != question.model_id) {
                question.model_id = listed(
                    &world.models,
                    &question.model_id,
                    question.provider.as_deref(),
                );
            }
        }
    }

    /// He changed a setting of a session.
    pub fn choose(&mut self, id: &str, change: &Change) {
        let thread = self.threads.entry(id.to_string()).or_default();
        thread.changing += 1;
        thread.saying_yes |= change.is_yes();
        thread.chose.insert(change.operation, change.choice());
        if let Some(archived) = change.payload["archived"].as_bool() {
            // A listing that still says what it was is from before this.
            thread.heard_archived = Some(!archived);
        }
        // The model's change carries an effort too: of two choices of it the later one counts.
        if change.operation == Change::EFFORT {
            for held in &mut thread.held {
                if held.operation == Change::MODEL
                    && held.payload.get(Change::MODEL_EFFORT).is_some()
                {
                    held.payload[Change::MODEL_EFFORT] = change.payload["effort"].clone();
                }
            }
        }
        let with_effort = change.payload.get(Change::MODEL_EFFORT).is_some();
        thread.held.retain(|held| {
            held.operation != change.operation && !(with_effort && held.operation == Change::EFFORT)
        });
        if thread.busy {
            thread.held.push(change.clone());
        }
    }

    /// The gateway has taken a write of his.
    pub fn wrote(&mut self, id: &str, change: &Change) {
        if change.payload.get("unread").is_some()
            && let Some(thread) = self.threads.get_mut(id)
        {
            // The gateway's mark is not the one that was heard: that one again is news.
            thread.mark = None;
            thread.mark_written = Some(Instant::now());
        }
    }

    /// He asked for another pin than `before`. It shows from now on.
    pub fn pin_asked(&mut self, id: &str, before: Option<bool>) {
        let thread = self.threads.entry(id.to_string()).or_default();
        thread.heard_pinned.get_or_insert(before);
        thread.pinning += 1;
    }

    /// The gateway has answered a pin of his. They go in the order of his calls, so once all are
    /// answered the last one that it took stands.
    pub fn pin_answered(&mut self, world: &mut World, id: &str, pinned: bool, taken: bool) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        thread.pinning = thread.pinning.saturating_sub(1);
        thread.pin_answered = Some(Instant::now());
        if taken {
            thread.heard_pinned = Some(Some(pinned));
        }
        if let (0, Some(heard), Some(conv)) =
            (thread.pinning, thread.heard_pinned, world.conv_mut(id))
        {
            conv.pinned = heard;
        }
    }

    /// The gateway has taken a new title of his.
    pub fn renamed(&mut self, id: &str) {
        let thread = self.threads.entry(id.to_string()).or_default();
        thread.renamed = Some(Instant::now());
    }

    /// The choices to send again, now that no turn runs.
    pub fn held_changes(&mut self, id: &str) -> Vec<Change> {
        let Some(thread) = self.threads.get_mut(id).filter(|thread| !thread.busy) else {
            return Vec::new();
        };
        thread.changing += thread.held.len();
        thread.saying_yes |= thread.held.iter().any(Change::is_yes);
        std::mem::take(&mut thread.held)
    }

    /// The gateway has answered a change, at `answered`. One that it did not take is taken back.
    /// `outcome`: taken, guarded, or refused, with the reason when the gateway gave one. `read`:
    /// what the session runs with, asked for after that.
    ///
    /// His last choice stands until the gateway has answered it. Then the conversation shows what
    /// the gateway runs, which can be another provider than the one asked for.
    pub fn changed(
        &mut self,
        world: &mut World,
        id: &str,
        change: &Change,
        outcome: Outcome,
        answered: Instant,
        read: Option<Reported>,
    ) {
        self.take_answer(world, id, change, outcome, answered, read);
        self.say_fallback(world, id);
    }

    fn take_answer(
        &mut self,
        world: &mut World,
        id: &str,
        change: &Change,
        outcome: Outcome,
        answered: Instant,
        read: Option<Reported>,
    ) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        thread.changing = thread.changing.saturating_sub(1);
        thread.saying_yes &= !change.is_yes();
        let done = matches!(outcome, Ok(None));
        // Only his last choice is answered: an older one is over.
        let last = thread.chose.get(change.operation) == Some(&change.choice());
        // The gateway has it, so what it had before is news again: another device's undo of it.
        if done
            && last
            && let Some(archived) = change.payload["archived"].as_bool()
        {
            thread.heard_archived = Some(archived);
            thread.archive_answered = Some(answered);
        }
        if !done {
            // A choice that waits for the turn to end is not given up by the refusal of another.
            thread.held.retain(|held| held != change);
            match &outcome {
                Err(reason) => {
                    if let Some(what) = change.called().filter(|_| last) {
                        world.say_not_taken(id, &what, reason.as_deref());
                    }
                }
                Ok(Some(guard)) if last => ask(world, id, &change.payload, guard),
                Ok(_) => {}
            }
        }
        if done && change.operation == Change::MODEL {
            // The session holds another model now, and no turn has run on it.
            thread.holds = None;
            thread.row = None;
            thread.fell = None;
        }
        if change.picks() {
            thread.answered = thread.answered.max(Some(answered));
            thread.refused |= !done;
            if let Some(Reported { asked, state, .. }) = &read {
                thread.hold(*asked, state);
            }
            // During a turn the gateway still names what runs now, and the choice is sent again
            // after it.
            thread.read_back = !thread.busy
                && read
                    .as_ref()
                    .is_some_and(|read| read.state.running != Some(true));
            // What was heard since it was asked for is newer.
            if let Some(Reported { asked, state, .. }) =
                read.filter(|read| thread.told.is_none_or(|told| told <= read.asked))
            {
                thread.hear(
                    &world.models,
                    None,
                    asked,
                    state.model.as_deref(),
                    state.provider.as_deref(),
                    state.reasoning_effort.as_deref(),
                );
            }
        }
        // A level is remembered once it is taken, for the model that runs with it. During a turn
        // that is only known for the model that runs now; for another one, when it is sent again.
        if done
            && let Some(chosen) = &change.for_model
            && let Some(level) = change.level()
        {
            let runs = thread.runs(&world.models);
            let ran = match () {
                _ if thread.busy => runs.filter(|runs| runs == chosen),
                _ if thread.read_back => runs.or_else(|| Some(chosen.clone())),
                _ => Some(chosen.clone()),
            };
            if let Some(ran) = ran {
                world.prefs.efforts.insert(ran, level);
            }
        }
        let Some(conv) = world.convs.iter_mut().find(|c| c.id == id) else {
            return;
        };
        if !done
            && change.operation == Change::ARCHIVE
            && let Some(archived) = thread.heard_archived
        {
            conv.archived = archived;
            conv.unread = !archived && conv.unread_before_archive;
        }
        if thread.changing > 0 {
            return;
        }
        let refused = std::mem::take(&mut thread.refused);
        if !std::mem::take(&mut thread.read_back) && !refused {
            return;
        }
        thread.show_runs(&world.models, conv, refused);
    }

    /// The gateway did not stop it: it goes on.
    pub fn stop_failed(&mut self, world: &mut World, id: &str, now_ms: i64) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        thread.queue.resume();
        if let Some(turn) = thread.receiving() {
            turn.stopped = false;
            if let Some(conv) = world.conv_mut(id) {
                conv.set_status(now_ms, WORKING);
            }
        }
        self.compose(world, id);
    }

    /// He read what is held here, or said so. A page that brings no later reply is no news, also
    /// while the gateway's mark still says a time before.
    pub fn he_read(&mut self, id: &str) {
        if let Some(thread) = self.threads.get_mut(id) {
            // A turn that has ended can still wait for its rows.
            let ended = thread.turns.iter_mut().filter(|turn| turn.ended.is_some());
            ended.for_each(|turn| turn.read = true);
            let newest = map::last_reply_ms(&thread.rows, thread.live_from());
            // The gateway is told that all of it is read, also what has not arrived here.
            let listed = (thread.listed_ms > 0).then_some(thread.listed_ms);
            thread.seen_ms = thread.seen_ms.max(newest).max(listed);
        }
    }

    /// The read mark of a conversation that was asked for on its own.
    pub fn marked(&mut self, world: &mut World, id: &str, read: ReadState) {
        let (Some(thread), Some(conv)) = (self.threads.get_mut(id), world.conv_mut(id)) else {
            return;
        };
        match Mark::of(read) {
            Some(mark) => thread.hear_mark(conv, mark),
            // The gateway never marked it, so it is read there.
            None if conv.unsaid => conv.unread = false,
            None => {}
        }
        conv.unsaid = false;
    }

    /// Whether a whole listing of this run is in.
    pub fn is_whole(&self) -> bool {
        self.start_ms.is_some()
    }

    /// Whether the gateway has listed a conversation in this run.
    pub fn is_listed(&self, conversation_id: &str) -> bool {
        self.threads
            .get(conversation_id)
            .is_some_and(|thread| thread.listed)
    }

    /// Brings bots, projects and conversations up to the listing. Returns the conversations whose
    /// rows are to be read.
    pub fn apply_listing(
        &mut self,
        world: &mut World,
        listing: Listing,
        is_open: &dyn Fn(&str) -> bool,
        now_ms: i64,
    ) -> Vec<String> {
        let (mut bots, projects, wanted) = wanted(&listing, &self.pictures);
        // A picture that shows stays until the gateway has given it again: the list does not say
        // whether it changed.
        for profile in &listing.profiles {
            if self.pictures.pending(profile)
                && let Some(bot) = bots.iter_mut().find(|b| b.id == profile.name)
                && let Some(shown) = world.bots.iter().find(|b| b.id == profile.name)
                && bot.picture.is_none()
            {
                bot.show(shown.picture.clone());
            }
        }
        // The start is over once a whole listing is in.
        let first = self.start_ms.is_none();
        let newest = wanted.iter().map(|w| w.last_ms).max().unwrap_or_default();
        let start_ms = self.start_ms.unwrap_or(newest);
        if listing.whole {
            self.start_ms = Some(start_ms);
        }

        world.bots = bots;
        // Of a bot that was not read, everything stays as it is.
        let unread: HashSet<&str> = world
            .bots
            .iter()
            .filter(|bot| !listing.read.has(&bot.id))
            .map(|bot| bot.id.as_str())
            .collect();
        world
            .projects
            .retain(|p| unread.contains(p.bot_id.as_str()));
        world.projects.extend(projects);
        let (kept, before): (Vec<Conv>, Vec<Conv>) = world
            .convs
            .drain(..)
            .partition(|c| unread.contains(c.bot_id.as_str()));
        if !unread.is_empty() {
            // In display order again: by bot.
            let bots = &world.bots;
            let place = |id: &str| bots.iter().position(|bot| bot.id == id);
            world.projects.sort_by_key(|p| place(&p.bot_id));
        }
        if !listing.trees.is_empty() {
            let folder = |p: &TreeProject| Some((p.id.clone(), p.path.clone()?));
            let projects = listing.trees.values().flatten();
            if matches!(listing.read, Bots::All) {
                self.folders.clear();
            }
            self.folders.extend(projects.filter_map(folder));
        }
        let mut before: HashMap<String, Conv> =
            before.into_iter().map(|c| (c.id.clone(), c)).collect();
        let mut read = Vec::new();

        for wanted in wanted {
            let id = wanted.id.clone();
            let known = self.threads.contains_key(&id);
            let thread = self.threads.entry(id.clone()).or_default();
            thread.profile = wanted.profile.clone();
            thread.resolved_id = wanted.resolved_id.clone();

            let status = listing
                .statuses
                .get(&wanted.profile)
                .and_then(|statuses| {
                    let resolved = || statuses.get(wanted.resolved_id.as_ref()?);
                    statuses.get(&id).or_else(resolved)
                })
                .map(String::as_str)
                // A turn that ended while the listing was read is not running.
                .filter(|_| thread.ended.is_none_or(|ended| ended < listing.started))
                .unwrap_or_default();

            let placeholder = is_placeholder(&id);
            let mut conv = before.remove(&id).unwrap_or_else(|| Conv {
                id: id.clone(),
                bot_id: wanted.profile.clone(),
                kind: wanted.kind,
                project_id: None,
                title: String::new(),
                updated_ms: 0,
                items: Vec::new(),
                status: None,
                queue: Queue::default(),
                request: None,
                model_id: String::new(),
                provider: None,
                effort: Effort::High,
                unread: false,
                archived: false,
                pinned: None,
                unread_before_archive: false,
                created: 0,
                first_new_item_id: None,
                revision: 0,
                loaded: placeholder,
                partial: false,
                has_older: false,
                seen_ms: None,
                held: Vec::new(),
                held_queued: Vec::new(),
                stored_preview: String::new(),
                tasks: Vec::new(),
                subagents_run: false,
                unsaid: false,
            });
            thread.listed = true;
            // The tree leaves the archived sessions out: theirs is the project they were in.
            if wanted.project_id.is_some() || !wanted.archived {
                conv.project_id = wanted.project_id;
            }
            // A listing can be from before his change: only news moves it.
            if thread
                .archive_answered
                .is_none_or(|at| at < listing.started)
                && thread.heard_archived != Some(wanted.archived)
            {
                thread.heard_archived = Some(wanted.archived);
                conv.archived = wanted.archived;
            }
            // Nor does one from before the answer to a pin of his say anything of pins.
            if thread.pin_answered.is_none_or(|at| at < listing.started) {
                thread.heard_pinned = Some(wanted.pinned);
                if thread.pinning == 0 {
                    conv.pinned = wanted.pinned;
                }
            }
            if thread.renamed.is_none_or(|at| at < listing.started) {
                conv.title = wanted.title;
            }
            // A kept line is the one that showed. It stays until there is more, or the rows are
            // in: the gateway's own preview is cut otherwise.
            let kept = !listing.whole
                && conv.unsaid
                && !conv.loaded
                && conv.kind == ConversationKind::BotChat
                && wanted.last_ms <= conv.updated_ms;
            // So does the line that the rows gave before they were let go.
            let told = thread
                .released
                .is_some_and(|(_, then)| wanted.last_ms <= then);
            if !kept && !told {
                conv.stored_preview = wanted.preview;
            }
            conv.updated_ms = wanted.last_ms;
            conv.updated_ms = conv.updated_ms.max(last_ms(&conv.items).unwrap_or(0));
            if thread
                .answered
                .is_none_or(|answered| answered <= listing.started)
            {
                thread.row = wanted.model.clone().filter(|model| !model.is_empty());
            }
            let older = thread.told.is_some_and(|told| told >= listing.started);
            let model = wanted.model.as_deref().filter(|_| !older);
            let asked = listing.started;
            thread.hear(&world.models, Some(&mut conv), asked, model, None, None);
            if conv.model_id.is_empty() {
                conv.model_id = world.default_model(&wanted.profile).to_string();
            }

            let busy = BUSY.contains(&status) && !listing.held.contains(&id);
            // What was asked while the listing was read does not go away.
            // A connection card runs under `status == "working"`, not `"waiting"`, so keep an
            // open connection operation while the session is still busy.
            let keep_connection = busy
                && thread.open.as_ref().is_some_and(Asked::is_connection)
                && !listing.asked.contains_key(&id);
            if !keep_connection && thread.asked.is_none_or(|asked| asked < listing.started) {
                let before = conv.request.take();
                let shown = thread.open.take();
                let bot = world.bots.iter().find(|b| b.id == conv.bot_id);
                let mut asked = match listing.asked.get(&id) {
                    _ if status != WAITING => Vec::new(),
                    Some(asked) => asked.clone(),
                    // It waits, and the gateway could not say for what.
                    None => {
                        let unknown = || Asked::unknown(format!("request:{id}"));
                        vec![shown.clone().unwrap_or_else(unknown)]
                    }
                };
                // The card that is there stays for as long as its request does.
                asked.sort_by_key(|one| shown.as_ref().is_none_or(|shown| shown.id != one.id));
                for one in asked {
                    // A listing can be older than his answer: what is settled does not come back.
                    let name = bot.map_or("", |b| &b.name);
                    let card = one.card(name, &thread.settled, before.as_ref(), now_ms);
                    if card.is_some() {
                        conv.request = card;
                        thread.open = Some(one);
                        break;
                    }
                }
            }
            // Nor does a turn that began or ended while it was read change the status line.
            let passed = thread.began.max(thread.ended);
            let older = passed.is_some_and(|at| at >= listing.started);
            if thread.running().is_none() && !older {
                if !busy {
                    conv.status = None;
                } else if conv.status.is_none() {
                    conv.set_status(now_ms, WORKING);
                }
            }

            if !placeholder {
                // What is there at start is seen. He may have read on since the first roster.
                if first && thread.seen_ms.is_none() {
                    thread.seen_ms = Some(wanted.last_ms);
                    thread.read_at_start = wanted.kind == ConversationKind::BotChat;
                } else if !first && !known {
                    thread.seen_ms = Some(start_ms);
                }
                // The bot chats come with their rows. The other sessions are read when they
                // have changed, to know whether there is something new.
                if wanted.kind == ConversationKind::BotChat || first {
                    thread.listed_ms = wanted.last_ms;
                } else if wanted.last_ms > thread.listed_ms && !busy {
                    thread.listed_ms = wanted.last_ms;
                    read.push(id.clone());
                }
                // Unread at the gateway, maybe only for a marker: the rows say.
                if first
                    && wanted.kind == ConversationKind::Session
                    && wanted.mark.is_some_and(|m| m.unread && m.read_ms > 0)
                {
                    read.push(id.clone());
                }
            }
            // While he looks, he is the judge.
            let session = wanted.kind == ConversationKind::Session;
            let marked_since = thread.mark_written.is_some_and(|at| at >= listing.started);
            if !is_open(&id) && !marked_since {
                match wanted.mark {
                    Some(mark) => thread.hear_mark(&mut conv, mark),
                    // The gateway never marked it, so it is read there.
                    None if conv.unsaid && listing.whole && session => conv.unread = false,
                    None => {}
                }
            }
            // A whole listing says all there is of a session. The mark of a bot chat comes apart.
            if listing.whole && (session || placeholder) {
                conv.unsaid = false;
            }
            world.convs.push(conv);
        }

        for listed in &listing.sessions {
            self.hear_fences(
                &listed.id,
                listed.runtime_revision,
                listed.runtime_generation,
            );
        }

        // What is no longer listed goes, unless he looks at it or a turn of ours runs in it. What
        // was only kept goes in any case.
        let bots: HashSet<&str> = world.bots.iter().map(|b| b.id.as_str()).collect();
        let mut went = false;
        for (id, conv) in before {
            let running = self.threads.get(&id).and_then(Thread::running).is_some();
            let used = !conv.unsaid && (running || is_open(&id));
            if bots.contains(conv.bot_id.as_str()) && used {
                world.convs.push(conv);
            } else {
                self.threads.remove(&id);
                went = true;
            }
        }
        if !kept.is_empty() {
            world.convs.extend(kept);
            // In display order again: by bot, and within a bot as it was listed.
            let bots = &world.bots;
            world
                .convs
                .sort_by_key(|c| bots.iter().position(|bot| bot.id == c.bot_id));
        }
        if went {
            world.drop_pictures();
        }
        for (profile, asked, sessions) in &listing.at_work {
            self.apply_at_work(world, profile, *asked, sessions);
        }
        for (id, page) in listing.pages {
            self.apply_page(world, &id, page, true, listing.started, is_open);
        }
        for id in self.threads.keys() {
            self.say_fallback(world, id);
        }
        read
    }
}

/// The bots, their projects and the conversations of a listing, in display order.
fn wanted(listing: &Listing, pictures: &Pictures) -> (Vec<Bot>, Vec<Project>, Vec<Wanted>) {
    let mut bots = Vec::new();
    let mut projects = Vec::new();
    let mut wanted = Vec::new();

    for profile in &listing.profiles {
        let name = profile.name.clone();
        let tree = listing
            .trees
            .get(&name)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let chat = profile.canonical_session.as_ref();
        let chat_id = chat.map_or_else(|| format!("{PLACEHOLDER_CHAT}{name}"), |c| c.id.clone());
        let mut bot = Bot {
            id: name.clone(),
            name: face::name(
                &name,
                profile.display_name.as_deref(),
                profile.ui_meta.as_ref(),
            ),
            face: face(&name, profile.ui_meta.as_ref()),
            picture: None,
            chat_id: chat_id.clone(),
        };
        bot.show(pictures.of(profile));
        bots.push(bot);
        if !listing.read.has(&name) {
            continue;
        }
        wanted.push(Wanted {
            id: chat_id,
            resolved_id: chat.and_then(|c| c.resolved_id.clone()),
            profile: name.clone(),
            kind: ConversationKind::BotChat,
            project_id: None,
            title: BOT_CHAT.to_string(),
            // The newest message of the chat: one that is the marker is no preview.
            preview: listed_line(
                chat.and_then(|c| c.preview.as_deref())
                    .filter(|text| !silent::is_silent(text)),
            ),
            last_ms: chat
                .and_then(|c| c.last_active)
                .map(map::millis)
                .unwrap_or_default(),
            model: None,
            archived: false,
            // A bot has a pin of its own.
            pinned: None,
            // The list of the sessions leaves it out: it is asked on its own.
            mark: None,
        });

        let is_chat =
            |id: &str| chat.is_some_and(|c| c.id == id || c.resolved_id.as_deref() == Some(id));
        let sessions = listing.sessions.iter().filter(|s| {
            s.profile == name
                && !s.hidden
                && !is_chat(&s.id)
                && s.source
                    .as_deref()
                    .is_some_and(|source| KEPT_SOURCES.contains(&source))
        });
        let mut used = HashSet::new();
        for session in sessions {
            let project = tree.iter().find(|p| {
                !p.is_no_project
                    && (p.session_ids.contains(&session.id)
                        || p.preview_sessions.iter().any(|s| s.id == session.id))
            });
            if !session.archived {
                used.extend(project.map(|p| p.id.as_str()));
            }
            let title = [&session.title, &session.preview]
                .into_iter()
                .flatten()
                .map(|t| listed_line(Some(t)))
                .find(|t| !t.is_empty());
            wanted.push(Wanted {
                id: session.id.clone(),
                resolved_id: None,
                profile: name.clone(),
                kind: ConversationKind::Session,
                project_id: project.map(|p| p.id.clone()),
                title: title.unwrap_or_else(|| UNTITLED.to_string()),
                preview: listed_line(session.preview.as_deref()),
                last_ms: session.last_active.map(map::millis).unwrap_or_default(),
                model: session.model.clone(),
                archived: session.archived,
                pinned: session.pinned,
                mark: Mark::of(session.read),
            });
        }
        // His own projects show also when empty. The ones the gateway makes up from folders show
        // only with a session that shows. The order is the gateway's, per bot.
        projects.extend(
            tree.iter()
                .filter(|p| !p.is_no_project && (!p.is_auto || used.contains(p.id.as_str())))
                .map(|p| Project {
                    id: p.id.clone(),
                    bot_id: name.clone(),
                    name: p.label.clone(),
                }),
        );
    }
    (bots, projects, wanted)
}
