//! The backend of a real gateway. `engine` runs on a thread of its own and talks to the gateway.
//! What it hears goes into the state through `OrtziCore::update`, where `session` applies it.

mod asked;
mod attach;
pub(crate) mod auth;
mod catalog;
mod dm;
mod engine;
mod face;
mod failed;
mod kept;
mod link;
mod map;
mod notes;
mod pictures;
mod pulse;
mod queue;
pub(crate) mod reader;
#[cfg(test)]
mod recorded;
mod session;
pub(crate) mod silent;
mod subagents;
mod tasks;
mod turn;
mod unsent;
mod usage;
mod web;
mod wire;
mod words;

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::thread;
use std::time::Duration;

use serde_json::json;
use tokio::sync::mpsc;
use uuid::Uuid;

pub(crate) use self::kept::delete as delete_kept;
pub(crate) use self::map::first_message;

use self::auth::SignIn;
use self::engine::{Answer, Engine, Order};
use self::kept::Keeper;
use self::link::{Address, Credential};
use self::session::Sessions;
use self::tasks::Stopped;
use crate::backend::{
    Backend, Chunk, Command, Event, Finishing, Keeping, PictureReader, Pinner, Renamer,
    SessionMaker, Stager, Stopper, Transcriber, Unsent,
};
use crate::handle::{NOT_BUILT, refused};
use crate::state::{Conv, World};
use crate::steps::STAYS_MS;
use crate::view::{
    ApprovalDecision, Attachment, Connection, ConnectionState, Effort, PlaceRef, Task, VoiceNote,
};
use crate::{Clock, CoreListener, OrtziCore, OrtziError, SystemClock};

const NOT_CONNECTED: &str = "Not connected";
const NOT_CREATED: &str = "The gateway did not start the session";
/// What the gateway records as the maker of a session.
const SOURCE: &str = "gui";
/// How long a new session is waited for: what the core gives every call of the gateway, the
/// submission that starts a turn among them, and a moment for the answer to get here. To give up
/// sooner leaves the gateway with a session and his first message nowhere.
const CREATE_PATIENCE: Duration = link::TIMEOUT.saturating_add(Duration::from_secs(1));
const _: () = assert!(CREATE_PATIENCE.as_secs() > link::TIMEOUT.as_secs());
const TRANSCRIBE_PATIENCE: Duration = Duration::from_secs(25);
const NOT_TRANSCRIBED: &str = "The gateway could not transcribe the note";
const RENAME_PATIENCE: Duration = Duration::from_secs(4);
/// How long an app that quits waits for what he wrote. A write takes far less, and with no
/// gateway a longer wait would look like a quit that hangs.
const FINISH_PATIENCE: Duration = Duration::from_secs(5);
/// The longest title that the gateway takes.
const TITLE_LIMIT: usize = 100;
const TITLE_TOO_LONG: &str = "A name has 100 characters at most";
const NOT_RENAMED: &str = "The gateway did not take that name. Another session may have it";
const PIN_PATIENCE: Duration = Duration::from_secs(8);
const NOT_PINNED: &str = "The gateway did not pin it";
const NOT_UNPINNED: &str = "The gateway did not unpin it";
const NO_ANSWER_YET: &str = "The gateway has not answered yet";
/// A stop is the order and, when it is not taken, one reading of the list.
const STOP_PATIENCE: Duration = link::TIMEOUT.saturating_mul(2);
const NOT_STOPPED: &str = "The gateway did not stop it";
const NOT_STOPPABLE_HERE: &str = "This sub-agent cannot be stopped from here";
const BAD_ADDRESS: &str = "A gateway needs an http or https address and a token";
const BAD_PASSWORD_ADDRESS: &str =
    "A gateway needs an http or https address, a username and a password";

/// The way from the core to its engine. An order holds the core until the engine has taken it, so
/// a core that is closed right after he asked for something is still there to send it.
#[derive(Clone)]
struct Orders {
    sender: mpsc::UnboundedSender<(Order, Arc<OrtziCore>)>,
    /// Set as soon as the core is built.
    core: Arc<OnceLock<Weak<OrtziCore>>>,
}

impl Orders {
    /// Fails when the core or its engine is gone.
    fn send(&self, order: Order) -> Result<(), ()> {
        let core = self.core.get().and_then(Weak::upgrade).ok_or(())?;
        self.sender.send((order, core)).map_err(|_| ())
    }
}

struct GatewayBackend {
    address: Address,
    sessions: Arc<Mutex<Sessions>>,
    orders: Orders,
    /// How long a loss is not said.
    gap: Duration,
    /// Where the roster is kept, if the shell gave a folder.
    keeper: Option<Arc<Keeper>>,
    /// What was kept, until the core takes it at its start.
    kept: Option<kept::Roster>,
}

fn lock(sessions: &Mutex<Sessions>) -> MutexGuard<'_, Sessions> {
    sessions.lock().expect("the sessions")
}

/// What the gateway calls the three ways of answering an approval.
const DENY: &str = "deny";
const ALLOW_SESSION: &str = "session";
const ALLOW_ONCE: &str = "once";

impl GatewayBackend {
    /// How long the answer to something that he does now is waited for. After a loss it goes out
    /// when the gap is over, which a wake can start over once.
    fn patience(&self, world: &World, usual: Duration) -> Duration {
        match world.connection.state {
            ConnectionState::Returning => usual + self.gap * 2,
            _ => usual,
        }
    }

    fn change(&self, conversation_id: String, change: session::Change) {
        lock(&self.sessions).choose(&conversation_id, &change);
        let _ = self.orders.send(Order::Change {
            conversation_id,
            change,
        });
    }

    /// The core has closed the request and written the receipt, which now takes its place.
    fn answer(
        &mut self,
        world: &mut World,
        conversation_id: String,
        request_id: String,
        answer: Answer,
    ) {
        let receipt = world
            .conv(&conversation_id)
            .and_then(|c| c.items.last().cloned());
        let Some(receipt) = receipt else {
            return;
        };
        let receipt_id = receipt.id.clone();
        let (generation, way) =
            lock(&self.sessions).answered(world, &conversation_id, &request_id, receipt);
        let _ = self.orders.send(Order::Respond {
            conversation_id,
            request_id,
            receipt_id,
            answer,
            way,
            generation,
        });
    }
}

/// The id that a message is sent with, which its stored row then carries.
fn new_submission() -> String {
    Uuid::new_v4().simple().to_string()
}

/// Nothing of a gateway yet.
fn world(connection: Connection) -> World {
    World {
        connection,
        partial_roster: false,
        bots: Vec::new(),
        pinned: Vec::new(),
        projects: Vec::new(),
        held: Default::default(),
        convs: Vec::new(),
        models: Vec::new(),
        bot_offers: Default::default(),
        prefs: Default::default(),
        used_model_ids: Vec::new(),
        listed_in_use: None,
        folded: Default::default(),
        refused: Default::default(),
        questions: Default::default(),
        fallbacks: Default::default(),
        default_model_id: String::new(),
        bot_model_ids: Default::default(),
        recent_places: Vec::new(),
        other_results: Vec::new(),
        next_id: 0,
        models_listed: 0,
        catalogs: Default::default(),
        approval_modes: Default::default(),
        unasked: Default::default(),
        quotas: Default::default(),
        said: Default::default(),
        came: Vec::new(),
    }
}

impl Backend for GatewayBackend {
    fn load(&mut self, _now_ms: i64) -> World {
        let mut state = world(Connection {
            state: ConnectionState::Connecting,
            message: None,
            retry: None,
        });
        // A kept roster shows as one that a loss left: signs, held orders and the end of the
        // gap are the same.
        if let Some(kept) = self.kept.take() {
            state.connection.state = ConnectionState::Returning;
            kept.restore(&mut state);
        }
        state
    }

    fn keeping(&mut self, world: &World) -> Option<Keeping> {
        let keeper = self.keeper.clone()?;
        let sessions = lock(&self.sessions);
        // Only what the gateway has said in full in this run is written.
        if !sessions.is_whole() || world.partial_roster {
            return None;
        }
        let roster = keeper.snapshot(world, |id| sessions.is_listed(id));
        Some(Box::new(move || keeper.write(&roster)))
    }

    fn forget(&mut self) {
        if let Some(keeper) = &self.keeper {
            keeper.forget();
        }
    }

    fn finishing(&mut self) -> Option<Finishing> {
        let orders = self.orders.clone();
        Some(Box::new(move || {
            let (done, finished) = std::sync::mpsc::channel();
            if orders.send(Order::Finish(done)).is_ok() {
                // A gap that does not end drops the sender, or the wait runs out.
                let _ = finished.recv_timeout(FINISH_PATIENCE);
            }
        }))
    }

    fn command(&mut self, world: &mut World, command: Command, now_ms: i64) -> Vec<Event> {
        // The engine is gone only when the core goes, so a failed send has nobody to tell.
        match command {
            Command::RetryConnection => {
                let _ = self.orders.send(Order::Retry);
            }
            Command::Wake => {
                let _ = self.orders.send(Order::Wake);
            }
            Command::Pause => {
                let _ = self.orders.send(Order::Pause);
            }
            Command::Resume => {
                let _ = self.orders.send(Order::Resume);
            }
            Command::RefreshQuota => {
                let _ = self.orders.send(Order::RefreshQuota);
            }
            Command::Load { conversation_id } => {
                // Here and not in the engine: what he is shown next must not hold the old value.
                lock(&self.sessions).forget_switch(world, &conversation_id);
                let _ = self.orders.send(Order::Load { conversation_id });
            }
            Command::LoadOlder { conversation_id } => {
                let _ = self.orders.send(Order::LoadOlder { conversation_id });
            }
            Command::Prompt {
                conversation_id,
                item_id,
                text,
                voice_seconds,
                attached,
            } => {
                let submission_id = map::submission_of(&item_id).to_string();
                {
                    let mut sessions = lock(&self.sessions);
                    sessions.voiced(&conversation_id, &item_id, voice_seconds);
                    sessions.files_sent(&conversation_id, &attached);
                    let mut bubble = map::user_item(item_id, now_ms, &text, false);
                    map::show_files(&mut bubble, attached.files.clone());
                    let carried = attached.carried.clone();
                    let sent_as = unsent::Payload {
                        text: text.clone(),
                        attached,
                        spent: false,
                    };
                    sessions.begin(&conversation_id, &submission_id, bubble, sent_as);
                    let _ = self.orders.send(Order::Submit {
                        conversation_id,
                        submission_id,
                        text,
                        carried,
                        hidden: false,
                    });
                }
            }
            Command::Hidden {
                conversation_id,
                item_id,
                text,
            } => {
                let submission_id = map::submission_of(&item_id).to_string();
                lock(&self.sessions).begin_hidden(&conversation_id, &submission_id, now_ms);
                let _ = self.orders.send(Order::Submit {
                    conversation_id,
                    submission_id,
                    text,
                    carried: crate::backend::Carried::default(),
                    hidden: true,
                });
            }
            Command::CreateSession {
                conversation_id,
                place,
                text,
                voice_seconds,
                attached,
                unasked,
                ..
            } => {
                let bubble = world
                    .conv(&conversation_id)
                    .and_then(|c| c.items.last().cloned());
                // The session was made with his bubble in it.
                if let Some(bubble) = bubble {
                    let submission_id = map::submission_of(&bubble.id).to_string();
                    let mut sessions = lock(&self.sessions);
                    sessions.created(&conversation_id, place.bot_id);
                    sessions.voiced(&conversation_id, &bubble.id, voice_seconds);
                    sessions.files_sent(&conversation_id, &attached);
                    let carried = attached.carried.clone();
                    let sent_as = unsent::Payload {
                        text: text.clone(),
                        attached,
                        spent: false,
                    };
                    sessions.begin(&conversation_id, &submission_id, bubble, sent_as);
                    // Ahead of the message, which waits for it.
                    if unasked {
                        sessions.approving(&conversation_id, false, true);
                        let _ = self.orders.send(Order::Approve {
                            conversation_id: conversation_id.clone(),
                            mode: None,
                            switch: Some(true),
                        });
                    }
                    let _ = self.orders.send(Order::Submit {
                        conversation_id,
                        submission_id,
                        text,
                        carried,
                        hidden: false,
                    });
                }
            }
            Command::Steer {
                conversation_id,
                item_id,
                text,
                voice_seconds,
            } => {
                let submission_id = map::submission_of(&item_id).to_string();
                let generation = {
                    let mut sessions = lock(&self.sessions);
                    sessions.voiced(&conversation_id, &item_id, voice_seconds);
                    let bubble = map::user_item(item_id, now_ms, &text, true);
                    sessions.steer(world, &conversation_id, bubble)
                };
                let _ = self.orders.send(Order::Steer {
                    conversation_id,
                    submission_id,
                    text,
                    generation,
                });
            }
            Command::SetModel {
                conversation_id,
                model_id,
                effort,
            } => {
                let sessions = lock(&self.sessions);
                let change =
                    sessions.model_change(&world.models, &conversation_id, &model_id, effort);
                drop(sessions);
                if let Some(change) = change {
                    self.change(conversation_id, change);
                }
            }
            Command::ConfirmModel {
                conversation_id,
                payload,
            } => self.change(conversation_id, session::Change::confirmed(payload)),
            Command::SetEffort {
                conversation_id,
                effort,
            } => {
                let shown = world.conv(&conversation_id).map(|c| c.model_id.clone());
                let change = session::Change::effort(effort).chosen_for(shown);
                self.change(conversation_id, change);
            }
            Command::SetArchived {
                conversation_id,
                archived,
            } => self.change(conversation_id, session::Change::archived(archived)),
            Command::SetApproval {
                conversation_id,
                mode,
                switch,
            } => {
                lock(&self.sessions).approving(&conversation_id, mode.is_some(), switch.is_some());
                let _ = self.orders.send(Order::Approve {
                    conversation_id,
                    mode,
                    switch,
                });
            }
            Command::ReadApprovalMode { bot_id } => {
                let _ = self.orders.send(Order::ReadApprovalMode { bot_id });
            }
            Command::ReadCatalog { scope } => {
                let _ = self.orders.send(Order::ReadCatalog { scope });
            }
            Command::SearchMessages { number, query } => {
                let _ = self.orders.send(Order::SearchMessages { number, query });
            }
            Command::SetUnread {
                conversation_id,
                unread,
            } if !session::is_placeholder(&conversation_id) => {
                // Here and not only in the engine: it can take rows that arrived first.
                if !unread {
                    lock(&self.sessions).he_read(&conversation_id);
                }
                let _ = self.orders.send(Order::Mark {
                    conversation_id,
                    unread,
                });
            }
            Command::Queue {
                conversation_id,
                message_id,
                text,
                voice_seconds,
                attached,
            } => {
                let carried = attached.carried.clone();
                {
                    let mut sessions = lock(&self.sessions);
                    let item_id = map::bubble_id(&message_id);
                    sessions.voiced(&conversation_id, &item_id, voice_seconds);
                    sessions.files_sent(&conversation_id, &attached);
                    let id = message_id.clone();
                    sessions.queue(world, &conversation_id, id, text.clone(), attached);
                }
                let _ = self.orders.send(Order::Queue {
                    conversation_id,
                    submission_id: message_id,
                    text,
                    carried,
                });
            }
            Command::EditQueued {
                conversation_id,
                message_id,
                text,
            } => {
                let edits = lock(&self.sessions).edit_queued(
                    world,
                    &conversation_id,
                    &message_id,
                    text,
                    new_submission,
                );
                let _ = self.orders.send(Order::Replace {
                    conversation_id,
                    edits,
                });
            }
            Command::RemoveQueued {
                conversation_id,
                message_id,
            } => {
                let held = lock(&self.sessions).remove_queued(world, &conversation_id, &message_id);
                if let Some(submission_id) = held {
                    let _ = self.orders.send(Order::Cancel {
                        conversation_id,
                        submission_id,
                    });
                }
            }
            Command::Stop { conversation_id } => {
                let generation = lock(&self.sessions).stop(world, &conversation_id, now_ms);
                let _ = self.orders.send(Order::Stop {
                    conversation_id,
                    generation,
                });
            }
            Command::AnswerApproval {
                conversation_id,
                request_id,
                decision,
            } => {
                let choice = match decision {
                    ApprovalDecision::Deny => DENY,
                    ApprovalDecision::AllowSession => ALLOW_SESSION,
                    ApprovalDecision::AllowOnce => ALLOW_ONCE,
                };
                self.answer(world, conversation_id, request_id, Answer::Approval(choice));
            }
            Command::AnswerQuestion {
                conversation_id,
                request_id,
                answer,
            } => {
                self.answer(world, conversation_id, request_id, Answer::Question(answer));
            }
            Command::AnswerSecret {
                conversation_id,
                request_id,
                value,
            } => {
                self.answer(world, conversation_id, request_id, Answer::Value(value));
            }
            Command::AnswerConnection {
                conversation_id,
                request_id,
                values,
                skip,
            } => {
                if skip {
                    let Some(receipt) = world
                        .conv(&conversation_id)
                        .and_then(|c| c.items.last().cloned())
                    else {
                        return Vec::new();
                    };
                    let receipt_id = receipt.id.clone();
                    if let Some((op_id, target_name)) = lock(&self.sessions).skip_connection(
                        world,
                        &conversation_id,
                        &request_id,
                        receipt,
                    ) {
                        let _ = self.orders.send(Order::RespondConnection {
                            conversation_id,
                            op_id,
                            target_name,
                            status: "skipped",
                            values: std::collections::HashMap::new(),
                            receipt_id: Some(receipt_id),
                        });
                    }
                } else if let Some((op_id, target_name)) =
                    lock(&self.sessions).approve_connection(&conversation_id, &request_id)
                {
                    let _ = self.orders.send(Order::RespondConnection {
                        conversation_id,
                        op_id,
                        target_name,
                        status: "approved",
                        values,
                        receipt_id: None,
                    });
                }
            }
            Command::ShowPicture {
                conversation_id,
                file_id,
            } => {
                let _ = self.orders.send(Order::ShowPicture {
                    conversation_id,
                    file_id,
                });
            }
            Command::ResumeQueue { conversation_id } => {
                lock(&self.sessions).resume_queue(world, &conversation_id);
                let _ = self.orders.send(Order::ResumeQueue { conversation_id });
            }
            _ => {}
        }
        Vec::new()
    }

    fn session_maker(
        &mut self,
        world: &World,
        place: &PlaceRef,
        model_id: Option<&str>,
        effort: Option<Effort>,
    ) -> Result<Option<SessionMaker>, OrtziError> {
        if !world.connection.state.takes() {
            return Err(refused(NOT_CONNECTED));
        }
        let patience = self.patience(world, CREATE_PATIENCE);
        let project_id = place.project_id.clone();
        let mut params = json!({"profile": place.bot_id, "source": SOURCE});
        if let Some((provider, model)) = model_id.and_then(|id| id.split_once('/')) {
            params["provider"] = provider.into();
            params["model"] = model.into();
        }
        if let Some(effort) = effort {
            params["reasoning"] = json!(effort);
        }
        let orders = self.orders.clone();
        Ok(Some(Box::new(move || {
            let (reply, answer) = std::sync::mpsc::channel();
            let _ = orders.send(Order::Create {
                params,
                project_id,
                reply,
            });
            let made = answer.recv_timeout(patience).ok().flatten();
            made.ok_or_else(|| refused(NOT_CREATED))
        })))
    }

    fn renamer(
        &mut self,
        world: &World,
        conv: &Conv,
        title: &str,
    ) -> Result<Option<Renamer>, OrtziError> {
        if !world.connection.state.takes() {
            return Err(refused(NOT_CONNECTED));
        }
        let patience = self.patience(world, RENAME_PATIENCE);
        // The gateway says no more than that it failed, so what can be told is told here.
        if title.chars().count() > TITLE_LIMIT {
            return Err(refused(TITLE_TOO_LONG));
        }
        let sessions = self.sessions.clone();
        let conversation_id = conv.id.clone();
        // Sent as the call is taken, so that renames go in the order of the calls. Only the
        // answer is waited for.
        let (reply, answer) = std::sync::mpsc::channel();
        let _ = self.orders.send(Order::Rename {
            conversation_id: conversation_id.clone(),
            change: session::Change::rename(title),
            reply,
        });
        Ok(Some(Box::new(move || {
            match answer.recv_timeout(patience) {
                Ok(true) => {
                    lock(&sessions).renamed(&conversation_id);
                    Ok(())
                }
                _ => Err(refused(NOT_RENAMED)),
            }
        })))
    }

    fn pinner(
        &mut self,
        world: &World,
        conv: &Conv,
        pinned: bool,
    ) -> Result<Option<Pinner>, OrtziError> {
        self.accepts(world, conv)?;
        let patience = self.patience(world, PIN_PATIENCE);
        lock(&self.sessions).pin_asked(&conv.id, conv.pinned);
        // Sent as the call is taken, like a rename.
        let (reply, answer) = std::sync::mpsc::channel();
        let _ = self.orders.send(Order::Pin {
            conversation_id: conv.id.clone(),
            pinned,
            reply,
        });
        let not_done = if pinned { NOT_PINNED } else { NOT_UNPINNED };
        Ok(Some(Box::new(move || {
            match answer.recv_timeout(patience) {
                Ok(Ok(())) => Ok(()),
                Ok(Err(Some(reason))) => Err(refused(format!("{not_done}: {reason}"))),
                Ok(Err(None)) => Err(refused(not_done)),
                // It may still take it: what shows stays until it answers.
                Err(_) => Err(refused(NO_ANSWER_YET)),
            }
        })))
    }

    fn stopper(&mut self, conv: &Conv, task: &Task, _now_ms: i64) -> Result<Stopper, OrtziError> {
        // Sent as the call is taken, like a rename.
        let (reply, answer) = std::sync::mpsc::channel();
        let _ = self.orders.send(Order::StopTask {
            conversation_id: conv.id.clone(),
            task_id: task.id.clone(),
            kind: task.kind,
            reply,
        });
        Ok(Box::new(move || match answer.recv_timeout(STOP_PATIENCE) {
            Ok(Stopped::Taken) => Ok(()),
            Ok(Stopped::NotHere) => Err(refused(NOT_STOPPABLE_HERE)),
            Ok(Stopped::Failed) | Err(_) => Err(refused(NOT_STOPPED)),
        }))
    }

    fn stager(&mut self, bot_id: &str, attachments: Vec<Attachment>) -> Result<Stager, OrtziError> {
        let orders = self.orders.clone();
        let profile = bot_id.to_string();
        Ok(Box::new(move |conversation_id| {
            let uploads = attach::uploads(attachments)?;
            let (reply, answer) = std::sync::mpsc::channel();
            let _ = orders.send(Order::Stage {
                profile,
                conversation_id: conversation_id.to_string(),
                uploads,
                reply,
            });
            // No time limit here: each call to the gateway has its own, by the size it takes.
            let staged = answer.recv();
            staged
                .unwrap_or_else(|_| Err(NOT_CONNECTED.to_string()))
                .map_err(refused)
        }))
    }

    fn transcriber(&mut self, bot_id: &str, note: VoiceNote) -> Result<Transcriber, OrtziError> {
        let orders = self.orders.clone();
        let profile = bot_id.to_string();
        Ok(Box::new(move || {
            let (reply, answer) = std::sync::mpsc::channel();
            let _ = orders.send(Order::Transcribe {
                profile,
                note,
                reply,
            });
            let heard = answer.recv_timeout(TRANSCRIBE_PATIENCE).ok().flatten();
            heard.ok_or_else(|| refused(NOT_TRANSCRIBED))
        }))
    }

    fn get_file(&mut self, conversation_id: &str, file_id: &str, chunks: mpsc::Sender<Chunk>) {
        let _ = self.orders.send(Order::GetFile {
            conversation_id: conversation_id.to_string(),
            file_id: file_id.to_string(),
            chunks,
        });
    }

    fn picture_reader(&mut self, image_id: &str) -> Option<PictureReader> {
        let (reply, answer) = std::sync::mpsc::channel();
        let _ = self.orders.send(Order::ReadPicture {
            image_id: image_id.to_string(),
            reply,
        });
        // The size and the content are two calls.
        Some(Box::new(move || {
            answer.recv_timeout(link::TIMEOUT.saturating_mul(2)).ok()
        }))
    }

    fn take_unsent(
        &mut self,
        world: &mut World,
        conversation_id: &str,
        item_id: &str,
    ) -> Option<Unsent> {
        lock(&self.sessions).take_unsent(world, conversation_id, item_id)
    }

    fn bubble_id(&mut self, _world: &mut World) -> String {
        map::bubble_id(&new_submission())
    }

    fn queued_id(&mut self, _world: &mut World) -> String {
        new_submission()
    }

    fn sends_to_queue(&self, conv: &Conv) -> bool {
        lock(&self.sessions).sends_to_queue(&conv.id)
    }

    fn accepts(&self, world: &World, conv: &Conv) -> Result<(), OrtziError> {
        if !world.connection.state.takes() {
            return Err(refused(NOT_CONNECTED));
        }
        // A first bot chat comes later.
        if session::is_placeholder(&conv.id) {
            return Err(refused(NOT_BUILT));
        }
        Ok(())
    }

    fn push_auth(&self) -> Option<crate::push::PushAuth> {
        Some(self.address.push_auth())
    }
}

fn invalid(reason: &str) -> OrtziError {
    OrtziError::Invalid {
        reason: reason.to_string(),
    }
}

/// Internal pacing of the gateway loop, exposed only so tests do not wait on the product's
/// wall-clock intervals. Not part of the shell API or generated bindings.
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub struct GatewayTiming {
    pub tick: Duration,
    pub refresh_gap: Duration,
    pub poll: Duration,
    pub first_retry: Duration,
    pub longest_retry: Duration,
    /// How long a try to connect goes on alone.
    pub beside: Duration,
    /// How long nothing says that the connection is lost.
    pub gap: Duration,
    /// How long a connection may be silent while an answer is due.
    pub silence: Duration,
    /// The same after a wake.
    pub check: Duration,
    /// More time than this between two ticks was a sleep.
    pub sleep: Duration,
    pub task_poll: Duration,
    pub task_gap: Duration,
    /// How long after an answer the quota is asked for again, as an ask only starts the reading.
    pub quota_again: Duration,
    /// The same for the last time, when a provider still has no reading.
    pub quota_last: Duration,
    /// The least time between two readings of the quota.
    pub quota_gap: Duration,
    /// How long a closed conversation with nothing of his under way is kept.
    pub let_go: Duration,
    /// How long the status line goes on saying a step that is over, when no other one begins.
    pub step_stays: Duration,
    /// How long he has not typed when the messages are searched.
    pub typed: Duration,
    /// The least time between two writes of the kept roster.
    pub keep_gap: Duration,
    /// How long after a change the list that is read may still not show what holds.
    pub notice_window: Duration,
}

impl Default for GatewayTiming {
    fn default() -> Self {
        Self {
            tick: engine::TICK,
            refresh_gap: engine::REFRESH_GAP,
            poll: engine::POLL,
            first_retry: engine::FIRST_RETRY,
            longest_retry: engine::LONGEST_RETRY,
            beside: engine::BESIDE,
            gap: engine::GAP,
            silence: engine::SILENCE,
            check: engine::CHECK,
            sleep: engine::SLEEP,
            task_poll: tasks::POLL,
            task_gap: tasks::GAP,
            quota_again: engine::quota::AGAIN,
            quota_last: engine::quota::LAST,
            quota_gap: engine::quota::GAP,
            let_go: engine::follow::LET_GO,
            step_stays: Duration::from_millis(STAYS_MS as u64),
            typed: engine::said::TYPED,
            keep_gap: engine::KEEP_GAP,
            notice_window: engine::NOTICE_WINDOW,
        }
    }
}

pub(crate) fn start(
    listener: Arc<dyn CoreListener>,
    url: &str,
    token: &str,
    folder: Option<String>,
) -> Result<Arc<OrtziCore>, OrtziError> {
    let clock = Arc::new(SystemClock);
    let timing = GatewayTiming::default();
    start_with_timing(listener, clock, url, token, folder, timing)
}

pub(crate) fn start_with_timing(
    listener: Arc<dyn CoreListener>,
    clock: Arc<dyn Clock>,
    url: &str,
    token: &str,
    folder: Option<String>,
    timing: GatewayTiming,
) -> Result<Arc<OrtziCore>, OrtziError> {
    let credential = Credential::Token(token.to_string());
    let address = Address::parse(url, credential).filter(|_| !token.is_empty());
    let address = address.ok_or_else(|| invalid(BAD_ADDRESS))?;
    connect(listener, clock, address, folder, timing)
}

pub(crate) fn start_with_password(
    listener: Arc<dyn CoreListener>,
    url: &str,
    username: &str,
    password: &str,
    folder: Option<String>,
) -> Result<Arc<OrtziCore>, OrtziError> {
    let timing = GatewayTiming::default();
    start_with_password_and_timing(listener, url, username, password, folder, timing)
}

pub(crate) fn start_with_password_and_timing(
    listener: Arc<dyn CoreListener>,
    url: &str,
    username: &str,
    password: &str,
    folder: Option<String>,
    timing: GatewayTiming,
) -> Result<Arc<OrtziCore>, OrtziError> {
    let credential = Credential::Password(Arc::new(SignIn::new(username, password)));
    let address =
        Address::parse(url, credential).filter(|_| !username.is_empty() && !password.is_empty());
    let address = address.ok_or_else(|| invalid(BAD_PASSWORD_ADDRESS))?;
    connect(listener, Arc::new(SystemClock), address, folder, timing)
}

fn connect(
    listener: Arc<dyn CoreListener>,
    clock: Arc<dyn Clock>,
    address: Address,
    folder: Option<String>,
    timing: GatewayTiming,
) -> Result<Arc<OrtziCore>, OrtziError> {
    let sessions = Arc::new(Mutex::new(Sessions::default()));
    let (sender, inbox) = mpsc::unbounded_channel();
    let orders = Orders {
        sender,
        core: Arc::default(),
    };
    let held = orders.core.clone();
    let folder = folder.filter(|folder| !folder.is_empty());
    let keeper = folder.map(|folder| Arc::new(Keeper::new(&folder, address.identity())));
    let kept = keeper.as_ref().and_then(|keeper| keeper.read());
    let returning = kept.is_some();
    let backend = GatewayBackend {
        address: address.clone(),
        sessions: sessions.clone(),
        orders,
        gap: timing.gap,
        keeper,
        kept,
    };
    let core = OrtziCore::start(listener, clock, Box::new(backend));
    held.set(Arc::downgrade(&core)).expect("it is set once");
    let mut engine = Engine::new(Arc::downgrade(&core), sessions, address, timing);
    if returning {
        engine.return_to_kept();
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime for the gateway");
    thread::spawn(move || runtime.block_on(engine.run(inbox)));
    Ok(core)
}
