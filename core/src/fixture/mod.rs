//! A backend without a gateway: the sample content of the approved mock, and scripted turns.

mod asks;
mod catalog;
mod data;
mod files;
mod plans;
mod work;

use std::collections::{HashMap, HashSet};

use tokio::sync::mpsc::Sender;

use self::work::Played;
use crate::OrtziError;
use crate::backend::{
    Attached, Backend, Chunk, Command, Event, Stager, Stopper, Transcriber, Unsent,
};
use crate::said::{Hit, Words};
use crate::slash::{self, Scope};
use crate::state::{Conv, World};
use crate::steps::{STAYS_MS, WRITING};
use crate::view::{
    ApprovalDecision, Attachment, Item, ItemBody, NotSent, Request, SubagentState, Task, VoiceNote,
};

/// What the fixture "hears" in every voice note.
const TRANSCRIPT: &str = "This is a sample voice note from the fixture backend.";

/// A message that begins with this is not taken the first time.
const UNSENT: &str = "unsent";
const UNSENT_REASON: &str = "Hermes is restarting";

/// A message whose first word this is gets a turn that fails. With `HALFWAY` after it, the bot
/// has said a part of its reply by then. The provider's name is a long one, to see it wrap.
const FAILS: &str = "fail";
const HALFWAY: &str = "halfway";
const HALF_REPLY: &str = "I read the notes first, and this is what they say about it.";
const FAILED_REASON: &str = "ChatGPT or Codex Subscription has no quota left";
const FAILED_SAID: &str = "HTTP 429: The usage limit has been reached.";
const RESETS_IN_MS: i64 = 3 * 60 * 60 * 1_000;

const THINKING_MS: i64 = 500;
const STEER_MS: i64 = 300;
/// How long the fixture compresses: long enough to look at it.
const COMPRESSING_MS: i64 = 5_000;
const CHUNK_MS: i64 = 80;
const END_MS: i64 = 300;
const TASK_MS: i64 = 4_000;
/// How long a task that he stops takes to end.
const STOP_MS: i64 = 500;
/// How long after he typed the messages are searched: the pause, and what a gateway takes.
const SAID_MS: i64 = 350;
/// How long a picture of the web takes.
const PICTURE_MS: i64 = 900;
/// How long a fixture connection card stays in "Connecting…".
const CONNECT_MS: i64 = 400;

const PROMPT_REPLY: &str = "Got it. This is a sample reply from the fixture backend, streamed in \
    small chunks so that the screens can be built against it.";
const STEER_REPLY: &str =
    "Understood. I apply it from here on and keep the rest of the plan as it is.";
const ALLOWED_REPLY: &str = "The command ran. The branch on the remote is up to date.";
const DENIED_REPLY: &str = "I did not run the command. The remote still has the old commits.";
const ANSWERED_REPLY: &str = "Noted. I go on with that and tell you when it is done.";

struct Scheduled {
    due_ms: i64,
    conversation_id: String,
    event: Event,
}

/// How much of the long conversation shows when the fixture starts, and how much more each
/// `load_older` brings.
const NEWEST: usize = 40;
const OLDER_PAGE: usize = 100;

#[derive(Default)]
pub(crate) struct FixtureBackend {
    /// Kept in due order. Equal times keep the order they were added in.
    schedule: Vec<Scheduled>,
    /// The items of the long conversation that do not show yet, oldest first.
    older: Vec<Item>,
    /// The questions that come after the one on screen, by conversation, the next one last.
    asks: HashMap<String, Vec<Request>>,
    /// Fixture outcomes for `ask connect …` cards, by request id.
    connections: HashMap<String, asks::ConnectionPlan>,
    files: files::Files,
    /// The messages that were not taken, by the id of their bubble.
    unsent: HashMap<String, Unsent>,
    /// The bubbles that were not taken once.
    failed: HashSet<String>,
}

impl FixtureBackend {
    fn at(&mut self, due_ms: i64, conversation_id: &str, event: Event) {
        let index = self.schedule.partition_point(|s| s.due_ms <= due_ms);
        self.schedule.insert(
            index,
            Scheduled {
                due_ms,
                conversation_id: conversation_id.to_string(),
                event,
            },
        );
    }

    /// Whether the message of this bubble is not to be taken.
    fn refuses(&mut self, item_id: &str, text: &str) -> bool {
        text.starts_with(UNSENT) && self.failed.insert(item_id.to_string())
    }

    /// A turn whose model fails, after a part of its reply when he asks for that.
    fn fail(&mut self, conversation_id: &str, item_id: &str, text: &str, now_ms: i64) {
        let mut over_ms = now_ms + THINKING_MS;
        if text.split_whitespace().nth(1) == Some(HALFWAY) {
            over_ms = self.say(conversation_id, over_ms, HALF_REPLY);
        }
        let line = Event::TurnFailed {
            conversation_id: conversation_id.to_string(),
            item_id: format!("failed:{item_id}"),
            body: ItemBody::Failed {
                reason: FAILED_REASON.to_string(),
                resets_ms: Some(now_ms + RESETS_IN_MS),
                said: FAILED_SAID.to_string(),
            },
        };
        self.at(over_ms + END_MS, conversation_id, line);
        let ended = Event::TurnEnded {
            conversation_id: conversation_id.to_string(),
        };
        self.at(over_ms + END_MS, conversation_id, ended);
    }

    /// Says under his bubble that the message did not go, and keeps it to send it again.
    fn refuse(
        &mut self,
        world: &mut World,
        conversation_id: &str,
        item_id: String,
        text: String,
        attached: Attached,
    ) {
        let items = world.conv_mut(conversation_id).into_iter();
        let items = items.flat_map(|conv| &mut conv.items);
        for item in items.filter(|item| item.id == item_id) {
            if let ItemBody::User { not_sent, .. } = &mut item.body {
                *not_sent = Some(NotSent {
                    reason: Some(UNSENT_REASON.to_string()),
                });
            }
        }
        let unsent = Unsent {
            text: Some(text),
            attached,
            message_id: Some(item_id.clone()),
        };
        self.unsent.insert(item_id, unsent);
    }

    /// The chats that hold the words, each with its newest message that does.
    fn said(&self, world: &World, words: &Words) -> Vec<Hit> {
        let hits = world.convs.iter().filter_map(|conv| {
            let older = (conv.id == data::LONG_ID).then_some(&self.older);
            let item = words
                .newest(&conv.items, None)
                .or_else(|| words.newest(older?, None))?;
            Hit::of(&conv.id, words, item)
        });
        hits.collect()
    }

    /// Drops what is left of a turn. A background task goes on.
    fn cancel(&mut self, conversation_id: &str) {
        self.schedule.retain(|s| {
            let goes_on = matches!(
                s.event,
                Event::TaskEnded { .. } | Event::SubagentEnded { .. } | Event::FileCame { .. }
            );
            s.conversation_id != conversation_id || goes_on
        });
    }

    /// The subagents that end one after the other once their conversation is open, and what the
    /// bot makes of it.
    fn end_subagents(&mut self, world: &World, conversation_id: &str, now_ms: i64) {
        let runs = world.conv(conversation_id).is_some_and(|c| c.subagents_run);
        let ending = |s: &Scheduled| matches!(s.event, Event::SubagentEnded { .. });
        if conversation_id != data::SUBAGENTS_ID || !runs || self.schedule.iter().any(ending) {
            return;
        }
        let mut due_ms = now_ms;
        for (id, state, found) in data::SUBAGENT_ENDS {
            due_ms += TASK_MS;
            self.end_subagent(conversation_id, id, state, Some(found), due_ms);
        }
        let begins = Event::TurnStarted {
            conversation_id: conversation_id.to_string(),
        };
        self.at(due_ms + THINKING_MS, conversation_id, begins);
        let start_ms = due_ms + 2 * THINKING_MS;
        self.reply(conversation_id, start_ms, data::SUBAGENTS_ANSWER);
    }

    fn end_subagent(
        &mut self,
        conversation_id: &str,
        subagent_id: &str,
        state: SubagentState,
        found: Option<&str>,
        due_ms: i64,
    ) {
        let event = Event::SubagentEnded {
            conversation_id: conversation_id.to_string(),
            subagent_id: subagent_id.to_string(),
            state,
            found: found.map(str::to_string),
        };
        self.at(due_ms, conversation_id, event);
    }

    /// The task that ends soon after its conversation opens.
    fn end_a_task(&mut self, world: &World, conversation_id: &str, now_ms: i64) {
        let runs = world.conv(conversation_id).is_some_and(|c| {
            conversation_id == data::TASKS_ID
                && c.tasks.iter().any(|t| t.id == data::ENDING_TASK_ID)
        });
        let ending = |s: &Scheduled| matches!(&s.event, Event::TaskEnded { task_id, .. } if task_id == data::ENDING_TASK_ID);
        if runs && !self.schedule.iter().any(ending) {
            self.end_task(conversation_id, data::ENDING_TASK_ID, now_ms + TASK_MS);
        }
    }

    fn end_task(&mut self, conversation_id: &str, task_id: &str, due_ms: i64) {
        let event = Event::TaskEnded {
            conversation_id: conversation_id.to_string(),
            task_id: task_id.to_string(),
        };
        self.at(due_ms, conversation_id, event);
    }

    /// The steps of a turn, with ids that start with `turn_id`. When the last of them ends.
    fn play(&mut self, conversation_id: &str, turn_id: &str, now_ms: i64, steps: &[Played]) -> i64 {
        let id = || conversation_id.to_string();
        let mut over_ms = now_ms;
        for (number, step) in steps.iter().enumerate() {
            let step_id = format!("{turn_id}/{number}");
            let began_ms = now_ms + step.at_ms;
            let ended_ms = began_ms + step.took_ms.unwrap_or_default();
            over_ms = over_ms.max(ended_ms);
            let began = Event::StepBegan {
                conversation_id: id(),
                step: step.work(&step_id),
            };
            let ended = Event::StepEnded {
                conversation_id: id(),
                step_id: step_id.clone(),
                failed: step.failed,
            };
            let rests = Event::StepRests {
                conversation_id: id(),
                step_id,
            };
            self.at(began_ms, conversation_id, began);
            self.at(ended_ms, conversation_id, ended);
            self.at(ended_ms + STAYS_MS, conversation_id, rests);
        }
        over_ms
    }

    /// The reply in word chunks from `start_ms`, then the end of the turn.
    /// A widget asked something. The bot answers in the chat and by writing the widget anew.
    fn widget_asked(&mut self, world: &mut World, conversation_id: &str, text: &str, now_ms: i64) {
        let answer = self.files.widget_asked(world, conversation_id, text);
        self.reply(conversation_id, now_ms + THINKING_MS, &answer);
    }

    fn reply(&mut self, conversation_id: &str, start_ms: i64, text: &str) {
        let said_ms = self.say(conversation_id, start_ms, text);
        let ended = Event::TurnEnded {
            conversation_id: conversation_id.to_string(),
        };
        self.at(said_ms + END_MS, conversation_id, ended);
    }

    /// What the bot says, in word chunks from `start_ms`. When it has said it.
    fn say(&mut self, conversation_id: &str, start_ms: i64, text: &str) -> i64 {
        let id = || conversation_id.to_string();
        self.at(
            start_ms,
            conversation_id,
            Event::Status {
                conversation_id: id(),
                text: WRITING.to_string(),
            },
        );
        let mut due_ms = start_ms;
        for chunk in text.split_inclusive(' ') {
            self.at(
                due_ms,
                conversation_id,
                Event::ReplyDelta {
                    conversation_id: id(),
                    text: chunk.to_string(),
                },
            );
            due_ms += CHUNK_MS;
        }
        due_ms
    }

    /// Puts the next request on screen. `false` when there is none.
    fn ask_next(&mut self, world: &mut World, conversation_id: &str) -> bool {
        let next = self.asks.get_mut(conversation_id).and_then(Vec::pop);
        let (Some(request), Some(conv)) = (next, world.conv_mut(conversation_id)) else {
            return false;
        };
        conv.status = None;
        conv.request = Some(request);
        true
    }

    fn after_answer(
        &mut self,
        conversation_id: String,
        now_ms: i64,
        status: &str,
        reply: &str,
    ) -> Vec<Event> {
        self.reply(&conversation_id, now_ms + THINKING_MS, reply);
        vec![Event::Status {
            conversation_id,
            text: status.to_string(),
        }]
    }
}

impl Backend for FixtureBackend {
    fn load(&mut self, now_ms: i64) -> World {
        let mut world = data::world(now_ms);
        if let Some(long) = world.conv_mut(data::LONG_ID) {
            let shown = long.items.len().saturating_sub(NEWEST);
            self.older = long.items.drain(..shown).collect();
            long.has_older = !self.older.is_empty();
        }
        self.files.show_all(&mut world);
        world
    }

    fn get_file(&mut self, conversation_id: &str, file_id: &str, chunks: Sender<Chunk>) {
        self.files.get(conversation_id, file_id, chunks);
    }

    fn file_came(&mut self, world: &mut World, conversation_id: &str, file_id: &str) {
        self.files.came(world, conversation_id, file_id);
    }

    fn transcriber(&mut self, _bot_id: &str, _voice: VoiceNote) -> Result<Transcriber, OrtziError> {
        Ok(Box::new(|| Ok(TRANSCRIPT.to_string())))
    }

    fn stager(
        &mut self,
        _bot_id: &str,
        attachments: Vec<Attachment>,
    ) -> Result<Stager, OrtziError> {
        let sent = self.files.sent.clone();
        Ok(Box::new(move |_| {
            let mut attached = Attached::default();
            for a in &attachments {
                let content = crate::files::content(a)?;
                let (mut file, picture) =
                    crate::files::file_ref(&a.name, &a.mime_type, content.clone());
                files::keep(&sent, &mut file, content);
                attached.files.push(file);
                attached.shown.extend(picture);
            }
            Ok(attached)
        }))
    }

    fn stopper(&mut self, conv: &Conv, task: &Task, now_ms: i64) -> Result<Stopper, OrtziError> {
        let due_ms = now_ms + STOP_MS;
        if conv.id == data::SUBAGENTS_ID {
            self.schedule.retain(|s| {
                !matches!(&s.event, Event::SubagentEnded { subagent_id, .. } if *subagent_id == task.id)
            });
            self.end_subagent(&conv.id, &task.id, SubagentState::Stopped, None, due_ms);
        } else {
            self.end_task(&conv.id, &task.id, due_ms);
        }
        Ok(Box::new(|| Ok(())))
    }

    fn take_unsent(
        &mut self,
        _world: &mut World,
        _conversation_id: &str,
        item_id: &str,
    ) -> Option<Unsent> {
        self.unsent.remove(item_id)
    }

    fn command(&mut self, world: &mut World, command: Command, now_ms: i64) -> Vec<Event> {
        match command {
            Command::Prompt {
                conversation_id,
                item_id,
                text,
                attached,
                ..
            } => {
                if self.refuses(&item_id, &text) {
                    if let Some(conv) = world.conv_mut(&conversation_id) {
                        conv.end_turn(now_ms);
                    }
                    self.refuse(world, &conversation_id, item_id, text, attached);
                    return Vec::new();
                }
                if slash::compresses(&text) {
                    let answered = Event::Ran {
                        conversation_id: conversation_id.clone(),
                        item_id,
                        answer: catalog::COMPRESSED.to_string(),
                    };
                    let over_ms = now_ms + COMPRESSING_MS;
                    self.at(over_ms, &conversation_id, answered);
                    let ended = Event::TurnEnded {
                        conversation_id: conversation_id.clone(),
                    };
                    self.at(over_ms, &conversation_id, ended);
                    return Vec::new();
                }
                if text.split_whitespace().next() == Some(catalog::ANSWERED) {
                    let event = Event::Ran {
                        conversation_id: conversation_id.clone(),
                        item_id,
                        answer: catalog::ANSWER.to_string(),
                    };
                    self.at(now_ms + THINKING_MS, &conversation_id, event);
                    let ended = Event::TurnEnded {
                        conversation_id: conversation_id.clone(),
                    };
                    self.at(now_ms + THINKING_MS, &conversation_id, ended);
                    return Vec::new();
                }
                if text.split_whitespace().next() == Some(FAILS) {
                    self.fail(&conversation_id, &item_id, &text, now_ms);
                    return Vec::new();
                }
                let bot = world.bot_name(&conversation_id);
                let (mut asks, plans) = asks::asked_for(&text, &item_id, &bot, now_ms);
                for (req_id, plan) in plans {
                    self.connections.insert(req_id, plan);
                }
                asks.reverse();
                self.asks.insert(conversation_id.clone(), asks);
                if self.ask_next(world, &conversation_id) {
                    return Vec::new();
                }
                if let Some(steps) = work::asked_for(&text) {
                    let (between_ms, between) = work::BETWEEN;
                    if steps.iter().any(|step| step.at_ms > between_ms) {
                        self.say(&conversation_id, now_ms + between_ms, between);
                    }
                    let over_ms = self.play(&conversation_id, &item_id, now_ms, &steps);
                    self.reply(&conversation_id, over_ms + THINKING_MS, work::AFTER);
                    return Vec::new();
                }
                self.reply(&conversation_id, now_ms + THINKING_MS, PROMPT_REPLY);
                Vec::new()
            }
            Command::Hidden {
                conversation_id,
                text,
                ..
            } => {
                self.widget_asked(world, &conversation_id, &text, now_ms);
                Vec::new()
            }
            Command::CreateSession {
                conversation_id, ..
            } => {
                self.reply(&conversation_id, now_ms + THINKING_MS, PROMPT_REPLY);
                Vec::new()
            }
            Command::Load { conversation_id } => {
                // As on a gateway: ahead of a command that he sends while a turn runs.
                let scope = Scope::Conversation(conversation_id.clone());
                world.catalogs.entry(scope).or_insert_with(catalog::catalog);
                self.end_a_task(world, &conversation_id, now_ms);
                self.end_subagents(world, &conversation_id, now_ms);
                Vec::new()
            }
            Command::LoadOlder { conversation_id } => {
                if conversation_id == data::LONG_ID
                    && let Some(long) = world.conv_mut(&conversation_id)
                {
                    let from = self.older.len().saturating_sub(OLDER_PAGE);
                    long.items.splice(..0, self.older.drain(from..));
                    long.has_older = !self.older.is_empty();
                }
                Vec::new()
            }
            Command::Steer {
                conversation_id,
                item_id,
                text,
                voice_seconds,
            } => {
                if self.refuses(&item_id, &text) {
                    if let Some(conv) = world.conv_mut(&conversation_id) {
                        conv.close_reply();
                        let body = ItemBody::User {
                            text: text.clone(),
                            steer: true,
                            voice_seconds,
                            files: Vec::new(),
                            not_sent: None,
                        };
                        conv.push_item(item_id.clone(), now_ms, body);
                    }
                    let attached = Attached::default();
                    self.refuse(world, &conversation_id, item_id, text, attached);
                    return Vec::new();
                }
                self.cancel(&conversation_id);
                self.reply(&conversation_id, now_ms + STEER_MS, STEER_REPLY);
                // As on a gateway: the bot hears it once what it does now is over.
                let status = world.conv(&conversation_id).and_then(|c| c.status.as_ref());
                let running = status.iter().flat_map(|s| &s.steps).filter(|s| s.runs());
                let mut events: Vec<Event> = running
                    .map(|step| Event::StepEnded {
                        conversation_id: conversation_id.clone(),
                        step_id: step.id().to_string(),
                        failed: false,
                    })
                    .collect();
                events.push(Event::SteerAccepted {
                    conversation_id,
                    item_id,
                    text,
                    voice_seconds,
                });
                events
            }
            Command::Stop { conversation_id } => {
                self.cancel(&conversation_id);
                Vec::new()
            }
            Command::AnswerApproval {
                conversation_id,
                decision: ApprovalDecision::Deny,
                ..
            } => self.after_answer(
                conversation_id,
                now_ms,
                "Continuing without the command",
                DENIED_REPLY,
            ),
            // The command that waited for his yes runs.
            Command::AnswerApproval {
                conversation_id,
                request_id,
                ..
            } if conversation_id == work::PUSH_ID => {
                self.reply(&conversation_id, now_ms + THINKING_MS, ALLOWED_REPLY);
                let ended = Event::StepEnded {
                    conversation_id: conversation_id.clone(),
                    step_id: request_id.clone(),
                    failed: false,
                };
                self.at(now_ms + THINKING_MS / 2, &conversation_id, ended);
                vec![Event::StepBegan {
                    conversation_id,
                    step: work::push(&request_id),
                }]
            }
            Command::AnswerApproval {
                conversation_id, ..
            } => self.after_answer(
                conversation_id,
                now_ms,
                "Running the command",
                ALLOWED_REPLY,
            ),
            Command::AnswerQuestion {
                conversation_id, ..
            }
            | Command::AnswerSecret {
                conversation_id, ..
            } if self.ask_next(world, &conversation_id) => Vec::new(),
            Command::AnswerQuestion {
                conversation_id, ..
            }
            | Command::AnswerSecret {
                conversation_id, ..
            } => self.after_answer(conversation_id, now_ms, "Continuing", ANSWERED_REPLY),
            Command::AnswerConnection {
                conversation_id,
                skip: true,
                ..
            } => {
                self.cancel(&conversation_id);
                if self.ask_next(world, &conversation_id) {
                    Vec::new()
                } else {
                    self.after_answer(conversation_id, now_ms, "Continuing", ANSWERED_REPLY)
                }
            }
            Command::AnswerConnection {
                conversation_id,
                request_id,
                skip: false,
                ..
            } => {
                self.cancel(&conversation_id);
                let Some(plan) = self.connections.get_mut(&request_id) else {
                    return Vec::new();
                };
                if let Some(failed) = plan.fail_once.take() {
                    let event = Event::ConnectionChanged {
                        conversation_id: conversation_id.clone(),
                        request: Some(failed),
                        receipt: None,
                    };
                    self.at(now_ms + CONNECT_MS, &conversation_id, event);
                } else {
                    let receipt = plan.receipt.clone();
                    let next = self
                        .asks
                        .get_mut(&conversation_id)
                        .and_then(Vec::pop);
                    let done = next.is_none();
                    let event = Event::ConnectionChanged {
                        conversation_id: conversation_id.clone(),
                        request: next,
                        receipt: Some(receipt),
                    };
                    self.at(now_ms + CONNECT_MS, &conversation_id, event);
                    if done {
                        self.reply(
                            &conversation_id,
                            now_ms + CONNECT_MS + THINKING_MS,
                            ANSWERED_REPLY,
                        );
                    }
                }
                Vec::new()
            }
            Command::ShowPicture {
                conversation_id,
                file_id,
            } => {
                self.files.show(world, &conversation_id, &file_id);
                let came = Event::FileCame {
                    conversation_id: conversation_id.clone(),
                    file_id,
                };
                self.at(now_ms + PICTURE_MS, &conversation_id, came);
                Vec::new()
            }
            // The core keeps the queue of the fixture, and runs it.
            Command::ResumeQueue { conversation_id } => {
                vec![Event::QueueResumed { conversation_id }]
            }
            // The made-up times stay ahead of the clock.
            Command::RefreshQuota => {
                let bots = world.bots.iter().map(|bot| bot.id.as_str());
                world.quotas = plans::quotas(bots, now_ms);
                Vec::new()
            }
            Command::Wake
            | Command::RetryConnection
            | Command::Pause
            | Command::Resume
            | Command::Queue { .. }
            | Command::EditQueued { .. }
            | Command::RemoveQueued { .. }
            | Command::SetModel { .. }
            | Command::ConfirmModel { .. }
            | Command::SetArchived { .. }
            | Command::SetUnread { .. }
            // The core has set them already, and nothing here refuses a setting.
            | Command::SetApproval { .. }
            | Command::ReadApprovalMode { .. } => Vec::new(),
            Command::ReadCatalog { scope } => {
                world.catalogs.entry(scope).or_insert_with(catalog::catalog);
                Vec::new()
            }
            Command::SearchMessages { number, query } => {
                let hits = self.said(world, &Words::new(&query));
                self.at(now_ms + SAID_MS, "", Event::Said { number, hits });
                Vec::new()
            }
            // Nothing refuses a level here, so it is taken, and remembered, as it is chosen.
            Command::SetEffort {
                conversation_id,
                effort,
            } => {
                let model_id = world.conv(&conversation_id).map(|c| c.model_id.clone());
                if let Some(model_id) = model_id.filter(|id| !id.is_empty()) {
                    world.prefs.efforts.insert(model_id, effort);
                }
                Vec::new()
            }
        }
    }

    fn refusal(&self, model_id: &str) -> Option<&'static str> {
        data::refusal(model_id)
    }

    fn next_due_ms(&self) -> Option<i64> {
        self.schedule.first().map(|s| s.due_ms)
    }

    fn take_due(&mut self, due_ms: i64) -> Vec<Event> {
        let count = self.schedule.partition_point(|s| s.due_ms <= due_ms);
        self.schedule.drain(..count).map(|s| s.event).collect()
    }

    fn is_fixture(&self) -> bool {
        true
    }
}
