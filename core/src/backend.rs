//! The seam toward the gateway. The core sends commands; a backend changes the state in return,
//! either with the events it hands back or, later, through `OrtziCore::update`.
//! The core owns every rule: what a send means, where a steer splits, what the queue does.

use std::collections::HashMap;
use std::sync::Arc;

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};
use tokio::sync::mpsc;
use ts_rs::TS;

use crate::OrtziError;
use crate::handle::{NOT_BUILT, refused};
use crate::picture::Picture;
use crate::said::Hit;
use crate::slash::Scope;
use crate::state::{Conv, World};
use crate::steps::Work;
use crate::view::{
    Approval, ApprovalDecision, Attachment, Effort, FileRef, ItemBody, PlaceRef, Request,
    SubagentState, Task, VoiceNote,
};

/// What he typed into a masked field. It goes to the gateway and nowhere else: it has no text form
/// for a log, and no view model takes it.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[ts(as = "String")]
pub struct Secret(String);

impl Secret {
    pub(crate) fn new(value: String) -> Self {
        Self(value)
    }

    pub(crate) fn reveal(&self) -> &str {
        &self.0
    }

    pub(crate) fn into_inner(self) -> String {
        self.0
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // The error of the library would say what stood in its place.
        let value = String::deserialize(deserializer);
        value.map(Self).map_err(|_| D::Error::custom("not a text"))
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret")
    }
}

/// The files of one message, ready to go with it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Attached {
    /// As his item shows them: the pictures that `carried` names, then its other files.
    pub files: Vec<FileRef>,
    /// The content of those that are shown as pictures.
    pub shown: Vec<Arc<Picture>>,
    pub carried: Carried,
    /// As he attached them, to put them into the composer again.
    pub originals: Arc<Vec<Attachment>>,
}

/// A message that did not go, as it was sent, to send it again.
pub(crate) struct Unsent {
    /// His words, where the item may not show them as they were.
    pub text: Option<String>,
    pub attached: Attached,
    /// The id to send it under again. `None`: it cannot go under its old ids.
    pub message_id: Option<String>,
}

/// How the message that goes to the gateway refers to its files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Carried {
    /// The path and type of each picture that the gateway keeps.
    pub pictures: Vec<(String, String)>,
    /// The reference to each other file, which goes into the text.
    pub references: Vec<String>,
}

/// What comes of a file that is got, in order. `End` or `Failed` is the last.
pub(crate) enum Chunk {
    Bytes(Vec<u8>),
    End,
    /// Words that say why it did not come.
    Failed(&'static str),
    /// He stopped it.
    Stopped,
}

/// What the user did, for the gateway to carry out. A backend reads only some of the fields.
#[allow(dead_code)]
pub(crate) enum Command {
    /// He is back, or the network is: make sure of the connection.
    Wake,
    RetryConnection,
    /// The app is not in front of him any more: nothing is to run on its own.
    Pause,
    /// It is in front of him again.
    Resume,
    /// He looks at the quota: have a fresh reading.
    RefreshQuota,
    CreateSession {
        conversation_id: String,
        place: PlaceRef,
        text: String,
        model_id: String,
        effort: Effort,
        /// Set when `text` is the transcript of a voice note.
        voice_seconds: Option<u32>,
        attached: Attached,
        /// Its own switch is set on before the first message: it runs without asking.
        unasked: bool,
    },
    /// The mode of a bot, the switch of a chat, or both, as he picked them.
    SetApproval {
        conversation_id: String,
        mode: Option<Approval>,
        switch: Option<bool>,
    },
    /// Have the approval mode of a bot anew.
    ReadApprovalMode {
        bot_id: String,
    },
    /// Have the skills and commands of a session or a bot: somebody looks for them.
    ReadCatalog {
        scope: Scope,
    },
    /// Have the chats in which these words were said, for `World::said`, where the number is that
    /// of the ask.
    SearchMessages {
        number: u64,
        query: String,
    },
    /// Somebody looks at this conversation: have its items.
    Load {
        conversation_id: String,
    },
    /// He scrolled to the first message that shows: have the ones before it.
    LoadOlder {
        conversation_id: String,
    },
    Prompt {
        conversation_id: String,
        /// The id of his bubble, which the core has added.
        item_id: String,
        text: String,
        voice_seconds: Option<u32>,
        attached: Attached,
    },
    /// A widget asks the bot something, in a turn that shows no bubble.
    Hidden {
        conversation_id: String,
        /// What stands for his bubble, which no item has: the reply is named after it.
        item_id: String,
        text: String,
    },
    Steer {
        conversation_id: String,
        item_id: String,
        text: String,
        voice_seconds: Option<u32>,
    },
    Stop {
        conversation_id: String,
    },
    AnswerApproval {
        conversation_id: String,
        request_id: String,
        decision: ApprovalDecision,
    },
    AnswerQuestion {
        conversation_id: String,
        request_id: String,
        answer: String,
    },
    /// The value that a request of the gateway asked for. Empty: he skipped it.
    AnswerSecret {
        conversation_id: String,
        request_id: String,
        value: Secret,
    },
    /// Answers a connection card: `values` holds the env entries (empty for a no-field step).
    /// When `skip` is true, skips this row.
    AnswerConnection {
        conversation_id: String,
        request_id: String,
        values: HashMap<String, Secret>,
        skip: bool,
    },
    /// A message was added to the queue.
    Queue {
        conversation_id: String,
        message_id: String,
        text: String,
        voice_seconds: Option<u32>,
        attached: Attached,
    },
    EditQueued {
        conversation_id: String,
        message_id: String,
        text: String,
    },
    RemoveQueued {
        conversation_id: String,
        message_id: String,
    },
    ResumeQueue {
        conversation_id: String,
    },
    /// He said yes to the backend's question. `payload` is what says it.
    ConfirmModel {
        conversation_id: String,
        payload: serde_json::Value,
    },
    SetModel {
        conversation_id: String,
        model_id: String,
        /// The effort of the conversation with this model. `None`: the model has no effort setting.
        /// Both are one change: a backend that cannot take the model takes neither.
        effort: Option<Effort>,
    },
    SetEffort {
        conversation_id: String,
        effort: Effort,
    },
    SetArchived {
        conversation_id: String,
        archived: bool,
    },
    SetUnread {
        conversation_id: String,
        unread: bool,
    },
    /// He wants to see a picture of the conversation that is not there.
    ShowPicture {
        conversation_id: String,
        file_id: String,
    },
}

/// What happened in a conversation.
#[derive(Debug, Clone)]
pub(crate) enum Event {
    /// The running turn took the steer: the reply splits here.
    SteerAccepted {
        conversation_id: String,
        item_id: String,
        text: String,
        voice_seconds: Option<u32>,
    },
    /// What the running turn does now, besides its steps.
    Status {
        conversation_id: String,
        text: String,
    },
    /// The running turn does something: a step of it begins.
    StepBegan {
        conversation_id: String,
        step: Work,
    },
    StepEnded {
        conversation_id: String,
        step_id: String,
        failed: bool,
    },
    /// The status line has said the step that ended last for long enough.
    StepRests {
        conversation_id: String,
        step_id: String,
    },
    /// More reply text. It opens a new reply when none is open.
    ReplyDelta {
        conversation_id: String,
        text: String,
    },
    /// The bot begins a turn that he did not ask for.
    TurnStarted {
        conversation_id: String,
    },
    TurnEnded {
        conversation_id: String,
    },
    /// The model failed: this line stands where the reply of the turn would be.
    TurnFailed {
        conversation_id: String,
        item_id: String,
        body: ItemBody,
    },
    /// The message with this id was a command that was answered with no turn of the bot.
    Ran {
        conversation_id: String,
        item_id: String,
        answer: String,
    },
    /// A subagent of the conversation runs no more.
    SubagentEnded {
        conversation_id: String,
        subagent_id: String,
        state: SubagentState,
        found: Option<String>,
    },
    /// The queue runs again and nothing else will start it: the core sends the next one.
    QueueResumed {
        conversation_id: String,
    },
    /// All the chats in which the words of the ask of that number were said.
    Said {
        number: u64,
        hits: Vec<Hit>,
    },
    /// A picture that he wanted to see came.
    FileCame {
        conversation_id: String,
        file_id: String,
    },
    /// A background task of the conversation runs no more.
    TaskEnded {
        conversation_id: String,
        task_id: String,
    },
    /// A connection card updated or settled (used by the fixture backend's timed steps).
    ConnectionChanged {
        conversation_id: String,
        request: Option<Request>,
        receipt: Option<String>,
    },
}

/// Makes a session and returns its id.
pub(crate) type SessionMaker = Box<dyn FnOnce() -> Result<String, OrtziError> + Send>;

/// Turns one voice note into its transcript.
pub(crate) type Transcriber = Box<dyn FnOnce() -> Result<String, OrtziError> + Send>;

/// Takes the files of one message to the gateway, for the conversation of that id, or says why
/// the message is refused.
pub(crate) type Stager = Box<dyn FnOnce(&str) -> Result<Attached, OrtziError> + Send>;

/// Reads a picture, if it is still to be had.
pub(crate) type PictureReader = Box<dyn FnOnce() -> Option<Arc<Picture>> + Send>;

/// Gives a session its new title, or says why it is refused.
pub(crate) type Renamer = Box<dyn FnOnce() -> Result<(), OrtziError> + Send>;

/// Has the gateway store a pin of a session, or says why it is refused.
pub(crate) type Pinner = Box<dyn FnOnce() -> Result<(), OrtziError> + Send>;

/// Has the gateway take the order to stop one task, or says why it is refused.
pub(crate) type Stopper = Box<dyn FnOnce() -> Result<(), OrtziError> + Send>;

/// Writes what is to be kept of the state on the device.
pub(crate) type Keeping = Box<dyn FnOnce() + Send>;

/// Waits until what he wrote has had its answer.
pub(crate) type Finishing = Box<dyn FnOnce() + Send>;

pub(crate) trait Backend: Send {
    /// What is to be kept of the state now, for the next start. The core calls it without a lock
    /// held, as it writes a file.
    fn keeping(&mut self, _world: &World) -> Option<Keeping> {
        None
    }

    /// Deletes what was kept, and keeps nothing from now on.
    fn forget(&mut self) {}

    /// For a core that is about to end with its process. The core calls it without a lock held,
    /// as the writes need it.
    fn finishing(&mut self) -> Option<Finishing> {
        None
    }

    /// How a voice note for this bot becomes text. The core calls the transcriber without a lock
    /// held, as it may wait for the gateway.
    fn transcriber(&mut self, _bot_id: &str, _voice: VoiceNote) -> Result<Transcriber, OrtziError> {
        Err(refused(NOT_BUILT))
    }

    /// How the files of a message to this bot get to the gateway. The core calls the stager
    /// without a lock held, as it may wait for the gateway.
    fn stager(&mut self, _bot_id: &str, _files: Vec<Attachment>) -> Result<Stager, OrtziError> {
        Err(refused(NOT_BUILT))
    }

    /// Sends the content of a file that an item of the conversation shows into `chunks`. It
    /// returns at once. `chunks` closed without an end is a failure.
    fn get_file(&mut self, conversation_id: &str, file_id: &str, chunks: mpsc::Sender<Chunk>);

    /// How a picture is read again whose content is not held any more. The core calls the reader
    /// without a lock held, as it may wait for the gateway.
    fn picture_reader(&mut self, _image_id: &str) -> Option<PictureReader> {
        None
    }

    /// A file that `Event::FileCame` names is there.
    fn file_came(&mut self, _world: &mut World, _conversation_id: &str, _file_id: &str) {}

    /// What exists when the core starts.
    fn load(&mut self, now_ms: i64) -> World;

    /// Carries out a command. The events returned have happened already. A backend that keeps
    /// its own record of the items writes them into `world` itself.
    fn command(&mut self, world: &mut World, command: Command, now_ms: i64) -> Vec<Event>;

    /// The reason why a model is refused at once, for a backend that knows it at the pick.
    fn refusal(&self, _model_id: &str) -> Option<&'static str> {
        None
    }

    /// When the next later event is due.
    fn next_due_ms(&self) -> Option<i64> {
        None
    }

    /// The events due at that time or earlier, in order.
    fn take_due(&mut self, _due_ms: i64) -> Vec<Event> {
        Vec::new()
    }

    /// How a new session gets its id, for a backend that does not leave that to the core. The
    /// core calls the maker without a lock held, as it may wait for the gateway.
    fn session_maker(
        &mut self,
        _world: &World,
        _place: &PlaceRef,
        _model_id: Option<&str>,
        _effort: Option<Effort>,
    ) -> Result<Option<SessionMaker>, OrtziError> {
        Ok(None)
    }

    /// How a pin of a session is stored, for a backend that does not leave that to the core. The
    /// core calls the pinner without a lock held, as it may wait for the gateway. `conv` still
    /// has the pin that it had.
    fn pinner(
        &mut self,
        _world: &World,
        _conv: &Conv,
        _pinned: bool,
    ) -> Result<Option<Pinner>, OrtziError> {
        Ok(None)
    }

    /// How a session gets a new title, for a backend that does not leave that to the core. The
    /// core calls the renamer without a lock held, as it may wait for the gateway.
    fn renamer(
        &mut self,
        _world: &World,
        _conv: &Conv,
        _title: &str,
    ) -> Result<Option<Renamer>, OrtziError> {
        Ok(None)
    }

    /// How a task that can be stopped is stopped. The core calls the stopper without a lock
    /// held, as it may wait for the gateway.
    fn stopper(&mut self, _conv: &Conv, _task: &Task, _now_ms: i64) -> Result<Stopper, OrtziError> {
        Err(refused(NOT_BUILT))
    }

    /// The id of the bubble of a message he sends now.
    fn bubble_id(&mut self, world: &mut World) -> String {
        world.mint("i")
    }

    /// Takes a message that did not go out of the conversation. `None` when there is no such
    /// message.
    fn take_unsent(
        &mut self,
        _world: &mut World,
        _conversation_id: &str,
        _item_id: &str,
    ) -> Option<Unsent> {
        None
    }

    /// The id of a message he queues now.
    fn queued_id(&mut self, world: &mut World) -> String {
        world.mint("q")
    }

    /// Whether a send must join the queue although no turn shows: a new message would otherwise
    /// run before the ones that wait.
    fn sends_to_queue(&self, _conv: &Conv) -> bool {
        false
    }

    /// Refuses an intent about a conversation that this backend cannot carry out now.
    fn accepts(&self, _world: &World, _conv: &Conv) -> Result<(), OrtziError> {
        Ok(())
    }

    /// How the push daemon client authenticates using this gateway's bearer.
    fn push_auth(&self) -> Option<crate::push::PushAuth> {
        None
    }

    /// Whether this backend is the in-memory demo fixture.
    fn is_fixture(&self) -> bool {
        false
    }
}
