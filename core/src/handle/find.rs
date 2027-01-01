//! What was said, found: in all the chats for the finder, and in the open one.

use std::sync::mpsc::{Sender, channel};

use super::{Inner, OrtziCore, Rest, not_found};
use crate::backend::Command;
use crate::said::{Search, Words};
use crate::view::{FoundMessages, TextRange};
use crate::{OrtziError, Push, project};

/// Goes from page to page of an open conversation, back to a message that holds the words.
pub(super) struct Seek {
    conversation_id: String,
    text: String,
    words: Words,
    /// Only what is older than this message counts.
    beyond: Option<String>,
    /// An older page is on its way.
    asked: bool,
    answer: Sender<Option<String>>,
}

impl Inner {
    fn search_messages(&mut self, query: &str, now_ms: i64) {
        let number = self.world.said.number + 1;
        let asks = Words::new(query).enough();
        self.world.said = Search {
            number,
            query: query.to_string(),
            hits: Vec::new(),
            done: !asks,
        };
        // Told also when it is what the listener has: it was asked for.
        self.said = None;
        if asks {
            let query = query.to_string();
            self.command(Command::SearchMessages { number, query }, now_ms);
        }
    }

    pub(super) fn publish_said(&mut self) {
        let said = project::said(&self.world);
        if self.said.as_ref() != Some(&said) {
            self.said = Some(said.clone());
            self.pushes.push(Push::MessagesFound(said));
        }
    }

    /// Ends the seek when it has its answer, or asks for the page that it needs next.
    pub(super) fn go_on_seeking(&mut self, now_ms: i64) {
        while let Some(seek) = &mut self.seek {
            let conv = self.world.conv(&seek.conversation_id);
            let conv = conv.filter(|conv| self.open.contains_key(&conv.id));
            let Some(conv) = conv else {
                return self.end_seek(None);
            };
            if !conv.loaded {
                return;
            }
            let found = seek.words.newest(&conv.items, seek.beyond.as_deref());
            if let Some(found) = found.map(|item| item.id.clone()) {
                return self.end_seek(Some(found));
            }
            if conv.partial || seek.asked {
                return;
            }
            if !conv.has_older {
                return self.end_seek(None);
            }
            let first = conv.items.first().map(|item| item.id.clone());
            seek.asked = true;
            let conversation_id = conv.id.clone();
            let id = conversation_id.clone();
            self.command(Command::LoadOlder { conversation_id }, now_ms);
            // A backend can bring them at once.
            let conv = self.world.conv(&id);
            let now = conv.and_then(|conv| conv.items.first().map(|item| item.id.clone()));
            if now != first
                && let Some(seek) = &mut self.seek
            {
                seek.asked = false;
            }
        }
    }

    fn end_seek(&mut self, found: Option<String>) {
        if let Some(seek) = self.seek.take() {
            // Who asked can have given up.
            let _ = seek.answer.send(found);
        }
    }
}

impl OrtziCore {
    /// For a backend: the older page of a conversation that was asked for is there, or it did not
    /// come.
    pub(crate) fn older_read(&self, conversation_id: &str, came: bool) {
        self.run(|inner, _| {
            let seek = inner.seek.as_mut();
            if let Some(seek) = seek.filter(|seek| seek.conversation_id == conversation_id) {
                seek.asked = false;
                if !came {
                    inner.end_seek(None);
                }
            }
        });
    }

    /// See `find_older`.
    pub(crate) fn begin_find_older(
        &self,
        conversation_id: String,
        text: String,
        beyond: Option<String>,
    ) -> Result<Rest<Option<String>>, OrtziError> {
        let (answer, found) = channel();
        self.run(|inner, _| {
            inner
                .world
                .conv(&conversation_id)
                .ok_or_else(|| not_found(&conversation_id))?;
            inner.end_seek(None);
            let words = Words::new(&text);
            if !words.is_empty() {
                inner.seek = Some(Seek {
                    conversation_id,
                    text,
                    words,
                    beyond,
                    asked: false,
                    answer,
                });
            }
            Ok::<_, OrtziError>(())
        })?;
        // Without a word, or once the core goes, there is nobody to answer.
        Ok(Box::new(move |_| Ok(found.recv().unwrap_or_default())))
    }
}

#[uniffi::export]
impl OrtziCore {
    /// Looks for the chats in which these words were said: call it for each text of the finder,
    /// and with an empty one when the finder closes. It returns at once. `messages_found` brings
    /// the rows, after a short pause in the calls, and says when nothing more comes.
    pub fn search_messages(&self, query: String) {
        self.run(|inner, now_ms| inner.search_messages(query.trim(), now_ms));
    }

    /// The messages of a conversation that hold every word of the text, the newest first, of
    /// those that are loaded. A message counts for what it shows: `find_marks` gives a mark for
    /// it in the text that a shell draws. Of the folded rows only a message of another bot
    /// counts, which a shell opens when it goes to it. Asking for another text than `find_older`
    /// looks for ends that search.
    pub fn find_in_chat(
        &self,
        conversation_id: String,
        text: String,
    ) -> Result<Vec<String>, OrtziError> {
        self.run(|inner, _| {
            let conv = inner.world.conv(&conversation_id);
            let conv = conv.ok_or_else(|| not_found(&conversation_id))?;
            let found = Words::new(&text).all(&conv.items);
            if inner.seek.as_ref().is_some_and(|seek| seek.text != text) {
                inner.end_seek(None);
            }
            Ok(found)
        })
    }

    /// The newest message of an open conversation that holds every word of the text, of those
    /// older than `beyond`. It loads older messages until there is one, and waits for them: a
    /// shell calls it off the thread that draws. `None`: there is none, or nothing older can be
    /// had now, or the search ended because he left the conversation or looked for another text.
    #[uniffi::method(default(beyond = None))]
    pub fn find_older(
        &self,
        conversation_id: String,
        text: String,
        beyond: Option<String>,
    ) -> Result<Option<String>, OrtziError> {
        self.begin_find_older(conversation_id, text, beyond)?(self)
    }

    /// Where the words of `text` are in each of `texts`: what a shell marks in the messages that
    /// it has drawn.
    pub fn find_marks(&self, texts: Vec<String>, text: String) -> Vec<Vec<TextRange>> {
        let words = Words::new(&text);
        texts.iter().map(|text| words.marks(text)).collect()
    }
}

/// What the listener has before anything was asked for.
pub(super) fn nothing_said() -> Option<FoundMessages> {
    Some(FoundMessages {
        query: String::new(),
        rows: Vec::new(),
        done: false,
    })
}
