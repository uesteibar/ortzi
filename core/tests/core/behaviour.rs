//! The product rules, seen through the public handle on the fixture backend.

use crate::support::{NOW, harness, transcript};
use ortzi_core::*;

const MER378: &str = "s_mer378";

fn needs(h: &crate::support::Harness) -> Vec<String> {
    h.roster()
        .needs_you
        .into_iter()
        .map(|n| n.conversation_id)
        .collect()
}

fn queued(c: &Conversation) -> Vec<&str> {
    c.queue.messages.iter().map(|m| m.text.as_str()).collect()
}

fn refusal(result: Result<(), OrtziError>) -> String {
    match result {
        Err(OrtziError::Refused { reason }) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn a_bot_row_shows_its_bot_chat_and_its_sessions_apart() {
    let orbit = harness().bot("orbit");

    assert_eq!(orbit.chat.mark, Mark::Unread);
    assert!(orbit.sessions.working >= 2);
    assert_eq!(orbit.sessions.needs_you, 1);
}

/// The desktop shell measures its speed on this session.
#[test]
fn one_session_holds_a_long_conversation_that_loads_a_page_at_a_time() {
    let h = harness();
    let opened = h.open("s_long");
    assert_eq!((opened.items.len(), opened.has_older), (40, true));

    h.core.load_older("s_long".into()).unwrap();

    let after = h.conversation("s_long");
    assert_eq!(after.items.len(), 140);
    assert_eq!(&after.items[100..], &opened.items[..]);
    let (replayed, patches) = h.replay("s_long");
    assert_eq!((replayed, patches), (after, 1), "a page is one patch");

    while h.conversation("s_long").has_older {
        h.core.load_older("s_long".into()).unwrap();
    }
    let long = h.conversation("s_long");
    assert_eq!(h.replay("s_long").0, long);
    assert_eq!(long.items.len(), 2_000);
    assert!(long.items.windows(2).all(|w| w[0].time_ms < w[1].time_ms));
    let ids: std::collections::HashSet<&str> = long.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids.len(), long.items.len());
}

#[test]
fn work_in_a_session_never_marks_the_bot_chat() {
    let h = harness();
    let before = h.bot("civic").chat;

    h.core
        .create_session(
            PlaceRef {
                bot_id: "civic".into(),
                project_id: None,
            },
            "Draft the agenda".into(),
            None,
            None,
            None,
        )
        .unwrap();

    let civic = h.bot("civic");
    assert_eq!(civic.chat, before);
    assert_eq!(civic.sessions.working, 1);
}

#[test]
fn an_idle_send_shows_the_bubble_then_the_status_then_a_streamed_reply() {
    let h = harness();
    let before = h.open("c_civic").items.len();

    h.core
        .send("c_civic".into(), "One more thing".into(), None)
        .unwrap();

    let sent = h.conversation("c_civic");
    assert_eq!(transcript(&sent)[before..], ["user: One more thing"]);
    assert!(sent.status.is_some() && sent.composer.turn_running);

    h.settle();
    let done = h.conversation("c_civic");
    assert_eq!(done.items.len(), before + 2);
    assert!(matches!(
        &done.items[before + 1].body,
        ItemBody::Reply {
            streaming: false,
            ..
        }
    ));
    assert!(done.status.is_none() && !done.composer.turn_running);
    let chunks = h
        .patches("c_civic")
        .iter()
        .filter(|p| matches!(p.change, Change::TextAppended { .. }))
        .count();
    assert!(chunks > 3, "the reply came in {chunks} chunks");
}

#[test]
fn a_steer_closes_the_reply_and_a_new_reply_follows_it() {
    let h = harness();
    let before = h.open(MER378).items.len();

    h.core
        .send(MER378.into(), "Use a feature flag".into(), None)
        .unwrap();
    h.advance(900);

    let now = h.conversation(MER378);
    let tail = transcript(&now).split_off(before - 1);
    assert!(tail[0].starts_with("reply: Understood. The old parameters stay"));
    assert_eq!(tail[1], "steer: Use a feature flag");
    assert!(tail[2].starts_with("replying: "), "{tail:?}");
    assert!(now.status.is_some());
}

#[test]
fn a_queued_message_becomes_a_bubble_when_its_turn_starts() {
    let h = harness();
    h.open(MER378);
    h.core
        .send(MER378.into(), "Use a feature flag".into(), None)
        .unwrap();
    let waiting = h.conversation(MER378);
    assert_eq!(
        queued(&waiting),
        ["When it is green, open the pull request."]
    );
    let bubble = "user: When it is green, open the pull request.".to_string();
    assert!(!transcript(&waiting).contains(&bubble));

    h.settle();

    let done = h.conversation(MER378);
    assert!(queued(&done).is_empty());
    let lines = transcript(&done);
    let at = lines.iter().position(|l| *l == bubble).unwrap();
    assert!(lines[at - 1].starts_with("reply: "));
    assert!(lines[at + 1].starts_with("reply: "));
}

#[test]
fn stop_holds_the_queue_until_resume() {
    let h = harness();
    let before = h.open(MER378).items.len();

    h.core.stop(MER378.into()).unwrap();
    h.settle();

    let stopped = h.conversation(MER378);
    assert!(stopped.status.is_none());
    assert!(stopped.queue.held);
    assert!(transcript(&stopped)[before - 1].starts_with("reply: "));
    assert_eq!(transcript(&stopped)[before..], ["worked: 7"]);

    h.core.resume_queue(MER378.into()).unwrap();

    let resumed = h.conversation(MER378);
    assert!(!resumed.queue.held && resumed.queue.messages.is_empty());
    assert_eq!(
        transcript(&resumed)[before + 1..],
        ["user: When it is green, open the pull request."]
    );
    assert!(resumed.status.is_some());
}

#[test]
fn a_queued_message_can_be_edited_and_removed() {
    let h = harness();
    h.core.queue(MER378.into(), "And the docs".into()).unwrap();
    let ids: Vec<String> = h
        .conversation(MER378)
        .queue
        .messages
        .into_iter()
        .map(|m| m.id)
        .collect();

    h.core
        .edit_queued(MER378.into(), ids[1].clone(), "And the changelog".into())
        .unwrap();
    h.core.remove_queued(MER378.into(), ids[0].clone()).unwrap();

    assert_eq!(queued(&h.conversation(MER378)), ["And the changelog"]);
}

#[test]
fn a_waiting_chat_has_a_running_turn_and_its_status_line_returns_with_the_answer() {
    let h = harness();
    for (id, after) in [
        // The command that waited for his yes.
        ("s_mer377", "git push --force-with-lease origin mer-377"),
        ("c_juno", "Continuing"),
    ] {
        let waiting = h.open(id);
        assert_eq!(waiting.status, None, "{id}");
        assert!(waiting.composer.turn_running, "{id}");

        match waiting.request.expect("a waiting chat") {
            Request::Approval { id: request, .. } => {
                h.core
                    .answer_approval(id.into(), request, ApprovalDecision::AllowOnce)
            }
            Request::Question { id: request, .. } => {
                h.core.answer_question(id.into(), request, "Friday".into())
            }
            other => panic!("not of the fixture: {other:?}"),
        }
        .unwrap();

        let status = h.conversation(id).status.expect("it works again");
        assert_eq!(status.text, after);
    }
}

#[test]
fn a_message_that_asks_for_a_card_brings_it_and_its_answer_goes_on() {
    let h = harness();
    let id = "c_civic";
    let ask = |what: &str| {
        h.core.send(id.into(), what.into(), None).unwrap();
        h.conversation(id).request.expect("a card")
    };
    h.open(id);
    let key = ask("ask key").id().to_string();
    h.core.skip_request(id.into(), key).unwrap();
    assert!(h.conversation(id).status.is_some(), "it works again");
    h.settle();

    // Three questions, one after another.
    let mut seen = vec![ask("ask three")];
    for _ in 0..2 {
        let last = seen.last().unwrap().id().to_string();
        h.core
            .answer_question(id.into(), last, "Words".into())
            .unwrap();
        seen.push(h.conversation(id).request.expect("the next one"));
    }
    let steps = seen.iter().map(|request| match request {
        Request::Question { step, .. } => step.expect("a place").number,
        other => panic!("not a question: {other:?}"),
    });
    assert_eq!(steps.collect::<Vec<_>>(), [1, 2, 3]);
}

#[test]
fn a_folded_card_stays_folded_until_it_is_answered_and_the_next_one_arrives_open() {
    let h = harness();
    let id = "c_civic";
    h.open(id);
    h.core.send(id.into(), "ask three".into(), None).unwrap();
    let first = h.conversation(id);
    assert!(!first.request_folded, "a new card is open");
    let card = first.request.expect("a card").id().to_string();

    h.core.fold_request(id.into(), card.clone(), true).unwrap();
    let folded = h.conversation(id);
    assert!(folded.request_folded);
    assert_eq!(h.replay(id).0, folded);

    // He leaves the chat and comes back.
    h.core.close_conversation(id.into()).unwrap();
    assert!(h.open(id).request_folded);

    // The composer still answers it, and the next question of the set is a new card.
    h.core.send(id.into(), "Words".into(), None).unwrap();
    let next = h.conversation(id);
    assert_ne!(next.request.as_ref().expect("the next one").id(), card);
    assert!(!next.request_folded);
    assert_eq!(h.replay(id).0, next);
}

#[test]
fn a_folded_card_opens_again_and_only_the_card_that_is_there_folds() {
    let h = harness();
    let id = "s_mer377";
    let card = h.open(id).request.expect("a card").id().to_string();
    let fold = |card: &str, folded| h.core.fold_request(id.into(), card.into(), folded);

    fold(&card, true).unwrap();
    fold(&card, false).unwrap();
    let open = h.conversation(id);
    assert!(!open.request_folded);
    assert_eq!(h.replay(id).0, open);

    assert!(fold("gone", true).is_err());
    assert!(!h.conversation(id).request_folded);
}

#[test]
fn an_approval_answer_leaves_a_receipt_and_shortens_needs_you() {
    let h = harness();
    assert_eq!(needs(&h), ["c_juno", "s_mer377"]);
    let open = h.open("s_mer377");
    let request_id = open.request.unwrap().id().to_string();

    h.core
        .answer_approval("s_mer377".into(), request_id, ApprovalDecision::AllowOnce)
        .unwrap();

    let answered = h.conversation("s_mer377");
    assert!(answered.request.is_none());
    assert_eq!(
        transcript(&answered).last().unwrap(),
        "receipt: Allowed once"
    );
    assert_eq!(needs(&h), ["c_juno"]);
}

#[test]
fn a_typed_message_answers_an_open_question() {
    let h = harness();

    h.core
        .send("c_juno".into(), "Monday at 9".into(), None)
        .unwrap();

    let answered = h.conversation("c_juno");
    assert!(answered.request.is_none());
    assert_eq!(
        transcript(&answered).last().unwrap(),
        "receipt: Answered: Monday at 9"
    );
}

#[test]
fn a_message_sent_while_an_approval_waits_is_queued() {
    let h = harness();
    let before = h.conversation("s_mer377").items.len();

    h.core
        .send("s_mer377".into(), "Then tag it".into(), None)
        .unwrap();

    let waiting = h.conversation("s_mer377");
    assert_eq!(queued(&waiting), ["Then tag it"]);
    assert_eq!(waiting.items.len(), before);
}

#[test]
fn only_an_idle_session_can_be_archived() {
    let h = harness();

    assert_eq!(
        refusal(h.core.archive(MER378.into())),
        "Working. Stop it first"
    );
    assert_eq!(
        refusal(h.core.archive("s_mer377".into())),
        "It waits for your answer"
    );
    assert_eq!(
        refusal(h.core.archive("c_civic".into())),
        "A bot chat stays"
    );

    let blocked = h.session("orbit", MER378).unwrap().archive;
    assert_eq!(blocked.reason.as_deref(), Some("Working. Stop it first"));
}

#[test]
fn an_archived_session_leaves_the_list_and_restore_puts_it_back() {
    let h = harness();
    let before = h.bot("orbit");

    h.core.archive("s_ortzi_stack".into()).unwrap();
    assert!(h.session("orbit", "s_ortzi_stack").is_none());
    assert_eq!(h.bot("orbit").sessions.unread, before.sessions.unread - 1);
    let more = h.core.search("UI stack".into()).more;
    assert_eq!(more[0].conversation_id.as_deref(), Some("s_ortzi_stack"));
    assert_eq!(more[0].reason, "Archived");

    h.core.restore("s_ortzi_stack".into()).unwrap();
    assert_eq!(h.bot("orbit"), before);
}

#[test]
fn a_new_session_is_first_in_its_project_and_works() {
    let h = harness();

    let id = h
        .core
        .create_session(
            PlaceRef {
                bot_id: "orbit".into(),
                project_id: Some("p_meridian".into()),
            },
            "Write the release notes".into(),
            None,
            None,
            None,
        )
        .unwrap();

    let meridian = h.bot("orbit").projects.remove(0);
    assert_eq!(meridian.count, 42);
    assert_eq!(meridian.sessions[0].conversation_id, id);
    assert_eq!(meridian.sessions[0].title, "Write the release notes");
    assert_eq!(meridian.sessions[0].mark, Mark::Working);
    assert_eq!(
        transcript(&h.conversation(&id)),
        ["user: Write the release notes"]
    );
    assert_eq!(
        h.core.places(String::new()).recent[0].label,
        "Orbit › Meridian"
    );
}

#[test]
fn a_reply_that_lands_in_a_closed_conversation_is_unread() {
    let h = harness();
    h.core.send("c_civic".into(), "Ping".into(), None).unwrap();
    h.settle();
    assert_eq!(h.bot("civic").chat.mark, Mark::Unread);

    let open = h.open("c_civic");
    assert_eq!(
        open.first_new_item_id,
        open.items.last().map(|i| i.id.clone())
    );
    h.core.close_conversation("c_civic".into()).unwrap();

    assert_eq!(h.bot("civic").chat.mark, Mark::None);
}

#[test]
fn a_conversation_marked_unread_stays_unread_when_it_closes() {
    let h = harness();
    h.open("c_civic");

    h.core.mark_unread("c_civic".into()).unwrap();
    h.core.close_conversation("c_civic".into()).unwrap();

    assert_eq!(h.bot("civic").chat.mark, Mark::Unread);
}

#[test]
fn a_turn_that_ends_keeps_the_unread_mark_he_set() {
    let h = harness();
    h.open("c_civic");
    h.core.send("c_civic".into(), "Ping".into(), None).unwrap();
    h.core.mark_unread("c_civic".into()).unwrap();

    h.settle();
    h.core.close_conversation("c_civic".into()).unwrap();

    assert_eq!(h.bot("civic").chat.mark, Mark::Unread);
}

#[test]
fn a_streamed_reply_does_not_push_the_roster_per_word() {
    let h = harness();
    h.core.send("c_civic".into(), "Ping".into(), None).unwrap();
    let after_send = h.roster_pushes();

    for _ in 0..100 {
        h.advance(100);
    }

    assert!(h.roster_pushes() - after_send <= 2);
    assert!(h.bot("civic").chat.preview.starts_with("Got it."));
}

#[test]
fn a_project_shows_active_sessions_first() {
    let h = harness();

    let meridian = h.bot("orbit").projects.remove(0);

    let first: Vec<&str> = meridian.sessions[..4]
        .iter()
        .map(|s| s.conversation_id.as_str())
        .collect();
    assert_eq!(first, ["s_mer377", MER378, "s_mer366", "s_mer357"]);
    assert_eq!(meridian.mark, Mark::NeedsYou);
}

#[test]
fn the_finder_groups_matches_places_and_the_rest() {
    let h = harness();

    let found = h.core.search("saved".into());

    let sessions: Vec<&str> = found.sessions.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        sessions,
        [
            "MER-378 · Saved views: server",
            "MER-366 · Saved views: contract"
        ]
    );
    assert_eq!(found.more[0].title, "Saved searches idea");
    let places = h.core.search("meri".into()).new_session;
    assert_eq!(places[0].label, "Orbit › Meridian");
}

#[test]
fn models_match_every_word_of_the_query() {
    let h = harness();
    let found = h
        .core
        .models("open luna".into(), None, None, false, None);
    let matches: Vec<_> = found.groups.iter().flat_map(|g| &g.models).collect();
    assert_eq!(matches.len(), 1);

    h.core
        .set_model("c_civic".into(), matches[0].id.clone())
        .unwrap();
    h.core.set_effort("c_civic".into(), Effort::Low).unwrap();

    let composer = h.conversation("c_civic").composer;
    assert_eq!(composer.model_name, "GPT-6.2 Luna");
    assert_eq!(composer.effort, Effort::Low);
}

#[test]
fn patches_applied_to_the_opening_snapshot_give_the_final_snapshot() {
    let h = harness();
    h.open(MER378);
    h.open("s_mer377");

    h.core
        .send(MER378.into(), "Use a feature flag".into(), None)
        .unwrap();
    h.advance(600);
    h.core
        .queue(MER378.into(), "Then update the docs".into())
        .unwrap();
    h.advance(300);
    h.core.stop(MER378.into()).unwrap();
    h.core.resume_queue(MER378.into()).unwrap();
    h.advance(700);
    h.core.set_effort(MER378.into(), Effort::Low).unwrap();
    let request = h.conversation("s_mer377").request.unwrap();
    h.core
        .answer_approval(
            "s_mer377".into(),
            request.id().into(),
            ApprovalDecision::Deny,
        )
        .unwrap();
    h.settle();
    h.core.archive(MER378.into()).unwrap();

    for id in [MER378, "s_mer377"] {
        let (replayed, applied) = h.replay(id);
        assert!(applied > 5);
        assert_eq!(replayed, h.conversation(id));
    }
    assert!(h.roster().revision > 0);
    assert!(
        h.conversation(MER378)
            .items
            .iter()
            .all(|i| i.time_ms <= NOW + 120_000)
    );
}

#[test]
fn a_shell_sees_a_gap_in_the_revisions() {
    let h = harness();
    let mut snapshot = h.open(MER378);
    h.core
        .send(MER378.into(), "Use a feature flag".into(), None)
        .unwrap();
    let patches = h.patches(MER378);

    assert!(!snapshot.apply(&patches[1]));
    assert!(snapshot.apply(&patches[0]));
    let after_first = snapshot.clone();
    assert!(snapshot.apply(&patches[0]), "an old patch is ignored");
    assert_eq!(snapshot, after_first);
}

#[test]
fn a_patch_for_a_long_transcript_carries_only_the_change() {
    let h = harness();
    h.open("c_civic");
    for n in 0..50 {
        h.core
            .send("c_civic".into(), format!("Message {n}"), None)
            .unwrap();
        h.settle();
    }
    let sent = h.patches("c_civic").len();

    h.core.send("c_civic".into(), "Last".into(), None).unwrap();
    h.settle();

    let last_turn = h.patches("c_civic").split_off(sent);
    let largest = last_turn
        .iter()
        .map(|p| serde_json::to_string(p).unwrap().len())
        .max()
        .unwrap();
    assert!(largest < 1_000, "a patch of {largest} bytes");
}
