//! The recorded traffic in `fixtures/`, for tests.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use super::wire::Event;

pub(crate) const VERSIONS: [&str; 2] = ["1.0.5", "1.1.2"];

pub(crate) enum Line {
    /// A call of viewer and id `id`.
    Sent {
        id: String,
        method: String,
    },
    Response {
        id: String,
        result: Value,
    },
    Event(Event),
    Rest {
        path: String,
        response: Value,
    },
}

fn directory(version: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures")
        .join(version)
}

/// The lines of one scenario, such as `c-steer`.
pub(crate) fn scenario(version: &str, name: &str) -> Vec<Line> {
    let path = directory(version).join(format!("{name}.jsonl"));
    let text = fs::read_to_string(&path).expect("a recorded scenario");
    text.lines().filter_map(line).collect()
}

pub(crate) fn scenarios(version: &str) -> Vec<Vec<Line>> {
    let mut names: Vec<String> = fs::read_dir(directory(version))
        .expect("recorded scenarios")
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".jsonl").map(str::to_string)
        })
        .collect();
    names.sort();
    names.iter().map(|name| scenario(version, name)).collect()
}

fn line(text: &str) -> Option<Line> {
    let mut value: Value = serde_json::from_str(text).expect("a recorded line");
    if let Some(path) = value["path"].as_str() {
        return Some(Line::Rest {
            path: path.to_string(),
            response: value["response"].take(),
        });
    }
    let id = format!("{}:{}", value["viewer"], value["frame"]["id"]);
    let sent = value["dir"] == "send";
    let frame = &mut value["frame"];
    if sent {
        return Some(Line::Sent {
            id,
            method: frame["method"].as_str()?.to_string(),
        });
    }
    if frame["method"] == "event" {
        return serde_json::from_value(frame["params"].take())
            .ok()
            .map(Line::Event);
    }
    (!frame["result"].is_null()).then(|| Line::Response {
        id,
        result: frame["result"].take(),
    })
}
