//! What is known of the files and pictures of one conversation, his and the bots': what an item
//! shows of each, and what is still to be asked of the gateway.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::Arc;

use reqwest::Url;
use ring::digest::{SHA256, digest};

use crate::files;
use crate::math::with_math;
use crate::parts::{Piece, Source, TAGS, pieces};
use crate::picture::Picture;
use crate::view::{FileKind, FileRef, ImageRef, Item, ItemBody, PageKind, Part, WIDGET_MOST_BYTES};

pub(crate) const GONE: &str = "No longer on the gateway";
pub(crate) const KEPT_BACK: &str = "The gateway does not give it out";
const PICTURE_FROM: &str = "Picture from";
/// The makers of pictures that the gateway itself reads for its apps. A picture from there is the
/// bot's own. Anyone can have a place at a host that is not in this list.
const MAKERS: [&str; 2] = ["fal.media", "fal.run"];
/// The name of a web picture whose address has none.
const UNNAMED: &str = "picture";
/// The bytes of a hash that are enough to tell the files of a conversation apart.
const ID_BYTES: usize = 8;

/// What a file is known by in the view models: it says nothing of its path or its address.
pub(crate) fn id_of(source: &str) -> String {
    let hash = digest(&SHA256, source.as_bytes());
    let head = hash.as_ref()[..ID_BYTES].iter();
    head.map(|byte| format!("{byte:02x}")).collect()
}

/// What came of asking for one.
#[derive(Debug)]
pub(crate) enum Told {
    /// It is there, and this large.
    Size(u64),
    Picture(Arc<Picture>),
    /// It is there, this large, and no picture that is shown.
    File(u64),
    /// It cannot be had. Words that say why.
    Gone(&'static str),
    /// It did not come this time. Words that say why.
    Failed(&'static str),
    /// It was not asked for: nobody looks at the conversation any more.
    NotAsked,
}

/// One that is to be asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Wanted {
    pub id: String,
    pub source: Source,
    /// It can be a picture that shows.
    pub picture: bool,
    /// The size of the picture that it shows now.
    pub shown_bytes: Option<u64>,
}

struct Known {
    source: Source,
    /// Where it came among the others.
    number: usize,
    /// It is asked for, or the answer is there.
    asked: bool,
    /// He wants to see this picture, which did not come by itself.
    shown: bool,
    may_show: bool,
    size_bytes: Option<u64>,
    image: Option<ImageRef>,
    /// The type of `image`, as its content says it.
    mime_type: Option<&'static str>,
    gone: Option<&'static str>,
    trouble: Option<&'static str>,
}

impl Known {
    /// It is asked for without a word of his.
    fn at_once(&self) -> bool {
        match &self.source {
            Source::File(_) => true,
            Source::Web(url) => is_from_a_maker(url),
        }
    }

    fn is_wanted(&self) -> bool {
        !self.asked && (self.shown || self.at_once())
    }

    fn name(&self) -> String {
        match &self.source {
            Source::File(path) => files::shown_name(path),
            Source::Web(url) => {
                let path = Url::parse(url).map(|url| url.path().to_string());
                let name = files::shown_name(&path.unwrap_or_default());
                if files::shows(&name) {
                    return name;
                }
                let ending = self.mime_type.and_then(files::ending_of);
                format!("{UNNAMED}.{}", ending.unwrap_or("png"))
            }
        }
    }

    fn file(&self, id: &str, kind: FileKind) -> FileRef {
        let name = self.name();
        FileRef {
            id: id.to_string(),
            mime_type: self
                .mime_type
                .unwrap_or_else(|| files::type_of(&name))
                .to_string(),
            opens: files::opens(&name),
            name,
            kind,
            size_bytes: self.size_bytes,
            image: self.image.clone(),
            gone: self.gone.map(str::to_string),
        }
    }

    /// Whether its HTML may run in the chat: it is there, and not too large.
    fn runs(&self) -> bool {
        self.gone.is_none() && self.size_bytes.is_none_or(|size| size <= WIDGET_MOST_BYTES)
    }

    fn part(&self, id: &str) -> Part {
        let name = self.name();
        let file = |kind: FileKind| self.file(id, kind);
        if self.gone.is_some() || !self.may_show {
            return Part::File {
                file: file(FileKind::File),
            };
        }
        let comes = self.at_once() && !self.shown && self.trouble.is_none();
        if self.image.is_some() || comes {
            return Part::Pictures {
                pictures: vec![file(FileKind::Image)],
            };
        }
        Part::Unloaded {
            id: id.to_string(),
            label: match &self.source {
                Source::File(_) => name,
                Source::Web(url) => from(url),
            },
            reason: self.trouble.map(str::to_string),
            loads: self.shown && self.trouble.is_none(),
        }
    }
}

/// A piece of a message, before it is known how it shows.
enum Bit {
    Markdown(String),
    /// The id of a file or a picture.
    Named(String),
    /// The id of an HTML file that runs where it stands.
    Widget(String),
}

#[derive(Default)]
pub(crate) struct ChatFiles {
    known: HashMap<String, Known>,
    /// One of them may be to be asked for.
    wants: bool,
    /// How many turns ended since the conversation was read: see [`Part::Widget`].
    reads: u32,
}

impl ChatFiles {
    fn know(&mut self, id: &str, source: Source, may_show: bool) -> &mut Known {
        let number = self.known.len();
        let known = self.known.entry(id.to_string()).or_insert_with(|| Known {
            source,
            number,
            asked: false,
            shown: false,
            may_show,
            size_bytes: None,
            image: None,
            mime_type: None,
            gone: None,
            trouble: None,
        });
        if number == known.number {
            self.wants |= known.is_wanted();
        }
        known
    }

    /// A file of his that a stored message names.
    pub fn his(&mut self, id: &str, path: &str, picture: bool) {
        self.know(id, Source::File(path.to_string()), picture);
    }

    /// The file of a page that the bot opened.
    pub fn page(&mut self, id: &str, path: &str) {
        self.know(id, Source::File(path.to_string()), false);
    }

    /// A turn ended: the bot may have written its widgets anew.
    pub fn turn_ended(&mut self) {
        self.reads = self.reads.wrapping_add(1);
    }

    /// A file that he just sent: what there is to know of it is known.
    pub fn sent(&mut self, file: &FileRef, path: &str) {
        let source = Source::File(path.to_string());
        let known = self.know(&file.id, source, file.kind == FileKind::Image);
        known.asked = true;
        known.size_bytes = file.size_bytes;
        known.image.clone_from(&file.image);
    }

    /// Cuts what the items say into parts, and shows each file as it is known now. A reply that
    /// can still turn out to be a file alone does not show yet.
    pub fn dress(&mut self, items: &mut Vec<Item>) {
        items.retain_mut(|item| {
            let mut read = |markdown: &mut String, parts: &mut Vec<Part>, streams| {
                let (words, bits) = self.read(markdown, streams);
                *markdown = words;
                *parts = self.parts(bits);
            };
            match &mut item.body {
                ItemBody::Reply {
                    markdown,
                    parts,
                    streaming,
                    ..
                } => {
                    read(markdown, parts, *streaming);
                    return !*streaming || !markdown.is_empty();
                }
                ItemBody::Peer {
                    markdown, parts, ..
                }
                | ItemBody::Ran {
                    markdown, parts, ..
                } => read(markdown, parts, false),
                ItemBody::Subagents { subagents, .. } => {
                    for one in subagents {
                        if let Some(found) = &mut one.found {
                            read(found, &mut one.parts, false);
                        }
                    }
                }
                ItemBody::User { files, .. } => self.show_his(files),
                ItemBody::Page { page } => self.show_page(&mut page.kind),
                ItemBody::Receipt { .. } | ItemBody::Failed { .. } | ItemBody::Worked { .. } => {}
            }
            true
        });
    }

    /// Shows each file of items that were dressed before as it is known now.
    pub fn refresh(&self, items: &mut [Item]) {
        let again = |parts: &mut Vec<Part>| {
            let bits = std::mem::take(parts).into_iter().flat_map(bits_of);
            *parts = self.parts(bits.collect());
        };
        for item in items {
            match &mut item.body {
                ItemBody::Reply { parts, .. }
                | ItemBody::Peer { parts, .. }
                | ItemBody::Ran { parts, .. } => again(parts),
                ItemBody::Subagents { subagents, .. } => {
                    subagents.iter_mut().for_each(|one| again(&mut one.parts));
                }
                ItemBody::User { files, .. } => self.show_his(files),
                ItemBody::Page { page } => self.show_page(&mut page.kind),
                ItemBody::Receipt { .. } | ItemBody::Failed { .. } | ItemBody::Worked { .. } => {}
            }
        }
    }

    /// Shows the file of a page as it is known now. An HTML file that cannot run is a file.
    fn show_page(&self, kind: &mut PageKind) {
        let (PageKind::Html { file } | PageKind::File { file }) = kind else {
            return;
        };
        let Some(known) = self.known.get(&file.id) else {
            return;
        };
        let runs = matches!(kind, PageKind::Html { .. }) && known.runs();
        let file = known.file(&file_id(kind), FileKind::File);
        *kind = match runs {
            true => PageKind::Html { file },
            false => PageKind::File { file },
        };
    }

    fn show_his(&self, files: &mut [FileRef]) {
        for file in files {
            if let Some(known) = self.known.get(&file.id) {
                file.size_bytes = known.size_bytes.or(file.size_bytes);
                file.image.clone_from(&known.image);
                file.gone = known.gone.map(str::to_string);
            }
        }
    }

    /// What a text says in words, and its bits when it has more than Markdown.
    fn read(&mut self, text: &str, streams: bool) -> (String, Vec<Bit>) {
        if !streams && !may_name(text) {
            return (text.to_string(), Vec::new());
        }
        let mut words: Vec<String> = Vec::new();
        let mut bits = Vec::new();
        // The Markdown that is drawn says more than the words: a formula.
        let mut drawn_apart = false;
        let pieces = pieces(text, streams);
        let count = pieces.len();
        for (number, piece) in pieces.into_iter().enumerate() {
            match piece {
                Piece::Text(said) => {
                    let more = streams && number + 1 == count;
                    let drawn = match more && text.ends_with('\n') {
                        true => with_math(&format!("{said}\n"), more).trim_end().to_string(),
                        false => with_math(&said, more),
                    };
                    drawn_apart |= drawn != said;
                    words.push(said);
                    bits.push(Bit::Markdown(drawn));
                }
                Piece::Named(named) => {
                    let (key, may_show) = match &named.source {
                        Source::File(path) => (path, files::shows(path)),
                        Source::Web(url) => (url, true),
                    };
                    let id = id_of(key);
                    if !named.said {
                        words.push(match &named.source {
                            Source::Web(url) if named.words.is_empty() => from(url),
                            _ => named.words.clone(),
                        });
                    }
                    self.know(&id, named.source, may_show);
                    // While the reply streams, the file is not read yet.
                    bits.push(match named.widget && !streams {
                        true => Bit::Widget(id),
                        false => Bit::Named(id),
                    });
                }
            }
        }
        if let [Bit::Markdown(_)] = &bits[..]
            && !drawn_apart
        {
            bits.clear();
        }
        (words.join("\n\n"), bits)
    }

    fn parts(&self, bits: Vec<Bit>) -> Vec<Part> {
        let mut parts: Vec<Part> = Vec::new();
        for bit in bits {
            let part = match bit {
                Bit::Markdown(text) => Part::Markdown { text },
                Bit::Named(id) => match self.known.get(&id) {
                    Some(known) => known.part(&id),
                    None => continue,
                },
                Bit::Widget(id) => match self.known.get(&id) {
                    Some(known) if known.runs() => Part::Widget {
                        file: known.file(&id, FileKind::File),
                        reads: self.reads,
                    },
                    Some(known) => known.part(&id),
                    None => continue,
                },
            };
            match (part, parts.last_mut()) {
                (Part::Pictures { pictures }, Some(Part::Pictures { pictures: held })) => {
                    held.extend(pictures);
                }
                (part, _) => parts.push(part),
            }
        }
        parts
    }

    /// Whether one of them may be to be asked for.
    pub fn wants(&self) -> bool {
        self.wants
    }

    /// Those that are to be asked for, the newest first. Each is given once.
    pub fn take_wanted(&mut self) -> Vec<Wanted> {
        self.wants = false;
        let wanted = self.known.iter_mut().filter(|(_, known)| known.is_wanted());
        let mut wanted: Vec<_> = wanted.collect();
        wanted.sort_by_key(|(_, known)| Reverse(known.number));
        let wanted = wanted.into_iter().map(|(id, known)| {
            known.asked = true;
            known.trouble = None;
            Wanted {
                id: id.clone(),
                source: known.source.clone(),
                picture: known.may_show,
                shown_bytes: known.size_bytes.filter(|_| known.image.is_some()),
            }
        });
        wanted.collect()
    }

    /// He wants to see a picture that is not there.
    pub fn show(&mut self, id: &str) {
        if let Some(known) = self.known.get_mut(id)
            && known.image.is_none()
            && (!known.shown || known.trouble.is_some())
        {
            known.trouble = None;
            known.shown = true;
            known.asked = false;
            self.wants = true;
        }
    }

    /// Takes what came of asking for one. False: it shows as it did.
    pub fn told(&mut self, id: &str, told: &Told) -> bool {
        let Some(known) = self.known.get_mut(id) else {
            return false;
        };
        let before = known.part(id);
        match told {
            Told::Size(size) => {
                known.size_bytes = Some(*size);
                known.gone = None;
            }
            Told::Picture(picture) => {
                known.image = Some(picture.image_ref());
                known.mime_type = Some(picture.mime_type);
                known.size_bytes = Some(picture.bytes.len() as u64);
                known.gone = None;
                known.trouble = None;
            }
            Told::File(size) => {
                known.may_show = false;
                known.image = None;
                known.mime_type = None;
                known.size_bytes = Some(*size);
                known.gone = None;
            }
            Told::Gone(why) => {
                known.gone = Some(why);
                known.image = None;
            }
            // A file is asked for again with the next reading of the conversation.
            Told::Failed(why) => {
                known.trouble = Some(why);
                known.asked = matches!(known.source, Source::Web(_));
            }
            Told::NotAsked => known.asked = false,
        }
        known.part(id) != before
    }

    pub fn source(&self, id: &str) -> Option<&Source> {
        self.known.get(id).map(|known| &known.source)
    }

    /// The file that shows this picture.
    pub fn with_image(&self, image_id: &str) -> Option<&str> {
        let shows = |known: &Known| known.image.as_ref().is_some_and(|i| i.id == image_id);
        let mut known = self.known.iter();
        known
            .find(|(_, known)| shows(known))
            .map(|(id, _)| id.as_str())
    }

    /// Nobody looks at the conversation any more: what the gateway has is asked for again when he
    /// comes back. The sizes stay, so that each has its place at once.
    pub fn ask_again(&mut self) {
        for known in self.known.values_mut() {
            known.asked &= matches!(known.source, Source::Web(_));
        }
    }

    /// The conversation was read again: what did not come is asked for again.
    pub fn retry(&mut self) {
        self.wants = self.known.values().any(Known::is_wanted);
    }
}

fn bits_of(part: Part) -> Vec<Bit> {
    match part {
        Part::Markdown { text } => vec![Bit::Markdown(text)],
        Part::Pictures { pictures } => pictures.into_iter().map(|p| Bit::Named(p.id)).collect(),
        Part::File { file } => vec![Bit::Named(file.id)],
        Part::Widget { file, .. } => vec![Bit::Widget(file.id)],
        Part::Unloaded { id, .. } => vec![Bit::Named(id)],
    }
}

fn file_id(kind: &PageKind) -> String {
    match kind {
        PageKind::Html { file } | PageKind::File { file } => file.id.clone(),
        PageKind::Web { .. } | PageKind::Local { .. } => String::new(),
    }
}

/// What a text says in words: a file by its name.
pub(crate) fn in_words(text: &str) -> String {
    ChatFiles::default().read(text, false).0
}

/// The same for a piece of a text that the gateway cut out. What is left of a path that it cut
/// through is not shown. `begun`: the text began before it.
pub(crate) fn cut_in_words(text: &str, begun: bool) -> String {
    let first = text.find(char::is_whitespace).unwrap_or(text.len());
    let text = match text[..first].rfind('/') {
        Some(at) if begun => &text[at + 1..],
        _ => text,
    };
    // A name at the end without an ending of its own is a piece of a name.
    let last = TAGS.iter().filter_map(|tag| text.rfind(tag)).max();
    let last = last.filter(|at| {
        let path = text[*at..].trim_end_matches(['.', '…']);
        !path.contains(char::is_whitespace) && !files::is_known(path)
    });
    in_words(&text[..last.unwrap_or(text.len())])
}

/// Whether a text can name a file or a picture at all. Most do not, and are not read.
fn may_name(text: &str) -> bool {
    ["EDIA:", "edia:", "::preview{", "](", "[[", "$"]
        .iter()
        .any(|sign| text.contains(sign))
}

/// All the parts of an item.
fn parts_of(item: &Item) -> Vec<&Part> {
    match &item.body {
        ItemBody::Reply { parts, .. }
        | ItemBody::Peer { parts, .. }
        | ItemBody::Ran { parts, .. } => parts.iter().collect(),
        ItemBody::Subagents { subagents, .. } => {
            subagents.iter().flat_map(|one| &one.parts).collect()
        }
        ItemBody::User { .. }
        | ItemBody::Receipt { .. }
        | ItemBody::Failed { .. }
        | ItemBody::Page { .. }
        | ItemBody::Worked { .. } => Vec::new(),
    }
}

/// The files that an item shows, his or a bot's.
fn files_of(item: &Item) -> impl Iterator<Item = &FileRef> {
    let his: &[FileRef] = match &item.body {
        ItemBody::User { files, .. } => files,
        ItemBody::Page { page } => match &page.kind {
            PageKind::Html { file } | PageKind::File { file } => std::slice::from_ref(file),
            PageKind::Web { .. } | PageKind::Local { .. } => &[],
        },
        _ => &[],
    };
    let shown = parts_of(item).into_iter().flat_map(|part| match part {
        Part::Pictures { pictures } => &pictures[..],
        Part::File { file } | Part::Widget { file, .. } => std::slice::from_ref(file),
        Part::Markdown { .. } | Part::Unloaded { .. } => &[],
    });
    his.iter().chain(shown)
}

/// The file of this id that an item shows.
pub(crate) fn of_item<'a>(item: &'a Item, file_id: &str) -> Option<&'a FileRef> {
    files_of(item).find(|file| file.id == file_id)
}

/// The ids of the pictures that an item shows.
pub(crate) fn images_of(item: &Item) -> impl Iterator<Item = &str> {
    files_of(item).filter_map(|file| Some(file.image.as_ref()?.id.as_str()))
}

/// Whether an item has a picture of this id that is not there.
pub(crate) fn has_unloaded(item: &Item, file_id: &str) -> bool {
    let is = |part: &Part| matches!(part, Part::Unloaded { id, .. } if id == file_id);
    parts_of(item).into_iter().any(is)
}

fn host_of(url: &str) -> Option<String> {
    Some(Url::parse(url).ok()?.host_str()?.to_string())
}

pub(crate) fn is_from_a_maker(url: &str) -> bool {
    let host = host_of(url).unwrap_or_default();
    MAKERS.iter().any(|maker| {
        let before = host.strip_suffix(maker);
        before.is_some_and(|before| before.is_empty() || before.ends_with('.'))
    })
}

fn from(url: &str) -> String {
    format!("{PICTURE_FROM} {}", host_of(url).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(markdown: &str) -> Vec<Item> {
        vec![Item {
            id: "i1".to_string(),
            time_ms: 0,
            body: ItemBody::Reply {
                markdown: markdown.to_string(),
                parts: Vec::new(),
                streaming: false,
                to: None,
            },
        }]
    }

    /// The parts of the reply, each in a line.
    fn lines(items: &[Item]) -> Vec<String> {
        let named = |file: &FileRef| match (&file.image, file.size_bytes, &file.gone) {
            (_, _, Some(gone)) => format!("{}: {gone}", file.name),
            (Some(image), ..) => format!("{} {}x{}", file.name, image.width, image.height),
            (None, Some(size), _) => format!("{} {size}", file.name),
            _ => file.name.clone(),
        };
        let line = |part: &Part| match part {
            Part::Markdown { text } => text.clone(),
            Part::Pictures { pictures } => {
                let names: Vec<_> = pictures.iter().map(named).collect();
                format!("[{}]", names.join(", "))
            }
            Part::File { file } => format!("({})", named(file)),
            Part::Widget { file, reads } => format!("<{} {reads}>", named(file)),
            Part::Unloaded {
                label,
                reason,
                loads,
                ..
            } => format!("?{label} {reason:?} {loads}"),
        };
        parts_of(&items[0]).into_iter().map(line).collect()
    }

    fn png(number: u8) -> Arc<Picture> {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x01".to_vec();
        png.push(number);
        Picture::read(png).expect("a picture")
    }

    const SHOT: &str = "https://status.example.com/uptime.png";

    #[test]
    fn a_reply_shows_each_file_as_it_is_known_and_reads_as_its_names() {
        let text = format!(
            "Here:\n\nMEDIA:/w/a.png\nMEDIA:/w/b.png\n\nand MEDIA:/w/report.pdf\n\n![Up]({SHOT})"
        );
        let mut files = ChatFiles::default();
        let mut items = reply(&text);
        files.dress(&mut items);
        let ItemBody::Reply { markdown, .. } = &items[0].body else {
            panic!("a reply");
        };
        assert_eq!(markdown, "Here:\n\na.png\n\nb.png\n\nand report.pdf\n\nUp");
        let web = "?Picture from status.example.com None false";
        let first = [
            "Here:",
            "[a.png, b.png]",
            "and report.pdf",
            "(report.pdf)",
            web,
        ];
        assert_eq!(lines(&items), first);

        // The newest first, and nothing of the web.
        let wanted = files.take_wanted();
        let sources: Vec<_> = wanted.iter().map(|wanted| wanted.source.clone()).collect();
        let paths = ["/w/report.pdf", "/w/b.png", "/w/a.png"];
        assert_eq!(sources, paths.map(|path| Source::File(path.to_string())));
        assert!(files.take_wanted().is_empty());

        assert!(files.told(&wanted[0].id, &Told::Size(7)));
        assert!(files.told(&wanted[1].id, &Told::Gone(GONE)));
        assert!(files.told(&wanted[2].id, &Told::Picture(png(1))));
        files.refresh(&mut items);
        let mut again = reply(&text);
        files.dress(&mut again);
        assert_eq!(items, again);
        let then = [
            "Here:",
            "[a.png 2x1]",
            "(b.png: No longer on the gateway)",
            "and report.pdf",
            "(report.pdf 7)",
            web,
        ];
        assert_eq!(lines(&items), then);
    }

    #[test]
    fn an_html_file_on_a_line_of_its_own_runs_once_the_reply_is_whole() {
        let text = "Here:\n\n::preview{file=\"/w/runs.html\"}\n\nMEDIA:/w/runs.html";
        let mut files = ChatFiles::default();
        let mut streaming = reply(text);
        if let ItemBody::Reply { streaming, .. } = &mut streaming[0].body {
            *streaming = true;
        }
        files.dress(&mut streaming);
        assert_eq!(lines(&streaming), ["Here:", "(runs.html)"]);

        let mut items = reply(text);
        files.dress(&mut items);
        // A `MEDIA:` tag of the same file stays a file.
        assert_eq!(lines(&items), ["Here:", "<runs.html 0>", "(runs.html)"]);
        let wanted = files.take_wanted();
        files.turn_ended();
        files.refresh(&mut items);
        assert_eq!(lines(&items), ["Here:", "<runs.html 1>", "(runs.html)"]);

        // Too large to run, it is a file.
        assert!(files.told(&wanted[0].id, &Told::File(WIDGET_MOST_BYTES + 1)));
        files.refresh(&mut items);
        let large = format!("(runs.html {})", WIDGET_MOST_BYTES + 1);
        assert_eq!(lines(&items), ["Here:", large.as_str(), large.as_str()]);
    }

    #[test]
    fn a_web_picture_comes_when_he_wants_it_and_can_be_tried_again() {
        let text = format!("![]({SHOT})");
        let mut files = ChatFiles::default();
        let mut items = reply(&text);
        files.dress(&mut items);
        assert!(files.take_wanted().is_empty());
        let id = id_of(SHOT);

        for _ in 0..2 {
            files.show(&id);
            files.refresh(&mut items);
            assert_eq!(
                lines(&items),
                ["?Picture from status.example.com None true"]
            );
            assert_eq!(files.take_wanted().len(), 1);
            files.show(&id);
            assert!(files.take_wanted().is_empty());

            files.told(&id, &Told::Failed("It did not load"));
            files.refresh(&mut items);
            let failed = r#"?Picture from status.example.com Some("It did not load") false"#;
            assert_eq!(lines(&items), [failed]);
            // Only he has it asked for again.
            files.retry();
            assert!(files.take_wanted().is_empty());
        }

        files.show(&id);
        files.take_wanted();
        files.told(&id, &Told::Picture(png(1)));
        files.ask_again();
        files.retry();
        assert!(files.take_wanted().is_empty());
        files.refresh(&mut items);
        assert_eq!(lines(&items), ["[uptime.png 2x1]"]);
    }

    #[test]
    fn a_picture_that_did_not_come_is_asked_for_with_the_next_reading() {
        let mut files = ChatFiles::default();
        let mut items = reply("MEDIA:/w/a.png");
        files.dress(&mut items);
        let id = files.take_wanted().remove(0).id;
        files.told(&id, &Told::Failed("It did not load"));
        files.refresh(&mut items);
        assert_eq!(lines(&items), [r#"?a.png Some("It did not load") false"#]);

        files.retry();
        assert_eq!(files.take_wanted().len(), 1);
        files.refresh(&mut items);
        assert_eq!(lines(&items), ["[a.png]"]);
    }

    #[test]
    fn a_formula_is_drawn_apart_and_its_words_stay_as_the_bot_wrote_them() {
        let mut files = ChatFiles::default();
        let mut items = reply("The rate is $r$.\n\nIt costs $5 and $10.");
        files.dress(&mut items);
        let ItemBody::Reply { markdown, .. } = &items[0].body else {
            panic!("a reply");
        };
        assert_eq!(markdown, "The rate is $r$.\n\nIt costs $5 and $10.");
        let drawn = "The rate is `\u{E000}r`.\n\nIt costs $5 and $10.";
        assert_eq!(lines(&items), [drawn]);

        let mut money = reply("It costs $5 and $10.");
        files.dress(&mut money);
        assert!(lines(&money).is_empty());
    }

    #[test]
    fn what_copy_takes_has_formulas_as_written_and_files_by_name() {
        let mut files = ChatFiles::default();
        let written = "**Rate** is $r$:\n\n$$\nr = \\frac{a}{b}\n$$\n\nMEDIA:/w/report.pdf\n\n::preview{file=\"/w/secret/runs.html\"}";
        let mut items = reply(written);
        files.dress(&mut items);
        let ItemBody::Reply { markdown, .. } = &items[0].body else {
            panic!("a reply");
        };
        let copy = "**Rate** is $r$:\n\n$$\nr = \\frac{a}{b}\n$$\n\nreport.pdf\n\nruns.html";
        assert_eq!(markdown, copy);
        assert!(lines(&items)[0].contains("```math"), "{:?}", lines(&items));
        assert_eq!(lines(&items)[2], "<runs.html 0>");
    }

    #[test]
    fn a_hint_for_another_app_is_in_no_words() {
        let mut files = ChatFiles::default();
        let mut items = reply("Read out:\n\n[[audio_as_voice]]\nMEDIA:/w/summary.ogg");
        files.dress(&mut items);
        let ItemBody::Reply { markdown, .. } = &items[0].body else {
            panic!("a reply");
        };
        assert_eq!(markdown, "Read out:\n\nsummary.ogg");
        assert_eq!(lines(&items), ["Read out:", "(summary.ogg)"]);
    }

    #[test]
    fn a_text_that_was_cut_shows_no_path() {
        let cases = [
            ("Done. MEDIA:/home/ada/a.png", false, "Done. a.png"),
            ("Done. MEDIA:/home/ada/a.png...", false, "Done. a.png..."),
            ("Done. MEDIA:/home/ad...", false, "Done. "),
            ("Done. MEDIA:/home/ada/char", false, "Done. "),
            ("Done. MEDIA:/home/ada/a cha", false, "Done. a cha"),
            ("me/ada/a.png is the chart", true, "a.png is the chart"),
            ("either/or is fine", false, "either/or is fine"),
            ("it is done", true, "it is done"),
        ];
        for (text, begun, shown) in cases {
            assert_eq!(cut_in_words(text, begun), shown, "{text}");
        }
    }

    #[test]
    fn only_the_hosts_of_a_maker_are_asked_at_once() {
        let cases = [
            ("https://fal.media/files/a.png", true),
            ("https://v3.fal.media/a.png", true),
            ("https://queue.fal.run/a.png", true),
            ("https://notfal.media/a.png", false),
            ("https://fal.media.example.com/a.png", false),
            ("https://storage.googleapis.com/fal/a.png", false),
            ("https://fal.media@example.com/a.png", false),
        ];
        for (url, at_once) in cases {
            assert_eq!(is_from_a_maker(url), at_once, "{url}");
        }
    }
}
