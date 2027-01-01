//! What the core knows. The view models are projections of this.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::chat_files;
use crate::held::Held;
use crate::picture::Picture;
use crate::project;
use crate::quota::Quotas;
use crate::said::Search;
use crate::slash::{Catalog, Scope};
use crate::steps::{Doing, Worked};
use crate::view::*;

pub(crate) struct Bot {
    pub id: String,
    pub name: String,
    pub face: Face,
    /// The content of the picture that `face.image` names.
    pub picture: Option<Arc<Picture>>,
    /// The bot chat.
    pub chat_id: String,
}

impl Bot {
    /// Takes a picture for its face.
    pub fn show(&mut self, picture: Option<Arc<Picture>>) {
        self.face.image = picture.as_ref().map(|p| p.id.clone());
        self.picture = picture;
    }
}

pub(crate) struct Project {
    pub id: String,
    pub bot_id: String,
    pub name: String,
}

pub(crate) struct Model {
    pub id: String,
    pub name: String,
    pub provider: String,
    /// The id of its provider as the gateway groups them.
    pub group: String,
    /// The other names of that provider.
    pub spellings: Vec<String>,
    /// The levels it offers, from the least to the most. Empty: it has no effort setting.
    pub efforts: Vec<Effort>,
    pub price: Option<ModelPrice>,
}

/// A model that the picker of a bot offers.
pub(crate) struct Offer {
    pub model_id: String,
    /// False: only a search finds it.
    pub shown: bool,
}

impl Model {
    /// The level a new session starts with: high where the model offers it, else the nearest
    /// below it, else the least it offers.
    pub fn usual_effort(&self) -> Effort {
        let below = self.efforts.iter().rev().find(|e| **e <= Effort::High);
        let nearest = below.or_else(|| self.efforts.first());
        nearest.copied().unwrap_or(Effort::High)
    }

    /// The offered level that is the fewest steps of the scale away. Of two as near, the lower.
    pub fn nearest_effort(&self, wanted: Effort) -> Option<Effort> {
        let step = |effort: Effort| Effort::ALL.iter().position(|e| *e == effort).unwrap_or(0);
        let away = |effort: &&Effort| (step(**effort).abs_diff(step(wanted)), step(**effort));
        self.efforts.iter().min_by_key(away).copied()
    }
}

/// A finder result outside the lists, such as a session archived long ago.
pub(crate) struct OtherResult {
    pub bot_id: String,
    pub title: String,
    pub path: String,
    pub time_ms: i64,
    pub reason: String,
}

pub(crate) struct Conv {
    pub id: String,
    pub bot_id: String,
    pub kind: ConversationKind,
    pub project_id: Option<String>,
    pub title: String,
    /// Time of the last message or turn end.
    pub updated_ms: i64,
    pub items: Vec<Item>,
    /// Set while a turn runs.
    pub status: Option<Doing>,
    pub queue: Queue,
    pub request: Option<Request>,
    pub model_id: String,
    /// The provider that the gateway last named for `model_id`, as it spells it. It counts where
    /// the model is not listed.
    pub provider: Option<String>,
    pub effort: Effort,
    pub unread: bool,
    pub archived: bool,
    /// `None`: it cannot be pinned, as a bot chat, or with a gateway that has no pins.
    pub pinned: Option<bool>,
    pub unread_before_archive: bool,
    /// Above zero for a session created here. The newest has the highest.
    pub created: u64,
    pub first_new_item_id: Option<String>,
    pub revision: u64,
    /// `items` is what the conversation holds. Until then there is no snapshot to give.
    pub loaded: bool,
    /// `items` is only the newest of what it holds: the rest is being read.
    pub partial: bool,
    /// There are older items than the first of `items` to be had.
    pub has_older: bool,
    /// He has seen the replies up to this time, so that the first newer one can be named.
    /// None: not known, as after he marked it unread.
    pub seen_ms: Option<i64>,
    /// What he sent that waits behind a voice note: it shows after `items` until its turn.
    pub held: Vec<Item>,
    /// The same for what he queued: it shows after the queue.
    pub held_queued: Vec<QueuedMessage>,
    /// The preview of a conversation whose items are not loaded.
    pub stored_preview: String,
    /// What runs in the background for it, the oldest first.
    pub tasks: Vec<Task>,
    /// Subagents of its bot run for it: it works, also when its turn is over.
    pub subagents_run: bool,
    /// Its marks are the ones that were kept on the device: the gateway has not said them yet.
    pub unsaid: bool,
}

impl Conv {
    pub fn mark(&self) -> Mark {
        if self.request.is_some() {
            Mark::NeedsYou
        } else if self.status.is_some() || self.subagents_run {
            Mark::Working
        } else if self.unread {
            Mark::Unread
        } else {
            Mark::None
        }
    }

    pub fn archive_state(&self) -> Archive {
        let reason = if self.archived {
            None
        } else if self.kind == ConversationKind::BotChat {
            Some("A bot chat stays")
        } else if self.request.is_some() {
            Some("It waits for your answer")
        } else if self.status.is_some() || self.subagents_run {
            Some("Working. Stop it first")
        } else if self.unsaid {
            // It may be at work.
            Some("Waiting for the gateway")
        } else {
            None
        };
        Archive {
            archived: self.archived,
            allowed: !self.archived && reason.is_none(),
            reason: reason.map(str::to_string),
        }
    }

    pub fn pin_state(&self) -> Pin {
        Pin {
            pinned: self.pinned == Some(true),
            allowed: !self.archived && self.pinned.is_some(),
        }
    }

    pub fn is_streaming(item: &Item) -> bool {
        matches!(
            item.body,
            ItemBody::Reply {
                streaming: true,
                ..
            }
        )
    }

    pub fn close_reply(&mut self) {
        if let Some(Item {
            body: ItemBody::Reply { streaming, .. },
            ..
        }) = self.items.iter_mut().rev().find(|i| Self::is_streaming(i))
        {
            *streaming = false;
        }
    }

    pub fn push_item(&mut self, id: String, now_ms: i64, body: ItemBody) {
        self.updated_ms = now_ms;
        self.items.push(Item {
            id,
            time_ms: now_ms,
            body,
        });
    }

    /// One of its subagents is over: it leaves the tasks, and its row says how it went.
    pub fn end_subagent(
        &mut self,
        id: &str,
        state: SubagentState,
        found: Option<String>,
        now_ms: i64,
    ) {
        self.tasks.retain(|task| task.id != id);
        let bodies = self.items.iter_mut().map(|item| &mut item.body);
        for body in bodies {
            let ItemBody::Subagents { subagents, .. } = body else {
                continue;
            };
            let Some(one) = subagents.iter_mut().find(|one| one.id == id) else {
                continue;
            };
            one.state = state;
            one.ended_ms = Some(now_ms);
            one.found = found;
            self.subagents_run = subagents.iter().any(|s| s.state == SubagentState::Running);
            *body = project::subagents(std::mem::take(subagents));
            return;
        }
    }

    /// Starts the status line, or changes what it says while no step runs.
    pub fn set_status(&mut self, now_ms: i64, text: &str) {
        let status = self.status.get_or_insert_with(|| Doing::since(now_ms));
        status.say(text);
    }

    /// The turn is over: a quiet line keeps what it did.
    /// Returns the id of the turn's "Worked" line, when it has one.
    pub fn end_turn(&mut self, now_ms: i64) -> Option<String> {
        self.close_reply();
        let mut doing = self.status.take()?;
        for work in doing.steps.iter_mut().filter(|work| work.runs()) {
            work.end(now_ms, None, false);
        }
        let last_step_ms = doing.steps.last().and_then(|work| work.step.ended_ms);
        let his = |item: &Item| matches!(item.body, ItemBody::User { steer: false, .. });
        let from = self.items.iter().rposition(his).unwrap_or(0);
        let worked = Worked {
            steps: doing.steps,
            took_ms: Some(now_ms - doing.started_at_ms),
            whole: true,
            replied: self.items.last().is_some_and(|item| {
                matches!(item.body, ItemBody::Reply { .. }) && Some(item.time_ms) >= last_step_ms
            }),
        };
        worked.put(&mut self.items, from)
    }
}

pub(crate) struct World {
    pub connection: Connection,
    /// The roster is the first one of a start: the rest of its listing is still to come.
    pub partial_roster: bool,
    pub bots: Vec<Bot>,
    /// The bots that he pinned, in his order. It may name bots that are not there.
    pub pinned: Vec<String>,
    pub projects: Vec<Project>,
    /// The content of the pictures of the messages.
    pub held: Held,
    pub convs: Vec<Conv>,
    /// Every model that is known by name.
    pub models: Vec<Model>,
    /// What each bot offers, in its order. Empty: every bot offers all of `models`.
    pub bot_offers: HashMap<String, Vec<Offer>>,
    /// What the device keeps of his choices of models.
    pub prefs: ModelPrefs,
    /// The models that he used on this gateway lately. Empty when it knows of none.
    pub used_model_ids: Vec<String>,
    /// The model of the conversation that the models were last listed for. It is part of the list
    /// that the core makes, so his first edit takes it along.
    pub listed_in_use: Option<String>,
    /// Conversation id → the id of its card, while he holds it folded to its title. It is not
    /// stored.
    pub folded: HashMap<String, String>,
    /// Conversation id → the sentence on his choice there that was not taken.
    pub refused: HashMap<String, String>,
    /// Conversation id → what the gateway asks about a model that he picked there.
    pub questions: HashMap<String, Question>,
    /// Conversation id → a turn that ran on another model than the one the session holds.
    pub fallbacks: HashMap<String, Fallback>,
    pub default_model_id: String,
    /// The bots whose default is not `default_model_id`.
    pub bot_model_ids: HashMap<String, String>,
    /// Newest first, at most three.
    pub recent_places: Vec<PlaceRef>,
    pub other_results: Vec<OtherResult>,
    pub next_id: u64,
    /// Grows each time something that a draft shows and the roster does not is read anew: the
    /// models and the defaults, the approval mode of a bot, and the skills.
    pub models_listed: u64,
    /// The skills and commands of each session and bot, once read.
    pub catalogs: HashMap<Scope, Catalog>,
    /// Bot id → its approval mode, once read. Never `Ask`.
    pub approval_modes: HashMap<String, Approval>,
    /// Conversation id → whether its own switch is on, so that it runs without asking, once read.
    pub unasked: HashMap<String, bool>,
    pub quotas: Quotas,
    /// What the finder looks for in the messages.
    pub said: Search,
    /// (conversation, row) that a backend saw come live, until `Conversation::came` takes it.
    pub came: Vec<(String, String)>,
}

/// A conversation whose last turn ran on another model than the one its session holds.
pub(crate) struct Fallback {
    /// The model that the session holds, which did not answer.
    pub held_id: String,
    pub line: String,
    /// Nobody said who served the model that ran, and more than one provider offers it.
    pub unsure: bool,
}

/// What the gateway asks before it takes a model that he picked.
pub(crate) struct Question {
    pub model_id: String,
    pub provider: Option<String>,
    pub effort: Option<Effort>,
    pub text: String,
    /// What says yes to it: the change, with the gateway's token in it.
    pub payload: serde_json::Value,
    /// He moved on without a yes. The same question does not come back by itself.
    pub dropped: bool,
}

pub(crate) const RECENT: usize = 3;
/// How many models of each provider the first-time list takes when nothing was used.
const FIRST_KEPT: usize = 3;

pub(crate) fn remember<T: PartialEq>(recent: &mut Vec<T>, value: T) {
    recent.retain(|v| *v != value);
    recent.insert(0, value);
    recent.truncate(RECENT);
}

impl World {
    /// The name of the bot whose conversation this is.
    pub fn bot_name(&self, conversation_id: &str) -> String {
        let bot_id = self.conv(conversation_id).map(|c| &c.bot_id);
        let bot = self.bots.iter().find(|b| Some(&b.id) == bot_id);
        bot.map(|b| b.name.clone()).unwrap_or_default()
    }

    /// Whether the message starts with a skill or a command of the session.
    pub fn starts_a_command(&self, conversation_id: &str, text: &str) -> bool {
        let scope = Scope::Conversation(conversation_id.to_string());
        self.catalogs.get(&scope).is_some_and(|c| c.knows(text))
    }

    pub fn mint(&mut self, prefix: &str) -> String {
        self.next_id += 1;
        format!("{prefix}{}", self.next_id)
    }

    /// None of the bot's chats asks before a risky action.
    pub fn bot_is_off(&self, bot_id: &str) -> bool {
        self.approval_modes.get(bot_id) == Some(&Approval::Off)
    }

    pub fn conv(&self, id: &str) -> Option<&Conv> {
        self.convs.iter().find(|c| c.id == id)
    }

    /// The picture of a bot or of a message by this id, if its content is held.
    pub fn picture(&mut self, id: &str) -> Option<Arc<Picture>> {
        let mut bots = self.bots.iter().filter_map(|b| b.picture.as_ref());
        let shown = bots.find(|p| p.id == id).cloned();
        shown.or_else(|| self.held.get(id))
    }

    /// Lets go of the pictures that no conversation shows any more.
    pub fn drop_pictures(&mut self) {
        let items = self.convs.iter().flat_map(|conv| &conv.items);
        let shown = items.flat_map(chat_files::images_of).collect();
        self.held.keep_only(&shown);
    }

    pub fn conv_mut(&mut self, id: &str) -> Option<&mut Conv> {
        self.convs.iter_mut().find(|c| c.id == id)
    }

    pub fn bot(&self, id: &str) -> Option<&Bot> {
        self.bots.iter().find(|b| b.id == id)
    }

    /// Two bots can have a project with the same id: a folder is a folder for both.
    pub fn project(&self, bot_id: &str, id: &str) -> Option<&Project> {
        self.projects
            .iter()
            .find(|p| p.bot_id == bot_id && p.id == id)
    }

    pub fn model(&self, id: &str) -> Option<&Model> {
        self.models.iter().find(|m| m.id == id)
    }

    /// The models that the picker of a bot offers, in its order, and whether each shows without a
    /// search. With no bot, or one whose list is not known, those of every bot. The model
    /// `in_use` shows too.
    pub fn offered(&self, bot_id: Option<&str>, in_use: Option<&str>) -> Vec<(&Model, bool)> {
        let mut offered: Vec<(&Model, bool)> = match bot_id.and_then(|b| self.bot_offers.get(b)) {
            Some(offers) => offers
                .iter()
                .filter_map(|o| Some((self.model(&o.model_id)?, o.shown)))
                .collect(),
            None if self.bot_offers.is_empty() => self.models.iter().map(|m| (m, true)).collect(),
            None => {
                let mut shown = HashMap::new();
                for offer in self.bot_offers.values().flatten() {
                    *shown.entry(offer.model_id.as_str()).or_insert(false) |= offer.shown;
                }
                self.models
                    .iter()
                    .filter_map(|m| Some((m, *shown.get(m.id.as_str())?)))
                    .collect()
            }
        };
        if let Some(id) = in_use {
            match offered.iter_mut().find(|(m, _)| m.id == id) {
                Some(found) => found.1 = true,
                None => offered.extend(self.model(id).map(|m| (m, true))),
            }
        }
        offered
    }

    /// The list that he keeps. Until he edits it, the core makes one: what he used lately, or
    /// the first three of each provider when the gateway knows of no use.
    pub fn kept_models(&self) -> HashSet<&str> {
        if let Some(kept) = &self.prefs.kept {
            return kept.iter().map(String::as_str).collect();
        }
        let used = self.used_model_ids.iter().map(String::as_str);
        let mut kept: HashSet<&str> = used.filter(|id| self.model(id).is_some()).collect();
        if kept.is_empty() {
            kept = self.first_of_each_provider();
        }
        kept
    }

    fn first_of_each_provider(&self) -> HashSet<&str> {
        let bots: Vec<Option<&str>> = match self.bot_offers.is_empty() {
            true => vec![None],
            false => self.bot_offers.keys().map(|b| Some(b.as_str())).collect(),
        };
        let mut first = HashSet::new();
        for bot in bots {
            let mut taken: HashMap<&str, usize> = HashMap::new();
            for (model, _) in self.offered(bot, None).into_iter().filter(|o| o.1) {
                let count = taken.entry(model.group.as_str()).or_default();
                *count += 1;
                if *count <= FIRST_KEPT {
                    first.insert(model.id.as_str());
                }
            }
        }
        first
    }

    /// The effort that he last used with a model, when the model still offers it.
    pub fn remembered(&self, model_id: &str) -> Option<Effort> {
        let effort = *self.prefs.efforts.get(model_id)?;
        let model = self.model(model_id)?;
        model.efforts.contains(&effort).then_some(effort)
    }

    /// The question that he has not answered or left behind.
    pub fn question(&self, conversation_id: &str) -> Option<&Question> {
        let question = self.questions.get(conversation_id);
        question.filter(|question| !question.dropped)
    }

    /// He chose or wrote something in a conversation: what was said on his last choice is over.
    pub fn moved_on(&mut self, conversation_id: &str) {
        self.refused.remove(conversation_id);
        if let Some(question) = self.questions.get_mut(conversation_id) {
            question.dropped = true;
        }
    }

    /// Says that a choice of his in a conversation was not taken. `what`: "model x", "effort Max".
    /// The sentence that is there stands until his next choice or message.
    pub fn say_not_taken(&mut self, conversation_id: &str, what: &str, reason: Option<&str>) {
        let sentence = match reason {
            Some(reason) => format!("The gateway refused the {what}: {reason}."),
            None => format!("The {what} was not changed."),
        };
        self.refused
            .entry(conversation_id.to_string())
            .or_insert(sentence);
    }

    /// The effort that a new session with a model starts with. `None` without an effort setting.
    pub fn start_effort(&self, model_id: &str) -> Option<Effort> {
        let model = self.model(model_id)?;
        if model.efforts.is_empty() {
            return None;
        }
        Some(
            self.remembered(model_id)
                .unwrap_or_else(|| model.usual_effort()),
        )
    }

    /// The effort that a conversation gets with a model that it changes to: the remembered one,
    /// else its own if the model offers it, else the nearest one. `None` without an effort
    /// setting.
    pub fn switched_effort(&self, model_id: &str, current: Effort) -> Option<Effort> {
        let model = self.model(model_id)?;
        self.remembered(model_id)
            .or_else(|| model.nearest_effort(current))
    }

    pub fn default_model(&self, bot_id: &str) -> &str {
        self.bot_model_ids
            .get(bot_id)
            .unwrap_or(&self.default_model_id)
    }
}
