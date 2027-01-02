//! The made-up files of the sample world, and how they are got.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use tokio::sync::mpsc::Sender;

use super::data;
use crate::backend::Chunk;
use crate::chat_files::{ChatFiles, GONE, Told, id_of};
use crate::files;
use crate::parts::Source;
use crate::picture::Picture;
use crate::state::World;
use crate::view::{FileRef, ItemBody, PageKind};

pub(super) const LAYOUT: &str = "/srv/uploads/layout.png";
pub(super) const REQUIREMENTS: &str = "/srv/uploads/requirements.md";
pub(super) const KEY_CARD: &str = "/srv/uploads/key_card.jpg";
pub(super) const SCREENSHOT: &str = "/srv/uploads/Screenshot 09.41.png";

/// The file whose first download breaks off.
const BREAKS_OFF: &str = "/srv/board/orders-april.csv";

const SCREENSHOT_PNG: &[u8] = include_bytes!("board/screenshot.png");

pub(super) const CLEANED: &str = "Done. The script that did it is \
    MEDIA:/srv/board/clean-exports.sh and can run again. The two newest exports are still here:

MEDIA:/srv/board/orders-april.csv
MEDIA:/srv/board/orders-may.csv";

pub(super) const SLOW_MONDAYS: &str = "On Mondays there are **four times** as many reorders as on \
    any other day:

MEDIA:/srv/board/reorders-per-day.png

Each reorder locks the whole column, so the board waits for all of them. The report says it in \
    one page, and the numbers are in the other file.

MEDIA:/srv/board/monday-load.pdf
MEDIA:/srv/board/reorders.csv";

pub(super) const FIXED: &str = "Before, after, and the phone. Now a reorder locks one card only.

MEDIA:/srv/board/board-before.png
MEDIA:/srv/board/board-after.png
MEDIA:/srv/board/board-phone.png

The status page shows the four slow Mondays:

![Uptime in the last 30 days](https://status.example.com/uptime.png)";

pub(super) const RECORDED: &str = "The recording of the new board, and the summary read out:

MEDIA:/srv/board/board-run.mp4

[[audio_as_voice]]
MEDIA:/srv/board/summary.ogg

The same recording for the old player of the meeting room is \
    [board-run.wmv](/srv/board/board-run.wmv).";

/// The widget, the page and the widget that wants the web of a chat about the runs.
pub(super) const RUNS_WIDGET: &str = "/srv/board/runs.html";
pub(super) const MOCKUP: &str = "/srv/board/mockup.html";
const RUNS_HTML: &str = include_str!("board/runs.html");
/// What the bot says when the widget asks it about Thursday, and writes into the widget.
const THURSDAY: &str = "Thursday: 31 runs, 24 of them were retries of one job.";

pub(super) const RUNS: &str = "Quieter than it looks: one day does most of the work.

::preview{file=\"/srv/board/runs.html\"}

I made the dashboard mockup as a page:";

pub(super) const CHARTED: &str = "The retries, drawn with a chart library from the web:

::preview{file=\"/srv/board/chart.html\"}";

pub(super) const RETRIES: &str = "> [!WARNING]
> The retry job has no limit.

- [x] Find the noisy job
- [ ] Give it a retry limit

Of $102$ runs on Thursday, $24$ were retries, so

$$
rate = \\frac{retries}{runs} = \\frac{24}{102} \\approx 0.24
$$

The old plan cost $5 a day and the new one $10.

```yaml
retry:
  limit: 3   # was: none
  backoff: \"30s\"
```";

const SCRIPT: &str = "#!/bin/sh
# Removes the exports that are older than two months.
find /srv/board -name 'orders-*.csv' -mtime +60 -delete
";

const REQUIREMENT: &str = "- The list keeps its place when a row is added.\n";
const REQUIREMENTS_BYTES: usize = 3_460;
const ROWS: usize = 36_000;

/// What a file holds. `None`: it is no longer there.
fn content(source: &Source) -> Option<Vec<u8>> {
    let path = match source {
        Source::File(path) => path,
        Source::Web(_) => return Some(include_bytes!("board/uptime.png").to_vec()),
    };
    let bytes: &[u8] = match path.as_str() {
        LAYOUT => return Some(data::sample_picture().bytes.clone()),
        KEY_CARD => data::TURNED,
        SCREENSHOT => SCREENSHOT_PNG,
        "/srv/board/reorders-per-day.png" => include_bytes!("board/chart.png"),
        "/srv/board/board-before.png" => include_bytes!("board/before.png"),
        "/srv/board/board-after.png" => include_bytes!("board/after.png"),
        "/srv/board/board-phone.png" => include_bytes!("board/phone.png"),
        "/srv/board/clean-exports.sh" => SCRIPT.as_bytes(),
        "/srv/board/board-run.mp4" => include_bytes!("board/board-run.mp4"),
        "/srv/board/summary.ogg" => include_bytes!("board/summary.ogg"),
        "/srv/board/board-run.wmv" => include_bytes!("board/board-run.wmv"),
        "/srv/board/monday-load.pdf" => return Some(report()),
        RUNS_WIDGET => RUNS_HTML.as_bytes(),
        "/srv/board/chart.html" => include_bytes!("board/chart.html"),
        MOCKUP => include_bytes!("board/mockup.html"),
        "/srv/board/reorders.csv" => return Some(orders(ROWS)),
        BREAKS_OFF => return Some(orders(ROWS / 6)),
        REQUIREMENTS => {
            let times = REQUIREMENTS_BYTES.div_ceil(REQUIREMENT.len());
            let mut text = REQUIREMENT.repeat(times).into_bytes();
            text.truncate(REQUIREMENTS_BYTES);
            return Some(text);
        }
        _ => return None,
    };
    Some(bytes.to_vec())
}

fn orders(rows: usize) -> Vec<u8> {
    let mut text = "order,minute,waited_ms\n".to_string();
    for row in 0..rows {
        let _ = writeln!(
            text,
            "order-{},{},{}",
            1_000 + row,
            row % 1_440,
            row * 7 % 900
        );
    }
    text.into_bytes()
}

/// A PDF of one page.
fn report() -> Vec<u8> {
    let lines = [
        "BT /F1 22 Tf 72 740 Td (The board on Mondays) Tj ET",
        "BT /F1 12 Tf 72 706 Td (Each reorder locks the whole column, and Monday has 412 of them.) Tj ET",
        "BT /F1 12 Tf 72 686 Td (Any other day has 131 at most. The fix locks one card only.) Tj ET",
    ];
    let page = lines.join("\n");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_string(),
        format!("<< /Length {} >>\nstream\n{page}\nendstream", page.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    let mut pdf = "%PDF-1.4\n".to_string();
    let mut places = String::new();
    for (number, object) in (1..).zip(&objects) {
        let _ = writeln!(places, "{:010} 00000 n ", pdf.len());
        let _ = writeln!(pdf, "{number} 0 obj\n{object}\nendobj");
    }
    let (count, start) = (objects.len() + 1, pdf.len());
    let _ = write!(
        pdf,
        "xref\n0 {count}\n0000000000 65535 f \n{places}trailer\n<< /Size {count} /Root 1 0 R >>\n\
         startxref\n{start}\n%%EOF\n"
    );
    pdf.into_bytes()
}

/// How a file comes: in pieces, as from a gateway.
const PIECE: usize = 64 * 1024;
const PIECE_MS: u64 = 60;
const BROKEN_OFF: &str = "The connection broke off";

#[derive(Default)]
pub(super) struct Files {
    /// By conversation.
    chats: HashMap<String, ChatFiles>,
    /// The content of what he sends from here, by the id of the file.
    pub sent: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    broke_off: HashSet<String>,
    /// What the bot wrote into a file since the start, by its path.
    written: HashMap<String, Vec<u8>>,
}

impl Files {
    /// Shows the files that the sample messages name.
    pub fn show_all(&mut self, world: &mut World) {
        let World { convs, held, .. } = world;
        for conv in convs {
            let chat = self.chats.entry(conv.id.clone()).or_default();
            for item in &conv.items {
                if let ItemBody::Page { page } = &item.body
                    && let PageKind::Html { file } | PageKind::File { file } = &page.kind
                    && id_of(MOCKUP) == file.id
                {
                    chat.page(&file.id, MOCKUP);
                }
            }
            chat.dress(&mut conv.items);
            let his = conv.items.iter().filter_map(|item| match &item.body {
                ItemBody::User { files, .. } => Some(files),
                _ => None,
            });
            for file in his.flatten() {
                let paths = [LAYOUT, REQUIREMENTS, KEY_CARD, SCREENSHOT];
                let path = paths.into_iter().find(|path| id_of(path) == file.id);
                if let Some(path) = path {
                    chat.his(&file.id, path, files::shows(path));
                }
            }
            for wanted in chat.take_wanted() {
                let told = match content(&wanted.source) {
                    Some(bytes) if !wanted.picture => Told::Size(bytes.len() as u64),
                    Some(bytes) => {
                        let picture = Picture::read(bytes).expect("a sample picture");
                        held.put(picture.clone());
                        Told::Picture(picture)
                    }
                    None => Told::Gone(GONE),
                };
                chat.told(&wanted.id, &told);
            }
            chat.refresh(&mut conv.items);
        }
    }

    /// He wants to see a picture: it is on its way.
    pub fn show(&mut self, world: &mut World, id: &str, file_id: &str) {
        if let (Some(chat), Some(conv)) = (self.chats.get_mut(id), world.conv_mut(id)) {
            chat.show(file_id);
            chat.refresh(&mut conv.items);
        }
    }

    /// It came.
    pub fn came(&mut self, world: &mut World, id: &str, file_id: &str) {
        let Some(chat) = self.chats.get_mut(id) else {
            return;
        };
        let content = chat.source(file_id).and_then(content);
        if let Some(picture) = content.and_then(Picture::read) {
            chat.told(file_id, &Told::Picture(picture.clone()));
            world.held.put(picture);
        }
        if let Some(conv) = world.conv_mut(id) {
            chat.refresh(&mut conv.items);
        }
    }

    fn held(&self, id: &str, file_id: &str) -> Option<Vec<u8>> {
        let sent = self.sent.lock().expect("the sent files");
        let source = self.chats.get(id).and_then(|chat| chat.source(file_id));
        let written = || match source? {
            Source::File(path) => self.written.get(path).cloned(),
            Source::Web(_) => None,
        };
        let sample = || content(source?);
        sent.get(file_id).cloned().or_else(written).or_else(sample)
    }

    /// A widget asked the bot something: it writes the answer into the widget, which is read
    /// again once the turn is over. What the bot says.
    pub fn widget_asked(&mut self, world: &mut World, id: &str, text: &str) -> String {
        if !text.contains("Thursday") {
            return format!("I got “{text}” from the widget.");
        }
        let asked = RUNS_HTML.replace(
            r#"<span id="note">Thursday is the odd one out.</span><button class="wg-ask" data-hermes-send="Why was Thursday high?">Why was Thursday high?</button>"#,
            &format!(r#"<span id="note">{THURSDAY}</span>"#),
        );
        self.written
            .insert(RUNS_WIDGET.to_string(), asked.into_bytes());
        if let (Some(chat), Some(conv)) = (self.chats.get_mut(id), world.conv_mut(id)) {
            chat.turn_ended();
            chat.refresh(&mut conv.items);
        }
        THURSDAY.to_string()
    }

    pub fn get(&mut self, id: &str, file_id: &str, chunks: Sender<Chunk>) {
        let breaks_off = file_id == id_of(BREAKS_OFF) && self.broke_off.insert(file_id.to_string());
        let held = self.held(id, file_id);
        thread::spawn(move || {
            let Some(bytes) = held else {
                let _ = chunks.blocking_send(Chunk::Failed(GONE));
                return;
            };
            for piece in bytes.chunks(PIECE) {
                thread::sleep(Duration::from_millis(PIECE_MS));
                if chunks.blocking_send(Chunk::Bytes(piece.to_vec())).is_err() {
                    return;
                }
                if breaks_off {
                    let _ = chunks.blocking_send(Chunk::Failed(BROKEN_OFF));
                    return;
                }
            }
            let _ = chunks.blocking_send(Chunk::End);
        });
    }
}

/// Names a file that he sends from here, and keeps its content.
pub(super) fn keep(sent: &Mutex<HashMap<String, Vec<u8>>>, file: &mut FileRef, bytes: Vec<u8>) {
    let mut sent = sent.lock().expect("the sent files");
    file.id = id_of(&format!("{}/{}", sent.len(), file.name));
    sent.insert(file.id.clone(), bytes);
}
