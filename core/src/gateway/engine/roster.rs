//! Which bots a reading of the roster is for, and the reading of their sessions. A change names
//! the bots that it is of: the others are not read again.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use futures_util::future::try_join_all;
use serde::Deserialize;
use serde_json::{Value, json};

use super::Gateway;
use crate::gateway::link::LinkError;
use crate::gateway::wire::{Method, Profile, Profiles, SessionList, StoredSession};

/// The rows that one listing holds at the most: of all bots together, or of one bot alone.
const LISTED_ROWS: usize = 500;
/// Of all bots together. One bot is asked for by its name in the same place.
const ALL: &str = "all";

fn path(profile: &str) -> String {
    format!("api/profiles/sessions?profile={profile}&limit={LISTED_ROWS}&archived=include")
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

/// Bot → the rows that the gateway listed of it, at the last reading of it. Empty until the
/// first whole reading.
#[derive(Debug, Default, Clone)]
pub(super) struct Rows(BTreeMap<String, usize>);

impl Rows {
    /// Takes what a reading of `read` listed. `bots` are all that there are.
    pub fn listed(&mut self, bots: &[Profile], read: &Bots, sessions: &[StoredSession]) {
        self.0
            .retain(|name, _| bots.iter().any(|bot| &bot.name == name));
        for bot in bots.iter().filter(|bot| read.has(&bot.name)) {
            let rows = sessions.iter().filter(|s| s.profile == bot.name).count();
            self.0.insert(bot.name.clone(), rows);
        }
    }

    fn total(&self) -> usize {
        self.0.values().sum()
    }

    fn beside(&self, read: &BTreeSet<String>) -> usize {
        let unread = self.0.iter().filter(|(name, _)| !read.contains(*name));
        unread.map(|(_, rows)| rows).sum()
    }
}

impl Gateway {
    /// The bots that there are, those whose sessions were read, and these sessions. More can be
    /// read than was asked for, and the roster shows what a reading of all of them would show.
    /// `listed` has the conversations that were read before.
    pub(super) async fn sessions_of(
        &self,
        asked: Bots,
        rows: &Rows,
        listed: &HashMap<String, i64>,
    ) -> Result<(Vec<Profile>, Bots, Vec<StoredSession>), LinkError> {
        let profiles = self.rpc.call::<Profiles>(Method::Profiles, json!({}));
        let all = path(ALL);
        let all = self.rest.get_tagged::<SessionList>(&all);
        // A listing of all bots that is full leaves rows out, which a listing of one bot alone
        // would show: then only the whole one tells.
        let mut names = match asked {
            Bots::Named(names) if !rows.0.is_empty() && rows.total() < LISTED_ROWS => names,
            _ => {
                let (profiles, sessions) = tokio::try_join!(profiles, all)?;
                return Ok((profiles.profiles, Bots::All, sessions.sessions));
            }
        };
        let profiles = profiles.await?.profiles;
        for bot in &profiles {
            let chat = bot.canonical_session.as_ref();
            let new_chat = chat.is_some_and(|chat| !listed.contains_key(&chat.id));
            if new_chat || !rows.0.contains_key(&bot.name) {
                names.insert(bot.name.clone());
            }
        }
        names.retain(|name| profiles.iter().any(|bot| &bot.name == name));
        let read = try_join_all(
            names
                .iter()
                .map(|name| async { self.rest.get_tagged::<SessionList>(&path(name)).await }),
        )
        .await?;
        let sessions: Vec<StoredSession> = read.into_iter().flat_map(|r| r.sessions).collect();
        // It has filled up since the last reading.
        if rows.beside(&names) + sessions.len() >= LISTED_ROWS {
            let sessions = all.await?.sessions;
            return Ok((profiles, Bots::All, sessions));
        }
        Ok((profiles, Bots::Named(names), sessions))
    }
}
