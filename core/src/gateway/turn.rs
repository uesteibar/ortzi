//! One live turn, in the order in which this device saw it: his bubble, the reply, and what
//! splits the reply, such as a steer or the receipt of an answer.

use std::collections::BTreeMap;
use std::time::Instant;

use super::dm::Asked;
use super::map;
use super::notes;
use super::silent;
use super::wire::TextPlace;
use crate::state::Bot;
use crate::view::{Item, ItemBody, STAYED_SILENT};

pub(super) const NOT_SENT: &str = "Not sent";

#[derive(Default)]
pub(super) struct Segment {
    pub text: String,
    /// The gateway has given its full text.
    pub whole: bool,
    /// When this device first heard of it.
    heard_ms: i64,
}

/// Something that stands inside the reply. The text that had arrived is above it, the text that
/// came later is below it.
pub(super) struct Cut {
    pub item: Item,
    /// A steer that did not reach the bot.
    pub failed: bool,
    /// The submission id of the row that a steer becomes, when the gateway said it.
    pub stored_as: Option<String>,
    /// The last segment that had text, and how far its text had come.
    segment: u32,
    at: usize,
    /// When the first text below it arrived.
    below_ms: Option<i64>,
}

impl Cut {
    pub fn is_steer(&self) -> bool {
        matches!(self.item.body, ItemBody::User { .. })
    }

    /// The text of a steer.
    pub fn text(&self) -> &str {
        match &self.item.body {
            ItemBody::User { text, .. } => text,
            _ => "",
        }
    }
}

pub(super) struct Turn {
    pub bubble: Item,
    /// The gateway started it with a note of its own: its bubble only names the reply.
    pub unsaid: bool,
    pub submission_id: String,
    pub started: bool,
    pub turn_id: Option<String>,
    segments: BTreeMap<u32, Segment>,
    pub cuts: Vec<Cut>,
    /// When the gateway ended it. The stored rows take its place when they arrive.
    pub ended: Option<Instant>,
    /// The last row that the gateway saved for it.
    pub final_row: Option<i64>,
    /// No more will come: it was not sent, or the connection or the last read was lost.
    pub over: bool,
    pub failed: bool,
    /// He stopped it. What still arrives is its text, and nothing works any more.
    pub stopped: bool,
}

impl Turn {
    pub fn new(bubble: Item, submission_id: String) -> Self {
        Self {
            bubble,
            unsaid: false,
            submission_id,
            started: false,
            turn_id: None,
            segments: BTreeMap::new(),
            cuts: Vec::new(),
            ended: None,
            final_row: None,
            over: false,
            failed: false,
            stopped: false,
        }
    }

    /// It runs, or waits for its rows.
    pub fn live(&self) -> bool {
        !self.over
    }

    pub fn bubble_id(&self) -> &str {
        &self.bubble.id
    }

    /// What finds the row of its message.
    fn words(&self) -> Option<&str> {
        match &self.bubble.body {
            ItemBody::User { text, .. } => Some(text),
            _ => None,
        }
    }

    pub fn sent(&self) -> map::Sent {
        let note = self.words().filter(|_| self.unsaid);
        map::Sent {
            submission_id: self.submission_id.clone(),
            note: note.map(str::to_string),
        }
    }

    /// What stands where the message of this turn does: its bubble, or, when he did not write
    /// it, the message of another bot or what a note leaves, if it leaves anything. With it, who
    /// the reply says it replies to.
    fn opening(&self, asked: &Asked, bots: &[Bot]) -> (Vec<Item>, Option<String>) {
        if !self.unsaid {
            return (vec![self.bubble.clone()], None);
        }
        let Some(words) = self.words() else {
            return (Vec::new(), None);
        };
        let (id, time_ms) = (self.bubble.id.clone(), self.bubble.time_ms);
        if let Some(peer) = notes::peer(None, words) {
            let item = map::peer_item(id, time_ms, &peer, bots);
            let items = (!silent::is_silent(peer.markdown)).then_some(item);
            return (items.into_iter().collect(), asked.replies_to(&peer, bots));
        }
        let ends = notes::process_end(words);
        let items = ends.map(|ends| map::end_items(&id, time_ms, ends, bots));
        (items.unwrap_or_default(), None)
    }

    pub fn receives(&self) -> bool {
        !self.over && self.ended.is_none()
    }

    /// Whether its reply is there from the first word on.
    pub fn heard_from_start(&self) -> bool {
        self.segments.get(&0).is_some_and(|s| !s.text.is_empty())
    }

    /// The text of each segment between two places.
    fn parts_between(
        &self,
        from: (u32, usize),
        to: (u32, usize),
    ) -> impl Iterator<Item = (u32, &Segment, &str)> {
        self.segments
            .range(from.0..=to.0)
            .filter_map(move |(number, segment)| {
                let start = if *number == from.0 { from.1 } else { 0 };
                let end = if *number == to.0 {
                    to.1
                } else {
                    segment.text.len()
                };
                let text = segment.text.get(start..end.min(segment.text.len()))?;
                Some((*number, segment, text))
            })
    }

    /// The reply text that was above a cut, from the start of the turn.
    pub fn text_above(&self, cut: &Cut) -> String {
        let parts = self.parts_between((0, 0), (cut.segment, cut.at));
        map::paragraphs(parts.map(|(_, _, text)| text))
    }

    /// What the bot said between two places, each with its time: its messages, or the quiet line
    /// of a reply that was only the marker. `cut`: the one that the first place is of.
    /// `streaming`: whether the text that is last may still grow. A message that may yet be the
    /// marker is left out.
    fn said(
        &self,
        from: (u32, usize),
        to: (u32, usize),
        cut: Option<&Cut>,
        replies_to: &Option<String>,
        streaming: bool,
    ) -> Vec<(i64, ItemBody)> {
        let growing = streaming && self.ended.is_none();
        let last = self.segments.keys().next_back().copied();
        let mut silenced = None;
        let mut replies_to = replies_to.clone();
        let mut said = Vec::new();
        for (number, segment, text) in self.parts_between(from, to) {
            // What a cut left below it of a segment is dated by when it came.
            let below = cut.filter(|_| number == from.0);
            let time_ms = below.and_then(|c| c.below_ms).unwrap_or(segment.heard_ms);
            let is_last = Some(number) == last;
            let grows = growing && !segment.whole && is_last;
            // The last one of an ended turn counts as streaming until the rows are there.
            let counts = grows || (streaming && is_last && self.ended.is_some());
            if silent::is_silent(text) {
                silenced.get_or_insert(time_ms);
                continue;
            }
            let shown = if grows { silent::held(text) } else { text };
            let markdown = shown.trim();
            if !markdown.is_empty() {
                said.push((
                    time_ms,
                    ItemBody::Reply {
                        markdown: markdown.to_string(),
                        streaming: counts,
                        to: replies_to.take(),
                    },
                ));
            }
        }
        if said.is_empty()
            && !growing
            && let Some(time_ms) = silenced
        {
            let text = STAYED_SILENT.to_string();
            said.push((time_ms, ItemBody::Receipt { text }));
        }
        said
    }

    /// `asked` and `bots`: see [`map::items`].
    pub fn items(&self, asked: &Asked, bots: &[Bot]) -> Vec<Item> {
        let (mut items, mut to) = self.opening(asked, bots);
        let mut from = (0, 0);
        let mut after = self.bubble.id.as_str();
        let mut above: Option<&Cut> = None;
        let messages = |after: &str, said: Vec<(i64, ItemBody)>| {
            let said = said.into_iter().enumerate();
            let items = said.map(|(number, (time_ms, body))| Item {
                id: map::message_id(after, number),
                time_ms,
                body,
            });
            items.collect::<Vec<_>>()
        };
        for cut in &self.cuts {
            let said = self.said(from, (cut.segment, cut.at), above, &to, false);
            // Only the first message of a reply says whom it replies to. What follows a steer
            // answers him.
            if !said.is_empty() || cut.is_steer() {
                to = None;
            }
            items.extend(messages(after, said));
            items.push(cut.item.clone());
            if cut.failed {
                items.push(not_sent(&cut.item));
            }
            from = (cut.segment, cut.at);
            after = cut.item.id.as_str();
            above = Some(cut);
        }
        let streaming = !self.over && !self.stopped;
        let said = self.said(from, (u32::MAX, usize::MAX), above, &to, streaming);
        items.extend(messages(after, said));
        if self.failed && !self.unsaid {
            items.push(not_sent(&self.bubble));
        }
        items
    }

    /// Splits the reply where it is now.
    pub fn cut(&mut self, item: Item) {
        let (segment, at) = self.end();
        self.cuts.push(Cut {
            item,
            failed: false,
            stored_as: None,
            segment,
            at,
            below_ms: None,
        });
    }

    /// The gateway said under which submission id it stores a steer.
    pub fn name_cut(&mut self, item_id: &str, stored_as: Option<&str>) {
        if let Some(cut) = self.cuts.iter_mut().find(|c| c.item.id == item_id) {
            cut.stored_as = stored_as.map(str::to_string);
        }
    }

    /// The bot stopped writing to read this steer: what arrived while the steer was on its way
    /// is the end of the text above it, as the gateway stores it. What the bot says next can be
    /// here already. It starts with an empty line, in the same segment or in a new one.
    pub fn end_above(&mut self, item_id: &str) {
        let (last, _) = self.end();
        // With no text above it, there was none to end.
        let of_steer = |c: &&mut Cut| c.item.id == item_id && c.at > 0;
        let Some(cut) = self.cuts.last_mut().filter(of_steer) else {
            return;
        };
        let segment = self.segments.get(&cut.segment);
        let since = segment.and_then(|s| s.text.get(cut.at..));
        let Some(since) = since else {
            return;
        };
        let next = since.find("\n\n");
        cut.at += next.unwrap_or(since.len());
        if next.is_none() && last == cut.segment {
            cut.below_ms = None;
        }
    }

    /// The last segment that has text, and how far its text has come.
    fn end(&self) -> (u32, usize) {
        let last = self.segments.iter().next_back();
        last.map_or((0, 0), |(number, segment)| (*number, segment.text.len()))
    }

    /// Takes a cut away again: the text around it is one reply.
    pub fn uncut(&mut self, item_id: &str) {
        self.cuts.retain(|c| c.item.id != item_id);
    }

    /// The segment of this number, for text that arrived now.
    fn hear(&mut self, number: u32, now_ms: i64) -> &mut Segment {
        if let Some(cut) = self.cuts.last_mut() {
            cut.below_ms.get_or_insert(now_ms);
        }
        self.segments.entry(number).or_insert_with(|| Segment {
            heard_ms: now_ms,
            ..Segment::default()
        })
    }

    /// Puts streamed text where the gateway says it goes. Text after a gap is left out: the full
    /// text of the segment follows.
    pub fn place(&mut self, place: &TextPlace, now_ms: i64) {
        let segment = self.hear(place.segment, now_ms);
        let mut units = 0;
        let mut at = segment.text.len();
        for (index, character) in segment.text.char_indices() {
            if units >= place.offset {
                at = index;
                break;
            }
            units += character.len_utf16();
        }
        if at == segment.text.len() {
            units = segment.text.encode_utf16().count();
            if place.offset > units {
                return;
            }
        }
        segment.text.truncate(at);
        segment.text.push_str(&place.text);
    }

    /// The full text of a segment. An empty one says nothing: what streamed stays.
    pub fn whole(&mut self, place: TextPlace, now_ms: i64) {
        if place.text.is_empty() {
            return;
        }
        self.fill(place.segment, &place.text, now_ms);
    }

    /// Gives a segment its full text. After a steer that ended a reply the bot goes on in the
    /// same segment, and the full text is then only that of the new part: what stands above the
    /// steer stays.
    fn fill(&mut self, number: u32, text: &str, now_ms: i64) {
        let of_segment = self.cuts.iter().rev().find(|c| c.segment == number);
        let above = of_segment.map_or(0, |c| c.at);
        let segment = self.hear(number, now_ms);
        segment.whole = true;
        // It has streamed.
        if segment.text.trim_end().ends_with(text.trim()) {
            return;
        }
        let kept = segment.text.get(..above).unwrap_or_default();
        segment.text = if text.trim_start().starts_with(kept.trim()) {
            text.to_string()
        } else {
            format!("{kept}{text}")
        };
    }

    /// The final text is that of the last segment, which may not have streamed.
    pub fn finish(&mut self, text: &str, now_ms: i64) {
        let last = self.segments.iter().next_back();
        let number = match last {
            Some((number, segment)) if segment.whole => {
                if segment.text.trim_end().ends_with(text.trim()) {
                    return;
                }
                number + 1
            }
            Some((number, _)) => *number,
            None => 0,
        };
        if !text.is_empty() {
            self.fill(number, text, now_ms);
        }
    }
}

/// The line under a bubble whose message did not reach the bot.
pub(super) fn not_sent(bubble: &Item) -> Item {
    Item {
        id: format!("x:{}", bubble.id),
        time_ms: bubble.time_ms,
        body: ItemBody::Receipt {
            text: NOT_SENT.to_string(),
        },
    }
}
