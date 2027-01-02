//! The handle as data, for a shell that speaks JSON: `{method, params}` in, a result value out.
//! `ortzi serve` puts it on a WebSocket. See `docs/seam.md`.

use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::backend::Secret;
use crate::handle::Rest;
use crate::{
    Approval, ApprovalDecision, Attachment, Effort, FileSize, ModelPrefs, OrtziCore, OrtziError,
    PlaceRef, PushApp, PushSwitch, SearchCommand, VoiceNote, fit_files,
};

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(
    tag = "method",
    content = "params",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Call {
    Roster {},
    Conversation {
        conversation_id: String,
    },
    /// Its answer is a `data:` URL. It waits: see `Begun::Waits`.
    Picture {
        id: String,
    },
    /// He wants to see a picture that is not there: the `id` of an `unloaded` part.
    ShowPicture {
        conversation_id: String,
        item_id: String,
        file_id: String,
    },
    /// Stops the file that the shell is getting.
    StopFile {
        file_id: String,
    },
    Search {
        query: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        commands: Option<Vec<SearchCommand>>,
    },
    /// Its answer is `null`. `messagesFound` brings what it finds.
    SearchMessages {
        query: String,
    },
    FindInChat {
        conversation_id: String,
        text: String,
    },
    /// It waits: see `Begun::Waits`.
    FindOlder {
        conversation_id: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        beyond: Option<String>,
    },
    FindMarks {
        texts: Vec<String>,
        text: String,
    },
    Places {
        query: String,
    },
    Slash {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        conversation_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        bot_id: Option<String>,
    },
    Models {
        query: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        bot_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        conversation_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        all: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        in_use: Option<String>,
    },
    SetModelPrefs {
        prefs: ModelPrefs,
    },
    KeepModel {
        model_id: String,
        kept: bool,
    },
    Draft {
        place: PlaceRef,
    },
    OpenConversation {
        conversation_id: String,
    },
    CloseConversation {
        conversation_id: String,
    },
    LoadOlder {
        conversation_id: String,
    },
    Wake {},
    RetryConnection {},
    Pause {},
    Resume {},
    RefreshQuota {},
    Send {
        conversation_id: String,
        text: String,
        #[ts(optional = nullable)]
        voice: Option<VoiceNote>,
        #[ts(optional = nullable)]
        attachments: Option<Vec<Attachment>>,
    },
    Queue {
        conversation_id: String,
        text: String,
    },
    Retry {
        conversation_id: String,
        item_id: String,
    },
    Discard {
        conversation_id: String,
        item_id: String,
    },
    /// What a widget of a reply asks the bot, in a turn that shows no bubble.
    WidgetSend {
        conversation_id: String,
        item_id: String,
        text: String,
    },
    /// Its answer is what goes back into the composer.
    TakeBack {
        conversation_id: String,
        item_id: String,
        files_in_composer: u32,
    },
    /// Its answer is what the composer takes of the files that he added.
    FitFiles {
        held: Vec<FileSize>,
        added: Vec<FileSize>,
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
    Stop {
        conversation_id: String,
    },
    ResumeQueue {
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
    AnswerChoices {
        conversation_id: String,
        request_id: String,
        choices: Vec<String>,
    },
    AnswerSecret {
        conversation_id: String,
        request_id: String,
        value: Secret,
    },
    AnswerLogin {
        conversation_id: String,
        request_id: String,
        identifier: Secret,
        password: Secret,
    },
    AnswerConnection {
        conversation_id: String,
        request_id: String,
        #[serde(default)]
        values: HashMap<String, Secret>,
    },
    FoldRequest {
        conversation_id: String,
        request_id: String,
        folded: bool,
    },
    SkipRequest {
        conversation_id: String,
        request_id: String,
    },
    SetModel {
        conversation_id: String,
        model_id: String,
    },
    SetEffort {
        conversation_id: String,
        effort: Effort,
    },
    SetApproval {
        conversation_id: String,
        approval: Approval,
    },
    ConfirmModel {
        conversation_id: String,
    },
    Archive {
        conversation_id: String,
    },
    Restore {
        conversation_id: String,
    },
    MarkUnread {
        conversation_id: String,
    },
    MarkRead {
        conversation_id: String,
    },
    SetSessionPinned {
        conversation_id: String,
        pinned: bool,
    },
    RenameSession {
        conversation_id: String,
        title: String,
    },
    SetPinnedBots {
        bot_ids: Vec<String>,
    },
    StopTask {
        conversation_id: String,
        task_id: String,
    },
    CreateSession {
        place: PlaceRef,
        text: String,
        #[ts(optional)]
        model_id: Option<String>,
        #[ts(optional)]
        effort: Option<Effort>,
        #[ts(optional = nullable)]
        voice: Option<VoiceNote>,
        #[ts(optional = nullable)]
        attachments: Option<Vec<Attachment>>,
        #[ts(optional = nullable)]
        approval: Option<Approval>,
    },
    ConfigurePush {
        #[ts(optional = nullable)]
        daemon_url: Option<String>,
        device_id: String,
        app: PushApp,
    },
    PushStatus {
        daemon_url: String,
    },
    ReportFront {
        in_front: bool,
    },
    ReportInput {},
    ReportOpen {
        #[ts(optional = nullable)]
        conversation_id: Option<String>,
    },
    OthersActive {},
    PushSettings {},
    RefreshPushSettings {},
    SetBotPushSetting {
        bot_id: String,
        switch: PushSwitch,
        enabled: bool,
    },
}

/// A picture as JSON carries it.
fn data_url(core: &OrtziCore, id: String) -> Result<Value, OrtziError> {
    let picture = core.picture(id)?;
    let data = STANDARD.encode(&picture.bytes);
    Ok(format!("data:{};base64,{data}", picture.mime_type).into())
}

/// A call that the core has taken.
pub enum Begun {
    Done(Result<Value, OrtziError>),
    /// What is left can wait for the gateway. It has to be run, on a thread that may wait.
    Waits(Box<dyn FnOnce() -> Result<Value, OrtziError> + Send>),
}

impl Begun {
    /// The answer of the call, waiting for it where it has to be waited for.
    pub fn finish(self) -> Result<Value, OrtziError> {
        match self {
            Begun::Done(answer) => answer,
            Begun::Waits(rest) => rest(),
        }
    }
}

impl Call {
    /// Reads `method` and `params` of a request. Missing `params` count as none.
    pub fn parse(request: &Value) -> Result<Self, OrtziError> {
        let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
        let call = json!({"method": request.get("method"), "params": params});
        serde_json::from_value(call).map_err(|error| OrtziError::Invalid {
            reason: error.to_string(),
        })
    }

    /// Takes the call, at once and in the order of the calls, and leaves what can wait for the
    /// gateway to `Begun::finish`. For a shell that must not wait on the thread of its calls.
    pub fn begin(self, core: &Arc<OrtziCore>) -> Begun {
        fn waits<T: Into<Value> + 'static>(
            core: &Arc<OrtziCore>,
            rest: Result<Rest<T>, OrtziError>,
        ) -> Begun {
            match rest {
                Ok(rest) => {
                    let core = core.clone();
                    Begun::Waits(Box::new(move || rest(&core).map(Into::into)))
                }
                Err(error) => Begun::Done(Err(error)),
            }
        }
        match self {
            Call::Send {
                conversation_id,
                text,
                voice,
                attachments,
            } if voice.is_some() || attachments.as_ref().is_some_and(|a| !a.is_empty()) => {
                let attachments = attachments.unwrap_or_default();
                waits(
                    core,
                    core.begin_send(conversation_id, text, voice, attachments),
                )
            }
            Call::RenameSession {
                conversation_id,
                title,
            } => waits(core, core.begin_rename(conversation_id, title)),
            Call::SetSessionPinned {
                conversation_id,
                pinned,
            } => waits(core, core.begin_pin(conversation_id, pinned)),
            Call::StopTask {
                conversation_id,
                task_id,
            } => waits(core, core.begin_stop_task(conversation_id, task_id)),
            Call::FindOlder {
                conversation_id,
                text,
                beyond,
            } => waits(core, core.begin_find_older(conversation_id, text, beyond)),
            Call::CreateSession {
                place,
                text,
                model_id,
                effort,
                voice,
                attachments,
                approval,
            } => {
                let attachments = attachments.unwrap_or_default();
                waits(
                    core,
                    core.begin_session(place, text, model_id, effort, voice, attachments, approval),
                )
            }
            // Copies megabytes, and reads from the gateway what is not held any more.
            Call::Picture { id } => {
                let core = core.clone();
                Begun::Waits(Box::new(move || data_url(&core, id)))
            }
            Call::PushStatus { daemon_url } => {
                let core = core.clone();
                Begun::Waits(Box::new(move || {
                    serde_json::to_value(core.push_status(daemon_url)?).map_err(|error| {
                        OrtziError::Invalid {
                            reason: error.to_string(),
                        }
                    })
                }))
            }
            Call::RefreshPushSettings {} => {
                let core = core.clone();
                Begun::Waits(Box::new(move || {
                    serde_json::to_value(core.refresh_push_settings()).map_err(|error| {
                        OrtziError::Invalid {
                            reason: error.to_string(),
                        }
                    })
                }))
            }
            Call::SetBotPushSetting {
                bot_id,
                switch,
                enabled,
            } => {
                let core = core.clone();
                Begun::Waits(Box::new(move || {
                    serde_json::to_value(core.set_bot_push_setting(bot_id, switch, enabled))
                        .map_err(|error| OrtziError::Invalid {
                            reason: error.to_string(),
                        })
                }))
            }
            // No other call waits.
            call => Begun::Done(call.run(core)),
        }
    }

    /// Runs the call. Intents answer `null`, `createSession` answers the new conversation's id.
    pub fn run(self, core: &Arc<OrtziCore>) -> Result<Value, OrtziError> {
        fn value(result: impl Serialize) -> Result<Value, OrtziError> {
            serde_json::to_value(result).map_err(|error| OrtziError::Invalid {
                reason: error.to_string(),
            })
        }
        fn done(result: Result<(), OrtziError>) -> Result<Value, OrtziError> {
            result.map(|()| Value::Null)
        }
        match self {
            Call::Roster {} => value(core.roster()),
            Call::Conversation { conversation_id } => value(core.conversation(conversation_id)?),
            Call::Search { query, commands } => {
                value(core.search_with_commands(query, commands.unwrap_or_default()))
            }
            Call::SearchMessages { query } => {
                core.search_messages(query);
                Ok(Value::Null)
            }
            Call::FindInChat {
                conversation_id,
                text,
            } => value(core.find_in_chat(conversation_id, text)?),
            Call::FindOlder {
                conversation_id,
                text,
                beyond,
            } => value(core.find_older(conversation_id, text, beyond)?),
            Call::FindMarks { texts, text } => value(core.find_marks(texts, text)),
            Call::Picture { id } => data_url(core, id),
            Call::ShowPicture {
                conversation_id,
                item_id,
                file_id,
            } => done(core.show_picture(conversation_id, item_id, file_id)),
            Call::StopFile { file_id } => {
                core.stop_file(file_id);
                Ok(Value::Null)
            }
            Call::Places { query } => value(core.places(query)),
            Call::Slash {
                text,
                conversation_id,
                bot_id,
            } => value(core.slash(text, conversation_id, bot_id)),
            Call::Models {
                query,
                bot_id,
                conversation_id,
                all,
                in_use,
            } => value(core.models(query, bot_id, conversation_id, all.unwrap_or(false), in_use)),
            Call::SetModelPrefs { prefs } => done(core.set_model_prefs(prefs)),
            Call::KeepModel { model_id, kept } => done(core.keep_model(model_id, kept)),
            Call::Draft { place } => value(core.draft(place)?),
            Call::OpenConversation { conversation_id } => {
                done(core.open_conversation(conversation_id))
            }
            Call::CloseConversation { conversation_id } => {
                done(core.close_conversation(conversation_id))
            }
            Call::LoadOlder { conversation_id } => done(core.load_older(conversation_id)),
            Call::RetryConnection {} => {
                core.retry_connection();
                Ok(Value::Null)
            }
            Call::Wake {} => {
                core.wake();
                Ok(Value::Null)
            }
            Call::Pause {} => {
                core.pause();
                Ok(Value::Null)
            }
            Call::Resume {} => {
                core.resume();
                Ok(Value::Null)
            }
            Call::RefreshQuota {} => {
                core.refresh_quota();
                Ok(Value::Null)
            }
            Call::Send {
                conversation_id,
                text,
                voice,
                attachments,
            } => {
                let attachments = attachments.unwrap_or_default();
                done(core.send_with_files(conversation_id, text, voice, attachments))
            }
            Call::Queue {
                conversation_id,
                text,
            } => done(core.queue(conversation_id, text)),
            Call::Retry {
                conversation_id,
                item_id,
            } => done(core.retry(conversation_id, item_id)),
            Call::Discard {
                conversation_id,
                item_id,
            } => done(core.discard(conversation_id, item_id)),
            Call::WidgetSend {
                conversation_id,
                item_id,
                text,
            } => done(core.widget_send(conversation_id, item_id, text)),
            Call::TakeBack {
                conversation_id,
                item_id,
                files_in_composer,
            } => value(core.take_back(conversation_id, item_id, files_in_composer)?),
            Call::FitFiles { held, added } => value(fit_files(held, added)),
            Call::EditQueued {
                conversation_id,
                message_id,
                text,
            } => done(core.edit_queued(conversation_id, message_id, text)),
            Call::RemoveQueued {
                conversation_id,
                message_id,
            } => done(core.remove_queued(conversation_id, message_id)),
            Call::Stop { conversation_id } => done(core.stop(conversation_id)),
            Call::ResumeQueue { conversation_id } => done(core.resume_queue(conversation_id)),
            Call::AnswerApproval {
                conversation_id,
                request_id,
                decision,
            } => done(core.answer_approval(conversation_id, request_id, decision)),
            Call::AnswerQuestion {
                conversation_id,
                request_id,
                answer,
            } => done(core.answer_question(conversation_id, request_id, answer)),
            Call::AnswerChoices {
                conversation_id,
                request_id,
                choices,
            } => done(core.answer_choices(conversation_id, request_id, choices)),
            Call::AnswerSecret {
                conversation_id,
                request_id,
                value,
            } => done(core.answer_secret(conversation_id, request_id, value.into_inner())),
            Call::AnswerLogin {
                conversation_id,
                request_id,
                identifier,
                password,
            } => done(core.answer_login(
                conversation_id,
                request_id,
                identifier.into_inner(),
                password.into_inner(),
            )),
            Call::AnswerConnection {
                conversation_id,
                request_id,
                values,
            } => {
                let values = values
                    .into_iter()
                    .map(|(k, v)| (k, v.into_inner()))
                    .collect();
                done(core.answer_connection(conversation_id, request_id, values))
            }
            Call::FoldRequest {
                conversation_id,
                request_id,
                folded,
            } => done(core.fold_request(conversation_id, request_id, folded)),
            Call::SkipRequest {
                conversation_id,
                request_id,
            } => done(core.skip_request(conversation_id, request_id)),
            Call::SetModel {
                conversation_id,
                model_id,
            } => done(core.set_model(conversation_id, model_id)),
            Call::SetEffort {
                conversation_id,
                effort,
            } => done(core.set_effort(conversation_id, effort)),
            Call::SetApproval {
                conversation_id,
                approval,
            } => done(core.set_approval(conversation_id, approval)),
            Call::ConfirmModel { conversation_id } => done(core.confirm_model(conversation_id)),
            Call::Archive { conversation_id } => done(core.archive(conversation_id)),
            Call::Restore { conversation_id } => done(core.restore(conversation_id)),
            Call::MarkUnread { conversation_id } => done(core.mark_unread(conversation_id)),
            Call::MarkRead { conversation_id } => done(core.mark_read(conversation_id)),
            Call::RenameSession {
                conversation_id,
                title,
            } => done(core.rename_session(conversation_id, title)),
            Call::SetSessionPinned {
                conversation_id,
                pinned,
            } => done(core.set_session_pinned(conversation_id, pinned)),
            Call::SetPinnedBots { bot_ids } => done(core.set_pinned_bots(bot_ids)),
            Call::StopTask {
                conversation_id,
                task_id,
            } => done(core.stop_task(conversation_id, task_id)),
            Call::CreateSession {
                place,
                text,
                model_id,
                effort,
                voice,
                attachments,
                approval,
            } => value(core.create_session_with_files(
                place,
                text,
                model_id,
                effort,
                voice,
                attachments.unwrap_or_default(),
                approval,
            )?),
            Call::ConfigurePush {
                daemon_url,
                device_id,
                app,
            } => {
                core.configure_push(daemon_url, device_id, app);
                Ok(Value::Null)
            }
            Call::PushStatus { daemon_url } => value(core.push_status(daemon_url)?),
            Call::ReportFront { in_front } => {
                core.report_front(in_front);
                Ok(Value::Null)
            }
            Call::ReportInput {} => {
                core.report_input();
                Ok(Value::Null)
            }
            Call::ReportOpen { conversation_id } => {
                core.report_open(conversation_id);
                Ok(Value::Null)
            }
            Call::OthersActive {} => value(core.others_active()),
            Call::PushSettings {} => value(core.push_settings()),
            Call::RefreshPushSettings {} => value(core.refresh_push_settings()),
            Call::SetBotPushSetting {
                bot_id,
                switch,
                enabled,
            } => value(core.set_bot_push_setting(bot_id, switch, enabled)),
        }
    }
}
