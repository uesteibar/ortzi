//! Measures what a turn of 300 tool calls sends to a shell. Not part of the change.

use std::thread::sleep;
use std::time::Duration;

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use serde_json::{Value, json};

const ID: &str = "slow";
const STEPS: usize = 300;

fn size(patches: &[ortzi_core::ConversationPatch]) -> usize {
    let one = |p| serde_json::to_string(p).unwrap().len();
    patches.iter().map(one).sum()
}

fn call(at: usize, bytes: usize) -> (String, Value) {
    let command = format!("grep -rn \"step {at}\" {}", "a".repeat(bytes));
    (format!("call_{at}"), json!({ "command": command }))
}

fn measure(bytes: usize) {
    let gateway = FakeGateway::start(state(ID));
    let harness = mid_turn(&gateway, ID);
    let mut heaviest = 0;
    let mut last = 0;
    let before = size(&harness.patches(ID));
    let mut seen = harness.patches(ID).len();
    for at in 0..STEPS {
        let (id, args) = call(at, bytes);
        let mut payload =
            json!({"tool_id": id, "name": "terminal", "tool_call_id": id, "args": args});
        gateway.event(Some(ID), "tool.start", payload.clone());
        payload["is_error"] = json!(false);
        payload["result"] = json!("{}");
        payload["duration_s"] = json!(1.5);
        gateway.event(Some(ID), "tool.complete", payload);
        wait_for("the call", || harness.patches(ID).len() > seen);
        sleep(Duration::from_millis(3));
        let patches = harness.patches(ID);
        last = size(&patches[seen..]);
        heaviest = heaviest.max(last);
        seen = patches.len();
    }
    sleep(Duration::from_millis(100));
    let all = size(&harness.patches(ID)) - before;
    let open = serde_json::to_string(&harness.conversation(ID)).unwrap();
    println!(
        "live, commands of {bytes} bytes: {all} bytes in all, the heaviest call {heaviest}, the \
         last one {last}, the open chat {}",
        open.len()
    );

    let mut rows = vec![row(1, "user", "Go."), row(2, "assistant", "First.")];
    for at in 0..STEPS {
        let (id, args) = call(at, bytes);
        rows.push(
            json!({"role": "tool", "name": "terminal", "tool_call_id": id, "args": args,
            "timestamp": THEN - 9.0}),
        );
    }
    rows.push(row(900, "assistant", "Done."));
    let mut stored = state(ID);
    stored.rows.insert(ID.into(), json!(rows));
    let gateway = FakeGateway::start(stored);
    let harness = opened(&gateway, ID);
    let open = serde_json::to_string(&harness.conversation(ID)).unwrap();
    println!(
        "past, commands of {bytes} bytes: the opened chat {}",
        open.len()
    );
}

#[test]
fn a_turn_of_300_calls() {
    measure(150);
    measure(2_000);
    measure(60_000);
}
