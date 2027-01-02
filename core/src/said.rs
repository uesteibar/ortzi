//! What was said: the one rule by which words are found in the messages of a conversation. The
//! finder's group "In messages", the message that a result opens at and the find in a chat all go
//! by it.
//!
//! A message holds a text when every word of the text is somewhere in what the message shows.
//! Accents and case do not count (`finder`). What it shows is its text without the signs of
//! Markdown: a shell marks the same words in what it has drawn, with [`Words::marks`].

use std::collections::VecDeque;

use crate::finder::{self, Text};
use crate::view::{Item, ItemBody, TextRange};

/// The messages are asked for words of at least this many letters together.
const ASK_FROM: usize = 3;
/// How much stands before the match in a row of the finder, so that the match is in sight on the
/// narrowest screen, and how much after it.
const BEFORE: usize = 24;
const AFTER: usize = 160;
const CUT: char = '…';

/// The words that he looks for.
pub(crate) struct Words(Vec<(String, Vec<char>)>);

impl Words {
    pub fn new(text: &str) -> Self {
        // The gateway takes a phrase in quotes. Here its words count, as everywhere.
        let words = text.split(|c: char| c.is_whitespace() || c == '"');
        let words = words.map(|word| (word.to_string(), Text::new(word).letters().to_vec()));
        Words(words.filter(|(_, letters)| !letters.is_empty()).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the messages are asked for them.
    pub fn enough(&self) -> bool {
        self.0
            .iter()
            .map(|(_, letters)| letters.len())
            .sum::<usize>()
            >= ASK_FROM
    }

    /// Whether every one of them is in the text.
    pub fn are_in(&self, text: &str) -> bool {
        let text = Text::new(text);
        let holds = |word: &[char]| text.letters().windows(word.len()).any(|here| here == word);
        !self.is_empty() && self.0.iter().all(|(_, letters)| holds(letters))
    }

    /// Those of them that are in the text, as he typed them.
    fn those_in(&self, text: &str) -> String {
        let text = Text::new(text);
        let holds = |word: &[char]| text.letters().windows(word.len()).any(|here| here == word);
        let found = self.0.iter().filter(|(_, letters)| holds(letters));
        let found: Vec<&str> = found.map(|(typed, _)| typed.as_str()).collect();
        found.join(" ")
    }

    /// Every place of any of them in the text, in order and apart.
    pub fn marks(&self, text: &str) -> Vec<TextRange> {
        let read = Text::new(text);
        let letters = read.letters();
        let mut found: Vec<(usize, usize)> = Vec::new();
        for (_, word) in &self.0 {
            let mut at = 0;
            while at + word.len() <= letters.len() {
                if letters[at..].starts_with(word) {
                    found.push((at, at + word.len()));
                    at += word.len();
                } else {
                    at += 1;
                }
            }
        }
        if found.is_empty() {
            return Vec::new();
        }
        found.sort_unstable();
        let places = finder::places(text);
        let mut marks: Vec<TextRange> = Vec::new();
        for (from, to) in found {
            let (from, to) = (places[from].0, places[to - 1].1);
            match marks.last_mut() {
                Some(last) if from <= last.to => last.to = last.to.max(to),
                _ => marks.push(TextRange { from, to }),
            }
        }
        marks
    }

    /// The line of the finder for a text that shows: the words around the first match. `None`:
    /// none of them is in it.
    pub fn line(&self, text: &str) -> Option<Line> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let mark = self.marks(&text).into_iter().next()?;
        let units: Vec<u16> = text.encode_utf16().collect();
        let part = |from: usize, to: usize| String::from_utf16_lossy(&units[from..to]);
        let (from, to) = (mark.from as usize, mark.to as usize);
        Some(Line {
            before: end_of(&part(0, from)),
            hit: part(from, to),
            after: part(to, units.len()).chars().take(AFTER).collect(),
            words: self.those_in(&text),
        })
    }

    /// The newest message that holds them, of those older than `beyond`.
    pub fn newest<'a>(&self, items: &'a [Item], beyond: Option<&str>) -> Option<&'a Item> {
        let end = beyond.and_then(|id| items.iter().position(|item| item.id == id));
        let mut items = items[..end.unwrap_or(items.len())].iter().rev();
        items.find(|item| shown(item).is_some_and(|text| self.are_in(&text)))
    }

    /// The ids of the messages that hold them, the newest first.
    pub fn all(&self, items: &[Item]) -> Vec<String> {
        let found = items.iter().rev();
        let found = found.filter(|item| shown(item).is_some_and(|text| self.are_in(&text)));
        found.map(|item| item.id.clone()).collect()
    }
}

/// The end of what stands before a match, from the start of a word where there is one.
fn end_of(before: &str) -> String {
    let count = before.chars().count();
    if count <= BEFORE {
        return before.to_string();
    }
    let end: String = before.chars().skip(count - BEFORE).collect();
    let from = end.find(' ').map(|at| at + 1).filter(|at| *at < end.len());
    format!("{CUT}{}", &end[from.unwrap_or_default()..])
}

/// The words around a match, on one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub before: String,
    pub hit: String,
    pub after: String,
    /// Those of his words that are in it, as he typed them.
    pub words: String,
}

/// A chat in which the words were said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hit {
    pub conversation_id: String,
    /// The words are his own.
    pub his: bool,
    pub line: Line,
}

impl Hit {
    /// The hit that a message makes. `None`: it does not show the words.
    pub fn of(conversation_id: &str, words: &Words, item: &Item) -> Option<Self> {
        Some(Hit {
            conversation_id: conversation_id.to_string(),
            his: matches!(item.body, ItemBody::User { .. }),
            line: words.line(&shown(item)?)?,
        })
    }
}

/// What the finder looks for in the messages, and what came of it.
#[derive(Default)]
pub(crate) struct Search {
    /// Of the last ask: an answer to one before it is dropped.
    pub number: u64,
    pub query: String,
    pub hits: Vec<Hit>,
    pub done: bool,
}

impl Search {
    /// More of the answer to the ask of that number.
    pub fn add(&mut self, number: u64, hits: Vec<Hit>, done: bool) {
        if number == self.number {
            self.hits.extend(hits);
            self.done = done;
        }
    }
}

/// The text of a message that the words are looked for in. Of what is folded, only a message of
/// another bot counts: a shell opens it when it goes there.
pub(crate) fn shown(item: &Item) -> Option<String> {
    match &item.body {
        ItemBody::User { text, .. } => Some(typed(text)),
        ItemBody::Reply { markdown, .. } | ItemBody::Peer { markdown, .. } => Some(plain(markdown)),
        ItemBody::Receipt { .. }
        | ItemBody::Failed { .. }
        | ItemBody::Ran { .. }
        | ItemBody::Subagents { .. }
        | ItemBody::Page { .. }
        | ItemBody::Worked { .. } => None,
    }
}

/// His words as they show: only code is marked up in them.
pub(crate) fn typed(text: &str) -> String {
    let lines = text.lines().filter(|line| !line.starts_with(FENCE));
    lines.collect::<Vec<_>>().join("\n").replace('`', "")
}

const FENCE: &str = "```";

/// The text that Markdown shows: a line for each of its lines, without its signs.
pub(crate) fn plain(markdown: &str) -> String {
    let mut shown = Inline::default();
    let mut fence: Option<(char, usize)> = None;
    for line in markdown.lines() {
        let text = line.trim_start();
        if let Some((sign, length)) = fence {
            if run_of(text, sign) >= length && text.trim_end().chars().all(|c| c == sign) {
                fence = None;
            } else {
                shown.raw(line);
            }
        } else if let Some(sign) = ['`', '~'].into_iter().find(|sign| run_of(text, *sign) >= 3) {
            fence = Some((sign, run_of(text, sign)));
        } else if text.is_empty() || is_rule(text) {
            shown.paragraph();
        } else {
            let (text, begins) = without_marks(text);
            if begins {
                shown.paragraph();
            }
            if text.starts_with('|') {
                for cell in cells(text) {
                    shown.paragraph();
                    shown.read(cell.trim());
                }
                shown.paragraph();
            } else {
                shown.read(text);
            }
        }
        shown.out.push('\n');
    }
    shown.out
}

fn run_of(text: &str, sign: char) -> usize {
    text.chars().take_while(|c| *c == sign).count()
}

/// A line across, a line under a heading, or the line under the head of a table.
fn is_rule(text: &str) -> bool {
    let signs: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    let line = ['-', '*', '_', '='];
    let all = |sign: char| signs.len() >= 3 && signs.iter().all(|c| *c == sign);
    let table = signs.contains(&'-') && signs.contains(&'|');
    line.into_iter().any(all) || table && signs.iter().all(|c| matches!(c, '|' | '-' | ':'))
}

/// A line without the signs of a quote, a list or a heading, and whether it had any.
fn without_marks(line: &str) -> (&str, bool) {
    let mut text = line;
    loop {
        let digits = text.chars().take_while(char::is_ascii_digit).count();
        let numbered = (1..=9).contains(&digits).then(|| &text[digits..]);
        let rest = text
            .strip_prefix('>')
            .or_else(|| ["- ", "* ", "+ "].iter().find_map(|m| text.strip_prefix(m)))
            .or_else(|| numbered.and_then(|t| t.strip_prefix(". ").or(t.strip_prefix(") "))));
        match rest {
            Some(rest) => text = rest.trim_start(),
            None => break,
        }
    }
    let boxes = ["[ ] ", "[x] ", "[X] "];
    let marked = text.len() < line.len();
    if marked && let Some(rest) = boxes.iter().find_map(|b| text.strip_prefix(b)) {
        text = rest;
    }
    let level = run_of(text, '#');
    if (1..=6).contains(&level) && text[level..].starts_with(' ') {
        return (text[level..].trim_start(), true);
    }
    (text, marked)
}

/// The cells of a row of a table.
fn cells(row: &str) -> Vec<&str> {
    let mut cells = Vec::new();
    let mut from = 0;
    let mut escaped = false;
    for (at, c) in row.char_indices() {
        if c == '|' && !escaped {
            cells.push(&row[from..at]);
            from = at + 1;
        }
        escaped = c == '\\' && !escaped;
    }
    cells.push(&row[from..]);
    cells
}

/// Reads the text of a paragraph, which can go over some lines.
#[derive(Default)]
struct Inline {
    out: String,
    /// The signs that may open an emphasis: which, how many, and where they are in `out`.
    open: Vec<(char, usize, usize)>,
}

impl Inline {
    /// A paragraph ends: what is open in it stays as it is written.
    fn paragraph(&mut self) {
        self.open.clear();
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
    }

    fn raw(&mut self, text: &str) {
        self.out.push_str(text);
    }

    fn read(&mut self, text: &str) {
        let mut before = None;
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let length = self.sign(rest, before).unwrap_or_else(|| {
                self.out.push(c);
                c.len_utf8()
            });
            before = rest[..length].chars().next_back();
            rest = &rest[length..];
        }
    }

    /// Takes what a sign at the start of `text` is, and says how long that is. `None`: it is a
    /// letter like any other.
    fn sign(&mut self, text: &str, before: Option<char>) -> Option<usize> {
        let sign = text.chars().next()?;
        match sign {
            '\\' => {
                let next = text[1..]
                    .chars()
                    .next()
                    .filter(char::is_ascii_punctuation)?;
                self.out.push(next);
                Some(1 + next.len_utf8())
            }
            '`' => {
                let length = run_of(text, sign);
                let marks = &text[..length];
                let code = &text[length..];
                let Some(end) = closing(code, marks) else {
                    self.out.push_str(marks);
                    return Some(length);
                };
                self.out.push_str(code[..end].trim());
                Some(length + end + length)
            }
            // A picture shows no words.
            '!' if text[1..].starts_with('[') => Some(1 + link(&text[1..])?.1),
            '[' => {
                let (words, length) = link(text)?;
                self.read(words);
                Some(length)
            }
            '<' => {
                let end = text.find('>')?;
                let inside = &text[1..end];
                if inside.contains("://") && !inside.contains(char::is_whitespace) {
                    self.out.push_str(inside);
                } else if !inside.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') {
                    return None;
                }
                Some(end + 1)
            }
            '&' => {
                let (written, meant) = ENTITIES.iter().find(|(w, _)| text.starts_with(w))?;
                self.out.push(*meant);
                Some(written.len())
            }
            '*' | '_' | '~' => {
                let length = run_of(text, sign);
                let after = text[length..].chars().next();
                self.emphasis(sign, length, before, after);
                Some(length)
            }
            _ => None,
        }
    }

    /// The signs of an emphasis, or a sign that means nothing.
    fn emphasis(&mut self, sign: char, length: usize, before: Option<char>, after: Option<char>) {
        let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
        let border = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        let within = sign == '_' && !border(before) && !border(after);
        let closes = !space(before) && !within && (border(after) || sign != '_');
        let opened = self
            .open
            .iter()
            .rposition(|&(s, l, _)| (s, l) == (sign, length));
        if closes && let Some(opened) = opened {
            let at = self.open[opened].2;
            self.out.replace_range(at..at + length, "");
            self.open.truncate(opened);
            return;
        }
        if !space(after) && !within {
            self.open.push((sign, length, self.out.len()));
        }
        self.out.extend(std::iter::repeat_n(sign, length));
    }
}

const ENTITIES: [(&str, char); 6] = [
    ("&amp;", '&'),
    ("&lt;", '<'),
    ("&gt;", '>'),
    ("&quot;", '"'),
    ("&#39;", '\''),
    ("&nbsp;", ' '),
];

/// Where a run of backticks as long as `marks` ends the code that `text` starts with.
fn closing(text: &str, marks: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(at) = text[from..].find('`') {
        let at = from + at;
        let run = run_of(&text[at..], '`');
        if run == marks.len() {
            return Some(at);
        }
        from = at + run;
    }
    None
}

/// The words of the link that `text` starts with, `[words](address)`, and how long all of it is.
pub(crate) fn link(text: &str) -> Option<(&str, usize)> {
    let mut open: VecDeque<usize> = VecDeque::new();
    let end = text.char_indices().find_map(|(at, c)| {
        match c {
            '[' => open.push_back(at),
            ']' => drop(open.pop_back()),
            _ => {}
        }
        (c == ']' && open.is_empty()).then_some(at)
    })?;
    let address = text[end + 1..].strip_prefix('(')?;
    let mut depth = 1;
    let close = address.char_indices().find_map(|(at, c)| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(at)
    })?;
    Some((&text[1..end], end + 1 + 1 + close + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_reads_as_what_it_shows() {
        let cases = [
            ("**Bold** and *thin* and ~~gone~~", "Bold and thin and gone"),
            ("re**mark**able", "remarkable"),
            ("**over\ntwo lines**", "over\ntwo lines"),
            ("2 * 3 * 4 and a_snake_name", "2 * 3 * 4 and a_snake_name"),
            ("## A heading", "A heading"),
            ("- one\n  - two\n3. three", "one\ntwo\nthree"),
            ("> quoted", "quoted"),
            ("- [x] done", "done"),
            ("[the *guide*](https://example.org/a_(b))!", "the guide!"),
            ("![a chart](https://example.org/x.png)", ""),
            ("<https://example.org/>", "https://example.org/"),
            ("a <br> b < c", "a  b < c"),
            ("run `a **b**` now", "run a **b** now"),
            ("```sh\nls -- *\n```\nafter", "ls -- *\nafter"),
            ("| A | B |\n|---|:-:|\n| `c` | **d** |", "A\nB\nc\nd"),
            (r"\*not thin\*", "*not thin*"),
            ("salt &amp; pepper", "salt & pepper"),
            ("one\n\n---\n\ntwo", "one\ntwo"),
        ];
        for (markdown, shown) in cases {
            let lines = plain(markdown);
            let lines: Vec<&str> = lines.lines().filter(|l| !l.trim().is_empty()).collect();
            assert_eq!(lines.join("\n"), shown, "{markdown}");
        }
    }

    #[test]
    fn a_mark_covers_the_letters_that_he_sees() {
        let words = Words::new("resume plan");
        let text = "😀 My Re\u{301}sumé, a PLAN";
        let units: Vec<u16> = text.encode_utf16().collect();
        let marked = words.marks(text).into_iter();
        let marked = marked.map(|m| {
            String::from_utf16(&units[m.from as usize..m.to as usize]).expect("whole letters")
        });
        assert_eq!(marked.collect::<Vec<_>>(), ["Re\u{301}sumé", "PLAN"]);
    }
}
