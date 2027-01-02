//! The loop that talks to the gateway. It never waits for the network itself: each call runs as a
//! task of its own, which reports back into the one inbox.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use futures_util::future::{join_all, try_join_all};
use futures_util::stream::{FuturesUnordered, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{Notify, mpsc, watch};
use tokio::task::{AbortHandle, JoinHandle};
use tokio::time::{MissedTickBehavior, interval, sleep_until};
use uuid::Uuid;

use super::DENY;
use super::asked::{Asked, Way};
use super::attach::{self, Upload};
use super::link::{self, Address, Incoming, LinkError, Rest, Rpc};
use super::map;
use super::pulse::SLOWEST_UPLOAD;
use super::queue::Replacement;
use super::session::{
    ABOUT_TO_START, Change, Fences, Listing, Outcome, Reported, Sessions, Statuses, WAITING,
};
use super::subagents::Told;
use super::tasks::{self, Processes, Stopped, Subagents};
use super::unsent::{Failure, UNREACHABLE};
use super::usage;
use super::wire::{
    ActiveSessions, Asset, Event, Guard, Method, ModelOptions, ModelUsage, Profile, ProjectTree,
    ReadState, Replay, Resumed, SKILLS_CHANGED, Signal, StoredSession, SubagentRoster, Submitted,
    Transcript, TreeProject, UsedModel,
};
use crate::OrtziCore;
use crate::backend::{Attached, Carried, Chunk, Secret};
use crate::chat_files;
use crate::picture::Picture;
use crate::said::Hit;
use crate::slash::{Catalog, Scope};
use crate::view::{Approval, Connection, ConnectionState, FileKind, Retry, TaskKind, VoiceNote};

/// Followed by the name of the file.
const NOT_TAKEN: &str = "The gateway could not take";

const TREE_PATH: &str = "api/profiles/projects/tree";
const USAGE_PATH: &str = "api/analytics/models";
/// How far back the models that he used count for the first list of them.
const USAGE_DAYS: &str = "90";
/// The rows that an opened conversation starts with, and that each older page adds.
const NEWEST_ROWS: u32 = 200;
/// The most pages of older rows that one ask reads: while they show nothing above the chat, or
/// while an ended turn is not all in the newest rows.
const OLDER_PAGES: u32 = 25;
/// The rows that show first: some screens of them, a fraction of the whole page to send.
const FIRST_ROWS: u32 = 40;
/// The rows that say how a subagent ended.
const LAST_ROWS: u32 = 3;
/// The stored file of a bot that is its picture.
const AVATAR: &str = "avatar";
pub(super) const TICK: Duration = Duration::from_millis(250);
/// Changes often come in bursts.
pub(super) const REFRESH_GAP: Duration = Duration::from_millis(500);
/// How often the gateway is asked what works and what waits.
pub(super) const POLL: Duration = Duration::from_secs(2);
pub(super) const FIRST_RETRY: Duration = Duration::from_millis(200);
pub(super) const LONGEST_RETRY: Duration = Duration::from_secs(3);
/// Short enough that a fourth try begins, and gets in, before `GAP` is over: the network may pass
/// nothing for two seconds after a return.
pub(super) const BESIDE: Duration = Duration::from_millis(800);
pub(super) const GAP: Duration = Duration::from_secs(3);
pub(super) const SILENCE: Duration = Duration::from_secs(10);
pub(super) const CHECK: Duration = Duration::from_secs(2);
pub(super) const SLEEP: Duration = Duration::from_secs(2);
pub(super) const KEEP_GAP: Duration = Duration::from_secs(2);
/// The gateway keeps its list of sessions for 5 s, and can keep one that was read while a write
/// landed. It also tells of changed sessions at most every 2 s, and only when they differ from
/// what it told last: one that is undone within that is never told.
pub(super) const NOTICE_WINDOW: Duration = Duration::from_secs(6);

const STARTING: &str = "The gateway is starting";
const UNAUTHORIZED: &str = "The gateway refused the token";
const REFUSED_PASSWORD: &str = "The gateway refused the username or the password";
const NO_PASSWORD_SIGN_IN: &str = "The gateway has no password sign-in";
const BUSY: &str = "The gateway asks to wait before another sign-in";
/// Followed by the address.
const NOT_ACCEPTED: &str = "The gateway does not accept the address";
const REFUSED: &str = "The gateway refused the connection";
const UNREADABLE: &str = "The gateway gave no roster";
const LOST: &str = "Connection lost";
const TRANSCRIBE_PATH: &str = "api/audio/transcribe";

mod approvals;
mod catalogs;
mod files;
pub(super) mod follow;
mod pause;
pub(super) mod quota;
pub(super) mod roster;
pub(super) mod said;
pub(super) use approvals::Changing;
use roster::Bots;

/// What the core asks for.
pub(crate) enum Order {
    /// Make sure of the connection.
    Wake,
    /// He pressed "Retry".
    Retry,
    /// The app is not in front of him any more.
    Pause,
    /// It is in front of him again.
    Resume,
    /// Read the quota anew.
    RefreshQuota,
    /// Answers once what he wrote before it has had its answer from the gateway.
    Finish(Sender<()>),
    SearchMessages {
        number: u64,
        query: String,
    },
    Load {
        conversation_id: String,
    },
    LoadOlder {
        conversation_id: String,
    },
    Submit {
        conversation_id: String,
        submission_id: String,
        text: String,
        carried: Carried,
        /// A widget asks it: the gateway stores no message that shows.
        hidden: bool,
    },
    /// Take the files of one message to the gateway.
    Stage {
        profile: String,
        conversation_id: String,
        uploads: Vec<Upload>,
        /// Takes how the message refers to them, or why it is refused.
        reply: Sender<Result<Attached, String>>,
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
        carried: Carried,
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
    /// Set the approval mode of the conversation's bot, its switch, or both.
    Approve {
        conversation_id: String,
        mode: Option<Approval>,
        switch: Option<bool>,
    },
    ReadApprovalMode {
        bot_id: String,
    },
    /// Have the skills and commands of a session or a bot.
    ReadCatalog {
        scope: Scope,
    },
    /// Write the read mark of a session.
    Mark {
        conversation_id: String,
        unread: bool,
    },
    Create {
        params: Value,
        /// Its folder is read when the order goes out: a listing says it.
        project_id: Option<String>,
        /// Takes the id of the new session, or nothing.
        reply: Sender<Option<String>>,
    },
    Pin {
        conversation_id: String,
        pinned: bool,
        /// Takes the outcome, with the reason when the gateway gave one.
        reply: Sender<Result<(), Option<String>>>,
    },
    Rename {
        conversation_id: String,
        change: Change,
        /// Takes whether the gateway took the title.
        reply: Sender<bool>,
    },
    StopTask {
        conversation_id: String,
        task_id: String,
        kind: TaskKind,
        reply: Sender<Stopped>,
    },
    /// He wants to see a picture that is not there.
    ShowPicture {
        conversation_id: String,
        file_id: String,
    },
    /// Read a picture again whose content is not held any more.
    ReadPicture {
        image_id: String,
        /// Takes the picture. Dropped without it: it is not to be had.
        reply: Sender<Arc<Picture>>,
    },
    GetFile {
        conversation_id: String,
        file_id: String,
        chunks: mpsc::Sender<Chunk>,
    },
    Transcribe {
        /// The bot whose speech-to-text hears the note.
        profile: String,
        note: VoiceNote,
        /// Takes the words, or nothing.
        reply: Sender<Option<String>>,
    },
    Respond {
        conversation_id: String,
        request_id: String,
        /// The item that says what he answered.
        receipt_id: String,
        answer: Answer,
        way: Way,
        generation: Option<u64>,
    },
    RespondConnection {
        conversation_id: String,
        op_id: String,
        target_name: String,
        status: &'static str,
        values: HashMap<String, Secret>,
        receipt_id: Option<String>,
    },
}

/// What he answered to the request of a turn.
pub(crate) enum Answer {
    Approval(&'static str),
    Question(String),
    Value(Secret),
}

impl Answer {
    fn text(&self) -> &str {
        match self {
            Answer::Approval(choice) => choice,
            Answer::Question(text) => text,
            Answer::Value(value) => value.reveal(),
        }
    }
}

/// What the gateway says of a steer that the bot reads now, and of one that it did not take.
const REDIRECTED: &str = "redirected";
const REJECTED: &str = "rejected";

/// The reason with which the gateway refuses to steer a turn that is over.
const STALE: &str = "stale_generation";

fn too_late(error: &LinkError) -> bool {
    // A refusal that names the present run is about a run that has passed.
    matches!(error, LinkError::Moved { .. })
        || matches!(error, LinkError::Refused(reason) if reason == STALE)
}

/// What a task reports.
enum Note {
    /// The connection of this number is made.
    Connected(u64, Rpc),
    Approvals(approvals::Told),
    /// What was asked for in this era of the catalogs.
    Catalog(Scope, u64, Result<Catalog, LinkError>),
    /// A try of this number to connect failed.
    Unconnected(u64, LinkError),
    /// What the connection of this number hears.
    Link(u64, Incoming),
    /// The events of this session are now heard under its live id.
    Joining {
        conversation_id: String,
        live_id: String,
    },
    /// What the gateway says of a session that was taken up, and what it replayed.
    CaughtUp {
        conversation_id: String,
        answer: Option<Box<Reported>>,
        replayed: Vec<Event>,
        /// Some of what the gateway was asked to replay is gone.
        lost: bool,
    },
    /// The status line has said the step that ended last for long enough.
    StepRests {
        conversation_id: String,
        step_id: String,
    },
    /// The first roster, ahead of the rest of its listing, by the connection of this number.
    FirstListed(u64, Box<Listing>),
    /// A whole listing, by the connection of this number.
    Listed(u64, Result<Box<Listing>, LinkError>),
    Polled(Option<BTreeMap<String, Statuses>>),
    /// The gateway has taken a write to a session of this bot.
    Wrote(String),
    /// The read mark of a bot chat, and the number of the ask that it answers.
    Marked(String, u64, ReadState),
    /// A conversation's rows, whether they are a whole page, and when they were asked for.
    Read(String, bool, Instant, Result<Transcript, LinkError>),
    /// The rows before a newest page that waits for them, and how many more pages may follow.
    ReadBack(Box<Newest>, u32, Result<Transcript, LinkError>),
    /// The rows before the held ones: the conversation, the cursor that they were read from, how
    /// many more pages may be read on, and the page.
    Older(String, String, u32, Result<Transcript, LinkError>),
    /// What the search of the messages gave.
    Said(said::Found),
    /// What the messages say of the chats that were read for the search of this number.
    SaidRead(u64, Vec<Hit>),
    Attached {
        conversation_id: String,
        live_id: String,
        /// What runs and what waits at the moment of attaching.
        answer: Box<Reported>,
    },
    /// What each profile is offered, and what the sessions of all of them used.
    Models(Vec<(String, ModelOptions)>, Vec<UsedModel>),
    /// The same of some profiles, for their quota, and the number of the ask that it answers.
    Quota(u64, Vec<(String, ModelOptions)>),
    /// What runs for a conversation, as it was asked for then. A list that could not be read is
    /// missing.
    Tasks(String, Instant, Option<Processes>, Option<Subagents>),
    /// The sessions of a bot that subagents run for, as they were asked for then.
    AtWork(String, Instant, Option<HashSet<String>>),
    /// The own conversation of a subagent, by the conversation that it is of and its id.
    Subagent(String, String, Option<Told>),
    /// What came of stopping a task, by conversation and task, and who waits to hear it.
    TaskStopped(String, String, Stopped, Sender<Stopped>),
    /// A bot's stored picture. Not `Debug`: it is never written to a log.
    Picture(String, Result<Asset, LinkError>),
    /// What came of asking for a file, by its conversation and its id. Not `Debug`: it is never
    /// written to a log.
    FileTold(String, String, chat_files::Told),
    Pinned {
        conversation_id: String,
        pinned: bool,
        outcome: Result<(), Option<String>>,
        reply: Sender<Result<(), Option<String>>>,
    },
    Changed {
        conversation_id: String,
        change: Change,
        outcome: Outcome,
        /// When the gateway answered it.
        answered: Instant,
        /// What the session runs with, asked for after that.
        read_back: Option<Box<Reported>>,
    },
    QueueFailed {
        conversation_id: String,
        submission_id: String,
        failure: Failure,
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
    ConnectionAnswerFailed {
        conversation_id: String,
        op_id: String,
        target_name: String,
        receipt_id: Option<String>,
    },
    SubmitFailed {
        conversation_id: String,
        submission_id: String,
        failure: Failure,
    },
    /// The gateway ran this message before: it was sent again after its answer was lost.
    RanAlready {
        conversation_id: String,
        submission_id: String,
    },
    SteerFailed {
        conversation_id: String,
        submission_id: String,
        failure: Failure,
    },
    /// The turn took the steer.
    Steered {
        conversation_id: String,
        submission_id: String,
        /// The submission id under which the gateway stores its row, when it says one.
        stored_as: Option<String>,
        /// The bot reads it now: what it was writing ends where it is.
        at_once: bool,
    },
    /// The turn was over before the steer arrived.
    SteerTooLate {
        conversation_id: String,
        submission_id: String,
        text: String,
    },
}

/// His writes that are on their way to the gateway. Each one holds an end of the channel while
/// it runs, so that whoever ends the core can wait until none is left.
#[derive(Clone, Default)]
struct Writes(watch::Sender<()>);

impl Writes {
    fn spawn(&self, write: impl Future<Output = ()> + Send + 'static) -> JoinHandle<()> {
        let under_way = self.0.subscribe();
        tokio::spawn(async move {
            write.await;
            drop(under_way);
        })
    }

    async fn done(&self) {
        self.0.closed().await;
    }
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
    /// Held by each write of a session.
    writing: Arc<tokio::sync::Mutex<()>>,
}

impl Gateway {
    fn note(&self, note: Note) {
        // The inbox closes when the engine stops: then there is nobody to tell.
        let _ = self.notes.send(note);
    }

    async fn resume(&self, profile: &str, id: &str) -> Result<Resumed, LinkError> {
        let params = json!({"profile": profile, "session_id": id, "omit_messages": true});
        self.rpc.call(Method::Resume, params).await
    }

    /// Takes up a session: its events arrive here from now on, and a turn that was not told to
    /// its end is replayed. `mark` is the last event that was heard of it.
    async fn catch_up(&self, profile: &str, id: String, mark: Option<Mark>) {
        let asked = Instant::now();
        let Ok(resumed) = self.resume(profile, &id).await else {
            self.note(Note::CaughtUp {
                conversation_id: id,
                answer: None,
                replayed: Vec::new(),
                lost: false,
            });
            return;
        };
        self.note(Note::Joining {
            conversation_id: id.clone(),
            live_id: resumed.session_id.clone(),
        });
        self.read_approvals(profile, &id, &resumed.session_id);
        let mut replayed = Vec::new();
        let mut lost = false;
        let unfinished = super::lock(&self.sessions).unfinished(&id);
        if resumed.state.running == Some(true) || unfinished.is_some() {
            // Only a turn that was heard from its start can be taken up where it was left.
            let heard = unfinished.as_ref().is_some_and(|turn| turn.heard);
            let seen = mark
                .filter(|mark| heard && Some(&mark.epoch) == resumed.replay_epoch.as_ref())
                .map(|mark| mark.seq);
            let params = json!({
                "profile": profile, "session_id": resumed.session_id,
                "last_seen": seen.unwrap_or_default(), "replay_epoch": resumed.replay_epoch,
            });
            let replay: Result<Replay, _> = self.rpc.call(Method::EventsSince, params).await;
            lost = replay
                .as_ref()
                .map_or(true, |r| r.truncated || r.snapshot_required);
            replayed = replay.map(|replay| replay.events).unwrap_or_default();
            // With nothing to go on from, the turns before the unfinished one are left out, or
            // those before the one that runs.
            if seen.is_none() {
                // A turn that has not begun, while nothing runs: without a start of its own in
                // the replay, all of it is about earlier turns.
                let waits = resumed.state.running != Some(true)
                    && unfinished.as_ref().is_some_and(|turn| !turn.started);
                let admission = unfinished.and_then(|turn| turn.admission_id);
                let starts = |e: &Event| matches!(e.signal(), Signal::TurnStarted { .. });
                let own = replayed
                    .iter()
                    .position(|e| starts(e) && admission.is_some() && e.admission_id == admission);
                if own.is_none() && waits {
                    replayed.clear();
                }
                let start = own.or_else(|| replayed.iter().rposition(starts));
                replayed.drain(..start.unwrap_or_default());
            }
        }
        let pending_connection = resumed
            .pending_connection
            .as_ref()
            .filter(|c| !c.op_id.is_empty() && c.settled != Some(true))
            .cloned()
            .map(Asked::by_connection);
        self.note(Note::CaughtUp {
            conversation_id: id,
            answer: Some(Box::new(Reported {
                asked,
                state: resumed.whole_state(),
                pending_connection,
            })),
            replayed,
            lost,
        });
    }

    /// Asks what runs for an attached session.
    async fn tasks(&self, profile: &str, id: String, live_id: String) {
        let asked = Instant::now();
        let params = json!({"profile": profile, "session_id": live_id});
        let (processes, subagents) = tokio::join!(
            self.rpc.call(Method::Processes, params.clone()),
            self.rpc.call(Method::Subagents, params),
        );
        self.note(Note::Tasks(id, asked, processes.ok(), subagents.ok()));
    }

    /// Asks which sessions of a bot subagents run for, attached or not. An older gateway cannot
    /// tell.
    async fn at_work(&self, profile: &str) -> Option<HashSet<String>> {
        let params = json!({"profile": profile});
        let roster: Result<SubagentRoster, _> = self.rpc.call(Method::SubagentRoster, params).await;
        roster.ok().map(SubagentRoster::sessions)
    }

    /// Reads the end of the own conversation of a subagent.
    async fn subagent(&self, profile: &str, id: String, subagent_id: String) {
        let params = json!({
            "profile": profile, "session_id": id, "subagent_id": subagent_id,
            "order": "latest", "limit": LAST_ROWS,
        });
        let told = self.rpc.call(Method::Transcript, params).await.ok();
        self.note(Note::Subagent(id, subagent_id, told));
    }

    /// Has a task stopped. When the order is not taken, the list says why: a task that is not
    /// on it has ended already.
    async fn stop_task(
        &self,
        profile: &str,
        live_id: &str,
        task_id: &str,
        kind: TaskKind,
    ) -> Stopped {
        let mut params = json!({"profile": profile, "session_id": live_id});
        let (order, key) = match kind {
            TaskKind::Process => (Method::StopProcess, "process_id"),
            TaskKind::Subagent => (Method::StopSubagent, "subagent_id"),
        };
        let listed = params.clone();
        params[key] = json!(task_id);
        let ordered: Result<tasks::Ordered, _> = self.rpc.call(order, params).await;
        if ordered.is_ok_and(|answer| answer.taken(kind)) {
            return Stopped::Taken;
        }
        let runs = match kind {
            TaskKind::Process => {
                let list: Result<Processes, _> = self.rpc.call(Method::Processes, listed).await;
                list.map(|list| list.runs(task_id))
            }
            TaskKind::Subagent => {
                let list: Result<Subagents, _> = self.rpc.call(Method::Subagents, listed).await;
                list.map(|list| list.runs(task_id))
            }
        };
        match (runs, kind) {
            (Ok(false), _) => Stopped::Taken,
            (Ok(true), TaskKind::Subagent) => Stopped::NotHere,
            _ => Stopped::Failed,
        }
    }

    /// Attaches to a session, so that its events arrive here.
    async fn attach(&self, profile: &str, id: &str) -> Result<Resumed, LinkError> {
        let asked = Instant::now();
        let resumed = self.resume(profile, id).await?;
        let pending_connection = resumed
            .pending_connection
            .as_ref()
            .filter(|c| !c.op_id.is_empty() && c.settled != Some(true))
            .cloned()
            .map(Asked::by_connection);
        self.note(Note::Attached {
            conversation_id: id.to_string(),
            live_id: resumed.session_id.clone(),
            answer: Box::new(Reported {
                asked,
                state: resumed.whole_state(),
                pending_connection,
            }),
        });
        Ok(resumed)
    }

    /// Changes something of a session, naming the state that it is in.
    /// The guard that stopped the change, when one did: then nothing was changed.
    async fn mutate(
        &self,
        profile: &str,
        id: &str,
        change: &Change,
    ) -> Result<Option<Guard>, LinkError> {
        // A pick is for the agent of the session, so the session is taken up for it. The rest
        // is stored, and a take-up would build an agent for nothing.
        if change.picks() {
            let state = self.attach(profile, id).await?.state;
            let mut sessions = self.sessions();
            sessions.hear_fences(id, state.revision, state.execution_generation);
        }
        // Writes go one at a time: each names what the one before it left.
        let _writing = self.writing.lock().await;
        let mut fences = self.sessions().fences(id);
        let request_id = Uuid::new_v4().to_string();
        let mut moved = false;
        loop {
            let params = json!({
                "profile": profile, "session_id": id, "request_id": request_id,
                "expected_revision": fences.revision, "expected_generation": fences.generation,
                "operation": change.operation, "payload": change.payload,
            });
            match self.rpc.call::<Value>(Method::Mutate, params).await {
                Err(LinkError::Moved {
                    revision,
                    generation,
                }) if !moved => {
                    moved = true;
                    fences = Fences {
                        revision,
                        generation,
                    };
                }
                Ok(said) => {
                    let revision = said["revision"].as_u64();
                    let generation = said["execution_generation"].as_u64();
                    let guard = Guard::of(&said);
                    let mut sessions = self.sessions();
                    sessions.hear_fences(id, revision, generation);
                    if guard.is_none() {
                        sessions.wrote(id, change);
                        self.note(Note::Wrote(profile.to_string()));
                    }
                    return Ok(guard);
                }
                Err(error) => return Err(error),
            }
        }
    }

    async fn model_options(&self, profiles: &[String]) -> Vec<(String, ModelOptions)> {
        let mut options = Vec::new();
        for profile in profiles {
            // As the official picker asks: only the providers that he set up.
            let params = json!({"profile": profile, "explicit_only": true});
            if let Ok(found) = self.rpc.call(Method::ModelOptions, params).await {
                options.push((profile.clone(), found));
            }
        }
        options
    }

    /// The models that conversations of these profiles were held with. A gateway that does not
    /// say has none.
    async fn used_models(&self, profiles: &[String]) -> Vec<UsedModel> {
        let mut used = Vec::new();
        for profile in profiles {
            let query = [("profile", profile.as_str()), ("days", USAGE_DAYS)];
            let found = self.rest.get_with::<ModelUsage>(USAGE_PATH, &query).await;
            if let Ok(found) = found {
                used.extend(found.models.into_iter().filter(UsedModel::chosen));
            }
        }
        used
    }

    /// Makes a session and returns its id. The gateway attaches its maker to it.
    async fn create(&self, params: Value) -> Result<String, LinkError> {
        let asked = Instant::now();
        let made: Resumed = self.rpc.call(Method::Create, params).await?;
        let id = made.session_id.clone();
        self.note(Note::Attached {
            conversation_id: id.clone(),
            live_id: id.clone(),
            answer: Box::new(Reported {
                asked,
                state: made.whole_state(),
                pending_connection: None,
            }),
        });
        Ok(id)
    }

    /// The words of a voice note, by the speech-to-text of the bot. Neither is ever logged.
    async fn transcribe(&self, profile: &str, note: &VoiceNote) -> Result<String, LinkError> {
        #[derive(Deserialize)]
        struct Heard {
            transcript: String,
        }
        let data_url = format!("data:{};base64,{}", note.mime_type, note.audio_base64);
        let body = json!({"data_url": data_url, "mime_type": note.mime_type});
        let query = [("profile", profile)];
        let heard: Heard = self
            .rest
            .post(TRANSCRIBE_PATH, &query, &body, link::TIMEOUT)
            .await?;
        Ok(heard.transcript)
    }

    /// Takes the files of one message to the gateway: each picture to the image cache of the
    /// bot, any other file to the session. None of their content is ever logged.
    async fn stage(
        &self,
        profile: &str,
        id: &str,
        uploads: Vec<Upload>,
    ) -> Result<Attached, String> {
        let mut attached = Attached::default();
        let mut live = None;
        for mut upload in uploads {
            let taken = self.take(profile, id, &upload, &mut live, &mut attached.carried);
            let key = taken.await.map_err(|error| match error {
                LinkError::Unreachable | LinkError::Unanswered => Failure::from(error).reason,
                _ => format!("{NOT_TAKEN} {}", upload.shown.name),
            })?;
            upload.shown.id = chat_files::id_of(&key);
            attached.files.push(upload.shown);
            attached.shown.extend(upload.picture);
        }
        Ok(attached)
    }

    /// Takes one file, and notes in `carried` how the message is to refer to it. `live` is the
    /// attachment to the session, made for the first file that needs one. Gives what the file is
    /// known by from now on.
    async fn take(
        &self,
        profile: &str,
        id: &str,
        upload: &Upload,
        live: &mut Option<String>,
        carried: &mut Carried,
    ) -> Result<String, LinkError> {
        #[derive(Deserialize)]
        struct Picture {
            path: String,
            mime_type: String,
        }
        #[derive(Deserialize)]
        struct Staged {
            ref_text: String,
        }
        let size = upload.data_url.len() as u64;
        // An upload is given longer than a call, by its size.
        let patience = link::TIMEOUT + Duration::from_secs(size / SLOWEST_UPLOAD);
        let name = &upload.shown.name;
        if upload.shown.kind == FileKind::Image {
            let body = json!({"data_url": upload.data_url, "filename": name});
            let query = [("profile", profile)];
            let picture: Picture = self
                .rest
                .post(attach::IMAGE_UPLOAD_PATH, &query, &body, patience)
                .await?;
            let key = attach::key(&picture.path, true).to_string();
            carried.pictures.push((picture.path, picture.mime_type));
            return Ok(key);
        }
        let live_id = match live {
            Some(live_id) => live_id,
            None => live.insert(self.attach(profile, id).await?.session_id),
        };
        let params = json!({
            "profile": profile, "session_id": live_id,
            "data_url": upload.data_url, "name": name,
        });
        let staged: Staged = self
            .rpc
            .call_within(Method::FileAttach, params, patience)
            .await?;
        let reference = staged.ref_text;
        let key = attach::referred(&reference)
            .unwrap_or(&reference)
            .to_string();
        carried.references.push(reference);
        Ok(key)
    }

    async fn page(&self, profile: &str, id: &str, limit: u32) -> Result<Transcript, LinkError> {
        let params = json!({
            "profile": profile, "session_id": id, "limit": limit, "order": "latest",
        });
        self.rpc.call(Method::Transcript, params).await
    }

    async fn older(&self, profile: &str, id: &str, cursor: &str) -> Result<Transcript, LinkError> {
        let params = json!({
            "profile": profile, "session_id": id, "limit": NEWEST_ROWS, "order": "latest",
            "cursor": cursor,
        });
        self.rpc.call(Method::Transcript, params).await
    }

    async fn read(&self, profile: &str, id: &str) {
        let asked = Instant::now();
        let page = self.page(profile, id, NEWEST_ROWS).await;
        self.note(Note::Read(id.to_string(), true, asked, page));
    }

    /// The first thing that shows of a conversation: its end, without waiting to take it up.
    async fn glance(&self, profile: &str, id: &str) {
        let asked = Instant::now();
        let page = self.page(profile, id, FIRST_ROWS).await;
        self.note(Note::Read(id.to_string(), false, asked, page));
    }

    /// What is new after the row `held`: the newest page, or all of a conversation's start when
    /// that page does not reach the row.
    async fn read_since(&self, profile: &str, id: &str, held: i64) {
        let asked = Instant::now();
        match self.page(profile, id, FIRST_ROWS).await {
            Ok(page) if page.first_row_id().is_some_and(|first| first <= held) => {
                self.note(Note::Read(id.to_string(), false, asked, Ok(page)));
            }
            _ => self.read(profile, id).await,
        }
    }

    fn sessions(&self) -> std::sync::MutexGuard<'_, Sessions> {
        super::lock(&self.sessions)
    }

    /// Takes in the answer of a call that brings in a message. Says whether the gateway ran
    /// the message already, which it answers when the same one is sent again.
    fn accepted(&self, id: &str, submission_id: &str, answer: Submitted) -> Result<bool, Failure> {
        let (status, outcome) = (answer.status.as_deref(), answer.outcome.as_deref());
        if let Some(refusal @ ("error" | "rejected")) = status {
            return Err(Failure::over(refusal));
        }
        let over = matches!(status, Some("terminal" | "unknown"));
        if over && let Some(outcome @ ("rejected" | "cancelled")) = outcome {
            return Err(Failure::over(outcome));
        }
        let mut sessions = self.sessions();
        sessions.taken(id, submission_id);
        if let Some(admission_id) = answer.admission_id {
            sessions.admitted(id, submission_id, admission_id);
        }
        Ok(over)
    }

    #[allow(clippy::too_many_arguments)]
    async fn send(
        &self,
        profile: &str,
        id: &str,
        submission_id: &str,
        text: &str,
        carried: &Carried,
        queued: bool,
        hidden: bool,
    ) -> Result<bool, Failure> {
        let _turn = self.turnstile.lock().await;
        let live_id = self.attach(profile, id).await?.session_id;
        let mut params = json!({
            "profile": profile, "session_id": live_id, "submission_id": submission_id,
        });
        say(&mut params, text, carried);
        if queued {
            params["queued"] = json!(true);
        }
        if hidden {
            params["display_kind"] = json!(map::HIDDEN);
        }
        let answer = self.rpc.call(Method::Submit, params).await?;
        self.accepted(id, submission_id, answer)
    }

    async fn submit(
        &self,
        profile: &str,
        id: &str,
        submission_id: &str,
        text: &str,
        carried: &Carried,
        hidden: bool,
    ) {
        let sent = self.send(profile, id, submission_id, text, carried, false, hidden);
        match sent.await {
            Ok(false) => {}
            Ok(true) => self.ran_already(profile, id, submission_id).await,
            Err(failure) => self.note(Note::SubmitFailed {
                conversation_id: id.to_string(),
                submission_id: submission_id.to_string(),
                failure,
            }),
        }
    }

    async fn queue(
        &self,
        profile: &str,
        id: &str,
        submission_id: &str,
        text: &str,
        carried: &Carried,
    ) {
        let sent = self.send(profile, id, submission_id, text, carried, true, false);
        match sent.await {
            Ok(false) => {}
            Ok(true) => self.ran_already(profile, id, submission_id).await,
            Err(failure) => self.note(Note::QueueFailed {
                conversation_id: id.to_string(),
                submission_id: submission_id.to_string(),
                failure,
            }),
        }
    }

    /// No turn comes of this message any more: the rows say what it did.
    async fn ran_already(&self, profile: &str, id: &str, submission_id: &str) {
        self.note(Note::RanAlready {
            conversation_id: id.to_string(),
            submission_id: submission_id.to_string(),
        });
        self.read(profile, id).await;
    }

    async fn replace(&self, profile: &str, id: &str, edits: Vec<Replacement>) {
        let _turn = self.turnstile.lock().await;
        let live_id = self.attach(profile, id).await.map(|r| r.session_id);
        for edit in edits {
            let admission = self.sessions().admission(id, &edit.old);
            let sent = async {
                let (Ok(live_id), Some(admission_id)) = (&live_id, &admission) else {
                    return Err(LinkError::Failed);
                };
                let mut params = json!({
                    "profile": profile, "session_id": live_id, "admission_id": admission_id,
                    "submission_id": edit.input_id,
                });
                say(&mut params, &edit.text, &edit.carried);
                let answer = self.rpc.call(Method::ReplaceQueued, params).await?;
                let taken = self.accepted(id, &edit.input_id, answer);
                taken.map(drop).map_err(|_| LinkError::Failed)
            };
            if let Err(error) = sent.await {
                // The gateway still has the old message, so the new id stands for it: a removal
                // that waits for this call must find it.
                let kept = live_id.is_err() || matches!(error, LinkError::Refused(_));
                if let (true, Some(admission_id)) = (kept, admission) {
                    self.sessions().admitted(id, &edit.input_id, admission_id);
                }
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
            let params = json!({
                "profile": profile, "session_id": live_id, "admission_id": admission_id,
            });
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
        way: &Way,
        generation: Option<u64>,
    ) -> bool {
        let _turn = self.turnstile.lock().await;
        let sent = async {
            let resumed = self.attach(profile, id).await?;
            let mut params = json!({"profile": profile, "session_id": resumed.session_id});
            let jobs = match way {
                Way::Prompt { jobs } => jobs,
                Way::Lock {
                    request_id,
                    question_id,
                } => {
                    // It takes no session: the request says which one it is.
                    let params = json!({
                        "profile": profile, "request_id": request_id,
                        "question_id": question_id, "answer": answer.text(),
                    });
                    return self.rpc.call::<Value>(Method::ClarifyLock, params).await;
                }
                Way::Response => {
                    let result = json!({"value": answer.text()});
                    self.rpc.answer(request_id, result)?;
                    // Nothing comes back for it: the gateway took it when it asks no longer.
                    let after = self.resume(profile, id).await?;
                    let mut open = after.open_requests.iter();
                    return match open.any(|open| open.id == request_id) {
                        true => Err(LinkError::Failed),
                        false => Ok(Value::Null),
                    };
                }
            };
            params["execution_generation"] =
                json!(resumed.state.execution_generation.or(generation));
            params["prompt_id"] = json!(request_id);
            let (method, key) = match answer {
                Answer::Approval(_) => (Method::ApprovalRespond, "choice"),
                _ => (Method::ClarifyRespond, "answer"),
            };
            params[key] = json!(answer.text());
            if !jobs.is_empty() && !matches!(answer, Answer::Approval(DENY)) {
                params["include"] = json!(jobs);
            }
            self.rpc.call::<Value>(method, params).await
        };
        sent.await.is_ok()
    }

    async fn respond_connection(
        &self,
        profile: &str,
        id: &str,
        op_id: &str,
        target_name: &str,
        status: &str,
        values: &HashMap<String, Secret>,
    ) -> bool {
        let _turn = self.turnstile.lock().await;
        let sent = async {
            let resumed = self.attach(profile, id).await?;
            let mut target = json!({
                "name": target_name,
                "status": status,
            });
            if !values.is_empty() {
                let env: serde_json::Map<String, Value> = values
                    .iter()
                    .map(|(k, v)| (k.clone(), Value::String(v.reveal().to_string())))
                    .collect();
                target["env"] = Value::Object(env);
            }
            let params = json!({
                "profile": profile,
                "owner": { "type": "session", "session_id": resumed.session_id },
                "op_id": op_id,
                "result": { "targets": [target] },
            });
            self.rpc
                .call::<Value>(Method::ConnectionRespond, params)
                .await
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

    /// Gives his text to the running turn. `session.redirect` makes the bot read it now: a
    /// command that runs goes on in the background, and a reply that is being written ends where
    /// it is. `session.steer` waits until the command ends, which can take many minutes. It is
    /// only for the moments in which the gateway has nothing to redirect: between two steps of
    /// the turn, and before its bot is up.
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
            let answer: Value = self.rpc.call(Method::Redirect, params.clone()).await?;
            if answer["status"] == json!(REJECTED) {
                return self.rpc.call(Method::Steer, params).await;
            }
            Ok(answer)
        };
        let conversation_id = id.to_string();
        let sent: Result<Value, LinkError> = sent.await;
        match sent {
            // No agent took it: it is the next message.
            Ok(answer) if answer["delivered"] == json!(false) => {
                self.note(Note::SteerTooLate {
                    conversation_id,
                    submission_id,
                    text,
                });
            }
            Ok(answer) => self.note(Note::Steered {
                conversation_id,
                submission_id,
                stored_as: answer["submission_id"].as_str().map(str::to_string),
                at_once: answer["status"] == json!(REDIRECTED),
            }),
            Err(error) if too_late(&error) => {
                self.note(Note::SteerTooLate {
                    conversation_id,
                    submission_id,
                    text,
                });
            }
            Err(error) => self.note(Note::SteerFailed {
                conversation_id,
                submission_id,
                failure: error.into(),
            }),
        }
    }

    /// What one bot has at work and what of it waits.
    async fn active(&self, profile: &str) -> Result<ActiveSessions, LinkError> {
        let params = json!({"profile": profile});
        self.rpc.call(Method::ActiveSessions, params).await
    }

    /// The poll asks one bot after the other: nothing waits for it.
    async fn poll_statuses(
        &self,
        profiles: &[String],
    ) -> Result<BTreeMap<String, Statuses>, LinkError> {
        let mut answers = BTreeMap::new();
        for profile in profiles {
            answers.insert(profile.clone(), statuses(self.active(profile).await?));
        }
        Ok(answers)
    }

    async fn picture(&self, bot: String) {
        let params = json!({"name": bot, "asset": AVATAR});
        let asset = self.rpc.call(Method::Picture, params).await;
        self.note(Note::Picture(bot, asset));
    }

    /// Reads the bots that `asked` names: see `sessions_of`. `listed` says what was read
    /// before. A bot chat that changed since comes with its rows, so that the roster has its
    /// preview and its mark at once. `first`, the number of the connection, says that no roster
    /// is shown yet: then the bots, projects and sessions are told ahead of the rest.
    async fn listing(
        &self,
        asked: Bots,
        known: Vec<String>,
        listed: HashMap<String, i64>,
        first: Option<u64>,
    ) -> Result<Listing, LinkError> {
        let started = Instant::now();
        let (profiles, read, sessions) = self.sessions_of(asked, &known, &listed).await?;
        let read_bots = profiles.iter().filter(|p| read.has(&p.name));
        let names: Vec<String> = read_bots.map(|p| p.name.clone()).collect();
        // The tree of all profiles at once folds equal folders into one project, so an empty
        // project has no owner in it and only one bot's sessions keep their ids: ask each bot.
        let trees: HashMap<String, Vec<TreeProject>> =
            join_all(names.iter().map(|name| async move {
                let path = format!("{TREE_PATH}?profile={name}");
                let tree: ProjectTree = self.rest.get(&path).await.ok()?;
                Some((name.clone(), tree.projects))
            }))
            .await
            .into_iter()
            .flatten()
            .collect();
        if let Some(link) = first {
            let roster = Listing::first(profiles.clone(), sessions.clone(), trees.clone(), started);
            self.note(Note::FirstListed(link, Box::new(roster)));
        }
        let active = names.iter().map(|name| async move {
            let answer = self.active(name).await?;
            Ok::<_, LinkError>((name.clone(), statuses(answer)))
        });
        let statuses: BTreeMap<String, Statuses> =
            try_join_all(active).await?.into_iter().collect();

        let waiting = statuses.values().flatten().filter_map(|(key, status)| {
            if status != WAITING && status != ABOUT_TO_START {
                return None;
            }
            Some((owner(key, &profiles, &sessions)?, status))
        });
        let attached = join_all(waiting.map(|((profile, id), status)| async move {
            let resumed = self.attach(&profile, &id).await.ok()?;
            Some((id, status, resumed))
        }));
        let mut asked = HashMap::new();
        let mut held = HashSet::new();
        for (id, status, mut resumed) in attached.await.into_iter().flatten() {
            if status == WAITING {
                asked.insert(id, resumed.asked());
            } else if resumed.state.queue_held == Some(true) {
                held.insert(id);
            }
        }
        // After the statuses: a turn that has ended by then has started its subagents.
        let at_work = join_all(names.iter().map(|name| async move {
            let asked = Instant::now();
            Some((name.clone(), asked, self.at_work(name).await?))
        }));
        let read_bots = profiles.iter().filter(|p| read.has(&p.name));
        let changed = read_bots.filter_map(|profile| {
            let chat = profile.canonical_session.as_ref()?;
            let last_ms = chat.last_active.map(map::millis).unwrap_or_default();
            let changed = listed.get(&chat.id).is_none_or(|seen| last_ms > *seen);
            changed.then_some((&profile.name, &chat.id))
        });
        let pages = join_all(changed.map(|(name, id)| async move {
            Some((id.clone(), self.page(name, id, NEWEST_ROWS).await.ok()?))
        }));
        let (at_work, pages) = tokio::join!(at_work, pages);
        Ok(Listing {
            statuses,
            asked,
            held,
            at_work: at_work.into_iter().flatten().collect(),
            pages: pages.into_iter().flatten().collect(),
            whole: true,
            read,
            ..Listing::first(profiles, sessions, trees, started)
        })
    }

    /// Asks for the read mark of one session and notes the answer. The list of the sessions
    /// leaves the bot chats out.
    async fn read_mark(&self, profile: String, conversation_id: String, ask: u64) {
        let one = format!("api/sessions/{conversation_id}?profile={profile}");
        match self.rest.get::<ReadState>(&one).await {
            Ok(read) => self.note(Note::Marked(conversation_id, ask, read)),
            Err(error) => log::warn!("the read mark was not read: {error:?}"),
        }
    }
}

/// The newest rows of a conversation, as they were asked for at `asked`.
struct Newest {
    id: String,
    whole: bool,
    asked: Instant,
    page: Transcript,
}

/// Reads the rows before `cursor`. `left`: how many more pages may follow it.
fn read_older(gateway: Gateway, profile: String, id: String, cursor: String, left: u32) {
    tokio::spawn(async move {
        let page = gateway.older(&profile, &id, &cursor).await;
        gateway.note(Note::Older(id, cursor, left, page));
    });
}

/// Puts a message and its files into the call that sends it.
fn say(params: &mut Value, text: &str, carried: &Carried) {
    params["text"] = attach::composed(&carried.references, text).into();
    if !carried.pictures.is_empty() {
        let pictures = carried.pictures.iter();
        params["attachments"] = pictures
            .map(|(path, mime)| json!({"path": path, "mime": mime}))
            .collect();
    }
}

/// The last ask for the read mark of a bot chat.
struct MarkAsk {
    /// Only the answer to the last ask of a chat counts.
    number: u64,
    /// The last activity of the chat that is known to this ask.
    last_ms: i64,
}

/// The status of each chat that has one, from what a bot answered.
fn statuses(active: ActiveSessions) -> Statuses {
    let sessions = active.sessions.into_iter();
    sessions
        .filter_map(|s| Some((s.session_key.unwrap_or(s.id), s.status?)))
        .collect()
}

/// The profile and the conversation of a session key.
fn owner(key: &str, profiles: &[Profile], sessions: &[StoredSession]) -> Option<(String, String)> {
    let chat = profiles.iter().find_map(|p| {
        let chat = p.canonical_session.as_ref()?;
        (chat.id == key || chat.resolved_id.as_deref() == Some(key))
            .then(|| (p.name.clone(), chat.id.clone()))
    });
    chat.or_else(|| {
        let session = sessions.iter().find(|s| s.id == key)?;
        Some((session.profile.clone(), session.id.clone()))
    })
}

/// The last event that was heard of a session.
#[derive(Clone)]
struct Mark {
    epoch: String,
    seq: u64,
}

/// Connects, trying again with longer waits until it does. A refused credential stays refused.
/// A try that hangs is left to go on, for a slow line needs its time, and others begin beside it.
/// The first to get in is the connection, and the others end with it.
async fn dial(
    rest: Rest,
    link: u64,
    notes: mpsc::UnboundedSender<Note>,
    wakes: Arc<Notify>,
    timing: super::GatewayTiming,
) {
    let mut tries = FuturesUnordered::new();
    let mut wait = timing.first_retry;
    let mut began = Instant::now();
    let mut last = began;
    let mut next = began;
    loop {
        tokio::select! {
            () = sleep_until(next.into()) => {
                let heard = notes.clone();
                let incoming = move |incoming| heard.send(Note::Link(link, incoming)).is_ok();
                tries.push(link::connect(&rest, incoming));
                last = Instant::now();
                // He waits for it now. Later the hanging ones need not pile up.
                let hurried = began.elapsed() < timing.gap;
                next = last + if hurried { timing.beside } else { timing.longest_retry };
            }
            Some(tried) = tries.next() => match tried {
                // Sent with no wait in between, so that it arrives before what the gateway says.
                Ok(rpc) => {
                    let _ = notes.send(Note::Connected(link, rpc));
                    return;
                }
                Err(error) => {
                    let refused = error == LinkError::Unauthorized;
                    if notes.send(Note::Unconnected(link, error)).is_err() || refused {
                        return;
                    }
                    next = Instant::now() + wait;
                    wait = (wait * 2).min(timing.longest_retry);
                }
            },
            () = wakes.notified() => {
                began = Instant::now();
                wait = timing.first_retry;
                // One that has only just begun does not hang. Wakes can come in a row.
                next = began.max(last + timing.tick);
                if next == began {
                    tries.clear();
                }
            }
        }
    }
}

/// The first moments after a loss, or after he came back to a lost connection.
struct Gap {
    until: Instant,
    /// A wake started it, or started it over. The next ones do not, or it might never end.
    woken: bool,
    /// What he asked for meanwhile, in his order.
    held: Vec<Order>,
    /// Why the last try to connect failed.
    failure: Option<LinkError>,
    /// Set: he pressed "Retry", and this is said if no try has failed when it is over.
    pressed: Option<Connection>,
}

pub(crate) struct Engine {
    core: Weak<OrtziCore>,
    sessions: Arc<Mutex<Sessions>>,
    rest: Rest,
    timing: super::GatewayTiming,
    online: bool,
    /// The gateway has given a roster, which stays over a loss.
    listed: bool,
    /// A kept roster shows since the start.
    from_file: bool,
    /// The gateway does not take the credential: nothing is tried any more.
    refused: bool,
    gap: Option<Gap>,
    /// The number of the connection, or of the one that is being made.
    link: u64,
    /// The one that connects, until it has.
    dialing: Option<AbortHandle>,
    /// Tells the one that connects to try now.
    wakes: Arc<Notify>,
    pause: pause::Pause,
    /// The time of the system at the last tick.
    ticked_ms: Option<i64>,
    /// Live session id → conversation id.
    attached: HashMap<String, String>,
    catalogs: catalogs::Catalogs,
    /// The conversations that were opened or acted on: a new connection takes them up again.
    followed: HashSet<String>,
    /// The conversations whose newest rows wait for the rows before them, and whether newer rows
    /// were asked for meanwhile.
    reading_back: HashMap<String, bool>,
    /// The conversations that are being taken up, with the events that arrived meanwhile and
    /// when each did.
    joining: HashMap<String, Vec<(Instant, Event)>>,
    /// What sessions said whose live id is not known yet, and when. A take-up learns it from an
    /// answer that the gateway may send after the first of those events. Empty while no
    /// conversation is taken up.
    unnamed: Vec<(Instant, Event)>,
    /// The last ask of each conversation that the next one waits for: a change of a setting, or
    /// a message behind one.
    in_line: HashMap<String, JoinHandle<()>>,
    writes: Writes,
    marks: HashMap<String, Mark>,
    /// Which followed conversations are on their way to be let go.
    idle: follow::Idle,
    /// When what runs for the conversations is read.
    tasks: tasks::Reads,
    /// When it is read, by bot, which sessions subagents run for.
    at_work: tasks::Reads,
    /// The bot chats whose read mark was asked for on this connection.
    mark_asks: HashMap<String, MarkAsk>,
    /// The number of the last ask for a read mark.
    asked: u64,
    profiles: Vec<String>,
    /// Bot → what of it works and waits.
    statuses: BTreeMap<String, Statuses>,
    /// The bots whose part of the roster is out of date.
    stale: Bots,
    /// The ones that the listing under way reads.
    reading: Bots,
    /// The bots that changed, by a write of his or as the gateway told, and when their part of the
    /// roster is read once more: the reading that follows at once may not show what holds.
    settling: Option<(Instant, Bots)>,
    /// Those that changed while that reading waited. They are read once more after it, so that a
    /// bot that goes on changing does not put it off.
    changed_since: Bots,
    refreshing: bool,
    polling: bool,
    /// The models of the bots are asked for.
    models_read: bool,
    quota: quota::Reads,
    searches: said::Searches,
    refreshed: Instant,
    polled: Instant,
    /// When the roster was last handed over to be kept.
    kept_at: Instant,
}

impl Engine {
    pub fn new(
        core: Weak<OrtziCore>,
        sessions: Arc<Mutex<Sessions>>,
        address: Address,
        timing: super::GatewayTiming,
    ) -> Self {
        let now = Instant::now();
        Self {
            core,
            sessions,
            rest: Rest::new(address),
            timing,
            online: false,
            listed: false,
            from_file: false,
            refused: false,
            gap: None,
            link: 0,
            dialing: None,
            wakes: Arc::default(),
            pause: pause::Pause::default(),
            ticked_ms: None,
            attached: HashMap::new(),
            followed: HashSet::new(),
            reading_back: HashMap::new(),
            joining: HashMap::new(),
            unnamed: Vec::new(),
            in_line: HashMap::new(),
            writes: Writes::default(),
            marks: HashMap::new(),
            idle: follow::Idle::default(),
            tasks: tasks::Reads::default(),
            at_work: tasks::Reads::default(),
            mark_asks: HashMap::new(),
            asked: 0,
            profiles: Vec::new(),
            statuses: BTreeMap::new(),
            stale: Bots::All,
            reading: Bots::default(),
            settling: None,
            changed_since: Bots::default(),
            refreshing: false,
            polling: false,
            models_read: false,
            quota: quota::Reads::default(),
            searches: said::Searches::default(),
            catalogs: catalogs::Catalogs::default(),
            refreshed: now.checked_sub(timing.refresh_gap).unwrap_or(now),
            polled: now,
            kept_at: now.checked_sub(timing.keep_gap).unwrap_or(now),
        }
    }

    /// A kept roster shows: the start is the gap of a return.
    pub fn return_to_kept(&mut self) {
        self.from_file = true;
        self.gap = Some(Gap {
            until: Instant::now() + self.timing.gap,
            woken: false,
            held: Vec::new(),
            failure: None,
            pressed: None,
        });
    }

    /// Runs until the core is gone, and until what he wrote with it has had its answer.
    pub async fn run(mut self, mut orders: mpsc::UnboundedReceiver<(Order, Arc<OrtziCore>)>) {
        let (notes, mut inbox) = mpsc::unbounded_channel();
        self.dial(&notes);
        // It stays after a loss, so that what was under way can still say that it failed.
        let mut gateway: Option<Gateway> = None;
        let mut tick = interval(self.timing.tick);
        // The ticks that a pause left out are not made up for.
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                order = orders.recv() => {
                    let Some((order, core)) = order else {
                        break;
                    };
                    let reached = gateway.as_ref().filter(|_| self.online);
                    let asks = !matches!(
                        order,
                        Order::Wake
                            | Order::Retry
                            | Order::Pause
                            | Order::Resume
                            | Order::Finish(_)
                    );
                    if asks && self.pause.on && reached.is_none() {
                        self.reach_out(&core, &notes);
                    }
                    match &order {
                        Order::Pause => {
                            self.pause(&core);
                            // He left: the app can be killed from here on, and no timer runs.
                            core.keep();
                        }
                        Order::Resume => self.resume(&core, reached, &notes),
                        // Nothing is tried while paused.
                        Order::Wake if self.pause.on => {}
                        Order::Wake => self.wake(&core, reached),
                        Order::Retry => self.retry(&core, &notes),
                        // A gap that holds nothing of his has nothing to wait for.
                        Order::Finish(_)
                            if self.gap.as_ref().is_some_and(|gap| gap.held.is_empty()) =>
                        {
                            self.order(&core, reached, order);
                        }
                        _ if self.gap.is_some() => self.hold(&core, order),
                        _ => self.order(&core, reached, order),
                    }
                }
                note = inbox.recv() => {
                    let (Some(note), Some(core)) = (note, self.core.upgrade()) else {
                        break;
                    };
                    match note {
                        // Of a try that was given up.
                        Note::Connected(link, rpc) if link != self.link => rpc.close(),
                        Note::Connected(_, rpc) => {
                            self.dialing = None;
                            let connected = Gateway {
                                rpc,
                                rest: self.rest.clone(),
                                notes: notes.clone(),
                                sessions: self.sessions.clone(),
                                turnstile: Arc::default(),
                                writing: Arc::default(),
                            };
                            self.back(&core, &connected);
                            gateway = Some(connected);
                        }
                        // Of a connection that was given up.
                        Note::Link(link, _) | Note::Unconnected(link, _) if link != self.link => {}
                        Note::Unconnected(_, error) => self.failed(&core, error),
                        Note::Link(_, Incoming::Closed) => {
                            self.lost(&core);
                            if !self.pause.on {
                                self.dial(&notes);
                            }
                        }
                        note => {
                            if let Some(gateway) = &gateway {
                                self.note(&core, gateway, note);
                                self.ask_for_files(&core, gateway);
                            }
                        }
                    }
                }
                // Paused, there is nothing to wake for but the end of a gap.
                _ = tick.tick(), if !self.pause.on || self.gap.is_some() => {
                    let Some(core) = self.core.upgrade() else {
                        break;
                    };
                    if self.pause.on {
                        if self.gap_over() {
                            self.end_gap(&core);
                        }
                        continue;
                    }
                    let reached = gateway.as_ref().filter(|_| self.online);
                    if self.slept(core.now_ms()) {
                        self.wake(&core, reached);
                    }
                    self.read_quota(&core, reached);
                    if self.kept_at.elapsed() >= self.timing.keep_gap {
                        self.kept_at = Instant::now();
                        core.keep();
                    }
                    let (silence, check) = (self.timing.silence, self.timing.check);
                    match reached {
                        Some(gateway) if gateway.rpc.is_dead(silence, check) => {
                            gateway.rpc.close();
                            self.lost(&core);
                            self.dial(&notes);
                        }
                        Some(gateway) => {
                            self.wait_for_roster(&core);
                            self.read_tasks(&core, gateway);
                            self.read_at_work(gateway);
                            self.let_go_idle(&core);
                            self.tick(gateway);
                        }
                        None if self.gap_over() => self.end_gap(&core),
                        None => {}
                    }
                }
            }
        }
        self.writes.done().await;
    }

    fn dial(&mut self, notes: &mpsc::UnboundedSender<Note>) {
        self.link += 1;
        let trying = tokio::spawn(dial(
            self.rest.clone(),
            self.link,
            notes.clone(),
            self.wakes.clone(),
            self.timing,
        ));
        self.dialing = Some(trying.abort_handle());
    }

    fn gap_over(&self) -> bool {
        let gap = self.gap.as_ref();
        gap.is_some_and(|gap| gap.until <= Instant::now())
    }

    /// Whether this device slept since the last tick. `Instant` stands still while a Mac sleeps:
    /// the time of the system does not.
    fn slept(&mut self, now_ms: i64) -> bool {
        let last_ms = self.ticked_ms.replace(now_ms).unwrap_or(now_ms);
        let slept =
            u128::try_from(now_ms - last_ms).is_ok_and(|ms| ms > self.timing.sleep.as_millis());
        if let Some(gap) = self.gap.as_mut().filter(|_| slept) {
            // It went on while he was away.
            gap.woken = false;
        }
        slept
    }

    /// He is back, or the network is: tries now, or makes sure that the connection lives.
    fn wake(&mut self, core: &OrtziCore, gateway: Option<&Gateway>) {
        if self.refused {
            return;
        }
        if let Some(gateway) = gateway {
            gateway.rpc.check();
            self.wish_quota(core);
            return;
        }
        self.wakes.notify_one();
        if !self.has_roster() || self.gap.as_ref().is_some_and(|gap| gap.woken) {
            return;
        }
        self.begin_gap(core, true, None);
    }

    /// He pressed "Retry": tries now, and says that it does until the gateway answers, a gap at
    /// most. A press while one is on changes nothing.
    fn retry(&mut self, core: &OrtziCore, notes: &mpsc::UnboundedSender<Note>) {
        let on = self.gap.as_ref().is_some_and(|gap| gap.pressed.is_some());
        if self.online || self.refused || on {
            return;
        }
        match self.dialing {
            None => self.dial(notes),
            Some(_) => self.wakes.notify_one(),
        }
        // A wake may have taken the strip away since he saw it.
        let said = core.update(|world, _, _| {
            let offline = world.connection.state == ConnectionState::Offline;
            offline.then(|| world.connection.clone())
        });
        let pressed = said.unwrap_or_else(|| self.offline(UNREACHABLE));
        self.begin_gap(core, true, Some(pressed));
    }

    /// Whether a roster shows, so that coming back to it is a return.
    fn has_roster(&self) -> bool {
        self.listed || self.from_file
    }

    /// Says nothing of a loss for a while. A gap that goes on keeps what it holds.
    fn begin_gap(&mut self, core: &OrtziCore, woken: bool, pressed: Option<Connection>) {
        let until = Instant::now() + self.timing.gap;
        let (held, failure) = match self.gap.take() {
            Some(gap) => (gap.held, gap.failure),
            None => (Vec::new(), None),
        };
        let retry = pressed.is_some().then_some(Retry::Trying);
        self.gap = Some(Gap {
            until,
            woken,
            held,
            failure,
            pressed,
        });
        let said = Connection {
            state: ConnectionState::Returning,
            message: None,
            retry,
        };
        self.show(core, said);
    }

    /// No connection came of it: says so, and what he asked for meanwhile fails.
    fn end_gap(&mut self, core: &OrtziCore) {
        let Some(gap) = self.gap.take() else {
            return;
        };
        let said = match (gap.failure, gap.pressed) {
            (Some(error), _) => self.refusal(&error),
            // The try that he asked for hangs: it says what it said before.
            (None, Some(before)) => before,
            // A connection was lost, or nothing goes on being tried: a try that hangs is no news.
            (None, None) if self.listed || self.pause.on => self.offline(LOST),
            // The first one of this run.
            (None, None) => Connection {
                state: ConnectionState::Connecting,
                message: None,
                retry: None,
            },
        };
        core.update(|world, _, _| self.sessions().connection_lost(world));
        self.show(core, said);
        for order in gap.held {
            self.order(core, None, order);
        }
        if self.pause.on {
            self.stop_dialing();
        }
    }

    /// Keeps what he asks for until the gap is over.
    fn hold(&mut self, core: &OrtziCore, order: Order) {
        if let Order::Mark {
            conversation_id,
            unread: false,
        } = &order
        {
            // Later it would mark as read what the turn says in between.
            let runs = core.update(|world, _, _| {
                let conv = world.conv(conversation_id);
                conv.is_some_and(|conv| conv.status.is_some())
            });
            if runs {
                return;
            }
        }
        if let Some(gap) = &mut self.gap {
            gap.held.push(order);
        }
    }

    /// A try to connect failed.
    fn failed(&mut self, core: &OrtziCore, error: LinkError) {
        self.refused |= error == LinkError::Unauthorized;
        if let Some(gap) = &mut self.gap {
            gap.failure = Some(error);
            if self.refused {
                self.end_gap(core);
            }
            return;
        }
        let said = self.refusal(&error);
        self.show(core, said);
    }

    /// What the connection says when a try to connect failed.
    fn refusal(&self, error: &LinkError) -> Connection {
        let (state, message) = match error {
            LinkError::Starting => (ConnectionState::Connecting, STARTING.to_string()),
            LinkError::Unauthorized => {
                let message = if self.rest.address().by_password() {
                    REFUSED_PASSWORD
                } else {
                    UNAUTHORIZED
                };
                (ConnectionState::Offline, message.to_string())
            }
            LinkError::NoPassword => (ConnectionState::Offline, NO_PASSWORD_SIGN_IN.to_string()),
            LinkError::Busy => (ConnectionState::Offline, BUSY.to_string()),
            LinkError::Address => {
                let message = format!("{NOT_ACCEPTED} {}", self.rest.address().shown());
                (ConnectionState::Offline, message)
            }
            LinkError::Refused(_) => (ConnectionState::Offline, REFUSED.to_string()),
            LinkError::Unreachable
            | LinkError::Unanswered
            | LinkError::Failed
            | LinkError::Moved { .. } => (ConnectionState::Offline, UNREACHABLE.to_string()),
        };
        // No press helps a credential that is not taken, as nothing is tried any more, nor a
        // sign-in that the core itself holds back because the gateway asked it to.
        let helps = !matches!(error, LinkError::Unauthorized | LinkError::Busy);
        Connection {
            state,
            message: Some(message),
            retry: (state == ConnectionState::Offline && helps).then_some(Retry::Offered),
        }
    }

    /// Offline for a reason that a press can help with.
    fn offline(&self, message: &str) -> Connection {
        Connection {
            state: ConnectionState::Offline,
            message: Some(message.to_string()),
            retry: Some(Retry::Offered),
        }
    }

    /// The greeting is in, and the first roster after a kept one is not when the gap is over: it
    /// is said. What he asked for waits on, as only the roster says that it still has a place.
    fn wait_for_roster(&self, core: &OrtziCore) {
        let over = self
            .gap
            .as_ref()
            .is_some_and(|gap| gap.until <= Instant::now());
        if self.listed || !over {
            return;
        }
        core.update(|world, _, _| {
            if world.connection.state == ConnectionState::Returning {
                world.connection = Connection {
                    state: ConnectionState::Connecting,
                    message: None,
                    retry: None,
                };
            }
        });
    }

    /// Says that it is online, takes the followed conversations up and sends what he asked for
    /// in the gap.
    fn go_online(&mut self, core: &OrtziCore, gateway: &Gateway) {
        let said = Connection {
            state: ConnectionState::Online,
            message: None,
            retry: None,
        };
        self.show(core, said);
        for id in self.take_stock(core) {
            self.catch_up(gateway, id);
        }
        for order in self.gap.take().into_iter().flat_map(|gap| gap.held) {
            self.order(core, Some(gateway), order);
        }
    }

    /// A new connection: all that it holds of the gateway may be old. What he asked for in the
    /// gap goes out, once a roster of this run says that it has a place.
    fn back(&mut self, core: &OrtziCore, gateway: &Gateway) {
        self.online = true;
        self.stale = Bots::All;
        self.models_read = false;
        self.quota.stop();
        self.mark_asks.clear();
        self.catalogs_changed(core);
        self.sessions().pictures.retry();
        self.sessions().connected();
        if self.listed {
            self.go_online(core, gateway);
        }
        self.list(gateway);
    }

    /// Takes a conversation up, unless that is already under way.
    fn catch_up(&mut self, gateway: &Gateway, conversation_id: String) {
        let profile = self
            .sessions()
            .profile(&conversation_id)
            .map(str::to_string);
        let Some(profile) = profile else {
            return;
        };
        if self.joining.contains_key(&conversation_id) {
            return;
        }
        self.joining.insert(conversation_id.clone(), Vec::new());
        let mark = self.marks.get(&conversation_id).cloned();
        let nothing_held = self.sessions().newest_row(&conversation_id).is_none();
        let gateway = gateway.clone();
        tokio::spawn(async move {
            let glance = async {
                if nothing_held {
                    gateway.glance(&profile, &conversation_id).await;
                }
            };
            // The first in line goes out first: the gateway reads rows without a resume.
            tokio::join!(
                glance,
                gateway.catch_up(&profile, conversation_id.clone(), mark)
            );
        });
    }

    /// Applies an event of a conversation.
    fn heard(
        &mut self,
        core: &OrtziCore,
        gateway: &Gateway,
        conversation_id: String,
        event: Event,
    ) {
        let signal = event.signal();
        self.mark(&conversation_id, &event);
        let ended = matches!(signal, Signal::Complete(_));
        let stepped = matches!(signal, Signal::Stepped);
        let subagent = matches!(signal, Signal::Subagent(_));
        // The line goes on saying a step that ended for a moment. Paused, nobody reads it: it
        // rests at once, and no timer runs.
        let mut rests_now = None;
        if let Signal::ToolEnded {
            step: Some(step), ..
        } = &signal
        {
            let step_id = step.id().to_string();
            if self.pause.on {
                rests_now = Some(step_id);
            } else {
                let rests = Note::StepRests {
                    conversation_id: conversation_id.clone(),
                    step_id,
                };
                let (gateway, stays) = (gateway.clone(), self.timing.step_stays);
                tokio::spawn(async move {
                    tokio::time::sleep(stays).await;
                    gateway.note(rests);
                });
            }
        }
        if ended || subagent || matches!(signal, Signal::ToolEnded { .. } | Signal::TasksStirred) {
            self.tasks.stirred(&conversation_id);
        }
        if subagent {
            let profile = self
                .sessions()
                .profile(&conversation_id)
                .map(str::to_string);
            profile.iter().for_each(|bot| self.at_work.stirred(bot));
        }
        if ended {
            self.wish_quota(core);
        }
        let read = core.update(|world, _, now_ms| {
            let mut sessions = self.sessions();
            let read = sessions.apply_signal(world, &conversation_id, signal, now_ms);
            if let Some(step_id) = &rests_now {
                sessions.step_rests(world, &conversation_id, step_id);
            }
            read
        });
        let asks = pause::Asks {
            // A step of a turn asks only for the newest rows.
            read: read && (!stepped || self.pause.on),
            ended,
            subagents: subagent,
        };
        if self.pause.on {
            self.pause.leave(conversation_id.clone(), asks);
        } else {
            self.follow_up(core, gateway, conversation_id.clone(), asks);
            if stepped && read {
                self.read_newer(gateway, conversation_id.clone());
            }
        }
        self.change_again(core, gateway, &conversation_id);
    }

    /// Makes the calls that what was heard of a conversation asks for.
    fn follow_up(
        &mut self,
        core: &OrtziCore,
        gateway: &Gateway,
        conversation_id: String,
        asks: pause::Asks,
    ) {
        if asks.ended {
            // He is looking and has not marked it unread: the gateway may know that he saw it,
            // also when the app never gets to close it.
            let seen = core.update(|world, is_open, _| {
                let unread = world.conv(&conversation_id).map(|c| c.unread);
                is_open(&conversation_id) && unread == Some(false)
            });
            if seen {
                let order = Order::Mark {
                    conversation_id: conversation_id.clone(),
                    unread: false,
                };
                self.order(core, Some(gateway), order);
            } else {
                self.mark_again(gateway, &conversation_id, None);
            }
        }
        if asks.subagents {
            self.read_unclear(gateway, &conversation_id);
        }
        if asks.read {
            self.read(gateway, conversation_id);
        }
    }

    /// Reads the own words of the subagents whose end is not told, or told in part.
    fn read_unclear(&self, gateway: &Gateway, conversation_id: &str) {
        // The second reading of the list that is without one comes a little later than this.
        let patience = self.timing.task_poll * 4 / 5;
        let unclear = self.sessions().unclear_subagents(conversation_id, patience);
        let Some((profile, subagents)) = unclear else {
            return;
        };
        for subagent in subagents {
            let (gateway, profile) = (gateway.clone(), profile.clone());
            let id = conversation_id.to_string();
            tokio::spawn(async move { gateway.subagent(&profile, id, subagent).await });
        }
    }

    fn mark(&mut self, conversation_id: &str, event: &Event) {
        if let (Some(epoch), Some(seq)) = (&event.replay_epoch, event.seq) {
            let mark = Mark {
                epoch: epoch.clone(),
                seq,
            };
            self.marks.insert(conversation_id.to_string(), mark);
        }
    }

    fn sessions(&self) -> std::sync::MutexGuard<'_, Sessions> {
        super::lock(&self.sessions)
    }

    /// Asks for the read mark of the bot chats that there is a reason to ask for: not asked on
    /// this connection, or with a new message since. Each ask runs beside the others.
    fn ask_marks(&mut self, gateway: &Gateway, chats: Vec<(String, String, i64)>) {
        for (conversation_id, profile, last_ms) in chats {
            let known = self.mark_asks.get(&conversation_id);
            if known.is_some_and(|ask| last_ms <= ask.last_ms) {
                continue;
            }
            self.asked += 1;
            let number = self.asked;
            let ask = MarkAsk { number, last_ms };
            self.mark_asks.insert(conversation_id.clone(), ask);
            let gateway = gateway.clone();
            tokio::spawn(async move {
                gateway.read_mark(profile, conversation_id, number).await;
            });
        }
    }

    /// Writes his mark of a conversation, if there is one to write. A bot chat's mark is then
    /// asked again, and what was asked before counts no more.
    fn mark_again(&mut self, gateway: &Gateway, conversation_id: &str, unread: Option<bool>) {
        let profile = self.sessions().profile(conversation_id).map(str::to_string);
        let Some(profile) = profile else {
            return;
        };
        let number = self.mark_asks.get_mut(conversation_id).map(|ask| {
            self.asked += 1;
            ask.number = self.asked;
            self.asked
        });
        let gateway = gateway.clone();
        let conversation_id = conversation_id.to_string();
        self.writes.spawn(async move {
            if let Some(unread) = unread {
                let change = Change::unread(unread);
                if let Err(error) = gateway.mutate(&profile, &conversation_id, &change).await {
                    log::warn!("the read mark was not written: {error:?}");
                    return;
                }
            }
            if let Some(number) = number {
                gateway.read_mark(profile, conversation_id, number).await;
            }
        });
    }

    fn show(&self, core: &OrtziCore, connection: Connection) {
        core.update(|world, _, _| world.connection = connection);
    }

    /// The live id of a conversation is known. What its session said before joins what its
    /// take-up holds; with none in flight it is let go.
    fn name_session(&mut self, core: &OrtziCore, conversation_id: String, live_id: String) {
        let (said, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.unnamed)
            .into_iter()
            .partition(|(_, event)| event.session_id.as_ref() == Some(&live_id));
        self.unnamed = others;
        if self.joining.contains_key(&conversation_id) {
            for (_, event) in &said {
                self.heard_mode(core, &conversation_id, event);
            }
            let held = self.joining.entry(conversation_id.clone()).or_default();
            held.extend(said);
        }
        self.tasks.attached(&conversation_id, &live_id);
        self.attached.insert(live_id, conversation_id);
    }

    fn lost(&mut self, core: &OrtziCore) {
        self.online = false;
        self.attached.clear();
        self.joining.clear();
        self.unnamed.clear();
        self.tasks.reset();
        self.at_work.reset();
        self.quota.stop();
        self.pause.forget();
        self.refreshing = false;
        self.polling = false;
        // Also in a gap that says nothing: another client may change a mode meanwhile.
        self.forget_approvals(core);
        if !self.listed {
            // After a kept roster the gap of the start is still on, until it is over.
            if self.gap.is_none() {
                let said = self.offline(LOST);
                self.show(core, said);
            }
        } else if self.pause.on {
            // No timer runs: the first thing that he asks for starts the gap.
            let said = Connection {
                state: ConnectionState::Returning,
                message: None,
                retry: None,
            };
            self.show(core, said);
        } else {
            self.begin_gap(core, false, None);
        }
    }

    fn order(&mut self, core: &OrtziCore, gateway: Option<&Gateway>, order: Order) {
        match order {
            // Handled by the loop.
            Order::Wake | Order::Retry | Order::Pause | Order::Resume => {}
            Order::Finish(done) => {
                let writes = self.writes.clone();
                tokio::spawn(async move {
                    writes.done().await;
                    let _ = done.send(());
                });
            }
            Order::RefreshQuota => self.wish_quota(core),
            Order::SearchMessages { number, query } => {
                self.search_messages(core, gateway, number, query);
            }
            Order::Approve {
                conversation_id,
                mode,
                switch,
            } => self.approve(core, gateway, conversation_id, mode, switch),
            Order::ReadApprovalMode { bot_id } => self.read_mode(gateway, bot_id),
            Order::ReadCatalog { scope } => self.read_catalog(gateway, scope),
            Order::Load { conversation_id } => {
                self.followed.insert(conversation_id.clone());
                let joining = self.joining.contains_key(&conversation_id);
                match gateway {
                    Some(gateway) if joining => {
                        if let Some(profile) = self.sessions().profile(&conversation_id) {
                            gateway.read_switch_again(profile, &conversation_id);
                        }
                    }
                    Some(gateway) => self.catch_up(gateway, conversation_id),
                    // It is taken up when the gateway is back.
                    None => core.update(|world, _, _| {
                        self.sessions()
                            .settle(world, &conversation_id, Instant::now());
                    }),
                }
            }
            // With no gateway there is nothing to read from: he asks again when he scrolls.
            Order::LoadOlder { conversation_id } => {
                let (Some(gateway), Some(profile)) = self.reach(gateway, &conversation_id) else {
                    return core.older_read(&conversation_id, false);
                };
                let cursor = self.sessions().read_older(&conversation_id);
                let Some(cursor) = cursor else {
                    // Without a page on its way, there is none to wait for.
                    if !self.sessions().reads_older(&conversation_id) {
                        core.older_read(&conversation_id, false);
                    }
                    return;
                };
                read_older(gateway, profile, conversation_id, cursor, OLDER_PAGES - 1);
            }
            Order::Submit {
                conversation_id,
                submission_id,
                text,
                carried,
                hidden,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    let id = conversation_id.clone();
                    self.in_order(&id, false, async move {
                        gateway
                            .submit(
                                &profile,
                                &conversation_id,
                                &submission_id,
                                &text,
                                &carried,
                                hidden,
                            )
                            .await;
                    });
                }
                _ => core.update(|world, _, _| {
                    let failure = LinkError::Unreachable.into();
                    let mut sessions = self.sessions();
                    sessions.submit_failed(world, &conversation_id, &submission_id, failure);
                }),
            },
            Order::Stage {
                profile,
                conversation_id,
                uploads,
                reply,
            } => match gateway {
                Some(gateway) => {
                    let gateway = gateway.clone();
                    tokio::spawn(async move {
                        let staged = gateway.stage(&profile, &conversation_id, uploads);
                        let _ = reply.send(staged.await);
                    });
                }
                None => {
                    let _ = reply.send(Err(UNREACHABLE.to_string()));
                }
            },
            Order::Steer {
                conversation_id,
                submission_id,
                text,
                generation,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    let id = conversation_id.clone();
                    self.in_order(&id, false, async move {
                        gateway
                            .steer(&profile, &conversation_id, submission_id, generation, text)
                            .await;
                    });
                }
                _ => core.update(|world, _, _| {
                    let item_id = map::bubble_id(&submission_id);
                    let failure = LinkError::Unreachable.into();
                    let mut sessions = self.sessions();
                    sessions.steer_failed(world, &conversation_id, &item_id, failure);
                }),
            },
            Order::Queue {
                conversation_id,
                submission_id,
                text,
                carried,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    let id = conversation_id.clone();
                    self.in_order(&id, false, async move {
                        gateway
                            .queue(&profile, &conversation_id, &submission_id, &text, &carried)
                            .await;
                    });
                }
                _ => core.update(|world, _, now_ms| {
                    let failure = LinkError::Unreachable.into();
                    let mut sessions = self.sessions();
                    sessions.queue_failed(world, &conversation_id, &submission_id, failure, now_ms);
                }),
            },
            Order::Replace {
                conversation_id,
                edits,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    let id = conversation_id.clone();
                    self.in_order(&id, false, async move {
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
                    let id = conversation_id.clone();
                    self.in_order(&id, false, async move {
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
                    self.writes.spawn(async move {
                        gateway.stop(&profile, &conversation_id, generation).await;
                    });
                }
                _ => core.update(|world, _, now_ms| {
                    self.sessions().stop_failed(world, &conversation_id, now_ms);
                }),
            },
            // Not a change of a setting: it is never held for later, because after a turn it
            // would mark as read a reply that he has not seen.
            Order::Mark {
                conversation_id,
                unread,
            } => {
                if !unread {
                    self.sessions().he_read(&conversation_id);
                }
                if let Some(gateway) = gateway {
                    self.mark_again(gateway, &conversation_id, Some(unread));
                }
            }
            Order::Change {
                conversation_id,
                change,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    let id = conversation_id.clone();
                    self.in_order(&conversation_id, true, async move {
                        let outcome = gateway.mutate(&profile, &id, &change).await;
                        let outcome = outcome.map_err(|error| match error {
                            LinkError::Refused(reason) => Some(reason),
                            _ => None,
                        });
                        let answered = Instant::now();
                        // What runs now: the gateway does not say which provider a pick was taken
                        // to, nor what stayed after a refusal.
                        let read_back = match change.picks() {
                            true => gateway.attach(&profile, &id).await.ok(),
                            false => None,
                        };
                        let read_back = read_back.map(|resumed| {
                            Box::new(Reported {
                                asked: answered,
                                state: resumed.whole_state(),
                                pending_connection: None,
                            })
                        });
                        gateway.note(Note::Changed {
                            conversation_id: id,
                            change,
                            outcome,
                            answered,
                            read_back,
                        });
                    });
                }
                _ => core.update(|world, _, _| {
                    let now = Instant::now();
                    self.sessions()
                        .changed(world, &conversation_id, &change, Err(None), now, None);
                }),
            },
            Order::StopTask {
                conversation_id,
                task_id,
                kind,
                reply,
            } => {
                let live_id = self.tasks.live_id(&conversation_id).map(str::to_string);
                match self.reach(gateway, &conversation_id) {
                    (Some(gateway), Some(profile)) => {
                        self.writes.spawn(async move {
                            // A new connection does not know it before the session is taken up.
                            let live_id = match live_id {
                                Some(live_id) => Ok(live_id),
                                None => gateway
                                    .attach(&profile, &conversation_id)
                                    .await
                                    .map(|resumed| resumed.session_id),
                            };
                            let stopped = match live_id {
                                Ok(live_id) => {
                                    gateway.stop_task(&profile, &live_id, &task_id, kind).await
                                }
                                Err(_) => Stopped::Failed,
                            };
                            gateway.note(Note::TaskStopped(
                                conversation_id,
                                task_id,
                                stopped,
                                reply,
                            ));
                        });
                    }
                    _ => {
                        let _ = reply.send(Stopped::Failed);
                    }
                }
            }
            Order::Rename {
                conversation_id,
                change,
                reply,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    self.writes.spawn(async move {
                        let done = gateway.mutate(&profile, &conversation_id, &change).await;
                        let _ = reply.send(done.is_ok());
                    });
                }
                _ => {
                    let _ = reply.send(false);
                }
            },
            Order::Pin {
                conversation_id,
                pinned,
                reply,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    let id = conversation_id.clone();
                    self.in_order(&conversation_id, true, async move {
                        let change = Change::pinned(pinned);
                        let done = gateway.mutate(&profile, &id, &change).await;
                        let outcome = done.map(drop).map_err(|error| match error {
                            LinkError::Refused(reason) => Some(reason),
                            _ => None,
                        });
                        gateway.note(Note::Pinned {
                            conversation_id: id,
                            pinned,
                            outcome,
                            reply,
                        });
                    });
                }
                _ => {
                    core.update(|world, _, _| {
                        let mut sessions = self.sessions();
                        sessions.pin_answered(world, &conversation_id, pinned, false);
                    });
                    let _ = reply.send(Err(None));
                }
            },
            Order::Create {
                mut params,
                project_id,
                reply,
            } => match gateway {
                Some(gateway) => {
                    let folder = project_id.and_then(|id| self.sessions().folder(&id));
                    if let Some(folder) = folder {
                        params["cwd"] = folder.into();
                        params["cwd_explicit"] = true.into();
                    }
                    let gateway = gateway.clone();
                    self.writes.spawn(async move {
                        let _ = reply.send(gateway.create(params).await.ok());
                    });
                }
                None => {
                    let _ = reply.send(None);
                }
            },
            Order::ShowPicture {
                conversation_id,
                file_id,
            } => {
                core.update(|world, _, _| {
                    let mut sessions = self.sessions();
                    sessions.show_picture(world, &conversation_id, &file_id);
                });
                if let Some(gateway) = gateway {
                    self.ask_for_files(core, gateway);
                }
            }
            Order::ReadPicture { image_id, reply } => self.read_picture(gateway, image_id, reply),
            Order::GetFile {
                conversation_id,
                file_id,
                chunks,
            } => self.get_file(gateway, conversation_id, file_id, chunks),
            Order::Transcribe {
                profile,
                note,
                reply,
            } => match gateway {
                Some(gateway) => {
                    let gateway = gateway.clone();
                    tokio::spawn(async move {
                        let _ = reply.send(gateway.transcribe(&profile, &note).await.ok());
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
                way,
                generation,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    self.writes.spawn(async move {
                        let sent = gateway
                            .respond(
                                &profile,
                                &conversation_id,
                                &request_id,
                                &answer,
                                &way,
                                generation,
                            )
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
                    self.stale_for(&conversation_id);
                }
            },
            Order::RespondConnection {
                conversation_id,
                op_id,
                target_name,
                status,
                values,
                receipt_id,
            } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    self.writes.spawn(async move {
                        let sent = gateway
                            .respond_connection(
                                &profile,
                                &conversation_id,
                                &op_id,
                                &target_name,
                                status,
                                &values,
                            )
                            .await;
                        if !sent {
                            gateway.note(Note::ConnectionAnswerFailed {
                                conversation_id,
                                op_id,
                                target_name,
                                receipt_id,
                            });
                        }
                    });
                }
                _ => {
                    core.update(|world, _, now_ms| {
                        self.sessions().connection_answer_failed(
                            world,
                            &conversation_id,
                            &op_id,
                            &target_name,
                            receipt_id.as_deref(),
                            now_ms,
                        );
                    });
                    self.stale_for(&conversation_id);
                }
            },
            Order::ResumeQueue { conversation_id } => match self.reach(gateway, &conversation_id) {
                (Some(gateway), Some(profile)) => {
                    self.writes.spawn(async move {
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

    /// Runs what he asked of a conversation. Changes of settings go one after the other, so
    /// that the gateway takes them in the order that he made them, and what he sends after one
    /// goes after it. `waited_for`: the next one waits for this one, whatever it is.
    fn in_order(
        &mut self,
        conversation_id: &str,
        waited_for: bool,
        work: impl Future<Output = ()> + Send + 'static,
    ) {
        let before = self.in_line.remove(conversation_id);
        let before = before.filter(|before| !before.is_finished());
        let waited_for = waited_for || before.is_some();
        let task = self.writes.spawn(async move {
            if let Some(before) = before {
                let _ = before.await;
            }
            work.await;
        });
        if waited_for {
            self.in_line.insert(conversation_id.to_string(), task);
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

    /// Takes the newest rows of a conversation. Where they are not enough by themselves, the rows
    /// before them are read first, `left` pages at most, and all are taken at once.
    fn take_newest(&mut self, core: &OrtziCore, gateway: &Gateway, newest: Box<Newest>, left: u32) {
        let (short, profile) = {
            let sessions = self.sessions();
            let short = sessions.short_of(&newest.id, &newest.page, newest.asked);
            (short, sessions.profile(&newest.id).map(str::to_string))
        };
        if let (Some(cursor), Some(profile)) = (short.filter(|_| left > 0), profile) {
            self.reading_back.entry(newest.id.clone()).or_default();
            let gateway = gateway.clone();
            tokio::spawn(async move {
                let older = gateway.older(&profile, &newest.id, &cursor).await;
                gateway.note(Note::ReadBack(newest, left - 1, older));
            });
            return;
        }
        let Newest {
            id,
            whole,
            asked,
            page,
        } = *newest;
        core.update(|world, is_open, _| {
            let mut sessions = self.sessions();
            sessions.apply_page(world, &id, page, whole, asked, is_open);
            sessions.settle(world, &id, asked);
        });
        if self.reading_back.remove(&id) == Some(true) {
            self.read(gateway, id);
        }
    }

    /// The rows asked for at `asked` could not be read.
    fn give_up_rows(&self, core: &OrtziCore, id: &str, asked: Instant) {
        core.update(|world, _, _| self.sessions().settle(world, id, asked));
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

    /// Reads what is new after the held rows.
    fn read_newer(&self, gateway: &Gateway, conversation_id: String) {
        let held = self.sessions().newest_row(&conversation_id);
        match held {
            Some(held) => self.read_since(gateway, conversation_id, held),
            None => self.read(gateway, conversation_id),
        }
    }

    fn read_since(&self, gateway: &Gateway, conversation_id: String, held: i64) {
        let profile = self
            .sessions()
            .profile(&conversation_id)
            .map(str::to_string);
        if let Some(profile) = profile {
            let gateway = gateway.clone();
            tokio::spawn(async move { gateway.read_since(&profile, &conversation_id, held).await });
        }
    }

    fn note(&mut self, core: &OrtziCore, gateway: &Gateway, note: Note) {
        match note {
            // Handled by the loop.
            Note::Connected(..) | Note::Unconnected(..) | Note::Link(_, Incoming::Closed) => {}
            // What an old connection asked for says nothing about this one.
            Note::FirstListed(link, _) | Note::Listed(link, _) if link != self.link => {}
            Note::FirstListed(..) | Note::Listed(..) | Note::Polled(_) | Note::Marked(..)
                if !self.online => {}
            // The roster that shows from now on stays, whatever becomes of the rest.
            Note::FirstListed(_, listing) => {
                let first = !std::mem::replace(&mut self.listed, true);
                core.update(|world, is_open, now_ms| {
                    self.sessions()
                        .apply_listing(world, *listing, is_open, now_ms);
                    world.partial_roster = true;
                    world.connection = Connection {
                        state: ConnectionState::Online,
                        message: None,
                        retry: None,
                    };
                });
                if first {
                    self.go_online(core, gateway);
                }
            }
            Note::Marked(conversation_id, number, read) => {
                let asked = self.mark_asks.get(&conversation_id);
                if asked.is_some_and(|ask| ask.number == number) {
                    core.update(|world, is_open, _| {
                        // While he looks, he is the judge.
                        if !is_open(&conversation_id) {
                            self.sessions().marked(world, &conversation_id, read);
                        }
                    });
                }
            }
            Note::Joining {
                conversation_id,
                live_id,
            } => {
                self.name_session(core, conversation_id.clone(), live_id);
                // Ahead of the first "/", and of a command that he sends while a turn runs.
                self.read_catalog(Some(gateway), Scope::Conversation(conversation_id));
            }
            Note::CaughtUp {
                conversation_id,
                answer,
                replayed,
                lost,
            } => {
                let live = self.joining.remove(&conversation_id).unwrap_or_default();
                if self.joining.is_empty() {
                    self.unnamed.clear();
                }
                let last = replayed.iter().filter_map(|e| e.seq).max();
                let numbered = live.iter().filter_map(|(at, e)| Some((e.seq?, *at)));
                let first_live = numbered.min_by_key(|(seq, _)| *seq);
                // What arrived while the replay was asked for may be in it too.
                let new = live
                    .into_iter()
                    .filter(|(_, e)| e.seq.is_none() || e.seq > last);
                // A replayed event can be from before the resume was asked, unless it was
                // heard live as well.
                let asked = answer.as_ref().map_or_else(Instant::now, |a| a.asked);
                let at = |e: &Event| match first_live {
                    Some((seq, at)) if e.seq >= Some(seq) => at,
                    _ => asked,
                };
                let replayed = replayed.into_iter().map(|e| (at(&e), e));
                let events: Vec<(Instant, Event)> = replayed.chain(new).collect();
                for (_, event) in &events {
                    self.mark(&conversation_id, event);
                }
                // Said before what was kept, which goes on after what is gone.
                let gone = lost.then(|| (asked, Signal::Lost));
                let heard = events.iter().map(|(at, e)| (*at, e.signal()));
                let signals = gone.into_iter().chain(heard).collect();
                let held = core.update(|world, _, now_ms| {
                    let answer = answer.map(|answer| *answer);
                    let mut sessions = self.sessions();
                    sessions.catch_up(world, &conversation_id, answer, signals, now_ms);
                    // With the start of it held, only what is new is read.
                    let whole = world.conv(&conversation_id);
                    let whole = whole.is_some_and(|conv| conv.loaded && !conv.partial);
                    whole
                        .then(|| sessions.newest_row(&conversation_id))
                        .flatten()
                });
                self.change_again(core, gateway, &conversation_id);
                self.tasks.stirred(&conversation_id);
                // After the events, so that the rows are asked for after all that they say.
                match held {
                    Some(held) => self.read_since(gateway, conversation_id, held),
                    None => self.read(gateway, conversation_id),
                }
            }
            Note::StepRests {
                conversation_id,
                step_id,
            } => core.update(|world, _, _| {
                self.sessions()
                    .step_rests(world, &conversation_id, &step_id);
            }),
            Note::Link(_, Incoming::Event(event)) => {
                // It names no session.
                if event.kind == SKILLS_CHANGED {
                    self.catalogs_changed(core);
                    return;
                }
                let signal = event.signal();
                if let Signal::RosterChanged(bots) = signal {
                    self.settle(bots.clone());
                    self.stale.add(bots);
                    return;
                }
                // The roster says which conversations wait, also those that are not attached.
                if matches!(signal, Signal::Asked(_) | Signal::Settled(_))
                    || matches!(&signal, Signal::ConnectionUpdate(u) if u.settled == Some(true))
                {
                    let session = event.session_id.as_ref();
                    match session.and_then(|session| self.attached.get(session).cloned()) {
                        Some(id) => self.stale_for(&id),
                        None => self.stale = Bots::All,
                    }
                }
                let Some(session) = event.session_id.as_ref() else {
                    return;
                };
                let Some(id) = self.attached.get(session).cloned() else {
                    if !self.joining.is_empty() {
                        self.unnamed.push((Instant::now(), event));
                    }
                    return;
                };
                self.heard_mode(core, &id, &event);
                match self.joining.get_mut(&id) {
                    Some(held) => held.push((Instant::now(), event)),
                    None => self.heard(core, gateway, id, event),
                }
            }
            Note::Approvals(told) => self.told_approvals(core, told),
            Note::Catalog(scope, era, answer) => self.told_catalog(core, scope, era, answer),
            Note::Listed(_, Ok(listing)) => {
                self.refreshing = false;
                let first = !std::mem::replace(&mut self.listed, true);
                self.profiles = listing.profiles.iter().map(|p| p.name.clone()).collect();
                let profiles = &self.profiles;
                self.statuses.retain(|bot, _| profiles.contains(bot));
                self.statuses.extend(listing.statuses.clone());
                for (bot, _, sessions) in &listing.at_work {
                    self.at_work.answered(bot, !sessions.is_empty());
                }
                let pictured = self.sessions().pictures.wanted(&listing.profiles);
                for bot in pictured {
                    let gateway = gateway.clone();
                    tokio::spawn(async move { gateway.picture(bot).await });
                }
                let chats: Vec<(String, String, i64)> = listing
                    .profiles
                    .iter()
                    .filter(|p| listing.read.has(&p.name))
                    .filter_map(|p| {
                        let chat = p.canonical_session.as_ref()?;
                        let last_ms = chat.last_active.map(map::millis).unwrap_or_default();
                        Some((chat.id.clone(), p.name.clone(), last_ms))
                    })
                    .collect();
                let had_whole = self.sessions().is_whole();
                let read = core.update(|world, is_open, now_ms| {
                    let read = self
                        .sessions()
                        .apply_listing(world, *listing, is_open, now_ms);
                    world.partial_roster = false;
                    world.connection = Connection {
                        state: ConnectionState::Online,
                        message: None,
                        retry: None,
                    };
                    read
                });
                if first {
                    self.go_online(core, gateway);
                }
                // The first of the run is kept now: a quit or a kill may not wait for the tick.
                if !had_whole {
                    core.keep();
                }
                for id in read {
                    self.read(gateway, id);
                }
                // The roster is out: the marks follow it.
                self.ask_marks(gateway, chats);
                if !self.models_read {
                    self.models_read = true;
                    let gateway = gateway.clone();
                    let profiles = self.profiles.clone();
                    tokio::spawn(async move {
                        let (options, used) = tokio::join!(
                            gateway.model_options(&profiles),
                            gateway.used_models(&profiles),
                        );
                        gateway.note(Note::Models(options, used));
                    });
                }
            }
            // The password stopped working while connected, and the socket may stay open.
            Note::Listed(_, Err(LinkError::Unauthorized)) => {
                gateway.rpc.close();
                self.link += 1;
                self.lost(core);
                self.failed(core, LinkError::Unauthorized);
            }
            Note::Listed(_, Err(_)) => {
                self.refreshing = false;
                let unread = std::mem::take(&mut self.reading);
                self.stale.add(unread);
                core.update(|world, _, _| {
                    if world.connection.state == ConnectionState::Connecting {
                        world.connection.message = Some(UNREADABLE.to_string());
                    }
                });
            }
            Note::Polled(statuses) => {
                self.polling = false;
                for (bot, polled) in statuses.unwrap_or_default() {
                    let held = self.statuses.get(&bot);
                    let same = held.map_or(polled.is_empty(), |held| *held == polled);
                    if !same {
                        self.stale.add(Bots::one(&bot));
                        self.statuses.insert(bot, polled);
                    }
                }
            }
            Note::Read(id, whole, asked, Ok(page)) => {
                let waits = self.sessions().short_of(&id, &page, asked).is_some();
                match self.reading_back.get_mut(&id) {
                    // One read back at a time: the rows are read again when it is done.
                    Some(again) if waits => *again = true,
                    _ => {
                        let newest = Newest {
                            id,
                            whole,
                            asked,
                            page,
                        };
                        self.take_newest(core, gateway, Box::new(newest), OLDER_PAGES);
                    }
                }
            }
            Note::Read(id, _, asked, Err(_)) => self.give_up_rows(core, &id, asked),
            Note::ReadBack(mut newest, left, older) => match older {
                Ok(older) => {
                    newest.page.prepend(older);
                    self.take_newest(core, gateway, newest, left);
                }
                // The page by itself is not taken: what is on the screen stays.
                Err(_) => {
                    self.give_up_rows(core, &newest.id, newest.asked);
                    if self.reading_back.remove(&newest.id) == Some(true) {
                        self.read(gateway, newest.id);
                    }
                }
            },
            Note::Said(found) => self.found_messages(core, gateway, found),
            Note::SaidRead(number, hits) => {
                core.update(|world, _, _| world.said.add(number, hits, true));
            }
            Note::Older(id, cursor, left, page) => {
                let came = page.is_ok();
                // The apps ask again only when the top of the chat changes, and a page of a long
                // turn can leave it as it is: then the one before it is read at once.
                let next = core.update(|world, _, _| {
                    let mut sessions = self.sessions();
                    let same_top = sessions.apply_older(world, &id, &cursor, page.ok());
                    (same_top && left > 0)
                        .then(|| sessions.read_older(&id))
                        .flatten()
                });
                let profile = self.sessions().profile(&id).map(str::to_string);
                match next.zip(profile) {
                    Some((cursor, profile)) => {
                        read_older(gateway.clone(), profile, id.clone(), cursor, left - 1);
                    }
                    None => core.older_read(&id, came),
                }
            }
            Note::FileTold(id, file_id, told) => core.update(|world, _, _| {
                self.sessions().file_told(world, &id, &file_id, &told);
            }),
            Note::Attached {
                conversation_id,
                live_id,
                answer,
            } => {
                self.followed.insert(conversation_id.clone());
                // While it is taken up, the replay says how it went on: this would end its turn
                // before that.
                if !self.joining.contains_key(&conversation_id) {
                    let read = core.update(|world, _, now_ms| {
                        self.sessions()
                            .apply_answer(world, &conversation_id, *answer, now_ms)
                    });
                    if read {
                        self.read(gateway, conversation_id.clone());
                    }
                    self.change_again(core, gateway, &conversation_id);
                }
                self.tasks.stirred(&conversation_id);
                self.name_session(core, conversation_id.clone(), live_id);
                self.read_catalog(Some(gateway), Scope::Conversation(conversation_id));
            }
            Note::Models(options, used) => {
                let said = usage::said(&options, core.now_ms());
                core.update(|world, _, _| self.sessions().apply_models(world, options, &used));
                self.begin_quota(core, said);
            }
            Note::Quota(number, answers) => {
                self.told_quota(core, number, usage::said(&answers, core.now_ms()));
            }
            Note::Picture(bot, Ok(asset)) => {
                core.update(|world, _, _| self.sessions().pictured(world, &bot, asset.data));
            }
            Note::Picture(bot, Err(_)) => self.sessions().pictures.failed(&bot),
            Note::Tasks(id, asked, processes, subagents) => {
                let running = core.update(|world, _, now_ms| {
                    let mut sessions = self.sessions();
                    let subagents_run =
                        sessions.list_subagents(world, &id, subagents.as_ref(), asked);
                    let Some(conv) = world.conv_mut(&id) else {
                        return false;
                    };
                    conv.tasks = tasks::read(processes, subagents, &conv.tasks, now_ms);
                    sessions.complete_tasks(&id, &mut conv.tasks);
                    subagents_run || !conv.tasks.is_empty()
                });
                self.tasks.answered(&id, running);
                self.read_unclear(gateway, &id);
            }
            Note::AtWork(bot, asked, sessions) => {
                // A reading that failed changes nothing, and is tried again if there was one.
                if let Some(sessions) = sessions {
                    self.at_work.answered(&bot, !sessions.is_empty());
                    core.update(|world, _, _| {
                        self.sessions().apply_at_work(world, &bot, asked, &sessions);
                    });
                } else {
                    self.at_work.failed(&bot);
                }
            }
            Note::Subagent(id, subagent, told) => core.update(|world, _, _| {
                self.sessions().subagent_told(world, &id, &subagent, told);
            }),
            Note::TaskStopped(id, task_id, stopped, reply) => {
                if stopped == Stopped::NotHere {
                    core.update(|world, _, _| {
                        let tasks = world.conv_mut(&id).map(|conv| conv.tasks.iter_mut());
                        if let Some(task) = tasks.and_then(|mut all| all.find(|t| t.id == task_id))
                        {
                            task.can_stop = false;
                        }
                    });
                }
                self.tasks.stirred(&id);
                let _ = reply.send(stopped);
            }
            Note::Wrote(bot) => self.settle(Bots::one(&bot)),
            Note::Pinned {
                conversation_id,
                pinned,
                outcome,
                reply,
            } => {
                let taken = outcome.is_ok();
                core.update(|world, _, _| {
                    let mut sessions = self.sessions();
                    sessions.pin_answered(world, &conversation_id, pinned, taken);
                });
                // Listings from before the answer were left aside.
                self.stale_for(&conversation_id);
                // After the state, so that he is told of a refusal with the pin taken back.
                let _ = reply.send(outcome);
            }
            Note::Changed {
                conversation_id,
                change,
                outcome,
                answered,
                read_back,
            } => {
                // Which project an archived or restored session is in, the roster says.
                if change.operation == Change::ARCHIVE {
                    self.stale_for(&conversation_id);
                }
                core.update(|world, _, _| {
                    let read = read_back.map(|read| *read);
                    self.sessions().changed(
                        world,
                        &conversation_id,
                        &change,
                        outcome,
                        answered,
                        read,
                    );
                });
            }
            Note::QueueFailed {
                conversation_id,
                submission_id,
                failure,
            } => core.update(|world, _, now_ms| {
                let mut sessions = self.sessions();
                sessions.queue_failed(world, &conversation_id, &submission_id, failure, now_ms);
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
                self.stale_for(&conversation_id);
            }
            Note::ConnectionAnswerFailed {
                conversation_id,
                op_id,
                target_name,
                receipt_id,
            } => {
                core.update(|world, _, now_ms| {
                    self.sessions().connection_answer_failed(
                        world,
                        &conversation_id,
                        &op_id,
                        &target_name,
                        receipt_id.as_deref(),
                        now_ms,
                    );
                });
                self.stale_for(&conversation_id);
            }
            Note::SubmitFailed {
                conversation_id,
                submission_id,
                failure,
            } => core.update(|world, _, _| {
                let mut sessions = self.sessions();
                sessions.submit_failed(world, &conversation_id, &submission_id, failure);
            }),
            Note::RanAlready {
                conversation_id,
                submission_id,
            } => core.update(|world, _, _| {
                let mut sessions = self.sessions();
                sessions.ran_already(world, &conversation_id, &submission_id);
            }),
            Note::SteerFailed {
                conversation_id,
                submission_id,
                failure,
            } => core.update(|world, _, _| {
                let item_id = map::bubble_id(&submission_id);
                let mut sessions = self.sessions();
                sessions.steer_failed(world, &conversation_id, &item_id, failure);
            }),
            Note::Steered {
                conversation_id,
                submission_id,
                stored_as,
                at_once,
            } => core.update(|world, _, _| {
                let item_id = map::bubble_id(&submission_id);
                self.sessions()
                    .steered(world, &conversation_id, &item_id, stored_as, at_once);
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
                    carried: Carried::default(),
                    hidden: false,
                };
                self.order(core, Some(gateway), order);
            }
        }
    }

    /// Reads what runs for the conversations that something happened to, and again and again
    /// for an open one that has tasks.
    fn read_tasks(&mut self, core: &OrtziCore, gateway: &Gateway) {
        let now = Instant::now();
        let mut ready = self.tasks.changed(now, self.timing.task_gap);
        let polled = self.tasks.polled(now, self.timing.task_poll);
        if !polled.is_empty() {
            core.update(|_, is_open, _| ready.extend(polled.into_iter().filter(|id| is_open(id))));
        }
        for id in ready {
            let profile = self.sessions().profile(&id).map(str::to_string);
            let Some(profile) = profile else {
                continue;
            };
            let Some(live_id) = self.tasks.ask(&id, now) else {
                continue;
            };
            let gateway = gateway.clone();
            tokio::spawn(async move { gateway.tasks(&profile, id, live_id).await });
        }
    }

    /// Reads which sessions subagents run for, of the bots whose subagents began or ended, and
    /// again and again of those that had some. The listing reads it of every bot.
    fn read_at_work(&mut self, gateway: &Gateway) {
        let now = Instant::now();
        let mut ready = self.at_work.changed(now, self.timing.task_gap);
        ready.extend(self.at_work.polled(now, self.timing.task_poll));
        for bot in ready {
            self.at_work.asked(&bot, now);
            let gateway = gateway.clone();
            tokio::spawn(async move {
                let asked = Instant::now();
                let sessions = gateway.at_work(&bot).await;
                gateway.note(Note::AtWork(bot, asked, sessions));
            });
        }
    }

    /// The part of the roster that shows this conversation is out of date.
    fn stale_for(&mut self, conversation_id: &str) {
        let bot = self.sessions().profile(conversation_id).map(Bots::one);
        self.stale.add(bot.unwrap_or(Bots::All));
    }

    /// Reads the roster again, where something may have changed, once the last reading is over.
    fn list(&mut self, gateway: &Gateway) {
        if !self.stale.is_none()
            && !self.refreshing
            && self.refreshed.elapsed() >= self.timing.refresh_gap
        {
            let asked = std::mem::take(&mut self.stale);
            self.reading = asked.clone();
            self.refreshing = true;
            self.refreshed = Instant::now();
            let gateway = gateway.clone();
            let listed = self.sessions().listed();
            let known = self.profiles.clone();
            let link = self.link;
            let first = (!self.listed).then_some(link);
            tokio::spawn(async move {
                let listing = gateway.listing(asked, known, listed, first).await;
                gateway.note(Note::Listed(link, listing.map(Box::new)));
            });
        }
    }

    fn settle(&mut self, changed: Bots) {
        if self.settling.is_some() {
            self.changed_since.add(changed);
        } else if !changed.is_none() {
            self.settling = Some((Instant::now() + self.timing.notice_window, changed));
        }
    }

    fn tick(&mut self, gateway: &Gateway) {
        let now = Instant::now();
        if let Some((_, bots)) = self.settling.take_if(|(due, _)| *due <= now) {
            self.stale.add(bots);
            let since = std::mem::take(&mut self.changed_since);
            self.settle(since);
        }
        self.list(gateway);
        if !self.polling && !self.profiles.is_empty() && self.polled.elapsed() >= self.timing.poll {
            self.polling = true;
            self.polled = Instant::now();
            let gateway = gateway.clone();
            let profiles = self.profiles.clone();
            tokio::spawn(async move {
                let statuses = gateway.poll_statuses(&profiles).await.ok();
                gateway.note(Note::Polled(statuses));
            });
        }
    }
}
