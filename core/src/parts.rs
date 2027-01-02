//! Where a bot put files and pictures in what it says: the one rule by which its text is cut into
//! Markdown, files and web pictures.
//!
//! The gateway leaves `MEDIA:/path` and `::preview{file="/path"}` in the text as the bot wrote
//! them, live and stored. The rules for the path are those by which the gateway itself finds one
//! (`gateway/platforms/base.py` of Hermes 1.1.2), without a look at its disk.

use std::ops::Range;

use crate::files;
use crate::said::link;

/// What a bot put in its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Source {
    /// A file, by its path on the gateway's machine.
    File(String),
    /// A picture, by its address.
    Web(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Named {
    pub source: Source,
    /// The name of the file, or what the bot says of a web picture.
    pub words: String,
    /// The text before it has the words already.
    pub said: bool,
    /// A line of its own asks for it to run in the chat: an HTML file.
    pub widget: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Piece {
    /// Whole Markdown.
    Text(String),
    Named(Named),
}

/// What stands before the path, as a model writes it.
pub(crate) const TAGS: [&str; 3] = ["MEDIA:", "Media:", "media:"];
/// A line that asks another app to run a page in the chat. Here it is a file.
const PAGE: &str = "::preview{";
/// Words that tell another app how to send a file. They never show.
const HINTS: [&str; 2] = ["[[audio_as_voice]]", "[[as_document]]"];
/// What a link to a file of the gateway may begin with besides its path.
const FILE_ADDRESS: &str = "file://";
const WEB: &str = "https://";
/// The quotes and the emphasis that a tag may stand in, and how many of them.
const MARKS: [char; 5] = ['`', '"', '\'', '*', '_'];
const MOST_MARKS: usize = 3;
/// What ends a path besides a space.
const ENDS: &str = "`\"',;:)]}[（）〈〉《》：，。；！？、“”‘’【】";
/// What may stand on a line besides a file and still leave the line to the file.
const ASIDE: &str = "`\"'*_.,;:";
/// A path without an ending that is known may go on over this many spaces.
const MOST_SPACES: usize = 16;

/// The pieces of a text, in order. `streams`: more of it may come. Then the end that may still
/// become a file is left out, and so is a file whose paragraph is not over.
pub(crate) fn pieces(text: &str, streams: bool) -> Vec<Piece> {
    let mut reader = Reader::default();
    let mut fence: Option<(char, usize)> = None;
    // The lines of a list hold more than their first line: what is indented there is no code.
    let mut listed = false;
    let mut paragraph = 0..0;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        at += line.len();
        let bare = line.trim();
        if let Some((sign, length)) = fence {
            if run_of(bare, sign) >= length && bare.chars().all(|c| c == sign) {
                fence = None;
            }
            reader.raw(line);
        } else if let Some(opened) = fence_of(bare) {
            reader.paragraph(&text[paragraph], false);
            reader.raw(line);
            fence = Some(opened);
        } else if bare.is_empty() && (line.ends_with('\n') || !streams) {
            reader.paragraph(&text[paragraph], false);
            reader.raw(line);
        } else {
            let indented = line.starts_with("    ") || line.starts_with('\t');
            if paragraph.is_empty() && indented && !listed {
                reader.raw(line);
            } else {
                listed = without_bullet(line).is_some() || listed && line.starts_with([' ', '\t']);
                paragraph.end = at;
                continue;
            }
        }
        paragraph = at..at;
    }
    reader.paragraph(&text[paragraph], streams);
    reader.pieces()
}

/// A file or a picture in a line.
struct Found {
    range: Range<usize>,
    /// `None`: words for another app, which say nothing here.
    source: Option<Source>,
    words: String,
    /// What the sentence says in its place.
    text: String,
    /// See [`Named::widget`].
    widget: bool,
}

/// What a place in a line is.
enum Step {
    Found(Found),
    /// It may still become a file: nothing from here on can be shown yet.
    Open(usize),
    /// Nothing, for this many bytes.
    Past(usize),
}

#[derive(Default)]
struct Reader {
    pieces: Vec<Piece>,
    /// The Markdown since the last of them.
    text: String,
    /// The files that the sentences of this paragraph name.
    named: Vec<Named>,
    /// How far a file stood in a list. What follows it there is a text of its own, and would be
    /// code if it stayed that far in.
    inset: usize,
}

impl Reader {
    fn raw(&mut self, line: &str) {
        let inset = line.len() - line.trim_start_matches(' ').len();
        let blank = line.trim().is_empty();
        if !blank && inset < self.inset {
            self.inset = 0;
        }
        self.text.push_str(&line[self.inset.min(inset)..]);
    }

    /// Ends the Markdown here, and puts what its sentences named after it.
    fn close(&mut self) {
        let text = std::mem::take(&mut self.text);
        let blank = |line: &&str| line.trim().is_empty();
        let above: usize = text
            .split_inclusive('\n')
            .take_while(blank)
            .map(str::len)
            .sum();
        let text = text[above..].trim_end();
        if !text.is_empty() {
            self.pieces.push(Piece::Text(text.to_string()));
        }
        self.pieces.extend(self.named.drain(..).map(Piece::Named));
    }

    fn paragraph(&mut self, text: &str, open: bool) {
        let (code, loose) = code_in(text);
        // A sign of code that nothing closes yet: what it holds is a file only if nothing does.
        let loose =
            loose.filter(|at| open && begins_with_a_tag(text[*at..].trim_start_matches('`')));
        let text = &text[..loose.unwrap_or(text.len())];
        let mut from = 0;
        for line in text.split_inclusive('\n') {
            let here = from..from + line.len();
            from = here.end;
            let open = open && !line.ends_with('\n');
            if line.trim_start().starts_with('>') {
                self.raw(line);
                continue;
            }
            let (found, hold) = match page(line, open) {
                Some(Step::Found(found)) => (vec![found], None),
                Some(_) => (Vec::new(), Some(0)),
                None => in_line(text, here.clone(), &code, open),
            };
            let line = &line[..hold.unwrap_or(line.len())];
            let files = found.iter().filter(|found| found.source.is_some()).count();
            if found.is_empty() {
                self.raw(line);
            } else if !is_aside(line, &found) {
                self.sentence(line, found);
            } else if !open && files > 0 {
                self.close();
                self.inset = found[0].range.start;
                let named = found.into_iter().filter_map(|found| {
                    Some(Named {
                        source: found.source?,
                        words: found.words,
                        said: false,
                        widget: found.widget,
                    })
                });
                self.pieces.extend(named.map(Piece::Named));
            }
        }
        if !open && !self.named.is_empty() {
            self.close();
        }
    }

    /// A line with words of its own: it says the names, and the files follow the paragraph.
    fn sentence(&mut self, line: &str, found: Vec<Found>) {
        let mut said = String::new();
        let mut from = 0;
        for found in found {
            said.push_str(&line[from..found.range.start]);
            said.push_str(&found.text);
            from = found.range.end;
            let Some(source) = found.source else {
                // The space before a hint goes with it.
                if line[from..].starts_with(char::is_whitespace) || line[from..].is_empty() {
                    said.truncate(said.trim_end_matches([' ', '\t']).len());
                }
                continue;
            };
            self.named.push(Named {
                source,
                words: found.words,
                said: true,
                widget: false,
            });
        }
        said.push_str(&line[from..]);
        self.raw(&said);
    }

    fn pieces(mut self) -> Vec<Piece> {
        // Those of a paragraph that is not over.
        self.named.clear();
        self.close();
        self.pieces
    }
}

/// What a line of a paragraph names, by its places in the line, and from where on it cannot be
/// shown yet.
fn in_line(
    text: &str,
    line: Range<usize>,
    code: &[Range<usize>],
    open: bool,
) -> (Vec<Found>, Option<usize>) {
    let start = line.start;
    let line = text[line].trim_end_matches(['\n', '\r']);
    let mut found: Vec<Found> = Vec::new();
    let mut at = 0;
    while at < line.len() {
        if let Some(code) = code.iter().find(|code| code.contains(&(start + at))) {
            at = code.end - start;
            continue;
        }
        let from = found.last().map_or(0, |found| found.range.end);
        match step(line, from, at, open) {
            Step::Found(one) => {
                at = one.range.end;
                found.push(one);
            }
            Step::Open(hold) => return (found, Some(hold)),
            Step::Past(length) => at += length,
        }
    }
    (found, None)
}

/// What begins at `at` in a line. What is before `from` is read already.
fn step(line: &str, from: usize, at: usize, open: bool) -> Step {
    let (before, rest) = (&line[from..at], &line[at..]);
    let Some(sign) = rest.chars().next() else {
        return Step::Past(1);
    };
    let begins = before.is_empty() || before.ends_with(char::is_whitespace);
    match sign {
        '\\' => {
            let escaped = rest[1..].chars().next();
            Step::Past(
                1 + escaped
                    .filter(char::is_ascii_punctuation)
                    .map_or(0, char::len_utf8),
            )
        }
        '!' if open && rest == "!" && begins => Step::Open(at),
        '[' if let Some(step) = hint(at, rest, open) => step,
        '!' | '[' => linked(at, rest, open),
        'M' | 'm' => tagged(line, from, at, open),
        // The end of an emphasis shows at once.
        _ if open && begins && rest.chars().all(|c| MARKS.contains(&c)) => Step::Open(at),
        _ => Step::Past(sign.len_utf8()),
    }
}

/// `MEDIA:/path`, and the marks that it stands in.
fn tagged(line: &str, from: usize, at: usize, open: bool) -> Step {
    let (before, rest) = (&line[from..at], &line[at..]);
    let in_a_word = before.ends_with(char::is_alphanumeric);
    let marks = before.trim_end_matches(MARKS).len();
    let marks = &before[marks.max(before.len().saturating_sub(MOST_MARKS))..];
    let start = at - marks.len();
    let Some(tag) = TAGS.iter().find(|tag| rest.starts_with(**tag)) else {
        let half = open && !in_a_word && TAGS.iter().any(|tag| tag.starts_with(rest));
        return if half {
            Step::Open(start)
        } else {
            Step::Past(1)
        };
    };
    if in_a_word && *tag != TAGS[0] {
        return Step::Past(1);
    }
    let after = &rest[tag.len()..];
    let blank = after.len() - after.trim_start_matches([' ', '\t']).len();
    let alone = is_aside(&line[..start], &[]);
    let (path, length) = match path_in(&after[blank..], alone, open) {
        Path::Found(path, length) => (path, length),
        Path::Open => return Step::Open(start),
        Path::None => return Step::Past(1),
    };
    let end = at + tag.len() + blank + length;
    let closing: String = marks.chars().rev().collect();
    let beyond = &line[end..];
    if open && beyond.len() < closing.len() && closing.starts_with(beyond) {
        return Step::Open(start);
    }
    let range = match beyond.starts_with(&closing) {
        true => start..end + closing.len(),
        false => at..end,
    };
    let words = files::shown_name(path);
    Step::Found(Found {
        range,
        text: escaped(&words),
        source: Some(Source::File(path.to_string())),
        words,
        widget: false,
    })
}

/// `[[audio_as_voice]]` and the like. `None`: it is none.
fn hint(at: usize, rest: &str, open: bool) -> Option<Step> {
    if let Some(hint) = HINTS.iter().find(|hint| rest.starts_with(**hint)) {
        return Some(Step::Found(Found {
            range: at..at + hint.len(),
            source: None,
            words: String::new(),
            text: String::new(),
            widget: false,
        }));
    }
    let half = open && HINTS.iter().any(|hint| hint.starts_with(rest));
    half.then_some(Step::Open(at))
}

enum Path<'a> {
    /// The path, and how much of the text it takes.
    Found(&'a str, usize),
    Open,
    None,
}

/// The path at the start of `text`, which is the rest of a line. `alone`: nothing is before its
/// tag on that line.
fn path_in(text: &str, alone: bool, open: bool) -> Path<'_> {
    let unknown = if open { Path::Open } else { Path::None };
    let Some(first) = text.chars().next() else {
        return unknown;
    };
    if MARKS[..3].contains(&first) {
        return match text[1..].find(first) {
            Some(length) if root_of(text[1..][..length].trim()).is_some() => {
                Path::Found(text[1..][..length].trim(), length + 2)
            }
            Some(_) => Path::None,
            None => unknown,
        };
    }
    let Some(root) = root_of(text) else {
        let drive = first.is_ascii_alphabetic() && matches!(&text[1..], "" | ":");
        return if text == "~" || drive {
            unknown
        } else {
            Path::None
        };
    };
    // Two tags can be glued together.
    let next = TAGS.iter().filter_map(|tag| text.find(tag)).min();
    let open = open && next.is_none();
    let text = &text[..next.unwrap_or(text.len())];
    let mut first_end = None;
    let mut spaces = 0;
    let mut end = text.len();
    for (at, c) in text.char_indices().filter(|(at, _)| *at >= root) {
        let rest = &text[at..];
        let ends = match c {
            '.' | '*' | '_' => {
                let after = rest.trim_start_matches(['.', '*', '_']).chars().next();
                after.is_none_or(|next| next.is_whitespace() || c != '.' && ENDS.contains(next))
            }
            _ => c.is_whitespace() || ENDS.contains(c),
        };
        if !ends {
            continue;
        }
        if files::is_known(&text[..at]) {
            // Of a full stop it is not known yet whether an ending follows it.
            let decided = !open || !rest.trim_start_matches(['.', '*', '_']).is_empty();
            return if decided {
                Path::Found(&text[..at], at)
            } else {
                Path::Open
            };
        }
        first_end.get_or_insert(at);
        spaces += usize::from(c.is_whitespace());
        let another = c.is_whitespace() && root_of(rest.trim_start()).is_some();
        if another || spaces > MOST_SPACES {
            end = at;
            break;
        }
    }
    if open && end == text.len() {
        return Path::Open;
    }
    let all = text[..end].trim_end();
    if files::is_known(all) {
        return Path::Found(all, all.len());
    }
    let bare = all.trim_end_matches(|c| ASIDE.contains(c));
    let one = &text[..first_end.unwrap_or(all.len()).min(all.len())];
    let path = match files::ending(one).is_none() && alone && files::ending(bare).is_some() {
        true => bare,
        false => one,
    };
    match path.ends_with(['/', '\\', '.']) {
        true => Path::None,
        false => Path::Found(path, path.len()),
    }
}

/// How long the start of a path is that says where it begins. `None`: it does not say so.
fn root_of(path: &str) -> Option<usize> {
    let bytes = path.as_bytes();
    match bytes {
        [b'/', b'/', ..] => None,
        [b'/', ..] => Some(1),
        [b'~', b'/', ..] => Some(2),
        [drive, b':', b'/' | b'\\', ..] if drive.is_ascii_alphabetic() => Some(3),
        _ => None,
    }
}

/// `[words](MEDIA:/path)`, or a picture of a file or of the web.
fn linked(at: usize, rest: &str, open: bool) -> Step {
    let bracket = usize::from(rest.starts_with('!'));
    let picture = bracket == 1;
    if !rest[bracket..].starts_with('[') {
        return Step::Past(1);
    }
    let Some((words, length)) = link(&rest[bracket..]) else {
        let address = rest
            .split_once("](")
            .map(|(_, address)| address.trim_start_matches([' ', '<']));
        let may = match address {
            Some(address) => {
                begins_with_a_tag(address)
                    || may_be_a_path(address)
                    || picture && (address.starts_with(WEB) || WEB.starts_with(address))
            }
            None => picture,
        };
        return if open && may {
            Step::Open(at)
        } else {
            Step::Past(1)
        };
    };
    let address = rest[bracket + words.len() + 3..bracket + length - 1].trim();
    let address = match address.strip_prefix('<').and_then(|a| a.split_once('>')) {
        Some((address, _)) => address,
        // A title may follow an address, and a path may have spaces.
        None if picture && address.starts_with(WEB) => {
            address.split_whitespace().next().unwrap_or_default()
        }
        None => address,
    };
    let path = TAGS
        .iter()
        .find_map(|tag| address.strip_prefix(tag))
        .map(|path| path.trim().to_string())
        // A link names a file only with an ending that files have: `/settings` is a route of a
        // web app.
        .or_else(|| path_of(address).filter(|path| files::is_known(path)));
    let (source, words, text) = if let Some(path) = path.filter(|path| root_of(path).is_some()) {
        let name = files::shown_name(&path);
        let text = match words.trim() {
            "" => escaped(&name),
            words => words.to_string(),
        };
        (Source::File(path), name, text)
    } else if picture && address.len() > WEB.len() && address.starts_with(WEB) {
        let words = words.trim().to_string();
        (Source::Web(address.to_string()), words.clone(), words)
    } else {
        return Step::Past(1);
    };
    Step::Found(Found {
        range: at..at + bracket + length,
        source: Some(source),
        words,
        text,
        widget: false,
    })
}

/// The path that the address of a link names on the gateway's machine: `/abs`, `~/` or
/// `file:///abs`. `None`: it names none.
pub(crate) fn path_of(address: &str) -> Option<String> {
    let Some(url) = address.strip_prefix(FILE_ADDRESS) else {
        return root_of(address).map(|_| address.to_string());
    };
    let path = url.strip_prefix("localhost").unwrap_or(url);
    path.starts_with('/').then(|| unescaped(path))?
}

/// `%20` and the like as the letters that they stand for. `None`: they stand for none.
fn unescaped(path: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let code = after.get(..2).and_then(|two| std::str::from_utf8(two).ok());
        match code.map(|code| u8::from_str_radix(code, 16)) {
            Some(Ok(letter)) if byte == b'%' => {
                bytes.push(letter);
                rest = &after[2..];
            }
            _ => {
                bytes.push(byte);
                rest = after;
            }
        }
    }
    String::from_utf8(bytes).ok()
}

/// Whether the start of an address may still become a path.
fn may_be_a_path(address: &str) -> bool {
    address.is_empty()
        || address.starts_with(['/', '~'])
        || address.starts_with(FILE_ADDRESS)
        || FILE_ADDRESS.starts_with(address)
}

/// A line that is only `::preview{file="/path"}`. `None`: it is any other line.
fn page(line: &str, open: bool) -> Option<Step> {
    let bare = line.trim();
    if open {
        let may = !bare.is_empty() && PAGE.starts_with(bare) || bare.starts_with(PAGE);
        return may.then_some(Step::Open(0));
    }
    let inside = bare.strip_prefix(PAGE)?.strip_suffix('}')?;
    let value = inside.split_once("file=")?.1;
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
    let path = match quote {
        Some(quote) => value[1..].split_once(quote)?.0,
        None => value.split_whitespace().next()?,
    };
    let path = path.trim();
    if path.is_empty() || path.contains("://") {
        return None;
    }
    let words = files::shown_name(path);
    let start = line.len() - line.trim_start().len();
    Some(Step::Found(Found {
        range: start..start + bare.len(),
        source: Some(Source::File(path.to_string())),
        text: escaped(&words),
        words,
        widget: files::is_html(path),
    }))
}

/// Whether a line says nothing besides what was found in it: it may be an item of a list.
fn is_aside(line: &str, found: &[Found]) -> bool {
    let bullet = without_bullet(line).map_or(0, |rest| line.len() - rest.len());
    let mut from = bullet.min(found.first().map_or(line.len(), |found| found.range.start));
    let mut aside = true;
    for range in found.iter().map(|found| &found.range) {
        aside &= line[from..range.start].chars().all(is_little);
        from = range.end;
    }
    aside && line[from..].chars().all(is_little)
}

fn is_little(c: char) -> bool {
    c.is_whitespace() || ASIDE.contains(c)
}

/// The text of an item of a list. `None`: it is none.
pub(crate) fn without_bullet(line: &str) -> Option<&str> {
    let text = line.trim_start();
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    let numbered = || {
        let rest = &text[digits..];
        (digits > 0)
            .then(|| rest.strip_prefix(". ").or(rest.strip_prefix(") ")))
            .flatten()
    };
    let bullets = ["- ", "* ", "+ "];
    bullets
        .iter()
        .find_map(|bullet| text.strip_prefix(bullet))
        .or_else(numbered)
}

/// The code within a paragraph, and the first sign of code that nothing closes.
pub(crate) fn code_in(text: &str) -> (Vec<Range<usize>>, Option<usize>) {
    let mut code = Vec::new();
    let mut loose = None;
    let mut at = 0;
    while let Some(next) = text[at..].find('`') {
        let start = at + next;
        let marks = run_of(&text[start..], '`');
        let inside = start + marks;
        // These are the quotes of a path.
        let before = text[..start].trim_end_matches([' ', '\t']);
        let quotes = TAGS.iter().any(|tag| before.ends_with(tag));
        at = match closing(&text[inside..], marks) {
            Some(end) if quotes => inside + end + marks,
            Some(end) => {
                code.push(start..inside + end + marks);
                inside + end + marks
            }
            None => {
                loose = loose.or((!quotes).then_some(start));
                inside
            }
        };
    }
    (code, loose)
}

/// Where a run of as many backticks begins.
fn closing(text: &str, marks: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(next) = text[at..].find('`') {
        let run = run_of(&text[at + next..], '`');
        if run == marks {
            return Some(at + next);
        }
        at += next + run;
    }
    None
}

/// Whether a text begins with a tag, or is the start of one.
fn begins_with_a_tag(text: &str) -> bool {
    let mut tags = TAGS.iter();
    tags.any(|tag| text.starts_with(tag) || !text.is_empty() && tag.starts_with(text))
}

pub(crate) fn fence_of(line: &str) -> Option<(char, usize)> {
    let sign = ['`', '~']
        .into_iter()
        .find(|sign| run_of(line, *sign) >= 3)?;
    let length = run_of(line, sign);
    let within = sign == '`' && line[length..].contains('`');
    (!within).then_some((sign, length))
}

pub(crate) fn run_of(text: &str, sign: char) -> usize {
    text.chars().take_while(|c| *c == sign).count()
}

/// A name as Markdown that shows it as it is.
fn escaped(name: &str) -> String {
    let mut text = String::with_capacity(name.len());
    for c in name.chars() {
        if matches!(c, '\\' | '*' | '`' | '[' | ']' | '<' | '~' | '|') {
            text.push('\\');
        }
        text.push(c);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One line for each piece.
    fn shown(text: &str, streams: bool) -> Vec<String> {
        let pieces = pieces(text, streams).into_iter();
        let line = |piece| match piece {
            Piece::Text(text) => format!("text {text}"),
            Piece::Named(Named { source, words, .. }) => match source {
                Source::File(path) => format!("file {path}"),
                Source::Web(url) => format!("web {url} ({words})"),
            },
        };
        pieces.map(line).collect()
    }

    /// What a bot writes, and its pieces.
    const CASES: &[(&str, &[&str])] = &[
        ("No file here.", &["text No file here."]),
        ("MEDIA:/w/plot.png", &["file /w/plot.png"]),
        ("MEDIA:~/plot.png", &["file ~/plot.png"]),
        ("MEDIA: /w/plot.png", &["file /w/plot.png"]),
        (
            "Here:\n\nMEDIA:/w/plot.png\n\nIt *grows*.\n\n- a\n- b",
            &[
                "text Here:",
                "file /w/plot.png",
                "text It *grows*.\n\n- a\n- b",
            ],
        ),
        // Lines with nothing between them.
        (
            "Here:\nMEDIA:/w/plot.png\nIt grows.",
            &["text Here:", "file /w/plot.png", "text It grows."],
        ),
        (
            "MEDIA:/w/a.png\nMEDIA:/w/b.png\n\nMEDIA:/w/c.pdf",
            &["file /w/a.png", "file /w/b.png", "file /w/c.pdf"],
        ),
        // In a sentence: the name stays in it, and the file comes after the paragraph.
        (
            "I drew MEDIA:/w/plot.png for you,\nsee the peak.\n\nMore.",
            &[
                "text I drew plot.png for you,\nsee the peak.",
                "file /w/plot.png",
                "text More.",
            ],
        ),
        (
            "The plan: MEDIA:/w/plan.pdf.",
            &["text The plan: plan.pdf.", "file /w/plan.pdf"],
        ),
        (
            "- Plan: MEDIA:/w/plan.pdf\n- Data: MEDIA:/w/data.csv\n\nDone.",
            &[
                "text - Plan: plan.pdf\n- Data: data.csv",
                "file /w/plan.pdf",
                "file /w/data.csv",
                "text Done.",
            ],
        ),
        (
            "| Plan | MEDIA:/w/plan.pdf |\n|---|---|\n| a | b |",
            &[
                "text | Plan | plan.pdf |\n|---|---|\n| a | b |",
                "file /w/plan.pdf",
            ],
        ),
        // Quotes, emphasis, spaces, a full stop after it.
        ("MEDIA:\"/w/my plan.pdf\"", &["file /w/my plan.pdf"]),
        ("MEDIA:'/w/my plan'", &["file /w/my plan"]),
        ("MEDIA:`/w/my plan.pdf`", &["file /w/my plan.pdf"]),
        ("\"MEDIA:/w/my plan.pdf\"", &["file /w/my plan.pdf"]),
        ("**MEDIA:/w/plan.pdf**", &["file /w/plan.pdf"]),
        ("_MEDIA:/w/plan.pdf_", &["file /w/plan.pdf"]),
        ("***MEDIA:/w/plan.pdf***.", &["file /w/plan.pdf"]),
        (
            "**Plan: MEDIA:/w/plan.pdf**",
            &["text **Plan: plan.pdf**", "file /w/plan.pdf"],
        ),
        (
            "MEDIA:/w/my plan v1.2 (new).pdf",
            &["file /w/my plan v1.2 (new).pdf"],
        ),
        ("MEDIA:/w/plan.pdf.", &["file /w/plan.pdf"]),
        ("MEDIA:/w/all.tar.gz", &["file /w/all.tar.gz"]),
        (
            "See MEDIA:/w/all.tar.gz, then go.",
            &["text See all.tar.gz, then go.", "file /w/all.tar.gz"],
        ),
        (
            "看 MEDIA:/w/早报.pdf（782 KB）",
            &["text 看 早报.pdf（782 KB）", "file /w/早报.pdf"],
        ),
        // Two that are glued together, and two in a row.
        (
            "MEDIA:/w/a.pngMEDIA:/w/b.png",
            &["file /w/a.png", "file /w/b.png"],
        ),
        (
            "MEDIA:/w/a.png MEDIA:/w/b.png",
            &["file /w/a.png", "file /w/b.png"],
        ),
        (
            "- MEDIA:/w/a.png\n- MEDIA:/w/b.png",
            &["file /w/a.png", "file /w/b.png"],
        ),
        // An ending that nobody knows, and none.
        ("MEDIA:/w/Makefile", &["file /w/Makefile"]),
        ("MEDIA:/w/run me.command", &["file /w/run me.command"]),
        ("MEDIA:/w/my data.xyz", &["file /w/my data.xyz"]),
        (
            "Run MEDIA:/w/Makefile to build.",
            &["text Run Makefile to build.", "file /w/Makefile"],
        ),
        (
            "Use MEDIA:/w/run.sh and /w/plan.pdf.",
            &["text Use run.sh and /w/plan.pdf.", "file /w/run.sh"],
        ),
        // A link to it, and a picture of it.
        ("![The plot](MEDIA:/w/plot.png)", &["file /w/plot.png"]),
        (
            "Open [the plan](MEDIA:/w/plan.pdf) first.",
            &["text Open the plan first.", "file /w/plan.pdf"],
        ),
        // Text that follows it in a list keeps its place in the list.
        (
            "1. One\n\n   MEDIA:/w/a.png\n\n   And more.\n\n2. Two",
            &["text 1. One", "file /w/a.png", "text And more.\n\n2. Two"],
        ),
        // A name with signs of Markdown reads as it is.
        (
            "See MEDIA:/w/a*b*.pdf now.",
            &["text See a\\*b\\*.pdf now.", "file /w/a*b*.pdf"],
        ),
        // Code and quotes stay as they are.
        (
            "Write `MEDIA:/w/a.png` alone.",
            &["text Write `MEDIA:/w/a.png` alone."],
        ),
        ("``MEDIA:/w/a.png``", &["text ``MEDIA:/w/a.png``"]),
        (
            "```\nMEDIA:/w/a.png\n```",
            &["text ```\nMEDIA:/w/a.png\n```"],
        ),
        ("~~~md\nMEDIA:/w/a.png", &["text ~~~md\nMEDIA:/w/a.png"]),
        (
            "So:\n\n    MEDIA:/w/a.png",
            &["text So:\n\n    MEDIA:/w/a.png"],
        ),
        ("> MEDIA:/w/a.png", &["text > MEDIA:/w/a.png"]),
        (
            "```\nx\n```\nMEDIA:/w/a.png",
            &["text ```\nx\n```", "file /w/a.png"],
        ),
        // No file.
        ("MEDIA: is a tag.", &["text MEDIA: is a tag."]),
        ("MEDIA:plot.png", &["text MEDIA:plot.png"]),
        ("MEDIA:/ and on", &["text MEDIA:/ and on"]),
        ("MEDIA:\"/w/a.png", &["text MEDIA:\"/w/a.png"]),
        ("media://w/a.png", &["text media://w/a.png"]),
        ("multimedia:/w/a.png", &["text multimedia:/w/a.png"]),
        // A page that another app would run in the chat is a file.
        ("::preview{file=\"/w/a.html\"}", &["file /w/a.html"]),
        (
            "Here:\n::preview{file='/w/my page.html' height=\"480\"}\nDone.",
            &["text Here:", "file /w/my page.html", "text Done."],
        ),
        ("::preview{file=\"out/a.html\"}", &["file out/a.html"]),
        (
            "::preview{height=\"480\"}",
            &["text ::preview{height=\"480\"}"],
        ),
        (
            "::chart{file=\"/w/a.html\"}",
            &["text ::chart{file=\"/w/a.html\"}"],
        ),
        (
            "Write ::preview{file=\"/w/a.html\"} here.",
            &["text Write ::preview{file=\"/w/a.html\"} here."],
        ),
        // Words for another app, which never show: not by themselves, not in a sentence.
        (
            "[[audio_as_voice]]\nMEDIA:/w/summary.ogg",
            &["file /w/summary.ogg"],
        ),
        (
            "[[audio_as_voice]] MEDIA:/w/summary.ogg",
            &["file /w/summary.ogg"],
        ),
        (
            "Read out:\n[[as_document]]\nMEDIA:/w/plot.png\nDone.",
            &["text Read out:", "file /w/plot.png", "text Done."],
        ),
        (
            "The summary [[audio_as_voice]] is read out.",
            &["text The summary is read out."],
        ),
        ("Kept[[as_document]]. Then", &["text Kept. Then"]),
        ("A\n[[as_document]]\nB", &["text A\nB"]),
        (
            "Write `[[audio_as_voice]]` first.",
            &["text Write `[[audio_as_voice]]` first."],
        ),
        (
            "```\n[[as_document]]\n```",
            &["text ```\n[[as_document]]\n```"],
        ),
        ("[[other]] stays.", &["text [[other]] stays."]),
        // A link to a file of the gateway is that file.
        (
            "See [the plan](/w/plan.pdf) for more.",
            &["text See the plan for more.", "file /w/plan.pdf"],
        ),
        (
            "Here: [notes](~/notes.md), [run](file:///w/run%20one.mp4).\n\nMore.",
            &[
                "text Here: notes, run.",
                "file ~/notes.md",
                "file /w/run one.mp4",
                "text More.",
            ],
        ),
        ("[the plan](/w/plan.pdf)", &["file /w/plan.pdf"]),
        // A route of a web app is not a file: only an address with an ending that files have.
        (
            "Open [settings](/settings) or [API](/api/v1/users).",
            &["text Open [settings](/settings) or [API](/api/v1/users)."],
        ),
        (
            "[home](~/work) and [logs](file:///var/log/app/)",
            &["text [home](~/work) and [logs](file:///var/log/app/)"],
        ),
        // A tag names a file, whatever its ending.
        ("[the build](MEDIA:/w/build)", &["file /w/build"]),
        ("![plot](/w/plot.png)", &["file /w/plot.png"]),
        (
            "[docs](https://example.com/docs) and [x](//example.com/x)",
            &["text [docs](https://example.com/docs) and [x](//example.com/x)"],
        ),
        (
            "`[the plan](/w/plan.pdf)`",
            &["text `[the plan](/w/plan.pdf)`"],
        ),
        // Pictures from the web.
        (
            "![Up](https://example.com/up.png)",
            &["web https://example.com/up.png (Up)"],
        ),
        (
            "![](<https://example.com/u p.png> \"All week\")",
            &["web https://example.com/u p.png ()"],
        ),
        (
            "Up ![all week](https://example.com/up_(7).png) again.",
            &[
                "text Up all week again.",
                "web https://example.com/up_(7).png (all week)",
            ],
        ),
        (
            "[![ok](https://example.com/b.png)](https://example.com/ci)",
            &[
                "text [ok](https://example.com/ci)",
                "web https://example.com/b.png (ok)",
            ],
        ),
        (
            "![Up](http://example.com/up.png)",
            &["text ![Up](http://example.com/up.png)"],
        ),
        (
            "`![Up](https://example.com/up.png)`",
            &["text `![Up](https://example.com/up.png)`"],
        ),
    ];

    #[test]
    fn a_text_is_cut_where_the_bot_put_a_file() {
        for (text, pieces) in CASES {
            assert_eq!(shown(text, false), *pieces, "{text}");
        }
    }

    /// What may not show by halves.
    const RAW: [&str; 7] = [
        "MEDIA:",
        "/w/",
        "::preview",
        "https:",
        "example.com",
        "[[",
        "file:",
    ];

    /// Every case as it arrives, a letter at a time.
    #[test]
    fn a_text_that_streams_never_shows_half_a_path_and_keeps_what_it_showed() {
        for (text, _) in CASES {
            let whole = shown(text, false);
            let said: Vec<_> = whole.iter().filter(|p| p.starts_with("text ")).collect();
            let named: Vec<_> = whole.iter().filter(|p| !p.starts_with("text ")).collect();
            let mut before: Vec<String> = Vec::new();
            for (at, _) in text.char_indices().skip(1).chain([(text.len(), ' ')]) {
                let now = shown(&text[..at], true);
                let seen = &text[..at];
                let files = now.iter().filter(|p| !p.starts_with("text "));
                assert!(
                    files.eq(named
                        .iter()
                        .copied()
                        .take(now.iter().filter(|p| !p.starts_with("text ")).count())),
                    "{seen}: {now:?}"
                );
                for piece in now.iter().filter(|p| p.starts_with("text ")) {
                    for word in piece.split_whitespace() {
                        let half = RAW.iter().any(|raw| word.contains(raw));
                        assert!(
                            !half || said.iter().any(|said| said.contains(word)),
                            "{seen}: {now:?}"
                        );
                    }
                }
                let kept = before.len().saturating_sub(1);
                assert_eq!(now.get(..kept), Some(&before[..kept]), "{seen}: {now:?}");
                before = now;
            }
        }
    }
}
