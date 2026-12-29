//! `OrtziCore`, the one public handle: intents in, view models out.
//!
//! No method blocks on work: each changes the state and returns. What changed reaches the
//! listener, in order, one call at a time, and often before the method returns. A listener may
//! call the core back.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::backend::{Backend, Command, Event, Transcriber};
use crate::clock::{Clock, ManualClock, SystemClock};
use crate::fixture::FixtureBackend;
use crate::state::{Conv, World, remember};
use crate::view::*;
use crate::{CoreListener, OrtziError, Push, patch, project};

const TICK: Duration = Duration::from_millis(20);
const TITLE_CHARS: usize = 44;
pub(crate) const NOT_BUILT: &str = "Not built yet";
const NO_ANSWER: &str = "The gateway did not answer";
const NO_WORDS: &str = "The note has no words";

/// An open conversation.
struct Open {
    /// What the listener has, after every push. Nothing until the items are there.
    shadow: Option<Conversation>,
    /// He marked it unread while it was open, so closing it does not mark it read.
    keep_unread: bool,
    /// It was unread when he opened it: the first snapshot says from where.
    mark_first_new: bool,
}

struct Inner {
    world: World,
    backend: Box<dyn Backend>,
    open: BTreeMap<String, Open>,
    roster: Roster,
    /// `World::models_listed` as of the last roster.
    models_listed: u64,
    created: u64,
    /// Queued message id → the length of the voice note that it came from.
    queued_voices: HashMap<String, u32>,
    pushes: Vec<Push>,
}

#[derive(Default)]
struct Outbox {
    queue: VecDeque<Push>,
    delivering: bool,
}

#[derive(uniffi::Object)]
pub struct OrtziCore {
    inner: Mutex<Inner>,
    outbox: Mutex<Outbox>,
    listener: Arc<dyn CoreListener>,
    clock: Arc<dyn Clock>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
        return Err(refused("Restore it first"));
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
            self.publish();
        }
    }

    fn apply_one(&mut self, event: Event, now_ms: i64) {
        match event {
            Event::SteerAccepted {
                conversation_id,
                text,
                voice_seconds,
            } => {
                let item_id = self.world.mint("i");
                if let Some(conv) = self.world.conv_mut(&conversation_id) {
                    conv.close_reply();
                    conv.push_item(
                        item_id,
                        now_ms,
                        ItemBody::User {
                            text,
                            steer: true,
                            voice_seconds,
                        },
                    );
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
                            },
                        ..
                    }) => markdown.push_str(&text),
                    _ => conv.push_item(
                        item_id,
                        now_ms,
                        ItemBody::Reply {
                            markdown: text,
                            streaming: true,
                        },
                    ),
                }
            }
            Event::TurnEnded { conversation_id } => {
                let open = self.open.contains_key(&conversation_id);
                let Some(conv) = self.world.conv_mut(&conversation_id) else {
                    return;
                };
                conv.close_reply();
                conv.status = None;
                conv.updated_ms = now_ms;
                conv.unread |= !open;
                self.start_queued(&conversation_id, now_ms);
            }
            Event::QueueResumed { conversation_id } => {
                self.start_queued(&conversation_id, now_ms);
            }
        }
    }

    /// His bubble and the status line. The caller tells the backend.
    fn begin_turn(&mut self, id: &str, said: Option<(&str, Option<u32>)>, now_ms: i64) -> String {
        let item_id = self.backend.bubble_id(&mut self.world);
        let Some(conv) = self.world.conv_mut(id) else {
            return item_id;
        };
        if let Some((text, voice_seconds)) = said {
            conv.push_item(
                item_id.clone(),
                now_ms,
                ItemBody::User {
                    text: text.to_string(),
                    steer: false,
                    voice_seconds,
                },
            );
        }
        conv.set_status(now_ms, "Starting");
        item_id
    }

    fn prompt(&mut self, id: &str, text: String, voice_seconds: Option<u32>, now_ms: i64) {
        let item_id = self.begin_turn(id, Some((&text, voice_seconds)), now_ms);
        self.publish();
        let conversation_id = id.to_string();
        self.command(
            Command::Prompt {
                conversation_id,
                item_id,
                text,
                voice_seconds,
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
        self.publish();
        let voice_seconds = self.queued_voices.remove(&next.id);
        self.prompt(id, next.text, voice_seconds, now_ms);
    }

    fn enqueue(&mut self, id: &str, text: String, voice_seconds: Option<u32>, now_ms: i64) {
        let message_id = self.backend.queued_id(&mut self.world);
        if let Some(seconds) = voice_seconds {
            self.queued_voices.insert(message_id.clone(), seconds);
        }
        if let Some(conv) = self.world.conv_mut(id) {
            conv.queue.messages.push(QueuedMessage {
                id: message_id.clone(),
                text: text.clone(),
            });
        }
        let conversation_id = id.to_string();
        self.command(
            Command::Queue {
                conversation_id,
                message_id,
                text,
                voice_seconds,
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

    fn send(
        &mut self,
        id: &str,
        text: &str,
        voice_seconds: Option<u32>,
        now_ms: i64,
    ) -> Result<(), OrtziError> {
        let text = message(text)?;
        live(&mut self.world, id)?;
        let conv = self.world.conv(id).ok_or_else(|| not_found(id))?;
        self.backend.accepts(&self.world, conv)?;
        match &conv.request {
            Some(Request::Question { id: request_id, .. }) => {
                let request_id = request_id.clone();
                self.answer_question(id, &request_id, &text, now_ms)
            }
            // The turn waits for the approval: the message waits for the turn.
            Some(Request::Approval { .. }) => {
                self.enqueue(id, text, voice_seconds, now_ms);
                Ok(())
            }
            None if self.backend.sends_to_queue(conv) => {
                self.enqueue(id, text, voice_seconds, now_ms);
                Ok(())
            }
            None if conv.status.is_some() => {
                let conversation_id = id.to_string();
                self.command(
                    Command::Steer {
                        conversation_id,
                        text,
                        voice_seconds,
                    },
                    now_ms,
                );
                Ok(())
            }
            None => {
                self.prompt(id, text, voice_seconds, now_ms);
                Ok(())
            }
        }
    }

    /// Takes the open request and leaves the receipt. The turn goes on.
    fn settle(
        &mut self,
        id: &str,
        request_id: &str,
        approval: bool,
        receipt: String,
        now_ms: i64,
    ) -> Result<(), OrtziError> {
        let item_id = self.world.mint("i");
        let conv = live(&mut self.world, id)?;
        let open = conv.request.as_ref().is_some_and(|r| {
            r.id() == request_id && matches!(r, Request::Approval { .. }) == approval
        });
        if !open {
            return Err(not_found(request_id));
        }
        conv.request = None;
        conv.push_item(item_id, now_ms, ItemBody::Receipt { text: receipt });
        self.begin_turn(id, None, now_ms);
        self.publish();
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
        self.settle(id, request_id, false, format!("Answered: {answer}"), now_ms)?;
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

    /// The snapshot goes out when the items are there, which may be now.
    fn open(&mut self, id: &str) -> Result<(), OrtziError> {
        let conv = self.world.conv(id).ok_or_else(|| not_found(id))?;
        let open = match self.open.remove(id) {
            Some(open) => Open {
                shadow: None,
                ..open
            },
            None => Open {
                shadow: None,
                keep_unread: false,
                mark_first_new: conv.unread,
            },
        };
        self.open.insert(id.to_string(), open);
        Ok(())
    }

    /// Turns the difference between the state and what the listener has into pushes.
    fn publish(&mut self) {
        for (id, open) in &mut self.open {
            let Some(conv) = self.world.conv(id) else {
                continue;
            };
            if !conv.loaded {
                continue;
            }
            let (started, pushed) = (Instant::now(), self.pushes.len());
            let changes = open
                .shadow
                .as_mut()
                .map(|shadow| patch::changes(shadow, &self.world, conv));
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
                    let first_new = open.mark_first_new.then(|| {
                        conv.items
                            .iter()
                            .rev()
                            .find(|i| matches!(i.body, ItemBody::Reply { .. }))
                            .map(|i| i.id.clone())
                    });
                    let outdated = snapshot.is_some();
                    if let Some(conv) = self.world.conv_mut(id) {
                        if let Some(first_new) = first_new {
                            conv.first_new_item_id = first_new;
                            open.mark_first_new = false;
                        }
                        conv.revision += u64::from(outdated);
                    }
                    if let Some(conv) = self.world.conv(id) {
                        let shadow = project::conversation(&self.world, conv);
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
        let mut roster = project::roster(&self.world);
        roster.revision = self.roster.revision;
        // A draft is not pushed: a roster tells a shell to ask for it again.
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
        let world = backend.load(clock.now_ms());
        let roster = project::roster(&world);
        Arc::new(Self {
            inner: Mutex::new(Inner {
                world,
                backend,
                open: BTreeMap::new(),
                roster,
                models_listed: 0,
                created: 0,
                queued_voices: HashMap::new(),
                pushes: Vec::new(),
            }),
            outbox: Mutex::default(),
            listener,
            clock,
        })
    }

    /// The fixture backend on a clock that a test moves. Call `tick` after moving it.
    pub fn with_manual_clock(
        listener: Arc<dyn CoreListener>,
        clock: Arc<ManualClock>,
    ) -> Arc<Self> {
        Self::start(listener, clock, Box::<FixtureBackend>::default())
    }

    /// Applies what has become due.
    pub fn tick(&self) {
        self.run(|_, _| ());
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

    /// Blocks until the roster of the gateway is there, or until the gateway cannot give it. A
    /// gateway that is starting is waited for. For a terminal or a test: a shell reads
    /// `Roster.connection` and listens.
    pub fn wait_online(&self, timeout: Duration) -> Result<(), OrtziError> {
        let deadline = Instant::now() + timeout;
        loop {
            let Some(connection) = self.roster().connection else {
                return Ok(());
            };
            if connection.state == ConnectionState::Online {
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
            inner.publish();
            // Queued under the state lock, so pushes keep the order of the changes.
            lock(&self.outbox).queue.extend(inner.pushes.drain(..));
            result
        };
        self.deliver();
        result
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
            }
        }
    }

    fn set_unread(&self, id: String, unread: bool) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let conv = live(&mut inner.world, &id)?;
            conv.unread = unread;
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
    #[uniffi::constructor]
    pub fn gateway(
        listener: Arc<dyn CoreListener>,
        url: String,
        token: String,
    ) -> Result<Arc<Self>, OrtziError> {
        crate::gateway::start(listener, &url, &token)
    }

    /// The same, signed in with a username and a password. The core keeps what the gateway
    /// gives for them in memory only, and signs in again when that is refused.
    #[uniffi::constructor]
    pub fn gateway_with_password(
        listener: Arc<dyn CoreListener>,
        url: String,
        username: String,
        password: String,
    ) -> Result<Arc<Self>, OrtziError> {
        crate::gateway::start_with_password(listener, &url, &username, &password)
    }

    // ---- queries

    pub fn roster(&self) -> Roster {
        self.run(|inner, _| inner.roster.clone())
    }

    /// The conversation as it is now. It does not open it.
    pub fn conversation(&self, conversation_id: String) -> Result<Conversation, OrtziError> {
        self.run(|inner, now_ms| {
            let conv = inner
                .world
                .conv(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            let snapshot = project::conversation(&inner.world, conv);
            if !conv.loaded {
                let conversation_id = conversation_id.clone();
                inner.command(Command::Load { conversation_id }, now_ms);
            }
            Ok(snapshot)
        })
    }

    pub fn search(&self, query: String) -> SearchResults {
        self.run(|inner, _| project::search(&inner.world, &query))
    }

    pub fn places(&self, query: String) -> Places {
        self.run(|inner, _| project::places(&inner.world, &query))
    }

    pub fn models(&self, query: String) -> ModelList {
        self.run(|inner, _| project::models(&inner.world, &query))
    }

    /// The empty screen of a new session in a place.
    pub fn draft(&self, place: PlaceRef) -> Result<Draft, OrtziError> {
        self.run(|inner, _| {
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
                    effort: Effort::High,
                    turn_running: false,
                },
            })
        })
    }

    // ---- intents

    /// The listener gets a snapshot, then patches. Opening again sends a new snapshot.
    pub fn open_conversation(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            inner.open(&conversation_id)?;
            inner.publish();
            inner.command(Command::Load { conversation_id }, now_ms);
            Ok(())
        })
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
            if !open.keep_unread && conv.unread {
                conv.unread = false;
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
    #[uniffi::method(default(voice = None))]
    pub fn send(
        &self,
        conversation_id: String,
        text: String,
        voice: Option<VoiceNote>,
    ) -> Result<(), OrtziError> {
        let (text, voice_seconds) = match voice {
            None => (text, None),
            Some(voice) => {
                let seconds = voice.seconds;
                let transcribe = self.run(|inner, _| inner.transcriber(&conversation_id, voice))?;
                (transcript(transcribe)?, Some(seconds))
            }
        };
        self.run(|inner, now_ms| inner.send(&conversation_id, &text, voice_seconds, now_ms))
    }

    /// A message for after this turn. When nothing runs it is sent at once.
    pub fn queue(&self, conversation_id: String, text: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            let text = message(&text)?;
            live(&mut inner.world, &conversation_id)?;
            let conv = inner.world.conv(&conversation_id);
            let conv = conv.ok_or_else(|| not_found(&conversation_id))?;
            inner.backend.accepts(&inner.world, conv)?;
            let waits = conv.status.is_some()
                || conv.request.is_some()
                || conv.queue.held
                || inner.backend.sends_to_queue(conv);
            if waits {
                inner.enqueue(&conversation_id, text, None, now_ms);
            } else {
                inner.prompt(&conversation_id, text, None, now_ms);
            }
            Ok(())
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
            let queued = conv
                .queue
                .messages
                .iter_mut()
                .find(|m| m.id == message_id)
                .ok_or_else(|| not_found(&message_id))?;
            queued.text = text.clone();
            // What he typed is no longer what he said.
            inner.queued_voices.remove(&message_id);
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
            let before = conv.queue.messages.len();
            conv.queue.messages.retain(|m| m.id != message_id);
            if conv.queue.messages.len() == before {
                return Err(not_found(&message_id));
            }
            conv.queue.held &= !conv.queue.messages.is_empty();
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
            conv.close_reply();
            conv.status = None;
            conv.queue.held = !conv.queue.messages.is_empty();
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
            inner.settle(
                &conversation_id,
                &request_id,
                true,
                receipt.to_string(),
                now_ms,
            )?;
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

    pub fn set_model(&self, conversation_id: String, model_id: String) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            if inner.world.model(&model_id).is_none() {
                return Err(not_found(&model_id));
            }
            inner.reachable(&conversation_id)?.model_id = model_id.clone();
            remember(&mut inner.world.recent_model_ids, model_id.clone());
            inner.command(
                Command::SetModel {
                    conversation_id,
                    model_id,
                },
                now_ms,
            );
            Ok(())
        })
    }

    pub fn set_effort(&self, conversation_id: String, effort: Effort) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| {
            inner.reachable(&conversation_id)?.effort = effort;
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

    pub fn mark_unread(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.set_unread(conversation_id, true)
    }

    pub fn mark_read(&self, conversation_id: String) -> Result<(), OrtziError> {
        self.set_unread(conversation_id, false)
    }

    /// Creates the session with its first message, opens it and returns its id. The snapshot
    /// reaches the listener. With a voice note, `text` is ignored and the transcript is the
    /// message: the call then waits longer, at most 30 seconds.
    #[uniffi::method(default(voice = None))]
    pub fn create_session(
        &self,
        place: PlaceRef,
        text: String,
        model_id: Option<String>,
        effort: Option<Effort>,
        voice: Option<VoiceNote>,
    ) -> Result<String, OrtziError> {
        // A draft made before the models were listed names none.
        let model_id = model_id.filter(|id| !id.is_empty());
        let (text, voice_seconds) = match voice {
            None => (text, None),
            Some(voice) => {
                let seconds = voice.seconds;
                let transcribe = self.run(|inner, _| {
                    project::place(&inner.world, &place).ok_or_else(|| not_found(&place.bot_id))?;
                    inner.backend.transcriber(&place.bot_id, voice)
                })?;
                (transcript(transcribe)?, Some(seconds))
            }
        };
        let (text, maker) = self.run(|inner, _| {
            let text = message(&text)?;
            project::place(&inner.world, &place).ok_or_else(|| not_found(&place.bot_id))?;
            if let Some(id) = &model_id
                && inner.world.model(id).is_none()
            {
                return Err(not_found(id));
            }
            let maker =
                inner
                    .backend
                    .session_maker(&inner.world, &place, model_id.as_deref(), effort)?;
            Ok((text, maker))
        })?;
        let made = maker.map(|make| make()).transpose()?;
        self.run(|inner, now_ms| {
            let model_id =
                model_id.unwrap_or_else(|| inner.world.default_model(&place.bot_id).to_string());
            let effort = effort.unwrap_or(Effort::High);
            let id = made.unwrap_or_else(|| inner.world.mint("s_new"));
            // The gateway may have listed it already.
            inner.world.convs.retain(|c| c.id != id);
            inner.created += 1;
            inner.world.convs.push(Conv {
                id: id.clone(),
                bot_id: place.bot_id.clone(),
                kind: ConversationKind::Session,
                project_id: place.project_id.clone(),
                title: session_title(&text),
                updated_ms: now_ms,
                items: Vec::new(),
                status: None,
                queue: Queue::default(),
                request: None,
                model_id: model_id.clone(),
                effort,
                unread: false,
                archived: false,
                unread_before_archive: false,
                created: inner.created,
                first_new_item_id: None,
                revision: 0,
                loaded: true,
                partial: false,
                stored_preview: String::new(),
            });
            remember(&mut inner.world.recent_places, place.clone());
            inner.begin_turn(&id, Some((&text, voice_seconds)), now_ms);
            inner.open(&id)?;
            inner.command(
                Command::CreateSession {
                    conversation_id: id.clone(),
                    place,
                    text,
                    model_id,
                    effort,
                    voice_seconds,
                },
                now_ms,
            );
            Ok(id)
        })
    }
}
