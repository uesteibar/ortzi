//! Every intent of the seam on a rig, as the live proof of them. Each scenario works in a session
//! of its own.

use std::time::{Duration, Instant};

use ortzi_core::{
    ConnectionState, Conversation, Effort, ItemBody, Mark, ModelList, Request, SessionRow,
};
use serde_json::{Value, json};

use super::relay::Relay;
use super::shell::{PATIENCE, Shell, as_history, lines, over};
use crate::Rig;

/// Longer than the two seconds between the listings.
const PAST_A_LISTING: Duration = Duration::from_secs(5);
/// Long enough for the gateway to answer a change, and shorter than the command of the queue test.
const PAST_THE_GATEWAY: Duration = Duration::from_secs(2);
const PROJECT: &str = "Atlas";
const SECOND_MODEL: &str = "fake-model-two";
/// What `[[tool]]` of the fake model runs, after its seconds.
const THE_COMMAND: &str = "&& echo rig-tool-finished";

/// `part1 part2 …`, as the fake model streams it.
fn parts(from: u32, to: u32) -> String {
    let words: Vec<String> = (from..=to).map(|i| format!("part{i}")).collect();
    words.join(" ")
}

/// Offers a second model to the bot `alpha` of this throwaway rig, so that a change of model can
/// be seen. The rig's own profiles offer one.
pub fn offer_a_second_model(rig: &Rig) {
    add_to_alpha(rig, |base| {
        format!(
            "custom_providers:\n  - name: second\n    base_url: {base}\n    api_key: fake\n    \
             discover_models: false\n    models: [{SECOND_MODEL}]\n"
        )
    });
}

/// Puts `entry` into the config of the bot `alpha` of this throwaway rig, once. It is given the
/// fake model's address.
pub fn add_to_alpha(rig: &Rig, entry: impl Fn(&str) -> String) {
    let file = rig.home.join("profiles/alpha/config.yaml");
    let config = std::fs::read_to_string(&file).expect("the rig's config");
    let base = config
        .lines()
        .rev()
        .find_map(|line| line.trim().strip_prefix("base_url: "))
        .expect("the fake model's address");
    let entry = entry(base);
    if !config.starts_with(&entry) {
        std::fs::write(&file, entry + &config).expect("the rig's config is written");
    }
}

fn atlas(shell: &Shell) -> (Value, Vec<SessionRow>) {
    let alpha = shell.bot("alpha");
    let project = alpha.projects.iter().find(|p| p.name == PROJECT);
    let project = project.expect("the project");
    let place = json!({"botId": "alpha", "projectId": project.id});
    (place, project.sessions.clone())
}

fn listed(shell: &Shell, id: &str) -> bool {
    let mut projects = shell.roster().bots.iter().flat_map(|b| &b.projects);
    projects.any(|p| p.sessions.iter().any(|s| s.conversation_id == id))
}

fn needs(shell: &Shell, id: &str) -> bool {
    let rows = &shell.roster().needs_you;
    rows.iter().any(|row| row.conversation_id == id)
}

fn status<'a>(shell: &'a Shell, id: &str) -> Option<&'a str> {
    let status = shell.conversation(id).status.as_ref();
    status.map(|s| s.text.as_str())
}

/// The messages that wait, in their order.
fn queued<'a>(shell: &'a Shell, id: &str) -> Vec<&'a str> {
    let messages = shell.conversation(id).queue.messages.iter();
    messages.map(|m| m.text.as_str()).collect()
}

/// Whether the last item of a conversation says `text`, or begins with it.
fn ends_with(shell: &Shell, id: &str, text: &str) -> bool {
    shell.lines(id).last().is_some_and(|l| l.starts_with(text))
}

async fn command_runs(shell: &mut Shell, id: &str) {
    shell
        .until("the command runs", |s| {
            status(s, id).is_some_and(|text| text.ends_with(THE_COMMAND))
        })
        .await;
}

/// Waits for the end of the turns: the status goes and `last` begins the last item.
pub(super) async fn ends(shell: &mut Shell, id: &str, last: &str) {
    shell
        .until(last, |s| over(s.conversation(id)) && ends_with(s, id, last))
        .await;
}

/// The same, after a stop: the intent returns before the gateway has stopped, so a fresh read
/// is taken again until the turn is over there too.
async fn equals_a_fresh_read_once_stopped(shell: &mut Shell, rig: &Rig, id: &str) -> Conversation {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let fresh = rig.conversation(id);
        shell.listen(Duration::from_millis(500)).await;
        if as_history(shell.conversation(id)) == as_history(&fresh) {
            return fresh;
        }
        assert!(
            Instant::now() < deadline,
            "never the items of a fresh read: {:?} and {:?}",
            shell.lines(id),
            lines(&fresh)
        );
    }
}

/// The same items as a core that reads the conversation afresh, ids and all.
async fn equals_a_fresh_read(shell: &mut Shell, rig: &Rig, id: &str) -> Conversation {
    let fresh = rig.conversation(id);
    shell
        .until("the items of a fresh read", |s| {
            as_history(s.conversation(id)) == as_history(&fresh)
        })
        .await;
    fresh
}

/// The lines, with a steer read as any message of his: the gateway stores some steers so.
fn as_stored(lines: &[String]) -> Vec<String> {
    let lines = lines.iter();
    lines.map(|l| l.replacen("steer: ", "user: ", 1)).collect()
}

/// The same words in the same order as a core that reads the conversation afresh. Not the same
/// ids after a steer: only the device that sent it knows the id of its bubble.
async fn reads_like_a_fresh_read(shell: &mut Shell, rig: &Rig, id: &str) -> Conversation {
    let fresh = rig.conversation(id);
    let stored = as_stored(&lines(&fresh));
    shell
        .until("the lines of a fresh read", |s| {
            as_stored(&s.lines(id)) == stored
        })
        .await;
    fresh
}

/// A new session with one short turn that has ended.
pub(super) async fn a_session(shell: &mut Shell, place: &Value) -> String {
    let id = shell.new_session(place, "[[say Ready.]]").await;
    ends(shell, &id, "reply: Ready.").await;
    id
}

pub(super) async fn send(shell: &mut Shell, id: &str, text: &str) {
    shell.intent("send", id, json!({"text": text})).await;
}

async fn new_session(shell: &mut Shell, rig: &Rig) -> Value {
    let (place, _) = atlas(shell);
    let places = shell.ask("places", json!({"query": ""})).await;
    let draft = shell.ask("draft", json!({"place": place})).await;
    println!("places: {}", places.expect("places"));
    println!("draft: {}", draft.expect("a draft"));

    let text = "[[tool 3 | Hello.]]";
    let id = shell.new_session(&place, text).await;
    shell
        .until("the session is first in its project and works", |s| {
            let first = atlas(s).1.first().cloned();
            first.is_some_and(|row| row.conversation_id == id && row.mark == Mark::Working)
        })
        .await;
    assert_eq!(shell.lines(&id)[0], format!("user: {text}"));
    println!(
        "new session: first in {PROJECT} and working: {:?}",
        shell.lines(&id)
    );
    ends(shell, &id, "reply: rig: done.").await;
    assert_eq!(shell.lines(&id)[1], "reply: Hello.");
    equals_a_fresh_read(shell, rig, &id).await;
    place
}

/// The ids of what was said. The line of what the turn did comes only when it is over.
fn item_ids(conversation: &Conversation) -> Vec<String> {
    let items = conversation.items.iter();
    items
        .filter(|item| !matches!(item.body, ItemBody::Worked { .. }))
        .map(|item| item.id.clone())
        .collect()
}

async fn steer(one: &mut Shell, rig: &Rig, place: &Value) {
    let id = a_session(one, place).await;
    // The command would run for a minute. The bot must not wait for it.
    let work = "Work. [[tool 60 | Checking.]] [[stream 20 0.2]]";
    send(one, &id, work).await;
    command_runs(one, &id).await;
    let mut two = Shell::start(&rig.url, &rig.token).await;
    two.open(&id).await;
    two.until("the reply before the steer", |s| {
        ends_with(s, &id, "reply: Checking.")
    })
    .await;

    let steer = "Use the other file.";
    let sent = Instant::now();
    send(one, &id, steer).await;
    let said = [
        format!("user: {work}"),
        "reply: Checking.".into(),
        format!("steer: {steer}"),
    ];
    // What an intent changes is waited for: its pushes are not ordered against its answer.
    one.until("the steer below the reply", |s| {
        s.lines(&id)[2..] == said && s.conversation(&id).status.is_some()
    })
    .await;
    println!("steer, at once: {:?}", &one.lines(&id)[2..]);

    one.until("a new reply streams below the steer", |s| {
        ends_with(s, &id, "replying: part1")
    })
    .await;
    let took = sent.elapsed();
    assert!(took < Duration::from_secs(30), "read after {took:?}");
    println!("steer, read after {took:?}");
    assert_eq!(one.lines(&id)[2..5], said);
    assert!(one.conversation(&id).status.is_some(), "the status line");
    println!("steer, while it streams: {:?}", &one.lines(&id)[2..]);
    let ids = item_ids(one.conversation(&id));

    two.until("the other core sees the reply go on", |s| {
        s.lines(&id).last().is_some_and(|l| l.contains("part1"))
    })
    .await;
    let seen = two.lines(&id);
    println!("other core, while it streams: {:?}", &seen[2..]);
    assert_eq!(seen.len(), 5, "one reply, in its two messages: {seen:?}");
    assert_eq!(seen[3], "reply: Checking.", "{seen:?}");
    assert!(seen[4].starts_with("replying: part1"), "{seen:?}");

    ends(one, &id, &format!("reply: {}", parts(1, 20))).await;
    let fresh = reads_like_a_fresh_read(one, rig, &id).await;
    let answer = format!("reply: {}", parts(1, 20));
    let end = [said.as_slice(), &["worked: 1".into(), answer]].concat();
    assert_eq!(lines(&fresh)[2..], end);
    assert_eq!(one.lines(&id)[2..], end);
    assert_eq!(
        item_ids(one.conversation(&id)),
        ids,
        "the items keep their ids"
    );
    println!("steer, fresh read: {:?}", &lines(&fresh)[2..]);

    two.until("the split order on the other core", |s| {
        as_history(s.conversation(&id)) == as_history(&fresh)
    })
    .await;
    println!("other core, at the end: {:?}", &two.lines(&id)[2..]);
}

/// A steer while the bot writes: the reply ends there, and the bot answers the steer.
async fn steer_a_reply(shell: &mut Shell, rig: &Rig, place: &Value) {
    let id = a_session(shell, place).await;
    send(shell, &id, "[[stream 20 0.2]]").await;
    shell
        .until("the reply streams", |s| {
            ends_with(s, &id, "replying: part1")
        })
        .await;
    send(shell, &id, "Shorter.").await;
    shell
        .until("the steer", |s| {
            s.lines(&id).contains(&"steer: Shorter.".to_string())
        })
        .await;
    ends(shell, &id, "reply: rig: done.").await;
    let fresh = reads_like_a_fresh_read(shell, rig, &id).await;
    let end = shell.lines(&id)[2..].to_vec();
    assert_eq!(end.len(), 4, "{end:?}");
    assert!(end[1].starts_with("reply: part1"), "{end:?}");
    assert!(!end[1].contains("part20"), "the reply ended: {end:?}");
    assert_eq!(end[2..], ["steer: Shorter.", "reply: rig: done."]);
    assert_eq!(as_stored(&lines(&fresh))[2..], as_stored(&end));
    println!("steer a reply: {:?}", &shell.lines(&id)[2..]);
    println!("steer a reply, fresh: {:?}", &lines(&fresh)[2..]);
}

async fn queue(shell: &mut Shell, rig: &Rig, place: &Value) {
    let id = a_session(shell, place).await;
    send(shell, &id, "[[tool 5 | Checking.]] [[say First done.]]").await;
    command_runs(shell, &id).await;
    for text in ["[[say Second.]]", "[[say Dropped.]]"] {
        shell.intent("queue", &id, json!({"text": text})).await;
    }
    shell
        .until("both wait", |s| {
            s.conversation(&id).queue.messages.len() == 2
        })
        .await;
    let waiting = shell.conversation(&id).queue.messages.clone();
    let (kept, dropped) = (waiting[0].id.clone(), waiting[1].id.clone());
    let edit = json!({"messageId": kept, "text": "[[say Second, edited.]]"});
    shell.intent("editQueued", &id, edit).await;
    let remove = json!({"messageId": dropped});
    shell.intent("removeQueued", &id, remove).await;
    let left = ["[[say Second, edited.]]"];
    shell.until("the removal", |s| queued(s, &id) == left).await;
    // The gateway has answered both calls by now: the removed one does not come back.
    shell.listen(PAST_THE_GATEWAY).await;
    assert_eq!(queued(shell, &id), left);
    assert!(!shell.lines(&id).iter().any(|l| l.contains("Second")));
    println!(
        "queue: waits {:?}, items {:?}",
        queued(shell, &id),
        &shell.lines(&id)[2..]
    );

    ends(shell, &id, "reply: Second, edited.").await;
    assert!(shell.conversation(&id).queue.messages.is_empty());
    let fresh = equals_a_fresh_read(shell, rig, &id).await;
    let end = [
        "user: [[tool 5 | Checking.]] [[say First done.]]",
        "reply: Checking.",
        "worked: 1",
        "reply: First done.",
        "user: [[say Second, edited.]]",
        "reply: Second, edited.",
    ];
    assert_eq!(lines(&fresh)[2..], end);
    println!("queue, after the turns: {:?}", &lines(&fresh)[2..]);
}

async fn stop(shell: &mut Shell, rig: &Rig, place: &Value) {
    let id = a_session(shell, place).await;
    send(shell, &id, "[[stream 40 0.25]]").await;
    shell
        .until("the reply streams", |s| {
            ends_with(s, &id, "replying: part1")
        })
        .await;
    shell
        .intent("queue", &id, json!({"text": "[[say Later.]]"}))
        .await;
    shell.intent("stop", &id, json!({})).await;
    shell
        .until("the turn stops and the queue is held", |s| {
            let conversation = s.conversation(&id);
            conversation.status.is_none()
                && conversation.queue.held
                && ends_with(s, &id, "reply: part1")
        })
        .await;
    let conversation = shell.conversation(&id);
    println!(
        "stop: held {:?}, items {:?}",
        conversation.queue.messages.len(),
        &shell.lines(&id)[2..]
    );

    // Past a listing of the gateway, which says "starting" for a held queue.
    shell.listen(PAST_A_LISTING).await;
    let conversation = shell.conversation(&id);
    assert!(conversation.status.is_none(), "{:?}", conversation.status);
    assert!(conversation.queue.held);

    let fresh = equals_a_fresh_read_once_stopped(shell, rig, &id).await;
    assert!(fresh.queue.held && fresh.queue.messages.len() == 1);
    assert!(fresh.status.is_none(), "{:?}", fresh.status);
    assert!(!lines(&fresh).last().expect("a reply").contains("part40"));
    shell.intent("resumeQueue", &id, json!({})).await;
    ends(shell, &id, "reply: Later.").await;
    assert!(!shell.conversation(&id).queue.held);
    let fresh = equals_a_fresh_read(shell, rig, &id).await;
    println!("stop, after resume: {:?}", &lines(&fresh)[2..]);
}

pub(super) fn request(shell: &Shell, id: &str) -> Option<Request> {
    shell.conversation(id).request.clone()
}

/// Waits for an answered request to leave the conversation and "Needs you".
pub(super) async fn request_goes(shell: &mut Shell, id: &str) {
    shell
        .until("the request goes", |s| {
            request(s, id).is_none() && !needs(s, id)
        })
        .await;
}

/// Sends a prompt that makes the bot ask, and returns what it asks.
pub(super) async fn asked(shell: &mut Shell, id: &str, prompt: &str) -> Request {
    send(shell, id, prompt).await;
    shell
        .until("the request shows", |s| {
            request(s, id).is_some() && needs(s, id)
        })
        .await;
    request(shell, id).expect("just seen")
}

async fn approval(shell: &mut Shell, rig: &Rig, place: &Value, decision: &str, receipt: &str) {
    let id = a_session(shell, place).await;
    let prompt = format!("[[run {decision} | About to clean.]]");
    let request = asked(shell, &id, &prompt).await;
    assert!(matches!(request, Request::Approval { .. }), "{request:?}");
    println!("approval: {request:?}");
    let answer = json!({"requestId": request.id(), "decision": decision});
    shell.intent("answerApproval", &id, answer).await;
    request_goes(shell, &id).await;
    ends(shell, &id, "reply: rig: done.").await;
    let live = shell.lines(&id);
    assert_eq!(
        live[3..5],
        [
            "reply: About to clean.".to_string(),
            format!("receipt: {receipt}")
        ]
    );
    // The gateway stores no receipt: a fresh read has the two messages with nothing between them.
    let fresh = lines(&rig.conversation(&id));
    assert_eq!(fresh[3], "reply: About to clean.", "{fresh:?}");
    // Also a command that he denied: the bot tried it.
    assert_eq!(fresh[4], "worked: 1", "{fresh:?}");
    assert!(fresh[5].starts_with("reply: rig: done."), "{fresh:?}");
    assert_eq!(live[5..], fresh[4..]);
    println!("{decision}: {:?}", &live[2..]);
}

async fn question(shell: &mut Shell, place: &Value) {
    let id = a_session(shell, place).await;
    let request = asked(shell, &id, "[[ask Which colour? | red | blue]]").await;
    let Request::Question { choices, .. } = &request else {
        panic!("not a question: {request:?}");
    };
    println!("question: {request:?}");
    // The gateway may label the first choice as the one that the bot recommends.
    assert_eq!(choices.len(), 2);
    assert!(
        choices[0].starts_with("red") && choices[1] == "blue",
        "{choices:?}"
    );
    let answer = json!({"requestId": request.id(), "answer": "chartreuse"});
    shell.intent("answerQuestion", &id, answer).await;
    request_goes(shell, &id).await;
    ends(shell, &id, "reply: rig: done.").await;
    let live = shell.lines(&id);
    assert_eq!(live[3], "receipt: Answered: chartreuse");
    assert!(
        live[4].contains("chartreuse"),
        "the bot has the answer: {live:?}"
    );
    println!("answered: {:?}", &live[2..]);
}

/// Reads the conversation afresh until it shows what `ready` wants.
fn fresh_until(rig: &Rig, id: &str, ready: impl Fn(&Conversation) -> bool) -> Conversation {
    let start = Instant::now();
    loop {
        let fresh = rig.conversation(id);
        if ready(&fresh) {
            return fresh;
        }
        let composer = fresh.composer;
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "still {composer:?}"
        );
    }
}

/// Every model that the gateway offers `bot`.
async fn picker(shell: &mut Shell, bot: &str) -> ModelList {
    let listed = shell
        .ask("models", json!({"query": "", "botId": bot, "all": true}))
        .await
        .expect("models");
    serde_json::from_value(listed).expect("a model list")
}

async fn model_and_effort(shell: &mut Shell, rig: &Rig, place: &Value) {
    let id = a_session(shell, place).await;
    let models = picker(shell, "alpha").await;
    let names = |list: &ModelList| -> Vec<String> {
        let groups = list.groups.iter().flat_map(|g| &g.models);
        groups.map(|m| m.name.clone()).collect()
    };
    // Only alpha's config lists the second model.
    let others = names(&picker(shell, "beta").await);
    println!("picker: alpha {:?}, beta {others:?}", names(&models));
    assert!(!others.iter().any(|name| name == SECOND_MODEL));
    let mut offered = models.groups.iter().flat_map(|g| &g.models);
    let second = offered
        .find(|m| m.name == SECOND_MODEL)
        .expect("the second model");
    println!("levels of {SECOND_MODEL}: {:?}", second.efforts);
    assert!(second.efforts.contains(&Effort::Ultra));
    let before = shell.conversation(&id).composer.clone();
    shell
        .intent("setModel", &id, json!({"modelId": second.id}))
        .await;
    shell
        .intent("setEffort", &id, json!({"effort": "low"}))
        .await;
    shell
        .until("the composer shows the model and the effort", |s| {
            let composer = &s.conversation(&id).composer;
            (composer.model_name.as_str(), composer.effort) == (SECOND_MODEL, Effort::Low)
        })
        .await;
    let after = &shell.conversation(&id).composer;
    println!(
        "model: {} {:?} -> {} {:?}",
        before.model_name, before.effort, after.model_name, after.effort
    );

    let fresh = fresh_until(rig, &id, |c| {
        c.composer.model_name == SECOND_MODEL && c.composer.effort == Effort::Low
    });
    println!("model, fresh read: {:?}", fresh.composer);
    // A level beyond high.
    shell
        .intent("setEffort", &id, json!({"effort": "ultra"}))
        .await;
    let fresh = fresh_until(rig, &id, |c| c.composer.effort == Effort::Ultra);
    println!("effort, fresh read: {:?}", fresh.composer.effort);
    send(shell, &id, "[[say Still here.]]").await;
    ends(shell, &id, "reply: Still here.").await;
    assert_eq!(shell.conversation(&id).composer.model_name, SECOND_MODEL);
}

async fn archive(shell: &mut Shell, rig: &Rig, place: &Value) {
    let id = a_session(shell, place).await;
    send(shell, &id, "[[tool 4 | Busy.]]").await;
    command_runs(shell, &id).await;
    let refused = shell
        .ask("archive", json!({"conversationId": id}))
        .await
        .expect_err("a working session stays");
    println!("archive while working: {refused}");
    assert_eq!(refused["reason"], "Working. Stop it first");
    ends(shell, &id, "reply: rig: done.").await;

    shell.intent("archive", &id, json!({})).await;
    shell.until("the session leaves", |s| !listed(s, &id)).await;
    let gone = |roster: ortzi_core::Roster| {
        let mut projects = roster.bots.into_iter().flat_map(|b| b.projects);
        !projects.any(|p| p.sessions.iter().any(|s| s.conversation_id == id))
    };
    let start = Instant::now();
    while !gone(rig.roster()) {
        assert!(start.elapsed() < Duration::from_secs(20), "never archived");
    }
    shell.intent("restore", &id, json!({})).await;
    shell
        .until("the session comes back", |s| listed(s, &id))
        .await;
    let start = Instant::now();
    while gone(rig.roster()) {
        assert!(start.elapsed() < Duration::from_secs(20), "never restored");
    }
    println!("archive: left the roster and came back");
}

async fn reconnect(rig: &Rig, place: &Value) {
    let relay = Relay::start(&rig.url, None).await;
    let mut shell = Shell::start(&relay.url(), &rig.token).await;
    let id = a_session(&mut shell, place).await;

    // The connection drops while the reply streams, and comes back before it ends.
    send(&mut shell, &id, "[[stream 30 0.3]]").await;
    shell
        .until("the reply streams", |s| {
            ends_with(s, &id, "replying: part1 part2 part3")
        })
        .await;
    relay.cut();
    shell
        .until("offline", |s| s.state() == Some(ConnectionState::Offline))
        .await;
    let kept = shell.lines(&id);
    assert!(ends_with(&shell, &id, "replying: part1 "), "{kept:?}");
    let message = shell.roster().connection.clone().and_then(|c| c.message);
    println!("cut: {message:?}, the conversation keeps {kept:?}");
    tokio::time::sleep(Duration::from_secs(2)).await;
    relay.restore();
    let whole = format!("reply: {}", parts(1, 30));
    ends(&mut shell, &id, &whole).await;
    let fresh = equals_a_fresh_read(&mut shell, rig, &id).await;
    let end = ["user: [[stream 30 0.3]]".to_string(), whole];
    assert_eq!(lines(&fresh)[2..], end);
    println!("reconnected during the turn: {:?}", &lines(&fresh)[2..]);

    // This turn ends while the connection is down.
    send(&mut shell, &id, "[[stream 10 0.2]]").await;
    shell
        .until("the reply streams", |s| {
            ends_with(s, &id, "replying: part1")
        })
        .await;
    relay.cut();
    tokio::time::sleep(Duration::from_secs(5)).await;
    relay.restore();
    let whole = format!("reply: {}", parts(1, 10));
    ends(&mut shell, &id, &whole).await;
    let fresh = equals_a_fresh_read(&mut shell, rig, &id).await;
    let end = ["user: [[stream 10 0.2]]".to_string(), whole];
    assert_eq!(lines(&fresh)[4..], end);
    println!("reconnected after the turn: {:?}", &lines(&fresh)[4..]);
}

/// Runs the CLI against an address that must fail, and says how and how fast.
fn refusal(rig: &Rig, url: &str, token: &str) -> String {
    let start = Instant::now();
    let mut command = rig.ortzi_at(url, &["roster", "--json"]);
    command.env("ORTZI_TOKEN", token);
    let output = tokio::task::block_in_place(|| command.output()).expect("the CLI runs");
    let taken = start.elapsed();
    assert!(!output.status.success(), "it must fail");
    assert!(taken < Duration::from_secs(3), "it took {taken:?}");
    let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
    println!("refused after {taken:?}: {message}");
    message
}

async fn refusals(rig: &Rig) {
    let wrong = refusal(rig, &rig.url, "not-the-token");
    assert!(wrong.contains("refused the token"), "{wrong}");

    let other = Relay::start(&rig.url, Some("elsewhere.example")).await;
    let url = other.url();
    let refused = refusal(rig, &url, &rig.token);
    assert!(refused.contains("does not accept the address"), "{refused}");
    assert!(refused.contains(&url), "it names the address: {refused}");

    let down = Relay::start(&rig.url, None).await;
    down.cut();
    let url = down.url();
    let gone = refusal(rig, &url, &rig.token);
    assert!(gone.contains("cannot be reached"), "{gone}");
}

/// Every intent, one scenario after the other.
pub async fn every_intent(rig: &Rig) {
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let place = new_session(&mut shell, rig).await;
    steer(&mut shell, rig, &place).await;
    steer_a_reply(&mut shell, rig, &place).await;
    queue(&mut shell, rig, &place).await;
    stop(&mut shell, rig, &place).await;
    approval(&mut shell, rig, &place, "allowOnce", "Allowed once").await;
    approval(&mut shell, rig, &place, "deny", "Denied").await;
    question(&mut shell, &place).await;
    model_and_effort(&mut shell, rig, &place).await;
    archive(&mut shell, rig, &place).await;
    reconnect(rig, &place).await;
    refusals(rig).await;
    assert!(shell.roster().needs_you.is_empty(), "nothing still waits");
}
