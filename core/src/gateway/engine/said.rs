//! The search in the messages. The gateway searches one bot at a time and gives one row for a
//! chat: its best hit, which can be in what a tool printed or in a note that never shows, also
//! when the words were said there. Of those chats the newest messages are read.

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::future::join_all;
use serde::Deserialize;
use tokio::task::AbortHandle;
use tokio::time::{sleep, timeout};

use super::{Engine, Gateway, NEWEST_ROWS, Note};
use crate::OrtziCore;
use crate::chat_files::{ChatFiles, cut_in_words};
use crate::gateway::{map, notes, silent, words};
use crate::said::{Hit, Line, Words, plain, typed};

pub(in crate::gateway) const TYPED: Duration = Duration::from_millis(200);
const PATH: &str = "api/sessions/search";
/// The chats that one bot gives.
const CHATS: &str = "20";
/// The chats of one bot whose messages are read for one search.
const READ: usize = 5;
/// A bot that has not answered by then has none: the others do not wait longer for it.
const PATIENCE: Duration = Duration::from_secs(5);

const USER: &str = "user";
const ASSISTANT: &str = "assistant";
/// What the gateway puts around a match, and where it cut the text.
const MARKS: [&str; 2] = [">>>", "<<<"];
const CUT: &str = "...";
/// What only the calls of tools have, which the gateway searches too: they are stored as JSON
/// within JSON.
const CALLS: [&str; 3] = ["\"arguments\"", r#"\""#, r"\n"];

#[derive(Default)]
pub(in crate::gateway) struct Searches {
    /// The last search and its task.
    number: u64,
    task: Option<AbortHandle>,
}

#[derive(Debug, Deserialize)]
struct Answer {
    results: Vec<Row>,
}

/// One chat of the answer.
#[derive(Debug, Deserialize)]
pub(super) struct Row {
    /// The session that carries the chat on now.
    session_id: String,
    lineage_root: Option<String>,
    /// Without one, the title or the id matched.
    role: Option<String>,
    snippet: Option<String>,
}

/// What the gateway found, by bot.
pub(super) struct Found {
    pub number: u64,
    query: String,
    rows: Vec<(String, Vec<Row>)>,
}

/// What the snippet of a row says by itself.
enum Told {
    Said {
        his: bool,
        line: Line,
    },
    /// The start of a message in his place is cut off: it can be a note, or of another bot.
    Unsure(Line),
    /// The match is in something that does not show.
    Hidden,
}

fn told(role: &str, snippet: &str, words: &Words) -> Told {
    let text = MARKS
        .iter()
        .fold(snippet.to_string(), |text, mark| text.replace(mark, ""));
    let said = |his: bool, line: Option<Line>| line.map(|line| Told::Said { his, line });
    let told = match role {
        USER => {
            if let Some(cut) = text.strip_prefix(CUT) {
                words
                    .line(&typed(cut))
                    .map(|line| Told::Unsure(begun(line)))
            } else if let Some(peer) = notes::peer(None, &text) {
                said(
                    false,
                    words.line(&plain(&cut_in_words(peer.markdown, false))),
                )
            } else if notes::opens_note(&text) || notes::note(None, &text).is_some() {
                None
            } else {
                said(true, words.line(&typed(&words::words(&text))))
            }
        }
        ASSISTANT if CALLS.iter().any(|sign| text.contains(sign)) || silent::is_silent(&text) => {
            None
        }
        ASSISTANT => match text.strip_prefix(CUT) {
            Some(cut) => {
                let line = words.line(&plain(&cut_in_words(cut, true)));
                said(false, line.map(begun))
            }
            None => said(false, words.line(&plain(&cut_in_words(&text, false)))),
        },
        _ => None,
    };
    told.unwrap_or(Told::Hidden)
}

/// The line of a text whose start is cut off.
fn begun(line: Line) -> Line {
    let before = match line.before.strip_prefix('…') {
        Some(_) => line.before,
        None => format!("…{}", line.before.trim_start()),
    };
    Line { before, ..line }
}

/// A chat whose messages are read.
struct Read {
    profile: String,
    conversation_id: String,
    words: Words,
    /// What it shows when they do not have the words.
    otherwise: Option<Line>,
}

impl Gateway {
    async fn search(&self, profile: String, query: &str) -> (String, Vec<Row>) {
        let asked = [("q", query), ("profile", &profile), ("limit", CHATS)];
        let answer = timeout(PATIENCE, self.rest.get_with::<Answer>(PATH, &asked)).await;
        // An old gateway, or one that is busy: the bot has no rows, and nothing says so.
        let rows = answer
            .ok()
            .and_then(Result::ok)
            .map(|answer| answer.results);
        (profile, rows.unwrap_or_default())
    }

    async fn said_in(&self, read: Read) -> Option<Hit> {
        let id = &read.conversation_id;
        let page = timeout(PATIENCE, self.page(&read.profile, id, NEWEST_ROWS)).await;
        let page = page.ok().and_then(Result::ok);
        // What the bot did is no message, so the steps before the first row do not count.
        let rows = page.map(|page| page.into_rows().1).unwrap_or_default();
        let rows: BTreeMap<_, _> = rows.into_iter().collect();
        // The bots name who wrote a message, which a hit does not say.
        let before = map::Before::default();
        let (mut items, _) = map::items(&rows, &before, None, &map::Kept::default(), &[]);
        ChatFiles::default().dress(&mut items);
        let newest = read.words.newest(&items, None);
        newest
            .and_then(|item| Hit::of(id, &read.words, item))
            .or_else(|| {
                Some(Hit {
                    conversation_id: id.clone(),
                    his: false,
                    line: read.otherwise?,
                })
            })
    }
}

impl Engine {
    /// Asks every bot once he has stopped typing. The search before this one ends.
    pub(super) fn search_messages(
        &mut self,
        core: &OrtziCore,
        gateway: Option<&Gateway>,
        number: u64,
        query: String,
    ) {
        if let Some(before) = self.searches.task.take() {
            before.abort();
        }
        self.searches.number = number;
        let Some(gateway) = gateway.cloned() else {
            core.update(|world, _, _| world.said.add(number, Vec::new(), true));
            return;
        };
        // Those that show: `profiles` waits for the whole first listing.
        let bots: Vec<_> =
            core.update(|world, _, _| world.bots.iter().map(|bot| bot.id.clone()).collect());
        let pause = self.timing.typed;
        let task = tokio::spawn(async move {
            sleep(pause).await;
            let asked = bots.into_iter().map(|bot| gateway.search(bot, &query));
            let rows = join_all(asked).await;
            gateway.note(Note::Said(Found {
                number,
                query,
                rows,
            }));
        });
        self.searches.task = Some(task.abort_handle());
    }

    /// Shows the chats whose words are known to be said, and reads those where they may be.
    pub(super) fn found_messages(&mut self, core: &OrtziCore, gateway: &Gateway, found: Found) {
        let Found {
            number,
            query,
            rows,
        } = found;
        // It was on its way when the next search began, whose task this would take the place of.
        if number != self.searches.number {
            return;
        }
        let words = Words::new(&query);
        let mut hits = Vec::new();
        let mut reads = Vec::new();
        for (profile, rows) in rows {
            let sessions = self.sessions();
            let mut read = Vec::new();
            for row in rows {
                let ids = [Some(row.session_id.as_str()), row.lineage_root.as_deref()];
                let chat = ids
                    .into_iter()
                    .flatten()
                    .find_map(|id| sessions.chat_of(&profile, id));
                let (Some(chat), Some(role)) = (chat, &row.role) else {
                    continue;
                };
                let snippet = row.snippet.as_deref().unwrap_or_default();
                let otherwise = match told(role, snippet, &words) {
                    Told::Said { his, line } => {
                        let conversation_id = chat;
                        hits.push(Hit {
                            conversation_id,
                            his,
                            line,
                        });
                        continue;
                    }
                    Told::Unsure(line) => Some(line),
                    Told::Hidden => None,
                };
                let looked_for = otherwise
                    .as_ref()
                    .map_or(query.as_str(), |line| &line.words);
                read.push(Read {
                    profile: profile.clone(),
                    conversation_id: chat,
                    words: Words::new(looked_for),
                    otherwise,
                });
            }
            // Those that need the read to show at all come first.
            read.sort_by_key(|read| read.otherwise.is_some());
            let unread = read.split_off(read.len().min(READ)).into_iter();
            hits.extend(unread.filter_map(|read| {
                Some(Hit {
                    conversation_id: read.conversation_id,
                    his: false,
                    line: read.otherwise?,
                })
            }));
            reads.extend(read);
        }
        let done = reads.is_empty();
        core.update(|world, _, _| world.said.add(number, hits, done));
        if done {
            return;
        }
        let gateway = gateway.clone();
        let task = tokio::spawn(async move {
            let hits = join_all(reads.into_iter().map(|read| gateway.said_in(read))).await;
            gateway.note(Note::SaidRead(number, hits.into_iter().flatten().collect()));
        });
        self.searches.task = Some(task.abort_handle());
    }
}
