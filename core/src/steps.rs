//! What a turn does, step by step. A step is one call of a tool, in plain words. The status line
//! says the one that runs, and a quiet line keeps them all once the turn is over.

use serde_json::Value;

use crate::view::{Item, ItemBody, StatusLine, Step};

pub(crate) const WORKING: &str = "Working";
pub(crate) const WRITING: &str = "Writing the reply";
const COMPRESSING: &str = "Compressing the chat";
/// How long the line goes on saying a step that is over, when no other one begins.
pub(crate) const STAYS_MS: i64 = 3_000;

/// The most characters of the one line of a step, and of its whole text. A command can have 64 KB
/// and a turn hundreds of steps, and an opened chat holds them all.
const LINE: usize = 200;
const WHOLE: usize = 2_000;
const CUT: char = '…';

/// The calls that the chat shows in a way of their own: the subagents that the bot starts, its
/// questions to him and its messages to other bots.
const SHOWN_ELSEWHERE: [&str; 3] = ["delegate_task", "clarify", "message_agent"];
const TERMINAL: &str = "terminal";
/// The tool that calls other ones, which the gateway keeps out of the list of the model.
const BRIDGE: &str = "tool_call";
/// What a tool of an MCP server has before the name of the server.
const MCP: &str = "mcp__";
/// What stands before each path in the text of a patch of several files.
const PATCHED: [&str; 3] = ["*** Update File: ", "*** Add File: ", "*** Delete File: "];

/// What one call does.
#[derive(Debug, Clone, PartialEq)]
struct Words {
    command: bool,
    /// Without its object, such as "Reading a file".
    kind: String,
    now: String,
    done: String,
    whole: String,
}

/// The words for a call. `None`: it is no step.
fn words(tool: &str, args: &Value) -> Option<Words> {
    if SHOWN_ELSEWHERE.contains(&tool) {
        return None;
    }
    if tool == BRIDGE {
        return bridged(args);
    }
    let named = |key: &str| {
        let value = args[key].as_str().map(str::trim);
        value.filter(|value| !value.is_empty())
    };
    if tool == TERMINAL
        && let Some(command) = named("command")
    {
        let line = first_line(command);
        return Some(Words {
            command: true,
            kind: "Running a command".to_string(),
            now: line.clone(),
            done: line,
            whole: command.to_string(),
        });
    }
    // The verb of what runs and of what ran, then its object in general, in this call, and whole.
    let act = |now: &str, done: &str, any: &str, what: Option<String>, whole: Option<String>| {
        let kind = format!("{now} {any}");
        let what = what.unwrap_or_else(|| any.to_string());
        Some(Words {
            command: false,
            kind,
            now: format!("{now} {what}"),
            done: format!("{done} {what}"),
            whole: whole.unwrap_or_else(|| tool.to_string()),
        })
    };
    let whole = |key: &str| named(key).map(str::to_string);
    let file = || named("path").map(file_name);
    let of_all = |values: &[&str], short: fn(&str) -> String| {
        let first = short(values.first()?);
        Some(match values.len() {
            1 => first,
            count => format!("{first} and {} more", count - 1),
        })
    };
    let listed = |key: &str| -> Vec<&str> {
        let values = args[key].as_array().into_iter().flatten();
        values.filter_map(Value::as_str).collect()
    };
    let all = |values: &[&str]| (!values.is_empty()).then(|| values.join("\n"));
    let quoted = |key: &str| named(key).map(|query| format!("for “{}”", one_line(query)));
    let skill = || named("name").map(|name| format!("the skill {}", one_line(name)));
    match tool {
        TERMINAL => act("Running", "Ran", "a command", None, None),
        "execute_code" => act("Running", "Ran", "code", None, whole("code")),
        "read_file" => act("Reading", "Read", "a file", file(), whole("path")),
        "write_file" => act("Writing", "Wrote", "a file", file(), whole("path")),
        "patch" => {
            let mut files: Vec<&str> = named("path").into_iter().collect();
            if files.is_empty() {
                let lines = named("patch").unwrap_or_default().lines();
                files = lines
                    .filter_map(|line| PATCHED.iter().find_map(|mark| line.strip_prefix(mark)))
                    .map(str::trim)
                    .collect();
            }
            let what = of_all(&files, file_name);
            act("Editing", "Edited", "a file", what, all(&files))
        }
        "search_files" => {
            let what = quoted("pattern");
            act("Searching", "Searched", "files", what, whole("pattern"))
        }
        "session_search" => {
            let what = quoted("query").map(|query| format!("past chats {query}"));
            act("Searching", "Searched", "past chats", what, whole("query"))
        }
        "web_search" => {
            let what = quoted("query").map(|query| format!("the web {query}"));
            act("Searching", "Searched", "the web", what, whole("query"))
        }
        "web_extract" => {
            let pages = listed("urls");
            let what = of_all(&pages, site);
            act("Reading", "Read", "a web page", what, all(&pages))
        }
        "browser_navigate" => {
            let what = named("url").map(site);
            act("Opening", "Opened", "a web page", what, whole("url"))
        }
        // What it types there can be a password.
        _ if tool.starts_with("browser_") => act("Using", "Used", "the browser", None, None),
        "computer_use" => act("Using", "Used", "the computer", None, None),
        "process_manage" | "process" => {
            let action = named("action").unwrap_or_default();
            let whole = format!("{action} {}", named("session_id").unwrap_or_default());
            let whole = Some(whole.trim().to_string()).filter(|whole| !whole.is_empty());
            let (now, done) = match action {
                "list" => {
                    return act(
                        "Checking",
                        "Checked",
                        "its background processes",
                        None,
                        whole,
                    );
                }
                "poll" | "log" => ("Checking", "Checked"),
                "wait" => ("Waiting for", "Waited for"),
                "kill" => ("Stopping", "Stopped"),
                _ => ("Using", "Used"),
            };
            act(now, done, "a background process", None, whole)
        }
        "skill_view" => act("Reading", "Read", "a skill", skill(), whole("name")),
        "skill_manage" => act("Editing", "Edited", "a skill", skill(), whole("name")),
        "skills_list" => act(
            "Looking through",
            "Looked through",
            "its skills",
            None,
            None,
        ),
        "vision_analyze" | "video_analyze" => {
            let any = if tool == "vision_analyze" {
                "a picture"
            } else {
                "a video"
            };
            act("Looking at", "Looked at", any, None, whole("question"))
        }
        "image_generate" => act("Making", "Made", "a picture", None, whole("prompt")),
        "video_generate" => act("Making", "Made", "a video", None, whole("prompt")),
        "text_to_speech" => act("Making", "Made", "a voice note", None, None),
        "memory" => act("Updating", "Updated", "its memory", None, None),
        "todo_list" | "todo" => act("Updating", "Updated", "its plan", None, None),
        "cronjob_manage" => {
            let action = whole("action");
            act("Working on", "Worked on", "its schedule", None, action)
        }
        "tool_search" => {
            let queries = listed("queries");
            act("Looking for", "Looked for", "a tool", None, all(&queries))
        }
        "tool_describe" => {
            let names = listed("names");
            act("Reading about", "Read about", "a tool", None, all(&names))
        }
        _ => {
            let name = tool.strip_prefix(MCP).unwrap_or(tool).replace('_', " ");
            let name = one_line(&name);
            let name = Some(name).filter(|name| !name.is_empty());
            act("Using", "Used", "a tool", name, None)
        }
    }
}

/// The words for what is called through the bridge.
fn bridged(args: &Value) -> Option<Words> {
    let calls = args["calls"].as_array();
    let one = calls.and_then(|calls| calls.first()).unwrap_or(args);
    let mut words = words(one["name"].as_str().unwrap_or_default(), &one["arguments"])?;
    let more = calls.map_or(0, Vec::len).saturating_sub(1);
    if more > 0 {
        words.command = false;
        words.now = format!("{} and {more} more", words.now);
        words.done = format!("{} and {more} more", words.done);
    }
    Some(words)
}

/// A command as one line: its first one, without the way to the folder that it runs in.
fn first_line(command: &str) -> String {
    let after_cd = command.split_once("&&").filter(|(before, after)| {
        let plain = !before.contains(['\n', ';', '|', '&']);
        before.starts_with("cd ") && plain && !after.trim().is_empty()
    });
    let command = after_cd.map_or(command, |(_, after)| after).trim_start();
    let line = command.lines().next().unwrap_or_default();
    // It may go on below.
    one_line(line.trim_end().trim_end_matches('\\'))
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn file_name(path: &str) -> String {
    let parts = path.trim_end_matches('/').rsplit('/');
    one_line(parts.into_iter().next().unwrap_or(path))
}

/// The site of a web page.
fn site(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    one_line(host.strip_prefix("www.").unwrap_or(host))
}

/// The start of a text that is too long, ending in "…".
fn cut(text: &str, most: usize) -> (String, bool) {
    match text.char_indices().nth(most) {
        None => (text.to_string(), false),
        Some((at, _)) => (format!("{}{CUT}", text[..at].trim_end()), true),
    }
}

/// A step, with what its line says once it is over.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Work {
    /// As it shows now.
    pub step: Step,
    kind: String,
    now: String,
    done: String,
}

impl Work {
    /// The step that a call is. It runs, and nothing says since when.
    pub fn of(tool: &str, args: Option<&Value>, id: Option<&str>) -> Option<Work> {
        let id = id.filter(|id| !id.is_empty())?;
        let words = words(tool, args.unwrap_or(&Value::Null))?;
        let (now, _) = cut(&words.now, LINE);
        let (done, _) = cut(&words.done, LINE);
        let (text, text_cut) = cut(&words.whole, WHOLE);
        Some(Work {
            step: Step {
                id: id.to_string(),
                command: words.command,
                line: now.clone(),
                text: (text != now).then_some(text),
                text_cut,
                started_ms: None,
                ended_ms: None,
                failed: false,
            },
            kind: words.kind,
            now,
            done,
        })
    }

    pub fn id(&self) -> &str {
        &self.step.id
    }

    pub fn runs(&self) -> bool {
        self.step.ended_ms.is_none()
    }

    /// It is over. `took_ms`: how long it took, when the gateway said it.
    pub fn end(&mut self, now_ms: i64, took_ms: Option<i64>, failed: bool) {
        let told = took_ms.map(|took| now_ms - took);
        self.step.started_ms = told.or(self.step.started_ms);
        self.step.ended_ms = Some(now_ms);
        self.step.line.clone_from(&self.done);
        self.step.failed = failed;
    }

    /// Takes what is told anew of the same call: only its end is news.
    pub fn hear(&mut self, told: &Work) {
        if let (true, Some(ended_ms)) = (self.runs(), told.step.ended_ms) {
            let took_ms = told.step.started_ms.map(|started| ended_ms - started);
            self.end(ended_ms, took_ms, told.step.failed);
        }
    }
}

/// The steps that the rows hold, with what was seen of the same calls as they happened: only that
/// tells how long they took, and which failed.
pub(crate) fn as_seen(mut stored: Vec<Work>, seen: &[Work]) -> Vec<Work> {
    for work in &mut stored {
        if let Some(seen) = seen.iter().find(|seen| seen.id() == work.id()) {
            let mut seen = seen.clone();
            seen.hear(work);
            *work = seen;
        }
    }
    stored
}

/// Adds the steps that are not among `steps` yet.
pub(crate) fn join(steps: &mut Vec<Work>, more: impl IntoIterator<Item = Work>) {
    for work in more {
        if steps.iter().all(|held| held.id() != work.id()) {
            steps.push(work);
        }
    }
}

/// What the status line is made of.
#[derive(Debug, Clone)]
pub(crate) struct Doing {
    pub started_at_ms: i64,
    /// What it says while no step runs.
    says: String,
    pub steps: Vec<Work>,
    /// The step that ended last, while the line still says it: between two steps nothing jumps.
    stays: Option<String>,
    /// The gateway said that it compacts the context, and not yet that it is done.
    pub compacting: bool,
    /// The turn that runs is his command that compresses the chat, of which no status tells.
    pub compresses: bool,
}

/// What the status line says: closed, whether that is a command, and open.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Said {
    pub text: String,
    pub command: bool,
    pub open_text: String,
}

impl Doing {
    pub fn since(now_ms: i64) -> Self {
        Self {
            started_at_ms: now_ms,
            says: String::new(),
            steps: Vec::new(),
            stays: None,
            compacting: false,
            compresses: false,
        }
    }

    /// That it works is no news over a step that stays. Anything else is.
    pub fn say(&mut self, text: &str) {
        self.says = text.to_string();
        if text != WORKING {
            self.stays = None;
        }
    }

    /// A step is over. The line goes on saying it, until [`Doing::rest`].
    pub fn ended(&mut self, step_id: &str) {
        self.stays = Some(step_id.to_string());
    }

    /// The line has said a step that is over for long enough.
    pub fn rest(&mut self, step_id: &str) {
        self.stays = self.stays.take().filter(|stays| stays != step_id);
    }

    /// While the chat compresses, nothing else that the turn does is said.
    pub fn said(&self) -> Said {
        if self.compacting || self.compresses {
            return Said {
                text: COMPRESSING.to_string(),
                command: false,
                open_text: COMPRESSING.to_string(),
            };
        }
        let mut running = self.steps.iter().filter(|work| work.runs());
        if let Some(first) = running.next() {
            return match running.count() {
                0 => Said {
                    text: first.now.clone(),
                    command: first.step.command,
                    open_text: first.kind.clone(),
                },
                more => Said {
                    text: format!("{} and {more} more", first.now),
                    command: false,
                    open_text: format!("{} steps at once", more + 1),
                },
            };
        }
        let stays = self.stays.as_deref();
        match self.steps.iter().find(|work| Some(work.id()) == stays) {
            Some(last) => Said {
                text: last.now.clone(),
                command: last.step.command,
                open_text: WORKING.to_string(),
            },
            None => Said {
                text: self.says.clone(),
                command: false,
                open_text: self.says.clone(),
            },
        }
    }

    pub fn line(&self) -> StatusLine {
        let said = self.said();
        StatusLine {
            text: said.text,
            command: said.command,
            open_text: said.open_text,
            started_at_ms: self.started_at_ms,
            steps: self.steps.iter().map(|work| work.step.clone()).collect(),
        }
    }
}

/// The work of a turn that is over.
pub(crate) struct Worked {
    pub steps: Vec<Work>,
    /// From its first message to its last word or step.
    pub took_ms: Option<i64>,
    /// All of its steps are here.
    pub whole: bool,
    /// The bot said something after the last step.
    pub replied: bool,
}

impl Worked {
    /// Puts the line of the turn, whose items are those from `from` on, among them: over its last
    /// message when that came after the last step, else at its end.
    /// Returns its id.
    pub fn put(self, items: &mut Vec<Item>, from: usize) -> Option<String> {
        let last = self.steps.last()?;
        let of_turn = &items[from..];
        let reply = of_turn
            .iter()
            .rposition(|item| matches!(item.body, ItemBody::Reply { .. }))
            .filter(|_| self.replied);
        // A command that the gateway answered by itself came after the turn. The line of a
        // failure stands where the reply would be, after what the turn did.
        let end = of_turn
            .iter()
            .rposition(|item| !matches!(item.body, ItemBody::Ran { .. } | ItemBody::Failed { .. }))
            .map_or(0, |last| last + 1);
        let time_ms = match reply {
            Some(reply) => of_turn[reply].time_ms,
            None => {
                let before = end.checked_sub(1).map(|at| of_turn[at].time_ms);
                before.max(last.step.ended_ms).unwrap_or_default()
            }
        };
        let id = format!("w:{}", last.id());
        // A provider can give the calls of two turns one id.
        let again = format!("{id}:");
        let taken = items
            .iter()
            .filter(|item| item.id == id || item.id.starts_with(&again));
        let id = match taken.count() {
            0 => id,
            taken => format!("{again}{taken}"),
        };
        let item = Item {
            id,
            time_ms,
            body: ItemBody::Worked {
                line: self.line(),
                steps: self.steps.into_iter().map(|work| work.step).collect(),
            },
        };
        let id = item.id.clone();
        items.insert(from + reply.unwrap_or(end), item);
        Some(id)
    }

    fn line(&self) -> String {
        if !self.whole {
            return "Worked".to_string();
        }
        let took = self.took_ms.filter(|ms| *ms >= 1000);
        let took = took.map_or_else(String::new, |ms| format!(" for {}", elapsed(ms)));
        let count = self.steps.len();
        let steps = if count == 1 { "step" } else { "steps" };
        format!("Worked{took} · {count} {steps}")
    }
}

/// As the shells write the time of a turn that runs.
fn elapsed(ms: i64) -> String {
    let seconds = ms / 1000;
    match seconds / 60 {
        0 => format!("{seconds}s"),
        minutes => format!("{minutes}m {:02}s", seconds % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// What a call says while it runs, once it is over, and opened.
    fn said(tool: &str, args: &Value) -> Option<(String, String, String)> {
        let mut work = Work::of(tool, Some(args), Some("call"))?;
        let now = work.step.line.clone();
        work.end(0, None, false);
        let whole = work.step.text.unwrap_or_else(|| now.clone());
        Some((now, work.step.line, whole))
    }

    #[test]
    fn a_call_reads_in_plain_words_with_its_object() {
        let patch = "*** Begin Patch\n*** Update File: src/order.rs\n@@\n-a\n+b\n\
                     *** Add File: src/view.rs\n+c\n*** End Patch";
        let cases = [
            (
                "read_file",
                json!({"path": "docs/api/views.md", "offset": 4}),
                ("Reading views.md", "Read views.md", "docs/api/views.md"),
            ),
            (
                "write_file",
                json!({"path": "notes/plan.md", "content": "the secret plan"}),
                ("Writing plan.md", "Wrote plan.md", "notes/plan.md"),
            ),
            (
                "patch",
                json!({"path": "src/order.rs", "old_string": "a", "new_string": "b"}),
                ("Editing order.rs", "Edited order.rs", "src/order.rs"),
            ),
            (
                "patch",
                json!({ "patch": patch }),
                (
                    "Editing order.rs and 1 more",
                    "Edited order.rs and 1 more",
                    "src/order.rs\nsrc/view.rs",
                ),
            ),
            (
                "search_files",
                json!({"pattern": "saved_view", "path": "clients"}),
                (
                    "Searching for “saved_view”",
                    "Searched for “saved_view”",
                    "saved_view",
                ),
            ),
            (
                "session_search",
                json!({"query": "saved views"}),
                (
                    "Searching past chats for “saved views”",
                    "Searched past chats for “saved views”",
                    "saved views",
                ),
            ),
            (
                "web_search",
                json!({"query": "tide tables"}),
                (
                    "Searching the web for “tide tables”",
                    "Searched the web for “tide tables”",
                    "tide tables",
                ),
            ),
            (
                "web_extract",
                json!({"urls": ["https://www.example.com/a?b=c", "https://example.org/"]}),
                (
                    "Reading example.com and 1 more",
                    "Read example.com and 1 more",
                    "https://www.example.com/a?b=c\nhttps://example.org/",
                ),
            ),
            (
                "browser_navigate",
                json!({"url": "https://example.com:8080/start"}),
                (
                    "Opening example.com",
                    "Opened example.com",
                    "https://example.com:8080/start",
                ),
            ),
            (
                "skill_view",
                json!({"name": "code-review"}),
                (
                    "Reading the skill code-review",
                    "Read the skill code-review",
                    "code-review",
                ),
            ),
            (
                "execute_code",
                json!({"code": "print(1)\nprint(2)"}),
                ("Running code", "Ran code", "print(1)\nprint(2)"),
            ),
            (
                "process_manage",
                json!({"action": "wait", "session_id": "proc_1"}),
                (
                    "Waiting for a background process",
                    "Waited for a background process",
                    "wait proc_1",
                ),
            ),
            // The tool that is called is the one behind the bridge.
            (
                "tool_call",
                json!({"calls": [{"name": "web_search", "arguments": {"query": "tides"}}]}),
                (
                    "Searching the web for “tides”",
                    "Searched the web for “tides”",
                    "tides",
                ),
            ),
            // Without an object, the kind of it.
            (
                "read_file",
                json!({}),
                ("Reading a file", "Read a file", "read_file"),
            ),
            // What he types can be a password.
            (
                "browser_type",
                json!({"ref": "@e3", "text": "hunter2"}),
                ("Using the browser", "Used the browser", "browser_type"),
            ),
            // Nothing is known of these but the name.
            (
                "mcp__calendar__list_events",
                json!({"day": "today"}),
                (
                    "Using calendar list events",
                    "Used calendar list events",
                    "mcp__calendar__list_events",
                ),
            ),
            (
                "water_the_plants",
                json!(null),
                (
                    "Using water the plants",
                    "Used water the plants",
                    "water_the_plants",
                ),
            ),
        ];
        for (tool, args, (now, done, whole)) in cases {
            let expected = Some((now.to_string(), done.to_string(), whole.to_string()));
            assert_eq!(said(tool, &args), expected, "{tool} {args}");
        }
    }

    #[test]
    fn a_command_is_its_first_line_without_the_way_to_its_folder() {
        let cases = [
            ("git status --short", "git status --short"),
            ("cd services/board && cargo test", "cargo test"),
            ("  cd \"a b\" &&\n  cargo test\ngit log", "cargo test"),
            ("cargo test && cd docs && ls", "cargo test && cd docs && ls"),
            ("cd docs", "cd docs"),
            ("cd docs &&", "cd docs &&"),
            ("\n\npython3 - <<'EOF'\nprint(1)\nEOF", "python3 - <<'EOF'"),
        ];
        for (command, line) in cases {
            let work = Work::of(
                "terminal",
                Some(&json!({ "command": command })),
                Some("call"),
            )
            .expect("a step");
            assert!(work.step.command);
            assert_eq!(work.step.line, line);
            let whole = work.step.text.as_deref().unwrap_or(line);
            assert_eq!(whole, command.trim());
        }
    }

    #[test]
    fn what_the_chat_shows_already_is_no_step() {
        for tool in SHOWN_ELSEWHERE {
            assert_eq!(said(tool, &json!({"goal": "Go.", "target": "beta"})), None);
        }
    }

    #[test]
    fn a_long_command_is_cut_and_says_so() {
        let long = "é".repeat(WHOLE + 1);
        let args = json!({ "command": long });

        let step = Work::of("terminal", Some(&args), Some("call"))
            .expect("a step")
            .step;

        assert_eq!(step.line, format!("{}{CUT}", "é".repeat(LINE)));
        assert_eq!(step.text, Some(format!("{}{CUT}", "é".repeat(WHOLE))));
        assert!(step.text_cut);
    }
}
