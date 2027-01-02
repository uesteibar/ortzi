//! The sample content of `docs/mocks/r3/shared/data.js`. All of it is invented. In the mock it is
//! true at one moment, so here every time is counted back from the moment the core starts.

use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use super::{files, work};
use crate::chat_files::id_of;
use crate::picture::Picture;
use crate::project;
use crate::state::{Bot, Conv, Fallback, Model, Offer, OtherResult, Project, Question, World};
use crate::steps::{WORKING, Worked};
use crate::view::*;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

const DEFAULT_MODEL: &str = "Opus 5.6";

const BOTS: [(&str, &str, FaceShape, &str); 8] = [
    ("juno", "Juno", FaceShape::Squircle, "#1d1d1f"),
    ("orbit", "Orbit", FaceShape::Circle, "#7a5af5"),
    ("sentinel", "Sentinel", FaceShape::Cloud, "#9b9ba1"),
    ("civic", "Civic", FaceShape::Hexagon, "#16a36a"),
    ("ledger", "Ledger", FaceShape::Pill, "#f0483e"),
    ("mirren", "Mirren", FaceShape::Drop, "#2f8ef0"),
    ("vesta", "Vesta", FaceShape::Triangle, "#f5a524"),
    ("tinker", "Tinker", FaceShape::Circle, "#f2701d"),
];

/// The approval modes that are not the gateway's default of the others, `smart`.
const APPROVAL_MODES: [(&str, Approval); 2] =
    [("juno", Approval::Manual), ("ledger", Approval::Off)];

/// The bot whose face comes as paths, so that a shell can draw one without a gateway.
const DRAWN_BOT: &str = "tinker";

/// Its body and its two eyes: path data and fill.
const DRAWN_FACE: [(&str, &str); 3] = [
    (
        "M50 6C74 4 94 24 94 49C95 75 77 95 51 94C25 95 5 77 6 51C5 26 25 8 50 6Z",
        "#f2701d",
    ),
    ("M34 43a6 8 0 1 0 12 0a6 8 0 1 0 -12 0Z", "#ffffff"),
    ("M54 43a6 8 0 1 0 12 0a6 8 0 1 0 -12 0Z", "#ffffff"),
];

/// The bot with a picture, and its picture: a pale disc on a teal square.
const PICTURED_BOT: &str = "vesta";
/// A made-up photo, stored on its side: 48 by 32 pixels that stand 32 by 48.
pub(super) const TURNED: &[u8] = include_bytes!("turned.jpg");
/// The conversations whose messages have the two pictures.
const PHOTOGRAPHED: &str = "s_keys";
const PICTURED_SESSION: &str = "s_ortzi_stack";
/// The conversation in which the bot sends files and pictures of every sort.
const FILED: &str = "s_mer366";
/// The conversation with the bot's widgets and a page.
const SHAPED: &str = "s_ortzi_shape";
const PICTURE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABgAAAAYCAIAAABvFaqvAAAAQUlEQVR42mPgK5lAFcQwahBFBn34+R8NkWwQphEEjWMg1RRcZtHMIGJMwWrWqEEDaNDgS0fUzCLUzLSjJSRNDAIAyBGVxhZS8IIAAAAASUVORK5CYII=";

fn drawn(bot: &str) -> Vec<FacePath> {
    let paths = DRAWN_FACE.iter().filter(|_| bot == DRAWN_BOT);
    paths
        .map(|(d, fill)| FacePath {
            d: d.to_string(),
            fill: fill.to_string(),
        })
        .collect()
}

const PROJECTS: [(&str, &str, &str); 11] = [
    ("p_meridian", "orbit", "Meridian"),
    // No session is in it: a project shows also when it is empty.
    ("p_atlas", "orbit", "Atlas"),
    ("p_ortzi", "orbit", "Ortzi"),
    ("p_harbor", "orbit", "Harbor"),
    ("p_home", "juno", "Home"),
    ("p_paperwork", "juno", "Paperwork"),
    ("p_garden", "juno", "Garden"),
    ("p_recipes", "juno", "Recipes"),
    ("p_devbox", "sentinel", "Devbox"),
    ("p_homeserver", "sentinel", "Home server"),
    ("p_2026", "ledger", "2026"),
];

/// Bot, age of the last message, last reply (empty when the chat has its own transcript).
const BOT_CHATS: [(&str, i64, &str); 8] = [
    ("juno", 6 * MINUTE, ""),
    ("orbit", 12 * MINUTE, ""),
    ("sentinel", 0, ""),
    ("civic", 2 * DAY, "The summary is in the folder."),
    ("ledger", 3 * DAY, "Done."),
    ("mirren", 4 * DAY, "Merged. The preview is up."),
    ("vesta", 5 * DAY, "Noted for Monday."),
    ("tinker", 7 * DAY, "OK."),
];

/// The sessions that start pinned. The archived one shows in "Pinned" once it is restored.
const PINNED_SESSIONS: [&str; 3] = ["s_ortzi_shape", "s_trip", ARCHIVED_ID];
/// The archived session that has a transcript, to open and to restore.
const ARCHIVED_ID: &str = "s_mer90";

/// Id, bot, project (empty for none), title, age.
const SESSIONS: [(&str, &str, &str, &str, i64); 27] = [
    (
        "s_mer378",
        "orbit",
        "p_meridian",
        "MER-378 · Saved views: server",
        0,
    ),
    (
        "s_mer377",
        "orbit",
        "p_meridian",
        "MER-377 · Workspace switch opens the last page",
        4 * MINUTE,
    ),
    (
        "s_mer366",
        "orbit",
        "p_meridian",
        "MER-366 · Saved views: contract",
        2 * HOUR,
    ),
    (
        "s_mer357",
        "orbit",
        "p_meridian",
        "MER-357 · Due reminders",
        DAY,
    ),
    (
        "s_mer342",
        "orbit",
        "p_meridian",
        "MER-342 · Cloud plan",
        2 * DAY,
    ),
    ("s_ortzi_audit", "orbit", "p_ortzi", "Protocol audit", 0),
    (
        "s_ortzi_stack",
        "orbit",
        "p_ortzi",
        "UI stack research",
        25 * MINUTE,
    ),
    ("s_ortzi_shape", "orbit", "p_ortzi", "Shaping", HOUR),
    (
        "s_harbor_pub",
        "orbit",
        "p_harbor",
        "Publish the site",
        35 * MINUTE,
    ),
    ("s_harbor_bug", "orbit", "p_harbor", "Bug bash", 7 * DAY),
    ("s_cron", "orbit", "", "Quick question about cron", 3 * DAY),
    ("s_talk", "orbit", "", "Talk outline", 9 * DAY),
    ("s_gift", "juno", "p_home", "Gift ideas", 10 * MINUTE),
    ("s_trip", "juno", "p_home", "Weekend in Lisbon", 2 * DAY),
    // With the gift ideas these are six idle sessions of the last day: one more than an open bot
    // shows on the phone.
    (
        "s_paint",
        "juno",
        "p_home",
        "Paint for the hallway",
        3 * HOUR,
    ),
    ("s_keys", "juno", "p_home", "Spare keys", 14 * HOUR),
    ("s_trains", "juno", "", "Train times on Sunday", 2 * HOUR),
    (
        "s_insurance",
        "juno",
        "p_paperwork",
        "Insurance renewal",
        5 * HOUR,
    ),
    (
        "s_parking",
        "juno",
        "p_paperwork",
        "Parking permit",
        20 * HOUR,
    ),
    (
        "s_forms",
        "juno",
        "p_paperwork",
        "Forms for January",
        6 * DAY,
    ),
    (
        "s_docker",
        "sentinel",
        "p_devbox",
        "Rootless Docker migration",
        DAY,
    ),
    (
        "s_disk",
        "sentinel",
        "p_devbox",
        "Disk usage report",
        2 * DAY,
    ),
    (
        "s_backup",
        "sentinel",
        "p_homeserver",
        "Backup schedule",
        // Behind the five that the finder gives as recent.
        26 * MINUTE,
    ),
    ("s_q4", "ledger", "p_2026", "Q4 summary", 3 * DAY),
    // The last three are archived long ago: the finder shows them under "More". One of them is
    // here in full, the others are only found.
    (
        "",
        "orbit",
        "p_meridian",
        "MER-203 · Android activity screen",
        6 * DAY,
    ),
    (
        ARCHIVED_ID,
        "orbit",
        "p_meridian",
        "MER-90 · Push notifications",
        8 * DAY,
    ),
    ("", "orbit", "p_harbor", "Harbor redesign", 13 * DAY),
];

/// Titles of the older Meridian sessions, so that one project has many.
const OLDER: [&str; 18] = [
    "Board: one column per swipe",
    "Inbox: read all",
    "Daily view on My issues",
    "Pulse",
    "Native notifications",
    "Desktop app updater",
    "Android activity screen",
    "Epic archive",
    "Recurring issues",
    "Search reaches every page",
    "Member avatars",
    "Quiet hours",
    "Project icons",
    "Issue links",
    "Long-press menu on rows",
    "Comment replies",
    "Markdown checklists",
    "Due dates in REST",
];
const OLDER_COUNT: usize = 36;

/// The command of the process that ends soon: long, and of several lines.
const LONG_COMMAND: &str = r#"cargo test --workspace
  --locked --all-features
  --exclude orbit-desktop --exclude orbit-mobile
  -- --test-threads=4 --nocapture 2>&1
  | tee target/test-run.log
for suite in filters projects sessions; do
  grep -c "test result" "target/test-run.log" || echo "no result for $suite in this very long run of the whole workspace"
done
echo "finished"
printf '%s\n' "see target/test-run.log""#;

/// The conversation that has running tasks, and the one of them that ends soon.
pub(super) const TASKS_ID: &str = "s_mer378";
pub(super) const ENDING_TASK_ID: &str = "task_tests";

/// The conversation whose subagents run when the fixture starts, and end once it is open.
pub(super) const SUBAGENTS_ID: &str = "s_backup";
/// How each of them ends, in the order in which they do: id, state, what it found.
pub(super) const SUBAGENT_ENDS: [(&str, SubagentState, &str); 3] = [
    (
        "sa_restore",
        SubagentState::Finished,
        "I opened two files from each of the last **7 nights**. All of them are whole.\n\n\
         - The oldest night is `2026-12-24`.\n\
         - One file has a new name since: see [the list](https://example.com/restore).",
    ),
    (
        "sa_logs",
        SubagentState::Failed,
        "The AI provider did not answer (HTTP 529)\n\n\
         Until then it had read 4 of 7 logs. The longest run took 51 minutes.",
    ),
    (
        "sa_space",
        SubagentState::Finished,
        "The disk holds **34 more nights** at the present size.\n\n\
         ```sh\ndu --summarize --human-readable /backup/nightly\n```",
    ),
];
/// What the bot makes of it.
pub(super) const SUBAGENTS_ANSWER: &str = "**You can move the job to 02:00.** The backups open, \
    and there is room for a month. I read the last three logs myself: no run took longer than \
    an hour.";

fn subagent(id: &str, task: &str, started_ms: i64) -> Subagent {
    Subagent {
        id: id.to_string(),
        goal: task.lines().next().unwrap_or_default().to_string(),
        task: task.to_string(),
        state: SubagentState::Running,
        started_ms,
        ended_ms: None,
        found: None,
        parts: Vec::new(),
    }
}

fn over(
    mut subagent: Subagent,
    state: SubagentState,
    seconds: Option<i64>,
    found: &str,
) -> Subagent {
    subagent.state = state;
    subagent.ended_ms = seconds.map(|seconds| subagent.started_ms + seconds * 1000);
    subagent.found = (!found.is_empty()).then(|| found.to_string());
    subagent
}

/// The subagents of the sample world: conversation, minutes before the start, those of one place.
fn delegated(now_ms: i64) -> Vec<(&'static str, i64, Vec<Subagent>)> {
    let at = |minutes: i64| now_ms - minutes * MINUTE;
    vec![
        (
            SUBAGENTS_ID,
            1,
            vec![
                subagent(
                    "sa_restore",
                    "Check that the last backups can be restored\nOpen two files from each of \
                     the last seven nights, and report every one that is not whole.",
                    at(1),
                ),
                subagent(
                    "sa_logs",
                    "Read how long each run of the backup job took and what ran beside it on the \
                     server\nThe logs are in /var/log/backup. Report the longest run.",
                    at(1),
                ),
                subagent(
                    "sa_space",
                    "Work out the free space\nHow many more nights does the disk hold?",
                    at(1),
                ),
            ],
        ),
        (
            "s_mer357",
            1_470,
            vec![
                over(
                    subagent(
                        "sa_zones",
                        "Check the reminders across time zones",
                        at(1_470),
                    ),
                    SubagentState::Finished,
                    Some(125),
                    "A reminder goes out at 09:00 of the person that it is for, also when the \
                     clocks change.",
                ),
                over(
                    subagent(
                        "sa_clients",
                        "Read how the old clients show a due date",
                        at(1_470),
                    ),
                    SubagentState::Stopped,
                    Some(52),
                    "",
                ),
                over(
                    subagent(
                        "sa_count",
                        "Count the issues that have a due date",
                        at(1_470),
                    ),
                    SubagentState::Ended,
                    None,
                    "",
                ),
            ],
        ),
        (
            "s_keys",
            845,
            vec![over(
                subagent(
                    "sa_locksmith",
                    "Find a locksmith who copies security keys\nWithin a walk from home, open \
                     on Saturday.",
                    at(845),
                ),
                SubagentState::Finished,
                Some(74),
                "Two do it, and both want to see the card of the key.\n\n\
                 1. **Corner Keys**, open until 14:00.\n\
                 2. The stand at the market hall.",
            )],
        ),
    ]
}

/// One session is long, to try the speed of a shell. It is old, so it stays out of the way.
pub(super) const LONG_ID: &str = "s_long";
const LONG_BOT: &str = "sentinel";
const LONG_TITLE: &str = "Home server migration log";
const LONG_AGE: i64 = 40 * DAY;
const LONG_ITEMS: usize = 2_000;
/// His messages and the replies of the long session take turns through these.
const LONG_ASKED: [&str; 4] = [
    "What is next on the list?",
    "Move the photo library now.",
    "Did the checksums match?",
    "Write down what changed.",
];
const LONG_ANSWERED: [&str; 4] = [
    "Next is the backup job.",
    "The library is moved. I checked a sample of the files and they open.\n\n- Albums are as before.\n- The old copy stays until you say otherwise.",
    "They match. The log has one line per file:\n\n```sh\nsha256sum --check library.sums\n```",
    "Noted in the migration page: the new paths, the job that runs each night, and how to go back if something is wrong. Nothing else on the server depends on the old paths, and the next restart will prove it.",
];

/// What was said once in it, far above the messages that it opens with, for a search to find: his
/// words, and long before them a reply that is taller than a window.
const LONG_ASKED_ONCE: (usize, &str) =
    (1_700, "Keep the heron camera on the old disk until spring.");
const LONG_ANSWERED_ONCE: usize = 1_201;
const LONG_LIST: usize = 60;

fn answered_once() -> String {
    let camera = |n: usize| match n {
        45 => "- Camera 45 watches the **heron** at the pond.\n".to_string(),
        n => format!("- Camera {n} is on the new disk.\n"),
    };
    let list: String = (1..=LONG_LIST).map(camera).collect();
    format!("These are the cameras:\n\n{list}")
}

fn long_session(now_ms: i64) -> Conv {
    let updated_ms = now_ms - LONG_AGE;
    let mut long = conv(
        LONG_ID,
        LONG_BOT,
        ConversationKind::Session,
        LONG_TITLE,
        updated_ms,
    );
    long.items = (0..LONG_ITEMS)
        .map(|n| {
            // A message of his, then its reply.
            let turn = n / 2;
            Item {
                id: format!("i_long_{n}"),
                time_ms: updated_ms - (LONG_ITEMS - 1 - n) as i64 * MINUTE,
                body: if n == LONG_ASKED_ONCE.0 {
                    user(LONG_ASKED_ONCE.1)
                } else if n == LONG_ANSWERED_ONCE {
                    reply(&answered_once())
                } else if n % 2 == 0 {
                    user(LONG_ASKED[turn % LONG_ASKED.len()])
                } else {
                    reply(LONG_ANSWERED[turn % LONG_ANSWERED.len()])
                },
            }
        })
        .collect();
    long
}

/// Provider and model names. OpenRouter is a route with many models. The last provider is one of
/// his own, which has no mark.
const MODELS: [(&str, &[&str]); 4] = [
    (
        "Anthropic",
        &[
            "Fable 5.2",
            "Opus 5.6",
            "Opus 5.5",
            "Sonnet 5.6",
            "Haiku 5.5",
        ],
    ),
    (
        "OpenAI",
        &["GPT-6.2 Sol", "GPT-6.2 Luna", "GPT-5.6 Sol", "GPT-5.6 Tera"],
    ),
    (
        "OpenRouter",
        &[
            "Grok 4.6",
            "Grok Build 4.6",
            "Gemini 3.5 Pro",
            "Gemini 3.5 Flash",
            "Gemma 4 27B",
            "GLM 5.3",
            "GLM 5.3 Air",
            "Kimi K3",
            "Kimi K3 Turbo",
            "Qwen 4 Coder",
            "Qwen 4 Max",
            "Qwen 4 32B",
            "DeepSeek V4",
            "DeepSeek R3",
            "Llama 5 405B",
            "Llama 5 70B",
            "Llama 5 8B",
            "Mistral Large 3",
            "Mistral Medium 4",
            "Codestral 3",
            "Command R7",
            "Command A2",
            "Nova Pro 2",
            "Nova Lite 2",
            "Hermes 5 405B",
            "Hermes 5 70B",
            "Phi 5",
            "Granite 4",
            "Jamba 2",
            "Step 4",
            "MiniMax M3",
            "Ernie 5",
        ],
    ),
    ("Homelab", &["Homelab 70B"]),
];
/// The other models of the list offer every level.
const SOME_LEVELS: [&str; 5] = [
    "Haiku 5.5",
    "GPT-5.6 Sol",
    "Grok 4.6",
    "Gemini 3.5 Flash",
    "DeepSeek R3",
];
const TWO_LEVELS: [&str; 1] = ["GPT-5.6 Tera"];
const NO_LEVELS: [&str; 6] = [
    "Gemma 4 27B",
    "Llama 5 8B",
    "Codestral 3",
    "Nova Lite 2",
    "Phi 5",
    "Granite 4",
];
/// What he used lately, which makes the list that he keeps until he edits it.
const USED_MODELS: [&str; 5] = [
    DEFAULT_MODEL,
    "Fable 5.2",
    "GPT-6.2 Sol",
    "GPT-5.6 Tera",
    "Gemma 4 27B",
];
/// The one that starts with an effort of its own.
const REMEMBERED: (&str, Effort) = ("Fable 5.2", Effort::Xhigh);
/// The bot that offers fewer models than the others, and from which providers it offers them.
const NARROW_BOT: (&str, [&str; 2]) = ("sentinel", ["anthropic", "openai"]);

/// The one that is refused, so that a shell can show how that looks, and the reason given.
const REFUSED: (&str, &str) = ("Nova Lite 2", "model_unavailable");

pub(super) fn refusal(id: &str) -> Option<&'static str> {
    (id == model_id(REFUSED.0)).then_some(REFUSED.1)
}

/// The session where the gateway asks before it takes a model, what was picked and the question.
const ASKING: (&str, &str, &str) = (
    "s_docker",
    "GPT-6.2 Sol",
    "GPT-6.2 Sol costs more than most models.\nUse it only if you mean to.",
);
/// The session whose last turn fell back, the model that it holds and the line that says so.
const FALLEN: (&str, &str, &str) = (
    "s_disk",
    "GPT-6.2 Sol",
    "GPT-6.2 Sol could not respond (authentication failed). Opus 5.6 answered.",
);

/// What each bot offers: all the models, except for one.
fn bot_offers() -> HashMap<String, Vec<Offer>> {
    let offers = |narrow: bool| {
        let groups = MODELS
            .iter()
            .filter(|(provider, _)| !narrow || NARROW_BOT.1.contains(&slug(provider).as_str()));
        groups
            .flat_map(|(_, names)| names.iter())
            .map(|name| Offer {
                model_id: model_id(name),
                shown: true,
            })
            .collect()
    };
    let bots = BOTS.iter().map(|bot| bot.0);
    bots.map(|bot| (bot.to_string(), offers(bot == NARROW_BOT.0)))
        .collect()
}

fn slug(text: &str) -> String {
    text.to_lowercase()
        .replace(['(', ')'], "")
        .replace(' ', "-")
}

fn model_id(name: &str) -> String {
    let provider = MODELS
        .iter()
        .find(|(_, names)| names.contains(&name))
        .map_or("", |(provider, _)| provider);
    format!("{}/{}", slug(provider), slug(name))
}

fn efforts(name: &str) -> Vec<Effort> {
    if NO_LEVELS.contains(&name) {
        Vec::new()
    } else if TWO_LEVELS.contains(&name) {
        vec![Effort::Low, Effort::High]
    } else if SOME_LEVELS.contains(&name) {
        vec![Effort::Low, Effort::Medium, Effort::High]
    } else {
        Effort::ALL.to_vec()
    }
}

fn conv(id: &str, bot: &str, kind: ConversationKind, title: &str, updated_ms: i64) -> Conv {
    Conv {
        id: id.to_string(),
        bot_id: bot.to_string(),
        kind,
        project_id: None,
        title: title.to_string(),
        updated_ms,
        items: Vec::new(),
        status: None,
        queue: Queue::default(),
        request: None,
        model_id: model_id(DEFAULT_MODEL),
        provider: None,
        effort: match kind {
            ConversationKind::BotChat => Effort::Medium,
            ConversationKind::Session => Effort::High,
        },
        unread: false,
        archived: false,
        pinned: match kind {
            ConversationKind::BotChat => None,
            ConversationKind::Session => Some(false),
        },
        unread_before_archive: false,
        created: 0,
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
    }
}

fn user(text: &str) -> ItemBody {
    user_with_files(text, Vec::new())
}

fn user_with_files(text: &str, files: Vec<FileRef>) -> ItemBody {
    ItemBody::User {
        text: text.to_string(),
        steer: false,
        voice_seconds: None,
        files,
        not_sent: None,
    }
}

/// The content of `PICTURE`.
pub(super) fn sample_picture() -> Arc<Picture> {
    let (_, data) = PICTURE.split_once(',').expect("a data URL");
    made(STANDARD.decode(data).expect("base64"))
}

fn made(content: Vec<u8>) -> Arc<Picture> {
    Picture::read(content).expect("a picture that says its size")
}

/// A message of his with a photo that was taken on its side.
fn turned_photo() -> FileRef {
    let picture = made(TURNED.to_vec());
    FileRef {
        id: id_of(files::KEY_CARD),
        opens: true,
        gone: None,
        name: "key_card.jpg".to_string(),
        mime_type: "image/jpeg".to_string(),
        kind: FileKind::Image,
        size_bytes: Some(picture.bytes.len() as u64),
        image: Some(picture.image_ref()),
    }
}

/// What he saw on the board.
fn screenshot() -> FileRef {
    FileRef {
        id: id_of(files::SCREENSHOT),
        opens: true,
        gone: None,
        name: "Screenshot 09.41.png".to_string(),
        mime_type: "image/png".to_string(),
        kind: FileKind::Image,
        size_bytes: None,
        image: None,
    }
}

/// One picture and one file.
fn sample_files() -> Vec<FileRef> {
    vec![
        FileRef {
            id: id_of(files::LAYOUT),
            opens: true,
            gone: None,
            name: "layout.png".to_string(),
            mime_type: "image/png".to_string(),
            kind: FileKind::Image,
            size_bytes: Some(1_204),
            image: Some(sample_picture().image_ref()),
        },
        FileRef {
            id: id_of(files::REQUIREMENTS),
            opens: true,
            gone: None,
            name: "requirements.md".to_string(),
            mime_type: "text/markdown".to_string(),
            kind: FileKind::File,
            size_bytes: Some(3_460),
            image: None,
        },
    ]
}

fn steer(text: &str) -> ItemBody {
    ItemBody::User {
        text: text.to_string(),
        steer: true,
        voice_seconds: None,
        files: Vec::new(),
        not_sent: None,
    }
}

fn reply(markdown: &str) -> ItemBody {
    ItemBody::Reply {
        markdown: markdown.to_string(),
        parts: Vec::new(),
        streaming: false,
        to: None,
    }
}

/// A page of HTML that the bot opened.
fn page(label: &str, path: &str) -> ItemBody {
    let name = crate::files::shown_name(path);
    let file = FileRef {
        id: crate::chat_files::id_of(path),
        mime_type: "text/html".to_string(),
        kind: FileKind::File,
        size_bytes: None,
        image: None,
        opens: true,
        gone: None,
        name,
    };
    ItemBody::Page {
        page: Page {
            label: label.to_string(),
            kind: PageKind::Html { file },
        },
    }
}

/// A message that another bot sent.
fn peer(from: &str, markdown: &str) -> ItemBody {
    ItemBody::Peer {
        from: from.to_string(),
        markdown: markdown.to_string(),
        parts: Vec::new(),
    }
}

/// The reply that answers that message.
fn answer(to: &str, markdown: &str) -> ItemBody {
    ItemBody::Reply {
        markdown: markdown.to_string(),
        parts: Vec::new(),
        streaming: false,
        to: Some(to.to_string()),
    }
}

/// A session that runs over several days, with what a reply can hold: a wide table, lists, a
/// quote, links and a code line that does not fit.
const HARBOR_OFFERS: &str = "## Three offers

All three take a static site. Prices are per month.

| Offer | Builds | Traffic | What is included | Price |
|---|:--:|--:|---|--:|
| **Quay** | on push | 100 GB | A preview for each branch, logs for seven days and a [**price list**](https://example.com/quay/prices) | 0 € |
| Lighthouse | on push | 1 TB | A preview for each branch, form handling and a password on previews | 19 € |
| Breakwater | by hand | unlimited | Only files: you bring your own build and `certificates` | ~~9 €~~ 7 € |

I would take **Quay**. The long version is in [the comparison](https://example.com/compare_(static)).";

const HARBOR_STEPS: &str = "### Publishing

1. Merge to `main`.
2. Wait for the preview:
   - the build turns green,
   - the preview opens.
3. Promote it.

> A promote can be taken back for thirty days.

---

The full guide is **[here](https://example.org/guide)**.";

const HARBOR_COMMAND: &str = "Published. To run it again:

```sh
harbor publish --site harbor-web --from main --to production --cache-control 'public, max-age=31536000' --wait --timeout 10m
```

It waits until the new version answers.";

const HARBOR_DOMAIN: &str = "The domain renews in January. This is the check that I run:

```sh
dig +short example.org
```";

/// Conversation, minutes before the start, item.
fn transcripts() -> Vec<(&'static str, i64, ItemBody)> {
    vec![
        ("c_orbit", 31, peer("Juno", "The car inspection is on the 12th. Can the Ortzi review move to the afternoon?")),
        ("c_orbit", 30, answer("Juno", "Yes. I moved it to 15:00.")),
        ("c_orbit", 20, user("How is the Ortzi research going?")),
        ("c_orbit", 20, reply("Two of four reports are in. The protocol audit and the stack research still run in their own sessions under Ortzi.")),
        ("c_orbit", 19, user("Tell me here when all four are in.")),
        ("c_orbit", 12, reply("Both research reports are in. Every item works without a plugin, except push.\n\n- Push needs a small relay next to the gateway.\n- The steer bug is on the client side, so a new app can fix it.\n- The gateway here is six releases behind upstream.\n\nThe reports are in `docs/research/`.")),
        ("s_mer378", 28, user("Take MER-378. It is the server part of saved views: REST, MCP and events.")),
        ("s_mer378", 27, reply("Plan, in three steps:\n\n- Views become a thing a project owns: create, change, reorder, delete, restore.\n- They appear in the snapshot and in the feeds.\n- `list_issues` accepts a view.\n\nEach step has its own tests. I stop before the pull request.")),
        ("s_mer378", 12, user("Go.")),
        ("s_mer378", 6, reply("Views are a project's own thing now. Create, change, reorder, delete and restore work over REST, with tests.\n\nNext I change `list_issues` so that it takes a view id and drops the old filter parameters.")),
        ("s_mer378", 5, steer("Keep the old filter parameters working for one release.")),
        ("s_mer378", 1, ItemBody::Reply {
            markdown: "Understood. The old parameters stay and map to an unsaved view, so both paths run the same query.\n\n```http\nGET /api/issues?view=v_41\nGET /api/issues?status=todo&assignee=me   # still answers, same rows\n```\n\nI added a test that compares the rows of both paths.".to_string(),
            parts: Vec::new(),
            streaming: true,
            to: None,
        }),
        ("s_harbor_bug", 10_082, user("The order of saved views is wrong after a reorder. Fix it and run all the tests.")),
        ("s_harbor_bug", 10_082, reply("I look at what changed there last, then I run its tests.")),
        ("s_harbor_bug", 10_082, reply("The test fails for the same reason: the reorder route skips the first place. I fix that.")),
        ("s_harbor_bug", 10_080, reply(work::AFTER)),
        ("s_mer377", 10, user("Rebase MER-377 on main and push it, the branch is behind.")),
        ("s_mer377", 4, reply("The branch is rebased on main with no conflicts. All checks pass on the rebased commits.\n\nThe remote still has the old commits, so the push must replace them.")),
        ("c_juno", 9, user("Book the car inspection for me, any morning in the next two weeks.")),
        ("c_juno", 6, reply("The station has two morning slots in that range.")),
        ("c_sentinel", 3, user("Check last night's backup of the home server.")),
        // A turn in which the bot said nothing.
        ("s_cron", 4_321, user("Note that the cleanup runs on Sundays now. No need to answer.")),
        ("s_cron", 4_320, ItemBody::Receipt { text: STAYED_SILENT.to_string() }),
        (ARCHIVED_ID, 11_550, user("Can a push have a sound of its own? I like the call of a heron.")),
        (ARCHIVED_ID, 11_540, reply("Yes, any short file.")),
        (ARCHIVED_ID, 11_530, user("Send a push when a session waits for an answer.")),
        (ARCHIVED_ID, 11_520, reply("It works behind a setting: a waiting session sends one push, and the answer clears it. The relay keeps no message text.")),
        // The turn that another model took.
        ("s_disk", 2_895, user("What fills the data disk?")),
        ("s_disk", 2_893, reply("Old container images, mostly. The photo library comes next.")),
        (SUBAGENTS_ID, 2, user("Before I move the backup to 02:00: check the last backups, the run times and the free space.")),
        (SUBAGENTS_ID, 1, reply("Three separate checks, so I hand each one to a subagent.")),
        (SUBAGENTS_ID, 1, reply("They run in the background. I put the results together when they are back. Go on here meanwhile.")),
        ("s_mer357", 1_475, user("Are the due reminders ready to merge?")),
        ("s_mer357", 1_471, reply("I have three things checked first.")),
        ("s_mer357", 1_440, reply("The time zones are right. I stopped the reading of the old clients: they show no due dates.")),
        (FILED, 190, user("Clean up the old exports of the orders board. Keep the two newest.")),
        (FILED, 188, reply(files::CLEANED)),
        (FILED, 130, user_with_files("The board is slow every Monday. Find out why, and give me a chart and something I can send to the team.", vec![screenshot()])),
        (FILED, 127, reply(files::SLOW_MONDAYS)),
        (FILED, 124, user("Good. Show me the fix, on the phone too.")),
        (FILED, 120, reply(files::FIXED)),
        (FILED, 60, user("Record a short run of the new board, and read the summary out.")),
        (FILED, 56, reply(files::RECORDED)),
        (SHAPED, 64, user("How did the runs go this week? Send me the numbers and a mockup of the dashboard.")),
        (SHAPED, 62, reply(files::RUNS)),
        (SHAPED, 62, page("Dashboard mockup", files::MOCKUP)),
        (SHAPED, 61, reply(files::CHARTED)),
        (FILED, 12, user("Why is the retry job so noisy?")),
        (FILED, 10, reply(files::RETRIES)),
        (PHOTOGRAPHED, 850, user_with_files("Who copies security keys around here?", vec![turned_photo()])),
        ("s_keys", 840, reply("Corner Keys does, on Saturday until 14:00. Bring the card of the key.")),
        ("s_harbor_pub", 20_190, user("Where does the Harbor site build?")),
        ("s_harbor_pub", 20_180, reply("On every push to `main`. The preview takes about two minutes.")),
        ("s_harbor_pub", 5_780, user("Compare three hosting offers for the site.")),
        ("s_harbor_pub", 5_770, reply(HARBOR_OFFERS)),
        ("s_harbor_pub", 1_460, user("Write down how to publish, step by step.")),
        ("s_harbor_pub", 1_450, reply(HARBOR_STEPS)),
        ("s_harbor_pub", 45, peer("Juno", HARBOR_DOMAIN)),
        ("s_harbor_pub", 40, user("Publish it, and give me the command so that I can run it again.")),
        ("s_harbor_pub", 35, reply(HARBOR_COMMAND)),
        ("s_ortzi_audit", 4, user("Audit the gateway protocol against the wishlist. Sources only, no changes.")),
        (PICTURED_SESSION, 50, user_with_files("Which UI stack fits a Rust core on desktop and Android?", sample_files())),
        ("s_ortzi_stack", 25, reply("Pure-Rust UI is not ready on Android for a text-heavy chat. Use native Compose there.\n\nOn desktop the report ranks two options: a native Rust UI, or a web UI in a Tauri shell. The second is the one you already ship.")),
    ]
}

/// The reply that the bot went on with after a while: the conversation whose last item is its
/// first message, then each later message with its minutes before the start.
const WENT_ON: (&str, [(i64, &str); 2]) = (
    "s_disk",
    [
        (2_887, "Removing the unused images gives back 38 GB."),
        (
            2_880,
            "The photo library holds 212 GB, with nothing twice in it.",
        ),
    ],
);

pub(super) fn world(now_ms: i64) -> World {
    let bots = BOTS
        .iter()
        .map(|(id, name, shape, color)| {
            let mut bot = Bot {
                id: id.to_string(),
                name: name.to_string(),
                face: Face {
                    shape: *shape,
                    color: color.to_string(),
                    paths: drawn(id),
                    image: None,
                },
                picture: None,
                chat_id: format!("c_{id}"),
            };
            bot.show((*id == PICTURED_BOT).then(sample_picture));
            bot
        })
        .collect();
    let projects: Vec<Project> = PROJECTS
        .iter()
        .map(|(id, bot, name)| Project {
            id: id.to_string(),
            bot_id: bot.to_string(),
            name: name.to_string(),
        })
        .collect();

    let mut convs = Vec::new();
    let mut other_results = Vec::new();
    for (bot, age, last_reply) in BOT_CHATS {
        let mut chat = conv(
            &format!("c_{bot}"),
            bot,
            ConversationKind::BotChat,
            "Bot chat",
            now_ms - age,
        );
        if !last_reply.is_empty() {
            chat.items.push(Item {
                id: format!("i_{bot}"),
                time_ms: now_ms - age,
                body: reply(last_reply),
            });
        }
        convs.push(chat);
    }
    for (id, bot, project, title, age) in SESSIONS {
        if id.is_empty() {
            let bot_name = BOTS.iter().find(|b| b.0 == bot).map_or("", |b| b.1);
            let project_name = PROJECTS.iter().find(|p| p.0 == project).map_or("", |p| p.2);
            other_results.push(OtherResult {
                bot_id: bot.to_string(),
                title: title.to_string(),
                path: format!("{bot_name} › {project_name}"),
                time_ms: now_ms - age,
                reason: "Archived".to_string(),
            });
            continue;
        }
        let mut session = conv(id, bot, ConversationKind::Session, title, now_ms - age);
        session.project_id = (!project.is_empty()).then(|| project.to_string());
        session.archived = id == ARCHIVED_ID;
        if PINNED_SESSIONS.contains(&id) {
            session.pinned = Some(true);
        }
        convs.push(session);
    }
    for (bot, title, age) in [
        ("orbit", "Saved searches idea", 26 * DAY),
        ("juno", "Fonts for the talk", 30 * DAY),
    ] {
        other_results.push(OtherResult {
            bot_id: bot.to_string(),
            title: title.to_string(),
            path: BOTS
                .iter()
                .find(|b| b.0 == bot)
                .map_or("", |b| b.1)
                .to_string(),
            time_ms: now_ms - age,
            reason: "Chat".to_string(),
        });
    }

    let mut number = 341;
    for i in 0..OLDER_COUNT {
        // Three a day, from 20 December back. The mock's "today" is the 28th.
        let age = (8 + (i / 3) as i64) * DAY + (i % 3) as i64 * MINUTE;
        let mut session = conv(
            &format!("s_mer{number}"),
            "orbit",
            ConversationKind::Session,
            &format!("MER-{number} · {}", OLDER[i % OLDER.len()]),
            now_ms - age,
        );
        session.project_id = Some("p_meridian".to_string());
        convs.push(session);
        number -= if i % 3 == 0 { 3 } else { 2 };
    }
    convs.push(long_session(now_ms));

    let mut world = World {
        connection: Connection {
            state: ConnectionState::Online,
            message: None,
            retry: None,
        },
        partial_roster: false,
        bots,
        pinned: Vec::new(),
        projects,
        held: Default::default(),
        convs,
        models: MODELS
            .iter()
            .flat_map(|(provider, names)| {
                names.iter().map(|name| Model {
                    id: model_id(name),
                    name: name.to_string(),
                    provider: provider.to_string(),
                    group: slug(provider),
                    spellings: Vec::new(),
                    efforts: efforts(name),
                    price: None,
                })
            })
            .collect(),
        bot_offers: bot_offers(),
        prefs: ModelPrefs {
            kept: None,
            efforts: HashMap::from([(model_id(REMEMBERED.0), REMEMBERED.1)]),
        },
        used_model_ids: USED_MODELS.iter().map(|n| model_id(n)).collect(),
        listed_in_use: None,
        folded: Default::default(),
        refused: HashMap::new(),
        questions: HashMap::from([(
            ASKING.0.to_string(),
            Question {
                model_id: model_id(ASKING.1),
                provider: None,
                effort: None,
                text: ASKING.2.to_string(),
                // Nothing here asks for a token.
                payload: serde_json::Value::Null,
                dropped: false,
            },
        )]),
        fallbacks: HashMap::from([(
            FALLEN.0.to_string(),
            Fallback {
                held_id: model_id(FALLEN.1),
                line: FALLEN.2.to_string(),
                unsure: false,
            },
        )]),
        default_model_id: model_id(DEFAULT_MODEL),
        bot_model_ids: Default::default(),
        recent_places: [
            ("orbit", Some("p_meridian")),
            ("orbit", Some("p_ortzi")),
            ("juno", None),
        ]
        .map(|(bot, project)| PlaceRef {
            bot_id: bot.to_string(),
            project_id: project.map(str::to_string),
        })
        .to_vec(),
        other_results,
        came: Vec::new(),
        next_id: 0,
        models_listed: 0,
        catalogs: Default::default(),
        approval_modes: Default::default(),
        unasked: Default::default(),
        quotas: super::plans::quotas(BOTS.iter().map(|bot| bot.0), now_ms),
        said: Default::default(),
    };
    for (id, ..) in BOTS {
        let set = APPROVAL_MODES.iter().find(|(bot, _)| *bot == id);
        let mode = set.map_or(Approval::Smart, |(_, mode)| *mode);
        world.approval_modes.insert(id.to_string(), mode);
    }
    world.unasked = world.convs.iter().map(|c| (c.id.clone(), false)).collect();

    for (id, minutes, body) in transcripts() {
        let item_id = world.mint("i");
        let conv = world.conv_mut(id).expect("a seeded conversation");
        conv.items.push(Item {
            id: item_id,
            time_ms: now_ms - minutes * MINUTE,
            body,
        });
    }
    for (id, minutes, subagents) in delegated(now_ms) {
        let conv = world.conv_mut(id).expect("a seeded conversation");
        let running = subagents
            .iter()
            .filter(|s| s.state == SubagentState::Running);
        conv.tasks = running
            .map(|s| Task {
                id: s.id.clone(),
                kind: TaskKind::Subagent,
                title: s.goal.clone(),
                detail: s.task.clone(),
                detail_cut: false,
                started_ms: s.started_ms,
                can_stop: true,
            })
            .collect();
        conv.subagents_run = !conv.tasks.is_empty();
        // Above the last message.
        let item = Item {
            id: format!("d_{id}"),
            time_ms: now_ms - minutes * MINUTE,
            body: project::subagents(subagents),
        };
        conv.items.insert(conv.items.len() - 1, item);
    }
    let (id, went_on) = WENT_ON;
    let conv = world.conv_mut(id).expect("a seeded conversation");
    let first = conv.items.last().map_or_else(String::new, |i| i.id.clone());
    for (number, (minutes, text)) in (1..).zip(went_on) {
        conv.items.push(Item {
            id: format!("{first}#{number}"),
            time_ms: now_ms - minutes * MINUTE,
            body: reply(text),
        });
    }
    for (id, started, played) in work::RUNNING {
        let conv = world.conv_mut(id).expect("a seeded conversation");
        let began_ms = now_ms - started * 1000;
        conv.set_status(began_ms, WORKING);
        if let Some(status) = &mut conv.status {
            status.steps = work::steps(id, began_ms, played);
        }
    }
    let (id, took, played) = work::WORKED;
    let conv = world.conv_mut(id).expect("a seeded conversation");
    let began_ms = conv.updated_ms - took * 1000;
    let worked = Worked {
        steps: work::steps(id, began_ms, played),
        took_ms: Some(took * 1000),
        whole: true,
        replied: true,
    };
    worked.put(&mut conv.items, 0);

    for (id, unread) in [("c_orbit", true), ("s_ortzi_stack", true)] {
        world.conv_mut(id).expect("a seeded conversation").unread = unread;
    }
    let queued_id = world.mint("q");
    let running = world.conv_mut(TASKS_ID).expect("a seeded conversation");
    running.queue.messages.push(QueuedMessage {
        id: queued_id,
        text: "When it is green, open the pull request.".to_string(),
    });
    running.tasks = vec![
        Task {
            id: ENDING_TASK_ID.to_string(),
            kind: TaskKind::Process,
            title: "cargo test --workspace".to_string(),
            detail: LONG_COMMAND.to_string(),
            detail_cut: false,
            started_ms: now_ms - 3 * MINUTE,
            can_stop: false,
        },
        // The one that does not end by itself can be stopped, so there is time to try it.
        Task {
            id: "task_review".to_string(),
            kind: TaskKind::Subagent,
            title: "Check the migration against the old filters".to_string(),
            detail: "Check the migration against the old filters\nReport every filter that \
                     matches other rows than before."
                .to_string(),
            detail_cut: false,
            started_ms: now_ms - MINUTE,
            can_stop: true,
        },
    ];

    world
        .conv_mut("s_mer377")
        .expect("a seeded conversation")
        .request = Some(Request::Approval {
        id: "r_mer377".to_string(),
        title: "Orbit wants to run a command".to_string(),
        command: work::PUSH.to_string(),
        reason: "The branch is rebased. The remote still has the old commits.".to_string(),
        choices: vec![
            ApprovalDecision::Deny,
            ApprovalDecision::AllowSession,
            ApprovalDecision::AllowOnce,
        ],
        since_ms: now_ms - 4 * MINUTE,
    });
    world
        .conv_mut("c_juno")
        .expect("a seeded conversation")
        .request = Some(Request::Question {
        id: "r_juno".to_string(),
        title: "Which slot do I book for the car inspection?".to_string(),
        choices: vec![
            "Thu 31 Dec, 10:30".to_string(),
            "Fri 8 Jan, 12:00".to_string(),
        ],
        multi_select: false,
        step: None,
        since_ms: now_ms - 6 * MINUTE,
    });

    world
}
