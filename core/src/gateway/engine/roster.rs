//! Which bots a reading of the roster is for, and the reading of their sessions. A change names
//! the bots that it is of: the others are not read again.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};

use futures_util::future::try_join_all;
use serde::Deserialize;
use serde_json::{Value, json};

use super::Gateway;
use crate::gateway::link::LinkError;
use crate::gateway::session::KEPT_SOURCES;
use crate::gateway::wire::{Method, Profile, Profiles, SessionList, StoredSession};

/// The rows that one page of the gateway's list holds at the most.
const PAGE_ROWS: usize = 500;
/// The rows that a page has again of the one before it. Sessions that go between the reading of
/// the two move the ones behind them up.
const PAGE_OVERLAP: usize = 50;
/// Of all bots together. One bot is asked for by its name in the same place.
const ALL: &str = "all";

/// The page that begins at `offset` of the sessions of a bot, the latest activity first. The
/// gateway leaves the rows of other sources out, or they would fill the pages.
fn path(profile: &str, offset: usize) -> String {
    let sources = KEPT_SOURCES.join(",");
    format!(
        "api/profiles/sessions?profile={profile}&limit={PAGE_ROWS}&archived=include\
         &sources={sources}&offset={offset}"
    )
}

/// The sessions of the pages that were read: each once, where it came first and as it was read
/// last. Pages overlap, and a pinned session comes with every one of them.
#[derive(Default)]
struct Pages {
    sessions: Vec<StoredSession>,
    /// Profile and id → the place in `sessions`.
    places: HashMap<(String, String), usize>,
}

impl Pages {
    /// Takes one page, and says whether it had a session that none before it had.
    fn add(&mut self, page: Vec<StoredSession>) -> bool {
        let before = self.sessions.len();
        for session in page {
            match (self.places).entry((session.profile.clone(), session.id.clone())) {
                Entry::Occupied(place) => self.sessions[*place.get()] = session,
                Entry::Vacant(place) => {
                    place.insert(self.sessions.len());
                    self.sessions.push(session);
                }
            }
        }
        self.sessions.len() > before
    }
}

/// The bots that a change is of, or that a reading is for.
#[derive(Debug, Clone)]
pub(crate) enum Bots {
    All,
    Named(BTreeSet<String>),
}

/// None of them.
impl Default for Bots {
    fn default() -> Self {
        Self::Named(BTreeSet::new())
    }
}

impl Bots {
    /// What a change event of the gateway names. One that names no bot, or that says to read
    /// everything anew, is of all of them.
    pub fn changed(payload: &Value) -> Self {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Moved {
            profiles: BTreeSet<String>,
            full_refresh: bool,
        }
        let moved = Moved::deserialize(payload).unwrap_or_default();
        if moved.full_refresh || moved.profiles.is_empty() {
            Self::All
        } else {
            Self::Named(moved.profiles)
        }
    }

    pub fn one(bot: &str) -> Self {
        Self::Named(BTreeSet::from([bot.to_string()]))
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Self::Named(names) if names.is_empty())
    }

    pub fn has(&self, bot: &str) -> bool {
        match self {
            Self::All => true,
            Self::Named(names) => names.contains(bot),
        }
    }

    pub fn add(&mut self, other: Self) {
        match (self, other) {
            (Self::All, _) => {}
            (these, Self::All) => *these = Self::All,
            (Self::Named(names), Self::Named(more)) => names.extend(more),
        }
    }
}

impl Gateway {
    /// The bots that there are, those whose sessions were read, and these sessions. More can be
    /// read than was asked for. `known` are the bots that were read before, and `listed` has
    /// their conversations.
    pub(super) async fn sessions_of(
        &self,
        asked: Bots,
        known: &[String],
        listed: &HashMap<String, i64>,
    ) -> Result<(Vec<Profile>, Bots, Vec<StoredSession>), LinkError> {
        let profiles = self.rpc.call::<Profiles>(Method::Profiles, json!({}));
        // No bot is known before the first reading of all of them.
        let mut names = match asked {
            Bots::Named(names) if !known.is_empty() => names,
            _ => {
                let (profiles, sessions) = tokio::try_join!(profiles, self.every_session(ALL))?;
                return Ok((profiles.profiles, Bots::All, sessions));
            }
        };
        let profiles = profiles.await?.profiles;
        for bot in &profiles {
            let chat = bot.canonical_session.as_ref();
            let new_chat = chat.is_some_and(|chat| !listed.contains_key(&chat.id));
            if new_chat || !known.contains(&bot.name) {
                names.insert(bot.name.clone());
            }
        }
        names.retain(|name| profiles.iter().any(|bot| &bot.name == name));
        let read = try_join_all(names.iter().map(|name| self.every_session(name))).await?;
        let sessions = read.into_iter().flatten().collect();
        Ok((profiles, Bots::Named(names), sessions))
    }

    /// Every session of a UI source that a bot has, or that all of them have: page after page.
    async fn every_session(&self, profile: &str) -> Result<Vec<StoredSession>, LinkError> {
        let read = |offset| async move {
            let path = path(profile, offset);
            let page = self.rest.get_tagged::<SessionList>(&path).await?;
            Ok::<_, LinkError>(page.sessions)
        };
        let mut pages = Pages::default();
        let mut offset = 0;
        loop {
            let page = read(offset).await?;
            // A page that is not full is the last. One with nothing new ends it too: a gateway
            // that took no `offset` would send the first one for ever.
            let full = page.len() >= PAGE_ROWS;
            if !pages.add(page) || !full {
                break;
            }
            offset += PAGE_ROWS - PAGE_OVERLAP;
        }
        // A session with news between two of these readings went to the front again, where
        // the page that was read before does not have it.
        if offset > 0 {
            pages.add(read(0).await?);
        }
        Ok(pages.sessions)
    }
}
