//! `ortzi`: the core in a terminal, and the dev bridge for the desktop UI and for tests.

mod serve;
mod timing;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use clap::{Args, Parser, Subcommand};
use ortzi_core::{
    Change, Conversation, ConversationPatch, CoreListener, FoundMessages, ModelPrefs, Notice,
    OrtziCore, Push, Roster, bridge::Call,
};

const TOKEN_VAR: &str = "ORTZI_TOKEN";
const NO_TOKEN: &str = "A gateway needs its token: set ORTZI_TOKEN or give --token-file";
const PASSWORD_VAR: &str = "ORTZI_PASSWORD";
const NO_PASSWORD: &str = "A user needs a password: set ORTZI_PASSWORD or give --password-file";
/// How long a command waits for the gateway: it may still be starting.
const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Parser)]
#[command(about = "Ortzi core in a terminal")]
struct Cli {
    #[command(flatten)]
    backend: Backend,
    #[command(subcommand)]
    command: Command,
}

/// Which core: a Hermes gateway, or without one the fixture.
#[derive(Args)]
struct Backend {
    /// The http or https address of a Hermes gateway. Its session token comes from ORTZI_TOKEN.
    #[arg(long, global = true)]
    gateway: Option<String>,
    /// A file that holds the session token, in place of ORTZI_TOKEN.
    #[arg(long, global = true)]
    token_file: Option<PathBuf>,
    /// Sign in to the gateway as this user, in place of a session token. The password comes from
    /// ORTZI_PASSWORD.
    #[arg(
        long,
        global = true,
        requires = "gateway",
        conflicts_with = "token_file"
    )]
    user: Option<String>,
    /// A file that holds the password, in place of ORTZI_PASSWORD.
    #[arg(long, global = true, requires = "user")]
    password_file: Option<PathBuf>,
    /// A folder to keep the roster of the gateway in. The next run shows it at once.
    #[arg(long, global = true, requires = "gateway")]
    keep: Option<String>,
}

fn secret(file: Option<&PathBuf>, variable: &str, missing: &str) -> Result<String, String> {
    match file {
        Some(file) => {
            std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))
        }
        None => std::env::var(variable).map_err(|_| missing.to_string()),
    }
}

impl Backend {
    fn token(&self) -> Result<String, String> {
        let token = secret(self.token_file.as_ref(), TOKEN_VAR, NO_TOKEN)?;
        Ok(token.trim().to_string())
    }

    /// As it is, but for the end of line that an editor leaves in a file.
    fn password(&self) -> Result<String, String> {
        let password = secret(self.password_file.as_ref(), PASSWORD_VAR, NO_PASSWORD)?;
        Ok(password.trim_end_matches(['\r', '\n']).to_string())
    }

    fn open(&self, listener: Arc<dyn CoreListener>) -> Result<Arc<OrtziCore>, String> {
        let Some(url) = self.gateway.clone() else {
            return Ok(OrtziCore::fixture(listener));
        };
        let keep = self.keep.clone();
        let core = match &self.user {
            Some(user) => {
                let (user, password) = (user.clone(), self.password()?);
                OrtziCore::gateway_with_password(listener, url, user, password, keep)
            }
            None => OrtziCore::gateway(listener, url, self.token()?, keep),
        };
        core.map_err(|e| e.to_string())
    }

    /// A core that has its roster.
    fn online(&self, listener: Arc<dyn CoreListener>) -> Result<Arc<OrtziCore>, String> {
        let core = self.open(listener)?;
        core.wait_online(PATIENCE).map_err(|e| e.to_string())?;
        Ok(core)
    }
}

#[derive(Subcommand)]
enum Command {
    /// Print the roster.
    Roster {
        /// JSON is the only format.
        #[arg(long)]
        json: bool,
    },
    /// Print one conversation.
    Conversation {
        id: String,
        /// JSON is the only format.
        #[arg(long)]
        json: bool,
    },
    /// Send a message and print, one JSON line each, the conversation and its patches until the
    /// turn ends.
    Send { id: String, text: String },
    /// Open a conversation and print, one JSON line each, when its pushes arrive and how large
    /// they are. ORTZI_LOG also shows the core's timing lines.
    Open {
        id: String,
        /// Milliseconds to wait before it is opened.
        #[arg(long, default_value_t = 0)]
        wait: u64,
        /// Then ask for the messages before the first one.
        #[arg(long)]
        older: bool,
        /// Close it and open it a second time.
        #[arg(long)]
        again: bool,
    },
    /// Serve the core on a WebSocket on 127.0.0.1.
    Serve {
        /// 0 takes a free port.
        #[arg(long)]
        port: u16,
        /// Where the files go that a page saves. Without it, a folder among the temporary ones.
        #[arg(long)]
        files: Option<PathBuf>,
    },
}

struct Silent;

impl CoreListener for Silent {
    fn roster_changed(&self, _: Roster) {}
    fn conversation_opened(&self, _: Conversation) {}
    fn conversation_changed(&self, _: ConversationPatch) {}
    fn model_prefs_changed(&self, _: ModelPrefs) {}
    fn messages_found(&self, _: FoundMessages) {}
    fn notice_changed(&self, _: Notice) {}
}

/// Prints the conversation that `send` opened, and says when its turn has ended.
struct Printer {
    running: AtomicBool,
    ended: mpsc::Sender<()>,
}

impl Printer {
    fn print(&self, push: Push, running: Option<bool>) {
        println!(
            "{}",
            serde_json::to_string(&push).expect("view models serialise")
        );
        if let Some(running) = running
            && self.running.swap(running, Ordering::SeqCst)
            && !running
        {
            let _ = self.ended.send(());
        }
    }
}

impl CoreListener for Printer {
    fn roster_changed(&self, _: Roster) {}
    fn model_prefs_changed(&self, _: ModelPrefs) {}
    fn messages_found(&self, _: FoundMessages) {}
    fn notice_changed(&self, _: Notice) {}

    fn conversation_opened(&self, conversation: Conversation) {
        let running = conversation.composer.turn_running;
        self.print(Push::Conversation(conversation), Some(running));
    }

    fn conversation_changed(&self, patch: ConversationPatch) {
        let running = match &patch.change {
            Change::ComposerChanged { composer } => Some(composer.turn_running),
            _ => None,
        };
        self.print(Push::Patch(patch), running);
    }
}

fn print(backend: &Backend, call: Call) -> Result<(), String> {
    let core = backend.online(Arc::new(Silent))?;
    if let Call::Conversation { conversation_id } = &call {
        core.wait_loaded(conversation_id, PATIENCE)
            .map_err(|e| e.to_string())?;
    }
    let result = call.run(&core).map_err(|e| e.to_string())?;
    println!("{result:#}");
    Ok(())
}

fn send(backend: &Backend, id: String, text: String) -> Result<(), String> {
    let (ended, end) = mpsc::channel();
    let printer = Printer {
        running: AtomicBool::new(false),
        ended,
    };
    let core = backend.online(Arc::new(printer))?;
    let run = || {
        core.wait_loaded(&id, PATIENCE)?;
        core.open_conversation(id.clone())?;
        core.send(id.clone(), text, None)
    };
    run().map_err(|e| e.to_string())?;
    end.recv().map_err(|e| e.to_string())?;
    // The end of the turn makes a read mark, which is still on its way.
    core.finish();
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    let Cli { backend, command } = Cli::parse();
    timing::log_if_asked();
    let result = match command {
        Command::Open {
            id,
            wait,
            older,
            again,
        } => {
            let steps = timing::Steps {
                wait: Duration::from_millis(wait),
                older,
                again,
            };
            timing::open(|listener| backend.online(listener), &id, steps, PATIENCE)
        }
        Command::Roster { .. } => print(&backend, Call::Roster {}),
        Command::Conversation { id, .. } => print(
            &backend,
            Call::Conversation {
                conversation_id: id,
            },
        ),
        Command::Send { id, text } => send(&backend, id, text),
        Command::Serve { port, files } => serve::serve(port, files, |hub| backend.open(hub)).await,
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
