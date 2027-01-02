//! How long opening takes: the core's timing lines on stderr, and `open`, which prints when each
//! push of a conversation arrives and how large it is.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ortzi_core::{
    Change, Conversation, ConversationPatch, CoreListener, FoundMessages, ModelPrefs, Notice,
    OrtziCore, OrtziError, Push, Roster,
};
use serde_json::json;

/// Set to see the core's timing lines.
const LOG_VAR: &str = "ORTZI_LOG";
/// Only Ortzi's own lines: those of a library may carry what was sent.
const OWN_LINES: &str = "ortzi";
/// Nothing more is coming once no push came for this long.
const QUIET: Duration = Duration::from_millis(1500);

struct Log(Instant);

impl log::Log for Log {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.target().starts_with(OWN_LINES)
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("+{} ms {}", self.0.elapsed().as_millis(), record.args());
        }
    }

    fn flush(&self) {}
}

pub fn log_if_asked() {
    if std::env::var_os(LOG_VAR).is_some() {
        log::set_boxed_logger(Box::new(Log(Instant::now()))).expect("the only logger");
        log::set_max_level(log::LevelFilter::Debug);
    }
}

/// Sends on each push of a conversation, with the time it arrived.
struct Arrivals(Mutex<Sender<(Instant, Push)>>);

impl Arrivals {
    fn arrived(&self, push: Push) {
        let sender = self.0.lock().expect("the sender");
        let _ = sender.send((Instant::now(), push));
    }
}

impl CoreListener for Arrivals {
    fn roster_changed(&self, _: Roster) {}
    fn model_prefs_changed(&self, _: ModelPrefs) {}
    fn messages_found(&self, _: FoundMessages) {}
    fn notice_changed(&self, _: Notice) {}

    fn conversation_opened(&self, conversation: Conversation) {
        self.arrived(Push::Conversation(conversation));
    }

    fn conversation_changed(&self, patch: ConversationPatch) {
        self.arrived(Push::Patch(patch));
    }
}

/// Asks for something of the conversation and prints a line per push, until no more come.
fn watch(
    arrivals: &Receiver<(Instant, Push)>,
    patience: Duration,
    ask: impl FnOnce() -> Result<(), OrtziError>,
) -> Result<(), String> {
    let asked = Instant::now();
    ask().map_err(|e| e.to_string())?;
    let (mut newest, mut all) = (None, 0);
    loop {
        let wait = if newest.is_some() { QUIET } else { patience };
        let Ok((at, push)) = arrivals.recv_timeout(wait) else {
            break;
        };
        let ms = at.duration_since(asked).as_millis();
        let bytes = serde_json::to_string(&push)
            .expect("view models serialise")
            .len();
        // How many items the push carries: a status or a model list alone shows no message.
        let (kind, items) = match &push {
            Push::Conversation(conversation) => ("snapshot", conversation.items.len()),
            Push::Patch(patch) => (
                "patch",
                usize::from(matches!(
                    patch.change,
                    Change::ItemAdded { .. }
                        | Change::ItemReplaced { .. }
                        | Change::TextAppended { .. }
                        | Change::ItemsInserted { .. }
                )),
            ),
            Push::Roster(_)
            | Push::ModelPrefsChanged(_)
            | Push::MessagesFound(_)
            | Push::Notice(_) => continue,
        };
        println!(
            "{}",
            json!({"ms": ms, "push": kind, "items": items, "bytes": bytes})
        );
        if items > 0 {
            newest.get_or_insert(ms);
            all = ms;
        }
    }
    let Some(newest) = newest else {
        return Err("No items arrived".to_string());
    };
    println!("{}", json!({"newest_ms": newest, "all_ms": all}));
    Ok(())
}

/// What `open` does beyond the first opening.
pub struct Steps {
    /// How long to wait before it opens: the core still reads the model lists when it is online.
    pub wait: Duration,
    /// Then ask for the messages before the first one.
    pub older: bool,
    /// Then close it and open it a second time.
    pub again: bool,
}

/// `open`: how long the gateway takes to be there, and the conversation after that.
pub fn open(
    online: impl FnOnce(Arc<dyn CoreListener>) -> Result<Arc<OrtziCore>, String>,
    id: &str,
    steps: Steps,
    patience: Duration,
) -> Result<(), String> {
    let (sender, arrivals) = mpsc::channel();
    let started = Instant::now();
    let core = online(Arc::new(Arrivals(Mutex::new(sender))))?;
    println!("{}", json!({"online_ms": started.elapsed().as_millis()}));
    std::thread::sleep(steps.wait);
    let open = || core.open_conversation(id.to_string()).map(drop);
    watch(&arrivals, patience, open)?;
    if steps.older {
        println!("{}", json!({"older": true}));
        watch(&arrivals, patience, || core.load_older(id.to_string()))?;
    }
    if steps.again {
        core.close_conversation(id.to_string())
            .map_err(|e| e.to_string())?;
        println!("{}", json!({"again": true}));
        watch(&arrivals, patience, open)?;
    }
    // Closing and opening write read marks, which may be on their way.
    core.finish();
    Ok(())
}
