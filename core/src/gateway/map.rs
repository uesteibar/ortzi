//! From the words of the gateway to the words of the view models.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use super::attach;
use super::dm::{self, Asked};
use super::failed;
use super::notes::{self, Ends, Note, Peer, STEER};
use super::silent;
use super::subagents::Delegation;
use super::turn::Turn;
use super::unsent;
use super::wire::Row;
use super::words::words;
use crate::backend::Attached;
use crate::state::Bot;
use crate::steps::{self, Work, Worked};
use crate::view::{FileRef, Item, ItemBody, STAYED_SILENT};

pub(super) const USER: &str = "user";
const ASSISTANT: &str = "assistant";
/// The row that the gateway keeps of a turn that did not end well.
pub(super) const FAILED_TURN: &str = "failed_turn";
/// A message that no app shows, such as one that a widget sent.
pub(crate) const HIDDEN: &str = "hidden";
const UNSHOWN_KINDS: [&str; 3] = [HIDDEN, "internal_notification", FAILED_TURN];

/// What the quiet line says of a message to another bot that brought no answer.
const NO_REPLY_FROM: &str = "No reply from ";

pub(crate) fn millis(seconds: f64) -> i64 {
    (seconds * 1000.0) as i64
}

fn submission(row: &Row) -> Option<&str> {
    row.display_metadata.as_ref()?.submission_id.as_deref()
}

fn is_said(row: &Row) -> bool {
    row.role == ASSISTANT
        && row
            .display_kind
            .as_deref()
            .is_none_or(|k| !UNSHOWN_KINDS.contains(&k))
        && row.text.as_deref().is_some_and(|t| !t.trim().is_empty())
}

/// What a row holds of a turn: a message of the bot with its row and its time, or a call that
/// started subagents.
pub(crate) enum Stored<'a> {
    Said(i64, i64, &'a str),
    /// With the row that it is stored after: a tool row has no id of its own.
    Called(i64, &'a Delegation),
}

/// The rows of the turn that began with the row `own`, after that one: up to the message that
/// begins the next turn.
fn rows_of_turn<'a>(
    rows: &'a BTreeMap<i64, Row>,
    own: i64,
    kept: &'a Kept,
) -> impl Iterator<Item = (i64, &'a Row)> {
    // A message of this gateway's turn says who sent it, also when its row is not held.
    let owned = rows.get(&own).is_none_or(has_owner);
    rows.range(own + 1..)
        .take_while(move |(id, row)| {
            !begins_turn(**id, row, owned, kept) || is_hidden_start(own, **id, row)
        })
        .map(|(id, row)| (*id, row))
}

/// What the rows hold of the reply to the message of the row `own`.
pub(crate) fn stored_after<'a>(
    rows: &'a BTreeMap<i64, Row>,
    own: i64,
    kept: &'a Kept,
) -> Vec<Stored<'a>> {
    let its_calls = rows.get(&own).into_iter().flat_map(|row| &row.called);
    let after = rows_of_turn(rows, own, kept).flat_map(|(id, row)| stored(id, row));
    its_calls
        .map(|call| Stored::Called(own, call))
        .chain(after)
        .collect()
}

/// A steer as the rows of its turn hold it.
pub(crate) struct StoredSteer<'a> {
    pub row_id: i64,
    pub row: &'a Row,
    /// The messages of the turn that were stored before it.
    pub said_before: Vec<&'a str>,
}

impl StoredSteer<'_> {
    pub fn stored_as(&self) -> Option<&str> {
        submission(self.row)
    }

    /// The bubble of a steer that this device did not send, under the id that the same row gets
    /// once its turn is history.
    pub fn bubble(&self, kept: &Kept) -> Item {
        let correction = self.row.display_kind.as_deref() != Some(STEER);
        let id = self
            .stored_as()
            .filter(|_| correction)
            .map(bubble_id)
            .unwrap_or_else(|| format!("r:{}", self.row_id));
        let time_ms = self.row.timestamp.map(millis).unwrap_or_default();
        let text = self.row.text.as_deref().unwrap_or_default();
        named_item(id, time_ms, text, true, &kept.files)
    }

    /// Whether the row holds the words of a steer that was sent from here and reads `text`.
    pub fn reads_as(&self, text: &str) -> bool {
        says(self.row, text) || holds(self.row, text)
    }
}

/// The steers in the turn that began with the row `own`: the messages of the user in it. Without
/// the ones that a turn of this device had, which is over.
pub(crate) fn steers_after<'a>(
    rows: &'a BTreeMap<i64, Row>,
    own: i64,
    kept: &'a Kept,
) -> Vec<StoredSteer<'a>> {
    let mut said_before = Vec::new();
    let mut steers = Vec::new();
    for (row_id, row) in rows_of_turn(rows, own, kept) {
        let text = row.text.as_deref().unwrap_or_default();
        let kind = row.display_kind.as_deref();
        if is_said(row) {
            said_before.push(text);
            continue;
        }
        // The same rows that history shows as a message of the user, and with words to show.
        let typed = words(text);
        if row.role == USER
            && !kept.names.contains_key(&row_id)
            && !typed.trim().is_empty()
            && (kind == Some(STEER) || notes::note(kind, &typed).is_none())
        {
            steers.push(StoredSteer {
                row_id,
                row,
                said_before: said_before.clone(),
            });
        }
    }
    steers
}

/// What one row holds of a turn.
fn stored(id: i64, row: &Row) -> impl Iterator<Item = Stored<'_>> {
    let time_ms = row.timestamp.map(millis).unwrap_or_default();
    let text = row.text.as_deref().unwrap_or_default();
    let said = is_said(row).then_some(Stored::Said(id, time_ms, text));
    said.into_iter()
        .chain(row.called.iter().map(move |call| Stored::Called(id, call)))
}

/// What came before the held rows.
#[derive(Default)]
pub(crate) struct Before<'a> {
    /// What the bot did between the row before them and the first of them.
    pub steps: &'a [Work],
    /// There are older rows: the turn that the held ones begin in may have begun there.
    pub more: bool,
    /// That turn still runs, and the status line has its steps.
    pub runs: bool,
}

/// Whether the gateway says who sent this message, as it does for one that starts a turn. A steer
/// that it takes as a correction of the reply is stored as any other message, but without that.
fn has_owner(row: &Row) -> bool {
    let data = row.display_metadata.as_ref();
    data.is_some_and(|data| data.gateway_input_owner.is_some())
}

/// The row that stands for the message that began a turn whose message the rows do not show:
/// the one before its first row. No held row has that id: the message was stored between them.
fn hidden_message(first: i64) -> i64 {
    first - 1
}

/// Whether `id` is the first row of the turn that the hidden message `own` began.
fn is_hidden_start(own: i64, id: i64, row: &Row) -> bool {
    row.starts_hidden && hidden_message(id) == own
}

/// The name of what a turn with a hidden message follows, by that message: the bubble that
/// this device had for it, else one of its row.
fn hidden_name(own: i64, kept: &Kept) -> String {
    kept.answered
        .get(&own)
        .cloned()
        .unwrap_or_else(|| format!("{HIDDEN_NAME}{own}"))
}

const HIDDEN_NAME: &str = "h:";

/// The id that stands for the message of a turn that a widget began here.
pub(crate) fn hidden_id(submission_id: &str) -> String {
    format!("{HIDDEN_NAME}{submission_id}")
}

/// Whether a turn begins with this row. `owned`: see [`has_owner`], of the row that began the one
/// before it.
pub(crate) fn begins_turn(id: i64, row: &Row, owned: bool, kept: &Kept) -> bool {
    if row.starts_hidden {
        return true;
    }
    let kind = row.display_kind.as_deref();
    if row.role != USER || kind == Some(STEER) || kept.names.contains_key(&id) {
        return false;
    }
    let text = words(row.text.as_deref().unwrap_or_default());
    if notes::peer(kind, &text).is_some() {
        return true;
    }
    match notes::note(kind, &text) {
        Some(note) => note == Note::StartsTurn,
        None => !owned || has_owner(row),
    }
}

/// What the rows say that the bot did in the turn that began with the row `own`, which need not be
/// held. Without it, in the one that began before the held rows and goes on in all of them.
pub(crate) fn stored_steps(
    rows: &BTreeMap<i64, Row>,
    own: Option<i64>,
    before: &[Work],
    kept: &Kept,
) -> Vec<Work> {
    let first = own.and_then(|own| rows.get(&own));
    let hidden = own.is_some_and(|own| {
        let next = rows.get(&(own + 1));
        next.is_some_and(|row| is_hidden_start(own, own + 1, row))
    });
    let before = if hidden { &[][..] } else { before };
    let mut steps = first.map_or(before, |row| &row.steps).to_vec();
    // A message of this gateway's turn says who sent it, also when its row is not held.
    let owned = first.map_or(own.is_some(), has_owner);
    for (id, row) in rows.range(own.map_or(i64::MIN, |own| own + 1)..) {
        let starts_it = own.is_some_and(|own| is_hidden_start(own, *id, row));
        if begins_turn(*id, row, owned, kept) && !starts_it {
            return if own.is_some() { steps } else { Vec::new() };
        }
        steps.extend_from_slice(&row.steps);
    }
    steps
}

/// The turn that the rows read last are of.
#[derive(Default)]
struct Current<'a> {
    /// Where its items begin.
    from: usize,
    steps: Vec<Work>,
    /// What this device saw of them.
    seen: &'a [Work],
    began_ms: Option<i64>,
    /// When the bot last said or did something in it.
    last_ms: Option<i64>,
    /// The row that it began with is held, or there is none.
    whole: bool,
    /// See [`Before::runs`].
    runs: bool,
    /// See [`has_owner`].
    owned: bool,
    /// The bot said something after its last step.
    replied: bool,
}

impl<'a> Current<'a> {
    fn before(before: &Before) -> Self {
        Self {
            steps: before.steps.to_vec(),
            whole: !before.more,
            runs: before.runs,
            ..Self::default()
        }
    }

    fn began(id: i64, row: &Row, kept: &'a Kept) -> Self {
        Self {
            seen: kept.steps.get(&id).map_or(&[], Vec::as_slice),
            began_ms: row.timestamp.map(millis),
            whole: true,
            owned: has_owner(row),
            ..Self::default()
        }
    }

    /// It is over: what comes now is of the next one.
    fn next(&mut self, next: Self, items: &mut Vec<Item>) {
        std::mem::replace(self, next).end(items);
        self.from = items.len();
    }

    fn did(&mut self, steps: &[Work]) {
        let Some(last) = steps.last() else {
            return;
        };
        self.steps.extend_from_slice(steps);
        self.last_ms = self.last_ms.max(last.step.ended_ms);
        self.replied = false;
    }

    fn end(self, items: &mut Vec<Item>) {
        one_card_a_page(items, self.from);
        let worked = Worked {
            steps: steps::as_seen(self.steps, self.seen),
            took_ms: self.began_ms.zip(self.last_ms).map(|(from, to)| to - from),
            whole: self.whole,
            replied: self.replied,
        };
        worked.put(items, self.from);
    }
}

/// Leaves one card of a page that the items from `from` on, those of one turn, open again and
/// again: the first.
pub(crate) fn one_card_a_page(items: &mut Vec<Item>, from: usize) {
    let mut seen = Vec::new();
    let mut at = from;
    while at < items.len() {
        if let ItemBody::Page { page } = &items[at].body {
            if seen.contains(&page.kind) {
                items.remove(at);
                continue;
            }
            seen.push(page.kind.clone());
        }
        at += 1;
    }
}

/// A part of a reply: a message, or a call that started subagents.
pub(crate) enum Part<'a> {
    Said(i64, ItemBody),
    Called(&'a Delegation),
}

/// The items of a reply, or of a part of one, that follows `after`. Its messages are numbered.
/// The calls with no message between them share one item, which takes no number.
pub(crate) fn reply_items(after: &str, parts: Vec<Part>) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut number = 0;
    for part in parts {
        match (part, items.last_mut().map(|item| &mut item.body)) {
            (Part::Said(time_ms, body), _) => {
                items.push(Item {
                    id: message_id(after, number),
                    time_ms,
                    body,
                });
                number += 1;
            }
            (Part::Called(call), Some(ItemBody::Subagents { subagents, .. }))
                if call.opened.is_none() =>
            {
                subagents.extend(call.subagents());
            }
            (Part::Called(call), _) => items.push(call.item()),
        }
    }
    items
}

/// When the bot last said something, leaving out the running turn: what tells whether there is
/// something new.
pub(crate) fn last_reply_ms(rows: &BTreeMap<i64, Row>, running: Option<i64>) -> Option<i64> {
    stored_replies(rows, running)
        .filter_map(|(silent, at)| (!silent).then_some(at))
        .max()
}

/// Whether the bot has said nothing since then and stayed silent at least once, so that only the
/// marker is what the gateway counts as new.
pub(crate) fn only_silent_since(
    rows: &BTreeMap<i64, Row>,
    running: Option<i64>,
    since_ms: i64,
) -> bool {
    let mut since = stored_replies(rows, running)
        .filter(|(_, at)| *at > since_ms)
        .peekable();
    since.peek().is_some() && since.all(|(silent, _)| silent)
}

/// The stored replies before the running turn: whether each is the marker, and when.
fn stored_replies(
    rows: &BTreeMap<i64, Row>,
    running: Option<i64>,
) -> impl Iterator<Item = (bool, i64)> {
    rows.iter()
        .take_while(move |(id, _)| running.is_none_or(|from| **id < from))
        .filter(|(_, row)| is_said(row))
        .filter_map(|(_, row)| {
            let text = row.text.as_deref().unwrap_or_default();
            Some((silent::is_silent(text), millis(row.timestamp?)))
        })
}

/// Whether a row holds these words of a bubble.
fn says(row: &Row, bubble: &str) -> bool {
    row.text
        .as_deref()
        .is_some_and(|text| words(text).trim() == bubble)
}

/// Whether a row holds these words of a bubble and more: the gateway stores the steers that the
/// bot read together as one message, each on lines of its own.
fn holds(row: &Row, bubble: &str) -> bool {
    let text = words(row.text.as_deref().unwrap_or_default());
    let text = text.trim();
    text != bubble && format!("\n{text}\n").contains(&format!("\n{bubble}\n"))
}

/// The message that a turn answers, as the rows are searched for it.
pub(crate) struct Sent {
    pub submission_id: String,
    /// The words of a note of the gateway, which it stores under no submission id.
    pub note: Option<String>,
    /// Set for a message that the gateway stores hidden, sent when this was the newest row.
    pub hidden_after: Option<i64>,
}

/// The row of that message: the one under its submission id, else the newest one with the words
/// of the note that no earlier turn was found for.
pub(crate) fn message_row(rows: &BTreeMap<i64, Row>, sent: &Sent, kept: &Kept) -> Option<i64> {
    if let Some(after) = sent.hidden_after {
        let mut later = rows.range(after + 1..);
        let first = later.find(|(_, row)| row.starts_hidden);
        return first.map(|(id, _)| hidden_message(*id));
    }
    let mut users = rows.iter().filter(|(_, row)| row.role == USER);
    let id = sent.submission_id.as_str();
    let named = users.clone().find(|(_, row)| submission(row) == Some(id));
    let worded = || {
        let note = sent.note.as_deref()?.trim();
        users.rfind(|(id, row)| !kept.answered.contains_key(id) && says(row, note))
    };
    named.or_else(worded).map(|(id, _)| *id)
}

const BUBBLE: &str = "u:";

/// The id of the bubble of a message sent with this submission id.
pub(crate) fn bubble_id(submission_id: &str) -> String {
    format!("{BUBBLE}{submission_id}")
}

/// The submission id of a bubble that `bubble_id` named.
pub(crate) fn submission_of(bubble_id: &str) -> &str {
    bubble_id.strip_prefix(BUBBLE).unwrap_or(bubble_id)
}

/// The id of the reply that follows a message.
pub(crate) fn reply_id(after: &str) -> String {
    format!("a:{after}")
}

/// Parts the id of a reply from the number of a later message of it.
const NEXT: char = '#';

/// The id of a message of the reply that follows `after`, counted from 0. The first has the id of
/// the reply, so that it stays the same when more follow.
pub(crate) fn message_id(after: &str, number: usize) -> String {
    match number {
        0 => reply_id(after),
        _ => format!("{}{NEXT}{number}", reply_id(after)),
    }
}

/// The id of the first message of the reply that the item with `id` is a message of.
pub(crate) fn first_message(id: &str) -> &str {
    match id.rsplit_once(NEXT) {
        Some((first, number)) if number.parse::<usize>().is_ok() => first,
        _ => id,
    }
}

/// His own bubble, from the text of a message as it is sent or stored.
pub(crate) fn user_item(id: String, time_ms: i64, text: &str, steer: bool) -> Item {
    named_item(id, time_ms, text, steer, &HashMap::new())
}

/// The same, with the files that the text names shown as this device knows them, else by what
/// their paths tell.
fn named_item(
    id: String,
    time_ms: i64,
    text: &str,
    steer: bool,
    known: &HashMap<String, FileRef>,
) -> Item {
    let (typed, named) = attach::parts(text);
    let files = named.iter().map(|file| {
        let found = known.get(file.key()).cloned();
        found.unwrap_or_else(|| file.file_ref())
    });
    Item {
        id,
        time_ms,
        body: ItemBody::User {
            text: words(&typed),
            steer,
            voice_seconds: None,
            files: files.collect(),
            not_sent: None,
        },
    }
}

/// Puts the files that are known into his bubble, in the place of what its text tells.
pub(crate) fn show_files(item: &mut Item, known: Vec<FileRef>) {
    if let ItemBody::User { files, .. } = &mut item.body
        && !known.is_empty()
    {
        *files = known;
    }
}

/// The quiet item of a message of another bot.
pub(crate) fn peer_item(id: String, time_ms: i64, peer: &Peer, bots: &[Bot]) -> Item {
    Item {
        id,
        time_ms,
        body: ItemBody::Peer {
            from: dm::sender(bots, peer),
            markdown: peer.markdown.to_string(),
            parts: Vec::new(),
        },
    }
}

/// What stands for the note of the end of background processes: the message of each bot that
/// answered one of his bot's, then the quiet lines. The first item has `id`.
pub(crate) fn end_items(id: &str, time_ms: i64, ends: Ends, bots: &[Bot]) -> Vec<Item> {
    let answers = ends.answers.into_iter().map(|answer| {
        let from = dm::shown(bots, &answer.to);
        match answer.reply.filter(|markdown| !silent::is_silent(markdown)) {
            Some(markdown) => ItemBody::Peer {
                from,
                markdown,
                parts: Vec::new(),
            },
            None => ItemBody::Receipt {
                text: format!("{NO_REPLY_FROM}{from}"),
            },
        }
    });
    let line = ends.line.map(|text| ItemBody::Receipt { text });
    let bodies = answers.chain(line).enumerate();
    bodies
        .map(|(number, body)| Item {
            id: match number {
                0 => id.to_string(),
                _ => format!("{id}:{number}"),
            },
            time_ms,
            body,
        })
        .collect()
}

/// Items that this device saw and the rows do not have.
pub(crate) struct Mark {
    /// The row that they follow, and how many of the calls after it that started subagents.
    after_row: i64,
    after_calls: usize,
    /// Set for a turn that is not among the rows: they go when the rows have it.
    unstored: Option<Sent>,
    items: Vec<Item>,
}

impl Mark {
    /// Its items are a turn of the bot, and not something that stood in one.
    fn is_turn(&self) -> bool {
        let ran = |item: &Item| matches!(item.body, ItemBody::Ran { .. });
        self.unstored.is_some() && !self.items.iter().any(ran)
    }
}

/// When the failure was heard, and its line.
type Failure = (i64, ItemBody);

/// What this device knows about finished turns beside their rows.
#[derive(Default)]
pub(crate) struct Kept {
    /// The id that the bubble of a row had while its turn was live.
    names: HashMap<i64, String>,
    /// Row of a note without a submission id → the id that its bubble had while the answer to
    /// it was live.
    answered: HashMap<i64, String>,
    /// The row that a turn began with → its steps as they were seen. Only that says how long they
    /// took and which failed.
    steps: HashMap<i64, Vec<Work>>,
    /// The row that a failed turn ended on → its line and when it was heard, where no row of the
    /// turn records the failure: a chat that is too long for the model gets none.
    failed: HashMap<i64, Failure>,
    /// In row order.
    marks: Vec<Mark>,
    /// What the files that were sent from here show, by the key that a stored copy of the
    /// message gives them back under.
    files: HashMap<String, FileRef>,
}

impl Kept {
    pub fn knows(&mut self, attached: &Attached) {
        let pictures = attached.carried.pictures.iter();
        let pictures = pictures.map(|(path, _)| attach::key(path, true));
        let others = attached.carried.references.iter();
        let others = others.map(|r| attach::referred(r).unwrap_or(r));
        let keys = pictures.chain(others).map(str::to_string);
        self.files.extend(keys.zip(attached.files.iter().cloned()));
    }

    fn mark(
        &mut self,
        after_row: i64,
        after_calls: usize,
        unstored: Option<Sent>,
        items: Vec<Item>,
    ) {
        self.marks.push(Mark {
            after_row,
            after_calls,
            unstored,
            items,
        });
        // Stable: marks of one row keep the order in which they came.
        self.marks.sort_by_key(|m| m.after_row);
    }

    /// A command that was answered by itself, which no row will ever hold.
    pub fn keep_ran(&mut self, after_row: i64, turn: &Turn) {
        let items = turn.items(&Asked::default(), &[], &[]);
        // He typed it after all that the reply of that row did, its calls among it.
        self.mark(after_row, usize::MAX, Some(turn.sent()), items);
    }

    /// Keeps a receipt that came when no live turn was being received here (e.g. a chat opened
    /// mid-turn via `session.resume`).
    pub fn keep_receipt(&mut self, after_row: i64, receipt: Item) {
        self.mark(after_row, usize::MAX, None, vec![receipt]);
    }

    /// Drops a receipt kept by `keep_receipt` if its answer failed to reach the gateway.
    pub fn forget_receipt(&mut self, item_id: &str) {
        self.marks.retain_mut(|mark| {
            mark.items.retain(|item| item.id != item_id);
            !mark.items.is_empty()
        });
    }

    /// The transcript was read anew: what is about rows that are no longer in it goes. A command's
    /// line that stood after `last`, the newest row until now, stands after the newest one:
    /// `/compress` writes the rows anew under its own line.
    /// `more`: the transcript has older rows than the held ones, which are not gone.
    pub fn forget_the_gone(&mut self, rows: &BTreeMap<i64, Row>, last: Option<i64>, more: bool) {
        let first = rows.keys().next().copied().filter(|_| more);
        let there = |row: &i64| rows.contains_key(row) || first.is_some_and(|first| *row < first);
        self.names.retain(|row, _| there(row));
        self.answered.retain(|row, _| there(row));
        self.steps.retain(|row, _| there(row));
        self.failed.retain(|row, _| there(row));
        let end = rows.keys().next_back().copied().unwrap_or(0);
        // A mark after no row at all stood in a transcript that had none yet.
        self.marks.retain_mut(|mark| {
            if mark.after_row == 0 || rows.contains_key(&mark.after_row) {
                return true;
            }
            let ran = |item: &Item| matches!(item.body, ItemBody::Ran { .. });
            let stays = Some(mark.after_row) == last && mark.items.iter().any(ran);
            if !stays && there(&mark.after_row) {
                return true;
            }
            mark.after_row = end;
            stays
        });
    }

    /// Takes out a message that did not go.
    pub fn forget_unsent(&mut self, item_id: &str) -> bool {
        let mut found = false;
        self.marks.retain_mut(|mark| {
            let held = mark.items.len();
            mark.items
                .retain(|item| item.id != item_id || !unsent::is_marked(item));
            found |= mark.items.len() < held;
            !mark.items.is_empty()
        });
        found
    }

    /// Takes over what the rows of a turn do not say: the ids of its steers, where its receipts
    /// stood, and the steers that the gateway dropped. `own`: the row of its message, or what
    /// stands for it when a long turn has more rows than are held.
    pub fn keep(&mut self, rows: &BTreeMap<i64, Row>, own: Option<i64>, turn: &Turn) {
        let sent = Some(turn.submission_id.as_str());
        let Some(own) = own else {
            let last = rows.keys().next_back().copied().unwrap_or_default();
            // Without rows there is nothing to say about the other bots.
            let mut items = turn.items(&Asked::default(), &[], &[]);
            turn.worked(Vec::new(), true).put(&mut items, 0);
            self.mark(last, usize::MAX, Some(turn.sent()), items);
            return;
        };
        let held = rows.contains_key(&own);
        // What only stands for the message is no row to keep anything by.
        if held || turn.row == Some(own) || turn.hidden {
            if !turn.steps.is_empty() {
                self.steps.insert(own, turn.steps.clone());
            }
            if rows.get(&own).and_then(submission) != sent {
                self.answered.insert(own, turn.bubble_id().to_string());
            }
        }
        // A steer that no held row is may be in one before them.
        let stored_here = |id: &i64| turn.row == Some(*id) || rows.contains_key(id);
        let all_steers_held =
            held || !turn.user_rows.is_empty() && turn.user_rows.iter().all(stored_here);
        let end = turn.final_row.unwrap_or(i64::MAX);
        let is_named_steer = |row: &Row| {
            let id = submission(row);
            id.is_some() && turn.cuts.iter().any(|c| c.stored_as.as_deref() == id)
        };
        let of_turn: Vec<(i64, &Row)> = rows
            .iter()
            .filter(|(id, _)| **id > own && **id <= end)
            // Up to the next message of its own. A steer may carry a submission id too.
            .take_while(|(_, row)| {
                row.role != USER
                    || row.display_kind.as_deref() == Some(STEER)
                    || is_named_steer(row)
                    || submission(row).is_none_or(|s| Some(s) == sent)
            })
            .map(|(id, row)| (*id, row))
            .collect();
        let last = of_turn.last().map_or(own, |(id, _)| *id);

        // The row that the cut before stands at.
        let mut floor = own;
        for (number, cut) in turn.cuts.iter().enumerate() {
            if cut.is_steer() {
                let own_row = of_turn.iter().find(|(id, row)| {
                    // By the name that the gateway gave it, else by its words.
                    let is_it = match cut.stored_as.as_deref() {
                        Some(name) => submission(row) == Some(name),
                        None => says(row, cut.text().trim()),
                    };
                    row.role == USER && !self.names.contains_key(id) && is_it
                });
                // The last steer of a joined row names it, so that the reply below keeps its id.
                let joined = || {
                    let mut his = of_turn.iter().filter(|(_, row)| row.role == USER);
                    his.find(|(_, row)| holds(row, cut.text().trim()))
                };
                match own_row.or_else(joined) {
                    Some((id, _)) => {
                        self.names.insert(*id, cut.item.id.clone());
                        floor = *id;
                    }
                    // One that did not go is kept, and one that the gateway took and then
                    // dropped says so too, with no reason.
                    None if all_steers_held || unsent::is_marked(&cut.item) => {
                        let mut item = cut.item.clone();
                        if !unsent::is_marked(&item) {
                            unsent::mark(&mut item, None);
                        }
                        self.mark(last, usize::MAX, None, vec![item]);
                    }
                    None => {}
                }
            } else {
                // It stays after all that was above it while the turn ran: what was stored when
                // it was made, and what had streamed by then. The streamed text alone does not
                // say it: a turn may have been taken up midway, or have a gap.
                let saved: Vec<Stored> = of_turn
                    .iter()
                    .flat_map(|(id, row)| stored(*id, row))
                    .collect();
                let above = &saved[..turn.saved_above(number, &saved)];
                // A call that was not heard is above it only where the running view read the
                // rows. Elsewhere that view placed it by the messages, below one that ends there.
                let read = if turn.needs_rows() { above } else { &[] };
                let mut calls = turn.calls_above(number);
                calls.extend(read.iter().filter_map(|entry| match entry {
                    Stored::Called(_, call) => Some(call.call_id.as_str()),
                    Stored::Said(..) => None,
                }));
                let stood_above = |call: &&Delegation| calls.contains(&call.call_id.as_str());
                let last_said = above.iter().rev().find_map(|entry| match entry {
                    Stored::Said(id, ..) => Some(*id),
                    Stored::Called(..) => None,
                });
                let last_above = of_turn.iter().rev().find(|(id, row)| {
                    Some(*id) == last_said || row.called.iter().any(|call| stood_above(&call))
                });
                let after = last_above.map_or(floor, |(id, _)| floor.max(*id));
                floor = after;
                let called = rows.get(&after).map_or(&[][..], |row| &row.called);
                let called = called.iter().take_while(stood_above).count();
                self.mark(after, called, None, vec![cut.item.clone()]);
            }
        }

        if let Some(line) = &turn.failed {
            // Up to the next message that is no steer of it: what follows is of another turn.
            let steered = |id: &i64, row: &Row| {
                row.display_kind.as_deref() == Some(STEER) || self.names.contains_key(id)
            };
            let rows_of_it = of_turn
                .iter()
                .take_while(|(id, row)| row.role != USER || steered(id, row));
            let noted = |(_, row): &(i64, &Row)| row.display_kind.as_deref() == Some(FAILED_TURN);
            if !rows_of_it.clone().any(noted) {
                let end = rows_of_it.last().map_or(own, |(id, _)| *id);
                self.failed.insert(end, (turn.heard_ms, line.clone()));
            }
        }
    }
}

/// Puts the line of a failure into the reply that it ends. `failure`: the row that it follows,
/// when it was, and the line. `after`: what a reply that it opens follows.
fn say_failure(
    failure: Option<(i64, &Failure)>,
    turn: &mut Current,
    reply: &mut Option<(String, i64, Option<String>)>,
    parts: &mut Vec<Part>,
    after: Option<&str>,
    answering: &mut Option<String>,
) {
    let Some((row_id, (time_ms, line))) = failure else {
        return;
    };
    turn.last_ms = turn.last_ms.max(Some(*time_ms));
    reply.get_or_insert_with(|| {
        let after = after.map_or_else(|| format!("r{row_id}"), str::to_string);
        (after, *time_ms, answering.take())
    });
    parts.push(Part::Said(*time_ms, line.clone()));
}

/// The items of the stored rows, in row order, and whom this bot has asked where they end. The
/// rows from the first live turn on are left out: the live items stand for them. `running` is
/// the row of its message, or what stands for it. `bots` give the names of the ones that answered.
pub(crate) fn items(
    rows: &BTreeMap<i64, Row>,
    before: &Before,
    running: Option<i64>,
    kept: &Kept,
    bots: &[Bot],
) -> (Vec<Item>, Asked) {
    let started = Instant::now();
    // The part of it that reads his words and the notes of the gateway.
    let mut in_rules = Duration::ZERO;
    let mut items: Vec<Item> = Vec::new();
    // The messages of the reply that is open, and the calls that started subagents. There can be
    // a call before the first message.
    let mut parts: Vec<Part> = Vec::new();
    // What that reply follows, when its first row was, and whom it says it replies to.
    let mut reply: Option<(String, i64, Option<String>)> = None;
    let mut last_user: Option<String> = None;
    // Who the next reply says it replies to: it answers a message of that bot.
    let mut answering: Option<String> = None;
    let mut asked = Asked::default();
    // The tools that ran after the last row read: see [`Row::ran_after`].
    let mut ran_after: Option<&[String]> = None;
    // What stood among rows that are not held waits for them.
    let first = rows.keys().next().copied().filter(|_| before.more);
    let mut marks = kept
        .marks
        .iter()
        .filter(|m| m.after_row == 0 || first.is_none_or(|first| m.after_row >= first))
        .filter(|m| {
            let stored = |sent| message_row(rows, sent, kept).is_some();
            !m.unstored.as_ref().is_some_and(stored)
        })
        .peekable();

    let close = |parts: &mut Vec<Part>,
                 reply: &mut Option<(String, i64, Option<String>)>,
                 items: &mut Vec<Item>| {
        let mut parts = std::mem::take(parts);
        let (after, began_ms, answers) = match reply.take() {
            Some(reply) => reply,
            None => {
                items.extend(reply_items("", parts));
                return;
            }
        };
        let first = parts.iter_mut().find_map(|part| match part {
            Part::Said(_, ItemBody::Reply { to, .. }) => Some(to),
            _ => None,
        });
        let had_said = first.is_some();
        if let Some(to) = first {
            *to = answers;
        }
        let failed = |part: &Part| matches!(part, Part::Said(_, ItemBody::Failed { .. }));
        match had_said || parts.iter().any(failed) {
            true => {}
            // Every row of it was the marker: the turn leaves one quiet line.
            false => {
                let text = STAYED_SILENT.to_string();
                parts.push(Part::Said(began_ms, ItemBody::Receipt { text }));
            }
        }
        items.extend(reply_items(&after, parts));
    };

    // What follows a mark is a new reply, named after its bubble, or after its receipt.
    let after = |mark: &Mark| {
        let bubble = mark
            .items
            .iter()
            .find(|i| matches!(i.body, ItemBody::User { .. }));
        bubble.or(mark.items.last()).map(|i| i.id.clone())
    };

    let mut turn = Current::before(before);
    // The calls after the last row read.
    let mut called: &[Delegation] = &[];
    // What the bot did after it.
    let mut did: &[Work] = &[];
    // The failure that the row before ended in, and that row.
    let mut unrecorded: Option<(i64, &Failure)> = None;
    for (row_id, row) in rows {
        turn.did(std::mem::replace(&mut did, &row.steps));
        let mut passed = 0;
        while let Some(mark) = marks.next_if(|m| m.after_row < *row_id) {
            let above = mark.after_calls.clamp(passed, called.len());
            parts.extend(called[passed..above].iter().map(Part::Called));
            passed = above;
            // A message that no row holds comes after the failure: its line is said first.
            if mark.unstored.is_some() {
                let failure = unrecorded.take();
                let after = last_user.as_deref();
                say_failure(
                    failure,
                    &mut turn,
                    &mut reply,
                    &mut parts,
                    after,
                    &mut answering,
                );
            }
            close(&mut parts, &mut reply, &mut items);
            if mark.is_turn() {
                turn.next(Current::before(&Before::default()), &mut items);
            }
            items.extend(mark.items.iter().cloned());
            last_user = after(mark);
        }
        let recorded = row.display_kind.as_deref() == Some(FAILED_TURN);
        let failure = unrecorded.take().filter(|_| !recorded);
        let above = last_user.as_deref();
        say_failure(
            failure,
            &mut turn,
            &mut reply,
            &mut parts,
            above,
            &mut answering,
        );
        unrecorded = kept.failed.get(row_id).map(|failure| (*row_id, failure));
        let held = std::mem::replace(&mut called, &row.called);
        // Two pages can both hold a call between them.
        let new = |call: &&Delegation| held.iter().all(|held| held.call_id != call.call_id);
        let before = row.called_before.iter().filter(new);
        parts.extend(held[passed..].iter().chain(before).map(Part::Called));
        // The tools that ran between the row before and this one.
        let ran = std::mem::replace(&mut ran_after, row.ran_after.as_deref());
        for target in ran.into_iter().flatten() {
            asked.wrote_to(target);
        }
        if running.is_some_and(|from| *row_id >= from) {
            // What ran after it is of the live turn, which does not count its own.
            ran_after = None;
            called = &[];
            did = &[];
            break;
        }
        if row.starts_hidden {
            // A turn whose message does not show: what the bot says now answers it.
            close(&mut parts, &mut reply, &mut items);
            let own = hidden_message(*row_id);
            turn.next(Current::began(own, row, kept), &mut items);
            answering = None;
            last_user = Some(hidden_name(own, kept));
        }
        let stored = row.text.as_deref().unwrap_or_default();
        let ruled = Instant::now();
        let typed = (row.role == USER).then(|| words(stored));
        let text = typed.as_deref().unwrap_or(stored);
        if text.trim().is_empty() {
            continue;
        }
        let kind = row.display_kind.as_deref();
        let time_ms = row.timestamp.map(millis).unwrap_or_default();
        // A kept name is that of a steer of this device, whatever the row says.
        let not_steered = row.role == USER && !kept.names.contains_key(row_id);
        let peer = not_steered.then(|| notes::peer(kind, text)).flatten();
        let note = (not_steered && peer.is_none())
            .then(|| notes::note(kind, text))
            .flatten();
        in_rules += ruled.elapsed();
        if let Some(peer) = peer {
            close(&mut parts, &mut reply, &mut items);
            turn.next(Current::began(*row_id, row, kept), &mut items);
            // Named as the live turn of it was, when this device saw it.
            let seen = kept.answered.get(row_id).cloned();
            let id = seen
                .or_else(|| submission(row).map(bubble_id))
                .filter(|id| items.iter().all(|i: &Item| i.id != *id))
                .unwrap_or_else(|| format!("r:{row_id}"));
            answering = asked.hear(&peer, bots);
            last_user = Some(id.clone());
            if !silent::is_silent(peer.markdown) {
                items.push(peer_item(id, time_ms, &peer, bots));
            }
            continue;
        }
        match row.role.as_str() {
            USER if note == Some(Note::StartsTurn) => {
                close(&mut parts, &mut reply, &mut items);
                turn.next(Current::began(*row_id, row, kept), &mut items);
                // The bot worked on the message before this note: what follows answers the note.
                if ran.is_some() {
                    answering = None;
                }
                // Named as the live turn of it was, when this device saw it.
                let seen = kept.answered.get(row_id).cloned();
                let named = seen.or_else(|| submission(row).map(bubble_id));
                if let Some(ends) = notes::process_end(text) {
                    let id = named
                        .clone()
                        .filter(|id| items.iter().all(|i: &Item| i.id != *id))
                        .unwrap_or_else(|| format!("r:{row_id}"));
                    items.extend(end_items(&id, time_ms, ends, bots));
                }
                last_user = named.filter(|id| items.iter().all(|i: &Item| i.id != reply_id(id)));
            }
            USER if note.is_none() => {
                close(&mut parts, &mut reply, &mut items);
                answering = None;
                asked.he_spoke();
                // Kept names are those of steers: a steer may be stored as any other message.
                let steer = kind == Some(STEER) || kept.names.contains_key(row_id);
                if !steer && (!turn.owned || has_owner(row)) {
                    turn.next(Current::began(*row_id, row, kept), &mut items);
                }
                let id = kept
                    .names
                    .get(row_id)
                    .cloned()
                    .or_else(|| {
                        submission(row)
                            .filter(|_| !steer)
                            .map(bubble_id)
                            .filter(|id| items.iter().all(|i: &Item| i.id != *id))
                    })
                    .unwrap_or_else(|| format!("r:{row_id}"));
                last_user = Some(id.clone());
                items.push(named_item(id, time_ms, stored, steer, &kept.files));
            }
            ASSISTANT if is_said(row) => {
                turn.last_ms = turn.last_ms.max(row.timestamp.map(millis));
                turn.replied |= !silent::is_silent(stored);
                reply.get_or_insert_with(|| {
                    let after = last_user.clone().unwrap_or_else(|| format!("r{row_id}"));
                    (after, time_ms, answering.take())
                });
                if !silent::is_silent(stored) {
                    let body = ItemBody::Reply {
                        markdown: stored.trim().to_string(),
                        parts: Vec::new(),
                        streaming: false,
                        to: None,
                    };
                    parts.push(Part::Said(time_ms, body));
                }
            }
            ASSISTANT if kind == Some(FAILED_TURN) => {
                // Without an error it is one that he stopped while Hermes was trying again.
                let about = row.display_metadata.as_ref();
                if let Some((about, error)) =
                    about.and_then(|about| Some((about, about.error.as_deref()?)))
                {
                    let line = failed::line(about.error_surface.as_ref(), None, error);
                    let failure = (time_ms, line);
                    let failure = Some((*row_id, &failure));
                    let above = last_user.as_deref();
                    say_failure(
                        failure,
                        &mut turn,
                        &mut reply,
                        &mut parts,
                        above,
                        &mut answering,
                    );
                }
            }
            _ => {}
        }
    }
    turn.did(did);
    let mut passed = 0;
    for mark in marks {
        let above = mark.after_calls.clamp(passed, called.len());
        parts.extend(called[passed..above].iter().map(Part::Called));
        passed = above;
        if mark.unstored.is_some() {
            let failure = unrecorded.take();
            let after = last_user.as_deref();
            say_failure(
                failure,
                &mut turn,
                &mut reply,
                &mut parts,
                after,
                &mut answering,
            );
        }
        close(&mut parts, &mut reply, &mut items);
        if mark.is_turn() {
            turn.next(Current::before(&Before::default()), &mut items);
        }
        items.extend(mark.items.iter().cloned());
        last_user = after(mark);
    }
    let above = last_user.as_deref();
    say_failure(
        unrecorded,
        &mut turn,
        &mut reply,
        &mut parts,
        above,
        &mut answering,
    );
    parts.extend(called[passed..].iter().map(Part::Called));
    close(&mut parts, &mut reply, &mut items);
    if !turn.runs {
        turn.end(&mut items);
    }
    for target in ran_after.into_iter().flatten() {
        asked.wrote_to(target);
    }
    log::debug!(
        "rows mapped: {} rows to {} items in {} us, {} us of it the word and note rules",
        rows.len(),
        items.len(),
        started.elapsed().as_micros(),
        in_rules.as_micros(),
    );
    (items, asked)
}

/// A time as the gateway writes it for people and machines: `2026-12-31T09:30:00.5+01:00`. Without
/// an offset it is UTC. `None` when it is anything else.
pub(crate) fn millis_of(iso: &str) -> Option<i64> {
    let (date, time) = iso.trim().split_once(['T', ' '])?;
    let mut date = date.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let at = time.find(['Z', '+', '-']).unwrap_or(time.len());
    let (time, offset) = time.split_at(at);
    let offset_minutes = match offset.split_at_checked(1) {
        None | Some(("Z", "")) => 0,
        Some((sign, offset)) => {
            let (hours, minutes) = offset.split_once(':')?;
            let minutes = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
            if sign == "-" { -minutes } else { minutes }
        }
    };
    let mut time = time.splitn(3, ':');
    let (hour, minute) = (
        time.next()?.parse::<i64>().ok()?,
        time.next()?.parse::<i64>().ok()?,
    );
    let second = time.next().unwrap_or("0").parse::<f64>().ok()?;
    let real = (1..=12).contains(&month) && (1..=31).contains(&day);
    if !real || !(0..24).contains(&hour) || !(0..60).contains(&minute) || second >= 61.0 {
        return None;
    }
    // The days since 1970, counted in years that start in March, so that a leap day is the last.
    let (years, months) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let leaps = years.div_euclid(4) - years.div_euclid(100) + years.div_euclid(400);
    let days = years * 365 + leaps + (months * 153 + 2) / 5 + day - 1 - 719_468;
    let minutes = (days * 24 + hour) * 60 + minute - offset_minutes;
    Some(minutes * 60_000 + millis(second))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gateway::recorded::{self, Line};
    use crate::gateway::wire::Transcript;

    /// The last transcript that a scenario read.
    fn stored(version: &str, scenario: &str) -> BTreeMap<i64, Row> {
        let mut pages = recorded::scenario(version, scenario)
            .into_iter()
            .filter_map(|line| match line {
                Line::Response { result, .. } => serde_json::from_value::<Transcript>(result).ok(),
                _ => None,
            });
        let page = pages.next_back().expect("a transcript");
        page.rows
            .into_iter()
            .filter_map(|row| Some((row.row_id?, row)))
            .collect()
    }

    fn lines(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .map(|item| match &item.body {
                ItemBody::User { text, steer, .. } => {
                    format!("{}: {text}", if *steer { "steer" } else { "user" })
                }
                ItemBody::Reply { markdown, .. } => format!("reply: {markdown}"),
                ItemBody::Receipt { text } => format!("receipt: {text}"),
                ItemBody::Failed { reason, .. } => format!("failed: {reason}"),
                ItemBody::Peer { from, markdown, .. } => format!("peer {from}: {markdown}"),
                ItemBody::Ran { command, line, .. } => format!("ran {command}: {line}"),
                ItemBody::Subagents { subagents, .. } => format!("{} subagents", subagents.len()),
                ItemBody::Page { page } => format!("page: {}", page.label),
                ItemBody::Worked { line, .. } => format!("worked: {line}"),
            })
            .collect()
    }

    #[test]
    fn a_written_time_is_the_same_moment_in_every_form() {
        // From `date -d <time> +%s`.
        let cases = [
            ("1970-01-01T00:00:00Z", Some(0)),
            ("2026-12-28T22:40:00+00:00", Some(1_798_497_600_000)),
            ("2026-12-28T23:40:00.250000+01:00", Some(1_798_497_600_250)),
            ("2026-12-28 17:10:00-05:30", Some(1_798_497_600_000)),
            ("2026-12-28T22:40:00", Some(1_798_497_600_000)),
            ("2028-02-29T12:00:00Z", Some(1_835_438_400_000)),
            ("2028-03-01T00:00:00Z", Some(1_835_481_600_000)),
            ("2027-01-01T00:30:00+01:00", Some(1_798_759_800_000)),
            ("2026-13-01T00:00:00Z", None),
            ("tomorrow", None),
            ("", None),
        ];
        for (iso, expected) in cases {
            assert_eq!(millis_of(iso), expected, "{iso}");
        }
    }

    #[test]
    fn a_steer_splits_the_reply_and_the_row_order_wins_over_the_times() {
        for version in recorded::VERSIONS {
            let parts: Vec<String> = (1..=20).map(|n| format!("part{n}")).collect();

            let rows = stored(version, "c-steer");
            let (items, _) = items(&rows, &Before::default(), None, &Kept::default(), &[]);

            assert_eq!(
                lines(&items),
                [
                    "user: Work. [[tool 4 | Running the tool first.]] [[stream 20 0.3]]"
                        .to_string(),
                    "reply: Running the tool first.".to_string(),
                    "steer: STEER also check the logs".to_string(),
                    format!("reply: {}", parts.join(" ")),
                ],
                "{version}"
            );
        }
    }

    fn row(role: &str, text: &str, kind: Option<&str>) -> Row {
        Row {
            row_id: None,
            role: role.to_string(),
            text: Some(text.to_string()),
            timestamp: None,
            display_kind: kind.map(str::to_string),
            display_metadata: None,
            name: None,
            args: None,
            ran_after: None,
            tool_call_id: None,
            called: Vec::new(),
            called_before: Vec::new(),
            steps: Vec::new(),
            reports: Vec::new(),
            starts_hidden: false,
        }
    }

    #[test]
    fn each_message_around_a_tool_is_its_own_and_notes_of_the_gateway_stay_out() {
        let rows = BTreeMap::from([
            (1, row(USER, "Go.", None)),
            (2, row(ASSISTANT, "Checking.", None)),
            (3, row("tool", "{}", None)),
            (4, row(USER, "[model changed]", Some("model_switch"))),
            (5, row(ASSISTANT, "secret", Some("hidden"))),
            (6, row(ASSISTANT, "\n\nDone.", None)),
        ]);

        assert_eq!(
            lines(&items(&rows, &Before::default(), None, &Kept::default(), &[]).0),
            ["user: Go.", "reply: Checking.", "reply: Done."]
        );
    }
}
