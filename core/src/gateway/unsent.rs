//! A message of his that the gateway did not take: why, and what it was sent with.

use super::link::LinkError;
use crate::backend::Attached;
use crate::view::{Item, ItemBody, NotSent};

pub(super) const UNREACHABLE: &str = "The gateway cannot be reached";
const RESTARTING: &str = "Hermes is restarting";
const FULL: &str = "Too many messages are waiting";
const NO_ANSWER: &str = "Hermes did not answer";
const REFUSED: &str = "Hermes refused it";
/// The reason with which the gateway refuses an id that it holds another message under.
const CONFLICT: &str = "admission_conflict";

/// What a message was sent with, kept to send it again.
#[derive(Default)]
pub(super) struct Payload {
    pub text: String,
    pub attached: Attached,
    /// The gateway cannot take it under its id again.
    pub spent: bool,
}

/// Why a message did not go.
pub(super) struct Failure {
    pub reason: String,
    /// As `Payload::spent`.
    pub spent: bool,
    /// No answer came, so the gateway may have taken the message.
    pub unheard: bool,
}

impl Failure {
    /// The gateway holds the message under its id, as one that will not run.
    pub fn over(code: &str) -> Self {
        Self {
            reason: format!("{REFUSED} ({code})"),
            spent: true,
            unheard: false,
        }
    }
}

impl From<LinkError> for Failure {
    fn from(error: LinkError) -> Self {
        let spent = matches!(&error, LinkError::Refused(code) if code == CONFLICT);
        let unheard = matches!(error, LinkError::Unanswered | LinkError::Unreachable);
        Self {
            reason: words(&error),
            spent,
            unheard,
        }
    }
}

fn words(error: &LinkError) -> String {
    match error {
        LinkError::Starting => RESTARTING.to_string(),
        LinkError::Refused(code) => match code.as_str() {
            "runtime_draining" => RESTARTING.to_string(),
            "queue_full" => FULL.to_string(),
            code => format!("{REFUSED} ({code})"),
        },
        LinkError::Unanswered => NO_ANSWER.to_string(),
        LinkError::Unreachable
        | LinkError::Unauthorized
        | LinkError::NoPassword
        | LinkError::Address => UNREACHABLE.to_string(),
        LinkError::Busy | LinkError::Failed | LinkError::Moved { .. } => REFUSED.to_string(),
    }
}

/// Says under his message that it did not go.
pub(super) fn mark(item: &mut Item, reason: Option<String>) {
    if let ItemBody::User { not_sent, .. } = &mut item.body {
        *not_sent = Some(NotSent { reason });
    }
}

pub(super) fn is_marked(item: &Item) -> bool {
    matches!(
        item.body,
        ItemBody::User {
            not_sent: Some(_),
            ..
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test through the gateway would wait as long as a call does for its answer.
    #[test]
    fn a_call_without_an_answer_is_said_as_one() {
        assert_eq!(words(&LinkError::Unanswered), "Hermes did not answer");
    }
}
