//! What an open bot shows on the phone's home, on the fixture backend. `juno` has six idle sessions
//! of the last day, in two projects and in none, and `orbit` has active ones.

use crate::support::{Harness, harness};
use ortzi_core::*;

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// The newest session of `juno`, and how old it is at the start.
const GIFT: &str = "s_gift";
const GIFT_AGE: i64 = 10 * MINUTE;
/// The sixth of its idle sessions of the last day.
const PARKING: &str = "s_parking";
/// One that is older than a day.
const FORMS: &str = "s_forms";
const EMPTY_PROJECT: &str = "p_garden";

fn groups(h: &Harness, bot: &str) -> Vec<(String, Vec<String>)> {
    let groups = h.bot(bot).short_list.into_iter();
    groups
        .map(|group| {
            let ids = group.sessions.into_iter().map(|s| s.conversation_id);
            (group.name, ids.collect())
        })
        .collect()
}

fn names(h: &Harness, bot: &str) -> Vec<String> {
    groups(h, bot).into_iter().map(|(name, _)| name).collect()
}

fn shown(h: &Harness, bot: &str) -> Vec<String> {
    groups(h, bot)
        .into_iter()
        .flat_map(|(_, ids)| ids)
        .collect()
}

fn shows(h: &Harness, bot: &str, id: &str) -> bool {
    shown(h, bot).iter().any(|it| it == id)
}

fn start(h: &Harness, bot: &str, project: Option<&str>) -> String {
    let place = PlaceRef {
        bot_id: bot.into(),
        project_id: project.map(str::to_string),
    };
    h.core
        .create_session(place, "Plan the beds".into(), None, None, None)
        .unwrap()
}

#[test]
fn the_group_of_the_strongest_session_comes_first_and_empty_projects_have_none() {
    let found = groups(&harness(), "orbit");

    let expected = [
        ("Meridian", vec!["s_mer377", "s_mer378", "s_mer366"]),
        (
            "Ortzi",
            vec!["s_ortzi_audit", "s_ortzi_stack", "s_ortzi_shape"],
        ),
        ("Harbor", vec!["s_harbor_pub"]),
    ]
    .map(|(name, ids)| {
        let ids = ids.into_iter().map(str::to_string).collect::<Vec<_>>();
        (name.to_string(), ids)
    });
    assert_eq!(found, expected);
}

#[test]
fn sessions_without_a_project_are_a_group_placed_by_the_same_rule() {
    let h = harness();

    assert_eq!(names(&h, "juno"), ["Home", "No project", "Paperwork"]);
    let loose = &h.bot("juno").short_list[1];
    assert_eq!(loose.project_id, None);
}

#[test]
fn five_idle_sessions_show_for_the_whole_bot_and_active_ones_do_not_count() {
    let h = harness();
    assert_eq!(shown(&h, "juno").len(), 5);
    assert!(!shows(&h, "juno", PARKING));

    h.core.mark_unread(FORMS.into()).unwrap();
    h.core.mark_unread(PARKING.into()).unwrap();

    let after = shown(&h, "juno");
    assert_eq!(after.len(), 7);
    assert_eq!(names(&h, "juno")[0], "Paperwork");
    assert_eq!(after[..2], [PARKING, FORMS]);
}

#[test]
fn an_idle_session_leaves_when_it_is_a_day_old() {
    let h = harness();

    h.advance(DAY - GIFT_AGE - 1);
    assert_eq!(shown(&h, "juno"), [GIFT]);

    h.advance(1);
    assert!(h.bot("juno").short_list.is_empty());
}

#[test]
fn an_archived_session_never_shows() {
    let h = harness();
    h.core.mark_unread(FORMS.into()).unwrap();

    h.core.archive(FORMS.into()).unwrap();
    h.core.archive(GIFT.into()).unwrap();

    assert!(!shows(&h, "juno", FORMS));
    assert!(!shows(&h, "juno", GIFT));
    // The place of an idle one goes to the next.
    assert!(shows(&h, "juno", PARKING));
}

#[test]
fn a_session_started_here_leads_until_it_is_idle_for_a_day() {
    let h = harness();

    let id = start(&h, "orbit", Some("p_atlas"));
    h.core.close_conversation(id.clone()).unwrap();
    h.settle();
    h.core.mark_read(id.clone()).unwrap();

    assert_eq!(names(&h, "orbit")[..2], ["Atlas", "Meridian"]);
    h.advance(DAY);
    assert!(!shows(&h, "orbit", &id));
}

#[test]
fn a_session_that_finishes_stays_as_unread_and_then_as_recent() {
    let h = harness();
    h.core.send(FORMS.into(), "Ping".into(), None).unwrap();
    let mark = |h: &Harness| h.session("juno", FORMS).unwrap().mark;
    assert_eq!(mark(&h), Mark::Working);
    assert_eq!(shown(&h, "juno")[0], FORMS);

    h.settle();
    assert_eq!(mark(&h), Mark::Unread);
    assert_eq!(shown(&h, "juno")[0], FORMS);

    h.core.mark_read(FORMS.into()).unwrap();
    assert_eq!(mark(&h), Mark::None);
    assert_eq!(shown(&h, "juno")[0], FORMS);
}

#[test]
fn the_total_counts_every_session_that_is_not_archived() {
    let h = harness();
    let before = h.bot("juno").sessions.total;
    assert_eq!(before, 8);

    h.core.archive(GIFT.into()).unwrap();

    assert_eq!(h.bot("juno").sessions.total, before - 1);
    assert_eq!(h.bot("civic").sessions.total, 0);
}

#[test]
fn an_empty_project_gets_its_group_with_its_first_session() {
    let h = harness();
    assert!(!names(&h, "juno").contains(&"Garden".to_string()));

    let id = start(&h, "juno", Some(EMPTY_PROJECT));

    let first = &h.bot("juno").short_list[0];
    assert_eq!(first.project_id.as_deref(), Some(EMPTY_PROJECT));
    assert_eq!(first.sessions[0].conversation_id, id);
}
