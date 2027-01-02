//! The files and pictures that a bot puts in what it says, and what he does with them.

use std::io::Read;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ortzi_core::keep::{FileOf, Played};
use ortzi_core::{FileRef, Item, ItemBody, OrtziError, Part, Push};
use serde_json::{Value, json};

use crate::support::Harness;
use crate::support::fake_gateway::{
    DOWNLOAD, FakeGateway, PROXY, READ_DATA_URL, STAT, Sending, State,
};
use crate::support::scene::*;

const GONE: &str = "No longer on the gateway";
const NOT_LOADED: &str = "It did not load";
const MEGABYTE: usize = 1024 * 1024;

/// A PNG as far as the core reads one: 2 by 1, of this length and with this content.
fn png(number: u8, length: usize) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x01".to_vec();
    png.resize(length.max(png.len() + 1), number);
    png
}

fn data_url(mime: &str, content: &[u8]) -> String {
    format!("data:{mime};base64,{}", STANDARD.encode(content))
}

fn put(state: &mut State, path: &str, content: &[u8]) {
    let mime = if path.ends_with(".png") {
        "image/png"
    } else {
        "application/octet-stream"
    };
    state
        .files
        .insert(path.to_string(), data_url(mime, content));
}

/// A chat whose last message is a reply of this text.
fn said(text: &str) -> State {
    let mut state = state("slow");
    let rows = json!([row(1, "user", "Show me."), row(2, "assistant", text)]);
    state.rows.insert(CHAT.to_string(), rows);
    state
}

fn last(harness: &Harness) -> Item {
    let mut items = harness.conversation(CHAT).items;
    items.retain(|item| !matches!(item.body, ItemBody::Worked { .. }));
    items.pop().expect("an item")
}

fn parts(item: &Item) -> &[Part] {
    match &item.body {
        ItemBody::Reply { parts, .. } | ItemBody::Peer { parts, .. } => parts,
        other => panic!("no parts: {other:?}"),
    }
}

fn named(file: &FileRef) -> String {
    match (&file.gone, &file.image, file.size_bytes) {
        (Some(gone), ..) => format!("{}: {gone}", file.name),
        (_, Some(image), _) => format!("{} {}x{}", file.name, image.width, image.height),
        (_, _, Some(size)) => format!("{} {size}", file.name),
        _ => file.name.clone(),
    }
}

/// The last message, a line for each of its parts.
fn shown(harness: &Harness) -> Vec<String> {
    if matches!(last(harness).body, ItemBody::User { .. }) {
        return Vec::new();
    }
    let line = |part: &Part| match part {
        Part::Markdown { text } => text.clone(),
        Part::Pictures { pictures } => {
            format!(
                "[{}]",
                pictures.iter().map(named).collect::<Vec<_>>().join(", ")
            )
        }
        Part::File { file } => format!("({})", named(file)),
        Part::Widget { file, .. } => format!("<{}>", named(file)),
        Part::Unloaded {
            label,
            reason,
            loads,
            ..
        } => match (reason, loads) {
            (Some(reason), _) => format!("?{label}: {reason}"),
            (None, loads) => format!("?{label}{}", if *loads { "…" } else { "" }),
        },
    };
    parts(&last(harness)).iter().map(line).collect()
}

fn wait_shown(harness: &Harness, lines: &[&str]) {
    let mut now = Vec::new();
    let deadline = std::time::Instant::now() + PATIENCE;
    while now != lines {
        assert!(
            std::time::Instant::now() < deadline,
            "it never showed {lines:#?}, it shows {now:#?}"
        );
        thread::sleep(Duration::from_millis(5));
        now = shown(harness);
    }
}

/// The files of the last message, in order.
fn files(harness: &Harness) -> Vec<FileRef> {
    let item = last(harness);
    let files = parts(&item).iter().flat_map(|part| match part {
        Part::Pictures { pictures } => pictures.clone(),
        Part::File { file } => vec![file.clone()],
        _ => Vec::new(),
    });
    files.collect()
}

fn unloaded(harness: &Harness) -> String {
    let item = last(harness);
    let found = parts(&item).iter().find_map(|part| match part {
        Part::Unloaded { id, .. } => Some(id.clone()),
        _ => None,
    });
    found.expect("a picture that is not there")
}

fn reason<T: std::fmt::Debug>(result: Result<T, OrtziError>) -> String {
    match result {
        Err(OrtziError::Refused { reason }) => reason,
        other => panic!("not refused: {other:?}"),
    }
}

/// A folder of its own for a test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("ortzi-files-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).expect("a folder");
        Self(path)
    }

    fn at(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_string()
    }

    fn is_empty(&self) -> bool {
        std::fs::read_dir(&self.0).unwrap().next().is_none()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn get(harness: &Harness, file: &FileRef, path: String) -> Result<(), OrtziError> {
    let item = last(harness);
    harness
        .core
        .get_file(CHAT.into(), item.id, file.id.clone(), path)
}

const TEXT: &str = "Here is the chart:\n\nMEDIA:/work/a chart.png\n\nThe numbers are in \
    MEDIA:/work/numbers.csv now.\nMEDIA:/work/old.pdf";
const PARTS: [&str; 5] = [
    "Here is the chart:",
    "[a chart.png 2x1]",
    "The numbers are in numbers.csv now.",
    "(numbers.csv 5)",
    "(old.pdf: No longer on the gateway)",
];

fn with_files(mut state: State) -> State {
    put(&mut state, "/work/a chart.png", &png(1, 40));
    put(&mut state, "/work/numbers.csv", b"1,2,3");
    state
}

#[test]
fn a_reply_shows_its_files_live_and_from_history_alike_and_never_a_path() {
    let gateway = FakeGateway::start(with_files(state("slow")));
    let harness = opened(&gateway, CHAT);
    harness.core.send(CHAT.into(), "Go.".into(), None).unwrap();
    let submission = gateway.called("prompt.submit")["submission_id"].clone();
    let say = |kind: &str, payload: Value| gateway.event(Some(CHAT), kind, payload);
    say("message.start", json!({"turn_id": "t1"}));
    for (offset, letter) in TEXT.char_indices() {
        let delta = json!({
            "text": letter.to_string(), "turn_id": "t1", "segment": 0, "offset": offset,
        });
        say("message.delta", delta);
    }
    // A client that comes in the middle has the same.
    // The file in the sentence comes when its paragraph is over.
    wait_shown(&harness, &PARTS[..3]);
    let id = last(&harness).id;
    let second = opened(&gateway, CHAT);

    let mut asked = row(3, "user", "Go.");
    asked["display_metadata"] = json!({"submission_id": submission});
    let rows = json!([asked, row(4, "assistant", TEXT)]);
    let mut state = gateway.state.lock().unwrap();
    state.rows.insert(CHAT.to_string(), rows);
    drop(state);
    say(
        "message.complete",
        json!({"text": TEXT, "persisted_turn": {
            "submission_id": submission, "final_assistant_row_id": 4,
        }}),
    );
    say("session.info", json!({"running": false}));

    wait_shown(&harness, &PARTS);
    wait_shown(&second, &PARTS);
    let fresh = opened(&gateway, CHAT);
    wait_shown(&fresh, &PARTS);
    assert_eq!(parts(&last(&harness)), parts(&last(&fresh)));
    assert_eq!(parts(&last(&harness)), parts(&last(&second)));
    assert_eq!(last(&harness).id, id, "the reply keeps its id");
    harness.caught_up(CHAT);

    for push in harness.pushes() {
        // The folders of the projects are in the roster.
        if matches!(push, Push::Roster(_)) {
            continue;
        }
        let said = format!("{push:?}");
        assert!(!said.contains("MEDIA") && !said.contains("/work"), "{said}");
    }
    // A reply grows by its new words alone.
    let patches = harness.patches(CHAT).into_iter();
    let replaced =
        patches.filter(|patch| format!("{:?}", patch.change).starts_with("ItemReplaced"));
    assert!(replaced.count() < 20, "most of the words are appended");
}

#[test]
fn a_message_of_another_bot_shows_its_files_too() {
    let text = "Message from 🤖 Juno (@beta): Here it is:\n\nMEDIA:/work/a chart.png";
    let mut state = with_files(state("slow"));
    let mut note = row(1, "user", text);
    note["display_kind"] = json!("internal_notification");
    state.rows.insert(CHAT.to_string(), json!([note]));
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);

    wait_shown(&harness, &["Here it is:", "[a chart.png 2x1]"]);
    assert!(matches!(last(&harness).body, ItemBody::Peer { .. }));
}

#[test]
fn what_is_no_picture_or_too_large_or_kept_back_is_a_file() {
    let text = "MEDIA:/work/page.png\nMEDIA:/work/huge.png\nMEDIA:/work/.env\nMEDIA:/work/a.heic";
    let mut state = said(text);
    put(&mut state, "/work/page.png", b"<html>");
    put(&mut state, "/work/huge.png", &png(1, 8 * MEGABYTE + 1));
    put(&mut state, "/work/.env", b"A=1");
    put(&mut state, "/work/a.heic", b"heic");
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);

    wait_shown(
        &harness,
        &[
            "(page.png 6)",
            "(huge.png 8388609)",
            "(.env: The gateway does not give it out)",
            "(a.heic 4)",
        ],
    );
    let opens: Vec<bool> = files(&harness).iter().map(|file| file.opens).collect();
    assert_eq!(opens, [true, true, false, true]);
    // The large one was not read.
    assert_eq!(gateway.calls(READ_DATA_URL), 1);
}

#[test]
fn files_are_asked_about_only_in_the_chat_that_is_open() {
    let gateway = FakeGateway::start(with_files(said(TEXT)));
    let harness = online(&gateway);
    harness.core.wait_loaded(CHAT, PATIENCE).unwrap();
    wait_for_listing(&gateway);
    let asked: Vec<String> = gateway
        .arrived()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert!(!asked.iter().any(|name| name == STAT), "{asked:?}");

    open(&harness, CHAT);
    wait_shown(&harness, &PARTS);
    let asked = gateway.called(STAT);
    assert_eq!(asked["profile"], "alpha");
}

#[test]
fn a_picture_that_did_not_come_can_be_tried_again() {
    let mut state = with_files(said("MEDIA:/work/a chart.png"));
    state.refusals.insert(READ_DATA_URL.into(), "busy".into());
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);
    wait_shown(&harness, &["?a chart.png: It did not load"]);

    gateway.state.lock().unwrap().refusals.clear();
    let item = last(&harness).id;
    let show = |file_id: String| {
        let core = &harness.core;
        core.show_picture(CHAT.into(), item.clone(), file_id)
    };
    show(unloaded(&harness)).unwrap();
    wait_shown(&harness, &["[a chart.png 2x1]"]);

    // Only for what the item shows as not there.
    let there = files(&harness)[0].id.clone();
    assert!(matches!(show(there), Err(OrtziError::NotFound { .. })));
}

#[test]
fn a_file_is_got_whole_with_the_bot_whose_it_is() {
    let text = "MEDIA:/work/a chart.png\nMEDIA:~/big file.bin";
    let content: Vec<u8> = (0..3 * MEGABYTE).map(|n| (n % 251) as u8).collect();
    let mut state = with_files(said(text));
    put(&mut state, "~/big file.bin", &content);
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);
    wait_shown(&harness, &["[a chart.png 2x1]", "(big file.bin 3145728)"]);
    let folder = Folder::new();
    let files = files(&harness);

    get(&harness, &files[1], folder.at("big")).unwrap();
    assert!(std::fs::read(folder.at("big")).unwrap() == content);
    let asked = gateway.called(DOWNLOAD);
    assert_eq!(asked["profile"], "alpha");
    assert_eq!(asked["path"], "~/big file.bin");

    // A picture too, and never over something.
    get(&harness, &files[0], folder.at("picture")).unwrap();
    assert_eq!(std::fs::read(folder.at("picture")).unwrap(), png(1, 40));
    get(&harness, &files[0], folder.at("big")).unwrap_err();
    assert!(std::fs::read(folder.at("big")).unwrap() == content);

    // Only a file that the item names.
    let unnamed = FileRef {
        id: "/work/numbers.csv".into(),
        ..files[0].clone()
    };
    let refused = get(&harness, &unnamed, folder.at("other"));
    assert!(matches!(refused, Err(OrtziError::NotFound { .. })));
}

#[test]
fn a_download_that_breaks_off_or_is_stopped_leaves_nothing() {
    let mut state = said("MEDIA:/work/big.bin");
    put(&mut state, "/work/big.bin", &vec![7; 2 * MEGABYTE]);
    state.sending = Sending::BreaksOff;
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);
    wait_shown(&harness, &["(big.bin 2097152)"]);
    let folder = Folder::new();
    let file = files(&harness).remove(0);

    assert_eq!(reason(get(&harness, &file, folder.at("a"))), NOT_LOADED);
    assert!(folder.is_empty());

    gateway.state.lock().unwrap().sending = Sending::Stalls;
    let core = harness.core.clone();
    let (item, id, path) = (last(&harness).id, file.id.clone(), folder.at("b"));
    let getting = thread::spawn(move || core.get_file(CHAT.into(), item, id, path));
    wait_for("some of it", || {
        std::fs::metadata(folder.at("b")).is_ok_and(|file| file.len() > 0)
    });
    harness.core.stop_file(file.id.clone());
    assert_eq!(reason(getting.join().unwrap()), "Stopped");
    assert!(folder.is_empty());
    wait_for("the end of the download", || {
        gateway.state.lock().unwrap().hung_up == 1
    });

    // It is still there, and can be tried again.
    gateway.state.lock().unwrap().sending = Sending::Whole;
    get(&harness, &file, folder.at("c")).unwrap();
}

#[test]
fn a_file_asked_twice_to_play_at_once_has_one_address() {
    let mut state = said("MEDIA:/work/run.mp4");
    put(&mut state, "/work/run.mp4", &vec![7; MEGABYTE]);
    state.holding.push(DOWNLOAD.into());
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);
    wait_shown(&harness, &["(run.mp4 1048576)"]);
    let folder = Folder::new();
    let played = Arc::new(Played::new(folder.0.clone()));
    let of = FileOf {
        conversation_id: CHAT.into(),
        item_id: last(&harness).id,
        file_id: files(&harness).remove(0).id,
    };

    let ask = || {
        let (core, played, of) = (harness.core.clone(), played.clone(), of.clone());
        thread::spawn(move || played.get(&core, &of))
    };
    let first = ask();
    wait_for("the first download", || gateway.calls(DOWNLOAD) == 1);
    let second = ask();
    thread::sleep(Duration::from_millis(100));
    gateway.release();
    let (first, second) = (
        first.join().unwrap().unwrap(),
        second.join().unwrap().unwrap(),
    );

    assert_eq!(first, second);
    let (path, _) = played.file(&first).expect("the first address answers");
    assert_eq!(std::fs::read(path).unwrap().len(), MEGABYTE);
}

#[test]
fn a_file_that_is_gone_when_he_wants_it_says_so() {
    let gateway = FakeGateway::start(with_files(said("MEDIA:/work/numbers.csv")));
    let harness = opened(&gateway, CHAT);
    wait_shown(&harness, &["(numbers.csv 5)"]);
    let file = files(&harness).remove(0);
    let folder = Folder::new();

    gateway.state.lock().unwrap().files.clear();
    assert_eq!(reason(get(&harness, &file, folder.at("a"))), GONE);
    assert!(folder.is_empty());
    wait_shown(&harness, &["(numbers.csv: No longer on the gateway)"]);
    gateway.arrived();
    assert_eq!(reason(get(&harness, &file, folder.at("a"))), GONE);
    assert_eq!(gateway.calls(DOWNLOAD), 0);
}

#[test]
fn his_own_files_are_got_and_gone_the_same_way() {
    let text = "@file:/cache/notes.txt\n@file:/cache/old.txt\n\nRead them.";
    let mut state = state("slow");
    put(&mut state, "/cache/notes.txt", b"One line.");
    let rows = json!([row(1, "user", text)]);
    state.rows.insert(CHAT.to_string(), rows);
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);
    let his = || match last(&harness).body {
        ItemBody::User { files, .. } => files,
        other => panic!("not his: {other:?}"),
    };

    wait_for("what the gateway says of them", || {
        his()[0].size_bytes == Some(9) && his()[1].gone.as_deref() == Some(GONE)
    });
    let folder = Folder::new();
    get(&harness, &his()[0], folder.at("a")).unwrap();
    assert_eq!(std::fs::read(folder.at("a")).unwrap(), b"One line.");
}

#[test]
fn nothing_is_asked_of_a_web_address_before_he_wants_the_picture() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let visits = Arc::new(AtomicU32::new(0));
    let counted = visits.clone();
    thread::spawn(move || {
        for stream in server.incoming() {
            counted.fetch_add(1, Ordering::SeqCst);
            let _ = stream.unwrap().read(&mut [0; 512]);
        }
    });
    let text = format!("![Up](https://localhost:{port}/up.png) ![](https://v3.fal.media/a.png)");
    let mut state = said(&text);
    let made = data_url("image/png", &png(1, 40));
    state
        .files
        .insert("https://v3.fal.media/a.png".into(), made);
    let gateway = FakeGateway::start(state);
    let harness = opened(&gateway, CHAT);

    // The one of a maker comes by itself, through the gateway.
    wait_for("the picture of the maker", || {
        shown(&harness).last().unwrap() == "[a.png 2x1]"
    });
    assert_eq!(gateway.called(PROXY)["url"], "https://v3.fal.media/a.png");
    wait_for_listing(&gateway);
    harness.core.open_conversation(CHAT.into()).unwrap();
    wait_for_listing(&gateway);
    assert!(shown(&harness).contains(&"?Picture from localhost".to_string()));
    assert_eq!(visits.load(Ordering::SeqCst), 0);

    let item = last(&harness).id;
    let id = unloaded(&harness);
    harness.core.show_picture(CHAT.into(), item, id).unwrap();
    // It speaks no TLS, so the picture does not come, and that can be tried again.
    wait_for("the failure", || {
        shown(&harness).contains(&format!("?Picture from localhost: {NOT_LOADED}"))
    });
    assert!(visits.load(Ordering::SeqCst) >= 1);
}

#[test]
fn the_content_of_many_pictures_is_not_all_held_and_comes_again_when_asked_for() {
    const COUNT: u8 = 12;
    const LENGTH: usize = 4096;
    let lines = (0..COUNT).map(|number| format!("MEDIA:/work/{number}.png"));
    let mut state = said(&lines.collect::<Vec<_>>().join("\n"));
    for number in 0..COUNT {
        let path = format!("/work/{number}.png");
        put(&mut state, &path, &png(number, LENGTH));
    }
    let gateway = FakeGateway::start(state);
    let harness = online(&gateway);
    harness.core.hold_at_most(8 * LENGTH);
    open(&harness, CHAT);
    let there = || files(&harness).iter().filter(|f| f.image.is_some()).count();
    wait_for("the pictures", || there() == usize::from(COUNT));
    gateway.arrived();

    // The newest came first, so they went first.
    let files = files(&harness);
    let image = |at: usize| files[at].image.clone().unwrap();
    harness.core.picture(image(0).id).unwrap();
    assert_eq!(gateway.calls(READ_DATA_URL), 0);
    let newest = harness.core.picture(image(11).id).unwrap();
    assert!(newest.bytes == png(11, LENGTH));
    assert_eq!(gateway.calls(READ_DATA_URL), 1);
    assert_eq!(there(), usize::from(COUNT), "every place keeps its size");

    // One that is gone by then is not found, and its place says so.
    gateway.state.lock().unwrap().files.clear();
    harness.core.picture(image(10).id).unwrap_err();
    wait_for("the state of the file", || {
        self::files(&harness)[10].gone.as_deref() == Some(GONE)
    });
}

#[test]
fn what_shows_a_message_in_a_line_names_its_files() {
    let mut state = with_files(said("See MEDIA:/work/a chart.png"));
    // What the gateway lists is cut where it comes out.
    state.profiles[0]["canonical_session"]["preview"] = json!("Look at MEDIA:/work/a cha");
    state.holding.push("session.transcript".into());
    let gateway = FakeGateway::start(state);
    let harness = connect(&gateway);
    let reads = |line: &str| {
        let bots = harness.roster().bots;
        bots.iter().any(|bot| bot.chat.preview == line)
    };

    wait_for("the line that is listed", || reads("Look at a cha"));
    gateway.release();
    wait_for("the line of the chat", || reads("See a chart.png"));
}
