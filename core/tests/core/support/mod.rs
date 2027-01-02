//! A core on a manual clock, and a listener that records what the core pushes.

#![allow(dead_code)]

pub mod fake_gateway;
pub mod recording;
pub mod scene;

use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ortzi_core::*;

#[derive(Default)]
pub struct Recorder {
    pushes: Mutex<Vec<Push>>,
}

impl Recorder {
    pub fn pushes_snapshot(&self) -> Vec<Push> {
        self.pushes.lock().unwrap().clone()
    }
}

impl CoreListener for Recorder {
    fn roster_changed(&self, roster: Roster) {
        self.pushes.lock().unwrap().push(Push::Roster(roster));
    }
    fn conversation_opened(&self, conversation: Conversation) {
        self.pushes
            .lock()
            .unwrap()
            .push(Push::Conversation(conversation));
    }
    fn conversation_changed(&self, patch: ConversationPatch) {
        self.pushes.lock().unwrap().push(Push::Patch(patch));
    }
    fn model_prefs_changed(&self, prefs: ModelPrefs) {
        let mut pushes = self.pushes.lock().unwrap();
        pushes.push(Push::ModelPrefsChanged(prefs));
    }
    fn messages_found(&self, found: FoundMessages) {
        self.pushes.lock().unwrap().push(Push::MessagesFound(found));
    }
    fn notice_changed(&self, notice: Notice) {
        self.pushes.lock().unwrap().push(Push::Notice(notice));
    }
}

pub struct Harness {
    pub core: Arc<OrtziCore>,
    pub clock: Arc<ManualClock>,
    pub recorder: Arc<Recorder>,
}

/// 2026-12-28T23:40:00+01:00, the moment at which the mock's sample data is true.
pub const NOW: i64 = 1_798_497_600_000;

pub fn harness() -> Harness {
    let clock = Arc::new(ManualClock::new(NOW));
    let recorder = Arc::new(Recorder::default());
    let core = OrtziCore::with_manual_clock(recorder.clone(), clock.clone());
    Harness {
        core,
        clock,
        recorder,
    }
}

impl Harness {
    pub fn advance(&self, ms: i64) {
        self.clock.advance(ms);
        self.core.tick();
    }

    /// Long enough for every scripted turn, queued ones included.
    pub fn settle(&self) {
        self.advance(60_000);
    }

    pub fn open(&self, id: &str) -> Conversation {
        self.core.open_conversation(id.into()).unwrap();
        self.conversation(id)
    }

    pub fn conversation(&self, id: &str) -> Conversation {
        self.core.conversation(id.into()).unwrap()
    }

    pub fn roster(&self) -> Roster {
        self.core.roster()
    }

    pub fn bot(&self, id: &str) -> BotRow {
        self.roster().bots.into_iter().find(|b| b.id == id).unwrap()
    }

    pub fn session(&self, bot: &str, id: &str) -> Option<SessionRow> {
        self.bot(bot)
            .projects
            .into_iter()
            .flat_map(|p| p.sessions)
            .find(|s| s.conversation_id == id)
    }

    /// The opening snapshot of a conversation with every later patch applied to it.
    pub fn replay(&self, id: &str) -> (Conversation, usize) {
        let pushes = self.recorder.pushes.lock().unwrap();
        let mut replayed: Option<Conversation> = None;
        let mut applied = 0;
        for push in pushes.iter() {
            match push {
                Push::Conversation(c) if c.id == id => replayed = Some(c.clone()),
                Push::Patch(p) if p.conversation_id == id => {
                    let current = replayed.as_mut().expect("a patch before the snapshot");
                    assert!(current.apply(p), "gap at revision {}", p.revision);
                    applied += 1;
                }
                _ => {}
            }
        }
        (replayed.expect("never opened"), applied)
    }

    /// The replay once the listener has heard everything. Another thread can deliver a push a
    /// moment after the conversation shows its change.
    pub fn caught_up(&self, id: &str) -> Conversation {
        let deadline = Instant::now() + scene::PATIENCE;
        loop {
            let (replayed, now) = (self.replay(id).0, self.conversation(id));
            if replayed == now || Instant::now() >= deadline {
                assert_eq!(replayed, now, "the patches add up");
                return replayed;
            }
            sleep(Duration::from_millis(5));
        }
    }

    /// How often the conversation was pushed whole.
    pub fn snapshots(&self, id: &str) -> usize {
        self.recorder
            .pushes
            .lock()
            .unwrap()
            .iter()
            .filter(|p| matches!(p, Push::Conversation(c) if c.id == id))
            .count()
    }

    /// What the shell was last told to store of his models.
    pub fn stored_prefs(&self) -> Option<ModelPrefs> {
        let pushes = self.recorder.pushes.lock().unwrap();
        pushes.iter().rev().find_map(|p| match p {
            Push::ModelPrefsChanged(prefs) => Some(prefs.clone()),
            _ => None,
        })
    }

    /// Everything that was pushed of what was said, oldest first.
    pub fn said(&self) -> Vec<FoundMessages> {
        let pushes = self.recorder.pushes.lock().unwrap();
        let found = pushes.iter().filter_map(|p| match p {
            Push::MessagesFound(found) => Some(found.clone()),
            _ => None,
        });
        found.collect()
    }

    /// The content of a picture, as the data URL that a gateway serves it in.
    pub fn picture_url(&self, id: &str) -> String {
        let picture = self.core.picture(id.into()).expect("a held picture");
        let data = STANDARD.encode(&picture.bytes);
        format!("data:{};base64,{data}", picture.mime_type)
    }

    /// The picture of a bot's face, if it has one.
    pub fn face_picture(&self, bot: &str) -> Option<String> {
        let id = self.bot(bot).face.image?;
        Some(self.picture_url(&id))
    }

    /// The picture of a file of a message, if it is shown as one.
    pub fn file_picture(&self, file: &FileRef) -> Option<String> {
        Some(self.picture_url(&file.image.as_ref()?.id))
    }

    /// Everything that was pushed, in order.
    pub fn pushes(&self) -> Vec<Push> {
        self.recorder.pushes.lock().unwrap().clone()
    }

    /// Every desktop notification event that was pushed, in order.
    pub fn notices(&self) -> Vec<Notice> {
        self.recorder
            .pushes
            .lock()
            .unwrap()
            .iter()
            .filter_map(|p| match p {
                Push::Notice(notice) => Some(notice.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn roster_pushes(&self) -> usize {
        self.recorder
            .pushes
            .lock()
            .unwrap()
            .iter()
            .filter(|p| matches!(p, Push::Roster(_)))
            .count()
    }

    /// Every roster that was pushed, in order.
    pub fn rosters(&self) -> Vec<Roster> {
        let pushes = self.recorder.pushes.lock().unwrap();
        let rosters = pushes.iter().filter_map(|p| match p {
            Push::Roster(roster) => Some(roster.clone()),
            _ => None,
        });
        rosters.collect()
    }

    /// The last roster that was pushed. Unlike `roster`, it asks nothing of the core.
    pub fn pushed_roster(&self) -> Option<Roster> {
        let pushes = self.recorder.pushes.lock().unwrap();
        pushes.iter().rev().find_map(|p| match p {
            Push::Roster(roster) => Some(roster.clone()),
            _ => None,
        })
    }

    /// Every state of the connection that a roster push had.
    pub fn connections(&self) -> Vec<Connection> {
        let mut states: Vec<Connection> = self
            .recorder
            .pushes
            .lock()
            .unwrap()
            .iter()
            .filter_map(|p| match p {
                Push::Roster(roster) => roster.connection.clone(),
                _ => None,
            })
            .collect();
        states.dedup();
        states
    }

    pub fn patches(&self, id: &str) -> Vec<ConversationPatch> {
        self.recorder
            .pushes
            .lock()
            .unwrap()
            .iter()
            .filter_map(|p| match p {
                Push::Patch(p) if p.conversation_id == id => Some(p.clone()),
                _ => None,
            })
            .collect()
    }
}

/// One line per item, such as "user: Go." or "steer: Keep them."
pub fn transcript(c: &Conversation) -> Vec<String> {
    c.items
        .iter()
        .map(|item| match &item.body {
            ItemBody::User {
                text,
                steer,
                not_sent,
                ..
            } => {
                let who = if *steer { "steer" } else { "user" };
                let why = match not_sent {
                    Some(NotSent { reason: Some(why) }) => format!(" [not sent: {why}]"),
                    Some(NotSent { reason: None }) => " [not sent]".to_string(),
                    None => String::new(),
                };
                format!("{who}: {text}{why}")
            }
            ItemBody::Reply {
                markdown,
                streaming,
                to,
                ..
            } => {
                let first = markdown.lines().next().unwrap_or_default();
                let verb = if *streaming { "replying" } else { "reply" };
                let whom = to
                    .as_ref()
                    .map_or_else(String::new, |to| format!(" to {to}"));
                format!("{verb}{whom}: {first}")
            }
            ItemBody::Receipt { text } => format!("receipt: {text}"),
            ItemBody::Failed { reason, .. } => format!("failed: {reason}"),
            ItemBody::Peer { from, markdown, .. } => format!("peer {from}: {markdown}"),
            ItemBody::Ran { command, line, .. } => format!("ran {command}: {line}"),
            ItemBody::Subagents { subagents, .. } => {
                let one = |s: &Subagent| format!("{} {:?}", s.goal, s.state);
                let all: Vec<String> = subagents.iter().map(one).collect();
                format!("subagents: {}", all.join(", "))
            }
            ItemBody::Page { page } => {
                let kind = match &page.kind {
                    PageKind::Html { .. } => "html",
                    PageKind::File { .. } => "file",
                    PageKind::Web { .. } => "web",
                    PageKind::Local { .. } => "local",
                };
                format!("page {kind}: {}", page.label)
            }
            ItemBody::Worked { steps, .. } => format!("worked: {}", steps.len()),
        })
        .collect()
}
