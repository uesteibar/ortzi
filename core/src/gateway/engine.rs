//! The loop that talks to the gateway. It never waits for the network itself: each call runs as a
//! task of its own, which reports back into the one inbox.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::{interval, sleep};
use uuid::Uuid;

use super::link::{self, Address, Incoming, LinkError, Rest, Rpc};
use super::map;
use super::queue::Replacement;
use super::session::{Change, Listing, Sessions, Statuses};
use super::wire::{
    ActiveSessions, Info, Method, ModelOptions, Profile, Profiles, ProjectTree, Resumed,
    SessionList, Signal, Submitted, Transcript,
};
use crate::OrtziCore;
use crate::view::{Connection, ConnectionState};

const SESSIONS_PATH: &str = "api/profiles/sessions?profile=all&limit=500&archived=include";
const TREE_PATH: &str = "api/profiles/projects/tree";
const NEWEST_ROWS: u32 = 200;
const TICK: Duration = Duration::from_millis(250);
/// Changes often come in bursts.
const REFRESH_GAP: Duration = Duration::from_millis(500);
/// How often the gateway is asked what works and what waits.
const POLL: Duration = Duration::from_secs(2);
const FIRST_RETRY: Duration = Duration::from_millis(200);
const LONGEST_RETRY: Duration = Duration::from_secs(3);

const STARTING: &str = "The gateway is starting";
const UNREACHABLE: &str = "The gateway cannot be reached";
const UNAUTHORIZED: &str = "The gateway refused the token";
const UNREADABLE: &str = "The gateway gave no roster";
const LOST: &str = "Connection lost";

/// What the core asks for.
pub(crate) enum Order {
    Load {
        conversation_id: String,
    },
    Submit {
        conversation_id: String,
        submission_id: String,
        text: String,
    },
    Steer {
        conversation_id: String,
        /// The id that the text is sent with if it becomes a message of its own.
        submission_id: String,
        text: String,
        generation: Option<u64>,
    },
    Queue {
        conversation_id: String,
        submission_id: String,
        text: String,
    },
    Replace {
        conversation_id: String,
        /// In the order in which they are to wait.
        edits: Vec<Replacement>,
    },
    Cancel {
        conversation_id: String,
        submission_id: String,
    },
    ResumeQueue {
        conversation_id: String,
    },
    Stop {
        conversation_id: String,
        generation: Option<u64>,
    },
    Change {
        conversation_id: String,
        change: Change,
    },
    Create {
        params: Value,
        /// Takes the id of the new session, or nothing.
        reply: Sender<Option<String>>,
    },
    Respond {
        conversation_id: String,
        request_id: String,
        /// The item that says what he answered.
        receipt_id: String,
        answer: Answer,
        generation: Option<u64>,
    },
}

/// What he answered to the request of a turn.
pub(crate) enum Answer {
    Approval(&'static str),
    Question(String),
}

/// The reason with which the gateway refuses to steer a turn that is over.
const STALE: &str = "stale_generation";

fn too_late(error: &LinkError) -> bool {
    // A refusal that names the present run is about a run that has passed.
    matches!(error, LinkError::Moved { .. })
        || matches!(error, LinkError::Refused(reason) if reason == STALE)
}

/// What a task reports.
enum Note {
    Link(Incoming),
    Listed(Result<Box<Listing>, LinkError>),
    Polled(Option<Statuses>),
    /// A conversation's rows, and when they were asked for.
    Read(String, Instant, Result<Transcript, LinkError>),
    Attached {
        conversation_id: String,
        live_id: String,
        /// What runs and what waits at the moment of attaching.
        state: Box<Info>,
    },
    Models(Vec<(String, ModelOptions)>),
    Changed {
        conversation_id: String,
        operation: &'static str,
        done: bool,
    },
    QueueFailed {
        conversation_id: String,
        submission_id: String,
    },
    EditFailed {
        conversation_id: String,
        edit: Replacement,
    },
    RemovalFailed {
        conversation_id: String,
        submission_id: String,
    },
    ResumeFailed {
        conversation_id: String,
    },
    StopFailed {
        conversation_id: String,
    },
    AnswerFailed {
        conversation_id: String,
        request_id: String,
        receipt_id: String,
    },
    SubmitFailed {
        conversation_id: String,
        submission_id: String,
    },
    SteerFailed {
        conversation_id: String,
        submission_id: String,
    },
    /// The turn was over before the steer arrived.
    SteerTooLate {
        conversation_id: String,
        submission_id: String,
        text: String,
    },
}

/// A connected gateway.
#[derive(Clone)]
struct Gateway {
    rpc: Rpc,
    rest: Rest,
    notes: mpsc::UnboundedSender<Note>,
    sessions: Arc<Mutex<Sessions>>,
    /// Held by each call that brings in or moves a message, so that they arrive in his order.
    turnstile: Arc<tokio::sync::Mutex<()>>,
}

impl Gateway {
    fn note(&self, note: Note) {
        // The inbox closes when the engine stops: then there is nobody to tell.
        let _ = self.notes.send(note);
    }

    /// Attaches to a session, so that its events arrive here.
    async fn attach(&self, profile: &str, id: &str) -> Result<Resumed, LinkError> {
        let params = json!({"profile": profile, "session_id": id, "omit_messages": true});
        let resumed: Resumed = self.rpc.call(Method::Resume, params).await?;
        self.note(Note::Attached {
            conversation_id: id.to_string(),
            live_id: resumed.session_id.clone(),
            state: Box::new(resumed.whole_state()),
        });
        Ok(resumed)
    }

    /// Changes a setting of a session, naming the state that it is in.
    async fn mutate(&self, profile: &str, id: &str, change: &Change) -> Result<(), LinkError> {
        let resumed = self.attach(profile, id).await?;
        let mut fences = (
            resumed.state.revision.unwrap_or_default(),
            resumed.state.execution_generation.unwrap_or_default(),
        );
        let request_id = Uuid::new_v4().to_string();
        let mut moved = false;
        loop {
            let params = json!({
                "profile": profile, "session_id": id, "request_id": request_id,
                "expected_revision": fences.0, "expected_generation": fences.1,
                "operation": change.operation, "payload": change.payload,
            });
            match self.rpc.call::<Value>(Method::Mutate, params).await {
                Err(LinkError::Moved {
                    revision,
                    generation,
                }) if !moved => {
                    moved = true;
                    fences = (revision, generation);
                }
                result => return result.map(|_| ()),
            }
        }
    }

    async fn model_options(&self, profiles: &[String]) -> Vec<(String, ModelOptions)> {
        let mut options = Vec::new();
        for profile in profiles {
            let params = json!({"profile": profile});
            if let Ok(found) = self.rpc.call(Method::ModelOptions, params).await {
                options.push((profile.clone(), found));
            }
        }
        options
    }

    /// Makes a session and returns its id. The gateway attaches its maker to it.
    async fn create(&self, params: Value) -> Result<String, LinkError> {
        let made: Resumed = self.rpc.call(Method::Create, params).await?;
        let id = made.session_id.clone();
        self.note(Note::Attached {
            conversation_id: id.clone(),
            live_id: id.clone(),
            state: Box::new(made.whole_state()),
        });
        Ok(id)
    }

    async fn page(&self, profile: &str, id: &str) -> Result<Transcript, LinkError> {
        let params = json!({
            "profile": profile, "session_id": id, "limit": NEWEST_ROWS, "order": "latest",
        });
        self.rpc.call(Method::Transcript, params).await
    }

    async fn read(&self, profile: &str, id: &str) {
        let asked = Instant::now();
        let page = self.page(profile, id).await;
        self.note(Note::Read(id.to_string(), asked, page));
    }

    fn sessions(&self) -> std::sync::MutexGuard<'_, Sessions> {
        super::lock(&self.sessions)
    }

    /// Takes in the answer of a call that brings in a message.
    fn accepted(&self, id: &str, submission_id: &str, answer: Submitted) -> Result<(), LinkError> {
        if matches!(answer.status.as_deref(), Some("error" | "rejected")) {
            return Err(LinkError::Failed);
        }
        if let Some(admission_id) = answer.admission_id {
            self.sessions().admitted(id, submission_id, admission_id);
        }
        Ok(())
    }

    async fn send(
        &self,
        profile: &str,
        id: &str,
        submission_id: &str,
        text: &str,
        queued: bool,
    ) -> Result<(), LinkError> {
        let _turn = self.turnstile.lock().await;
        let live_id = self.attach(profile, id).await?.session_id;
        let mut params = json!({
            "profile": profile, "session_id": live_id,
            "submission_id": submission_id, "text": text,
        });
        if queued {
            params["queued"] = json!(true);
        }
        let answer = self.rpc.call(Method::Submit, params).await?;
        self.accepted(id, submission_id, answer)
    }

    async fn submit(&self, profile: &str, id: &str, submission_id: &str, text: &str) {
        if self
            .send(profile, id, submission_id, text, false)
            .await
            .is_err()
        {
            self.note(Note::SubmitFailed {
                conversation_id: id.to_string(),
                submission_id: submission_id.to_string(),
            });
        }
    }

    async fn queue(&self, profile: &str, id: &str, submission_id: &str, text: &str) {
        if self
            .send(profile, id, submission_id, text, true)
            .await
            .is_err()
        {
            self.note(Note::QueueFailed {
                conversation_id: id.to_string(),
                submission_id: submission_id.to_string(),
            });
        }
    }

    async fn replace(&self, profile: &str, id: &str, edits: Vec<Replacement>) {
        let _turn = self.turnstile.lock().await;
        let live_id = self.attach(profile, id).await.map(|r| r.session_id);
        for edit in edits {
            let admission = self.sessions().admission(id, &edit.old);
            let sent = async {
                let (Ok(live_id), Some(admission_id)) = (&live_id, admission) else {
                    return Err(LinkError::Failed);
                };
                let params = json!({
                    "profile": profile, "session_id": live_id, "admission_id": admission_id,
                    "submission_id": edit.input_id, "text": edit.text,
                });
                let answer = self.rpc.call(Method::ReplaceQueued, params).await?;
                self.accepted(id, &edit.input_id, answer)
            };
            if sent.await.is_err() {
                self.note(Note::EditFailed {
                    conversation_id: id.to_string(),
                    edit,
                });
            }
        }
    }

    async fn cancel(&self, profile: &str, id: &str, submission_id: &str) {
        let _turn = self.turnstile.lock().await;
        let sent = async {
            let live_id = self.attach(profile, id).await?.session_id;
            let admission = self.sessions().admission(id, submission_id);
            let admission_id = admission.ok_or(LinkError::Failed)?;
            let params = json!({"session_id": live_id, "admission_id": admission_id});
            self.rpc.call::<Value>(Method::Cancel, params).await
        };
        if sent.await.is_err() {
            self.note(Note::RemovalFailed {
                conversation_id: id.to_string(),
                submission_id: submission_id.to_string(),
            });
        }
    }

    async fn stop(&self, profile: &str, id: &str, generation: Option<u64>) {
        let _turn = self.turnstile.lock().await;
        let sent = async {
            let resumed = self.attach(profile, id).await?;
            let params = json!({
                "profile": profile, "session_id": resumed.session_id,
                "execution_generation": resumed.state.execution_generation.or(generation),
                "hold_queue": true,
            });
            self.rpc.call::<Value>(Method::Interrupt, params).await
        };
        if sent.await.is_err() {
            self.note(Note::StopFailed {
                conversation_id: id.to_string(),
            });
        }
    }

    async fn respond(
        &self,
        profile: &str,
        id: &str,
        request_id: &str,
        answer: &Answer,
        generation: Option<u64>,
    ) -> bool {
        let _turn = self.turnstile.lock().await;
        let sent = async {
            let resumed = self.attach(profile, id).await?;
            let mut params = json!({
                "profile": profile, "session_id": resumed.session_id,
                "execution_generation": resumed.state.execution_generation.or(generation),
                "prompt_id": request_id,
            });
            let (method, key, value) = match answer {
                Answer::Approval(choice) => (Method::ApprovalRespond, "choice", *choice),
                Answer::Question(text) => (Method::ClarifyRespond, "answer", text.as_str()),
            };
            params[key] = value.into();
            self.rpc.call::<Value>(method, params).await
        };
        sent.await.is_ok()
    }

    async fn resume_queue(&self, profile: &str, id: &str) {
        let _turn = self.turnstile.lock().await;
        let sent = async {
            let live_id = self.attach(profile, id).await?.session_id;
            let params = json!({"profile": profile, "session_id": live_id});
            self.rpc.call::<Value>(Method::ResumeQueue, params).await
        };
        if sent.await.is_err() {
            self.note(Note::ResumeFailed {
                conversation_id: id.to_string(),
            });
        }
    }

    async fn steer(
        &self,
        profile: &str,
        id: &str,
        submission_id: String,
        generation: Option<u64>,
        text: String,
    ) {
        let _turn = self.turnstile.lock().await;
        let sent = async {
            let resumed = self.attach(profile, id).await?;
            let params = json!({
                "profile": profile, "session_id": resumed.session_id,
                "execution_generation": resumed.state.execution_generation.or(generation),
                "text": text,
            });
            self.rpc.call::<Value>(Method::Steer, params).await
        };
        let conversation_id = id.to_string();
        match sent.await {
            Ok(_) => {}
            Err(error) if too_late(&error) => {
                self.note(Note::SteerTooLate {
                    conversation_id,
                    submission_id,
                    text,
                });
            }
            Err(_) => self.note(Note::SteerFailed {
                conversation_id,
                submission_id,
            }),
        }
    }

    async fn statuses(&self, profiles: &[String]) -> Result<Statuses, LinkError> {
        let mut statuses = Statuses::new();
        for profile in profiles {
            let params = json!({"profile": profile});
            let active: ActiveSessions = self.rpc.call(Method::ActiveSessions, params).await?;
            for session in active.sessions {
                if let Some(status) = session.status {
                    statuses.insert(session.session_key.unwrap_or(session.id), status);
                }
            }
        }
        Ok(statuses)
    }

    /// `listed` says what was read before. A bot chat that changed since comes with its rows, so
    /// that the roster has its preview and its mark at once.
    async fn listing(&self, listed: HashMap<String, i64>) -> Result<Listing, LinkError> {
        let started = Instant::now();
        let profiles: Profiles = self.rpc.call(Method::Profiles, json!({})).await?;
        let sessions: SessionList = self.rest.get(SESSIONS_PATH).await?;
        let tree: Option<ProjectTree> = self.rest.get(TREE_PATH).await.ok();
        let profiles = profiles.profiles;
        let names: Vec<String> = profiles.iter().map(|p| p.name.clone()).collect();
        let statuses = self.statuses(&names).await?;

        let mut prompts = HashMap::new();
        for (key, status) in &statuses {
            if status != "waiting" {
                continue;
            }
            if let Some((profile, id)) = owner(key, &profiles, &sessions)
                && let Ok(resumed) = self.attach(&profile, &id).await
            {
                prompts.insert(id, resumed.prompts);
            }
        }
        let mut pages = Vec::new();
        for profile in &profiles {
            let Some(chat) = &profile.canonical_session else {
                continue;
            };
            let last_ms = chat.last_active.map(map::millis).unwrap_or_default();
            if listed.get(&chat.id).is_none_or(|seen| last_ms > *seen)
                && let Ok(page) = self.page(&profile.name, &chat.id).await
            {
                pages.push((chat.id.clone(), page));
            }
        }
        Ok(Listing {
            profiles,
            sessions: sessions.sessions,
            tree,
            statuses,
            prompts,
            pages,
            started,
        })
    }
}

/// The profile and the conversation of a session key.
fn owner(key: &str, profiles: &[Profile], sessions: &SessionList) -> Option<(String, String)> {
    let chat = profiles.iter().find_map(|p| {
        let chat = p.canonical_session.as_ref()?;
        (chat.id == key || chat.resolved_id.as_deref() == Some(key))
            .then(|| (p.name.clone(), chat.id.clone()))
    });
    chat.or_else(|| {
        let session = sessions.sessions.iter().find(|s| s.id == key)?;
        Some((session.profile.clone(), session.id.clone()))
    })
}

pub(crate) struct Engine {
    core: Weak<OrtziCore>,
    sessions: Arc<Mutex<Sessions>>,
    address: Address,
    /// Live session id → conversation id.
    attached: HashMap<String, String>,
    profiles: Vec<String>,
    statuses: Statuses,
    /// The roster is out of date.
    dirty: bool,
    refreshing: bool,
    polling: bool,
    /// The models of the bots are asked for.
    models_read: bool,
    refreshed: Instant,
    polled: Instant,
}

impl Engine {
    pub fn new(core: Weak<OrtziCore>, sessions: Arc<Mutex<Sessions>>, address: Address) -> Self {
        let now = Instant::now();
        Self {
            core,
            sessions,
            address,
            attached: HashMap::new(),
            profiles: Vec::new(),
            statuses: Statuses::new(),
            dirty: true,
            refreshing: false,
            polling: false,
            models_read: false,
            refreshed: now.checked_sub(REFRESH_GAP).unwrap_or(now),
            polled: now,
        }
    }

    /// Runs until the core is gone.
    pub async fn run(mut self, mut orders: mpsc::UnboundedReceiver<Order>) {
        let (notes, mut inbox) = mpsc::unbounded_channel();
        let Some(rpc) = self.connect(&notes, &mut orders).await else {
            return;
        };
        let mut gateway = Some(Gateway {
            rpc,
            rest: Rest::new(self.address.clone()),
            notes,
            sessions: self.sessions.clone(),
            turnstile: Arc::default(),
        });
        let mut tick = interval(TICK);
        loop {
            tokio::select! {
                order = orders.recv() => {
                    let (Some(order), Some(core)) = (order, self.core.upgrade()) else {
                        return;
                    };
                    self.order(&core, gateway.as_ref(), order);
                }
                note = inbox.recv() => {
                    let (Some(note), Some(core)) = (note, self.core.upgrade()) else {
                        return;
                    };
                    if matches!(note, Note::Link(Incoming::Closed)) {
                        gateway = None;
                        self.lost(&core);
                    } else if let Some(gateway) = &gateway {
                        self.note(&core, gateway, note);
                    }
                }
                _ = tick.tick() => {
                    if self.core.strong_count() == 0 {
                        return;
                    }
                    if let Some(gateway) = &gateway {
                        self.tick(gateway);
                    }
                }
            }
        }
    }

    /// Tries until it is connected. `None` when the core is gone first.
    async fn connect(
        &self,
        notes: &mpsc::UnboundedSender<Note>,
        orders: &mut mpsc::UnboundedReceiver<Order>,
    ) -> Option<Rpc> {
        let mut wait = FIRST_RETRY;
        loop {
            let notes = notes.clone();
            let incoming = move |incoming| notes.send(Note::Link(incoming)).is_ok();
            let error = match link::connect(&self.address, incoming).await {
                Ok(rpc) => return Some(rpc),
                Err(error) => error,
            };
            let (state, message) = match error {
                LinkError::Starting => (ConnectionState::Connecting, STARTING),
                LinkError::Unauthorized => (ConnectionState::Offline, UNAUTHORIZED),
                LinkError::Unreachable
                | LinkError::Failed
                | LinkError::Refused(_)
                | LinkError::Moved { .. } => (ConnectionState::Offline, UNREACHABLE),
            };
            self.connection(&*self.core.upgrade()?, state, Some(message));
            let delay = wait;
            // A refused token stays refused.
            let refused = error == LinkError::Unauthorized;
            let pause = async move {
                if refused {
                    std::future::pending::<()>().await;
                }
                sleep(delay).await;
            };
            tokio::pin!(pause);
            loop {
                tokio::select! {
                    () = &mut pause => break,
                    order = orders.recv() => { order?; }
                }
            }
            wait = (wait * 2).min(LONGEST_RETRY);
        }
    }

    fn sessions(&self) -> std::sync::MutexGuard<'_, Sessions> {
        super::lock(&self.sessions)
    }

    fn connection(&self, core: &OrtziCore, state: ConnectionState, message: Option<&str>) {
        core.update(|world, _, _| {
            world.connection = Connection {
                state,
                message: message.map(str::to_string),
            };
        });
    }

    fn lost(&mut self, core: &OrtziCore) {
        self.attached.clear();
        core.update(|world, _, _| self.sessions().connection_lost(world));
        self.connection(core, ConnectionState::Offline, Some(LOST));
    }

    fn order(&mut self, core: &OrtziCore, gateway: Option<&Gateway>, order: Order) {
        match order {
            Order::Load { conversation_id } => {
                match self.reach(gateway, &conversation_id) {
                    (Some(gateway), Some(profile)) => {
                        tokio::spawn(async move {
                            // Without the events the rows are still worth having.
                            let _ = gateway.attach(&profile, &conversation_id).await;
                            gateway.read(&profile, &conversation_id).await;
                        });
                    }
                    _ => core.update(|world, _, _| {
                        self.sessions()
                            .settle(world, &conversation_id, Instant::now());
                    }),
                }
            }
            Order::Submit {
                conversation_id,
                submission_id,
                text,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    tokio::spawn(async move {
                        gateway
                            .submit(&profile, &conversation_id, &submission_id, &text)
                            .await;
                    });
                }
                _ => core.update(|world, _, _| {
                    self.sessions()
                        .submit_failed(world, &conversation_id, &submission_id);
                }),
            },
            Order::Steer {
                conversation_id,
                submission_id,
                text,
                generation,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    tokio::spawn(async move {
                        gateway
                            .steer(&profile, &conversation_id, submission_id, generation, text)
                            .await;
                    });
                }
                _ => core.update(|world, _, _| {
                    let item_id = map::bubble_id(&submission_id);
                    self.sessions()
                        .steer_failed(world, &conversation_id, &item_id);
                }),
            },
            Order::Queue {
                conversation_id,
                submission_id,
                text,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    tokio::spawn(async move {
                        gateway
                            .queue(&profile, &conversation_id, &submission_id, &text)
                            .await;
                    });
                }
                _ => core.update(|world, _, now_ms| {
                    self.sessions()
                        .queue_failed(world, &conversation_id, &submission_id, now_ms);
                }),
            },
            Order::Replace {
                conversation_id,
                edits,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    tokio::spawn(async move {
                        gateway.replace(&profile, &conversation_id, edits).await;
                    });
                }
                _ => core.update(|world, _, _| {
                    for edit in &edits {
                        self.sessions().edit_failed(world, &conversation_id, edit);
                    }
                }),
            },
            Order::Cancel {
                conversation_id,
                submission_id,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    tokio::spawn(async move {
                        gateway
                            .cancel(&profile, &conversation_id, &submission_id)
                            .await;
                    });
                }
                _ => core.update(|world, _, now_ms| {
                    self.sessions()
                        .removal_failed(world, &conversation_id, &submission_id, now_ms);
                }),
            },
            Order::Stop {
                conversation_id,
                generation,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    tokio::spawn(async move {
                        gateway.stop(&profile, &conversation_id, generation).await;
                    });
                }
                _ => core.update(|world, _, now_ms| {
                    self.sessions().stop_failed(world, &conversation_id, now_ms);
                }),
            },
            Order::Change {
                conversation_id,
                change,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    tokio::spawn(async move {
                        let done = gateway.mutate(&profile, &conversation_id, &change).await;
                        gateway.note(Note::Changed {
                            conversation_id,
                            operation: change.operation,
                            done: done.is_ok(),
                        });
                    });
                }
                _ => core.update(|world, _, _| {
                    let operation = change.operation;
                    self.sessions()
                        .changed(world, &conversation_id, operation, false);
                }),
            },
            Order::Create { params, reply } => match gateway {
                Some(gateway) => {
                    let gateway = gateway.clone();
                    tokio::spawn(async move {
                        let _ = reply.send(gateway.create(params).await.ok());
                    });
                }
                None => {
                    let _ = reply.send(None);
                }
            },
            Order::Respond {
                conversation_id,
                request_id,
                receipt_id,
                answer,
                generation,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    tokio::spawn(async move {
                        let sent = gateway
                            .respond(&profile, &conversation_id, &request_id, &answer, generation)
                            .await;
                        if !sent {
                            gateway.note(Note::AnswerFailed {
                                conversation_id,
                                request_id,
                                receipt_id,
                            });
                        }
                    });
                }
                _ => {
                    core.update(|world, _, _| {
                        self.sessions().answer_failed(
                            world,
                            &conversation_id,
                            &request_id,
                            &receipt_id,
                        );
                    });
                    self.dirty = true;
                }
            },
            Order::ResumeQueue { conversation_id } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    tokio::spawn(async move {
                        gateway.resume_queue(&profile, &conversation_id).await;
                    });
                }
                _ => core.update(|world, _, _| {
                    self.sessions().hold_queue(world, &conversation_id);
                }),
            },
        }
    }

    /// What a call about a conversation needs.
    /// A choice that he made during a turn goes again once the session is idle: the gateway
    /// does not always keep it for the next turn.
    fn change_again(&mut self, core: &OrtziCore, gateway: &Gateway, conversation_id: &str) {
        let changes = self.sessions().held_changes(conversation_id);
        for change in changes {
            let order = Order::Change {
                conversation_id: conversation_id.to_string(),
                change,
            };
            self.order(core, Some(gateway), order);
        }
    }

    fn reach(
        &self,
        gateway: Option<&Gateway>,
        conversation_id: &str,
    ) -> (Option<Gateway>, Option<String>) {
        let profile = self.sessions().profile(conversation_id).map(str::to_string);
        (gateway.cloned(), profile)
    }

    fn read(&self, gateway: &Gateway, conversation_id: String) {
        let profile = self
            .sessions()
            .profile(&conversation_id)
            .map(str::to_string);
        if let Some(profile) = profile {
            let gateway = gateway.clone();
            tokio::spawn(async move { gateway.read(&profile, &conversation_id).await });
        }
    }

    fn note(&mut self, core: &OrtziCore, gateway: &Gateway, note: Note) {
        match note {
            Note::Link(Incoming::Closed) => {}
            Note::Link(Incoming::Event(event)) => {
                let signal = event.signal();
                if matches!(signal, Signal::RosterChanged) {
                    self.dirty = true;
                    return;
                }
                // The roster says which conversations wait, also those that are not attached.
                if matches!(signal, Signal::Asked(_) | Signal::Settled(_)) {
                    self.dirty = true;
                }
                let Some(id) = event
                    .session_id
                    .and_then(|s| self.attached.get(&s).cloned())
                else {
                    return;
                };
                let read = core.update(|world, _, now_ms| {
                    self.sessions().apply_signal(world, &id, signal, now_ms)
                });
                self.change_again(core, gateway, &id);
                if read {
                    self.read(gateway, id);
                }
            }
            Note::Listed(Ok(listing)) => {
                self.refreshing = false;
                self.profiles = listing.profiles.iter().map(|p| p.name.clone()).collect();
                self.statuses = listing.statuses.clone();
                let read = core.update(|world, is_open, now_ms| {
                    let read = self
                        .sessions()
                        .apply_listing(world, *listing, is_open, now_ms);
                    world.connection = Connection {
                        state: ConnectionState::Online,
                        message: None,
                    };
                    read
                });
                for id in read {
                    self.read(gateway, id);
                }
                if !self.models_read {
                    self.models_read = true;
                    let gateway = gateway.clone();
                    let profiles = self.profiles.clone();
                    tokio::spawn(async move {
                        let options = gateway.model_options(&profiles).await;
                        gateway.note(Note::Models(options));
                    });
                }
            }
            Note::Listed(Err(_)) => {
                self.refreshing = false;
                self.dirty = true;
                core.update(|world, _, _| {
                    if world.connection.state == ConnectionState::Connecting {
                        world.connection.message = Some(UNREADABLE.to_string());
                    }
                });
            }
            Note::Polled(statuses) => {
                self.polling = false;
                if let Some(statuses) = statuses
                    && statuses != self.statuses
                {
                    self.statuses = statuses;
                    self.dirty = true;
                }
            }
            Note::Read(id, asked, page) => core.update(|world, is_open, _| {
                let mut sessions = self.sessions();
                if let Ok(page) = page {
                    sessions.apply_page(world, &id, page, is_open);
                }
                sessions.settle(world, &id, asked);
            }),
            Note::Attached {
                conversation_id,
                live_id,
                state,
            } => {
                let read = core.update(|world, _, now_ms| {
                    let state = Signal::Info(*state);
                    self.sessions()
                        .apply_signal(world, &conversation_id, state, now_ms)
                });
                if read {
                    self.read(gateway, conversation_id.clone());
                }
                self.change_again(core, gateway, &conversation_id);
                self.attached.insert(live_id, conversation_id);
            }
            Note::Models(options) => {
                core.update(|world, _, _| self.sessions().apply_models(world, options));
            }
            Note::Changed {
                conversation_id,
                operation,
                done,
            } => {
                // Which project an archived or restored session is in, the roster says.
                self.dirty |= operation == Change::ARCHIVE;
                core.update(|world, _, _| {
                    self.sessions()
                        .changed(world, &conversation_id, operation, done);
                });
            }
            Note::QueueFailed {
                conversation_id,
                submission_id,
            } => core.update(|world, _, now_ms| {
                self.sessions()
                    .queue_failed(world, &conversation_id, &submission_id, now_ms);
            }),
            Note::EditFailed {
                conversation_id,
                edit,
            } => core.update(|world, _, _| {
                self.sessions().edit_failed(world, &conversation_id, &edit);
            }),
            Note::RemovalFailed {
                conversation_id,
                submission_id,
            } => core.update(|world, _, now_ms| {
                self.sessions()
                    .removal_failed(world, &conversation_id, &submission_id, now_ms);
            }),
            Note::ResumeFailed { conversation_id } => core.update(|world, _, _| {
                self.sessions().hold_queue(world, &conversation_id);
            }),
            Note::StopFailed { conversation_id } => core.update(|world, _, now_ms| {
                self.sessions().stop_failed(world, &conversation_id, now_ms);
            }),
            Note::AnswerFailed {
                conversation_id,
                request_id,
                receipt_id,
            } => {
                core.update(|world, _, _| {
                    self.sessions().answer_failed(
                        world,
                        &conversation_id,
                        &request_id,
                        &receipt_id,
                    );
                });
                self.dirty = true;
            }
            Note::SubmitFailed {
                conversation_id,
                submission_id,
            } => core.update(|world, _, _| {
                self.sessions()
                    .submit_failed(world, &conversation_id, &submission_id);
            }),
            Note::SteerFailed {
                conversation_id,
                submission_id,
            } => core.update(|world, _, _| {
                let item_id = map::bubble_id(&submission_id);
                self.sessions()
                    .steer_failed(world, &conversation_id, &item_id);
            }),
            Note::SteerTooLate {
                conversation_id,
                submission_id,
                text,
            } => {
                core.update(|world, _, now_ms| {
                    self.sessions().steer_to_prompt(
                        world,
                        &conversation_id,
                        &submission_id,
                        &text,
                        now_ms,
                    );
                });
                let order = Order::Submit {
                    conversation_id,
                    submission_id,
                    text,
                };
                self.order(core, Some(gateway), order);
            }
        }
    }

    fn tick(&mut self, gateway: &Gateway) {
        if self.dirty && !self.refreshing && self.refreshed.elapsed() >= REFRESH_GAP {
            self.dirty = false;
            self.refreshing = true;
            self.refreshed = Instant::now();
            let gateway = gateway.clone();
            let listed = self.sessions().listed();
            tokio::spawn(async move {
                let listing = gateway.listing(listed).await.map(Box::new);
                gateway.note(Note::Listed(listing));
            });
        }
        if !self.polling && !self.profiles.is_empty() && self.polled.elapsed() >= POLL {
            self.polling = true;
            self.polled = Instant::now();
            let gateway = gateway.clone();
            let profiles = self.profiles.clone();
            tokio::spawn(async move {
                let statuses = gateway.statuses(&profiles).await.ok();
                gateway.note(Note::Polled(statuses));
            });
        }
    }
}
