//! One live turn, in the order in which this device saw it: his bubble, the reply, and what
//! splits the reply, such as a steer or the receipt of an answer.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::time::Instant;

use super::dm::Asked;
use super::map::{self, Kept, Part, Stored, StoredSteer};
use super::notes;
use super::silent;
use super::subagents::{Delegation, Report};
use super::unsent::Payload;
use super::wire::TextPlace;
use crate::slash;
use crate::state::Bot;
use crate::steps::{self, Work, Worked};
use crate::view::{Item, ItemBody, STAYED_SILENT};

/// The gateway's segment, and an offset in it, counted in UTF-16 units as the gateway does.
type Offset = (u32, usize);

/// A message of the reply.
#[derive(Default)]
pub(super) struct Segment {
    pub text: String,
    /// The gateway has given its full text.
    pub whole: bool,
    /// When this device first heard of it.
    heard_ms: i64,
}

/// What the rows hold between two places of a reply.
struct Held<'s, 'a> {
    rows: &'s [Stored<'a>],
    /// The streamed messages that they hold too.
    stood: BTreeSet<Offset>,
}

/// Something that stands inside the reply. The text that had arrived is above it, the text that
/// came later is below it.
pub(super) struct Cut {
    pub item: Item,
    /// The submission id of the row that a steer becomes, when the gateway said it.
    pub stored_as: Option<String>,
    /// The last message that had text, and how far its text had come.
    segment: Offset,
    at: usize,
    /// The newest row that was held then: what it and the ones before it say was said before.
    above_row: i64,
    /// A message that was being written, of which nothing is held here, was said before too.
    unheld: bool,
    /// When the first text below it arrived.
    below_ms: Option<i64>,
    /// A steer that was not sent from here, which the rows showed.
    from_rows: bool,
}

impl Cut {
    pub fn is_steer(&self) -> bool {
        matches!(self.item.body, ItemBody::User { .. })
    }

    /// How many of `saved`, the entries of the rows of its turn, were stored when it was made.
    fn held_of(&self, saved: &[Stored]) -> usize {
        // Of a steer that the rows showed, they also say which calls came after it.
        let later = |row: &Stored| match row {
            Stored::Said(id, ..) => *id > self.above_row,
            Stored::Called(id, _) => self.from_rows && *id > self.above_row,
        };
        let past = saved.iter().position(later).unwrap_or(saved.len());
        past + usize::from(self.unheld)
    }

    /// The text of a steer.
    pub fn text(&self) -> &str {
        match &self.item.body {
            ItemBody::User { text, .. } => text,
            _ => "",
        }
    }
}

/// Where the bot started subagents: between two messages, and unlike a cut it leaves the reply one.
struct Place {
    /// How many cuts stand above it.
    cuts: usize,
    /// The last message above it that had text, and how far its text had come.
    above: Option<(Offset, usize)>,
    call: Delegation,
}

pub(super) struct Turn {
    pub bubble: Item,
    /// The gateway started it with a note of its own: its bubble only names the reply.
    pub unsaid: bool,
    /// A widget asked it: the gateway stores its message hidden, and the bubble only names the
    /// reply.
    pub hidden: bool,
    /// He sent it from this device, or steered it here.
    pub mine: bool,
    pub submission_id: String,
    pub started: bool,
    pub turn_id: Option<String>,
    /// The messages, each by where it starts. A segment of the gateway holds one, but a one-shot
    /// turn has all of them in one segment.
    segments: BTreeMap<Offset, Segment>,
    /// Where the last delta ended.
    heard_to: Offset,
    /// Where messages are complete within a segment.
    ends: BTreeSet<Offset>,
    /// The gateway has said where a message is complete, as it does in a one-shot turn.
    one_shot: bool,
    /// Something of the turn did not reach this device.
    missed: bool,
    /// Events of it are gone for good, and no full text of what they held is to come.
    lost: bool,
    /// How many steps were heard when events were last lost.
    steps_before_loss: usize,
    pub cuts: Vec<Cut>,
    /// The calls that started subagents, in their order.
    places: Vec<Place>,
    /// What the bot does, as it was heard, in the order in which it began.
    pub steps: Vec<Work>,
    /// The last message that had begun before the last of them did.
    said_before: Option<Offset>,
    /// By the clock of this device. `None`: it was taken up in its middle, and only its row can
    /// say when it began.
    pub began_ms: Option<i64>,
    /// When something was last heard of it.
    pub heard_ms: i64,
    /// What the note that started it says of subagents.
    pub reports: Vec<Report>,
    /// When the gateway ended it. The stored rows take its place when they arrive.
    pub ended: Option<Instant>,
    /// The last row that the gateway saved for it.
    pub final_row: Option<i64>,
    /// The row of its message, and that one with the ones of its steers, when the gateway said
    /// them.
    pub row: Option<i64>,
    pub user_rows: Vec<i64>,
    /// The rows up to this one were there before it began.
    pub after_row: i64,
    /// He read it after it ended: the row that stores its reply is no news.
    pub read: bool,
    /// No more will come: it was not sent, or the connection or the last read was lost.
    pub over: bool,
    /// What he sent it with, for when the gateway does not take it.
    pub sent_as: Payload,
    /// He stopped it. What still arrives is its text, and nothing works any more.
    pub stopped: bool,
    /// The answer of a command that the gateway answered by itself, with no turn of the bot. It
    /// stores neither, so no row will ever be of this turn.
    pub ran: Option<String>,
    /// The line of its failure, which stands where its reply would be.
    pub failed: Option<ItemBody>,
}

impl Turn {
    pub fn new(bubble: Item, submission_id: String) -> Self {
        Self {
            steps: Vec::new(),
            said_before: None,
            began_ms: Some(bubble.time_ms),
            heard_ms: bubble.time_ms,
            bubble,
            unsaid: false,
            hidden: false,
            mine: false,
            submission_id,
            started: false,
            turn_id: None,
            segments: BTreeMap::new(),
            heard_to: Offset::default(),
            ends: BTreeSet::new(),
            one_shot: false,
            missed: false,
            lost: false,
            steps_before_loss: 0,
            cuts: Vec::new(),
            places: Vec::new(),
            reports: Vec::new(),
            ended: None,
            final_row: None,
            row: None,
            user_rows: Vec::new(),
            after_row: 0,
            read: false,
            over: false,
            sent_as: Payload::default(),
            stopped: false,
            ran: None,
            failed: None,
        }
    }

    /// Whether what he sent is a "/" and nothing else came of it than the end: it can be a
    /// command that the gateway answered by itself.
    pub fn may_have_run_alone(&self) -> bool {
        let command = matches!(&self.bubble.body, ItemBody::User { text, files, .. }
            if slash::starts_one(text) && files.is_empty());
        command && self.started && !self.unsaid && self.segments.is_empty() && self.cuts.is_empty()
    }

    /// Whether this is his `/compress` with no answer yet. The gateway sends no status for it,
    /// and drops a steer that it takes meanwhile.
    pub fn compresses(&self) -> bool {
        let typed = matches!(&self.bubble.body, ItemBody::User { text, files, not_sent: None, .. }
            if slash::compresses(text) && files.is_empty());
        typed
            && self.ran.is_none()
            && self.failed.is_none()
            && !self.unsaid
            && self.segments.is_empty()
            && self.cuts.is_empty()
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
            hidden_after: self.hidden.then_some(self.after_row),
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
        let first = self.segments.get(&Offset::default());
        first.is_some_and(|s| !s.text.is_empty())
    }

    /// Whether the stored rows have to say what the bot said before: something of the turn did
    /// not reach this device, and no full text of it is to come. That is so in a one-shot turn,
    /// in a turn that was not heard from its start, which may be one, and once events are gone
    /// of a turn that another device steers: what it said after a steer shows below it.
    pub fn needs_rows(&self) -> bool {
        let steered_elsewhere = || self.cuts.iter().any(|cut| cut.from_rows);
        self.missed
            && (self.one_shot || !self.heard_from_start() || self.lost && steered_elsewhere())
    }

    /// The bot starts subagents, here. Told again, the call stays where it was.
    pub fn call(&mut self, call: Delegation) {
        if self.calls().all(|held| held.call_id != call.call_id) {
            self.places.push(Place {
                cuts: self.cuts.len(),
                above: self.segments.keys().next_back().map(|_| self.end()),
                call,
            });
        }
    }

    /// The gateway runs it, not before `free_ms`, when the turn before it ended.
    pub fn start(&mut self, free_ms: i64) {
        self.started = true;
        self.began_ms = self.began_ms.map(|began_ms| began_ms.max(free_ms));
    }

    /// The bot does something. Told again, the step stays as it is. `live`: it begins now.
    pub fn step(&mut self, mut step: Work, live: bool, now_ms: i64) {
        self.heard_ms = now_ms;
        if self.steps.iter().all(|held| held.id() != step.id()) {
            step.step.started_ms = live.then_some(now_ms);
            self.steps.push(step);
            self.said_before = self.segments.keys().next_back().copied();
        }
    }

    /// A step is over. Its start may not have been heard.
    pub fn end_step(&mut self, step: Work, took_ms: Option<i64>, failed: bool, now_ms: i64) {
        let id = step.id().to_string();
        self.step(step, false, now_ms);
        let held = self.steps.iter_mut().find(|held| held.id() == id);
        if let Some(held) = held.filter(|held| held.runs()) {
            held.end(now_ms, took_ms, failed);
        }
    }

    /// Its steps. `stored`: the ones that the rows hold, which in a long turn begin in its middle.
    pub fn did(&self, stored: Vec<Work>) -> Vec<Work> {
        let in_rows = |seen: &Work| stored.iter().any(|held| held.id() == seen.id());
        // Seen before the first one that the rows have, so it ran before them. With none in
        // both, so did what was heard before events were lost: the rows were read after that.
        let without = match self.heard_from_start() {
            true => self.steps_before_loss,
            false => 0,
        };
        let older = self.steps.iter().position(in_rows).unwrap_or(without);
        let mut steps = self.steps[..older].to_vec();
        steps::join(&mut steps, steps::as_seen(stored, &self.steps));
        steps::join(&mut steps, self.steps.iter().cloned());
        steps
    }

    /// Its line, once it is over. `whole`: no step of it is missing.
    pub fn worked(&self, stored: Vec<Work>, whole: bool) -> Worked {
        let mut steps = self.did(stored);
        for step in steps.iter_mut().filter(|step| step.runs()) {
            step.end(self.heard_ms, None, false);
        }
        let last = self.segments.iter().next_back();
        let said = last.filter(|(_, said)| !silent::is_silent(&said.text));
        Worked {
            steps,
            took_ms: self.began_ms.map(|began_ms| self.heard_ms - began_ms),
            whole,
            replied: said.is_some_and(|(number, _)| Some(*number) > self.said_before),
        }
    }

    pub fn calls(&self) -> impl Iterator<Item = &Delegation> {
        self.places.iter().map(|place| &place.call)
    }

    /// The ids of the calls that stand above the cut of this number.
    pub fn calls_above(&self, cut: usize) -> Vec<&str> {
        let above = self.places.iter().filter(|place| place.cuts <= cut);
        above.map(|place| place.call.call_id.as_str()).collect()
    }

    /// The places of the calls that did not reach this device, as the rows tell them: each after
    /// as many messages as it has there.
    fn missed_places(&self, stored: &[Stored]) -> Vec<Place> {
        let mut messages = self
            .segments
            .iter()
            .filter(|(_, s)| !s.text.trim().is_empty());
        let mut above = None;
        let mut missed = Vec::new();
        for row in stored {
            match row {
                Stored::Said(.., text) => {
                    // The rows of a long turn may begin after its first messages.
                    let mut ahead = messages.clone();
                    let next = match ahead.find(|(_, s)| s.text.trim() == text.trim()) {
                        Some(found) => {
                            messages = ahead;
                            Some(found)
                        }
                        None => messages.next(),
                    };
                    above = next.map(|(number, s)| (*number, s.text.len())).or(above);
                }
                Stored::Called(_, call) => {
                    if self.calls().all(|held| held.call_id != call.call_id) {
                        let cuts = self.cuts.iter();
                        let cuts = cuts.filter(|c| Some((c.segment, c.at)) <= above).count();
                        let call = (*call).clone();
                        missed.push(Place { cuts, above, call });
                    }
                }
            }
        }
        missed
    }

    /// Whether the gateway has said that this message is complete.
    fn complete(&self, (segment, from): Offset) -> bool {
        let mut after = self.ends.range((segment, from + 1)..=(segment, usize::MAX));
        after.next().is_some()
    }

    /// The text of each message between two places.
    fn parts_between(
        &self,
        from: (Offset, usize),
        to: (Offset, usize),
    ) -> impl Iterator<Item = (Offset, &Segment, &str)> {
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

    /// How many of `saved`, the entries of all the rows of the turn, stand above the cut of this
    /// number: what was stored when it was made, and what had streamed by then.
    pub fn saved_above(&self, number: usize, saved: &[Stored]) -> usize {
        let Some(cut) = self.cuts.get(number) else {
            return 0;
        };
        let (from, to) = ((Offset::default(), 0), (cut.segment, cut.at));
        let mut through = 0;
        self.stood_for(from, to, saved, &self.calls_above(number), &mut through);
        self.rows_above(number, cut, saved, through)
    }

    /// How many of `saved` stand above this cut, the one of this number. `through`: how many
    /// of them stand for something that streamed above it. A call that was heard below it stays
    /// below, also when its row is read along with what was said before.
    fn rows_above(&self, number: usize, cut: &Cut, saved: &[Stored], through: usize) -> usize {
        let heard_below = |row: &Stored| {
            let mut below = self.places.iter().filter(|place| place.cuts > number);
            matches!(row, Stored::Called(_, call)
                if below.any(|place| place.call.call_id == call.call_id))
        };
        let end = saved.iter().position(heard_below).unwrap_or(saved.len());
        cut.held_of(saved).max(through).min(end)
    }

    /// The streamed messages between two places that the rows hold too: each saved message
    /// stands for one of the stream, in their order. `through` counts the entries of `saved` up
    /// to the last one that stands for something of the stream, here or above. `calls`: the ones
    /// that were heard above the second place.
    fn stood_for(
        &self,
        from: (Offset, usize),
        to: (Offset, usize),
        saved: &[Stored],
        calls: &[&str],
        through: &mut usize,
    ) -> BTreeSet<Offset> {
        let last = self.segments.keys().next_back().copied();
        let mut stood = BTreeSet::new();
        let mut next = *through;
        for (number, segment, text) in self.parts_between(from, to) {
            let part = text.trim();
            if part.is_empty() {
                continue;
            }
            // Of a complete one this device may hold only the start. The one that streams may be
            // saved already, and then it reads the same.
            let complete = segment.whole || self.complete(number);
            let is_last = Some(number) == last;
            let found = saved.iter().skip(next).position(|row| {
                matches!(row, Stored::Said(.., saved)
                    if saved.trim() == part && (complete || is_last)
                        || complete && saved.trim().starts_with(part))
            });
            if let Some(found) = found {
                next += found + 1;
                stood.insert(number);
            }
        }
        let heard = saved.iter().rposition(
            |row| matches!(row, Stored::Called(_, call) if calls.contains(&call.call_id.as_str())),
        );
        *through = next.max(heard.map_or(0, |at| at + 1));
        stood
    }

    /// What the bot said between two places, each with its time: its messages, or the quiet line
    /// of a reply that was only the marker. `cut`: the one that the first place is of. `places`:
    /// the calls between the two, each of which goes where it was made. `streaming`: whether the
    /// text that is last may still grow. A message that may yet be the marker is left out.
    /// `held`: what the rows hold between the two, which comes before what only streamed.
    fn said<'a>(
        &self,
        Range {
            start: from,
            end: to,
        }: Range<(Offset, usize)>,
        cut: Option<&Cut>,
        places: impl Iterator<Item = &'a Place>,
        held: Held<'_, 'a>,
        replies_to: &Option<String>,
        streaming: bool,
    ) -> Vec<Part<'a>> {
        let growing = streaming && self.ended.is_none();
        let last = self.segments.keys().next_back().copied();
        let mut silenced = None;
        let mut replies_to = replies_to.clone();
        let mut parts = Vec::new();
        let mut message = |time_ms: i64, shown: &str, streaming: bool| {
            let markdown = shown.trim();
            (!markdown.is_empty()).then(|| {
                let body = ItemBody::Reply {
                    markdown: markdown.to_string(),
                    parts: Vec::new(),
                    streaming,
                    to: replies_to.take(),
                };
                Part::Said(time_ms, body)
            })
        };
        for row in held.rows {
            match row {
                Stored::Said(_, time_ms, text) => {
                    if !silent::is_silent(text) {
                        parts.extend(message(*time_ms, text, false));
                    }
                }
                Stored::Called(_, call) => parts.push(Part::Called(call)),
            }
        }
        let mut places = places.peekable();
        for (number, segment, text) in self.parts_between(from, to) {
            let start = if number == from.0 { from.1 } else { 0 };
            while let Some(place) = places.next_if(|p| p.above <= Some((number, start))) {
                parts.push(Part::Called(&place.call));
            }
            // What a cut left below it of a segment is dated by when it came.
            let below = cut.filter(|_| number == from.0);
            let time_ms = below.and_then(|c| c.below_ms).unwrap_or(segment.heard_ms);
            let is_last = Some(number) == last;
            let complete = segment.whole || self.complete(number);
            if held.stood.contains(&number) {
                continue;
            }
            let grows = growing && !complete && is_last;
            // The last one of an ended turn counts as streaming until the rows are there.
            let counts = grows || (streaming && is_last && self.ended.is_some());
            if silent::is_silent(text) {
                silenced.get_or_insert(time_ms);
                continue;
            }
            let shown = if grows { silent::held(text) } else { text };
            parts.extend(message(time_ms, shown, counts));
        }
        parts.extend(places.map(|place| Part::Called(&place.call)));
        if !parts.iter().any(is_message)
            && !growing
            && let Some(time_ms) = silenced
        {
            let text = STAYED_SILENT.to_string();
            parts.push(Part::Said(time_ms, ItemBody::Receipt { text }));
        }
        parts
    }

    /// `asked` and `bots`: see [`map::items`]. `stored`: what the rows hold of a turn of which
    /// something did not reach this device.
    pub fn items(&self, asked: &Asked, bots: &[Bot], stored: &[Stored]) -> Vec<Item> {
        // A `/compress` is the quiet line from the start, so that its answer moves nothing.
        let answer = self.ran.as_deref();
        let answer = answer.or_else(|| self.compresses().then_some(""));
        if let (Some(answer), Some(typed)) = (answer, self.words()) {
            return vec![Item {
                id: self.bubble.id.clone(),
                time_ms: self.bubble.time_ms,
                body: slash::ran(typed, answer),
            }];
        }
        let (mut items, mut to) = self.opening(asked, bots);
        let mut from = (Offset::default(), 0);
        let mut after = self.bubble.id.as_str();
        let mut above: Option<&Cut> = None;
        let (saved, missed) = match self.needs_rows() {
            true => (stored, Vec::new()),
            false => (&[][..], self.missed_places(stored)),
        };
        // A call that the rows show stands where they have it.
        let shown_calls: Vec<&str> = saved
            .iter()
            .filter_map(|row| match row {
                Stored::Called(_, call) => Some(call.call_id.as_str()),
                Stored::Said(..) => None,
            })
            .collect();
        let mut places: Vec<&Place> = self
            .places
            .iter()
            .filter(|place| !shown_calls.contains(&place.call.call_id.as_str()))
            .chain(&missed)
            .collect();
        places.sort_by_key(|place| (place.cuts, place.above));
        let of = |cuts: usize| {
            let places = places.iter().copied();
            places.filter(move |place| place.cuts == cuts)
        };
        // How far in `saved` the items are, and what of it the stream has reached.
        let (mut shown, mut through) = (0, 0);
        for (number, cut) in self.cuts.iter().enumerate() {
            let to_here = (cut.segment, cut.at);
            let calls = self.calls_above(number);
            let stood = self.stood_for(from, to_here, saved, &calls, &mut through);
            let end = self.rows_above(number, cut, saved, through).max(shown);
            let rows = &saved[shown..end];
            shown = end;
            let held = Held { rows, stood };
            let said = self.said(from..to_here, above, of(number), held, &to, false);
            // Only the first message of a reply says whom it replies to. What follows a steer
            // answers him.
            if said.iter().any(is_message) || cut.is_steer() {
                to = None;
            }
            items.extend(map::reply_items(after, said));
            items.push(cut.item.clone());
            from = (cut.segment, cut.at);
            after = cut.item.id.as_str();
            above = Some(cut);
        }
        let streaming = !self.over && !self.stopped;
        let end = ((u32::MAX, usize::MAX), usize::MAX);
        let last = of(self.cuts.len());
        let calls = self.calls_above(self.cuts.len());
        let stood = self.stood_for(from, end, saved, &calls, &mut through);
        let rows = &saved[shown..];
        let held = Held { rows, stood };
        let mut said = self.said(from..end, above, last, held, &to, streaming);
        if let Some(line) = &self.failed {
            said.push(Part::Said(self.heard_ms, line.clone()));
        }
        items.extend(map::reply_items(after, said));
        map::one_card_a_page(&mut items, 0);
        items
    }

    /// Splits the reply where it is now. `above_row`: the newest row that is held, all of which was
    /// said before. So was a message that is being written and of which nothing is held here,
    /// though its row is still to come.
    pub fn cut(&mut self, item: Item, above_row: i64) {
        let (segment, at) = self.end();
        let last = self.segments.values().next_back();
        let unheld = last.is_some_and(|segment| segment.text.is_empty());
        self.cuts.push(Cut {
            item,
            stored_as: None,
            segment,
            at,
            above_row,
            unheld,
            below_ms: None,
            from_rows: false,
        });
    }

    /// Takes a steer that the rows show, unless it is one that was sent from here. Taken before,
    /// it is placed again: more of the reply may have arrived since.
    pub fn take_steer(&mut self, steer: &StoredSteer, kept: &Kept) {
        let stored_as = steer.stored_as();
        if stored_as == Some(self.submission_id.as_str()) {
            return;
        }
        let sent_here = |cut: &Cut| {
            let named = stored_as.is_some() && cut.stored_as.as_deref() == stored_as;
            let unnamed = cut.stored_as.is_none() || stored_as.is_none();
            let text = cut.text();
            !cut.from_rows && cut.is_steer() && (named || unnamed && steer.reads_as(text))
        };
        if self.cuts.iter().any(sent_here) {
            return;
        }
        let item = steer.bubble(kept);
        self.uncut(&item.id);

        let above_row = steer.row_id - 1;
        let mut position = self.after_said(&steer.said_before);
        // Not above a steer that was stored before it.
        let before = self.cuts.iter().rfind(|c| c.above_row < above_row);
        position = position.max(before.map_or_else(Default::default, |c| (c.segment, c.at)));
        let later = |c: &Cut| (c.segment, c.at, c.above_row) > (position.0, position.1, above_row);
        let at = self.cuts.iter().position(later).unwrap_or(self.cuts.len());
        for place in &mut self.places {
            if place.cuts > at || place.cuts == at && place.above > Some(position) {
                place.cuts += 1;
            }
        }
        let cut = Cut {
            below_ms: Some(item.time_ms),
            item,
            stored_as: stored_as.map(str::to_string),
            segment: position.0,
            at: position.1,
            above_row,
            unheld: false,
            from_rows: true,
        };
        self.cuts.insert(at, cut);
    }

    /// Where the text of these stored messages ends in what streamed here. A segment may go on
    /// after one of them: the gateway goes on in it after a steer that ended a reply.
    fn after_said(&self, said: &[&str]) -> (Offset, usize) {
        let mut position = (Offset::default(), 0);
        let end = ((u32::MAX, usize::MAX), usize::MAX);
        for saved in said.iter().map(|saved| saved.trim()) {
            let mut parts = self
                .parts_between(position, end)
                .filter(|(_, _, text)| !text.trim().is_empty());
            let end_of = |(number, segment, text): (Offset, &Segment, &str)| {
                let start = if number == position.0 { position.1 } else { 0 };
                let lead = text.len() - text.trim_start().len();
                if let Some(rest) = text.trim_start().strip_prefix(saved)
                    && (rest.trim().is_empty() || rest.trim_start_matches(' ').starts_with('\n'))
                {
                    return Some((number, start + lead + saved.len()));
                }
                let complete = segment.whole || self.complete(number);
                let begun = complete && saved.starts_with(text.trim());
                begun.then_some((number, start + text.len()))
            };
            // With nothing missed, a message that reads otherwise is still the next one.
            let next = match self.missed {
                true => parts.find_map(end_of),
                false => parts.next().map(|part| {
                    let (number, _, text) = part;
                    let start = if number == position.0 { position.1 } else { 0 };
                    end_of(part).unwrap_or((number, start + text.len()))
                }),
            };
            position = next.unwrap_or(position);
        }
        position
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

    /// The last message that has text, and how far its text has come.
    fn end(&self) -> (Offset, usize) {
        let last = self.segments.iter().next_back();
        last.map_or_else(Default::default, |(number, segment)| {
            (*number, segment.text.len())
        })
    }

    /// Takes a cut away again: the text around it is one reply.
    pub fn uncut(&mut self, item_id: &str) {
        let Some(at) = self.cuts.iter().position(|c| c.item.id == item_id) else {
            return;
        };
        self.cuts.remove(at);
        for place in self.places.iter_mut().filter(|place| place.cuts > at) {
            place.cuts -= 1;
        }
    }

    /// The message that starts there, for text that arrived now.
    fn hear(&mut self, number: Offset, now_ms: i64) -> &mut Segment {
        self.heard_ms = now_ms;
        if let Some(cut) = self.cuts.last_mut() {
            cut.below_ms.get_or_insert(now_ms);
        }
        self.segments.entry(number).or_insert_with(|| Segment {
            heard_ms: now_ms,
            ..Segment::default()
        })
    }

    /// Puts streamed text where the gateway says it goes. Text after a gap is left out: the full
    /// text of the message follows, or its row.
    pub fn place(&mut self, place: &TextPlace, now_ms: i64) {
        let length = place.text.encode_utf16().count();
        self.heard_to = (place.segment, place.offset + length);
        // It is of the message that starts at the last end before it.
        let mut ends = self
            .ends
            .range((place.segment, 0)..=(place.segment, place.offset));
        let from = ends.next_back().map_or(0, |end| end.1);
        let offset = place.offset - from;
        let segment = self.hear((place.segment, from), now_ms);
        let mut units = 0;
        let mut at = segment.text.len();
        for (index, character) in segment.text.char_indices() {
            if units >= offset {
                at = index;
                break;
            }
            units += character.len_utf16();
        }
        if at == segment.text.len() {
            units = segment.text.encode_utf16().count();
            if offset > units {
                self.missed = true;
                return;
            }
        }
        segment.text.truncate(at);
        segment.text.push_str(&place.text);
    }

    /// The message that streams is complete: what comes after it is the next one. Said again, it
    /// ends the same one at the same place.
    pub fn end_message(&mut self) {
        self.one_shot = true;
        self.ends.insert(self.heard_to);
    }

    /// Events of the turn are gone for good. Text that goes on where the last one ended has lost
    /// none before it, so so much happened in between that the message was complete.
    pub fn lose(&mut self) {
        self.missed = true;
        self.lost = true;
        self.steps_before_loss = self.steps.len();
        self.ends.insert(self.heard_to);
    }

    /// Whether the rows may know more of it than this device heard.
    pub fn missed(&self) -> bool {
        self.missed
    }

    /// The full text of a segment. An empty one says nothing: what streamed stays.
    pub fn whole(&mut self, place: TextPlace, now_ms: i64) {
        if place.text.is_empty() {
            return;
        }
        self.fill((place.segment, 0), &place.text, now_ms);
    }

    /// Gives a segment its full text. After a steer that ended a reply the bot goes on in the
    /// same segment, and the full text is then only that of the new part: what stands above the
    /// steer stays.
    fn fill(&mut self, number: Offset, text: &str, now_ms: i64) {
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

    /// The final text is that of the last message, which may not have streamed.
    pub fn finish(&mut self, text: &str, now_ms: i64) {
        let last = self.segments.iter().next_back();
        let number = match last {
            Some((number, segment)) if segment.whole || self.complete(*number) => {
                if segment.text.trim_end().ends_with(text.trim()) {
                    return;
                }
                let end = self
                    .ends
                    .last()
                    .filter(|end| !segment.whole && end.0 == number.0);
                end.copied().unwrap_or((number.0 + 1, 0))
            }
            Some((number, _)) => *number,
            None => Offset::default(),
        };
        if !text.is_empty() {
            self.fill(number, text, now_ms);
        }
    }
}

fn is_message(part: &Part) -> bool {
    matches!(part, Part::Said(..))
}
