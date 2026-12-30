//! Every request that a gateway can put to him, for a screen that is built without one: a message
//! such as `ask key` brings its card.

use crate::view::{ApprovalDecision, QuestionStep, Request, SecretKind};

const ASK: &str = "ask ";
/// More choices than a screen has room for.
const TALL: usize = 9;

/// The requests that `text` asks for. They come one after another.
pub(super) fn asked_for(text: &str, id: &str, bot: &str, now_ms: i64) -> Vec<Request> {
    let secret = |title: &str, kind, detail: &str, prompt: &str| Request::Secret {
        id: id.to_string(),
        title: title.to_string(),
        kind,
        detail: detail.to_string(),
        prompt: prompt.to_string(),
        since_ms: now_ms,
    };
    let question = |title: &str, choices: &[&str], multi_select, step| Request::Question {
        id: format!("{id}/{title}"),
        title: title.to_string(),
        choices: choices.iter().map(ToString::to_string).collect(),
        multi_select,
        step,
        since_ms: now_ms,
    };
    let step = |number| Some(QuestionStep { number, count: 3 });
    let request = match text.strip_prefix(ASK).map(str::trim) {
        Some("key") => secret(
            &format!("{bot} needs an API key"),
            SecretKind::Key,
            "EXAMPLE_API_KEY",
            "Enter value for EXAMPLE_API_KEY",
        ),
        Some("sudo") => secret(
            &format!("{bot} needs the sudo password"),
            SecretKind::Sudo,
            "sudo systemctl restart example.service",
            "",
        ),
        Some("unlock") => secret("Unlock Bitwarden", SecretKind::Unlock, "", ""),
        Some("code") => secret(
            &format!("{bot} needs a one-time code"),
            SecretKind::Code,
            "example.com",
            "",
        ),
        Some("login") => Request::Login {
            id: id.to_string(),
            title: format!("{bot} wants to save a login"),
            site: "https://example.com".to_string(),
            since_ms: now_ms,
        },
        Some("long") => question(
            "What should responders see in the alert?",
            &[
                "A fixed reason and a pointer to the stored conversation. No text from the user leaves the store.",
                "A redacted excerpt and the reason. This is faster to triage, but some private text can leave the store.",
            ],
            false,
            None,
        ),
        Some("tall") => {
            let steps: Vec<String> = (1..=TALL).map(|n| {
                format!("Step {n}. Move this part first, run its checks, and leave the other parts as they are until it is done.")
            }).collect();
            let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
            question("Which of these steps goes first?", &steps, false, None)
        }
        Some("many") => question(
            "Which platforms get the change?",
            &["Android", "macOS", "Linux"],
            true,
            None,
        ),
        Some("three") => {
            return vec![
                question("Which day suits you?", &["Monday", "Tuesday"], false, step(1)),
                question("What do I say in the invitation?", &[], false, step(2)),
                question("Who else comes?", &["Juno", "Orbit"], true, step(3)),
            ];
        }
        Some("edit") => Request::Approval {
            id: id.to_string(),
            title: format!("{bot} wants to edit a file"),
            command: "AGENTS.md\n  # Rules\n- Ask before a release.\n+ Ask before a release and before a tag."
                .to_string(),
            reason: "This file steers what the bot does later.".to_string(),
            choices: vec![ApprovalDecision::Deny, ApprovalDecision::AllowOnce],
            since_ms: now_ms,
        },
        Some("other") => Request::Unsupported {
            id: id.to_string(),
            title: format!("{bot} is waiting for you"),
            since_ms: now_ms,
        },
        _ => return Vec::new(),
    };
    vec![request]
}
