//! What the gateway said, applied to the state of the core: the roster, the stored rows and the
//! order of a live turn. No network here.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

use super::map::{self, Kept, WORKING, WRITING};
use super::turn::Turn;
use super::wire::{
    Complete, Info, PendingInput, PendingPrompt, Profile, ProjectTree, Row, Signal, StoredSession,
    TextPlace, Transcript,
};
use crate::state::{Bot, Conv, Project, World};
use crate::view::*;

/// The sessions that he starts himself. Cron, chat platforms and subagents stay out.
const KEPT_SOURCES: [&str; 6] = ["local", "desktop", "gui", "tui", "cli", "acp"];
const PLACEHOLDER_CHAT: &str = "chat:";
const BOT_CHAT: &str = "Bot chat";
const UNTITLED: &str = "Untitled";
const WAITING: &str = "waiting";
const BUSY: [&str; 2] = ["working", "starting"];
/// The status of a pending input that the running turn answers.
const STARTED: &str = "started";

/// Stored session id → the status that the gateway gives it.
pub(crate) type Statuses = BTreeMap<String, String>;

/// One reading of everything the roster shows.
pub(crate) struct Listing {
    pub profiles: Vec<Profile>,
    pub sessions: Vec<StoredSession>,
    /// Missing when the route fails: then no session has a project.
    pub tree: Option<ProjectTree>,
    pub statuses: Statuses,
    /// What the waiting sessions ask, by conversation id.
    pub prompts: HashMap<String, Vec<PendingPrompt>>,
    /// The newest rows of the bot chats that changed, by conversation id.
    pub pages: Vec<(String, Transcript)>,
    /// When the reading began.
    pub started: Instant,
}

/// Whether a bot has no chat yet.
pub(crate) fn is_placeholder(conversation_id: &str) -> bool {
    conversation_id.starts_with(PLACEHOLDER_CHAT)
}

#[derive(Default)]
struct Thread {
    profile: String,
    /// The session that carries the bot chat on after a compression.
    resolved_id: Option<String>,
    rows: BTreeMap<i64, Row>,
    /// The turns that the rows do not stand for yet, oldest first.
    turns: Vec<Turn>,
    /// What this device saw of the finished turns and the rows do not say.
    kept: Kept,
    /// The submissions whose turns are over, so that late news does not bring them back.
    done: HashSet<String>,
    /// What the gateway has taken in and not finished.
    pending: Vec<PendingInput>,
    /// Which run of the session the gateway is at: calls that act on it name it.
    generation: Option<u64>,
    /// The turn id of the last turn that started.
    turn_id: Option<String>,
    /// The gateway runs a turn.
    busy: bool,
    /// The newest reply he saw, or the last activity at start.
    seen_ms: Option<i64>,
    /// The next rows are the first of a bot chat that was there at start: he has read them.
    read_at_start: bool,
    /// The last activity that was read.
    listed_ms: i64,
    /// When the last turn of this core ended.
    ended: Option<Instant>,
}

impl Thread {
    /// The submission id from whose row on the live turns stand for the rows.
    fn live_from(&self) -> Option<&str> {
        self.turns.first().map(|t| t.submission_id.as_str())
    }

    fn items(&self) -> Vec<Item> {
        let mut items = map::items(&self.rows, self.live_from(), &self.kept);
        items.extend(self.turns.iter().flat_map(Turn::items));
        items
    }

    fn running(&self) -> Option<&Turn> {
        self.turns.iter().find(|t| t.live())
    }

    /// The turn that the events are about.
    fn receiving(&mut self) -> Option<&mut Turn> {
        self.turns.iter_mut().find(|t| t.receives())
    }

    /// Whether the rows reach the end of a turn.
    fn stored(&self, turn: &Turn) -> bool {
        match turn.final_row {
            Some(row) => self.rows.contains_key(&row),
            None => map::has_message(&self.rows, &turn.submission_id),
        }
    }

    /// Takes a turn out of the live ones, and keeps what its rows do not say.
    fn retire(&mut self, index: usize) {
        let turn = self.turns.remove(index);
        self.done.insert(turn.submission_id.clone());
        self.kept.keep(&self.rows, &turn);
    }

    /// The turns that will get no more make room for a new one.
    fn retire_the_over(&mut self) {
        while let Some(index) = self.turns.iter().position(|t| !t.live()) {
            self.retire(index);
        }
    }

    /// Takes up a turn that this core did not start, as soon as the gateway says what it answers.
    fn adopt(&mut self, now_ms: i64) {
        let Some(input) = self
            .pending
            .iter()
            .find(|p| p.status == STARTED && !p.steering)
        else {
            return;
        };
        let Some(id) = input.input_id.clone() else {
            return;
        };
        if self.done.contains(&id) || self.turns.iter().any(|t| t.submission_id == id) {
            return;
        }
        let text = input.text.clone().unwrap_or_default();
        let bubble = map::user_item(map::bubble_id(&id), now_ms, &text, false);
        self.retire_the_over();
        let mut turn = Turn::new(bubble, id);
        turn.started = true;
        turn.turn_id = self.turn_id.clone();
        self.turns.push(turn);
    }
}

#[derive(Default)]
pub(crate) struct Sessions {
    threads: HashMap<String, Thread>,
    /// The newest activity at the first reading. What comes after it is new to him.
    start_ms: Option<i64>,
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
}

fn one_line(text: &str) -> String {
    text.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn request(
    bot_name: &str,
    id: &str,
    prompt: Option<&PendingPrompt>,
    before: Option<&Request>,
    now_ms: i64,
) -> Request {
    let id = prompt
        .map(|p| p.prompt_id.clone())
        .unwrap_or_else(|| format!("request:{id}"));
    let since_ms = before
        .filter(|r| r.id() == id)
        .map_or(now_ms, Request::since_ms);
    match prompt {
        Some(prompt) if prompt.kind == "clarify" => Request::Question {
            id,
            title: prompt.question.clone().unwrap_or_default(),
            choices: prompt.choices.clone().unwrap_or_default(),
            since_ms,
        },
        _ => Request::Approval {
            id,
            title: format!("{bot_name} wants to run a command"),
            command: prompt.and_then(|p| p.command.clone()).unwrap_or_default(),
            reason: prompt
                .and_then(|p| p.description.clone())
                .unwrap_or_default(),
            since_ms,
        },
    }
}

impl Sessions {
    pub fn profile(&self, conversation_id: &str) -> Option<&str> {
        self.threads
            .get(conversation_id)
            .map(|t| t.profile.as_str())
    }

    /// The last activity that was read, per conversation.
    pub fn listed(&self) -> HashMap<String, i64> {
        self.threads
            .iter()
            .map(|(id, t)| (id.clone(), t.listed_ms))
            .collect()
    }

    /// Takes the items of the stored rows and the live turns into the conversation.
    fn compose(&self, world: &mut World, id: &str) {
        let (Some(thread), Some(conv)) = (self.threads.get(id), world.conv_mut(id)) else {
            return;
        };
        conv.items = thread.items();
        if let Some(last) = conv.items.last() {
            conv.updated_ms = conv.updated_ms.max(last.time_ms);
        }
    }

    /// He sent a message. Its bubble is in the conversation already.
    pub fn begin(&mut self, id: &str, submission_id: &str, bubble: Item) {
        let thread = self.threads.entry(id.to_string()).or_default();
        thread.retire_the_over();
        thread
            .turns
            .push(Turn::new(bubble, submission_id.to_string()));
    }

    /// He steers the running turn: the reply splits here. Returns the run that the steer is for.
    pub fn steer(&mut self, world: &mut World, id: &str, bubble: Item) -> Option<u64> {
        let thread = self.threads.get_mut(id)?;
        let generation = thread.generation;
        if let Some(turn) = thread.receiving() {
            turn.cut(bubble);
            self.compose(world, id);
        }
        generation
    }

    pub fn steer_failed(&mut self, world: &mut World, id: &str, item_id: &str) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        let cuts = thread.turns.iter_mut().flat_map(|t| t.cuts.iter_mut());
        for cut in cuts.filter(|c| c.item.id == item_id) {
            cut.failed = true;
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
        self.begin(id, submission_id, bubble);
        if let Some(conv) = world.conv_mut(id) {
            conv.set_status(now_ms, WORKING);
        }
        self.compose(world, id);
    }

    /// Closes the turns that `which` picks: no more comes for them.
    fn give_up(
        &mut self,
        world: &mut World,
        id: &str,
        failed: bool,
        which: impl Fn(&Turn) -> bool,
    ) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        let mut any = false;
        for turn in thread.turns.iter_mut().filter(|t| t.live() && which(t)) {
            turn.over = true;
            turn.failed = failed;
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

    pub fn submit_failed(&mut self, world: &mut World, id: &str, submission_id: &str) {
        self.give_up(world, id, true, |turn| turn.submission_id == submission_id);
    }

    /// The rows asked for at `asked` were read, or could not be. A turn that had ended by then
    /// and is still not among them keeps what it showed.
    pub fn settle(&mut self, world: &mut World, id: &str, asked: Instant) {
        self.give_up(world, id, false, |turn| {
            turn.ended.is_some_and(|ended| ended <= asked)
        });
    }

    /// The connection is gone: nothing more arrives.
    pub fn connection_lost(&mut self, world: &mut World) {
        let ids: Vec<String> = self.threads.keys().cloned().collect();
        for id in ids {
            self.give_up(world, &id, false, |_| true);
        }
        for conv in &mut world.convs {
            conv.status = None;
        }
    }

    /// The newest rows of a conversation.
    pub fn apply_page(
        &mut self,
        world: &mut World,
        id: &str,
        page: Transcript,
        is_open: &dyn Fn(&str) -> bool,
    ) {
        let thread = self.threads.entry(id.to_string()).or_default();
        let rows = page.rows.into_iter().filter_map(|r| Some((r.row_id?, r)));
        let mut rows = rows.peekable();
        if page.reset {
            thread.rows.clear();
            thread.kept = Kept::default();
        } else if let Some((first, _)) = rows.peek() {
            // The page stands for everything from its first row on.
            thread.rows.split_off(first);
        }
        thread.rows.extend(rows);

        // The stored rows take the place of a turn once they reach its end.
        let mut settled = false;
        while let Some(index) = thread
            .turns
            .iter()
            .position(|t| t.ended.is_some() && thread.stored(t))
        {
            thread.retire(index);
            settled = true;
        }
        if settled {
            thread.ended = Some(Instant::now());
            if !thread.busy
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
        conv.loaded = true;
        let read_at_start = std::mem::take(&mut thread.read_at_start);
        if let Some(newest) = map::last_reply_ms(&thread.rows, thread.live_from()) {
            let new = thread.seen_ms.is_some_and(|seen| newest > seen) && !read_at_start;
            if new && !is_open(id) {
                conv.unread = true;
            }
            thread.seen_ms = thread.seen_ms.max(Some(newest));
        }
    }

    /// One event of a session. True when its rows are to be read again.
    pub fn apply_signal(
        &mut self,
        world: &mut World,
        id: &str,
        signal: Signal,
        now_ms: i64,
    ) -> bool {
        let thread = self.threads.entry(id.to_string()).or_default();
        let Some(conv) = world.conv_mut(id) else {
            return false;
        };
        // A turn has ended and waits for its rows: the status line stays until they are there.
        let settling = thread.turns.iter().any(|t| t.live() && t.ended.is_some());
        let ours = |turn: &Turn, place: &TextPlace| {
            turn.turn_id.is_none() || turn.turn_id == place.turn_id
        };
        let mut read = false;
        match signal {
            Signal::TurnStarted { turn_id } => {
                thread.busy = true;
                thread.turn_id = turn_id.clone();
                match thread.receiving() {
                    Some(turn) if !turn.started => {
                        turn.started = true;
                        turn.turn_id = turn_id;
                        conv.set_status(now_ms, WORKING);
                    }
                    Some(_) => {}
                    None => {
                        conv.set_status(now_ms, WORKING);
                        read = true;
                    }
                }
            }
            Signal::Delta(place) => {
                conv.set_status(now_ms, WRITING);
                if let Some(turn) = thread.receiving().filter(|t| ours(t, &place)) {
                    turn.arrived(now_ms);
                    turn.place(&place);
                }
            }
            Signal::Interim(place) => {
                if let Some(turn) = thread.receiving().filter(|t| ours(t, &place)) {
                    turn.arrived(now_ms);
                    turn.whole(place);
                }
            }
            Signal::ToolStarted { name } => conv.set_status(now_ms, map::status_phrase(&name)),
            Signal::ToolEnded => conv.set_status(now_ms, WORKING),
            Signal::Complete(Complete {
                text,
                persisted_turn,
            }) => {
                thread.busy = false;
                match thread.receiving() {
                    Some(turn) => {
                        let persisted = persisted_turn.unwrap_or_default();
                        let of = persisted.submission_id;
                        if of.is_none_or(|of| of == turn.submission_id) {
                            turn.final_row = persisted.final_assistant_row_id;
                            turn.arrived(now_ms);
                            turn.finish(&text.unwrap_or_default());
                            turn.ended = Some(Instant::now());
                            read = true;
                        }
                    }
                    None => {
                        if !settling {
                            conv.status = None;
                        }
                        read = true;
                    }
                }
            }
            Signal::Info(Info {
                running,
                execution_generation,
                pending,
            }) => {
                thread.generation = execution_generation.or(thread.generation);
                if let Some(pending) = pending {
                    thread.pending = pending;
                }
                thread.busy = running.unwrap_or(thread.busy);
                if thread.busy {
                    thread.adopt(now_ms);
                }
                if running == Some(false) {
                    match thread.receiving() {
                        Some(turn) if turn.started => {
                            turn.ended = Some(Instant::now());
                            read = true;
                        }
                        Some(_) => {}
                        None => read = settling || conv.status.take().is_some(),
                    }
                }
            }
            Signal::RosterChanged | Signal::Other => {}
        }
        self.compose(world, id);
        read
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
        let (bots, projects, wanted) = wanted(&listing);
        let first = self.start_ms.is_none();
        let newest = wanted.iter().map(|w| w.last_ms).max().unwrap_or_default();
        let start_ms = *self.start_ms.get_or_insert(newest);

        world.bots = bots;
        world.projects = projects;
        let mut before: HashMap<String, Conv> =
            world.convs.drain(..).map(|c| (c.id.clone(), c)).collect();
        let mut read = Vec::new();

        for wanted in wanted {
            let id = wanted.id.clone();
            let known = self.threads.contains_key(&id);
            let thread = self.threads.entry(id.clone()).or_default();
            thread.profile = wanted.profile.clone();
            thread.resolved_id = wanted.resolved_id.clone();

            let status = listing
                .statuses
                .get(&id)
                .or_else(|| listing.statuses.get(wanted.resolved_id.as_ref()?))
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
                effort: Effort::High,
                unread: false,
                archived: false,
                unread_before_archive: false,
                created: 0,
                first_new_item_id: None,
                revision: 0,
                loaded: placeholder,
                stored_preview: String::new(),
            });
            conv.project_id = wanted.project_id;
            conv.title = wanted.title;
            conv.stored_preview = wanted.preview;
            conv.updated_ms = wanted.last_ms;
            if let Some(last) = conv.items.last() {
                conv.updated_ms = conv.updated_ms.max(last.time_ms);
            }
            if let Some(model) = wanted.model {
                conv.model_id = model;
            }

            let busy = BUSY.contains(&status);
            conv.request = (status == WAITING).then(|| {
                let bot = world.bots.iter().find(|b| b.id == conv.bot_id);
                request(
                    bot.map_or("", |b| &b.name),
                    &id,
                    listing.prompts.get(&id).and_then(|p| p.first()),
                    conv.request.as_ref(),
                    now_ms,
                )
            });
            if thread.running().is_none() {
                if !busy {
                    conv.status = None;
                } else if conv.status.is_none() {
                    conv.set_status(now_ms, WORKING);
                }
            }

            if !placeholder {
                if first {
                    thread.seen_ms = Some(wanted.last_ms);
                    thread.read_at_start = wanted.kind == ConversationKind::BotChat;
                } else if !known {
                    thread.seen_ms = Some(start_ms);
                }
                // The bot chats come with their rows. The other sessions are read when they
                // have changed, to know whether there is something new.
                if wanted.kind == ConversationKind::BotChat || first {
                    thread.listed_ms = wanted.last_ms;
                } else if wanted.last_ms > thread.listed_ms && !busy {
                    thread.listed_ms = wanted.last_ms;
                    read.push(id);
                }
            }
            world.convs.push(conv);
        }

        // What is no longer listed goes, unless he looks at it or a turn of ours runs in it.
        let bots: HashSet<&str> = world.bots.iter().map(|b| b.id.as_str()).collect();
        for (id, conv) in before {
            let running = self.threads.get(&id).and_then(Thread::running).is_some();
            if bots.contains(conv.bot_id.as_str()) && (running || is_open(&id)) {
                world.convs.push(conv);
            } else {
                self.threads.remove(&id);
            }
        }
        for (id, page) in listing.pages {
            self.apply_page(world, &id, page, is_open);
        }
        read
    }
}

/// The bots, their projects and the conversations of a listing, in display order.
fn wanted(listing: &Listing) -> (Vec<Bot>, Vec<Project>, Vec<Wanted>) {
    let mut bots = Vec::new();
    let mut projects = Vec::new();
    let mut wanted = Vec::new();
    let tree = listing.tree.as_ref().map(|t| t.projects.as_slice());

    for profile in &listing.profiles {
        let name = profile.name.clone();
        let chat = profile.canonical_session.as_ref();
        let chat_id = chat.map_or_else(|| format!("{PLACEHOLDER_CHAT}{name}"), |c| c.id.clone());
        bots.push(Bot {
            id: name.clone(),
            name: profile
                .display_name
                .clone()
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| name.clone()),
            face: map::face(&name),
            chat_id: chat_id.clone(),
        });
        wanted.push(Wanted {
            id: chat_id,
            resolved_id: chat.and_then(|c| c.resolved_id.clone()),
            profile: name.clone(),
            kind: ConversationKind::BotChat,
            project_id: None,
            title: BOT_CHAT.to_string(),
            preview: one_line(chat.and_then(|c| c.preview.as_deref()).unwrap_or_default()),
            last_ms: chat
                .and_then(|c| c.last_active)
                .map(map::millis)
                .unwrap_or_default(),
            model: None,
        });

        let is_chat =
            |id: &str| chat.is_some_and(|c| c.id == id || c.resolved_id.as_deref() == Some(id));
        let sessions = listing.sessions.iter().filter(|s| {
            s.profile == name
                && !s.hidden
                && !s.archived
                && !is_chat(&s.id)
                && s.source
                    .as_deref()
                    .is_some_and(|source| KEPT_SOURCES.contains(&source))
        });
        let mut used = HashSet::new();
        for session in sessions {
            let project = tree.unwrap_or_default().iter().find(|p| {
                !p.is_no_project
                    && (p.session_ids.contains(&session.id)
                        || p.preview_sessions.iter().any(|s| s.id == session.id))
            });
            used.extend(project.map(|p| p.id.as_str()));
            let title = [&session.title, &session.preview]
                .into_iter()
                .flatten()
                .map(|t| one_line(t))
                .find(|t| !t.is_empty());
            wanted.push(Wanted {
                id: session.id.clone(),
                resolved_id: None,
                profile: name.clone(),
                kind: ConversationKind::Session,
                project_id: project.map(|p| p.id.clone()),
                title: title.unwrap_or_else(|| UNTITLED.to_string()),
                preview: one_line(session.preview.as_deref().unwrap_or_default()),
                last_ms: session.last_active.map(map::millis).unwrap_or_default(),
                model: session.model.clone(),
            });
        }
        projects.extend(
            tree.unwrap_or_default()
                .iter()
                .filter(|p| used.contains(p.id.as_str()))
                .map(|p| Project {
                    id: p.id.clone(),
                    bot_id: name.clone(),
                    name: p.label.clone(),
                }),
        );
    }
    (bots, projects, wanted)
}
