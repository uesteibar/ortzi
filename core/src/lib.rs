//! Ortzi core: the view models the shells draw and the intents they send.
//!
//! `OrtziCore` is the one handle. The shells draw what it gives and send intents to it. All
//! protocol and ordering logic lives behind it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod backend;
pub mod bridge;
mod chat_files;
mod clock;
mod files;
mod finder;
mod fixture;
mod gateway;
mod handle;
mod held;
pub mod keep;
pub mod locked;
mod marks;
mod math;
mod notices;
mod pages;
mod parts;
mod patch;
mod picture;
mod project;
mod push;
pub mod push_rules;
mod quota;
mod said;
mod slash;
mod state;
mod steps;
mod view;
pub mod webpush;

pub use clock::{Clock, ManualClock, SystemClock};
pub use files::{fit_files, most_files};
#[doc(hidden)]
pub use gateway::GatewayTiming;
/// The gateway as the push daemon reads it.
pub use gateway::reader::{Bot, ReadError, Reader, token_works};
pub use handle::OrtziCore;
pub use push::{
    BEAT_MS, BotSwitches, IDLE_MS, Presence, PresenceReport, PushSettingsState, register_push_relay,
};
pub use view::*;
pub use webpush::{
    PushKeys, PushKind, PushPayload, decode_push_payload, decrypt_push_bytes, encrypt_push_bytes,
    generate_push_keys,
};

uniffi::setup_scaffolding!();

/// What the core pushes. A shell implements it and draws what it gets.
#[uniffi::export(with_foreign)]
pub trait CoreListener: Send + Sync {
    /// A whole new roster.
    fn roster_changed(&self, roster: Roster);
    /// The snapshot of a conversation that was opened. Patches for it follow.
    fn conversation_opened(&self, conversation: Conversation);
    fn conversation_changed(&self, patch: ConversationPatch);
    /// The model list that he keeps, or an effort that a model remembers, changed. A shell
    /// stores it whole and gives it back with `set_model_prefs` at the next start.
    fn model_prefs_changed(&self, prefs: ModelPrefs);
    /// More of the answer to the last `search_messages`, whole each time.
    fn messages_found(&self, found: FoundMessages);
    /// A desktop notification to show, replace in place, or remove.
    fn notice_changed(&self, notice: Notice);
}

/// A push as data, for a shell that receives JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "event", content = "payload", rename_all = "camelCase")]
// Pushes are moved once to their listener: boxing the large variants would buy nothing.
#[allow(clippy::large_enum_variant)]
pub enum Push {
    Roster(Roster),
    Conversation(Conversation),
    Patch(ConversationPatch),
    ModelPrefsChanged(ModelPrefs),
    MessagesFound(FoundMessages),
    Notice(Notice),
}

#[derive(
    Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error, Serialize, Deserialize, TS,
)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OrtziError {
    /// No conversation, request, queued message, model or place with this id.
    #[error("not found: {id}")]
    NotFound { id: String },
    /// The core does not do this now. `reason` can be shown to the user.
    #[error("{reason}")]
    Refused { reason: String },
    /// A request that the bridge cannot read.
    #[error("invalid request: {reason}")]
    Invalid { reason: String },
}
