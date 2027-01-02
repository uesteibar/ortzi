//! `OrtziCore`, the one public handle: intents in, view models out.
//!
//! No method blocks on work: each changes the state and returns. What changed reaches the
//! listener, in order, one call at a time, and often before the method returns. A listener may
//! call the core back.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::backend::{Attached, Backend, Command, Event, Secret, Stager, Transcriber, Unsent};
use crate::clock::{Clock, ManualClock, SystemClock};
use crate::fixture::FixtureBackend;
use crate::notices::MacNotices;
use crate::push::PushController;
use crate::slash::Scope;
use crate::state::{Conv, World, remember};
use crate::steps::WORKING;
use crate::view::*;
use crate::{CoreListener, OrtziError, Push, files, patch, project, slash};

mod find;
mod get;
mod widget;

const TICK: Duration = Duration::from_millis(20);
const TITLE_CHARS: usize = 44;
pub(crate) const NOT_BUILT: &str = "Not built yet";
const NO_ANSWER: &str = "The gateway did not answer";
const NO_WORDS: &str = "The note has no words";
const BOT_CHAT_UNNAMED: &str = "A bot chat has no name of its own";
const BOT_CHAT_UNPINNED: &str = "A bot chat cannot be pinned";
const NO_PINS: &str = "This gateway cannot pin a session";
const RESTORE_FIRST: &str = "Restore it first";
const EMPTY_TITLE: &str = "A session needs a name";
const NO_FILE_ANSWER: &str = "Answer the question first: an answer takes no files";
const TASK_NOT_STOPPABLE: &str = "This task cannot be stopped";

/// What he says in one message.
struct Said {
    text: String,
    /// Set when `text` is the transcript of a voice note.
    voice_seconds: Option<u32>,
    attached: Attached,
}

impl Said {
    fn typed(text: String) -> Self {
        Said {
            text,
            voice_seconds: None,
            attached: Attached::default(),
        }
    }

    fn body(&self, steer: bool) -> ItemBody {
        ItemBody::User {
            text: self.text.clone(),
            steer,
            voice_seconds: self.voice_seconds,
            files: self.attached.files.clone(),
            not_sent: None,
        }
    }
}

/// A message that did not go, taken out of its conversation.
struct Failed {
    text: String,
    steer: bool,
    voice_seconds: Option<u32>,
    unsent: Unsent,
}

/// What a queued message came with, besides the text that the queue shows.
struct Extra {
    voice_seconds: Option<u32>,
    attached: Attached,
    /// The queue shows the names of the files: there is no text of his.
    only_files: bool,
}

/// Refuses a level that the model does not offer. A model that is not listed refuses nothing.
fn offers(world: &World, model_id: &str, effort: Effort) -> Result<(), OrtziError> {
    let Some(model) = world.model(model_id) else {
        return Ok(());
    };
    if model.efforts.is_empty() {
        return Err(refused(format!("{} has no effort setting", model.name)));
    }
    if !model.efforts.contains(&effort) {
        let level = effort.word();
        return Err(refused(format!(
            "{} does not offer {level} effort",
            model.name
        )));
    }
    Ok(())
}

/// An open conversation.
struct Open {
    /// What the listener has, after every push. Nothing until the items are there.
    shadow: Option<Conversation>,
    /// He marked it unread while it was open, so closing it does not mark it read.
    keep_unread: bool,
    /// It was unread when he opened it: the first snapshot says from where.
    mark_first_new: bool,
    /// `Conversation::came`: the rows that came since he opened it.
    came: Vec<String>,
}

impl Open {
    /// Leaving it now would mark it read.
    fn reads(&self, conv: &Conv) -> bool {
        // A kept chat that he leaves before it loads was not read.
        !self.keep_unread && (conv.loaded || !conv.unsaid)
    }
}

struct Inner {
    world: World,
    backend: Box<dyn Backend>,
    open: BTreeMap<String, Open>,
    roster: Roster,
    /// `World::models_listed` as of the last roster.
    models_listed: u64,
    /// `World::prefs` as of the last push of it.
    prefs: ModelPrefs,
    created: u64,
    /// Queued message id → what it came with besides its text.
    queued_extras: HashMap<String, Extra>,
    /// What waits behind a voice note that the gateway still transcribes, in the order of the
    /// calls. The front of a line is always a call: a message behind it goes when it leaves.
    lines: HashMap<Line, VecDeque<Waiting>>,
    /// How many calls have taken a place in a line.
    calls: u64,
    /// What was found in the messages, as the listener has it.
    said: Option<FoundMessages>,
    seek: Option<find::Seek>,
    getting: Vec<get::Getting>,
    notices: MacNotices,
    pushes: Vec<Push>,
    /// When a widget last asked the bot something, by conversation.
    widget_sent: HashMap<String, i64>,
}

/// Where what he sends takes effect.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Line {
    Conversation(String),
    /// A new session that a voice note is making.
    Draft(PlaceRef),
}

/// A send that is not in its conversation yet.
enum Waiting {
    /// A call that waits for its turn: a voice note, or what followed one into its draft.
    Call(u64),
    /// A message that was taken while a call was before it. Its own call has returned, and its
    /// conversation shows it: in `held`, or in `held_queued` when it was queued.
    Message { id: String, queued: bool },
}

/// What is left of a call that the core has taken: the part that can wait for the gateway.
pub(crate) type Rest<T> = Box<dyn FnOnce(&OrtziCore) -> Result<T, OrtziError> + Send>;

/// The place of a call in a line. It is given up when the call is over, however it ends: what
/// waits behind it then goes.
struct InLine<'a> {
    core: &'a OrtziCore,
    call: u64,
}

impl Drop for InLine<'_> {
    fn drop(&mut self) {
        self.core
            .run(|inner, now_ms| inner.leave(self.call, now_ms));
        self.core.turn.notify_all();
    }
}

#[derive(Default)]
struct Outbox {
    queue: VecDeque<Push>,
    delivering: bool,
}

#[derive(uniffi::Object)]
pub struct OrtziCore {
    inner: Mutex<Inner>,
    /// Signalled when a call leaves its line.
    turn: Condvar,
    outbox: Mutex<Outbox>,
    listener: Arc<dyn CoreListener>,
    clock: Arc<dyn Clock>,
    push: PushController,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A shell may close the core right after a change, as the phone does: what the next start
/// shows is written then too.
impl Drop for OrtziCore {
    fn drop(&mut self) {
        self.keep();
    }
}

fn not_found(id: &str) -> OrtziError {
    OrtziError::NotFound { id: id.to_string() }
}

pub(crate) fn refused(reason: impl Into<String>) -> OrtziError {
    OrtziError::Refused {
        reason: reason.into(),
    }
}

fn message(text: &str) -> Result<String, OrtziError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(refused("A message cannot be empty"));
    }
    Ok(text.to_string())
}

/// Waits for the transcript of a voice note. A note without words is no message.
fn transcript(transcribe: Transcriber) -> Result<String, OrtziError> {
    let text = transcribe()?;
    let text = text.trim();
    if text.is_empty() {
        return Err(refused(NO_WORDS));
    }
    Ok(text.to_string())
}

/// The time of the newest thing that the conversation shows, or of its last activity when
/// its items are not loaded.
fn newest_ms(conv: &Conv) -> i64 {
    let newest = conv.items.iter().map(|i| i.time_ms).max();
    newest.unwrap_or(conv.updated_ms)
}

/// The first message of a reply that he has not seen. When what he has seen is not known, where
/// the last reply starts.
fn first_new(conv: &Conv) -> Option<String> {
    let mut replies = conv
        .items
        .iter()
        .filter(|i| matches!(i.body, ItemBody::Reply { .. }));
    match conv.seen_ms {
        Some(seen) => replies.find(|i| i.time_ms > seen),
        None => replies.next_back().map(|last| {
            let first = crate::gateway::first_message(&last.id);
            replies.rfind(|i| i.id == first).unwrap_or(last)
        }),
    }
    .map(|i| i.id.clone())
}

fn session_title(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= TITLE_CHARS {
        return line;
    }
    let cut: String = line.chars().take(TITLE_CHARS).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{cut}…")
}

/// An archived session takes no input.
fn live<'a>(world: &'a mut World, id: &str) -> Result<&'a mut Conv, OrtziError> {
    let conv = world.conv_mut(id).ok_or_else(|| not_found(id))?;
    if conv.archived {
        return Err(refused(RESTORE_FIRST));
    }
    Ok(conv)
}

impl Inner {
    fn command(&mut self, command: Command, now_ms: i64) {
        let events = self.backend.command(&mut self.world, command, now_ms);
        self.apply(events, now_ms);
    }

    /// A conversation that is not archived and that the backend can change now.
    fn reachable(&mut self, id: &str) -> Result<&mut Conv, OrtziError> {
        live(&mut self.world, id)?;
        let conv = self.world.conv(id).ok_or_else(|| not_found(id))?;
        self.backend.accepts(&self.world, conv)?;
        live(&mut self.world, id)
    }

    fn apply(&mut self, events: Vec<Event>, now_ms: i64) {
        for event in events {
            self.apply_one(event, now_ms);
            self.publish(now_ms);
        }
    }

    fn apply_one(&mut self, event: Event, now_ms: i64) {
        match event {
            Event::SteerAccepted {
                conversation_id,
                item_id,
                text,
                voice_seconds,
            } => {
                if let Some(conv) = self.world.conv_mut(&conversation_id) {
                    conv.close_reply();
                    conv.push_item(
                        item_id.clone(),
                        now_ms,
                        ItemBody::User {
                            text,
                            steer: true,
                            voice_seconds,
                            files: Vec::new(),
                            not_sent: None,
                        },
                    );
                    self.came(&conversation_id, &item_id);
                }
            }
            Event::Ran {
                conversation_id,
                item_id,
                answer,
            } => {
                let conv = self.world.conv_mut(&conversation_id);
                let items = conv.into_iter().flat_map(|conv| &mut conv.items);
                for item in items.filter(|item| item.id == item_id) {
                    // `/compress` shows as its line before its answer is there.
                    if let ItemBody::User { text, .. } | ItemBody::Ran { command: text, .. } =
                        &item.body
                    {
                        item.body = slash::ran(text, &answer);
                    }
                }
            }
            Event::Status {
                conversation_id,
                text,
            } => {
                if let Some(conv) = self.world.conv_mut(&conversation_id)
                    && conv.status.is_some()
                {
                    conv.set_status(now_ms, &text);
                }
            }
            Event::StepBegan {
                conversation_id,
                mut step,
            } => {
                if let Some(conv) = self.world.conv_mut(&conversation_id) {
                    // What the bot says after it is a message of its own.
                    conv.close_reply();
                    conv.set_status(now_ms, WORKING);
                    step.step.started_ms = Some(now_ms);
                    conv.status
                        .iter_mut()
                        .for_each(|s| s.steps.push(step.clone()));
                }
            }
            Event::StepEnded {
                conversation_id,
                step_id,
                failed,
            } => {
                let conv = self.world.conv_mut(&conversation_id);
                if let Some(status) = conv.and_then(|conv| conv.status.as_mut()) {
                    let ended = status.steps.iter_mut().find(|step| step.id() == step_id);
                    if let Some(step) = ended {
                        step.end(now_ms, None, failed);
                        status.ended(&step_id);
                    }
                }
            }
            Event::StepRests {
                conversation_id,
                step_id,
            } => {
                let conv = self.world.conv_mut(&conversation_id);
                if let Some(status) = conv.and_then(|conv| conv.status.as_mut()) {
                    status.rest(&step_id);
                }
            }
            Event::ReplyDelta {
                conversation_id,
                text,
            } => {
                let item_id = self.world.mint("i");
                let Some(conv) = self.world.conv_mut(&conversation_id) else {
                    return;
                };
                // A reply continues only while it is the last item: a steer ends it.
                match conv.items.last_mut() {
                    Some(Item {
                        body:
                            ItemBody::Reply {
                                markdown,
                                streaming: true,
                                ..
                            },
                        ..
                    }) => markdown.push_str(&text),
                    _ => conv.push_item(
                        item_id,
                        now_ms,
                        ItemBody::Reply {
                            markdown: text,
                            parts: Vec::new(),
                            streaming: true,
                            to: None,
                        },
                    ),
                }
            }
            Event::TurnStarted { conversation_id } => {
                if let Some(conv) = self.world.conv_mut(&conversation_id) {
                    conv.set_status(now_ms, "Starting");
                }
            }
            Event::SubagentEnded {
                conversation_id,
                subagent_id,
                state,
                found,
            } => {
                if let Some(conv) = self.world.conv_mut(&conversation_id) {
                    conv.end_subagent(&subagent_id, state, found, now_ms);
                }
            }
            Event::TurnFailed {
                conversation_id,
                item_id,
                body,
            } => {
                if let Some(conv) = self.world.conv_mut(&conversation_id) {
                    conv.close_reply();
                    conv.push_item(item_id.clone(), now_ms, body);
                    self.came(&conversation_id, &item_id);
                }
            }
            Event::TurnEnded { conversation_id } => {
                let open = self.open.contains_key(&conversation_id);
                let Some(conv) = self.world.conv_mut(&conversation_id) else {
                    return;
                };
                let worked = conv.end_turn(now_ms);
                conv.updated_ms = now_ms;
                conv.unread |= !open;
                if let Some(worked) = worked {
                    self.came(&conversation_id, &worked);
                }
                self.start_queued(&conversation_id, now_ms);
            }
            Event::QueueResumed { conversation_id } => {
                self.start_queued(&conversation_id, now_ms);
            }
            Event::Said { number, hits } => self.world.said.add(number, hits, true),
            Event::FileCame {
                conversation_id,
                file_id,
            } => {
                let backend = &mut self.backend;
                backend.file_came(&mut self.world, &conversation_id, &file_id);
            }
            Event::TaskEnded {
                conversation_id,
                task_id,
            } => {
                if let Some(conv) = self.world.conv_mut(&conversation_id) {
                    conv.tasks.retain(|task| task.id != task_id);
                }
            }
            Event::ConnectionChanged {
                conversation_id,
                request,
                receipt,
            } => {
                let item_id = receipt.as_ref().map(|_| self.world.mint("i"));
                if let Some(conv) = self.world.conv_mut(&conversation_id) {
                    conv.request = request;
                    if let (Some(item_id), Some(text)) = (&item_id, receipt) {
                        conv.push_item(item_id.clone(), now_ms, ItemBody::Receipt { text });
                    }
                    if conv.request.is_none() && conv.status.is_none() {
                        conv.set_status(now_ms, "Continuing");
                    }
                }
                if let Some(item_id) = item_id {
                    self.came(&conversation_id, &item_id);
                }
            }
        }
    }

    /// A row that comes now in an open conversation: see `Conversation::came`.
    fn came(&mut self, conversation_id: &str, item_id: &str) {
        if let Some(open) = self.open.get_mut(conversation_id) {
            open.came.push(item_id.to_string());
        }
    }

    /// The id for his bubble: the one it shows under already, else a new one.
    fn bubble_id(&mut self, shown: Option<String>) -> String {
        shown.unwrap_or_else(|| self.backend.bubble_id(&mut self.world))
    }

    /// His bubble and the status line. The caller tells the backend.
    fn begin_turn(
        &mut self,
        id: &str,
        said: Option<&Said>,
        bubble: Option<String>,
        now_ms: i64,
    ) -> String {
        let item_id = self.bubble_id(bubble);
        let Some(conv) = self.world.conv_mut(id) else {
            return item_id;
        };
        // `/compress` is a command from the start: never a bubble of his, not even for one frame.
        let compresses = said
            .is_some_and(|said| said.attached.files.is_empty() && slash::compresses(&said.text));
        if let Some(said) = said {
            let body = if compresses {
                slash::ran(&said.text, "")
            } else {
                said.body(false)
            };
            conv.push_item(item_id.clone(), now_ms, body);
        }
        conv.set_status(now_ms, "Starting");
        if let Some(doing) = conv.status.as_mut() {
            doing.compresses = compresses;
        }
        if said.is_some() {
            self.came(id, &item_id);
        }
        item_id
    }

    fn prompt(&mut self, id: &str, said: Said, bubble: Option<String>, now_ms: i64) {
        let item_id = self.begin_turn(id, Some(&said), bubble, now_ms);
        self.publish(now_ms);
        let conversation_id = id.to_string();
        self.command(
            Command::Prompt {
                conversation_id,
                item_id,
                text: said.text,
                voice_seconds: said.voice_seconds,
                attached: said.attached,
            },
            now_ms,
        );
    }

    /// The next queued message gets its turn, unless the queue is held or the turn is not free.
    fn start_queued(&mut self, id: &str, now_ms: i64) {
        let Some(conv) = self.world.conv_mut(id) else {
            return;
        };
        let busy = conv.status.is_some() || conv.request.is_some();
        if busy || conv.queue.held || conv.queue.messages.is_empty() {
            return;
        }
        let next = conv.queue.messages.remove(0);
        self.publish(now_ms);
        let said = match self.queued_extras.remove(&next.id) {
            Some(extra) => Said {
                text: if extra.only_files {
                    String::new()
                } else {
                    next.text
                },
                voice_seconds: extra.voice_seconds,
                attached: extra.attached,
            },
            None => Said::typed(next.text),
        };
        self.prompt(id, said, None, now_ms);
    }

    /// `shown` is the id that the message shows under in the queue already.
    fn enqueue(&mut self, id: &str, said: Said, shown: Option<String>, now_ms: i64) {
        let message_id = shown.unwrap_or_else(|| self.backend.queued_id(&mut self.world));
        let only_files = said.text.is_empty() && !said.attached.files.is_empty();
        let text = if only_files {
            files::names(&said.attached.files)
        } else {
            said.text.clone()
        };
        if said.voice_seconds.is_some() || !said.attached.files.is_empty() {
            let extra = Extra {
                voice_seconds: said.voice_seconds,
                attached: said.attached.clone(),
                only_files,
            };
            self.queued_extras.insert(message_id.clone(), extra);
        }
        if let Some(conv) = self.world.conv_mut(id) {
            conv.queue.messages.push(QueuedMessage {
                id: message_id.clone(),
                text,
            });
        }
        let conversation_id = id.to_string();
        self.command(
            Command::Queue {
                conversation_id,
                message_id,
                text: said.text,
                voice_seconds: said.voice_seconds,
                attached: said.attached,
            },
            now_ms,
        );
    }

    /// How a voice note for this conversation becomes text. It refuses first, so that a note that
    /// could not be sent is not transcribed.
    fn transcriber(&mut self, id: &str, voice: VoiceNote) -> Result<Transcriber, OrtziError> {
        let bot_id = self.reachable(id)?.bot_id.clone();
        self.backend.transcriber(&bot_id, voice)
    }

    /// The message of what he sends, if this conversation takes one now.
    fn taken(&mut self, id: &str, text: &str) -> Result<String, OrtziError> {
        let text = message(text)?;
        self.open_to_input(id)?;
        Ok(text)
    }

    fn open_to_input(&mut self, id: &str) -> Result<&Conv, OrtziError> {
        live(&mut self.world, id)?;
        let conv = self.world.conv(id).ok_or_else(|| not_found(id))?;
        self.backend.accepts(&self.world, conv)?;
        Ok(conv)
    }

    fn send(&mut self, id: &str, said: Said, now_ms: i64) -> Result<(), OrtziError> {
        self.open_to_input(id)?;
        self.put(id, said, None, now_ms)
    }

    /// Readies the files of a message. It refuses first, so that nothing is uploaded for a
    /// message that could not be sent.
    fn file_stager(&mut self, id: &str, files: Vec<Attachment>) -> Result<Stager, OrtziError> {
        let conv = self.open_to_input(id)?;
        if matches!(conv.request, Some(Request::Question { .. })) {
            return Err(refused(NO_FILE_ANSWER));
        }
        let bot_id = conv.bot_id.clone();
        files::check(&files)?;
        // Kept as he attached them, for a message that does not go.
        let originals = Arc::new(files.clone());
        let stage = self.backend.stager(&bot_id, files)?;
        Ok(Box::new(move |conversation_id| {
            let mut attached = stage(conversation_id)?;
            attached.originals = originals;
            Ok(attached)
        }))
    }

    /// Takes a typed message: at once, or behind the voice note that is before it, where it
    /// shows from now on.
    fn type_in(
        &mut self,
        id: &str,
        text: &str,
        queued: bool,
        now_ms: i64,
    ) -> Result<(), OrtziError> {
        let text = self.taken(id, text)?;
        self.world.moved_on(id);
        let line = Line::Conversation(id.to_string());
        if self.lines.contains_key(&line) {
            self.hold(line, id, text, queued, now_ms);
            return Ok(());
        }
        if queued {
            self.put_later(id, Said::typed(text), None, None, now_ms);
            return Ok(());
        }
        self.put(id, Said::typed(text), None, now_ms)
    }

    /// Shows a message that waits, and gives it its place in the line.
    fn hold(&mut self, line: Line, id: &str, text: String, queued: bool, now_ms: i64) {
        let message_id = if queued {
            self.backend.queued_id(&mut self.world)
        } else {
            self.backend.bubble_id(&mut self.world)
        };
        let Some(conv) = self.world.conv_mut(id) else {
            return;
        };
        if queued {
            conv.held_queued.push(QueuedMessage {
                id: message_id.clone(),
                text,
            });
        } else {
            conv.held.push(Item {
                id: message_id.clone(),
                time_ms: now_ms,
                body: ItemBody::User {
                    text,
                    steer: conv.status.is_some(),
                    voice_seconds: None,
                    files: Vec::new(),
                    not_sent: None,
                },
            });
        }
        let waiting = Waiting::Message {
            id: message_id,
            queued,
        };
        self.lines.entry(line).or_default().push_back(waiting);
    }

    /// The turn of a message that was held: it gets its effect, unless he took it out of the
    /// queue meanwhile.
    fn unhold(&mut self, id: &str, message_id: String, queued: bool, now_ms: i64) {
        let Some(conv) = self.world.conv_mut(id) else {
            return;
        };
        if queued {
            let held = conv.held_queued.iter().position(|m| m.id == message_id);
            if let Some(at) = held {
                let message = conv.held_queued.remove(at);
                let said = Said::typed(message.text);
                self.put_later(id, said, Some(message.id), None, now_ms);
            }
            return;
        }
        let held = conv.held.iter().position(|i| i.id == message_id);
        if let Some(at) = held
            && let ItemBody::User { text, .. } = conv.held.remove(at).body
        {
            // Refused only when he archived the conversation after sending it.
            let _ = self.put(id, Said::typed(text), Some(message_id), now_ms);
        }
    }

    /// Gives a message that was taken its effect. When the connection is gone by now, the
    /// backend says so on the message.
    fn put(
        &mut self,
        id: &str,
        said: Said,
        bubble: Option<String>,
        now_ms: i64,
    ) -> Result<(), OrtziError> {
        // A steer hands the bot bare text: a skill or a command is read only at the start of a
        // message.
        let command = self.world.starts_a_command(id, &said.text);
        // Held before its item is there, so that what shows it can ask at once.
        if live(&mut self.world, id).is_ok() {
            for picture in &said.attached.shown {
                self.world.held.put(picture.clone());
            }
        }
        let conv = live(&mut self.world, id)?;
        let has_files = !said.attached.files.is_empty();
        match &conv.request {
            Some(Request::Question { id: request_id, .. }) if !has_files => {
                let request_id = request_id.clone();
                self.answer_question(id, &request_id, &said.text, now_ms)
            }
            // The turn waits for him: the message waits for the turn.
            Some(_) => {
                self.enqueue(id, said, None, now_ms);
                Ok(())
            }
            None if self.backend.sends_to_queue(conv) => {
                self.enqueue(id, said, None, now_ms);
                Ok(())
            }
            // A steer is text only: files wait for the turn to end. The gateway drops what steers
            // a `/compress`.
            None if conv
                .status
                .as_ref()
                .is_some_and(|s| has_files || command || s.compresses) =>
            {
                self.enqueue(id, said, None, now_ms);
                Ok(())
            }
            None if conv.status.is_some() => {
                let conversation_id = id.to_string();
                let item_id = self.bubble_id(bubble);
                self.command(
                    Command::Steer {
                        conversation_id,
                        item_id,
                        text: said.text,
                        voice_seconds: said.voice_seconds,
                    },
                    now_ms,
                );
                Ok(())
            }
            None => {
                self.prompt(id, said, bubble, now_ms);
                Ok(())
            }
        }
    }

    /// Sends a message that did not go again, in the bubble it has, which goes to the end.
    fn retry(&mut self, id: &str, item_id: &str, now_ms: i64) -> Result<(), OrtziError> {
        self.open_to_input(id)?;
        let failed = self.take_failed(id, item_id)?;
        self.world.moved_on(id);
        for picture in &failed.unsent.attached.shown {
            self.world.held.put(picture.clone());
        }
        let message_id = failed.unsent.message_id;
        // Under its id only where it can go as the same message.
        let bubble = message_id.is_some().then(|| item_id.to_string());
        let said = Said {
            text: failed.unsent.text.unwrap_or(failed.text),
            voice_seconds: failed.voice_seconds,
            attached: failed.unsent.attached,
        };
        if failed.steer {
            return self.put(id, said, bubble, now_ms);
        }
        self.put_later(id, said, message_id, bubble, now_ms);
        Ok(())
    }

    /// Takes a message that did not go out of the conversation.
    fn take_failed(&mut self, id: &str, item_id: &str) -> Result<Failed, OrtziError> {
        let conv = live(&mut self.world, id)?;
        let found = conv.items.iter().find_map(|item| match &item.body {
            ItemBody::User {
                text,
                steer,
                voice_seconds,
                not_sent: Some(_),
                ..
            } if item.id == item_id => Some((text.clone(), *steer, *voice_seconds)),
            _ => None,
        });
        let (text, steer, voice_seconds) = found.ok_or_else(|| not_found(item_id))?;
        let unsent = self
            .backend
            .take_unsent(&mut self.world, id, item_id)
            .ok_or_else(|| not_found(item_id))?;
        live(&mut self.world, id)?
            .items
            .retain(|item| item.id != item_id);
        Ok(Failed {
            text,
            steer,
            voice_seconds,
            unsent,
        })
    }

    /// A message for after this turn: it waits when something runs, else it is sent. `shown` is
    /// its id in the queue, `bubble` the one of its bubble, where it has them already.
    fn put_later(
        &mut self,
        id: &str,
        said: Said,
        shown: Option<String>,
        bubble: Option<String>,
        now_ms: i64,
    ) {
        let Some(conv) = self.world.conv(id) else {
            return;
        };
        let waits = conv.status.is_some()
            || conv.request.is_some()
            || conv.queue.held
            || self.backend.sends_to_queue(conv);
        if waits {
            self.enqueue(id, said, shown, now_ms);
        } else {
            self.prompt(id, said, bubble, now_ms);
        }
    }

    /// Takes the last place in a line.
    fn line_up(&mut self, line: Line) -> u64 {
        self.calls += 1;
        let call = Waiting::Call(self.calls);
        self.lines.entry(line).or_default().push_back(call);
        self.calls
    }

    /// The line at whose front this call is, once it is at one.
    fn turn_of(&self, call: u64) -> Option<Line> {
        let at_front = |line: &VecDeque<Waiting>| matches!(line.front(), Some(Waiting::Call(front)) if *front == call);
        let found = self.lines.iter().find(|(_, waiting)| at_front(waiting));
        found.map(|(line, _)| line.clone())
    }

    /// Gives up the place of a call and gives the messages that are now at the front their
    /// effect.
    fn leave(&mut self, call: u64, now_ms: i64) {
        let its_own = |waiting: &Waiting| matches!(waiting, Waiting::Call(c) if *c == call);
        let found = self.lines.iter_mut().find(|(_, w)| w.iter().any(its_own));
        let Some((line, waiting)) = found else {
            return;
        };
        let line = line.clone();
        waiting.retain(|w| !its_own(w));
        while let Some(waiting) = self.lines.get_mut(&line)
            && matches!(waiting.front(), Some(Waiting::Message { .. }))
            && let Some(Waiting::Message {
                id: message_id,
                queued,
            }) = waiting.pop_front()
            && let Line::Conversation(id) = &line
        {
            self.publish(now_ms);
            self.unhold(id, message_id, queued, now_ms);
        }
        if self.lines.get(&line).is_some_and(VecDeque::is_empty) {
            self.lines.remove(&line);
        }
    }

    /// What waits for a new session waits for its conversation from now on.
    fn drafted(&mut self, place: PlaceRef, id: &str) {
        if let Some(mut waiting) = self.lines.remove(&Line::Draft(place)) {
            let line = Line::Conversation(id.to_string());
            self.lines.entry(line).or_default().append(&mut waiting);
        }
    }

    /// Takes the open request, when it is one that `receipt` has words for, and leaves them as
    /// the receipt. The turn goes on.
    fn settle(
        &mut self,
        id: &str,
        request_id: &str,
        receipt: impl FnOnce(&Request) -> Option<String>,
        now_ms: i64,
    ) -> Result<(), OrtziError> {
        let item_id = self.world.mint("i");
        let conv = live(&mut self.world, id)?;
        let open = conv.request.as_ref().filter(|r| r.id() == request_id);
        let Some(receipt) = open.and_then(receipt) else {
            return Err(not_found(request_id));
        };
        conv.request = None;
        conv.push_item(item_id.clone(), now_ms, ItemBody::Receipt { text: receipt });
        self.came(id, &item_id);
        self.begin_turn(id, None, None, now_ms);
        self.publish(now_ms);
        Ok(())
    }

    fn answer_question(
        &mut self,
        id: &str,
        request_id: &str,
        answer: &str,
        now_ms: i64,
    ) -> Result<(), OrtziError> {
        let answer = message(answer)?;
        self.answer_with(id, request_id, &answer, answer.clone(), now_ms)
    }

    /// Answers a question. `shown` is the answer in his words, and `answer` as the gateway takes
    /// it.
    fn answer_with(
        &mut self,
        id: &str,
        request_id: &str,
        shown: &str,
        answer: String,
        now_ms: i64,
    ) -> Result<(), OrtziError> {
        let receipt = |request: &Request| match request {
            Request::Question { .. } => Some(format!("Answered: {shown}")),
            _ => None,
        };
        self.settle(id, request_id, receipt, now_ms)?;
        self.command(
            Command::AnswerQuestion {
                conversation_id: id.to_string(),
                request_id: request_id.to_string(),
                answer,
            },
            now_ms,
        );
        Ok(())
    }

    /// Sends what a masked field took, or nothing when he skips it. Neither the receipt nor an
    /// error says what it was.
    fn answer_secret(
        &mut self,
        conversation_id: String,
        request_id: String,
        value: Secret,
        receipt: impl FnOnce(&Request) -> Option<&'static str>,
        now_ms: i64,
    ) -> Result<(), OrtziError> {
        let receipt = |request: &Request| receipt(request).map(str::to_string);
        self.settle(&conversation_id, &request_id, receipt, now_ms)?;
        self.command(
            Command::AnswerSecret {
                conversation_id,
                request_id,
                value,
            },
            now_ms,
        );
        Ok(())
    }

    /// The snapshot goes out when the items are there, which may be now.
    fn open(&mut self, id: &str) -> Result<(), OrtziError> {
        let conv = self.world.conv(id).ok_or_else(|| not_found(id))?;
        let open = match self.open.remove(id) {
            Some(open) => Open {
                shadow: None,
                came: Vec::new(),
                ..open
            },
            None => Open {
                shadow: None,
                keep_unread: false,
                mark_first_new: conv.unread,
                came: Vec::new(),
            },
        };
        self.open.insert(id.to_string(), open);
        Ok(())
    }

    /// Turns the difference between the state and what the listener has into pushes.
    fn publish(&mut self, now_ms: i64) {
        for (conversation_id, item_id) in std::mem::take(&mut self.world.came) {
            self.came(&conversation_id, &item_id);
        }
        // A fold goes with its card: one that has the same id later is open.
        let World { folded, convs, .. } = &mut self.world;
        folded.retain(|id, card| {
            let conv = convs.iter().find(|c| c.id == *id);
            conv.and_then(|c| c.request.as_ref())
                .is_some_and(|request| request.id() == card)
        });
        for (id, open) in &mut self.open {
            let Some(conv) = self.world.conv(id) else {
                continue;
            };
            if !conv.loaded {
                continue;
            }
            let (started, pushed) = (Instant::now(), self.pushes.len());
            let came = &open.came;
            let changes = open.shadow.as_mut().map(|shadow| {
                let mut changes = Vec::new();
                // Before the rows that it names, so that they come in moving.
                if shadow.came != *came {
                    shadow.came.clone_from(came);
                    changes.push(Change::CameChanged { came: came.clone() });
                }
                let rest = patch::changes(shadow, &self.world, conv)?;
                changes.extend(rest);
                Some(changes)
            });
            let mut revision = conv.revision;
            match changes {
                Some(Some(changes)) => {
                    for change in changes {
                        revision += 1;
                        self.pushes.push(Push::Patch(ConversationPatch {
                            conversation_id: id.clone(),
                            revision,
                            change,
                        }));
                    }
                    if let Some(shadow) = &mut open.shadow {
                        shadow.revision = revision;
                    }
                    if let Some(conv) = self.world.conv_mut(id) {
                        conv.revision = revision;
                    }
                }
                // No snapshot yet, or one that patches cannot bring up to date.
                snapshot => {
                    let first_new = open.mark_first_new.then(|| first_new(conv));
                    let outdated = snapshot.is_some();
                    if let Some(conv) = self.world.conv_mut(id) {
                        if let Some(first_new) = first_new {
                            conv.first_new_item_id = first_new;
                            open.mark_first_new = false;
                        }
                        conv.revision += u64::from(outdated);
                    }
                    if let Some(conv) = self.world.conv(id) {
                        let mut shadow = project::conversation(&self.world, conv);
                        shadow.came.clone_from(&open.came);
                        self.pushes.push(Push::Conversation(shadow.clone()));
                        open.shadow = Some(shadow);
                    }
                }
            }
            if self.pushes.len() > pushed {
                log::debug!(
                    "conversation pushed: {} items, {} pushes built in {} us",
                    open.shadow.as_ref().map_or(0, |shadow| shadow.items.len()),
                    self.pushes.len() - pushed,
                    started.elapsed().as_micros(),
                );
            }
        }
        self.publish_said();
        let mut roster = project::roster(&self.world, now_ms);
        roster.revision = self.roster.revision;
        // A draft is not pushed: a roster tells a shell to ask for it again.
        if self.world.prefs != self.prefs {
            self.prefs = self.world.prefs.clone();
            self.pushes
                .push(Push::ModelPrefsChanged(self.prefs.clone()));
        }
        let listed = self.world.models_listed != self.models_listed;
        if roster != self.roster || listed {
            self.models_listed = self.world.models_listed;
            roster.revision += 1;
            self.roster = roster.clone();
            self.pushes.push(Push::Roster(roster));
        }
    }

    /// Applies everything that is due, each at its own time.
    fn run_due(&mut self, now_ms: i64) {
        while let Some(due_ms) = self.backend.next_due_ms().filter(|due| *due <= now_ms) {
            let events = self.backend.take_due(due_ms);
            self.apply(events, due_ms);
        }
    }
}

impl OrtziCore {
    pub(crate) fn start(
        listener: Arc<dyn CoreListener>,
        clock: Arc<dyn Clock>,
        mut backend: Box<dyn Backend>,
    ) -> Arc<Self> {
        let now_ms = clock.now_ms();
        let push = PushController::new(backend.is_fixture(), clock.clone(), backend.push_auth());
        let world = backend.load(now_ms);
        let roster = project::roster(&world, now_ms);
        let prefs = world.prefs.clone();
        let core = Arc::new(Self {
            inner: Mutex::new(Inner {
                world,
                backend,
                open: BTreeMap::new(),
                roster,
                models_listed: 0,
                prefs,
                created: 0,
                queued_extras: HashMap::new(),
                lines: HashMap::new(),
                calls: 0,
                said: find::nothing_said(),
                seek: None,
                getting: Vec::new(),
                notices: MacNotices::new(clock.clone()),
                pushes: Vec::new(),
                widget_sent: HashMap::new(),
            }),
            turn: Condvar::new(),
            outbox: Mutex::default(),
            listener,
            clock,
            push,
        });
        let weak = Arc::downgrade(&core);
        core.push.set_on_change(Arc::new(move || {
            if let Some(core) = weak.upgrade() {
                core.tick();
            }
        }));
        core
    }

    /// The fixture backend on a clock that a test moves. Call `tick` after moving it.
    pub fn with_manual_clock(
        listener: Arc<dyn CoreListener>,
        clock: Arc<ManualClock>,
    ) -> Arc<Self> {
        Self::start(listener, clock, Box::<FixtureBackend>::default())
    }

    /// A gateway backend with test-controlled intervals and clock. Not part of the shell API.
    #[doc(hidden)]
    pub fn gateway_with_timing(
        listener: Arc<dyn CoreListener>,
        clock: Arc<dyn Clock>,
        url: String,
        token: String,
        folder: Option<String>,
        timing: crate::GatewayTiming,
    ) -> Result<Arc<Self>, OrtziError> {
        crate::gateway::start_with_timing(listener, clock, &url, &token, folder, timing)
    }

    /// Password-authenticated gateway backend with test-controlled intervals.
    #[doc(hidden)]
    pub fn gateway_with_password_and_timing(
        listener: Arc<dyn CoreListener>,
        url: String,
        username: String,
        password: String,
        folder: Option<String>,
        timing: crate::GatewayTiming,
    ) -> Result<Arc<Self>, OrtziError> {
        crate::gateway::start_with_password_and_timing(
            listener, &url, &username, &password, folder, timing,
        )
    }

    /// For a shell whose process ends without dropping the core. Waits, a few seconds at most,
    /// until what he wrote has had its answer from the gateway, and writes what the next start
    /// shows. Not to be called from the listener, which is called where the writes are made.
    pub fn finish(&self) {
        let finishing = lock(&self.inner).backend.finishing();
        if let Some(wait) = finishing {
            wait();
        }
        self.keep();
    }

    /// Writes what the next start shows, if there is anything new to keep.
    pub(crate) fn keep(&self) {
        let keeping = {
            let mut inner = lock(&self.inner);
            let Inner { world, backend, .. } = &mut *inner;
            backend.keeping(world)
        };
        // A file is written without the lock held.
        if let Some(keep) = keeping {
            keep();
        }
    }

    /// Applies what has become due.
    pub fn tick(&self) {
        self.run(|_, _| ());
    }

    /// For a backend: the time as the core has it.
    pub(crate) fn now_ms(&self) -> i64 {
        self.clock.now_ms()
    }

    /// For a backend: changes the state, then publishes like an intent does. The function it
    /// gets says whether a conversation is open.
    pub(crate) fn update<T>(
        &self,
        change: impl FnOnce(&mut World, &dyn Fn(&str) -> bool, i64) -> T,
    ) -> T {
        self.run(|inner, now_ms| {
            let Inner { world, open, .. } = inner;
            change(world, &|id| open.contains_key(id), now_ms)
        })
    }

    /// Blocks until the whole roster of the gateway is there, or until the gateway cannot give it.
    /// A gateway that is starting is waited for. For a terminal or a test: a shell reads
    /// `Roster.connection` and listens, and draws the first roster of a start before it is whole.
    pub fn wait_online(&self, timeout: Duration) -> Result<(), OrtziError> {
        let deadline = Instant::now() + timeout;
        loop {
            let Some(connection) = self.roster().connection else {
                return Ok(());
            };
            let partial = self.run(|inner, _| inner.world.partial_roster);
            if connection.state == ConnectionState::Online && !partial {
                return Ok(());
            }
            let failed = connection.state == ConnectionState::Offline;
            if failed || Instant::now() >= deadline {
                let reason = connection.message.unwrap_or_else(|| NO_ANSWER.to_string());
                return Err(refused(reason));
            }
            thread::sleep(TICK);
        }
    }

    /// Blocks until the items of a conversation are there. For a terminal or a test: a shell
    /// opens the conversation and waits for the snapshot.
    pub fn wait_loaded(&self, conversation_id: &str, timeout: Duration) -> Result<(), OrtziError> {
        let deadline = Instant::now() + timeout;
        let mut asked = false;
        loop {
            let loaded = self.run(|inner, now_ms| {
                let conv = inner
                    .world
                    .conv(conversation_id)
                    .ok_or_else(|| not_found(conversation_id))?;
                // All that an opened conversation holds, and not only its newest page.
                let loaded = conv.loaded && !conv.partial;
                if !loaded && !asked {
                    let conversation_id = conversation_id.to_string();
                    inner.command(Command::Load { conversation_id }, now_ms);
                }
                Ok::<_, OrtziError>(loaded)
            })?;
            if loaded {
                return Ok(());
            }
            asked = true;
            if Instant::now() >= deadline {
                return Err(refused(NO_ANSWER));
            }
            thread::sleep(TICK);
        }
    }

    /// Runs one intent against the state, then delivers what it changed.
    fn run<T>(&self, intent: impl FnOnce(&mut Inner, i64) -> T) -> T {
        let result = {
            let mut inner = lock(&self.inner);
            let now_ms = self.clock.now_ms();
            inner.run_due(now_ms);
            let result = intent(&mut inner, now_ms);
            inner.go_on_seeking(now_ms);
            inner.publish(now_ms);
            let snap = self.push.snapshot(now_ms);
            let Inner {
                world,
                notices,
                pushes,
                ..
            } = &mut *inner;
            let emitted = notices.sync(world, &snap);
            pushes.extend(emitted.into_iter().map(Push::Notice));
            // Queued under the state lock, so pushes keep the order of the changes.
            lock(&self.outbox).queue.extend(pushes.drain(..));
            result
        };
        self.deliver();
        result
    }

    /// Waits until every call before this one in its line is over.
    fn wait_turn(&self, call: u64) -> Line {
        let mut inner = lock(&self.inner);
        loop {
            if let Some(line) = inner.turn_of(call) {
                return line;
            }
            inner = self
                .turn
                .wait(inner)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// One thread at a time delivers, without a lock held while the listener runs.
    fn deliver(&self) {
        struct Done<'a>(&'a Mutex<Outbox>);
        impl Drop for Done<'_> {
            fn drop(&mut self) {
                lock(self.0).delivering = false;
            }
        }
        loop {
            let push = {
                let mut outbox = lock(&self.outbox);
                if outbox.delivering {
                    return;
                }
                let Some(push) = outbox.queue.pop_front() else {
                    return;
                };
                outbox.delivering = true;
                push
            };
            let _done = Done(&self.outbox);
            match push {
                Push::Roster(roster) => self.listener.roster_changed(roster),
                Push::Conversation(c) => self.listener.conversation_opened(c),
                Push::Patch(patch) => self.listener.conversation_changed(patch),
                Push::ModelPrefsChanged(prefs) => self.listener.model_prefs_changed(prefs),
                Push::MessagesFound(found) => self.listener.messages_found(found),
                Push::Notice(notice) => self.listener.notice_changed(notice),
            }
        }
    }

    fn set_unread(&self, id: String, unread: bool) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let conv = live(&mut inner.world, &id)?;
            conv.unread = unread;
            // He is the judge now, not what was kept.
            conv.unsaid = false;
            conv.seen_ms = (!unread).then(|| newest_ms(conv));
            if let Some(open) = inner.open.get_mut(&id) {
                open.keep_unread = unread;
            }
            inner.command(
                Command::SetUnread {
                    conversation_id: id.clone(),
                    unread,
                },
                now_ms,
            );
            Ok(())
        })
    }
}

#[uniffi::export]
impl OrtziCore {
    /// The fixture backend in real time.
    #[uniffi::constructor]
    pub fn fixture(listener: Arc<dyn CoreListener>) -> Arc<Self> {
        let core = Self::start(
            listener,
            Arc::new(SystemClock),
            Box::<FixtureBackend>::default(),
        );
        let weak = Arc::downgrade(&core);
        thread::spawn(move || {
            while let Some(core) = weak.upgrade() {
                core.tick();
                drop(core);
                thread::sleep(TICK);
            }
        });
        core
    }

    /// A Hermes gateway at `url` (`http` or `https`), signed in with its session token. It
    /// returns at once: `Roster.connection` says how far it is.
    ///
    /// `folder` is a private folder of the app. The core keeps the last roster there, and the
    /// next start shows it at once. Without one nothing is kept.
    #[uniffi::constructor(default(folder = None))]
    pub fn gateway(
        listener: Arc<dyn CoreListener>,
        url: String,
        token: String,
        folder: Option<String>,
    ) -> Result<Arc<Self>, OrtziError> {
        crate::gateway::start(listener, &url, &token, folder)
    }

    /// The same, signed in with a username and a password. The core keeps what the gateway
    /// gives for them in memory only, and signs in again when that is refused.
    #[uniffi::constructor(default(folder = None))]
    pub fn gateway_with_password(
        listener: Arc<dyn CoreListener>,
        url: String,
        username: String,
        password: String,
        folder: Option<String>,
    ) -> Result<Arc<Self>, OrtziError> {
        crate::gateway::start_with_password(listener, &url, &username, &password, folder)
    }

    /// Deletes what was kept for the next start, and keeps nothing from now on. Call it when he
    /// disconnects.
    pub fn forget_roster(&self) {
        self.run(|inner, _| inner.backend.forget());
    }

    // ---- push daemon, presence, notifications settings

    /// Configures the push daemon address, device id (UUID), and app role (`Phone` or `Mac`).
    /// Pass `None` or an empty `daemon_url` to disable daemon calls.
    pub fn configure_push(&self, daemon_url: Option<String>, device_id: String, app: PushApp) {
        self.push.configure(daemon_url, device_id, app);
        if app == PushApp::Mac {
            self.tick();
        }
    }

    /// Calls `GET /v1/status` on `daemon_url` with the gateway bearer. Waits on network I/O.
    pub fn push_status(&self, daemon_url: String) -> Result<PushStatus, OrtziError> {
        self.push.status(daemon_url)
    }

    /// Registers or updates this device at `PUT /v1/devices/<device_id>`. Waits on network I/O.
    pub fn register_push_device(
        &self,
        daemon_url: String,
        device_id: String,
        endpoint: String,
        p256dh: String,
        auth: String,
        name: String,
    ) -> Result<(), OrtziError> {
        self.push
            .register_device(daemon_url, device_id, endpoint, p256dh, auth, name)
    }

    /// Deletes this device at `DELETE /v1/devices/<device_id>`. Waits on network I/O.
    pub fn unregister_push_device(
        &self,
        daemon_url: String,
        device_id: String,
    ) -> Result<(), OrtziError> {
        self.push.unregister_device(daemon_url, device_id)
    }

    /// Reports whether the app is currently in front (foreground with screen on / focused window).
    pub fn report_front(&self, in_front: bool) {
        self.push.report_front(in_front);
        if self.push.is_mac() {
            self.tick();
        }
    }

    /// Reports that the user gave input (touch, key, click). Keeps the device active for 3 minutes.
    pub fn report_input(&self) {
        self.push.report_input();
        if self.push.is_mac() {
            self.tick();
        }
    }

    /// Reports which conversation is currently on screen, or `None` when none is.
    pub fn report_open(&self, conversation_id: Option<String>) {
        self.push.report_open(conversation_id);
        if self.push.is_mac() {
            self.tick();
        }
    }

    /// Whether another device was reported active by the push daemon's latest presence response.
    pub fn others_active(&self) -> bool {
        self.push.others_active()
    }

    /// Current Notifications view model: roster bots joined with cached daemon settings.
    pub fn push_settings(&self) -> PushSettingsView {
        let bots = lock(&self.inner).roster.bots.clone();
        self.push.settings_view(&bots)
    }

    /// Fetches `GET /v1/settings` from the configured daemon and returns the updated view model.
    /// Waits on network I/O.
    pub fn refresh_push_settings(&self) -> PushSettingsView {
        let bots = lock(&self.inner).roster.bots.clone();
        let view = self.push.refresh_settings(&bots);
        if self.push.is_mac() {
            self.tick();
        }
        view
    }

    /// Sends `PATCH /v1/settings/bots/<bot_id>` for one switch. On failure, keeps the old value
    /// and sets `error` on that bot's row. Waits on network I/O.
    pub fn set_bot_push_setting(
        &self,
        bot_id: String,
        switch: PushSwitch,
        enabled: bool,
    ) -> PushSettingsView {
        let bots = lock(&self.inner).roster.bots.clone();
        let view = self.push.set_bot_setting(&bots, &bot_id, switch, enabled);
        if self.push.is_mac() {
            self.tick();
        }
        view
    }

    // ---- queries

    pub fn roster(&self) -> Roster {
        self.run(|inner, _| inner.roster.clone())
    }

    /// The content of a picture that a view model names by its id. Only the handle on the picture
    /// is taken under the lock, and it is copied outside. Call it from a thread that can wait:
    /// what is not held any more is read from the gateway again.
    pub fn picture(&self, id: String) -> Result<PictureContent, OrtziError> {
        let mut inner = lock(&self.inner);
        let mut picture = inner.world.picture(&id);
        if picture.is_none() {
            let reader = inner.backend.picture_reader(&id);
            drop(inner);
            picture = reader.and_then(|read| read());
            if let Some(picture) = &picture {
                lock(&self.inner).world.held.put(picture.clone());
            }
        } else {
            drop(inner);
        }
        let picture = picture.ok_or_else(|| not_found(&id))?;
        Ok(PictureContent {
            mime_type: picture.mime_type.to_string(),
            bytes: picture.bytes.clone(),
        })
    }

    /// The conversation as it is now. It does not open it.
    pub fn conversation(&self, conversation_id: String) -> Result<Conversation, OrtziError> {
        self.run(|inner, now_ms| {
            let conv = inner
                .world
                .conv(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            let mut snapshot = project::conversation(&inner.world, conv);
            if let Some(open) = inner.open.get(&conversation_id) {
                snapshot.came.clone_from(&open.came);
            }
            if !conv.loaded {
                let conversation_id = conversation_id.clone();
                inner.command(Command::Load { conversation_id }, now_ms);
            }
            Ok(snapshot)
        })
    }

    /// What the finder shows. `commands` are those of the shell, to be ranked by the same rule.
    #[uniffi::method(name = "search", default(commands = []))]
    pub fn search_with_commands(
        &self,
        query: String,
        commands: Vec<SearchCommand>,
    ) -> SearchResults {
        self.run(|inner, _| {
            let read_on_leaving =
                |conv: &Conv| inner.open.get(&conv.id).is_some_and(|o| o.reads(conv));
            project::search(&inner.world, &query, &commands, read_on_leaving)
        })
    }

    pub fn places(&self, query: String) -> Places {
        self.run(|inner, _| project::places(&inner.world, &query))
    }

    /// What the composer lists for a "/": the skills of the session `conversation_id`, or of the
    /// bot `bot_id` for a draft. Call it for each text that starts with "/".
    #[uniffi::method(default(conversation_id = None, bot_id = None))]
    pub fn slash(
        &self,
        text: String,
        conversation_id: Option<String>,
        bot_id: Option<String>,
    ) -> SlashList {
        self.run(|inner, now_ms| {
            let scope = conversation_id
                .map(Scope::Conversation)
                .or(bot_id.map(Scope::Bot));
            // A shell sends without the space around: the rows read the text as it is, the queue
            // rule as it goes out.
            let Some(scope) = scope.filter(|_| slash::starts_one(text.trim_start())) else {
                return SlashList::default();
            };
            let scope_to_read = scope.clone();
            inner.command(
                Command::ReadCatalog {
                    scope: scope_to_read,
                },
                now_ms,
            );
            match inner.world.catalogs.get(&scope) {
                Some(catalog) => catalog.list(&text),
                None => SlashList {
                    loading: slash::has_list(&text),
                    ..SlashList::default()
                },
            }
        })
    }

    /// What the model picker shows: the models of the bot of `conversation_id`, or of `bot_id`
    /// for a draft. With neither, those of every bot. `in_use` is the model that a draft holds:
    /// the short list has it, as it has the model of a conversation.
    #[uniffi::method(default(bot_id = None, conversation_id = None, all = false, in_use = None))]
    pub fn models(
        &self,
        query: String,
        bot_id: Option<String>,
        conversation_id: Option<String>,
        all: bool,
        in_use: Option<String>,
    ) -> ModelList {
        self.run(|inner, _| {
            let (bot, conversation) = (bot_id.as_deref(), conversation_id.as_deref());
            // A conversation says which model it runs; a draft is only known to the shell.
            let conv = conversation.and_then(|id| inner.world.conv(id));
            let in_use = conv
                .map(|c| c.model_id.clone())
                .or(in_use)
                .filter(|id| !id.is_empty());
            inner.world.listed_in_use = in_use.clone();
            project::models(
                &inner.world,
                &query,
                bot,
                conversation,
                all,
                in_use.as_deref(),
            )
        })
    }

    /// What the device stored of his models, given at start. With nothing stored it changes
    /// nothing.
    pub fn set_model_prefs(&self, prefs: ModelPrefs) -> Result<(), OrtziError> {
        self.run(|inner, _| {
            if prefs != ModelPrefs::default() {
                inner.world.prefs = prefs;
            }
            Ok(())
        })
    }

    /// Puts a model on the list that he keeps, or takes it off.
    pub fn keep_model(&self, model_id: String, kept: bool) -> Result<(), OrtziError> {
        self.run(|inner, _| {
            let world = &mut inner.world;
            if world.model(&model_id).is_none() {
                return Err(not_found(&model_id));
            }
            let mut held = world.kept_models();
            held.extend(world.listed_in_use.as_deref());
            let listed = world.models.iter().map(|m| &m.id);
            let mut list: Vec<String> = match &world.prefs.kept {
                Some(own) => own.clone(),
                None => listed
                    .filter(|id| held.contains(id.as_str()))
                    .cloned()
                    .collect(),
            };
            list.retain(|id| *id != model_id);
            if kept {
                list.push(model_id);
            }
            world.prefs.kept = Some(list);
            Ok(())
        })
    }

    /// How approvals are set in one chat: by the row of its selector that he picked. In a bot
    /// chat that is the mode of the bot.
    pub fn set_approval(
        &self,
        conversation_id: String,
        approval: Approval,
    ) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            inner.reachable(&conversation_id)?;
            let world = &inner.world;
            let conv = world
                .conv(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            let (kind, bot_id) = (conv.kind, conv.bot_id.clone());
            let offered = project::composer(world, conv)
                .approvals
                .is_some_and(|shown| {
                    shown
                        .rows
                        .iter()
                        .any(|row| row.choice == approval && !row.disabled)
                });
            if !offered {
                return Err(refused("That approval setting cannot be picked here"));
            }
            let unasked = world.unasked.get(&conversation_id) == Some(&true);
            let (mode, switch) = match kind {
                // Under a bot that is off the only row that can be picked is in use already.
                ConversationKind::Session if world.bot_is_off(&bot_id) => (None, None),
                ConversationKind::Session => {
                    let on = approval == Approval::Off;
                    (None, (on != unasked).then_some(on))
                }
                // A switch of its own that is on would keep the pick from showing.
                ConversationKind::BotChat => (
                    (world.approval_modes.get(&bot_id) != Some(&approval)).then_some(approval),
                    unasked.then_some(false),
                ),
            };
            if mode.is_none() && switch.is_none() {
                return Ok(());
            }
            inner.world.moved_on(&conversation_id);
            if let Some(mode) = mode {
                inner.world.approval_modes.insert(bot_id, mode);
                inner.world.models_listed += 1;
            }
            if let Some(on) = switch {
                inner.world.unasked.insert(conversation_id.clone(), on);
            }
            inner.publish(now_ms);
            let command = Command::SetApproval {
                conversation_id,
                mode,
                switch,
            };
            inner.command(command, now_ms);
            Ok(())
        })
    }

    /// The empty screen of a new session in a place.
    pub fn draft(&self, place: PlaceRef) -> Result<Draft, OrtziError> {
        self.run(|inner, now_ms| {
            // Another device may have changed the bot's mode: a roster tells of a new one.
            let bot_id = place.bot_id.clone();
            inner.command(Command::ReadApprovalMode { bot_id }, now_ms);
            let world = &inner.world;
            let found = project::place(world, &place).ok_or_else(|| not_found(&place.bot_id))?;
            let model_id = world.default_model(&place.bot_id);
            let model_name = world
                .model(model_id)
                .map(|m| m.name.clone())
                .unwrap_or_default();
            Ok(Draft {
                place: found,
                composer: Composer {
                    model_id: model_id.to_string(),
                    model_name,
                    effort: world.start_effort(model_id).unwrap_or(Effort::High),
                    turn_running: false,
                    waits: false,
                    refused: None,
                    confirm: None,
                    fallback: None,
                    provider: project::serving(world, model_id, None),
                    // A new session starts with its own switch off, as its bot is set.
                    approvals: project::approvals(
                        world,
                        &place.bot_id,
                        ConversationKind::Session,
                        false,
                    ),
                },
            })
        })
    }

    // ---- intents

    /// The listener gets a snapshot, then patches. Opening again sends a new snapshot.
    pub fn open_conversation(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            inner.open(&conversation_id)?;
            // Before the snapshot goes out, which `run` does: a load forgets what it reads again.
            inner.command(Command::Load { conversation_id }, now_ms);
            Ok(())
        })
    }

    /// Makes sure of the connection, now. Call it when he comes back to the app and when the
    /// network has changed. It returns at once and may be called often.
    pub fn wake(&self) {
        self.run(|inner, now_ms| inner.command(Command::Wake, now_ms));
    }

    /// He pressed "Retry" on an offline connection: tries at once. Until the gateway answers, 3 s
    /// at most, the connection is `returning` with `retry` set to `trying`, and what he does
    /// waits as after a loss. It returns at once.
    pub fn retry_connection(&self) {
        self.run(|inner, now_ms| inner.command(Command::RetryConnection, now_ms));
    }

    /// Call it when the app is no longer in front of him: on a phone in the background, on a Mac
    /// with its window hidden. Then nothing is asked of the gateway that he did not ask for, and
    /// a lost connection is not made again. The events of the open conversations still apply.
    pub fn pause(&self) {
        self.run(|inner, now_ms| inner.command(Command::Pause, now_ms));
    }

    /// Call it when the app is in front of him again. It does what `wake` does and reads the
    /// roster once. It returns at once.
    pub fn resume(&self) {
        self.run(|inner, now_ms| inner.command(Command::Resume, now_ms));
    }

    /// Asks for a fresh reading of the quota: call it when he opens the tally. It returns at once,
    /// and what is new comes with a roster. The gateway is asked every two minutes at most.
    pub fn refresh_quota(&self) {
        self.run(|inner, now_ms| inner.command(Command::RefreshQuota, now_ms));
    }

    /// Adds the messages before the first one that shows, if there are any: call it when he
    /// scrolls near the top. They come as a new snapshot of the conversation.
    pub fn load_older(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            inner
                .world
                .conv(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            inner.command(Command::LoadOlder { conversation_id }, now_ms);
            Ok(())
        })
    }

    /// Stops the patches. What he has seen is read.
    pub fn close_conversation(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let Some(open) = inner.open.remove(&conversation_id) else {
                return Ok(());
            };
            let conv = inner
                .world
                .conv_mut(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            conv.first_new_item_id = None;
            // Told each time, not only when it was unread: the gateway's mark is what another
            // device, and the next start, go by.
            if open.reads(conv) {
                conv.unread = false;
                conv.seen_ms = Some(newest_ms(conv));
                inner.command(
                    Command::SetUnread {
                        conversation_id,
                        unread: false,
                    },
                    now_ms,
                );
            }
            Ok(())
        })
    }

    /// A message when idle, a steer while a turn runs, the answer to an open question. With a
    /// voice note, `text` is ignored and the transcript is the message: the call then waits for
    /// the gateway, at most 30 seconds.
    ///
    /// With attached files, `text` may be empty, and the call waits until the gateway has them.
    /// `refused` means that nothing was sent.
    #[uniffi::method(name = "send", default(voice = None, attachments = []))]
    pub fn send_with_files(
        &self,
        conversation_id: String,
        text: String,
        voice: Option<VoiceNote>,
        attachments: Vec<Attachment>,
    ) -> Result<(), OrtziError> {
        if voice.is_none() && attachments.is_empty() {
            return self.run(|inner, now_ms| inner.type_in(&conversation_id, &text, false, now_ms));
        }
        self.begin_send(conversation_id, text, voice, attachments)?(self)
    }

    /// A message for after this turn. When nothing runs it is sent at once.
    pub fn queue(&self, conversation_id: String, text: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| inner.type_in(&conversation_id, &text, true, now_ms))
    }

    /// Sends a message that did not go again. A queued one is queued again, and a steer goes as
    /// a send would go now.
    pub fn retry(&self, conversation_id: String, item_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| inner.retry(&conversation_id, &item_id, now_ms))
    }

    /// Throws a message that did not go away.
    pub fn discard(&self, conversation_id: String, item_id: String) -> Result<(), OrtziError> {
        self.run(|inner, _| inner.take_failed(&conversation_id, &item_id).map(drop))
    }

    /// Takes a message that did not go back into the composer, which has `files_in_composer`
    /// files already. `refused` when the files of both are too many; the message then stays.
    pub fn take_back(
        &self,
        conversation_id: String,
        item_id: String,
        files_in_composer: u32,
    ) -> Result<TakenBack, OrtziError> {
        self.run(|inner, _| {
            let conv = live(&mut inner.world, &conversation_id)?;
            let its = |item: &&Item| item.id == item_id;
            if let Some(ItemBody::User { files, .. }) = conv.items.iter().find(its).map(|i| &i.body)
            {
                files::fit(files_in_composer as usize + files.len())?;
            }
            let failed = inner.take_failed(&conversation_id, &item_id)?;
            Ok(TakenBack {
                text: failed.unsent.text.unwrap_or(failed.text),
                files: failed.unsent.attached.originals.to_vec(),
            })
        })
    }

    pub fn edit_queued(
        &self,
        conversation_id: String,
        message_id: String,
        text: String,
    ) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let text = message(&text)?;
            let conv = live(&mut inner.world, &conversation_id)?;
            // One that waits behind another call is here only.
            if let Some(held) = conv.held_queued.iter_mut().find(|m| m.id == message_id) {
                held.text = text;
                return Ok(());
            }
            let queued = conv
                .queue
                .messages
                .iter_mut()
                .find(|m| m.id == message_id)
                .ok_or_else(|| not_found(&message_id))?;
            queued.text = text.clone();
            // What he typed is no longer what he said.
            if let Some(extra) = inner.queued_extras.get_mut(&message_id) {
                extra.voice_seconds = None;
                extra.only_files = false;
            }
            inner.command(
                Command::EditQueued {
                    conversation_id,
                    message_id,
                    text,
                },
                now_ms,
            );
            Ok(())
        })
    }

    pub fn remove_queued(
        &self,
        conversation_id: String,
        message_id: String,
    ) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let conv = live(&mut inner.world, &conversation_id)?;
            let held = conv.held_queued.len();
            conv.held_queued.retain(|m| m.id != message_id);
            if conv.held_queued.len() < held {
                return Ok(());
            }
            let before = conv.queue.messages.len();
            conv.queue.messages.retain(|m| m.id != message_id);
            if conv.queue.messages.len() == before {
                return Err(not_found(&message_id));
            }
            conv.queue.held &= !conv.queue.messages.is_empty();
            inner.queued_extras.remove(&message_id);
            inner.command(
                Command::RemoveQueued {
                    conversation_id,
                    message_id,
                },
                now_ms,
            );
            Ok(())
        })
    }

    /// Ends the running turn and holds the queue. Without a turn it does nothing.
    pub fn stop(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let conv = live(&mut inner.world, &conversation_id)?;
            if conv.status.is_none() {
                return Ok(());
            }
            let worked = conv.end_turn(now_ms);
            conv.queue.held = !conv.queue.messages.is_empty();
            let Inner { world, notices, .. } = &mut *inner;
            notices.note_stopped(world, &conversation_id);
            if let Some(worked) = worked {
                inner.came(&conversation_id, &worked);
            }
            inner.command(Command::Stop { conversation_id }, now_ms);
            Ok(())
        })
    }

    pub fn resume_queue(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            live(&mut inner.world, &conversation_id)?.queue.held = false;
            inner.command(Command::ResumeQueue { conversation_id }, now_ms);
            Ok(())
        })
    }

    pub fn answer_approval(
        &self,
        conversation_id: String,
        request_id: String,
        decision: ApprovalDecision,
    ) -> Result<(), OrtziError> {
        let receipt = match decision {
            ApprovalDecision::Deny => "Denied",
            ApprovalDecision::AllowSession => "Allowed in this session",
            ApprovalDecision::AllowOnce => "Allowed once",
        };
        self.run(|inner, now_ms| {
            let receipt = |request: &Request| match request {
                Request::Approval { choices, .. } if choices.contains(&decision) => {
                    Some(receipt.to_string())
                }
                _ => None,
            };
            inner.settle(&conversation_id, &request_id, receipt, now_ms)?;
            inner.command(
                Command::AnswerApproval {
                    conversation_id,
                    request_id,
                    decision,
                },
                now_ms,
            );
            Ok(())
        })
    }

    pub fn answer_question(
        &self,
        conversation_id: String,
        request_id: String,
        answer: String,
    ) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            inner.answer_question(&conversation_id, &request_id, &answer, now_ms)
        })
    }

    /// Answers a question that takes more than one choice.
    pub fn answer_choices(
        &self,
        conversation_id: String,
        request_id: String,
        choices: Vec<String>,
    ) -> Result<(), OrtziError> {
        if choices.is_empty() {
            return Err(refused("Pick at least one"));
        }
        let shown = choices.join(", ");
        let answer = json!(choices).to_string();
        self.run(|inner, now_ms| {
            inner.answer_with(&conversation_id, &request_id, &shown, answer, now_ms)
        })
    }

    /// Answers a request for a key, a password or a code.
    pub fn answer_secret(
        &self,
        conversation_id: String,
        request_id: String,
        value: String,
    ) -> Result<(), OrtziError> {
        if value.is_empty() {
            return Err(refused("Nothing is typed"));
        }
        self.run(|inner, now_ms| {
            let receipt = |request: &Request| match request {
                Request::Secret { kind, .. } => Some(match kind {
                    SecretKind::Key => "Key sent",
                    SecretKind::Sudo | SecretKind::Unlock => "Password sent",
                    SecretKind::Code => "Code sent",
                }),
                _ => None,
            };
            inner.answer_secret(
                conversation_id,
                request_id,
                Secret::new(value),
                receipt,
                now_ms,
            )
        })
    }

    /// Answers a request for the name and the password for a site.
    pub fn answer_login(
        &self,
        conversation_id: String,
        request_id: String,
        identifier: String,
        password: String,
    ) -> Result<(), OrtziError> {
        let identifier = identifier.trim();
        if identifier.is_empty() || password.is_empty() {
            return Err(refused("The name or the password is missing"));
        }
        let login = json!({"identifier": identifier, "password": password}).to_string();
        self.run(|inner, now_ms| {
            let receipt = |request: &Request| {
                matches!(request, Request::Login { .. }).then_some("Login sent")
            };
            inner.answer_secret(
                conversation_id,
                request_id,
                Secret::new(login),
                receipt,
                now_ms,
            )
        })
    }

    /// Answers a connection card with its field values (empty for a no-field approval).
    /// Neither an error nor any view model ever repeats a value.
    pub fn answer_connection(
        &self,
        conversation_id: String,
        request_id: String,
        values: HashMap<String, String>,
    ) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let conv = inner
                .world
                .conv(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            if conv.archived {
                return Err(refused("Restore it first"));
            }
            inner.backend.accepts(&inner.world, conv)?;
            let Some(Request::Connection {
                id, fields, phase, ..
            }) = conv.request.as_ref().filter(|r| r.id() == request_id)
            else {
                return Err(not_found(&request_id));
            };
            if *phase == crate::view::ConnectionPhase::Connecting {
                return Err(refused("Already connecting"));
            }
            for field in fields {
                if field.required
                    && values
                        .get(&field.name)
                        .is_none_or(|value| value.trim().is_empty())
                {
                    return Err(refused("A required value is missing"));
                }
            }
            let secrets: HashMap<String, Secret> = fields
                .iter()
                .filter_map(|field| {
                    let value = values.get(&field.name)?;
                    (!value.is_empty()).then(|| (field.name.clone(), Secret::new(value.clone())))
                })
                .collect();
            let _ = id;
            let conv = live(&mut inner.world, &conversation_id)?;
            if let Some(Request::Connection {
                detail,
                fields,
                action,
                phase,
                ..
            }) = &mut conv.request
            {
                *phase = crate::view::ConnectionPhase::Connecting;
                *detail = "Connecting…".to_string();
                fields.clear();
                action.clear();
            }
            inner.publish(now_ms);
            inner.command(
                Command::AnswerConnection {
                    conversation_id,
                    request_id,
                    values: secrets,
                    skip: false,
                },
                now_ms,
            );
            Ok(())
        })
    }

    /// Folds the open card to its title, or opens it again. A fold lasts as long as its card, and
    /// no longer than the app runs.
    pub fn fold_request(
        &self,
        conversation_id: String,
        request_id: String,
        folded: bool,
    ) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let conv = inner.world.conv(&conversation_id);
            let open = conv.and_then(|conv| conv.request.as_ref());
            if open.is_none_or(|request| request.id() != request_id) {
                return Err(not_found(&request_id));
            }
            if folded {
                inner.world.folded.insert(conversation_id, request_id);
            } else {
                inner.world.folded.remove(&conversation_id);
            }
            inner.publish(now_ms);
            Ok(())
        })
    }

    /// Goes on without what a secret, login or connection card asks for.
    pub fn skip_request(
        &self,
        conversation_id: String,
        request_id: String,
    ) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let is_connection = inner
                .world
                .conv(&conversation_id)
                .and_then(|c| c.request.as_ref())
                .is_some_and(|r| matches!(r, Request::Connection { .. }) && r.id() == request_id);
            if is_connection {
                let receipt = |request: &Request| match request {
                    Request::Connection { id, step, .. } => {
                        if step.is_some()
                            && let Some((_, name)) = id.split_once('/')
                        {
                            Some(format!("Skipped {name}"))
                        } else {
                            Some("Skipped".to_string())
                        }
                    }
                    _ => None,
                };
                inner.settle(&conversation_id, &request_id, receipt, now_ms)?;
                inner.command(
                    Command::AnswerConnection {
                        conversation_id,
                        request_id,
                        values: HashMap::new(),
                        skip: true,
                    },
                    now_ms,
                );
                return Ok(());
            }
            let receipt = |request: &Request| {
                let skips = matches!(request, Request::Secret { .. } | Request::Login { .. });
                skips.then_some("Skipped")
            };
            let nothing = Secret::new(String::new());
            inner.answer_secret(conversation_id, request_id, nothing, receipt, now_ms)
        })
    }

    pub fn set_model(&self, conversation_id: String, model_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            if inner.world.model(&model_id).is_none() {
                return Err(not_found(&model_id));
            }
            let current = inner.reachable(&conversation_id)?.effort;
            let effort = inner.world.switched_effort(&model_id, current);
            inner.world.moved_on(&conversation_id);
            // The session holds that model already: what ran stays shown, and the line names it.
            let fallback = inner.world.fallbacks.get(&conversation_id);
            if fallback.is_some_and(|fallback| fallback.held_id == model_id) {
                return Ok(());
            }
            // A new pick of the model that was asked about is a new question.
            let asked = inner.world.questions.get(&conversation_id);
            if asked.is_some_and(|question| question.model_id == model_id) {
                inner.world.questions.remove(&conversation_id);
            }
            if let Some(reason) = inner.backend.refusal(&model_id) {
                let name = inner.world.model(&model_id).map(|m| m.name.clone());
                let what = format!("model {}", name.unwrap_or_default());
                inner
                    .world
                    .say_not_taken(&conversation_id, &what, Some(reason));
                return Ok(());
            }
            inner.world.fallbacks.remove(&conversation_id);
            let conv = inner.reachable(&conversation_id)?;
            conv.model_id = model_id.clone();
            conv.effort = effort.unwrap_or(current);
            inner.command(
                Command::SetModel {
                    conversation_id,
                    model_id,
                    effort,
                },
                now_ms,
            );
            Ok(())
        })
    }

    /// Says yes to the question of `composer.confirm`: the change is sent again with the consent
    /// that the gateway asks for. With no question, nothing happens.
    pub fn confirm_model(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let current = inner.reachable(&conversation_id)?.effort;
            if inner.world.question(&conversation_id).is_none() {
                return Ok(());
            }
            let Some(question) = inner.world.questions.remove(&conversation_id) else {
                return Ok(());
            };
            inner.world.refused.remove(&conversation_id);
            inner.world.fallbacks.remove(&conversation_id);
            let conv = inner.reachable(&conversation_id)?;
            conv.model_id = question.model_id;
            conv.effort = question.effort.unwrap_or(current);
            inner.command(
                Command::ConfirmModel {
                    conversation_id,
                    payload: question.payload,
                },
                now_ms,
            );
            Ok(())
        })
    }

    pub fn set_effort(&self, conversation_id: String, effort: Effort) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let model_id = inner.reachable(&conversation_id)?.model_id.clone();
            offers(&inner.world, &model_id, effort)?;
            inner.reachable(&conversation_id)?.effort = effort;
            inner.world.moved_on(&conversation_id);
            // The backend remembers the level, once it knows that it is taken.
            inner.command(
                Command::SetEffort {
                    conversation_id,
                    effort,
                },
                now_ms,
            );
            Ok(())
        })
    }

    /// Only an idle session. The refusal says why.
    pub fn archive(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let conv = inner.reachable(&conversation_id)?;
            if let Some(reason) = conv.archive_state().reason {
                return Err(refused(reason));
            }
            conv.archived = true;
            conv.unread_before_archive = conv.unread;
            conv.unread = false;
            inner.command(
                Command::SetArchived {
                    conversation_id,
                    archived: true,
                },
                now_ms,
            );
            Ok(())
        })
    }

    pub fn restore(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let conv = inner
                .world
                .conv(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            if !conv.archived {
                return Ok(());
            }
            inner.backend.accepts(&inner.world, conv)?;
            let conv = inner
                .world
                .conv_mut(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            conv.archived = false;
            conv.unread = conv.unread_before_archive;
            inner.command(
                Command::SetArchived {
                    conversation_id,
                    archived: false,
                },
                now_ms,
            );
            Ok(())
        })
    }

    /// Pins a session or unpins it. It shows at once. A refusal says why, and then it is as
    /// before. It waits for the gateway: call it off the thread that draws.
    pub fn set_session_pinned(
        &self,
        conversation_id: String,
        pinned: bool,
    ) -> Result<(), OrtziError> {
        self.begin_pin(conversation_id, pinned)?(self)
    }

    /// Gives a session a new title. A refusal says why, and then the title stays.
    pub fn rename_session(&self, conversation_id: String, title: String) -> Result<(), OrtziError> {
        self.begin_rename(conversation_id, title)?(self)
    }

    /// Asks the gateway to stop one of the running tasks of a conversation. It returns when the
    /// gateway has taken the order: the task leaves `tasks` when it has ended. A task that is not
    /// there any more has ended already. It waits for the gateway: call it off the thread that
    /// draws.
    pub fn stop_task(&self, conversation_id: String, task_id: String) -> Result<(), OrtziError> {
        self.begin_stop_task(conversation_id, task_id)?(self)
    }

    /// The bots that he pinned to the top, in this order. The shell keeps the list and gives it
    /// after each connect and on each change. An id of no bot here is ignored.
    pub fn set_pinned_bots(&self, bot_ids: Vec<String>) -> Result<(), OrtziError> {
        self.run(|inner, _| {
            inner.world.pinned = bot_ids;
            Ok(())
        })
    }

    pub fn mark_unread(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.set_unread(conversation_id, true)
    }

    pub fn mark_read(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.set_unread(conversation_id, false)
    }

    /// Creates the session with its first message, opens it and returns its id. The snapshot
    /// reaches the listener. With a voice note, `text` is ignored and the transcript is the
    /// message. While such a call runs, another one for the same place waits for it and sends
    /// into the session that it makes.
    ///
    /// It waits for the gateway to make the session, at most about 30 seconds, and a note adds up
    /// to 25: call it off the thread that draws. `refused` means that nothing was sent.
    ///
    /// `approval` is the choice of the draft: with `Off` the new session is switched to run without
    /// asking before its first message goes out.
    #[uniffi::method(name = "create_session", default(voice = None, attachments = [], approval = None))]
    #[allow(clippy::too_many_arguments)]
    pub fn create_session_with_files(
        &self,
        place: PlaceRef,
        text: String,
        model_id: Option<String>,
        effort: Option<Effort>,
        voice: Option<VoiceNote>,
        attachments: Vec<Attachment>,
        approval: Option<Approval>,
    ) -> Result<String, OrtziError> {
        self.begin_session(place, text, model_id, effort, voice, attachments, approval)?(self)
    }
}

/// The calls without files and without commands, for Rust.
impl OrtziCore {
    pub fn search(&self, query: String) -> SearchResults {
        self.search_with_commands(query, Vec::new())
    }

    pub fn send(
        &self,
        conversation_id: String,
        text: String,
        voice: Option<VoiceNote>,
    ) -> Result<(), OrtziError> {
        self.send_with_files(conversation_id, text, voice, Vec::new())
    }

    pub fn create_session(
        &self,
        place: PlaceRef,
        text: String,
        model_id: Option<String>,
        effort: Option<Effort>,
        voice: Option<VoiceNote>,
    ) -> Result<String, OrtziError> {
        self.create_session_with_files(place, text, model_id, effort, voice, Vec::new(), None)
    }
}

/// The calls that can wait for the gateway, in two parts. The first takes the call at once, in
/// the order of the calls. The `Rest` that it gives may wait, and has to be run: a voice note
/// holds its place in the line until then.
impl OrtziCore {
    /// A send that waits for the gateway: a voice note, attached files or both.
    pub(crate) fn begin_send(
        &self,
        conversation_id: String,
        text: String,
        voice: Option<VoiceNote>,
        attachments: Vec<Attachment>,
    ) -> Result<Rest<()>, OrtziError> {
        let voice_seconds = voice.as_ref().map(|v| v.seconds);
        // The place is taken in the same step as the call is accepted: the order of the calls.
        let (words, stage, call) = self.run(|inner, _| {
            let words: Transcriber = match voice {
                Some(voice) => {
                    let transcribe = inner.transcriber(&conversation_id, voice)?;
                    Box::new(move || transcript(transcribe))
                }
                None => {
                    let text = text.trim().to_string();
                    Box::new(move || Ok(text))
                }
            };
            let stage = (!attachments.is_empty())
                .then(|| inner.file_stager(&conversation_id, attachments))
                .transpose()?;
            inner.world.moved_on(&conversation_id);
            let line = Line::Conversation(conversation_id.clone());
            Ok::<_, OrtziError>((words, stage, inner.line_up(line)))
        })?;
        Ok(Box::new(move |core| {
            let _turn = InLine { core, call };
            let text = words()?;
            core.wait_turn(call);
            // In its turn: the files are for the next message that the gateway takes.
            let attached =
                stage.map_or_else(|| Ok(Attached::default()), |stage| stage(&conversation_id))?;
            let said = Said {
                text,
                voice_seconds,
                attached,
            };
            core.run(|inner, now_ms| inner.send(&conversation_id, said, now_ms))
        }))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn begin_session(
        &self,
        place: PlaceRef,
        text: String,
        model_id: Option<String>,
        effort: Option<Effort>,
        voice: Option<VoiceNote>,
        attachments: Vec<Attachment>,
        approval: Option<Approval>,
    ) -> Result<Rest<String>, OrtziError> {
        let unasked = approval == Some(Approval::Off);
        // A draft made before the models were listed names none.
        let model_id = model_id.filter(|id| !id.is_empty());
        let draft = Line::Draft(place.clone());
        let voice_seconds = voice.as_ref().map(|v| v.seconds);
        let (words, stage, call) = self.run(|inner, _| {
            let found = project::place(&inner.world, &place);
            let gone = || not_found(&place.bot_id);
            // A note or files may be making this session: this then waits for it.
            let waits = voice.is_some() || !attachments.is_empty();
            let words: Transcriber = match voice {
                Some(voice) => {
                    found.as_ref().ok_or_else(gone)?;
                    let transcribe = inner.backend.transcriber(&place.bot_id, voice)?;
                    Box::new(move || transcript(transcribe))
                }
                None => Box::new(move || Ok(text)),
            };
            let stage = if attachments.is_empty() {
                None
            } else {
                found.as_ref().ok_or_else(gone)?;
                files::check(&attachments)?;
                Some(inner.backend.stager(&place.bot_id, attachments)?)
            };
            let waits = waits || inner.lines.contains_key(&draft);
            let call = waits.then(|| inner.line_up(draft.clone()));
            Ok::<_, OrtziError>((words, stage, call))
        })?;
        Ok(Box::new(move |core| {
            let turn = call.map(|call| InLine { core, call });
            let text = words()?;
            let line = turn.as_ref().map(|turn| core.wait_turn(turn.call));
            let mut said = Said {
                text,
                voice_seconds,
                attached: Attached::default(),
            };
            if let Some(Line::Conversation(id)) = line {
                // The call before this one made the session: this goes into it.
                if let Some(stage) = stage {
                    said.attached = stage(&id)?;
                }
                core.run(|inner, now_ms| inner.send(&id, said, now_ms))?;
                return Ok(id);
            }
            core.make_session(place, said, stage, model_id, effort, unasked)
        }))
    }

    pub(crate) fn begin_pin(
        &self,
        conversation_id: String,
        pinned: bool,
    ) -> Result<Rest<()>, OrtziError> {
        let pin = self.run(|inner, _| {
            let conv = inner
                .world
                .conv(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            if conv.kind == ConversationKind::BotChat {
                return Err(refused(BOT_CHAT_UNPINNED));
            }
            if conv.archived {
                return Err(refused(RESTORE_FIRST));
            }
            match conv.pinned {
                None => return Err(refused(NO_PINS)),
                Some(now) if now == pinned => return Ok(None),
                Some(_) => {}
            }
            let pin = inner.backend.pinner(&inner.world, conv, pinned)?;
            if let Some(conv) = inner.world.conv_mut(&conversation_id) {
                conv.pinned = Some(pinned);
            }
            Ok(pin)
        })?;
        Ok(Box::new(move |_| pin.map_or(Ok(()), |pin| pin())))
    }

    pub(crate) fn begin_rename(
        &self,
        conversation_id: String,
        title: String,
    ) -> Result<Rest<()>, OrtziError> {
        let title = title.trim().to_string();
        let rename = self.run(|inner, _| {
            let conv = inner
                .world
                .conv(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            if conv.kind == ConversationKind::BotChat {
                return Err(refused(BOT_CHAT_UNNAMED));
            }
            if title.is_empty() {
                return Err(refused(EMPTY_TITLE));
            }
            inner.backend.renamer(&inner.world, conv, &title)
        })?;
        Ok(Box::new(move |core| {
            rename.map_or(Ok(()), |rename| rename())?;
            core.run(|inner, _| {
                if let Some(conv) = inner.world.conv_mut(&conversation_id) {
                    conv.title = title;
                }
                Ok(())
            })
        }))
    }

    pub(crate) fn begin_stop_task(
        &self,
        conversation_id: String,
        task_id: String,
    ) -> Result<Rest<()>, OrtziError> {
        let stop = self.run(|inner, now_ms| {
            let conv = inner
                .world
                .conv(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            let Some(task) = conv.tasks.iter().find(|task| task.id == task_id) else {
                return Ok(None);
            };
            if !task.can_stop {
                return Err(refused(TASK_NOT_STOPPABLE));
            }
            inner.backend.stopper(conv, task, now_ms).map(Some)
        })?;
        Ok(Box::new(move |_| stop.map_or(Ok(()), |stop| stop())))
    }

    /// The session of a draft, once it is the turn of the call that makes it.
    fn make_session(
        &self,
        place: PlaceRef,
        mut said: Said,
        stage: Option<Stager>,
        model_id: Option<String>,
        effort: Option<Effort>,
        unasked: bool,
    ) -> Result<String, OrtziError> {
        let (effort, choice, maker) = self.run(|inner, _| {
            said.text = if stage.is_none() {
                message(&said.text)?
            } else {
                said.text.trim().to_string()
            };
            project::place(&inner.world, &place).ok_or_else(|| not_found(&place.bot_id))?;
            if let Some(id) = &model_id
                && inner.world.model(id).is_none()
            {
                return Err(not_found(id));
            }
            let chosen = model_id
                .as_deref()
                .unwrap_or_else(|| inner.world.default_model(&place.bot_id));
            // A model without an effort setting takes none: a draft carries one all the same.
            let model = inner.world.model(chosen);
            let effort = effort.filter(|_| model.is_none_or(|m| !m.efforts.is_empty()));
            // A model and an effort that he chose together are remembered, once the session is made.
            let choice = model_id.as_ref().and(effort);
            let effort = effort.or_else(|| inner.world.remembered(chosen));
            if let Some(effort) = effort {
                offers(&inner.world, chosen, effort)?;
            }
            let maker =
                inner
                    .backend
                    .session_maker(&inner.world, &place, model_id.as_deref(), effort)?;
            Ok((effort, choice, maker))
        })?;
        let made = maker.map(|make| make()).transpose()?;
        // The files go to the session that was made, before its first message.
        if let Some(stage) = stage {
            said.attached = stage(made.as_deref().unwrap_or_default())?;
        }
        self.run(|inner, now_ms| {
            let model_id =
                model_id.unwrap_or_else(|| inner.world.default_model(&place.bot_id).to_string());
            let model = inner.world.model(&model_id);
            let effort = effort.unwrap_or_else(|| model.map_or(Effort::High, |m| m.usual_effort()));
            let title = if said.text.is_empty() {
                files::names(&said.attached.files)
            } else {
                said.text.clone()
            };
            let id = made.unwrap_or_else(|| inner.world.mint("s_new"));
            // The gateway may have listed it already.
            inner.world.convs.retain(|c| c.id != id);
            inner.created += 1;
            inner.world.convs.push(Conv {
                id: id.clone(),
                bot_id: place.bot_id.clone(),
                kind: ConversationKind::Session,
                project_id: place.project_id.clone(),
                title: session_title(&title),
                updated_ms: now_ms,
                items: Vec::new(),
                status: None,
                queue: Queue::default(),
                request: None,
                model_id: model_id.clone(),
                provider: None,
                effort,
                unread: false,
                archived: false,
                pinned: Some(false),
                unread_before_archive: false,
                created: inner.created,
                first_new_item_id: None,
                revision: 0,
                loaded: true,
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
            for picture in &said.attached.shown {
                inner.world.held.put(picture.clone());
            }
            remember(&mut inner.world.recent_places, place.clone());
            if let Some(effort) = choice {
                inner.world.prefs.efforts.insert(model_id.clone(), effort);
            }
            // What the gateway is told before the first message.
            let unasked = unasked && !inner.world.bot_is_off(&place.bot_id);
            inner.world.unasked.insert(id.clone(), unasked);
            inner.begin_turn(&id, Some(&said), None, now_ms);
            inner.open(&id)?;
            inner.drafted(place.clone(), &id);
            inner.command(
                Command::CreateSession {
                    conversation_id: id.clone(),
                    place,
                    text: said.text,
                    model_id,
                    effort,
                    voice_seconds: said.voice_seconds,
                    attached: said.attached,
                    unasked,
                },
                now_ms,
            );
            Ok(id)
        })
    }
}

/// Deletes what a core kept in `folder`, for a shell that has no core at hand. A core that is
/// still open may write it again: [`OrtziCore::forget_roster`] stops that.
#[uniffi::export]
pub fn forget_kept_roster(folder: String) {
    crate::gateway::delete_kept(folder.as_ref());
}
