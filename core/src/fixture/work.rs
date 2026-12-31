//! What the bots of the fixture do in their turns. A message `work` brings a turn with every kind
//! of step, and `work 60` one with so many.

use serde_json::{Value, json};

use crate::steps::Work;

const WORK: &str = "work";

const TERMINAL: &str = "terminal";
const READ: &str = "read_file";
const EDIT: &str = "patch";
const WRITE: &str = "write_file";
const SEARCH: &str = "search_files";
const PAGE: &str = "web_extract";

/// A command that is longer than its line, and has a second one.
const WIDE_COMMAND: &str = "cd services/board && cargo test --workspace --locked \
    --no-fail-fast -- views:: --test-threads 4 2>&1 | tee ../../target/views.log\n\
    grep -c \"test result: ok\" ../../target/views.log";

/// A command of many lines, as a bot writes when it has no tool for something.
const TALL_COMMAND: &str = r#"python3 - <<'EOF'
import json, pathlib

contract = json.loads(pathlib.Path("contract/gateway.json").read_text())
wanted = pathlib.Path("docs/wishlist.md").read_text().split()
known = {method["name"] for method in contract["methods"]}

for name in sorted(known):
    mark = "+" if name in wanted else " "
    print(f"{mark} {name}")

missing = [name for name in wanted if "." in name and name not in known]
print(f"{len(known)} methods, {len(missing)} of the wishlist are not among them")
for name in missing:
    print("?", name)
EOF"#;

/// The command that waits for his yes when the fixture starts, and the conversation that it is of.
pub(super) const PUSH: &str = "git push --force-with-lease origin mer-377";
pub(super) const PUSH_ID: &str = "s_mer377";

/// One step: the tool, what it is about, and when it is, counted from the start of its turn.
#[derive(Clone, Copy)]
pub(super) struct Played {
    tool: &'static str,
    about: &'static str,
    pub at_ms: i64,
    /// `None`: it still runs.
    pub took_ms: Option<i64>,
    pub failed: bool,
}

const fn played(tool: &'static str, about: &'static str, at_ms: i64, took_ms: i64) -> Played {
    Played {
        tool,
        about,
        at_ms,
        took_ms: Some(took_ms),
        failed: false,
    }
}

const fn fails(played: Played) -> Played {
    Played {
        failed: true,
        ..played
    }
}

const fn runs(tool: &'static str, about: &'static str, at_ms: i64) -> Played {
    Played {
        took_ms: None,
        ..played(tool, about, at_ms, 0)
    }
}

/// What a message `work` brings, what the bot says between two of the steps, and after them.
const SCRIPT: [Played; 8] = [
    played(TERMINAL, "git status --short", 400, 600),
    fails(played(
        TERMINAL,
        "cd services/board && cargo test views::order",
        1_300,
        1_500,
    )),
    played(EDIT, "services/board/src/views/order.rs", 4_400, 300),
    played(READ, "docs/api/views.md", 5_000, 1_400),
    played(READ, "services/board/src/views/routes.rs", 5_000, 1_800),
    played(SEARCH, "saved_view", 5_000, 2_200),
    played(TERMINAL, WIDE_COMMAND, 7_500, 2_400),
    played(PAGE, "https://example.com/api/views", 10_100, 300),
];
pub(super) const BETWEEN: (i64, &str) = (3_000, "The test fails: the route skips the first place.");
pub(super) const AFTER: &str = "**Fixed.** The reorder route skipped the first place. All 212 \
    tests pass, and the docs already say it right.";
/// How long one of many takes.
const MANY_MS: i64 = 40;

/// The steps that a message asks for.
pub(super) fn asked_for(text: &str) -> Option<Vec<Played>> {
    let count = text.strip_prefix(WORK)?;
    if count.is_empty() {
        return Some(SCRIPT.to_vec());
    }
    let count: i64 = count.trim().parse().ok()?;
    let one = |at: i64| Played {
        at_ms: at * MANY_MS,
        took_ms: Some(MANY_MS / 2),
        ..SCRIPT[at as usize % 3]
    };
    Some((0..count).map(one).collect())
}

/// A turn that runs when the fixture starts: conversation, seconds since it began, its steps.
pub(super) type Running = (&'static str, i64, &'static [Played]);

pub(super) const RUNNING: [Running; 5] = [
    // These two wait for him: their turns run, and no status line shows until he answers.
    (
        PUSH_ID,
        290,
        &[
            played(TERMINAL, "git fetch origin", 3_000, 4_000),
            played(TERMINAL, "git rebase origin/main", 9_000, 2_000),
            played(TERMINAL, "cargo test --workspace", 14_000, 36_000),
        ],
    ),
    (
        "c_juno",
        390,
        &[played(PAGE, "https://example.com/slots", 4_000, 2_000)],
    ),
    (
        "s_mer378",
        662,
        &[
            played(READ, "docs/api/contract.md", 4_000, 300),
            played(SEARCH, "saved_view", 4_000, 1_200),
            played(WRITE, "services/board/src/views/mod.rs", 62_000, 200),
            fails(played(
                TERMINAL,
                "cd services/board && cargo test views::",
                240_000,
                41_000,
            )),
            played(EDIT, "services/board/src/views/order.rs", 302_000, 200),
            played(EDIT, "services/board/src/issues/filters.rs", 422_000, 200),
            runs(
                TERMINAL,
                "cd services/board && cargo test --workspace --locked",
                542_000,
            ),
        ],
    ),
    (
        "c_sentinel",
        134,
        &[
            played(TERMINAL, "restic snapshots --latest 2", 3_000, 6_000),
            runs(READ, "backup/latest.json", 74_000),
            runs(READ, "backup/sources.txt", 74_000),
            runs(SEARCH, "*.heic", 74_000),
        ],
    ),
    (
        "s_ortzi_audit",
        220,
        &[
            played(READ, "contract/gateway.json", 2_000, 400),
            runs(TERMINAL, TALL_COMMAND, 100_000),
        ],
    ),
];

/// A turn that is over: its conversation, how long it took, and its steps.
pub(super) const WORKED: Running = (
    "s_harbor_bug",
    138,
    &[
        played(TERMINAL, "git status --short", 2_000, 1_000),
        played(
            TERMINAL,
            "git log --oneline -8 -- services/board/src/views",
            5_000,
            2_000,
        ),
        fails(played(
            TERMINAL,
            "cd services/board && cargo test -p board views::order",
            9_000,
            6_000,
        )),
        played(EDIT, "services/board/src/views/order.rs", 18_000, 1_000),
        played(
            TERMINAL,
            "cd services/board && cargo test -p board views::order",
            24_000,
            48_000,
        ),
        played(READ, "docs/api/views.md", 74_000, 4_000),
        played(READ, "services/board/src/views/routes.rs", 74_000, 4_000),
        played(SEARCH, "saved_view", 74_000, 4_000),
        played(TERMINAL, WIDE_COMMAND, 80_000, 55_000),
    ],
);

/// The step of a call that is about this. It runs, and nothing says since when.
fn work(id: &str, tool: &str, about: &str) -> Work {
    let (key, about) = match tool {
        TERMINAL => ("command", json!(about)),
        SEARCH => ("pattern", json!(about)),
        PAGE => ("urls", json!([about])),
        _ => ("path", json!(about)),
    };
    let args: Value = json!({ key: about });
    Work::of(tool, Some(&args), Some(id)).expect("a step of the fixture")
}

pub(super) fn push(id: &str) -> Work {
    work(id, TERMINAL, PUSH)
}

impl Played {
    /// Without a time.
    pub fn work(&self, id: &str) -> Work {
        work(id, self.tool, self.about)
    }
}

/// The steps of a turn that began at `began_ms`, each as far as it is.
pub(super) fn steps(conversation_id: &str, began_ms: i64, played: &[Played]) -> Vec<Work> {
    let steps = played.iter().enumerate().map(|(number, one)| {
        let mut work = one.work(&format!("{conversation_id}/{number}"));
        work.step.started_ms = Some(began_ms + one.at_ms);
        if let Some(took_ms) = one.took_ms {
            work.end(began_ms + one.at_ms + took_ms, Some(took_ms), one.failed);
        }
        work
    });
    steps.collect()
}
