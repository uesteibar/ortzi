//! What the shells draw. Plain data: it crosses to Kotlin through UniFFI and to TypeScript as
//! camelCase JSON. All times are epoch milliseconds, and every list is already in display order.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A recorded voice note, for `send` and `createSession`. The gateway turns it into the text of
/// the message.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct VoiceNote {
    /// The recording, in standard base64.
    pub audio_base64: String,
    /// Such as `audio/mp4` or `audio/webm`.
    pub mime_type: String,
    /// The length of the recording.
    pub seconds: u32,
}

/// The recording is never printed, so that it reaches no log.
impl std::fmt::Debug for VoiceNote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceNote")
            .field("mime_type", &self.mime_type)
            .field("seconds", &self.seconds)
            .finish_non_exhaustive()
    }
}

/// Why a message of his did not go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct NotSent {
    /// In words, to say after "Not sent". `None` when nothing is known of it.
    pub reason: Option<String>,
}

/// A message that did not go, to put into the composer again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct TakenBack {
    pub text: String,
    pub files: Vec<Attachment>,
}

/// A file that he attaches to a message, for `send` and `createSession`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub name: String,
    /// Such as `image/png` or `text/plain`.
    pub mime_type: String,
    /// The content, in standard base64.
    pub data_base64: String,
}

/// The content is never printed, so that it reaches no log.
impl std::fmt::Debug for Attachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Attachment")
            .field("mime_type", &self.mime_type)
            .finish_non_exhaustive()
    }
}

/// The size of a file that he wants to attach, for `fit_files`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FileSize {
    pub name: String,
    pub mime_type: String,
    /// As it will be sent.
    pub size_bytes: u64,
}

/// What a composer takes of the files that he added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Fitting {
    /// One for each file that he added.
    pub taken: Vec<bool>,
    /// Why one was not taken.
    pub refusal: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Image,
    File,
}

/// A file of a message, his or a bot's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FileRef {
    /// What an intent names it by, with its item. Equal files have the same one.
    pub id: String,
    /// It has no folders and nothing that hides its ending.
    pub name: String,
    pub mime_type: String,
    pub kind: FileKind,
    /// Not known until the gateway has said it.
    #[ts(type = "number | null")]
    pub size_bytes: Option<u64>,
    /// The picture, when the core can give it. Without one, show the name.
    pub image: Option<ImageRef>,
    /// The system's app may open it. Any other file can be a program: it is only saved.
    pub opens: bool,
    /// Why it cannot be had, in words to show, such as "No longer on the gateway".
    pub gone: Option<String>,
}

/// A piece of what a bot says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Part {
    /// Whole Markdown.
    Markdown {
        text: String,
    },
    /// A picture, or several with nothing between them. One without `image` is on its way: hold
    /// its place.
    Pictures {
        pictures: Vec<FileRef>,
    },
    File {
        file: FileRef,
    },
    /// A bot's HTML file that runs where it stands in the reply. `getFile` reads it, not while the
    /// reply streams: one over [`WIDGET_MOST_BYTES`] or that does not come is shown as `File`.
    Widget {
        file: FileRef,
        /// It changes when a turn of the chat ends: the bot may have written the file anew. Read
        /// it again, and draw it again only when it is not the same.
        reads: u32,
    },
    /// A picture that is not there. `showPicture` has it read.
    Unloaded {
        /// What `showPicture` names it by, with its item.
        id: String,
        /// "Picture from status.example.com", or the name of the file.
        label: String,
        /// Why it did not come, once it was asked for.
        reason: Option<String>,
        /// It is being read.
        loads: bool,
    },
}

/// The most bytes of the HTML of a widget or a page that runs in the chat.
pub const WIDGET_MOST_BYTES: u64 = 2 * 1024 * 1024;

/// A page that a bot opened with its tool `desktop_preview`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// What the bot calls it, else the name of the file or the host.
    pub label: String,
    pub kind: PageKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PageKind {
    /// An HTML file of the gateway: it opens in the app's viewer, locked as a widget is. One over
    /// [`WIDGET_MOST_BYTES`] or `gone` is only a file.
    Html { file: FileRef },
    /// Any other file of the gateway: a file as any other.
    File { file: FileRef },
    /// An `http` or `https` address of the web: it opens in the system's browser when he asks.
    Web { address: String },
    /// An address of the gateway's own machine, such as `http://localhost:5173`: it does not open
    /// here.
    Local { address: String },
}

/// A picture of a message: what to ask `picture` for, and the size that it is drawn at, so that
/// its place can be held before it is there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ImageRef {
    /// Says the content: what a shell keeps by it stays good.
    pub id: String,
    /// In pixels, with the turn that the EXIF of a photo asks for.
    pub width: u32,
    pub height: u32,
}

/// What `picture` answers.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct PictureContent {
    /// Such as `image/png`.
    pub mime_type: String,
    pub bytes: Vec<u8>,
}

/// The content is never printed, so that it reaches no log.
impl std::fmt::Debug for PictureContent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PictureContent")
            .field("mime_type", &self.mime_type)
            .finish_non_exhaustive()
    }
}

/// The one mark of a row: the strongest of needs you, working and unread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum Mark {
    NeedsYou,
    Working,
    Unread,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FaceShape {
    Circle,
    Squircle,
    Pill,
    Triangle,
    Hexagon,
    Cloud,
    Drop,
}

/// One filled outline of a face that the core draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FacePath {
    /// SVG path data in a square of 0 to 100.
    pub d: String,
    /// `#rrggbb`
    pub fill: String,
}

/// A bot's face.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Face {
    pub shape: FaceShape,
    /// `#rrggbb`
    pub color: String,
    /// Empty: the shell draws `shape` in `color`, with the eyes of
    /// `docs/mocks/r3/shared/avatars.js`. Else it draws these paths, in order, and nothing else.
    pub paths: Vec<FacePath>,
    /// The id of the bot's picture (png, jpeg or webp), for `picture`. When set, the shell draws
    /// it as the face and nothing else, and the drawn face until it has it.
    pub image: Option<String>,
}

/// Whether a conversation is archived, and whether it can be. `reason` says why not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Archive {
    pub archived: bool,
    pub allowed: bool,
    pub reason: Option<String>,
}

/// Whether a session is pinned, and whether that can be changed. A bot chat never is: a bot has
/// a pin of its own, which stays on the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Pin {
    pub pinned: bool,
    pub allowed: bool,
}

// ---- roster

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Roster {
    /// Grows with every change. A shell keeps the highest it has seen.
    pub revision: u64,
    /// Longest wait first. Empty: there is no Needs-you section.
    pub needs_you: Vec<NeedsYouRow>,
    /// The pinned sessions of all bots that are not archived, latest activity first. Empty:
    /// there is no Pinned section. Each is in its project under its bot too.
    #[uniffi(default = [])]
    pub pinned: Vec<PinnedRow>,
    pub bots: Vec<BotRow>,
    /// Whether the rows above are live. The fixture is always online. The core always sends it.
    /// It is optional so that a roster that a shell builds itself needs none: that means online.
    #[ts(optional)]
    #[uniffi(default = None)]
    pub connection: Option<Connection>,
    /// What is used of the quota of each AI provider: those with a reading first. Empty: there is
    /// nothing to tell of. The core always sends it; it is optional as `connection` is.
    #[ts(optional)]
    #[uniffi(default = None)]
    pub quota: Option<Vec<QuotaBlock>>,
}

/// The quota of one login of an AI provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct QuotaBlock {
    /// Stays the same from one roster to the next.
    pub id: String,
    /// The provider, as the model picker names it.
    pub name: String,
    /// What tells this login from the others of the provider: its label, or the names of the bots
    /// that use it. Null when there is one login.
    pub account: Option<String>,
    /// The faces to draw in place of the names: those of the first bots in `account`, in its order.
    /// Empty when `account` does not name bots.
    pub faces: Vec<Face>,
    /// How many bots of `account` have no face here: "+N" after the faces.
    pub more_faces: u32,
    pub state: QuotaState,
    /// What is known of a login without numbers, such as "Limited", in place of "No reading".
    pub note: Option<String>,
    /// When what the note says ends. The core knows no time zone, so the shell writes the time.
    pub note_until_ms: Option<i64>,
    /// The whole percent used of its tightest limit, for the meter. A limit of some models only
    /// does not count beside one of the whole login. Null: no reading.
    pub used: Option<u32>,
    /// The colour of the meter's bar, by `used`.
    pub level: QuotaLevel,
    /// In the order of the provider. Empty without a reading.
    pub limits: Vec<QuotaLimit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum QuotaState {
    Live,
    /// The last numbers that there are, from that time.
    Old {
        read_ms: i64,
    },
    /// The gateway is asked for the first numbers.
    Reading,
    None,
}

/// How much leeway a limit has left. An old reading is always `Plain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum QuotaLevel {
    /// Under 50 % used: no colour.
    Plain,
    /// 50 % used or more.
    Mid,
    /// 75 % used or more.
    Tight,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct QuotaLimit {
    /// Such as "Session" or "Week".
    pub name: String,
    /// Whole percent. 0 only when nothing is used, 100 only when nothing is left.
    pub used: u32,
    /// How many of the 20 strokes are on, by the same rule.
    pub strokes: u32,
    /// 75 % used or more: the percent is bold.
    pub low: bool,
    /// The colour of the strokes and of the percent.
    pub level: QuotaLevel,
    /// Nothing is left.
    pub out: bool,
    pub resets_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionState {
    /// No roster from the gateway yet, or a first try to come back that still goes on.
    Connecting,
    Online,
    /// The connection was lost moments ago, or he has just come back to the app. Not offline: what
    /// shows stays, what he does waits and goes out when the gateway answers.
    Returning,
    Offline,
}

impl ConnectionState {
    /// Whether what he does now goes to the gateway, at once or in a moment.
    pub(crate) fn takes(self) -> bool {
        matches!(self, Self::Online | Self::Returning)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub state: ConnectionState,
    /// Short, and fit to show.
    pub message: Option<String>,
    /// Where a press of "Retry" stands. None: there is no press, as it could not help.
    #[uniffi(default = None)]
    pub retry: Option<Retry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum Retry {
    /// Offline, and the button shows.
    Offered,
    /// He pressed it: the strip says "Connecting…". The state is `returning` meanwhile.
    Trying,
}

/// A session in the Pinned section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct PinnedRow {
    pub bot_id: String,
    pub face: Face,
    /// The row that the session has in its project.
    pub session: SessionRow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct NeedsYouRow {
    pub conversation_id: String,
    pub bot_id: String,
    pub face: Face,
    /// What is asked: the title of the request.
    pub asked: String,
    /// "Orbit" or "Orbit › Meridian".
    pub place: String,
    pub conversation_title: String,
    pub since_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct BotRow {
    pub id: String,
    pub name: String,
    pub face: Face,
    /// The bot chat, and nothing else (product rule 1).
    pub chat: BotChatRow,
    /// What happens in the bot's sessions. It never changes `chat`.
    pub sessions: SessionCounts,
    /// Every project of the bot, also one with no session. The group without a project is last,
    /// and is there only when it has sessions. Empty: no project and no session.
    pub projects: Vec<ProjectRow>,
    /// What an open bot shows on the phone's home, ready to draw: its active sessions and the
    /// latest of the last day. A project with none of them is not here.
    #[uniffi(default = [])]
    pub short_list: Vec<SessionGroup>,
    /// He pinned it: see [`crate::OrtziCore::set_pinned_bots`].
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct BotChatRow {
    pub conversation_id: String,
    /// One line: the last message, or the request title when the bot chat needs you.
    pub preview: String,
    pub time_ms: i64,
    pub mark: Mark,
    pub unread: bool,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record,
)]
#[serde(rename_all = "camelCase")]
pub struct SessionCounts {
    pub needs_you: u32,
    pub working: u32,
    pub unread: u32,
    /// Every session that is not archived.
    #[uniffi(default = 0)]
    pub total: u32,
}

/// The sessions of one project in the short list of a bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SessionGroup {
    /// Null for the group without a project.
    pub project_id: Option<String>,
    pub name: String,
    pub sessions: Vec<SessionRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRow {
    /// Null for the group without a project.
    pub id: Option<String>,
    pub name: String,
    pub count: u32,
    /// One mark for what is inside, shown on a collapsed header.
    pub mark: Mark,
    pub sessions: Vec<SessionRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    pub conversation_id: String,
    pub title: String,
    pub time_ms: i64,
    pub mark: Mark,
    pub unread: bool,
    pub archive: Archive,
    pub pin: Pin,
}

// ---- conversation

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum ConversationKind {
    BotChat,
    Session,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    /// The revision of the last patch that this snapshot includes.
    pub revision: u64,
    pub kind: ConversationKind,
    pub bot_id: String,
    pub bot_name: String,
    pub face: Face,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    /// "Bot chat", or the title of the session.
    pub title: String,
    /// "Orbit" or "Orbit › Meridian".
    pub path: String,
    pub items: Vec<Item>,
    /// `load_older` can bring rows above the first item.
    pub has_older: bool,
    /// The reply that was unread when the conversation was opened.
    pub first_new_item_id: Option<String>,
    /// Set while a turn runs. It sits below the last item.
    pub status: Option<StatusLine>,
    pub queue: Queue,
    pub request: Option<Request>,
    /// He holds that card folded to its title.
    pub request_folded: bool,
    pub composer: Composer,
    pub archive: Archive,
    pub pin: Pin,
    /// What runs in the background for this conversation, the oldest first. Empty: nothing does.
    pub tasks: Vec<Task>,
    /// The rows that came while it is open, by his send or answer on this device or by the end of
    /// a turn: they move in as they come. Empty in the first snapshot of an open; the rest is history.
    #[serde(default)]
    #[uniffi(default = [])]
    pub came: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum TaskKind {
    Process,
    Subagent,
}

/// The receipt of a turn in which the bot chose to say nothing.
pub(crate) const STAYED_SILENT: &str = "Stayed silent";

/// A background process or a sub-agent that still runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub kind: TaskKind,
    /// One short line: the start of the command of a process, the goal or name of a sub-agent.
    pub title: String,
    /// The whole command of a process, or the whole goal of a sub-agent, line breaks kept.
    pub detail: String,
    /// Only the start of the command is known: `detail` is that start, ending in "…".
    pub detail_cut: bool,
    pub started_ms: i64,
    /// Whether `stopTask` can ask the gateway to stop it.
    pub can_stop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub time_ms: i64,
    pub body: ItemBody,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ItemBody {
    /// His message.
    User {
        text: String,
        steer: bool,
        /// Set for a voice note: its length. `text` is then the transcript.
        voice_seconds: Option<u32>,
        /// The files that he attached, in his order. `text` is empty when the message is only
        /// files.
        files: Vec<FileRef>,
        /// Set while the gateway has not taken the message: it can be sent again, thrown away
        /// or, with `take_back`, put into the composer again.
        #[uniffi(default = None)]
        not_sent: Option<NotSent>,
    },
    /// The bot's reply.
    Reply {
        /// All that it says, as the bot wrote it: formulas too, and a file reads as its name.
        /// Copy takes this, and `parts` is what is drawn.
        markdown: String,
        /// The same in its pieces, when it has files or pictures. Empty: all of it is `markdown`.
        #[uniffi(default = [])]
        parts: Vec<Part>,
        streaming: bool,
        /// The display name of the bot that this reply answers. Without one, it answers him.
        to: Option<String>,
    },
    /// What is left of an answered request, such as "Allowed once".
    Receipt { text: String },
    /// A turn that failed: one line where its reply would be, which opens to what the provider
    /// said.
    Failed {
        /// Why, such as "Anthropic is rate limiting".
        reason: String,
        /// When the limit resets, if Hermes says it.
        resets_ms: Option<i64>,
        said: String,
    },
    /// A command that the gateway answered by itself, with no turn of the bot: one quiet line,
    /// which opens to the whole answer. The gateway stores neither, so it goes with the app.
    Ran {
        /// What he typed, on one line.
        command: String,
        /// The first line of the answer, without markdown marks.
        line: String,
        markdown: String,
        /// As in `Reply`.
        #[uniffi(default = [])]
        parts: Vec<Part>,
    },
    /// A message that another bot sent to this one.
    Peer {
        /// The display name of that bot.
        from: String,
        markdown: String,
        /// As in `Reply`.
        #[uniffi(default = [])]
        parts: Vec<Part>,
    },
    /// The subagents that the bot started in one place.
    Subagents {
        /// What a group says over its rows, such as "2 of 3 subagents running". One alone has
        /// none and is its row.
        line: Option<String>,
        /// How long the group took, once all of it is over and a time is known.
        took_ms: Option<i64>,
        subagents: Vec<Subagent>,
    },
    /// A page that the bot opened, where it opened it. The same page opened again in one turn
    /// has one item.
    Page { page: Page },
    /// What the bot did in a turn that is over: one quiet line, which opens to the steps.
    Worked {
        /// "Worked for 2m 18s · 9 steps". Only "Worked" while older rows hold the rest of them.
        line: String,
        /// The oldest first.
        steps: Vec<Step>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Subagent {
    /// It stays the same for as long as the conversation is there.
    pub id: String,
    /// What it was started for, on one line.
    pub goal: String,
    /// Its whole task, line breaks kept.
    pub task: String,
    pub state: SubagentState,
    pub started_ms: i64,
    /// Not set while it runs, and when nothing says when it ended.
    pub ended_ms: Option<i64>,
    /// What it found, as Markdown. For one that failed, first why.
    pub found: Option<String>,
    /// The pieces of `found`, as in `Reply`.
    #[uniffi(default = [])]
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum SubagentState {
    /// It works, or waits for its turn to.
    Running,
    Finished,
    Failed,
    /// Somebody stopped it.
    Stopped,
    /// It is over, and nothing says how it went.
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct StatusLine {
    /// What the bot does now, on one line.
    pub text: String,
    /// `text` is a command, to show as code.
    pub command: bool,
    /// What the line says in place of `text` while the steps are open over it.
    pub open_text: String,
    /// When the turn began.
    pub started_at_ms: i64,
    /// What the turn did and does, the oldest first.
    pub steps: Vec<Step>,
}

/// One thing that the bot did in a turn, such as a command that it ran or a file that it read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    /// `line` is a command, to show as code.
    pub command: bool,
    /// The command on one line, else what it does in words: "Reading views.md", and once it is
    /// over "Read views.md".
    pub line: String,
    /// The whole command, path or query, line breaks kept. Without one, `line` is all of it.
    pub text: Option<String>,
    /// `text` is only the start of it, ending in "…".
    pub text_cut: bool,
    /// Not set when nothing says when it began.
    pub started_ms: Option<i64>,
    /// Not set while it runs.
    pub ended_ms: Option<i64>,
    /// It is over and did not work, as far as this device knows.
    pub failed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    /// Stop holds the queue until he resumes it.
    pub held: bool,
    pub messages: Vec<QueuedMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct QueuedMessage {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Request {
    Approval {
        id: String,
        title: String,
        /// What he allows: a command, the change of a file, or another act in words.
        command: String,
        reason: String,
        /// What the gateway takes as an answer, in the order in which a card offers it.
        choices: Vec<ApprovalDecision>,
        since_ms: i64,
    },
    /// A free text answer is always allowed besides the choices.
    Question {
        id: String,
        title: String,
        choices: Vec<String>,
        /// He can pick more than one choice. `answerChoices` takes them.
        multi_select: bool,
        /// Its place, when the bot asked several at once. They come one after another.
        step: Option<QuestionStep>,
        since_ms: i64,
    },
    /// Something that is typed into a masked field and that no view model ever holds.
    /// `answerSecret` takes it, and `skipRequest` goes on without it.
    Secret {
        id: String,
        title: String,
        kind: SecretKind,
        /// What it is for, to show as code: the name of the key, the command or the site.
        /// Empty when the title says it all.
        detail: String,
        /// What the gateway says about it. May be empty.
        prompt: String,
        since_ms: i64,
    },
    /// The name and the password for a site, which `answerLogin` takes. `skipRequest` goes on
    /// without them.
    Login {
        id: String,
        title: String,
        site: String,
        since_ms: i64,
    },
    /// A tool server on the gateway (`manage_connections`) that asks for values or approval.
    /// `answerConnection` sends the values (or approves a no-field step); `skipRequest` skips it.
    Connection {
        id: String,
        title: String,
        /// What runs on the gateway, in mono (`launch.target`; old and new for an update).
        /// Empty when the gateway sent none.
        target: String,
        /// One line under `target`: what it gets, "Connecting…", or why it failed.
        detail: String,
        /// Fields to fill, in order. Empty for a no-field step or while connecting.
        fields: Vec<ConnectionField>,
        /// Label for the primary button ("Add", "Update", "Replace", "Allow", "Try again").
        action: String,
        phase: ConnectionPhase,
        /// Incremented when a failed attempt returns to input so shells reset fields.
        attempt: u32,
        /// Its place when the operation has several rows in scope. They come one after another.
        step: Option<QuestionStep>,
        since_ms: i64,
    },
    /// Ortzi cannot show what the gateway asks. It takes no answer here: another client can give
    /// it.
    Unsupported {
        id: String,
        title: String,
        since_ms: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionField {
    /// Environment variable name.
    pub name: String,
    /// Must be filled before the answer can go.
    pub required: bool,
    /// Masked input when true; plain mono text when false.
    pub secret: bool,
    /// Initial value for a non-secret field.
    pub default: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionPhase {
    Pending,
    Connecting,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct QuestionStep {
    /// From 1.
    pub number: u32,
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum SecretKind {
    /// An API key, which the gateway stores.
    Key,
    /// The password for `sudo` on the gateway's machine.
    Sudo,
    /// The master password of a password manager.
    Unlock,
    /// A one-time code.
    Code,
}

impl Request {
    pub fn id(&self) -> &str {
        match self {
            Request::Approval { id, .. }
            | Request::Question { id, .. }
            | Request::Secret { id, .. }
            | Request::Login { id, .. }
            | Request::Connection { id, .. }
            | Request::Unsupported { id, .. } => id,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Request::Approval { title, .. }
            | Request::Question { title, .. }
            | Request::Secret { title, .. }
            | Request::Login { title, .. }
            | Request::Connection { title, .. }
            | Request::Unsupported { title, .. } => title,
        }
    }

    pub fn since_ms(&self) -> i64 {
        match self {
            Request::Approval { since_ms, .. }
            | Request::Question { since_ms, .. }
            | Request::Secret { since_ms, .. }
            | Request::Login { since_ms, .. }
            | Request::Connection { since_ms, .. }
            | Request::Unsupported { since_ms, .. } => *since_ms,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum ApprovalDecision {
    Deny,
    AllowSession,
    AllowOnce,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, uniffi::Enum,
)]
#[serde(rename_all = "camelCase")]
pub enum Effort {
    /// Thinking is off.
    None,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
    Ultra,
    Persistent,
}

impl Effort {
    /// Every level a client of the gateway can set, from the least to the most.
    pub const ALL: [Effort; 9] = [
        Effort::None,
        Effort::Minimal,
        Effort::Low,
        Effort::Medium,
        Effort::High,
        Effort::Xhigh,
        Effort::Max,
        Effort::Ultra,
        Effort::Persistent,
    ];

    /// The name of the level, the same in the views and on the gateway.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Effort::None => "none",
            Effort::Minimal => "minimal",
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::Xhigh => "xhigh",
            Effort::Max => "max",
            Effort::Ultra => "ultra",
            Effort::Persistent => "persistent",
        }
    }

    /// The short label, as the shells write it.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Effort::None => "Off",
            Effort::Minimal => "Minimal",
            Effort::Low => "Low",
            Effort::Medium => "Medium",
            Effort::High => "High",
            Effort::Xhigh => "X-high",
            Effort::Max => "Max",
            Effort::Ultra => "Ultra",
            Effort::Persistent => "Persistent",
        }
    }

    pub(crate) fn named(word: &str) -> Option<Effort> {
        Effort::ALL.into_iter().find(|effort| effort.word() == word)
    }
}

/// The gateway's question on a change that it guards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Confirm {
    /// The gateway's own words, a line each.
    pub text: String,
    /// What he gets when he says yes.
    pub model_id: String,
    pub effort: Option<Effort>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Composer {
    pub model_id: String,
    pub model_name: String,
    pub effort: Effort,
    pub turn_running: bool,
    /// The running turn takes no steer: what he sends waits in the queue.
    #[uniffi(default = false)]
    pub waits: bool,
    /// One sentence on the last choice of a model or a level that was not taken, until his next
    /// choice or message in this conversation.
    #[uniffi(default = None)]
    pub refused: Option<String>,
    /// What the gateway asks before it takes the model that he picked. `confirm_model` says yes;
    /// his next choice or message drops the question.
    #[uniffi(default = None)]
    pub confirm: Option<Confirm>,
    /// One sentence while the last turn ran on another model than the one the session holds.
    #[uniffi(default = None)]
    pub fallback: Option<String>,
    /// The approval selector. `None` until the gateway said how it is set: a shell then shows no
    /// value.
    #[uniffi(default = None)]
    pub approvals: Option<Approvals>,
    /// Who serves the model. `None` when there is no model to name, or nobody said who serves it.
    #[uniffi(default = None)]
    pub provider: Option<ProviderSign>,
}

/// The mark of a provider, which a shell draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSign {
    /// The provider's name, for a screen reader.
    pub name: String,
    /// The drawing of its mark in `assets/provider-marks`, without `.svg`. Null when it has none:
    /// `letter` then stands for it, in a thin ring.
    pub mark: Option<String>,
    pub letter: String,
}

/// How risky actions are approved: a mode of a bot, or what one of its chats does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum Approval {
    Manual,
    Smart,
    /// Run without asking.
    Off,
    /// As the bot is set.
    Ask,
}

/// The approval selector of a bot chat (the bot's mode) or of a session (its own switch).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Approvals {
    pub title: String,
    /// The row in use.
    pub current: Approval,
    pub rows: Vec<ApprovalRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRow {
    pub choice: Approval,
    pub label: String,
    /// What the row does, or why it cannot be picked.
    pub detail: String,
    pub disabled: bool,
}

// ---- patches

/// One change to an open conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPatch {
    pub conversation_id: String,
    /// One more than the revision before it.
    pub revision: u64,
    pub change: Change,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    /// A new item, below the last one.
    ItemAdded {
        item: Item,
    },
    /// More text at the end of a reply.
    TextAppended {
        item_id: String,
        text: String,
    },
    ItemReplaced {
        item: Item,
    },
    /// These items, in order, go before the item `before_item_id`; without one, at the end.
    ItemsInserted {
        items: Vec<Item>,
        before_item_id: Option<String>,
    },
    OlderChanged {
        has_older: bool,
    },
    /// The status line comes, goes, or is that of another turn.
    StatusChanged {
        status: Option<StatusLine>,
    },
    /// The status line says something else.
    StatusSaid {
        text: String,
        command: bool,
        open_text: String,
    },
    /// Steps of the status line: each takes the place of the one with its id, else comes last.
    StepsChanged {
        steps: Vec<Step>,
    },
    QueueChanged {
        queue: Queue,
    },
    RequestChanged {
        request: Option<Request>,
        folded: bool,
    },
    ComposerChanged {
        composer: Composer,
    },
    ArchiveChanged {
        archive: Archive,
    },
    PinChanged {
        pin: Pin,
    },
    TitleChanged {
        title: String,
    },
    TasksChanged {
        tasks: Vec<Task>,
    },
    /// Replaces `came`. It comes before the rows that it names.
    CameChanged {
        came: Vec<String>,
    },
}

// ---- places, models, search

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct PlaceRef {
    pub bot_id: String,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub bot_id: String,
    pub project_id: Option<String>,
    pub bot_name: String,
    pub project_name: Option<String>,
    pub face: Face,
    /// "Civic" or "Orbit › Meridian".
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Places {
    /// The three last used. Empty when there is a query.
    pub recent: Vec<Place>,
    /// Every place, or the matches of the query.
    pub all: Vec<Place>,
}

/// What a new session's empty screen needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub place: Place,
    pub composer: Composer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ModelOption {
    pub id: String,
    pub name: String,
    pub provider: String,
    /// The mark of that provider, for a draft whose shell keeps the choice.
    pub sign: ProviderSign,
    /// It is on the list that he keeps.
    pub kept: bool,
    /// The effort levels that the model offers, from the least to the most. Empty when it has no
    /// effort setting.
    pub efforts: Vec<Effort>,
    /// The effort that he last used with this model. Null when there is none, or when the model
    /// does not offer that level any more.
    pub last_effort: Option<Effort>,
    /// The effort that a new session with this model starts with: `last_effort`, else the usual
    /// one. Null when the model has no effort setting.
    pub start_effort: Option<Effort>,
    /// Null when the gateway does not say.
    pub price: Option<ModelPrice>,
}

/// What a model costs for a million tokens, as the gateway writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ModelPrice {
    pub input: String,
    pub output: String,
    pub free: bool,
}

/// The models that he keeps and the effort that he last used with each. A shell stores it for
/// its device, whole, and never edits it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ModelPrefs {
    /// Model ids. Null until he edits the list.
    pub kept: Option<Vec<String>>,
    /// Model id → the effort.
    pub efforts: HashMap<String, Effort>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ModelGroup {
    /// Stays the same from one list to the next.
    pub id: String,
    /// The name to show.
    pub provider: String,
    pub models: Vec<ModelOption>,
}

/// The skills that the composer lists for a "/", and what the text does while a turn runs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SlashList {
    /// The rows, the one to choose first at the start. Empty: there is no list.
    pub rows: Vec<SlashRow>,
    /// The rows are not known yet. A roster tells when to ask again.
    pub loading: bool,
    /// Sent while a turn runs, the text waits in the queue and does not steer: it starts with a
    /// skill or a command.
    pub waits: bool,
}

/// One skill. Completed, the text of the composer is `/name `.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SlashRow {
    /// Without the slash.
    pub name: String,
    /// What it does, in one line.
    pub about: String,
    /// The part of the name that the text matched, from `from` to before `to`, in UTF-16 units.
    /// Both are 0 when no part of the name matched.
    pub from: u32,
    pub to: u32,
}

/// The models under their providers: those of the list, or with a query those that match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ModelList {
    pub groups: Vec<ModelGroup>,
    /// Every effort level, from the least to the most: the columns of a selector.
    pub efforts: Vec<Effort>,
}

/// The finder's groups, in the order they show. With a query, a session, a bot chat or an archived
/// row that was active later comes before one that matches as well: see `Kind` in `finder.rs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    /// "Waiting for you": the chats that need him, the longest waiting first, then the other
    /// unread ones, the latest active first. An open chat that will be marked read when he
    /// leaves it is not among the unread. Only without a query. A chat here is in no other group.
    pub waiting: Vec<FoundConversation>,
    /// The five chats that were active last, sessions and bot chats of all bots together, the
    /// latest first, without those in `waiting`. A bot chat with no activity is not one. Only
    /// without a query.
    pub recent: Vec<FoundConversation>,
    /// With a query, the bot chats that match. Without one, those in neither group above.
    pub bot_chats: Vec<FoundConversation>,
    /// The sessions that match. Empty without a query.
    pub sessions: Vec<FoundConversation>,
    /// "New session in …" for places that match, at most three.
    pub new_session: Vec<Place>,
    /// The dimmed "More" group.
    pub more: Vec<FoundMore>,
    /// The ids of the shell's commands that match, the best first. Empty without a query.
    pub commands: Vec<String>,
}

/// A command of a shell's own, such as "New session", for `search` to rank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SearchCommand {
    pub id: String,
    pub label: String,
    /// More words to match on.
    #[uniffi(default = None)]
    pub words: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FoundConversation {
    pub conversation_id: String,
    pub bot_id: String,
    pub face: Face,
    /// The bot's name for a bot chat.
    pub title: String,
    /// "Bot chat", or the place of the session.
    pub path: String,
    pub time_ms: i64,
    pub mark: Mark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FoundMore {
    /// Set when the conversation can be restored.
    pub conversation_id: Option<String>,
    pub face: Option<Face>,
    pub title: String,
    pub path: String,
    pub time_ms: i64,
    /// Why it is in this group, such as "Archived".
    pub reason: String,
}

/// The finder's group "In messages": the chats where the words were said and that `search` does
/// not give for the same query, the latest active first. It comes in one push or more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FoundMessages {
    /// The query that this answers. A shell shows it only for the query that is typed now.
    pub query: String,
    pub rows: Vec<FoundMessage>,
    /// Nothing more comes for this query: without a row, nothing was said.
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FoundMessage {
    pub conversation_id: String,
    pub bot_id: String,
    pub face: Face,
    /// The bot's name for a bot chat.
    pub title: String,
    /// "Bot chat", or the place of the session.
    pub path: String,
    /// Of the chat's last activity: the time of the message is not known.
    pub time_ms: i64,
    /// The words are his own: a shell puts "You: " before them.
    pub his: bool,
    /// The words around the match, in three parts of one line.
    pub before: String,
    pub hit: String,
    pub after: String,
    /// What to look for in the chat when he opens it: those of his words that were said here.
    pub words: String,
    /// "Archived", for a row that shows quiet.
    pub reason: Option<String>,
}

/// A part of a text, from `from` to before `to`, in UTF-16 units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct TextRange {
    pub from: u32,
    pub to: u32,
}

// ---- push

/// Which shell is reporting presence to the push daemon (`docs/push.md`, section 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum PushApp {
    Phone,
    Mac,
}

/// Which per-bot notification switch is being toggled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum PushSwitch {
    BotChat,
    Sessions,
}

/// Answer of `GET /v1/status` from the push daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct PushStatus {
    pub ok: bool,
    pub version: String,
    pub devices: u32,
}

/// One bot row in the Notifications sheet, joined from the roster and the daemon's settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct BotPushSetting {
    pub bot_id: String,
    pub name: String,
    pub face: Face,
    pub bot_chat: bool,
    pub sessions: bool,
    /// Why the last switch change for this bot failed, if any.
    pub error: Option<String>,
}

/// View model for the Notifications settings sheet / section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct PushSettingsView {
    pub bots: Vec<BotPushSetting>,
    /// Why loading settings from the daemon failed, if any.
    pub error: Option<String>,
}

/// One desktop notification instruction from the core: show (or replace in place) or remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Notice {
    Show {
        conversation_id: String,
        bot_id: String,
        kind: crate::PushKind,
        /// e.g. "Alpha wants approval", "Alpha asks", or "Alpha" for a bot chat reply.
        title: String,
        /// Session title or "Bot chat" for prompts; null (or "N unread") for replies.
        subtitle: Option<String>,
        /// One line, at most 140 characters: what is asked or the start of the reply.
        text: String,
        count: u32,
        /// True when this notice should alert; false for a silent replacement.
        alert: bool,
        /// True when a notification for this conversation is already shown and this replaces it.
        replace: bool,
        at_ms: i64,
    },
    Remove {
        conversation_id: String,
    },
}
