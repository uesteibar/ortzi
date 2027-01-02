//! "/" at the start of a message: the skills that the composer lists for a name in the making,
//! and whether a message starts with a skill or a command of the gateway.

use std::cmp::Reverse;
use std::collections::HashSet;

use crate::chat_files::in_words;
use crate::finder::{self, At, Text};
use crate::project;
use crate::view::{ItemBody, SlashList, SlashRow};

const SLASH: char = '/';
/// The signs that the gateway can put before the text of a skill.
const SIGNS: [char; 2] = ['\u{26a1}', '\u{25a3}'];
/// The description is searched for a name of at least this many letters.
const ABOUT_FROM: usize = 3;

/// Whose skills: those of a session, which can have a project's own, or those of a bot.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Scope {
    Conversation(String),
    Bot(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Skill {
    /// Without the slash.
    pub name: String,
    pub about: String,
    /// How often it was used.
    pub usage: u64,
    /// It came with Hermes.
    pub bundled: bool,
}

/// What a gateway has after a "/".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Catalog {
    skills: Vec<Skill>,
    /// Every skill, command and other name of a command, in lowercase and without the slash.
    known: HashSet<String>,
}

/// The name in the making: the text is "/" and then a name, with no space and no second "/".
fn asked(text: &str) -> Option<&str> {
    let name = text.strip_prefix(SLASH)?;
    (!name.contains(|c: char| c == SLASH || c.is_whitespace())).then_some(name)
}

/// Whether the text can start with a skill or a command: only then is a catalog of use.
pub(crate) fn starts_one(text: &str) -> bool {
    text.starts_with(SLASH)
}

/// `/compress` and its other name.
const COMPRESS: [&str; 2] = ["/compress", "/compact"];
/// With one of these it only says what it would do.
const PREVIEW: [&str; 2] = ["--preview", "--dry-run"];

/// Whether the text is the command that compresses the chat.
pub(crate) fn compresses(text: &str) -> bool {
    let mut words = text.split_whitespace();
    let named = words
        .next()
        .is_some_and(|first| COMPRESS.iter().any(|name| first.eq_ignore_ascii_case(name)));
    named && !words.any(|word| PREVIEW.contains(&word))
}

/// The quiet line of a command that was answered by itself.
pub(crate) fn ran(typed: &str, answer: &str) -> ItemBody {
    ItemBody::Ran {
        command: typed.split_whitespace().collect::<Vec<_>>().join(" "),
        line: project::first_line(&in_words(answer)),
        markdown: answer.to_string(),
        parts: Vec::new(),
    }
}

/// Whether there is a list for the text, once its catalog is here.
pub(crate) fn has_list(text: &str) -> bool {
    asked(text).is_some()
}

/// The first line of a text, without the sign of the gateway.
fn line(about: &str) -> String {
    let first = about.trim().lines().next().unwrap_or_default();
    first.trim_start_matches(SIGNS).trim().to_string()
}

impl Catalog {
    pub fn new(skills: Vec<Skill>, commands: impl IntoIterator<Item = String>) -> Self {
        let skills: Vec<Skill> = skills
            .into_iter()
            .map(|skill| Skill {
                about: line(&skill.about),
                ..skill
            })
            .collect();
        let names = commands.into_iter();
        let names = names.chain(skills.iter().map(|skill| skill.name.clone()));
        let known = names.map(|name| name.trim_start_matches(SLASH).to_lowercase());
        Catalog {
            known: known.collect(),
            skills,
        }
    }

    /// Whether the message starts with a skill or a command.
    pub fn knows(&self, text: &str) -> bool {
        let rest = text.strip_prefix(SLASH);
        let name = rest.and_then(|rest| rest.split(char::is_whitespace).next());
        name.is_some_and(|name| self.known.contains(&name.to_lowercase()))
    }

    /// The rows for the text. A name alone: the most used first, without the skills that came
    /// with Hermes and were never used. A search: the start of the name, then the start of a
    /// later word of it, then the middle of a word, then the start of a word of the description,
    /// and within each the most used first.
    pub fn rows(&self, text: &str) -> Vec<SlashRow> {
        let Some(name) = asked(text) else {
            return Vec::new();
        };
        let term = Text::new(name);
        let term = term.letters();
        let mut found: Vec<_> = self
            .skills
            .iter()
            .filter_map(|skill| {
                if term.is_empty() {
                    let unused = skill.bundled && skill.usage == 0;
                    return (!unused).then_some((At::Start, false, skill, (0, 0)));
                }
                if let Some((at, start)) = Text::new(&skill.name).find(term) {
                    let places = finder::places(&skill.name);
                    let mark = (places[start].0, places[start + term.len() - 1].1);
                    return Some((at, false, skill, mark));
                }
                let told =
                    term.len() >= ABOUT_FROM && Text::new(&skill.about).starts_a_word_with(term);
                told.then_some((At::MidWord, true, skill, (0, 0)))
            })
            .collect();
        found.sort_by_key(|&(at, only_about, skill, _)| {
            (only_about, at, Reverse(skill.usage), &skill.name)
        });
        let rows = found.into_iter().map(|(_, _, skill, (from, to))| SlashRow {
            name: skill.name.clone(),
            about: skill.about.clone(),
            from,
            to,
        });
        rows.collect()
    }

    /// The answer for the text, from this catalog.
    pub fn list(&self, text: &str) -> SlashList {
        SlashList {
            rows: self.rows(text),
            loading: false,
            waits: self.knows(text.trim_start()),
        }
    }
}
