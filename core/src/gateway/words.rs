//! His words as he typed them: without what the gateway or a memory plugin adds to a message of his,
//! and with a context reference as what it names (Hermes 1.0.5 and 1.1.2).
//!
//! It reads a whole message and also a preview, which the gateway makes one line of and cuts.
//! Code is his text: nothing in a code block or in inline code changes.

use std::ops::Range;

use super::notes::{self, KEPT_TASKS, Note};

const KEPT_TASKS_END: &str = "[End of preserved task list]";
const MEMORY: &str = "<memory-context>";
const MEMORY_NOTE: &str = "[System note: The following is recalled memory context";
const MEMORY_END: &str = "</memory-context>";
/// What the gateway puts under a message whose references it read.
const EXPANSIONS: [&str; 2] = ["--- Context Warnings ---", "--- Attached Context ---"];
/// Where the gateway says that an image of his is.
const IMAGE_HINT: &str = "[Image attached at: ";
const SCREENSHOT: &str = "[screenshot]";
/// What the gateway puts between two steers that ended the same reply.
const NEXT_STEER: &str = "\n\n[Additional user correction]\n";
/// What ends a preview that the gateway cut.
const CUT: &str = "...";
/// The least of a cut mark that is taken for one.
const CUT_MARK: usize = 5;
const QUOTES: [char; 3] = ['`', '"', '\''];
const PUNCTUATION: [char; 5] = [',', '.', ';', '!', '?'];
/// How much of a session's name stays, as the official apps show it.
const SESSION_NAME: usize = 8;

/// A command whose turn the gateway begins with a prompt of its own, which the row stores in place
/// of what he typed. These are the fixed parts of the prompt around his words.
struct Prompted {
    command: &'static str,
    opens: &'static str,
    before: &'static str,
    after: &'static str,
    /// What the prompt says when he typed the command alone.
    unsaid: &'static str,
}

const PROMPTED: [Prompted; 2] = [
    Prompted {
        command: "/plan",
        opens: "[/plan — plan mode]",
        before: "\nTask to plan:\n",
        after: "\nWrite the plan for an implementer",
        unsaid: "\nNo explicit task was given with /plan",
    },
    Prompted {
        command: "/learn",
        opens: "[/learn] The user wants you to learn",
        before: "\nTHE REQUEST:\n",
        after: "\nThe request is open-ended and may mix",
        unsaid: "\nTHE REQUEST:\nthe workflow we just went through in this conversation",
    },
];

/// A part of the text that reads as something else.
struct Change {
    at: Range<usize>,
    read: String,
}

#[derive(Default)]
struct Reading {
    references: Vec<Change>,
    /// Code, where a mark of an added block is his own text.
    code: Vec<Range<usize>>,
}

/// A message of his, or a line cut from one, as he typed it. A note that starts a turn is the
/// gateway's from end to end, and is left as it is.
pub(super) fn words(text: &str) -> String {
    if notes::note(None, text) == Some(Note::StartsTurn) {
        return text.to_string();
    }
    let kept = without_added(&text.replace(NEXT_STEER, "\n"));
    let kept = typed_command(&kept).unwrap_or(kept);
    let mut changed = String::new();
    let mut from = 0;
    let reading = read(&kept);
    for change in reading.references {
        changed.push_str(&kept[from..change.at.start]);
        changed.push_str(&change.read);
        from = change.at.end;
    }
    changed.push_str(&kept[from..]);
    changed
}

/// The command and his words, when `text` is a prompt that the gateway made of them.
fn typed_command(text: &str) -> Option<String> {
    let prompt = PROMPTED.iter().find(|p| text.starts_with(p.opens))?;
    let alone = || Some(prompt.command.to_string());
    // A preview is one line, cut long before his words.
    if !text.contains('\n') {
        return text.ends_with(CUT).then(alone).flatten();
    }
    if text.contains(prompt.unsaid) {
        return alone();
    }
    let from = text.find(prompt.before)? + prompt.before.len();
    // The last one, so that a line of his that reads like it stays in his words.
    let to = from + text[from..].rfind(prompt.after)?;
    Some(format!("{} {}", prompt.command, text[from..to].trim()))
}

/// A message without the blocks that were added to it, its references as they are written.
pub(super) fn without_added(text: &str) -> String {
    let reading = read(text);
    let dropped = added(text, &reading);
    // A message that is nothing but an added block is a note of the gateway, and stays one.
    let keeps = !without(text, &dropped).trim().is_empty();
    let dropped = if keeps { dropped } else { Vec::new() };
    without(text, &dropped)
}

/// The path of a reference that is all of `line`, after its mark such as `@file:`.
pub(super) fn whole_reference<'a>(line: &'a str, mark: &str) -> Option<&'a str> {
    let value = line.strip_prefix(mark)?;
    let (length, path) = value_of(value)?;
    (length == value.len()).then_some(path)
}

/// How many bytes the value of a reference takes, at the start of `text`.
pub(super) fn whole_value(text: &str) -> Option<usize> {
    value_of(text).map(|(length, _)| length)
}

/// The text without these parts, the two sides of each a paragraph apart, or a space on one line.
fn without(text: &str, dropped: &[Range<usize>]) -> String {
    if dropped.is_empty() {
        return text.to_string();
    }
    let gap = if text.contains('\n') { "\n\n" } else { " " };
    let mut parts = Vec::new();
    let mut from = 0;
    for part in dropped {
        if part.start >= from {
            parts.push(&text[from..part.start]);
        }
        from = from.max(part.end);
    }
    parts.push(&text[from..]);
    let parts: Vec<&str> = parts
        .into_iter()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    parts.join(gap)
}

/// Where the added blocks are, in order.
fn added(text: &str, reading: &Reading) -> Vec<Range<usize>> {
    let marks = |mark: &'static str| {
        text.match_indices(mark)
            .map(|(at, _)| at)
            .filter(|&at| stands_alone(text, at))
            .filter(|at| !reading.code.iter().any(|code| code.contains(at)))
    };
    let through = |at: usize, end: &str| {
        let to = text[at..].find(end).map(|found| at + found + end.len());
        at..to.unwrap_or(text.len())
    };

    let mut dropped = Vec::new();
    dropped.extend(marks(KEPT_TASKS).map(|at| through(at, KEPT_TASKS_END)));
    dropped.extend(
        marks(MEMORY)
            .filter(|at| {
                text[at + MEMORY.len()..]
                    .trim_start()
                    .starts_with(MEMORY_NOTE)
            })
            .map(|at| through(at, MEMORY_END)),
    );
    // The gateway expands a message that refers to something; without that, the line is his.
    let refers = |at: usize| reading.references.iter().any(|r| r.at.start < at);
    for mark in EXPANSIONS {
        dropped.extend(
            marks(mark)
                .filter(|&at| refers(at))
                .map(|at| at..text.len()),
        );
    }
    for at in marks(IMAGE_HINT) {
        // The screenshots that stand for the image follow the hint.
        dropped.extend(marks(SCREENSHOT).filter(|&s| s > at).map(|s| {
            let end = s + SCREENSHOT.len();
            s..end
        }));
    }
    dropped.extend(cut_mark(text).map(|at| at..text.len()));
    dropped.sort_by_key(|part| part.start);
    dropped
}

/// Where a preview was cut inside the mark that opens an added block.
fn cut_mark(text: &str) -> Option<usize> {
    let line = text.strip_suffix(CUT)?;
    let memory = format!("{MEMORY} {MEMORY_NOTE}");
    let marks = [
        KEPT_TASKS,
        &memory,
        EXPANSIONS[0],
        EXPANSIONS[1],
        IMAGE_HINT,
    ];
    line.char_indices()
        .map(|(at, _)| at)
        .filter(|&at| at > 0 && stands_alone(text, at))
        .find(|&at| {
            let tail = &line[at..];
            tail.len() >= CUT_MARK && marks.iter().any(|mark| mark.starts_with(tail))
        })
}

fn stands_alone(text: &str, at: usize) -> bool {
    text[..at]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace)
}

fn read(text: &str) -> Reading {
    let mut reading = Reading::default();
    let mut at = 0;
    while let Some(next) = text[at..].chars().next() {
        let rest = &text[at..];
        let line_start = at == 0 || text.as_bytes()[at - 1] == b'\n';
        if line_start && let Some((length, closed)) = fence(rest) {
            if closed {
                reading.code.push(at..at + length);
            }
            at += length;
        } else if next == '@' && begins_word(text, at) {
            match reference(rest) {
                Some((length, read)) => {
                    let at_end = at + length;
                    reading.references.push(Change {
                        at: at..at_end,
                        read,
                    });
                    at = at_end;
                }
                None => at += 1,
            }
        } else if next == '[' && rest.starts_with(IMAGE_HINT) && stands_alone(text, at) {
            match rest.split_once(']') {
                Some((hint, _)) if !hint.contains('\n') => {
                    let length = hint.len() + 1;
                    let read = name(&hint[IMAGE_HINT.len()..]).to_string();
                    reading.references.push(Change {
                        at: at..at + length,
                        read,
                    });
                    at += length;
                }
                _ => at += 1,
            }
        } else if next == '`' {
            let (length, code) = inline_code(rest);
            if code {
                reading.code.push(at..at + length);
            }
            at += length;
        } else {
            at += next.len_utf8();
        }
    }
    reading
}

/// The length of a fenced block that begins here, and whether it is closed. The one that is not
/// runs to the end.
fn fence(rest: &str) -> Option<(usize, bool)> {
    let mut lines = rest.split_inclusive('\n');
    let first = lines.next()?;
    let opening = first.trim_start_matches(' ');
    let mark = opening.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let count = opening.chars().take_while(|&c| c == mark).count();
    // A line with more backticks after the run is inline code.
    if count < 3 || (mark == '`' && opening[count..].contains('`')) {
        return None;
    }
    let mut length = first.len();
    for line in lines {
        length += line.len();
        let line = line.trim();
        if line.len() >= count && line.chars().all(|c| c == mark) {
            return Some((length, true));
        }
    }
    Some((length, false))
}

/// The length of what begins with these backticks, and whether it is code.
fn inline_code(rest: &str) -> (usize, bool) {
    let run = rest.len() - rest.trim_start_matches('`').len();
    // Inline code does not leave its paragraph.
    let paragraph = rest.find("\n\n").unwrap_or(rest.len());
    let mut from = run;
    while let Some(found) = rest[from..paragraph].find('`') {
        let start = from + found;
        let closing = rest[start..].len() - rest[start..].trim_start_matches('`').len();
        if closing == run {
            return (start + closing, true);
        }
        from = start + closing;
    }
    // A preview may be cut inside a block: what follows is not to be touched.
    if run >= 3 {
        (rest.len(), false)
    } else {
        (run, false)
    }
}

fn begins_word(text: &str, at: usize) -> bool {
    text[..at]
        .chars()
        .next_back()
        .is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '/'))
}

/// The reference that begins here: its length, and what it reads as.
fn reference(rest: &str) -> Option<(usize, String)> {
    let after = &rest[1..];
    for kind in ["diff", "staged"] {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        if after
            .strip_prefix(kind)
            .is_some_and(|more| !more.starts_with(word))
        {
            let length = kind.len() + 1;
            return Some((length, rest[..length].to_string()));
        }
    }
    let (kind, value) = after.split_once(':')?;
    let start = kind.len() + 2;
    let (mut length, value) = value_of(value)?;
    let read = match kind {
        "url" => value.to_string(),
        "file" | "image" | "line" => name(value).to_string(),
        "folder" => format!("{}/", name(value)),
        "tool" => value.to_string(),
        "terminal" if value == "terminal" => value.to_string(),
        "terminal" => format!("terminal {value}"),
        "session" => session(value),
        // The official apps show this one as it is written.
        "git" => return Some((start + length, rest[..start + length].to_string())),
        _ => return None,
    };
    let mut read = read;
    // The lines of a file, after its quoted path.
    if let Some(lines) = line_range(&rest[start + length..]) {
        read.push_str(lines);
        length += lines.len();
    }
    Some((start + length, read))
}

/// The value of a reference: quoted, or the word that follows without its closing punctuation.
fn value_of(text: &str) -> Option<(usize, &str)> {
    if let Some(quote) = text.chars().next().filter(|c| QUOTES.contains(c)) {
        let inside = &text[1..];
        let line = inside.split('\n').next().unwrap_or(inside);
        return match line.find(quote) {
            Some(0) => None,
            Some(end) => Some((end + 2, &inside[..end])),
            // A preview that was cut inside the value.
            None => {
                (line.len() == inside.len() && line.ends_with(CUT)).then_some((text.len(), inside))
            }
        };
    }
    let word = text.split(char::is_whitespace).next().unwrap_or_default();
    let value = word.trim_end_matches(PUNCTUATION);
    (!value.is_empty()).then_some((value.len(), value))
}

fn line_range(rest: &str) -> Option<&str> {
    let digits =
        |text: &str| text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let after = rest.strip_prefix(':')?;
    let first = digits(after);
    if first == 0 {
        return None;
    }
    let mut length = 1 + first;
    if let Some(second) = after[first..].strip_prefix('-').map(digits)
        && second > 0
    {
        length += 1 + second;
    }
    Some(&rest[..length])
}

/// The last part of a path.
fn name(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or(path)
}

fn session(value: &str) -> String {
    let id = value.split_once('/').map_or(value, |(_, id)| id);
    if id.chars().count() > SESSION_NAME + 2 {
        let short: String = id.chars().take(SESSION_NAME).collect();
        format!("session {short}…")
    } else {
        format!("session {id}")
    }
}
