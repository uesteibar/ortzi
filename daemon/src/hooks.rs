//! The gateway's outbound hooks: the signature, and what a body says. The names and the text of a
//! reply are read from the gateway afterwards; a hook carries neither.

use ring::hmac;
use serde::Deserialize;
use serde_json::Value;

use crate::rules::Kind;

pub const SIGNATURE_HEADER: &str = "x-hermes-signature-256";
const SIGNATURE_PREFIX: &str = "sha256=";

const PROMPT: &str = "on_session_prompt";
const SETTLED: &str = "on_session_prompt_settled";
const END: &str = "on_session_end";

/// What a hook says, before the gateway is read.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Prompt {
        profile: String,
        session_id: String,
        prompt_id: String,
        kind: Kind,
        text: String,
        deadline_ms: Option<i64>,
    },
    Settled {
        prompt_id: String,
    },
    /// A turn completed, neither failed nor stopped.
    TurnEnded {
        profile: String,
        session_id: String,
    },
}

/// Whether `header` is the HMAC-SHA256 of `body` with `secret`, as `sha256=<hex>`.
pub fn signed(secret: &[u8], body: &[u8], header: Option<&str>) -> bool {
    let Some(hex) = header.and_then(|h| h.trim().strip_prefix(SIGNATURE_PREFIX)) else {
        return false;
    };
    let Some(tag) = unhex(hex) else {
        return false;
    };
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret);
    hmac::verify(&key, body, &tag).is_ok()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

#[derive(Deserialize)]
struct Body {
    hook_event_name: String,
    #[serde(default)]
    profile: Option<String>,
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    extra: Value,
}

/// What a signed body says. `None`: nothing for push.
pub fn read(body: &[u8]) -> Option<Heard> {
    let body: Body = serde_json::from_slice(body).ok()?;
    let extra = &body.extra;
    let text = |key: &str| extra[key].as_str().map(str::to_string);
    match body.hook_event_name.as_str() {
        PROMPT => {
            let raw_kind = text("kind")?;
            let kind = Kind::of_prompt(&raw_kind)?;
            let params = &extra["params"];
            let deadline = params["deadline_at"].as_f64().map(|s| (s * 1000.0) as i64);
            Some(Heard::Prompt {
                profile: body.profile?,
                session_id: body.session_id?,
                prompt_id: text("prompt_id")?,
                kind,
                text: asked(&raw_kind, params),
                deadline_ms: deadline,
            })
        }
        SETTLED => Some(Heard::Settled {
            prompt_id: text("prompt_id")?,
        }),
        END => {
            let flag = |key: &str| extra[key].as_bool().unwrap_or_default();
            let ok = flag("completed") && !flag("failed") && !flag("interrupted");
            ok.then_some(Heard::TurnEnded {
                profile: body.profile?,
                session_id: body.session_id?,
            })
        }
        _ => None,
    }
}

/// What the gateway asks for, in one line: never a value.
fn asked(kind: &str, params: &Value) -> String {
    let field = |key: &str| {
        let value = params[key].as_str().map(str::trim).unwrap_or_default();
        (!value.is_empty()).then(|| value.to_string())
    };
    let said = match kind {
        "approval" => match (field("description"), field("command")) {
            (Some(what), Some(command)) => Some(format!("{what}: {command}")),
            (what, command) => what.or(command),
        },
        "clarify" => field("question").or_else(|| {
            let first = params["questions"].get(0)?;
            first["question"].as_str().map(str::to_string)
        }),
        "sudo" => field("command").map(|command| format!("Password for sudo: {command}")),
        "secret" => {
            field("prompt").or_else(|| field("env_var").map(|key| format!("The key {key}")))
        }
        "vault.unlock_prompt" => field("display_name").map(|name| format!("Unlock {name}")),
        "vault.code" => field("site").map(|site| format!("A code for {site}")),
        "vault.save_login" => field("origin").map(|site| format!("Save the login for {site}")),
        _ => None,
    };
    said.unwrap_or_else(|| {
        match Kind::of_prompt(kind) {
            Some(Kind::Approval) => "An approval",
            Some(Kind::Question) => "A question",
            Some(Kind::Sudo) => "The password for sudo",
            Some(Kind::Secret) => "A key",
            _ => "The password manager",
        }
        .to_string()
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SESSION: &str = "local-6c76f25535b844330be1b0a93020e3b2";

    /// A body as Hermes 1.1.3 posts it (gate 3), with made-up ids and paths.
    fn body(event: &str, extra: Value) -> Vec<u8> {
        json!({
            "hook_event_name": event, "profile": "alpha", "tool_name": null, "tool_input": null,
            "session_id": SESSION, "cwd": "/srv/rig/home", "extra": extra,
            "delivery_id": "9e629dae94544eac930554eff4673820",
            "timestamp": "2027-01-01T21:58:28.973325Z",
        })
        .to_string()
        .into_bytes()
    }

    fn sign(secret: &[u8], body: &[u8]) -> String {
        let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, secret), body);
        let hex: String = tag.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        format!("sha256={hex}")
    }

    #[test]
    fn only_a_body_signed_with_the_secret_is_taken() {
        let secret = b"made-up-secret";
        let body = body(END, json!({"completed": true}));
        let good = sign(secret, &body);
        assert!(signed(secret, &body, Some(&good)));
        assert!(!signed(secret, &body, None));
        assert!(!signed(secret, &body, Some("")));
        assert!(!signed(b"another", &body, Some(&good)));
        assert!(!signed(
            secret,
            &body,
            Some(&good.replace("sha256=", "sha1="))
        ));
        let mut changed = body.clone();
        changed[3] ^= 1;
        assert!(!signed(secret, &changed, Some(&good)));
        assert!(!signed(secret, &body, Some("sha256=zz")));
    }

    #[test]
    fn an_approval_opens_with_its_description_command_and_deadline() {
        let extra = json!({
            "kind": "approval", "prompt_id": "890d0eea", "execution_generation": 1,
            "params": {
                "kind": "approval", "prompt_id": "890d0eea", "command": "rm -rf ./scratch",
                "description": "recursive delete", "choices": ["once", "deny"],
                "timeout_s": 300, "created_at": 1798840708.97, "deadline_at": 1798841008.9706085,
            },
        });
        assert_eq!(
            read(&body(PROMPT, extra)),
            Some(Heard::Prompt {
                profile: "alpha".to_string(),
                session_id: SESSION.to_string(),
                prompt_id: "890d0eea".to_string(),
                kind: Kind::Approval,
                text: "recursive delete: rm -rf ./scratch".to_string(),
                deadline_ms: Some(1_798_841_008_970),
            })
        );
    }

    #[test]
    fn a_question_and_the_requests_say_what_is_asked_and_never_a_value() {
        let prompt = |kind: &str, params: Value| {
            let extra = json!({"kind": kind, "prompt_id": "p", "params": params});
            match read(&body(PROMPT, extra)) {
                Some(Heard::Prompt { kind, text, .. }) => Some((kind, text)),
                _ => None,
            }
        };
        let question = json!({"question": "Which colour?", "deadline_at": 1798840800.7});
        assert_eq!(
            prompt("clarify", question),
            Some((Kind::Question, "Which colour?".into()))
        );
        let request = json!({"questions": [{"qid": "a", "question": "Which place?"}]});
        assert_eq!(
            prompt("clarify", request),
            Some((Kind::Question, "Which place?".into()))
        );
        let sudo = json!({"command": "apt update"});
        let sudo_text = "Password for sudo: apt update".to_string();
        assert_eq!(prompt("sudo", sudo), Some((Kind::Sudo, sudo_text)));
        let key = json!({"env_var": "RIG_EXAMPLE_API_KEY_1"});
        let key_text = "The key RIG_EXAMPLE_API_KEY_1".to_string();
        assert_eq!(prompt("secret", key), Some((Kind::Secret, key_text)));
        let unlock = json!({"display_name": "Bitwarden"});
        let unlock_text = "Unlock Bitwarden".to_string();
        assert_eq!(
            prompt("vault.unlock_prompt", unlock),
            Some((Kind::Vault, unlock_text))
        );
        let code = prompt("vault.code", json!({"site": "example.org"}));
        assert_eq!(code, Some((Kind::Vault, "A code for example.org".into())));
        assert_eq!(
            prompt("vault.other", json!({})),
            Some((Kind::Vault, "The password manager".into()))
        );
        assert_eq!(prompt("theme.preview", json!({})), None);
    }

    #[test]
    fn a_settled_prompt_closes_by_its_id() {
        let extra = json!({"kind": "approval", "prompt_id": "890d0eea", "reason": "settled"});
        let settled = Heard::Settled {
            prompt_id: "890d0eea".to_string(),
        };
        assert_eq!(read(&body(SETTLED, extra)), Some(settled));
    }

    #[test]
    fn only_a_turn_that_completed_and_neither_failed_nor_stopped_is_heard() {
        let end = |completed, failed, interrupted| {
            let extra = json!({
                "completed": completed, "failed": failed, "interrupted": interrupted,
                "turn_exit_reason": "text_response(finish_reason=stop)",
            });
            read(&body(END, extra))
        };
        let ended = Heard::TurnEnded {
            profile: "alpha".to_string(),
            session_id: SESSION.to_string(),
        };
        assert_eq!(end(true, false, false), Some(ended));
        assert_eq!(end(true, true, false), None);
        assert_eq!(end(true, false, true), None);
        assert_eq!(end(false, false, false), None);
        assert_eq!(read(&body("on_session_start", json!({}))), None);
        assert_eq!(read(b"not json"), None);
    }
}
