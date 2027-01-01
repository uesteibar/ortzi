//! The TypeScript types in `core/bindings/ts/` are generated from the Rust types and checked in.
//! This test fails when they are stale. `just bindings` rewrites them.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use ortzi_core::*;
use ts_rs::{Config, TS};

const WRITE: &str = "ORTZI_WRITE_BINDINGS";

/// Everything a shell sends or receives, with what these types are made of.
fn generate(dir: &Path) {
    let config = Config::new()
        .with_large_int("number")
        .with_out_dir(dir.to_path_buf());
    bridge::Call::export_all(&config).unwrap();
    Push::export_all(&config).unwrap();
    SearchResults::export_all(&config).unwrap();
    TextRange::export_all(&config).unwrap();
    Places::export_all(&config).unwrap();
    PlaceRef::export_all(&config).unwrap();
    Draft::export_all(&config).unwrap();
    ModelList::export_all(&config).unwrap();
    SlashList::export_all(&config).unwrap();
    ModelPrefs::export_all(&config).unwrap();
    ApprovalDecision::export_all(&config).unwrap();
    OrtziError::export_all(&config).unwrap();
    TakenBack::export_all(&config).unwrap();
    Fitting::export_all(&config).unwrap();
    PushStatus::export_all(&config).unwrap();
    PushSettingsView::export_all(&config).unwrap();
}

fn read(dir: &Path) -> BTreeMap<String, String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return BTreeMap::new();
    };
    entries
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, fs::read_to_string(entry.path()).unwrap())
        })
        .collect()
}

#[test]
fn the_checked_in_typescript_types_are_up_to_date() {
    let checked_in = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bindings/ts");
    if std::env::var_os(WRITE).is_some() {
        let _ = fs::remove_dir_all(&checked_in);
        generate(&checked_in);
        return;
    }
    let fresh = std::env::temp_dir().join(format!("ortzi-bindings-{}", std::process::id()));
    generate(&fresh);
    let expected = read(&fresh);
    fs::remove_dir_all(&fresh).unwrap();

    let actual = read(&checked_in);

    let stale: Vec<&String> = expected
        .keys()
        .chain(actual.keys())
        .filter(|name| expected.get(*name) != actual.get(*name))
        .collect();
    assert!(
        stale.is_empty(),
        "stale TypeScript types, run `just bindings`: {stale:?}"
    );
}
