//! `ortzi-daemon`: the push service next to the gateway. `docs/push.md` says how to set it up.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use clap::{Parser, Subcommand};
use ortzi_core::{ReadError, Reader, SystemClock};
use ortzi_daemon::daemon::{self, Daemon, Live};
use ortzi_daemon::home::{Home, SignIn};
use ortzi_daemon::http;
use ortzi_daemon::sender::{Devices, Sender};
use tokio::net::TcpListener;

/// The wait before a second try of a push; it doubles before the third.
const BACKOFF: Duration = Duration::from_secs(2);

#[derive(Parser)]
#[command(about = "Ortzi's push daemon: gateway hooks in, Web Push to the relay out")]
struct Cli {
    /// Its home: config.toml, the sign-in, the VAPID key, the devices and the settings.
    /// Default: ~/.config/ortzi-daemon.
    #[arg(long, global = true)]
    home: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Sign in to the gateway once and keep what signs in again, for this user alone.
    SignIn {
        #[arg(long)]
        username: String,
        /// A file that holds the password, in place of the masked prompt.
        #[arg(long)]
        password_file: Option<PathBuf>,
    },
    /// Listen for hooks and for the apps, and send the pushes.
    Run,
}

struct Stderr;

impl log::Log for Stderr {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) && record.target().starts_with("ortzi") {
            let _ = writeln!(std::io::stderr(), "{}: {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}

fn main() {
    let _ = log::set_logger(&Stderr).map(|()| log::set_max_level(log::LevelFilter::Info));
    let cli = Cli::parse();
    let home = Home::new(cli.home.unwrap_or_else(default_home));
    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    let done = match cli.command {
        Command::SignIn {
            username,
            password_file,
        } => runtime.block_on(sign_in(&home, username, password_file)),
        Command::Run => runtime.block_on(run(home)),
    };
    if let Err(error) = done {
        eprintln!("ortzi-daemon: {error}");
        std::process::exit(1);
    }
}

fn default_home() -> PathBuf {
    let base = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    base.join(".config").join("ortzi-daemon")
}

fn why(error: ReadError) -> String {
    match error {
        ReadError::Unauthorized => "the gateway refused this username and password".to_string(),
        ReadError::NoPassword => "the gateway has no sign-in with a password".to_string(),
        ReadError::Busy => {
            "the gateway takes no sign-in for a while: try again in a minute".to_string()
        }
        ReadError::Address => "the gateway does not take requests for that address".to_string(),
        _ => "the gateway cannot be reached: check the gateway address in config.toml".to_string(),
    }
}

async fn sign_in(
    home: &Home,
    username: String,
    password_file: Option<PathBuf>,
) -> Result<(), String> {
    let config = home.config()?;
    let password = match password_file {
        Some(path) => {
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            text.trim_end_matches(['\r', '\n']).to_string()
        }
        None => rpassword::prompt_password("Gateway password: ").map_err(|e| e.to_string())?,
    };
    let reader = Reader::with_password(&config.gateway, &username, &password)
        .ok_or("the gateway in config.toml is no http or https address")?;
    reader.sign_in().await.map_err(why)?;
    home.save_sign_in(&SignIn { username, password })?;
    println!("Signed in. `ortzi-daemon run` signs in with it from now on.");
    Ok(())
}

async fn run(home: Home) -> Result<(), String> {
    let config = home.config()?;
    let relay_origin = config.relay_origin()?;
    let kept = home.sign_in()?;
    let reader = Reader::with_password(&config.gateway, &kept.username, &kept.password)
        .ok_or("the gateway in config.toml is no http or https address")?;
    match reader.sign_in().await {
        Ok(()) => log::info!("signed in to the gateway"),
        Err(ReadError::Unauthorized) => return Err(why(ReadError::Unauthorized)),
        // It may start after the daemon: every read signs in again.
        Err(error) => log::warn!("not signed in yet: {}", why(error)),
    }
    let vapid = home.vapid()?;
    let devices = Arc::new(Devices::load(home.clone())?);
    let clock = Arc::new(SystemClock);
    let sender = Sender::new(
        vapid,
        config.vapid_subject.clone(),
        relay_origin.clone(),
        BACKOFF,
        clock.clone(),
        devices.clone(),
    );
    let live = Live {
        url: config.gateway.clone(),
        reader,
    };
    let (daemon, queues) = Daemon::new(
        live,
        clock,
        home,
        devices,
        &config.hook_secret,
        relay_origin,
    )?;
    let bind = async |address| {
        TcpListener::bind(address)
            .await
            .map_err(|e| format!("cannot listen on {address}: {e}"))
    };
    let hooks = bind(config.hook_listen).await?;
    let apps = bind(config.app_listen).await?;
    log::info!(
        "hooks on {}, apps on {}",
        config.hook_listen,
        config.app_listen
    );
    let hearing = daemon.clone();
    tokio::spawn(http::serve(hooks, move |request| {
        let daemon = hearing.clone();
        async move { daemon.hook(&request) }
    }));
    let serving = daemon.clone();
    tokio::spawn(http::serve(apps, move |request| {
        let daemon = serving.clone();
        async move { daemon.app(request).await }
    }));
    tokio::spawn(daemon::work(daemon, queues, Arc::new(sender)));
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .map_err(|e| e.to_string())?;
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = terminate.recv() => {}
    }
    log::info!("stopped");
    Ok(())
}
