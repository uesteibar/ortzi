//! Every request that a gateway can put to him, for a screen that is built without one: a message
//! such as `ask key` brings its card.

use crate::view::{
    ApprovalDecision, ConnectionField, ConnectionPhase, QuestionStep, Request, SecretKind,
};

const ASK: &str = "ask ";
/// More choices than a screen has room for.
const TALL: usize = 9;

/// How a fixture connection card behaves after the user answers it.
#[derive(Debug, Clone)]
pub(super) struct ConnectionPlan {
    pub receipt: String,
    /// When set, the first attempt fails with this card and the next attempt succeeds.
    pub fail_once: Option<Request>,
}

/// The requests that `text` asks for, plus any fixture connection plans keyed by request id.
pub(super) fn asked_for(
    text: &str,
    id: &str,
    bot: &str,
    now_ms: i64,
) -> (Vec<Request>, Vec<(String, ConnectionPlan)>) {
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
    let field = |name: &str, required: bool, secret: bool, default: &str| ConnectionField {
        name: name.to_string(),
        required,
        secret,
        default: default.to_string(),
    };
    let conn = |name: &str,
                title: String,
                target: &str,
                detail: &str,
                fields: Vec<ConnectionField>,
                action: &str,
                phase: ConnectionPhase,
                attempt: u32,
                step: Option<QuestionStep>| Request::Connection {
        id: format!("{id}/{name}"),
        title,
        target: target.to_string(),
        detail: detail.to_string(),
        fields,
        action: action.to_string(),
        phase,
        attempt,
        step,
        since_ms: now_ms,
    };
    let mut plans = Vec::new();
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
        Some("connect") | Some("connect key") => {
            let card = conn(
                "linear",
                format!("{bot} wants to add linear"),
                "npx -y @example/linear-mcp",
                "A tool server on the gateway. It gets this key.",
                vec![field("LINEAR_API_KEY", true, true, "")],
                "Add",
                ConnectionPhase::Pending,
                0,
                None,
            );
            plans.push((
                card.id().to_string(),
                ConnectionPlan {
                    receipt: "Key sent · linear added, 12 tools".to_string(),
                    fail_once: None,
                },
            ));
            card
        }
        Some("connect two") => {
            let card = conn(
                "weather",
                format!("{bot} wants to add weather"),
                "uvx example-weather-mcp",
                "A tool server on the gateway. It gets these values.",
                vec![
                    field("WEATHER_API_KEY", true, true, ""),
                    field("WEATHER_UNITS", false, false, "metric"),
                ],
                "Add",
                ConnectionPhase::Pending,
                0,
                None,
            );
            plans.push((
                card.id().to_string(),
                ConnectionPlan {
                    receipt: "Key sent · weather added, 4 tools".to_string(),
                    fail_once: None,
                },
            ));
            card
        }
        Some("connect fail") => {
            let fields = vec![field("LINEAR_API_KEY", true, true, "")];
            let card = conn(
                "linear",
                format!("{bot} wants to add linear"),
                "npx -y @example/linear-mcp",
                "A tool server on the gateway. It gets this key.",
                fields.clone(),
                "Add",
                ConnectionPhase::Pending,
                0,
                None,
            );
            let failed = conn(
                "linear",
                format!("{bot} wants to add linear"),
                "npx -y @example/linear-mcp",
                "It did not connect: 401 Unauthorized. Check the key.",
                fields,
                "Try again",
                ConnectionPhase::Failed,
                1,
                None,
            );
            plans.push((
                card.id().to_string(),
                ConnectionPlan {
                    receipt: "Key sent · linear added, 12 tools".to_string(),
                    fail_once: Some(failed),
                },
            ));
            card
        }
        Some("connect failed") => {
            let card = conn(
                "linear",
                format!("{bot} wants to add linear"),
                "npx -y @example/linear-mcp",
                "It did not connect: 401 Unauthorized. Check the key.",
                vec![field("LINEAR_API_KEY", true, true, "")],
                "Try again",
                ConnectionPhase::Failed,
                1,
                None,
            );
            plans.push((
                card.id().to_string(),
                ConnectionPlan {
                    receipt: "Key sent · linear added, 12 tools".to_string(),
                    fail_once: None,
                },
            ));
            card
        }
        Some("connect wait") => conn(
            "linear",
            format!("{bot} wants to add linear"),
            "npx -y @example/linear-mcp",
            "Connecting…",
            Vec::new(),
            "",
            ConnectionPhase::Connecting,
            0,
            None,
        ),
        Some("connect swap") => {
            let card = conn(
                "linear",
                format!("{bot} wants to replace the key of linear"),
                "npx -y @example/linear-mcp",
                "Its settings stay. The old key goes.",
                vec![field("LINEAR_API_KEY", true, true, "")],
                "Replace",
                ConnectionPhase::Pending,
                0,
                None,
            );
            plans.push((
                card.id().to_string(),
                ConnectionPlan {
                    receipt: "Key replaced · linear, 12 tools".to_string(),
                    fail_once: None,
                },
            ));
            card
        }
        Some("connect update") => {
            let card = conn(
                "linear",
                format!("{bot} wants to update linear"),
                "npx -y @example/linear-mcp@1\n→ npx -y @example/linear-mcp@2",
                "A tool server on the gateway. It gets this key.",
                vec![field("LINEAR_API_KEY", true, true, "")],
                "Update",
                ConnectionPhase::Pending,
                0,
                None,
            );
            plans.push((
                card.id().to_string(),
                ConnectionPlan {
                    receipt: "Key sent · linear updated, 12 tools".to_string(),
                    fail_once: None,
                },
            ));
            card
        }
        Some("connect remove") => {
            let card = conn(
                "linear",
                format!("{bot} wants to remove linear"),
                "npx -y @example/linear-mcp",
                "",
                Vec::new(),
                "Allow",
                ConnectionPhase::Pending,
                0,
                None,
            );
            plans.push((
                card.id().to_string(),
                ConnectionPlan {
                    receipt: "Removed linear".to_string(),
                    fail_once: None,
                },
            ));
            card
        }
        Some("connect disable") => {
            let card = conn(
                "linear",
                format!("{bot} wants to turn off linear"),
                "npx -y @example/linear-mcp",
                "",
                Vec::new(),
                "Allow",
                ConnectionPhase::Pending,
                0,
                None,
            );
            plans.push((
                card.id().to_string(),
                ConnectionPlan {
                    receipt: "Turned off linear".to_string(),
                    fail_once: None,
                },
            ));
            card
        }
        Some("connect enable") => {
            let card = conn(
                "linear",
                format!("{bot} wants to turn on linear"),
                "npx -y @example/linear-mcp",
                "",
                Vec::new(),
                "Allow",
                ConnectionPhase::Pending,
                0,
                None,
            );
            plans.push((
                card.id().to_string(),
                ConnectionPlan {
                    receipt: "Turned on linear, 12 tools".to_string(),
                    fail_once: None,
                },
            ));
            card
        }
        Some("connect pair") => {
            let first = conn(
                "linear",
                format!("{bot} wants to add linear"),
                "npx -y @example/linear-mcp",
                "A tool server on the gateway. It gets this key.",
                vec![field("LINEAR_API_KEY", true, true, "")],
                "Add",
                ConnectionPhase::Pending,
                0,
                Some(QuestionStep {
                    number: 1,
                    count: 2,
                }),
            );
            let second = conn(
                "weather",
                format!("{bot} wants to add weather"),
                "uvx example-weather-mcp",
                "A tool server on the gateway. It gets these values.",
                vec![
                    field("WEATHER_API_KEY", true, true, ""),
                    field("WEATHER_UNITS", false, false, "metric"),
                ],
                "Add",
                ConnectionPhase::Pending,
                0,
                Some(QuestionStep {
                    number: 2,
                    count: 2,
                }),
            );
            plans.push((
                first.id().to_string(),
                ConnectionPlan {
                    receipt: "Key sent · linear added, 12 tools".to_string(),
                    fail_once: None,
                },
            ));
            plans.push((
                second.id().to_string(),
                ConnectionPlan {
                    receipt: "Key sent · weather added, 4 tools".to_string(),
                    fail_once: None,
                },
            ));
            return (vec![first, second], plans);
        }
        Some("connect long") => {
            let card = conn(
                "linear-issues-and-projects-server",
                format!("{bot} wants to add linear-issues-and-projects-server"),
                "npx -y @example/linear-issues-and-projects-mcp-server --workspace=engineering --transport=stdio --timeout=30000",
                "A tool server on the gateway. It gets this key.",
                vec![field("LINEAR_ISSUES_AND_PROJECTS_API_KEY", true, true, "")],
                "Add",
                ConnectionPhase::Pending,
                0,
                None,
            );
            plans.push((
                card.id().to_string(),
                ConnectionPlan {
                    receipt: "Key sent · linear-issues-and-projects-server added, 12 tools"
                        .to_string(),
                    fail_once: None,
                },
            ));
            card
        }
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
            return (
                vec![
                    question("Which day suits you?", &["Monday", "Tuesday"], false, step(1)),
                    question("What do I say in the invitation?", &[], false, step(2)),
                    question("Who else comes?", &["Juno", "Orbit"], true, step(3)),
                ],
                plans,
            );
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
        _ => return (Vec::new(), plans),
    };
    (vec![request], plans)
}
