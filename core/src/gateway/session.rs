//! What the gateway said, applied to the state of the core: the roster, the stored rows and the
//! order of a live turn. No network here.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

use super::map::{self, WORKING, WRITING};
use super::wire::{
    Complete, PendingPrompt, Profile, ProjectTree, Row, Signal, StoredSession, TextPlace,
    Transcript,
};
use crate::state::{Bot, Conv, Project, World};
use crate::view::*;

/// The sessions that he starts himself. Cron, chat platforms and subagents stay out.
const KEPT_SOURCES: [&str; 6] = ["local", "desktop", "gui", "tui", "cli", "acp"];
const PLACEHOLDER_CHAT: &str = "chat:";
const BOT_CHAT: &str = "Bot chat";
const UNTITLED: &str = "Untitled";
const NOT_SENT: &str = "Not sent";
const WAITING: &str = "waiting";
const BUSY: [&str; 2] = ["working", "starting"];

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
struct Segment {
    text: String,
    /// The gateway has given its full text.
    whole: bool,
}

/// A turn that this core started.
struct Turn {
    bubble: Item,
    submission_id: String,
    started: bool,
    turn_id: Option<String>,
    segments: BTreeMap<u32, Segment>,
    reply_ms: Option<i64>,
    /// When the gateway ended it. The stored rows take its place when they arrive.
    ended: Option<Instant>,
    /// The last row that the gateway saved for it.
    final_row: Option<i64>,
    /// No more will come: it was not sent, or the connection or the last read was lost.
    over: bool,
    failed: bool,
}

impl Turn {
    fn live(&self) -> bool {
        !self.over
    }

    fn receives(&self) -> bool {
        !self.over && self.ended.is_none()
    }

    fn items(&self) -> Vec<Item> {
        let mut items = vec![self.bubble.clone()];
        let markdown = map::paragraphs(self.segments.values().map(|s| s.text.as_str()));
        if !markdown.is_empty() {
            items.push(Item {
                id: map::reply_id(&self.bubble.id),
                time_ms: self.reply_ms.unwrap_or(self.bubble.time_ms),
                body: ItemBody::Reply {
                    markdown,
                    streaming: !self.over,
                },
            });
        }
        if self.failed {
            items.push(Item {
                id: format!("x:{}", self.bubble.id),
                time_ms: self.bubble.time_ms,
                body: ItemBody::Receipt {
                    text: NOT_SENT.to_string(),
                },
            });
        }
        items
    }

    /// Puts streamed text where the gateway says it goes. Text after a gap is left out: the full
    /// text of the segment follows.
    fn place(&mut self, place: &TextPlace) {
        let segment = self.segments.entry(place.segment).or_default();
        let mut units = 0;
        let mut at = segment.text.len();
        for (index, character) in segment.text.char_indices() {
            if units >= place.offset {
                at = index;
                break;
            }
            units += character.len_utf16();
        }
        if at == segment.text.len() {
            units = segment.text.encode_utf16().count();
            if place.offset > units {
                return;
            }
        }
        segment.text.truncate(at);
        segment.text.push_str(&place.text);
    }

    /// The final text is that of the last segment, which may not have streamed.
    fn finish(&mut self, text: &str) {
        let last = self.segments.iter().next_back();
        let number = match last {
            Some((number, segment)) if segment.whole => {
                if segment.text.trim() == text.trim() {
                    return;
                }
                number + 1
            }
            Some((number, _)) => *number,
            None => 0,
        };
        if !text.is_empty() {
            let segment = self.segments.entry(number).or_default();
            segment.text = text.to_string();
            segment.whole = true;
        }
    }
}

#[derive(Default)]
struct Thread {
    profile: String,
    /// The session that carries the bot chat on after a compression.
    resolved_id: Option<String>,
    rows: BTreeMap<i64, Row>,
    turn: Option<Turn>,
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
    fn items(&self) -> Vec<Item> {
        let running = self.turn.as_ref().map(|t| t.submission_id.as_str());
        let mut items = map::items(&self.rows, running);
        items.extend(self.turn.iter().flat_map(Turn::items));
        items
    }

    fn running(&self) -> Option<&Turn> {
        self.turn.as_ref().filter(|t| t.live())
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

    /// Takes the items of the stored rows and the running turn into the conversation.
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
        thread.turn = Some(Turn {
            bubble,
            submission_id: submission_id.to_string(),
            started: false,
            turn_id: None,
            segments: BTreeMap::new(),
            reply_ms: None,
            ended: None,
            final_row: None,
            over: false,
            failed: false,
        });
    }

    fn give_up(&mut self, world: &mut World, id: &str, failed: bool) {
        let Some(thread) = self.threads.get_mut(id) else {
            return;
        };
        let Some(turn) = thread.turn.as_mut().filter(|t| t.live()) else {
            return;
        };
        turn.over = true;
        turn.failed = failed;
        thread.ended = Some(Instant::now());
        if let Some(conv) = world.conv_mut(id) {
            conv.status = None;
        }
        self.compose(world, id);
    }

    pub fn submit_failed(&mut self, world: &mut World, id: &str) {
        self.give_up(world, id, true);
    }

    /// The rows asked for at `asked` were read, or could not be. A turn that had ended by then
    /// and is still not among them keeps what it showed.
    pub fn settle(&mut self, world: &mut World, id: &str, asked: Instant) {
        let turn = self.threads.get(id).and_then(Thread::running);
        if turn.is_some_and(|t| t.ended.is_some_and(|ended| ended <= asked)) {
            self.give_up(world, id, false);
        }
    }

    /// The connection is gone: nothing more arrives.
    pub fn connection_lost(&mut self, world: &mut World) {
        let ids: Vec<String> = self.threads.keys().cloned().collect();
        for id in ids {
            self.give_up(world, &id, false);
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
        } else if let Some((first, _)) = rows.peek() {
            // The page stands for everything from its first row on.
            thread.rows.split_off(first);
        }
        thread.rows.extend(rows);

        // The stored rows take the place of a turn once they reach its end.
        let stored = |turn: &Turn| match turn.final_row {
            Some(row) => thread.rows.contains_key(&row),
            None => map::has_message(&thread.rows, &turn.submission_id),
        };
        if thread
            .turn
            .as_ref()
            .is_some_and(|t| t.ended.is_some() && stored(t))
        {
            thread.turn = None;
            thread.ended = Some(Instant::now());
            if let Some(conv) = world.conv_mut(id) {
                conv.status = None;
            }
        }
        self.compose(world, id);

        let (Some(thread), Some(conv)) = (self.threads.get_mut(id), world.conv_mut(id)) else {
            return;
        };
        conv.loaded = true;
        let read_at_start = std::mem::take(&mut thread.read_at_start);
        let running = thread.turn.as_ref().map(|t| t.submission_id.as_str());
        if let Some(newest) = map::last_reply_ms(&thread.rows, running) {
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
        // Our turn has ended and waits for its rows: the status line stays until they are there.
        let settling = thread
            .turn
            .as_ref()
            .is_some_and(|t| t.live() && t.ended.is_some());
        // Without a turn of ours, the event is of a turn that another client started.
        let turn = thread.turn.as_mut().filter(|t| t.receives());
        let ours = |turn: &Turn, place: &TextPlace| {
            turn.turn_id.is_none() || turn.turn_id == place.turn_id
        };
        let mut read = false;
        match signal {
            Signal::TurnStarted { turn_id } => match turn {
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
            },
            Signal::Delta(place) => {
                conv.set_status(now_ms, WRITING);
                if let Some(turn) = turn.filter(|t| ours(t, &place)) {
                    turn.reply_ms.get_or_insert(now_ms);
                    turn.place(&place);
                }
            }
            Signal::Interim(place) => {
                if let Some(turn) = turn.filter(|t| ours(t, &place)) {
                    turn.reply_ms.get_or_insert(now_ms);
                    let segment = turn.segments.entry(place.segment).or_default();
                    segment.text = place.text;
                    segment.whole = true;
                }
            }
            Signal::ToolStarted { name } => conv.set_status(now_ms, map::status_phrase(&name)),
            Signal::ToolEnded => conv.set_status(now_ms, WORKING),
            Signal::Complete(Complete {
                text,
                persisted_turn,
            }) => match turn {
                Some(turn) => {
                    let persisted = persisted_turn.unwrap_or_default();
                    let of = persisted.submission_id;
                    if of.is_none_or(|of| of == turn.submission_id) {
                        turn.final_row = persisted.final_assistant_row_id;
                        turn.reply_ms.get_or_insert(now_ms);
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
            },
            Signal::Running(false) => match turn {
                Some(turn) if turn.started => {
                    turn.ended = Some(Instant::now());
                    read = true;
                }
                Some(_) => {}
                None => read = settling || conv.status.take().is_some(),
            },
            Signal::Running(true) | Signal::RosterChanged | Signal::Other => {}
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
