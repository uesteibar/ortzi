//! What a turn waits for him with. The gateway asks in two forms: a prompt, which an event brings and
//! a call answers, and a request of its own, which is answered by the response to it. Here both
//! become one thing, with the card that shows it and the way that its answer goes back.
//!
//! What cannot be read becomes a card that says so. Ortzi does not answer it, so another client can.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::wire::{PendingPrompt, Question};
use super::{ALLOW_ONCE, ALLOW_SESSION, DENY};
use crate::view::{ApprovalDecision, QuestionStep, Request, SecretKind};

/// The kind of a prompt that is a question. Every other one is an approval.
const CLARIFY: &str = "clarify";
/// What the gateway puts in place of a command when a tool wants to write to a guarded file.
const GUARDED_WRITE: &str = "<write to ";
const SCHEDULE: &str = "schedule";
const SCHEDULE_EDIT: &str = "schedule_edit";
/// The unchanged lines that show around a change of a file, and what stands for the others.
const CONTEXT_LINES: usize = 3;
const LEFT_OUT: &str = "  ⋯";

/// What only the desktop app of Hermes can do: it reads or steers its own windows, or acts on the
/// computer that it runs on.
const FOR_THE_DESKTOP_APP: [&str; 13] = [
    "device.authorize",
    "device.cancel",
    "device.exec",
    "device.release",
    "plugin.request",
    "preview.act",
    "preview.read",
    "setup_beat",
    "terminal.read",
    "theme.apply",
    "theme.pick",
    "tour",
    "window.read",
];

pub(crate) fn is_for_the_desktop_app(method: &str) -> bool {
    FOR_THE_DESKTOP_APP.contains(&method)
}

/// A request of the gateway's own, as its frame has it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct OpenRequest {
    pub id: String,
    pub method: String,
    pub params: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Asked {
    pub id: String,
    what: What,
}

#[derive(Debug, Clone, PartialEq)]
enum What {
    Approval {
        purpose: Purpose,
        command: String,
        reason: String,
        choices: Vec<ApprovalDecision>,
        /// The numbers of the jobs that it is about.
        jobs: Vec<u64>,
    },
    Question(Question),
    /// Questions that are answered one after another, and those that have an answer.
    Questions(Vec<Question>, HashSet<String>),
    Secret {
        kind: SecretKind,
        /// What the kind is asked for: the name of the password manager.
        of: String,
        detail: String,
        prompt: String,
    },
    Login {
        site: String,
    },
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Purpose {
    Command,
    File,
    Job,
    JobChange,
    Other,
}

/// How an answer goes back.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Way {
    /// A call that names the prompt, and the jobs that it is about.
    Prompt { jobs: Vec<u64> },
    /// The answer to one of the questions of a request.
    Lock {
        request_id: String,
        question_id: String,
    },
    /// The response to the request.
    Response,
}

#[derive(Default, Deserialize)]
struct KeyParams {
    env_var: String,
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    metadata: Option<KeyMetadata>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KeyMetadata {
    help: Option<String>,
}

#[derive(Deserialize)]
struct SudoParams {
    command: String,
}

#[derive(Deserialize)]
struct UnlockParams {
    display_name: String,
}

#[derive(Deserialize)]
struct CodeParams {
    site: Option<String>,
    hint: Option<String>,
}

#[derive(Deserialize)]
struct LoginParams {
    origin: String,
}

#[derive(Deserialize)]
struct QuestionsParams {
    questions: Vec<Question>,
    #[serde(default)]
    answers: Option<HashMap<String, Value>>,
}

fn read<T: DeserializeOwned>(params: &Value) -> Option<T> {
    T::deserialize(params).ok()
}

/// The texts that say something, one below another.
fn lines<'a>(texts: impl IntoIterator<Item = Option<&'a str>>) -> String {
    let texts = texts.into_iter().flatten().map(str::trim);
    texts
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

impl Asked {
    pub fn by_prompt(prompt: PendingPrompt) -> Self {
        let id = prompt.prompt_id.clone();
        let what = if prompt.kind == CLARIFY {
            question(prompt)
        } else {
            approval(prompt)
        };
        Self {
            id,
            what: what.unwrap_or(What::Unsupported),
        }
    }

    pub fn by_request(request: OpenRequest) -> Self {
        let params = &request.params;
        let secret = |kind, of: &str, detail: &str, prompt| What::Secret {
            kind,
            of: of.to_string(),
            detail: detail.to_string(),
            prompt,
        };
        let what = match request.method.as_str() {
            "secret" => read(params).map(|asked: KeyParams| {
                let help = asked.metadata.and_then(|m| m.help);
                let prompt = lines([asked.prompt.as_deref(), help.as_deref()]);
                secret(SecretKind::Key, "", &asked.env_var, prompt)
            }),
            "sudo" => read(params).map(|asked: SudoParams| {
                secret(SecretKind::Sudo, "", &asked.command, String::new())
            }),
            "vault.unlock_prompt" => read(params).map(|asked: UnlockParams| {
                secret(SecretKind::Unlock, &asked.display_name, "", String::new())
            }),
            "vault.code" => read(params).map(|asked: CodeParams| {
                let site = asked.site.unwrap_or_default();
                let hint = asked.hint.unwrap_or_default();
                secret(SecretKind::Code, "", &site, hint)
            }),
            "vault.save_login" => {
                read(params).map(|asked: LoginParams| What::Login { site: asked.origin })
            }
            "clarify" => read(params)
                .filter(|asked: &QuestionsParams| !asked.questions.is_empty())
                .map(|asked| {
                    let answered = asked.answers.unwrap_or_default().into_keys().collect();
                    What::Questions(asked.questions, answered)
                }),
            _ => None,
        };
        Self {
            id: request.id,
            what: what.unwrap_or(What::Unsupported),
        }
    }

    /// Something waits, and the gateway did not say what.
    pub fn unknown(id: String) -> Self {
        Self {
            id,
            what: What::Unsupported,
        }
    }

    /// The card, or nothing when all of it is among what is settled.
    pub fn card(
        &self,
        bot_name: &str,
        settled: &HashSet<String>,
        before: Option<&Request>,
        now_ms: i64,
    ) -> Option<Request> {
        if settled.contains(&self.id) {
            return None;
        }
        let place = match &self.what {
            What::Questions(questions, answered) => {
                Some(questions.iter().position(|question| {
                    !answered.contains(&question.qid) && !settled.contains(&self.id_of(question))
                })?)
            }
            _ => None,
        };
        let id = match (&self.what, place) {
            (What::Questions(questions, _), Some(place)) => self.id_of(&questions[place]),
            _ => self.id.clone(),
        };
        let since_ms = before
            .filter(|before| before.id() == id)
            .map_or(now_ms, Request::since_ms);
        let ask = |question: &Question, step| Request::Question {
            id: id.clone(),
            title: question.question.clone(),
            choices: question.choices.clone().unwrap_or_default(),
            multi_select: question.multi_select,
            step,
            since_ms,
        };
        Some(match &self.what {
            What::Approval {
                purpose,
                command,
                reason,
                choices,
                ..
            } => Request::Approval {
                id: id.clone(),
                title: purpose.title(bot_name),
                command: command.clone(),
                reason: reason.clone(),
                choices: choices.clone(),
                since_ms,
            },
            What::Question(question) => ask(question, None),
            What::Questions(questions, _) => {
                let place = place.unwrap_or_default();
                let step = (questions.len() > 1).then_some(QuestionStep {
                    number: place as u32 + 1,
                    count: questions.len() as u32,
                });
                ask(&questions[place], step)
            }
            What::Secret {
                kind,
                of,
                detail,
                prompt,
            } => Request::Secret {
                id: id.clone(),
                title: match kind {
                    SecretKind::Key => format!("{bot_name} needs an API key"),
                    SecretKind::Sudo => format!("{bot_name} needs the sudo password"),
                    SecretKind::Unlock => format!("Unlock {of}"),
                    SecretKind::Code => format!("{bot_name} needs a one-time code"),
                },
                kind: *kind,
                detail: detail.clone(),
                prompt: prompt.clone(),
                since_ms,
            },
            What::Login { site } => Request::Login {
                id: id.clone(),
                title: format!("{bot_name} wants to save a login"),
                site: site.clone(),
                since_ms,
            },
            What::Unsupported => Request::Unsupported {
                id: id.clone(),
                title: format!("{bot_name} is waiting for you"),
                since_ms,
            },
        })
    }

    /// The id of the card of one of its questions.
    fn id_of(&self, question: &Question) -> String {
        format!("{}/{}", self.id, question.qid)
    }

    /// The way back for the answer to the card with this id.
    pub fn way(&self, card_id: &str) -> Way {
        match &self.what {
            What::Approval { jobs, .. } => Way::Prompt { jobs: jobs.clone() },
            What::Question(_) => Way::Prompt { jobs: Vec::new() },
            What::Questions(questions, _) => questions
                .iter()
                .find(|question| self.id_of(question) == card_id)
                .map_or(Way::Response, |question| Way::Lock {
                    request_id: self.id.clone(),
                    question_id: question.qid.clone(),
                }),
            What::Secret { .. } | What::Login { .. } | What::Unsupported => Way::Response,
        }
    }
}

impl Purpose {
    fn title(self, bot_name: &str) -> String {
        match self {
            Purpose::Command => format!("{bot_name} wants to run a command"),
            Purpose::File => format!("{bot_name} wants to edit a file"),
            Purpose::Job => format!("{bot_name} wants to schedule a job"),
            Purpose::JobChange => format!("{bot_name} wants to change a job"),
            Purpose::Other => format!("{bot_name} asks for your approval"),
        }
    }
}

fn question(prompt: PendingPrompt) -> Option<What> {
    Some(What::Question(Question {
        qid: String::new(),
        question: prompt.question.filter(|text| !text.trim().is_empty())?,
        choices: prompt.choices,
        multi_select: prompt.multi_select,
    }))
}

fn approval(prompt: PendingPrompt) -> Option<What> {
    let command = prompt.command.unwrap_or_default();
    let edits_a_file =
        prompt.edit.is_some() || prompt.file_diff.is_some() || command.starts_with(GUARDED_WRITE);
    let purpose = match prompt.approval_kind.as_deref() {
        _ if edits_a_file => Purpose::File,
        None => Purpose::Command,
        Some(SCHEDULE) => Purpose::Job,
        Some(SCHEDULE_EDIT) => Purpose::JobChange,
        Some(_) => Purpose::Other,
    };
    let shown = if let Some(edit) = &prompt.edit {
        let new = edit.new_text.as_deref().unwrap_or_default();
        let old = edit.old_text.as_deref().unwrap_or_default();
        format!("{}\n{}", edit.path, changed_lines(old, new))
    } else if let Some(file) = &prompt.file_diff {
        format!("{}\n{}", file.path, file.diff)
    } else if !prompt.jobs.is_empty() {
        let jobs = prompt.jobs.iter();
        jobs.map(|job| lines([Some(job.name.as_str()), Some(job.summary.as_str())]))
            .collect::<Vec<_>>()
            .join("\n\n")
    } else if let Some(file) = command.strip_prefix(GUARDED_WRITE) {
        file.strip_suffix('>').unwrap_or(file).to_string()
    } else {
        command
    };
    // He is never asked to allow something that the card does not say.
    if shown.trim().is_empty() {
        return None;
    }
    let offered = prompt.choices.as_deref();
    let offers = |choice: &str| match offered {
        Some(offered) => offered.iter().any(|one| one == choice),
        None => choice != ALLOW_SESSION,
    };
    let known = [
        (DENY, ApprovalDecision::Deny),
        (ALLOW_SESSION, ApprovalDecision::AllowSession),
        (ALLOW_ONCE, ApprovalDecision::AllowOnce),
    ];
    let choices: Vec<_> = known
        .into_iter()
        .filter_map(|(name, decision)| offers(name).then_some(decision))
        .collect();
    if choices.is_empty() {
        return None;
    }
    Some(What::Approval {
        purpose,
        command: shown,
        reason: prompt.description.unwrap_or_default(),
        choices,
        jobs: prompt.jobs.iter().map(|job| job.index).collect(),
    })
}

/// What changes between two texts, from the first line that differs to the last one, with a few
/// lines around it.
fn changed_lines(old: &str, new: &str) -> String {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let same = |pair: &(&&str, &&str)| pair.0 == pair.1;
    let head = old.iter().zip(&new).take_while(same).count();
    let shorter = old.len().min(new.len()) - head;
    let tail = old.iter().rev().zip(new.iter().rev());
    let tail = tail.take_while(same).count().min(shorter);
    let first = head.saturating_sub(CONTEXT_LINES);
    let end = old.len() - tail;
    let last = (end + CONTEXT_LINES).min(old.len());

    let mut lines = Vec::new();
    if first > 0 {
        lines.push(LEFT_OUT.to_string());
    }
    let mut add = |sign: &str, some: &[&str]| {
        lines.extend(some.iter().map(|line| format!("{sign} {line}")));
    };
    add(" ", &old[first..head]);
    add("-", &old[head..end]);
    add("+", &new[head..new.len() - tail]);
    add(" ", &old[end..last]);
    if last < old.len() {
        lines.push(LEFT_OUT.to_string());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::changed_lines;

    #[test]
    fn a_change_shows_with_the_lines_around_it() {
        let numbers = |changed: &str| {
            let line = |n: u32| match n {
                6 => changed.to_string(),
                n => n.to_string(),
            };
            (1..=12)
                .map(line)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let around = |middle: &str| format!("  ⋯\n  3\n  4\n  5\n{middle}\n  7\n  8\n  9\n  ⋯");
        let cases = [
            (numbers("6"), numbers("six"), around("- 6\n+ six")),
            (numbers("6"), numbers(""), around("- 6")),
            (numbers(""), numbers("6"), around("+ 6")),
            (String::new(), "a\nb".into(), "+ a\n+ b".into()),
            ("a\na".into(), "a\na\na".into(), "  a\n  a\n+ a".into()),
        ];
        for (old, new, wanted) in cases {
            assert_eq!(changed_lines(&old, &new), wanted);
        }
    }
}
