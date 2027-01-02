//! What a bot's widget may ask of it: one short message, in a turn that shows no bubble, when
//! nothing else goes on in the chat.

use super::{Inner, Line, OrtziCore, not_found, refused};
use crate::OrtziError;
use crate::backend::Command;
use crate::view::{ItemBody, Part};

/// The most characters that a widget sends at once.
pub const WIDGET_MOST_CHARS: usize = 500;
/// How long a widget waits between two messages.
const GAP_MS: i64 = 1_000;
const NOTHING: &str = "There is nothing to send";
const TOO_LONG: &str = "It is longer than 500 characters";
const TOO_SOON: &str = "One message a second";
const BUSY: &str = "The bot is busy. Ask again when it is done";
const STARTING: &str = "Starting";

impl Inner {
    fn widget_send(
        &mut self,
        id: &str,
        item_id: &str,
        text: &str,
        now_ms: i64,
    ) -> Result<(), OrtziError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(refused(NOTHING));
        }
        if text.chars().count() > WIDGET_MOST_CHARS {
            return Err(refused(TOO_LONG));
        }
        let waits = self.lines.contains_key(&Line::Conversation(id.to_string()));
        self.open_to_input(id)?;
        let conv = self.world.conv(id).ok_or_else(|| not_found(id))?;
        let item = conv.items.iter().find(|item| item.id == item_id);
        let parts = match item.map(|item| &item.body) {
            Some(ItemBody::Reply { parts, .. } | ItemBody::Peer { parts, .. }) => parts,
            _ => return Err(not_found(item_id)),
        };
        if !parts.iter().any(|part| matches!(part, Part::Widget { .. })) {
            return Err(not_found(item_id));
        }
        // It never answers a request or a question, never steers, and never waits in the queue.
        let busy = conv.status.is_some()
            || conv.request.is_some()
            || !conv.queue.messages.is_empty()
            || conv.queue.held
            || !conv.held.is_empty()
            || waits
            || self.backend.sends_to_queue(conv);
        if busy {
            return Err(refused(BUSY));
        }
        let last = self.widget_sent.get(id).copied();
        if last.is_some_and(|last| now_ms - last < GAP_MS) {
            return Err(refused(TOO_SOON));
        }
        self.widget_sent.insert(id.to_string(), now_ms);
        let item_id = self.bubble_id(None);
        if let Some(conv) = self.world.conv_mut(id) {
            conv.set_status(now_ms, STARTING);
        }
        self.publish(now_ms);
        let hidden = Command::Hidden {
            conversation_id: id.to_string(),
            item_id,
            text: text.to_string(),
        };
        self.command(hidden, now_ms);
        Ok(())
    }
}

#[uniffi::export]
impl OrtziCore {
    /// A widget of the item asks the bot something: a turn that shows no bubble, whose answer is
    /// the widget written anew. It is refused with words while anything goes on in the chat (a
    /// turn, a request, a queue), over [`WIDGET_MOST_CHARS`] characters, and within a second of
    /// the last one. The shell lets only a widget that he just pressed ask.
    pub fn widget_send(
        &self,
        conversation_id: String,
        item_id: String,
        text: String,
    ) -> Result<(), OrtziError> {
        self.run(|inner, now_ms| inner.widget_send(&conversation_id, &item_id, &text, now_ms))
    }
}
