//! The quota of the AI providers: what the bots' providers said last, and the blocks that the
//! shells draw of it. No number is ever guessed: what is not known is not told.
//!
//! Each bot tells of its own logins, and two bots can be on the same one. What the gateway says of
//! a single login has no id, so only equal limits tell that two of them are one.

use std::collections::{BTreeSet, HashSet};

use crate::view::{Face, QuotaBlock, QuotaLevel, QuotaLimit, QuotaState};

const MINUTE: i64 = 60_000;
/// From this age on a reading is old. The gateway holds its own for as long.
const OLD_AFTER: i64 = 15 * MINUTE;
/// At this age a reading is not shown any more. The gateway holds its own for as long.
const GONE_AFTER: i64 = 6 * 60 * MINUTE;
/// The resets of one limit, as two bots tell it, are no further apart.
const SAME_RESET: i64 = MINUTE;
const STROKES: u32 = 20;
/// The least percent used at which a limit has no longer much leeway.
const MID: u32 = 50;
/// The least percent used at which it is tight.
const TIGHT: u32 = 75;
/// The most bots that all have their face.
const ALL_FACES: usize = 6;
/// How many of more bots have theirs: the others are a number.
const FACES_BEFORE_MORE: usize = 5;
const LIMITED: &str = "Limited";

/// A limit as the provider said it last.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Window {
    pub name: String,
    /// Percent.
    pub used: f64,
    pub resets_ms: Option<i64>,
    /// It is for the whole login, and not for some models only.
    pub whole: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Reading {
    pub windows: Vec<Window>,
    pub read_ms: i64,
    pub gone_ms: i64,
    /// A later read failed.
    pub outdated: bool,
}

impl Reading {
    /// What the gateway gives as live now.
    pub fn live(windows: Vec<Window>, now_ms: i64) -> Self {
        Self {
            windows,
            read_ms: now_ms,
            gone_ms: now_ms + GONE_AFTER,
            outdated: false,
        }
    }

    fn windows(&self, now_ms: i64) -> impl Iterator<Item = &Window> {
        let there = self.gone_ms > now_ms;
        let windows = self.windows.iter().filter(move |_| there);
        windows.filter(move |w| w.resets_ms.is_none_or(|resets_ms| resets_ms > now_ms))
    }

    fn shows(&self, now_ms: i64) -> bool {
        self.windows(now_ms).next().is_some()
    }

    fn state(&self, now_ms: i64) -> QuotaState {
        match self.outdated || now_ms - self.read_ms > OLD_AFTER {
            true => QuotaState::Old {
                read_ms: self.read_ms,
            },
            false => QuotaState::Live,
        }
    }

    /// Whether both are of one login: the same limits with the same resets. Limits that have no
    /// reset must have the same numbers too. Those that have passed count, as one bot may have
    /// been asked before that and the other after.
    fn same_login(&self, other: &Reading) -> bool {
        let pairs = || self.windows.iter().zip(&other.windows);
        let no_reset = self.windows.iter().all(|w| w.resets_ms.is_none());
        self.windows.len() == other.windows.len()
            && pairs().all(|(a, b)| {
                let resets = match (a.resets_ms, b.resets_ms) {
                    (Some(a), Some(b)) => a.abs_diff(b) <= SAME_RESET.unsigned_abs(),
                    (None, None) => !no_reset || a.used == b.used,
                    _ => false,
                };
                a.name == b.name && resets
            })
    }

    /// Takes in what another bot says of the same login: the higher use of each limit is true.
    fn merge(&mut self, other: &Reading) {
        for (window, other) in self.windows.iter_mut().zip(&other.windows) {
            window.used = window.used.max(other.used);
        }
        self.outdated &= other.outdated;
        self.read_ms = self.read_ms.max(other.read_ms);
        self.gone_ms = self.gone_ms.max(other.gone_ms);
    }
}

/// The login is refused for its rate until then, when the gateway knows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Limited {
    pub until_ms: Option<i64>,
}

impl Limited {
    fn holds(&self, now_ms: i64) -> bool {
        self.until_ms.is_none_or(|until_ms| until_ms > now_ms)
    }
}

/// One login of a provider, as a bot tells of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Login {
    /// Only one of several accounts has it.
    pub id: Option<String>,
    pub label: String,
    pub reading: Option<Reading>,
    pub limited: Option<Limited>,
}

/// What one answer says of a provider.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Said {
    pub slug: String,
    pub name: String,
    pub logins: Vec<Login>,
    /// The gateway has tried to read it just now, and there is nothing.
    pub in_vain: bool,
}

/// A provider of a bot.
struct Entry {
    bot_id: String,
    slug: String,
    name: String,
    logins: Vec<Login>,
    /// The last answer had no reading, and the gateway may be busy with it.
    waits: bool,
    /// It was asked for often enough without a reading.
    given_up: bool,
    /// Another bot tells of the same login, so that this one is not asked any more.
    told_by: Option<String>,
}

impl Entry {
    /// What a bot says now. A login that it has no reading of keeps the one from before.
    fn heard(bot_id: &str, said: Said, before: Option<Entry>) -> Self {
        let missing = said.logins.iter().any(|login| login.reading.is_none());
        let nothing = said.logins.iter().all(|login| login.reading.is_none());
        let mut logins = said.logins;
        let (mut given_up, mut told_by) = (said.in_vain, None);
        if let Some(before) = before {
            for login in logins.iter_mut().filter(|login| login.reading.is_none()) {
                let same = before.logins.iter().find(|old| old.id == login.id);
                login.reading = same.and_then(|old| old.reading.clone());
            }
            given_up |= before.given_up;
            told_by = before.told_by.filter(|_| nothing);
        }
        given_up &= missing;
        Self {
            bot_id: bot_id.to_string(),
            slug: said.slug,
            name: said.name,
            logins,
            waits: missing && !given_up,
            given_up,
            told_by,
        }
    }

    fn readings(&self) -> impl Iterator<Item = &Reading> {
        self.logins.iter().filter_map(|l| l.reading.as_ref())
    }
}

/// A block, and the bots that can tell of it.
struct Group<'a> {
    /// The account that it is, of a provider that has several in one bot.
    account_id: Option<&'a str>,
    label: &'a str,
    reading: Option<Reading>,
    limited: Option<Limited>,
    /// The bots on this login that are asked.
    bots: Vec<&'a str>,
}

/// What every bot said last. The bots are in the order of the gateway, and so are the providers
/// of each.
#[derive(Default)]
pub(crate) struct Quotas {
    entries: Vec<Entry>,
}

impl Quotas {
    /// Takes in what some bots answered. `bots` are all that there are, in their order.
    pub fn take(&mut self, bots: &[String], mut answers: Vec<(String, Vec<Said>)>) {
        let mut before = std::mem::take(&mut self.entries);
        for bot in bots {
            let mut own = before.extract_if(.., |entry| entry.bot_id == *bot);
            let Some(at) = answers.iter().position(|(id, _)| id == bot) else {
                self.entries.extend(own);
                continue;
            };
            let mut own: Vec<Entry> = own.by_ref().collect();
            for said in answers.swap_remove(at).1 {
                let known = own.iter().position(|entry| entry.slug == said.slug);
                let known = known.map(|at| own.swap_remove(at));
                self.entries.push(Entry::heard(bot, said, known));
            }
        }
        // A bot that told for others may have left the provider since.
        let there: HashSet<(String, String)> = self
            .entries
            .iter()
            .map(|entry| (entry.bot_id.clone(), entry.slug.clone()))
            .collect();
        for entry in &mut self.entries {
            let teller = entry.told_by.take();
            entry.told_by = teller.filter(|bot| there.contains(&(bot.clone(), entry.slug.clone())));
        }
    }

    /// The bots to ask next: the fewest that can tell of every block, and those that wait for a
    /// first reading. The others stay with what these say from now on.
    pub fn whom(&mut self, now_ms: i64) -> Vec<String> {
        let groups = self.groups(now_ms);
        let blocks = || groups.iter().flat_map(|(_, groups)| groups);
        let tellers: Vec<&[&str]> = blocks().map(|group| group.bots.as_slice()).collect();
        let few = fewest(&tellers);
        let mut told_by = Vec::new();
        for (at, entry) in self.entries.iter().enumerate() {
            let idle = !entry.waits && !few.contains(&entry.bot_id.as_str());
            if entry.told_by.is_some() || !idle || !entry.readings().any(|r| r.shows(now_ms)) {
                continue;
            }
            let same = groups.iter().filter(|(slug, _)| *slug == entry.slug);
            let mut same = same.flat_map(|(_, groups)| groups);
            let own = same.find(|group| group.bots.contains(&entry.bot_id.as_str()));
            let teller = own.and_then(|group| few.iter().find(|bot| group.bots.contains(bot)));
            told_by.extend(teller.map(|bot| (at, bot.to_string())));
        }
        let few: Vec<String> = few.into_iter().map(str::to_string).collect();
        for (at, bot) in told_by {
            let (slug, before) = (
                self.entries[at].slug.clone(),
                self.entries[at].bot_id.clone(),
            );
            self.entries[at].told_by = Some(bot.clone());
            // It told for these up to now.
            let own = self.entries.iter_mut().filter(|entry| entry.slug == slug);
            for entry in own.filter(|entry| entry.told_by.as_ref() == Some(&before)) {
                entry.told_by = Some(bot.clone());
            }
        }
        self.bots(|entry| entry.waits || few.contains(&entry.bot_id))
    }

    /// The bots with a provider that still has no reading.
    pub fn waiting(&self) -> Vec<String> {
        self.bots(|entry| entry.waits)
    }

    fn bots(&self, which: impl Fn(&Entry) -> bool) -> Vec<String> {
        let chosen = self.entries.iter().filter(|entry| which(entry));
        let mut bots: Vec<String> = chosen.map(|entry| entry.bot_id.clone()).collect();
        // The providers of a bot stand together.
        bots.dedup();
        bots
    }

    /// What has no reading by now does not get one: the provider has no such thing, or its read
    /// failed.
    pub fn give_up(&mut self) {
        for entry in self.entries.iter_mut().filter(|entry| entry.waits) {
            entry.waits = false;
            entry.given_up = true;
        }
    }

    /// When the blocks change with nothing but the time.
    pub fn next_change(&self, now_ms: i64) -> Option<i64> {
        let logins = || self.entries.iter().flat_map(|entry| &entry.logins);
        let readings = logins().filter_map(|login| login.reading.as_ref());
        let limited = logins().filter_map(|login| login.limited?.until_ms);
        readings
            .flat_map(|r| {
                let resets = r.windows.iter().filter_map(|w| w.resets_ms);
                resets.chain([r.read_ms + OLD_AFTER + 1, r.gone_ms])
            })
            .chain(limited)
            .filter(|at| *at > now_ms)
            .min()
    }

    /// The groups of each provider, in the order in which the bots name it first.
    fn groups(&self, now_ms: i64) -> Vec<(&str, Vec<Group<'_>>)> {
        let mut slugs: Vec<&str> = Vec::new();
        for entry in &self.entries {
            if !slugs.contains(&entry.slug.as_str()) {
                slugs.push(&entry.slug);
            }
        }
        let groups = slugs.into_iter().map(|slug| {
            let own: Vec<&Entry> = self.entries.iter().filter(|e| e.slug == slug).collect();
            (slug, groups_of(&own, now_ms))
        });
        groups.collect()
    }

    /// What the shells draw. `bot` gives the name and the face of a bot.
    pub fn blocks<'a>(
        &self,
        now_ms: i64,
        bot: impl Fn(&str) -> Option<(&'a str, &'a Face)>,
    ) -> Vec<QuotaBlock> {
        let mut blocks = Vec::new();
        for (slug, groups) in self.groups(now_ms) {
            let own: Vec<&Entry> = self.entries.iter().filter(|e| e.slug == slug).collect();
            let mut accounts: Vec<&str> = Vec::new();
            for id in own
                .iter()
                .flat_map(|e| &e.logins)
                .filter_map(|l| l.id.as_deref())
            {
                if !accounts.contains(&id) {
                    accounts.push(id);
                }
            }
            let several = groups.len().max(accounts.len()) > 1;
            let mut single = false;
            for group in &groups {
                let mut faces = Vec::new();
                let account = match group.account_id {
                    Some(id) => {
                        let at = accounts.iter().position(|known| *known == id);
                        account_name(group.label, at.unwrap_or_default() + 1)
                    }
                    None => {
                        let on_it = own.iter().filter(|entry| {
                            let teller = entry.told_by.as_ref().unwrap_or(&entry.bot_id);
                            group.bots.contains(&teller.as_str())
                        });
                        let (names, theirs): (Vec<&str>, Vec<&Face>) =
                            on_it.filter_map(|entry| bot(&entry.bot_id)).unzip();
                        if several {
                            faces = theirs;
                        }
                        names.join(", ")
                    }
                };
                let shown_faces = match faces.len() {
                    all if all <= ALL_FACES => all,
                    _ => FACES_BEFORE_MORE,
                };
                // The first single login has the plain id, as a provider without a reading has.
                let id = match group.account_id {
                    Some(id) => format!("{slug}/{id}"),
                    None if single => format!("{slug}/{}", group.bots[0]),
                    None => slug.to_string(),
                };
                single |= group.account_id.is_none();
                blocks.push(QuotaBlock {
                    id,
                    name: own[0].name.clone(),
                    account: Some(account).filter(|name| several && !name.is_empty()),
                    more_faces: (faces.len() - shown_faces) as u32,
                    faces: faces.into_iter().take(shown_faces).cloned().collect(),
                    ..shown(group, own.iter().any(|entry| entry.waits), now_ms)
                });
            }
        }
        // Stable, so that both parts keep the order of the gateway.
        blocks.sort_by_key(|block| block.used.is_none());
        blocks
    }
}

/// The logins that the bots have at one provider: those with a reading, and the accounts that are
/// limited. With none of them, one that stands for the provider.
fn groups_of<'a>(entries: &[&'a Entry], now_ms: i64) -> Vec<Group<'a>> {
    let asked = || entries.iter().filter(|entry| entry.told_by.is_none());
    let mut groups: Vec<Group> = Vec::new();
    for entry in asked() {
        for login in &entry.logins {
            let reading = login.reading.as_ref().filter(|r| r.shows(now_ms));
            let limited = login.limited.filter(|limited| limited.holds(now_ms));
            let account_id = login.id.as_deref();
            // A single login that is only limited may be one that another bot has a reading of.
            if reading.is_none() && (account_id.is_none() || limited.is_none()) {
                continue;
            }
            let known = groups.iter_mut().find(|group| match account_id {
                Some(_) => group.account_id == account_id,
                None => {
                    let both = group.reading.as_ref().zip(reading);
                    group.account_id.is_none() && both.is_some_and(|(a, b)| a.same_login(b))
                }
            });
            let Some(group) = known else {
                groups.push(Group {
                    account_id,
                    label: &login.label,
                    reading: reading.cloned(),
                    limited,
                    bots: vec![&entry.bot_id],
                });
                continue;
            };
            group.bots.push(&entry.bot_id);
            group.limited = group.limited.or(limited);
            match (&mut group.reading, reading) {
                // The id says that it is one login, so the later reading is the true one.
                (Some(known), Some(new)) if account_id.is_some() => {
                    if new.read_ms > known.read_ms {
                        *known = new.clone();
                    }
                }
                (Some(known), Some(new)) => known.merge(new),
                (known, new) => {
                    if known.is_none() {
                        *known = new.cloned();
                    }
                }
            }
        }
    }
    if groups.is_empty() {
        let logins = asked().flat_map(|entry| &entry.logins);
        let mut limited = logins.filter_map(|login| login.limited);
        groups.push(Group {
            account_id: None,
            label: "",
            reading: None,
            limited: limited.find(|limited| limited.holds(now_ms)),
            bots: asked().map(|entry| entry.bot_id.as_str()).collect(),
        });
    }
    groups
}

/// The block of a group, without what names it.
fn shown(group: &Group, waits: bool, now_ms: i64) -> QuotaBlock {
    let reading = group.reading.as_ref();
    let windows: Vec<&Window> = reading
        .into_iter()
        .flat_map(|r| r.windows(now_ms))
        .collect();
    let limited = group.limited.filter(|_| windows.is_empty());
    let whole = windows.iter().any(|w| w.whole);
    let counted = windows.iter().filter(|w| w.whole || !whole);
    let used = counted.map(|w| part(w.used, 100)).max();
    let state = match reading {
        Some(reading) => reading.state(now_ms),
        None if waits && limited.is_none() => QuotaState::Reading,
        None => QuotaState::None,
    };
    let old = matches!(state, QuotaState::Old { .. });
    QuotaBlock {
        id: String::new(),
        name: String::new(),
        account: None,
        state,
        note: limited.map(|_| LIMITED.to_string()),
        note_until_ms: limited.and_then(|limited| limited.until_ms),
        used,
        level: used.map_or(QuotaLevel::Plain, |used| level(used, old)),
        faces: Vec::new(),
        more_faces: 0,
        limits: windows.iter().map(|w| limit(w, old)).collect(),
    }
}

/// An old reading may not be so any more, so it has no colour.
fn level(used: u32, old: bool) -> QuotaLevel {
    match used {
        _ if old => QuotaLevel::Plain,
        TIGHT.. => QuotaLevel::Tight,
        MID.. => QuotaLevel::Mid,
        _ => QuotaLevel::Plain,
    }
}

fn limit(window: &Window, old: bool) -> QuotaLimit {
    let used = part(window.used, 100);
    QuotaLimit {
        name: window.name.clone(),
        used,
        strokes: part(window.used, STROKES),
        low: used >= TIGHT,
        level: level(used, old),
        out: used == 100,
        resets_ms: window.resets_ms,
    }
}

/// How many of `whole` parts are used. None only when nothing is used, all only when nothing is
/// left.
fn part(used: f64, whole: u32) -> u32 {
    if used <= 0.0 {
        0
    } else if used >= 100.0 {
        whole
    } else {
        ((used / 100.0 * f64::from(whole)).round() as u32).clamp(1, whole - 1)
    }
}

/// A key that the gateway found in its environment has the name of the variable for a label.
fn account_name(label: &str, number: usize) -> String {
    let of_variable = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
    match label.trim() {
        label if label.chars().all(of_variable) => format!("Account {number}"),
        label => label.to_string(),
    }
}

/// The fewest bots of which each block has one. Of as few, those that come first.
fn fewest<'a>(blocks: &[&[&'a str]]) -> Vec<&'a str> {
    fn pick<'a>(blocks: &[&[&'a str]], few: &mut Vec<&'a str>, more: usize) -> bool {
        let told = |block: &&&[&str]| !block.iter().any(|bot| few.contains(bot));
        let Some(block) = blocks.iter().find(told) else {
            return true;
        };
        more > 0
            && block.iter().any(|bot| {
                few.push(bot);
                pick(blocks, few, more - 1) || few.pop().is_none()
            })
    }
    let blocks: Vec<&[&str]> = blocks.iter().copied().filter(|b| !b.is_empty()).collect();
    let bots: BTreeSet<&str> = blocks
        .iter()
        .flat_map(|block| block.iter().copied())
        .collect();
    for size in 0..=bots.len() {
        let mut few = Vec::new();
        if pick(&blocks, &mut few, size) {
            return few;
        }
    }
    Vec::new()
}
