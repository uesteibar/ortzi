//! The quota of the AI providers: what the core makes of `model.options`, and when it asks.

use std::sync::Arc;
use std::time::Duration;

use crate::support::fake_gateway::{FakeGateway, State};
use crate::support::scene::*;
use crate::support::{Harness, NOW, harness};
use ortzi_core::*;
use serde_json::{Value, json};

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;
const SESSION: &str = "slow";
const ASK: &str = "model.options";

/// The times of the product, on a clock that a test moves. Moving it is not a sleep.
const TIMING: GatewayTiming = GatewayTiming {
    quota_again: Duration::from_secs(2),
    quota_last: Duration::from_secs(5),
    quota_gap: Duration::from_secs(120),
    sleep: Duration::from_secs(1_000_000),
    ..FAST
};

/// A time as the gateway writes it, so long after `NOW`. It stays within December.
fn iso(ms: i64) -> String {
    let seconds = (22 * 60 + 40) * 60 + ms.div_euclid(SECOND);
    let (day, second) = (28 + seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let (hour, minute) = (second / 3600, second / 60 % 60);
    format!(
        "2026-12-{day:02}T{hour:02}:{minute:02}:{:02}+00:00",
        second % 60
    )
}

fn window(label: &str, used: f64, resets_in: Option<i64>) -> Value {
    json!({"label": label, "used_percent": used, "resets_at": resets_in.map(iso), "scope": "account"})
}

fn provider(slug: &str, usage: Value) -> Value {
    let mut name = slug.to_string();
    name[..1].make_ascii_uppercase();
    json!({"slug": slug, "name": name, "models": [format!("{slug}-large")], "usage": usage})
}

/// A provider with one login, which has these limits.
fn plan(slug: &str, windows: &[Value]) -> Value {
    provider(slug, json!({"windows": windows}))
}

/// A provider that the gateway has no reading of.
fn silent(slug: &str) -> Value {
    provider(slug, Value::Null)
}

fn offer(gateway: &FakeGateway, bot: &str, providers: &[Value]) {
    let options = json!({"providers": providers, "provider": "", "model": ""});
    let mut state = gateway.state.lock().unwrap();
    state.options.insert(bot.to_string(), options);
}

struct Scene {
    gateway: FakeGateway,
    harness: Harness,
    clock: Arc<ManualClock>,
}

/// A core that is signed in, with what the first ask says of these bots. The others have no
/// provider.
fn scene(bots: &[(&str, &[Value])]) -> Scene {
    scene_with(bots, |_| {})
}

fn scene_with(bots: &[(&str, &[Value])], change: impl FnOnce(&mut State)) -> Scene {
    let mut state = state(SESSION);
    change(&mut state);
    let gateway = FakeGateway::start(state);
    for bot in ["alpha", "beta", "default"] {
        offer(&gateway, bot, &[]);
    }
    for (bot, providers) in bots {
        offer(&gateway, bot, providers);
    }
    let clock = Arc::new(ManualClock::new(NOW));
    let harness = connect_with(&gateway, clock.clone(), TIMING);
    let scene = Scene {
        gateway,
        harness,
        clock,
    };
    wait_for("the first answer", || !scene.quota().is_empty());
    scene
}

impl Scene {
    fn quota(&self) -> Vec<QuotaBlock> {
        self.harness.core.tick();
        self.harness.roster().quota.expect("the core sends it")
    }

    /// Lets time go on in small steps until it is so. Tells how long that took.
    fn until(&self, what: &str, done: impl Fn(&[QuotaBlock]) -> bool) -> i64 {
        let started = self.clock.now_ms();
        wait_for(what, || {
            let so = done(&self.quota());
            if !so {
                self.clock.advance(100);
            }
            so
        });
        self.clock.now_ms() - started
    }

    /// The same in steps of five seconds, while this goes on happening: the core may still be busy
    /// with the round before.
    fn while_he(&self, acts: impl Fn(), what: &str, done: impl Fn(&[QuotaBlock]) -> bool) {
        wait_for(what, || {
            acts();
            self.clock.advance(5 * SECOND);
            done(&self.quota())
        });
    }

    /// The bots that were asked since the last look, in order.
    fn asked(&self) -> Vec<String> {
        let arrived = self.gateway.arrived().into_iter();
        let asks = arrived.filter(|(method, _)| method == ASK);
        asks.map(|(_, params)| params["profile"].as_str().unwrap().to_string())
            .collect()
    }

    /// How many asks arrived in all.
    fn asks(&self) -> u32 {
        self.gateway.state.lock().unwrap().options_asked
    }
}

/// The asks of a new connection: one for each of the three bots.
const FIRST_ASKS: usize = 3;

/// One line for each block, such as "Aster · Work: live 63".
fn lines(blocks: &[QuotaBlock]) -> Vec<String> {
    let line = |b: &QuotaBlock| {
        let account = b.account.as_ref().map(|a| format!(" · {a}"));
        let state = match b.state {
            QuotaState::Live => "live",
            QuotaState::Old { .. } => "old",
            QuotaState::Reading => "reading",
            QuotaState::None => "none",
        };
        let used = b.used.map(|used| format!(" {used}"));
        let (account, used) = (account.unwrap_or_default(), used.unwrap_or_default());
        format!("{}{account}: {state}{used}", b.name)
    };
    blocks.iter().map(line).collect()
}

fn state_of(blocks: &[QuotaBlock], name: &str) -> QuotaState {
    blocks.iter().find(|b| b.name == name).unwrap().state
}

// ---- the numbers

#[test]
fn what_is_used_is_never_told_better_or_worse_than_it_is() {
    // Used → percent, strokes, low, out.
    let cases = [
        (0.0, 0, 0, false, false),
        (0.2, 1, 1, false, false),
        (37.0, 37, 7, false, false),
        (74.4, 74, 15, false, false),
        (75.0, 75, 15, true, false),
        (99.8, 99, 19, true, false),
        (100.0, 100, 20, true, true),
        (104.0, 100, 20, true, true),
    ];
    let windows = cases.map(|(used, ..)| window(&format!("{used}"), used, Some(HOUR)));
    let scene = scene(&[("alpha", &[plan("aster", &windows)])]);

    let blocks = scene.quota();
    let shown = blocks[0].limits.iter();
    let shown: Vec<_> = shown
        .map(|l| (l.name.as_str(), l.used, l.strokes, l.low, l.out))
        .collect();
    let names = cases.map(|(used, ..)| used.to_string());
    let expected: Vec<_> = cases
        .iter()
        .zip(&names)
        .map(|((_, used, strokes, low, out), name)| (name.as_str(), *used, *strokes, *low, *out))
        .collect();
    assert_eq!(shown, expected);
}

#[test]
fn the_limits_have_short_names_and_their_reset() {
    let labels = [
        ("Current session", "Session"),
        ("Session", "Session"),
        ("Current week", "Week"),
        ("Weekly", "Week"),
        ("Monthly", "Month"),
        ("Rolling window", "Rolling"),
        ("Opus week", "Opus week"),
    ];
    let windows = labels.map(|(label, _)| window(label, 10.0, Some(HOUR)));
    let scene = scene(&[("alpha", &[plan("aster", &windows)])]);

    let limits = &scene.quota()[0].limits;
    let names: Vec<&str> = limits.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, labels.map(|(_, name)| name));
    assert_eq!(limits[0].resets_ms, Some(NOW + HOUR));
}

#[test]
fn the_meter_takes_the_tightest_limit_of_the_whole_login() {
    let of_a_model = |label: &str, used: f64| {
        let mut window = window(label, used, None);
        window["scope"] = json!("model");
        window
    };
    let scene = scene(&[(
        "alpha",
        &[
            plan(
                "aster",
                &[
                    window("Session", 40.0, None),
                    window("Weekly", 61.0, None),
                    of_a_model("Opus week", 97.0),
                ],
            ),
            plan(
                "birch",
                &[of_a_model("Large", 30.0), of_a_model("Small", 45.0)],
            ),
        ],
    )]);

    assert_eq!(lines(&scene.quota()), ["Aster: live 61", "Birch: live 45"]);
}

#[test]
fn a_plan_with_gauges_is_read_from_them() {
    let mut row = plan("aster", &[window("Today", 10.0, Some(HOUR))]);
    let reset = NOW + HOUR;
    row["plan_usage"] = json!({"kind": "windows", "gauges": [
        {"label": "day", "left_fraction": 0.0, "style": "red", "resets_at_ms": reset, "scope": "all"},
        {"label": "month", "left_fraction": 0.42, "style": "green", "scope": "all"},
        {"label": "top_tier", "left_fraction": 0.5, "style": "green", "scope": "top_tier",
         "title": "Large models"},
    ]});
    let scene = scene(&[("alpha", &[row])]);

    let block = &scene.quota()[0];
    let limits: Vec<_> = block
        .limits
        .iter()
        .map(|l| (l.name.as_str(), l.used, l.resets_ms))
        .collect();
    let expected = [
        ("Day", 100, Some(reset)),
        ("Month", 58, None),
        ("Large models", 50, None),
    ];
    assert_eq!(limits, expected);
    assert_eq!(block.used, Some(100));
}

#[test]
fn a_limit_is_gone_once_its_reset_has_passed() {
    let windows = [
        window("Session", 90.0, Some(5 * MINUTE)),
        window("Weekly", 30.0, Some(10 * MINUTE)),
    ];
    let scene = scene(&[("alpha", &[plan("aster", &windows)])]);
    assert_eq!(lines(&scene.quota()), ["Aster: live 90"]);

    // What the gateway has read since is not known here.
    offer(&scene.gateway, "alpha", &[silent("aster")]);
    scene.clock.advance(5 * MINUTE);
    assert_eq!(lines(&scene.quota()), ["Aster: live 30"]);

    scene.while_he(
        || (),
        "nothing is left to show",
        |blocks| lines(blocks) == ["Aster: none"],
    );
    assert!(scene.quota()[0].limits.is_empty());
}

// ---- the colour

#[test]
fn each_limit_and_each_login_says_how_tight_it_is() {
    use QuotaLevel::{Mid, Plain, Tight};
    let cases = [
        (0.0, Plain),
        (49.4, Plain),
        (49.6, Mid),
        (74.4, Mid),
        (74.6, Tight),
        (100.0, Tight),
    ];
    let windows = cases.map(|(used, _)| window(&format!("{used}"), used, Some(HOUR)));
    // A login is as tight as its tightest limit.
    let mid = [
        window("Session", 20.0, Some(HOUR)),
        window("Weekly", 60.0, Some(HOUR)),
    ];
    let providers = [
        plan("aster", &windows),
        plan("birch", &mid),
        plan("cedar", &[window("Weekly", 49.0, None)]),
    ];
    let scene = scene(&[("alpha", &providers)]);

    let blocks = scene.quota();
    let limits: Vec<QuotaLevel> = blocks[0].limits.iter().map(|l| l.level).collect();
    assert_eq!(limits, cases.map(|(_, level)| level));
    let logins: Vec<QuotaLevel> = blocks.iter().map(|b| b.level).collect();
    assert_eq!(logins, [Tight, Mid, Plain]);
}

#[test]
fn an_old_reading_has_no_colour() {
    let windows = [window("Weekly", 90.0, None)];
    let scene = scene(&[("alpha", &[plan("aster", &windows)])]);
    let levels = || {
        let block = scene.quota().remove(0);
        (block.level, block.limits[0].level, block.limits[0].low)
    };
    assert_eq!(levels(), (QuotaLevel::Tight, QuotaLevel::Tight, true));
    offer(&scene.gateway, "alpha", &[silent("aster")]);

    scene.clock.advance(15 * MINUTE + 1);

    // The bold stays.
    assert_eq!(levels(), (QuotaLevel::Plain, QuotaLevel::Plain, true));
}

// ---- whose a login is

/// A core with these bots beside the three, each on the login that is named with it.
fn on_logins(logins: &[(&str, f64)]) -> Scene {
    let of = |used| [plan("aster", &[window("Weekly", used, None)])];
    let offered: Vec<_> = logins.iter().map(|&(bot, used)| (bot, of(used))).collect();
    let offered: Vec<(&str, &[Value])> = offered.iter().map(|(b, p)| (*b, &p[..])).collect();
    let scene = scene_with(&offered, |state| {
        let known = ["alpha", "beta", "default"];
        let more = logins.iter().filter(|(bot, _)| !known.contains(bot));
        state
            .profiles
            .extend(more.map(|(bot, _)| profile(bot, None)));
    });
    scene.until("the answer of every bot", |b| {
        let names = b.iter().filter_map(|b| b.account.as_ref());
        names.flat_map(|a| a.split(", ")).count() == logins.len()
    });
    scene
}

#[test]
fn logins_that_are_told_apart_by_bots_give_their_faces_in_the_order_of_the_names() {
    let scene = on_logins(&[("alpha", 20.0), ("beta", 40.0), ("default", 20.0)]);

    let blocks = scene.quota();
    let faces =
        |bots: &[&str]| -> Vec<Face> { bots.iter().map(|id| scene.harness.bot(id).face).collect() };
    assert_eq!(blocks[0].account.as_deref(), Some("Alpha, Hermes"));
    assert_eq!(blocks[0].faces, faces(&["alpha", "default"]));
    assert_eq!(blocks[1].faces, faces(&["beta"]));
    assert_eq!((blocks[0].more_faces, blocks[1].more_faces), (0, 0));
}

#[test]
fn six_bots_show_all_their_faces_and_seven_show_five_and_a_number() {
    for (bots, faces, more) in [(6, 6, 0), (7, 5, 2), (9, 5, 4)] {
        let many = ["alpha", "beta", "c1", "c2", "c3", "c4", "c5", "c6", "c7"];
        let mut logins: Vec<(&str, f64)> = many[..bots].iter().map(|&b| (b, 20.0)).collect();
        logins.push(("default", 40.0));
        let scene = on_logins(&logins);

        let blocks = scene.quota();
        assert_eq!((blocks[0].faces.len(), blocks[0].more_faces), (faces, more));
        // The names are all told, also of those whose face is not shown.
        let names = blocks[0].account.as_deref().unwrap();
        assert_eq!(names.split(", ").count(), bots);
    }
}

#[test]
fn a_login_that_is_not_told_apart_by_bots_has_no_face() {
    let scene = scene(&[(
        "alpha",
        &[
            plan("aster", &[window("Weekly", 20.0, None)]),
            provider(
                "birch",
                json!({"accounts": [
                    account("a1", "Work", Some(10.0)),
                    account("a2", "Home", Some(20.0)),
                ]}),
            ),
        ],
    )]);

    for block in scene.quota() {
        assert_eq!(
            (block.faces, block.more_faces),
            (Vec::new(), 0),
            "{}",
            block.name
        );
    }
}

// ---- the age of a reading

#[test]
fn what_the_gateway_read_before_a_failed_read_is_old_until_it_expires() {
    let known = json!({"windows": [], "last_known": {
        "windows": [window("Weekly", 40.0, Some(9 * HOUR))],
        "as_of": iso(-95 * MINUTE), "expires_at": iso(10 * MINUTE),
        "reason": "failed", "retry_at": iso(MINUTE),
    }});
    let scene = scene(&[("alpha", &[provider("aster", known)])]);

    let block = &scene.quota()[0];
    let read_ms = NOW - 95 * MINUTE;
    assert_eq!(
        (block.state, block.used),
        (QuotaState::Old { read_ms }, Some(40))
    );

    scene.clock.advance(10 * MINUTE);
    assert_eq!(lines(&scene.quota()), ["Aster: none"]);
}

#[test]
fn a_reading_is_old_after_fifteen_minutes_and_the_shell_is_told() {
    let scene = scene(&[("alpha", &[plan("aster", &[window("Weekly", 40.0, None)])])]);
    offer(&scene.gateway, "alpha", &[silent("aster")]);
    scene.clock.advance(15 * MINUTE);
    assert_eq!(lines(&scene.quota()), ["Aster: live 40"]);

    scene.clock.advance(1);

    // Nothing is asked of the core here: it tells by itself.
    let old = QuotaState::Old { read_ms: NOW };
    wait_for("a push", || {
        let pushed = scene.harness.pushed_roster().and_then(|r| r.quota);
        pushed.is_some_and(|blocks| blocks[0].state == old)
    });
}

#[test]
fn an_answer_without_a_reading_does_not_take_the_last_one_away() {
    let scene = scene(&[("alpha", &[plan("aster", &[window("Weekly", 40.0, None)])])]);
    // Its own reading is too old for the gateway by now, so it says nothing and reads anew.
    offer(&scene.gateway, "alpha", &[silent("aster")]);
    scene.clock.advance(20 * MINUTE);
    let refresh = || scene.harness.core.refresh_quota();

    let before = scene.asks();
    scene.while_he(refresh, "some rounds", |b| {
        assert_eq!(lines(b), ["Aster: old 40"]);
        scene.asks() > before + 5
    });

    offer(
        &scene.gateway,
        "alpha",
        &[plan("aster", &[window("Weekly", 55.0, None)])],
    );
    scene.while_he(refresh, "the new reading", |b| {
        lines(b) == ["Aster: live 55"]
    });
}

// ---- the first read

#[test]
fn the_first_read_is_asked_for_again_until_it_is_there() {
    let scene = scene(&[("alpha", &[silent("aster")])]);
    assert_eq!(lines(&scene.quota()), ["Aster: reading"]);

    offer(
        &scene.gateway,
        "alpha",
        &[plan("aster", &[window("Weekly", 40.0, None)])],
    );
    let took = scene.until("a reading", |b| lines(b) == ["Aster: live 40"]);

    assert!((2 * SECOND..4 * SECOND).contains(&took), "{took}");
}

#[test]
fn a_provider_that_never_answers_has_no_reading_after_the_third_ask() {
    let scene = scene(&[("alpha", &[silent("aster")])]);

    let took = scene.until("the end of the wait", |b| lines(b) == ["Aster: none"]);

    assert!(took >= 7 * SECOND, "{took}");
    let asked = scene.asked();
    assert_eq!(asked.iter().filter(|bot| *bot == "alpha").count(), 3);
    // Later it is not waited for again.
    let before = scene.asks();
    let refresh = || scene.harness.core.refresh_quota();
    scene.while_he(refresh, "some rounds", |b| {
        assert_eq!(lines(b), ["Aster: none"]);
        scene.asks() > before + 3
    });
}

#[test]
fn a_provider_that_is_read_on_demand_is_asked_for_that() {
    let on_demand = |slug| provider(slug, json!({"on_demand": true}));
    let read = |slug, usage: Value| {
        let mut row = provider(slug, usage);
        row["usage"]["on_demand"] = json!(true);
        row
    };
    let answer = json!([
        read("aster", json!({"windows": [window("Monthly", 25.0, None)]})),
        read("birch", json!({"unavailable": true})),
    ]);
    let scene = scene_with(
        &[("alpha", &[on_demand("aster"), on_demand("birch")])],
        |s| {
            s.picker_usage.insert("alpha".into(), answer);
        },
    );
    assert_eq!(lines(&scene.quota()), ["Aster: reading", "Birch: reading"]);

    // The one that was read in vain is not waited for.
    let took = scene.until("the numbers", |b| {
        lines(b) == ["Aster: live 25", "Birch: none"]
    });

    assert!(took < 4 * SECOND, "{took}");
    // A provider that is not shown is not read either.
    let arrived = scene.gateway.arrived();
    let mut asks = arrived.iter().filter(|(method, _)| method == ASK);
    assert!(asks.all(|(_, params)| params["explicit_only"] == true));
}

#[test]
fn nothing_is_read_on_demand_for_a_provider_that_does_not_say_so() {
    let scene = scene(&[("alpha", &[silent("aster")])]);

    scene.until("the end of the wait", |b| lines(b) == ["Aster: none"]);

    let arrived = scene.gateway.arrived();
    let mut asks = arrived.iter().filter(|(method, _)| method == ASK);
    assert!(asks.all(|(_, params)| params["picker_usage"] != true));
}

// ---- which providers

#[test]
fn a_provider_of_his_own_or_without_a_sign_in_is_left_out() {
    let mut own = plan("own", &[window("Weekly", 10.0, None)]);
    own["is_user_defined"] = json!(true);
    let mut out = silent("out");
    out["authenticated"] = json!(false);
    let mut signed_in = silent("cedar");
    signed_in["authenticated"] = json!(true);
    let presets = silent("moa");
    let scene = scene(&[("alpha", &[presets, own, out, signed_in])]);

    assert_eq!(lines(&scene.quota()), ["Cedar: reading"]);
}

#[test]
fn a_usage_that_cannot_be_read_leaves_the_models_alone() {
    let odd = provider("aster", json!({"windows": "many"}));
    let scene = scene(&[("alpha", &[odd])]);

    assert_eq!(lines(&scene.quota()), ["Aster: reading"]);
    let core = &scene.harness.core;
    let list = core.models(String::new(), Some("alpha".into()), None, true, None);
    assert_eq!(list.groups[0].models[0].name, "aster-large");
}

#[test]
fn those_with_a_reading_come_first_in_the_order_of_the_gateway() {
    let of = |used| [window("Weekly", used, None)];
    let scene = scene(&[
        (
            "alpha",
            &[silent("aster"), plan("birch", &of(10.0)), silent("cedar")],
        ),
        ("beta", &[plan("dune", &of(90.0)), plan("cedar", &of(50.0))]),
    ]);
    let order =
        |blocks: &[QuotaBlock]| -> Vec<String> { blocks.iter().map(|b| b.name.clone()).collect() };
    let expected = ["Birch", "Cedar", "Dune", "Aster"];
    assert_eq!(order(&scene.quota()), expected);

    // Other numbers move nothing.
    let changed = [silent("aster"), plan("birch", &of(95.0)), silent("cedar")];
    offer(&scene.gateway, "alpha", &changed);
    scene.until("other numbers", |b| b[0].used == Some(95));
    assert_eq!(order(&scene.quota()), expected);
}

// ---- several bots and several logins

#[test]
fn two_bots_on_one_login_are_one_block_with_the_higher_use() {
    let of = |session, week, late| {
        [
            window("Session", session, Some(HOUR + late)),
            window("Weekly", week, Some(30 * HOUR + late)),
        ]
    };
    let scene = scene(&[
        ("alpha", &[plan("aster", &of(30.0, 62.0, 0))]),
        ("beta", &[plan("aster", &of(35.0, 60.0, 50 * SECOND))]),
    ]);

    let blocks = scene.quota();
    assert_eq!(lines(&blocks), ["Aster: live 62"]);
    let used: Vec<u32> = blocks[0].limits.iter().map(|l| l.used).collect();
    assert_eq!(used, [35, 62]);
}

#[test]
fn two_logins_of_one_provider_say_whose_they_are() {
    let of = |resets_in| [window("Weekly", 20.0, Some(resets_in))];
    let scene = scene(&[
        ("alpha", &[plan("aster", &of(HOUR))]),
        ("beta", &[plan("aster", &of(HOUR + 3 * MINUTE))]),
        ("default", &[plan("aster", &of(HOUR + 20 * SECOND))]),
    ]);

    let blocks = scene.quota();
    assert_eq!(
        lines(&blocks),
        ["Aster · Alpha, Hermes: live 20", "Aster · Beta: live 20"]
    );
    assert_ne!(blocks[0].id, blocks[1].id);
}

#[test]
fn without_a_reset_only_equal_numbers_are_one_login() {
    let of = |used| [window("Weekly", used, None)];
    let scene = scene(&[
        (
            "alpha",
            &[plan("aster", &of(20.0)), plan("birch", &of(5.0))],
        ),
        ("beta", &[plan("aster", &of(21.0)), plan("birch", &of(5.0))]),
    ]);

    let expected = [
        "Aster · Alpha: live 20",
        "Aster · Beta: live 21",
        "Birch: live 5",
    ];
    assert_eq!(lines(&scene.quota()), expected);
}

fn account(id: &str, label: &str, used: Option<f64>) -> Value {
    let windows: Vec<Value> = used
        .map(|used| window("Weekly", used, None))
        .into_iter()
        .collect();
    let state = if used.is_some() { "ready" } else { "unknown" };
    json!({"id": id, "label": label, "windows": windows, "state": state})
}

#[test]
fn accounts_are_one_block_for_each_id_over_all_bots() {
    let of = |accounts: &[Value]| [provider("aster", json!({"accounts": accounts}))];
    let first = [
        account("a1", "Work", Some(10.0)),
        account("a2", "ASTER_API_KEY_2", Some(20.0)),
        account("a3", "", Some(30.0)),
    ];
    let second = [
        account("a3", "", Some(30.0)),
        account("a1", "Work", Some(10.0)),
    ];
    let scene = scene(&[("alpha", &of(&first)), ("beta", &of(&second))]);

    let expected = [
        "Aster · Work: live 10",
        "Aster · Account 2: live 20",
        "Aster · Account 3: live 30",
    ];
    assert_eq!(lines(&scene.quota()), expected);
}

#[test]
fn a_provider_without_a_reading_shows_once_and_only_when_no_bot_has_one() {
    let known = plan("birch", &[window("Weekly", 20.0, None)]);
    let scene = scene(&[
        ("alpha", &[silent("aster"), silent("birch")]),
        ("beta", &[silent("aster"), known]),
    ]);

    assert_eq!(lines(&scene.quota()), ["Birch: live 20", "Aster: reading"]);
    scene.until("the end of the wait", |b| {
        lines(b) == ["Birch: live 20", "Aster: none"]
    });
}

#[test]
fn a_limited_login_without_numbers_says_so_until_it_is_over() {
    let mut row = silent("aster");
    row["limit"] = json!({"scope": "account", "resets_at": iso(30 * MINUTE)});
    let mut some_models = silent("birch");
    some_models["limit"] = json!({"scope": "models", "models": {"birch-large": iso(HOUR)}});
    let mut with_numbers = plan("cedar", &[window("Weekly", 100.0, None)]);
    with_numbers["limit"] = json!({"scope": "account", "resets_at": iso(30 * MINUTE)});
    let scene = scene(&[("alpha", &[row, some_models, with_numbers])]);
    scene.until("the end of the wait", |b| {
        state_of(b, "Aster") == QuotaState::None
    });

    let note = |name: &str| {
        let block = scene.quota().into_iter().find(|b| b.name == name).unwrap();
        (block.note, block.note_until_ms)
    };
    let limited = (Some("Limited".to_string()), Some(NOW + 30 * MINUTE));
    assert_eq!(note("Aster"), limited);
    assert_eq!(note("Birch"), (None, None));
    assert_eq!(note("Cedar"), (None, None));

    scene.clock.advance(30 * MINUTE);
    assert_eq!(note("Aster"), (None, None));
}

// ---- when it asks, and whom

#[test]
fn after_the_first_round_only_the_fewest_bots_are_asked() {
    let of = |slug, used| plan(slug, &[window("Weekly", used, Some(30 * HOUR))]);
    // One bot has both, in the middle: the first in line would need a second one.
    let scene = scene(&[
        ("alpha", &[of("aster", 10.0)]),
        ("beta", &[of("aster", 10.0), of("birch", 20.0)]),
        ("default", &[of("birch", 20.0)]),
    ]);
    let refresh = || scene.harness.core.refresh_quota();
    for used in [15.0, 25.0] {
        let both = [of("aster", used), of("birch", used + 5.0)];
        offer(&scene.gateway, "beta", &both);
        let shown = used as u32;
        let new = [
            format!("Aster: live {shown}"),
            format!("Birch: live {}", shown + 5),
        ];
        scene.while_he(refresh, "the new numbers", |b| lines(b) == new);
    }

    let later = scene.asked().split_off(FIRST_ASKS);
    assert!(later.iter().all(|bot| bot == "beta"), "{later:?}");
}

#[test]
fn a_bot_that_is_not_asked_any_more_does_not_split_its_login() {
    let of = |session: Option<i64>, used| {
        [
            window("Session", used, session),
            window("Weekly", 50.0, Some(40 * HOUR)),
        ]
    };
    let before = [plan("aster", &of(Some(10 * MINUTE), 10.0))];
    let scene = scene(&[("alpha", &before), ("beta", &before)]);
    // The session began anew, and only one of the bots is asked.
    offer(
        &scene.gateway,
        "alpha",
        &[plan("aster", &of(Some(5 * HOUR), 1.0))],
    );
    scene.clock.advance(11 * MINUTE);

    scene.until("the new session", |b| {
        b[0].limits.first().is_some_and(|l| l.used == 1)
    });

    assert_eq!(lines(&scene.quota()), ["Aster: live 50"]);
}

#[test]
fn it_asks_every_two_minutes_at_most_and_only_when_there_is_a_reason() {
    let of = |used| [plan("aster", &[window("Weekly", used, None)])];
    let scene = scene(&[("alpha", &of(10.0))]);
    open(&scene.harness, SESSION);
    let core = scene.harness.core.clone();
    let end_a_turn = || {
        let say = |kind, payload| scene.gateway.event(Some(SESSION), kind, payload);
        say("message.start", json!({"turn_id": "t1"}));
        say(
            "message.complete",
            json!({"turn_id": "t1", "text": "Done."}),
        );
    };
    let refresh = || core.refresh_quota();
    let wake = || core.wake();
    let reasons: [&dyn Fn(); 3] = [&refresh, &wake, &end_a_turn];
    let mut used = 20;
    for reason in reasons {
        offer(&scene.gateway, "alpha", &of(f64::from(used)));
        // The second ask of the round before may bring the first of these numbers.
        scene.while_he(reason, "the new number", |b| b[0].used == Some(used));
        offer(&scene.gateway, "alpha", &of(f64::from(used + 1)));
        scene.while_he(reason, "the one after it", |b| b[0].used == Some(used + 1));
        used += 2;
    }

    // However often there is a reason: two asks for each round, and the end of the one before.
    let (began_ms, before) = (scene.clock.now_ms(), scene.asks());
    let all = || {
        refresh();
        wake();
    };
    scene.while_he(all, "ten minutes", |_| {
        scene.clock.now_ms() - began_ms >= 10 * MINUTE
    });
    let asks = scene.asks() - before;
    assert!(asks <= 2 * 6 + 1, "{asks}");

    // Time alone is no reason. What was asked for up to here is over first.
    open(&scene.harness, "atlas-1");
    scene.clock.advance(MINUTE);
    wait_for("the end of the round", || {
        (scene.asks() as usize - FIRST_ASKS) % 2 == 1
    });
    let before = scene.asks();
    // In steps: the answer to the last ask may still be on its way.
    wait_for("an old reading", || {
        scene.clock.advance(MINUTE);
        let pushed = scene.harness.pushed_roster().and_then(|r| r.quota);
        pushed.is_some_and(|b| matches!(b[0].state, QuotaState::Old { .. }))
    });
    open(&scene.harness, "atlas-2");
    assert_eq!(scene.asks(), before);
}

#[test]
fn it_asks_one_bot_at_a_time_and_holds_up_nothing_else() {
    let of = |resets_in| [plan("aster", &[window("Weekly", 10.0, Some(resets_in))])];
    let scene = scene(&[("alpha", &of(HOUR)), ("beta", &of(2 * HOUR))]);
    assert_eq!(scene.asked().len(), FIRST_ASKS);
    let mut state = scene.gateway.state.lock().unwrap();
    state.holding.push(ASK.into());
    drop(state);

    scene.clock.advance(3 * SECOND);

    assert_eq!(scene.gateway.called(ASK)["profile"], "alpha");
    // While that answer is awaited the other bot is not asked, and a chat opens as always.
    open(&scene.harness, SESSION);
    assert_eq!(scene.asked(), [""; 0]);
    scene.gateway.release();
    assert_eq!(scene.gateway.called(ASK)["profile"], "beta");
}

#[test]
fn a_reading_of_the_quota_leaves_the_model_list_as_it_is() {
    let of = |slug, used| plan(slug, &[window("Weekly", used, None)]);
    let scene = scene(&[("alpha", &[of("aster", 10.0)])]);
    offer(
        &scene.gateway,
        "alpha",
        &[of("aster", 20.0), of("birch", 30.0)],
    );

    scene.until("the new numbers", |b| b.len() == 2);

    let core = &scene.harness.core;
    let list = core.models(String::new(), Some("alpha".into()), None, true, None);
    assert_eq!(list.groups.len(), 1);
}

#[test]
fn a_new_connection_asks_every_bot_again() {
    let of = |used| [plan("aster", &[window("Weekly", used, Some(30 * HOUR))])];
    let scene = scene(&[("alpha", &of(10.0)), ("beta", &of(10.0))]);
    // Only the first bot is asked before that.
    offer(&scene.gateway, "beta", &of(40.0));

    scene.gateway.drop_clients();

    scene.until("the number of the other bot", |b| {
        lines(b) == ["Aster: live 40"]
    });
}

#[test]
fn a_new_bot_makes_the_next_reading_ask_every_bot() {
    let of = |slug, used| plan(slug, &[window("Weekly", used, None)]);
    let scene = scene(&[("alpha", &[of("aster", 10.0)])]);
    offer(&scene.gateway, "gamma", &[of("birch", 30.0)]);
    let gamma = profile("gamma", None);
    scene.gateway.state.lock().unwrap().profiles.push(gamma);
    wait_for_listing(&scene.gateway);
    wait_for("the new bot", || scene.harness.roster().bots.len() > 3);

    let refresh = || scene.harness.core.refresh_quota();
    scene.while_he(refresh, "its provider", |b| {
        lines(b) == ["Aster: live 10", "Birch: live 30"]
    });
}

// ---- the fixture

#[test]
fn the_fixture_shows_every_state() {
    let h = harness();
    let blocks = h.roster().quota.unwrap();
    let has = |state: fn(&QuotaBlock) -> bool| blocks.iter().any(state);

    assert!(has(|b| b.state == QuotaState::Live && b.account.is_some()));
    assert!(has(|b| matches!(b.state, QuotaState::Old { .. })));
    assert!(has(|b| b.state == QuotaState::Reading));
    assert!(has(|b| b.state == QuotaState::None && b.note.is_none()));
    assert!(has(|b| b.note.is_some() && b.note_until_ms.is_some()));
    assert!(has(|b| b.limits.iter().any(|l| l.low && !l.out)));
    assert!(has(|b| b.limits.iter().any(|l| l.out)));
    for level in [QuotaLevel::Plain, QuotaLevel::Mid, QuotaLevel::Tight] {
        assert!(
            blocks
                .iter()
                .any(|b| b.limits.iter().any(|l| l.level == level))
        );
    }
    // A provider with two logins that bots tell apart: one with many bots, one with one.
    assert!(has(|b| b.more_faces > 0));
    assert!(blocks.iter().any(|b| b.faces.len() == 1 && {
        blocks
            .iter()
            .any(|other| other.name == b.name && other.more_faces > 0)
    }));

    // It stays so however long a demo runs, as he opens the tally.
    h.advance(HOUR);
    h.core.refresh_quota();
    let states = |blocks: &[QuotaBlock]| lines(blocks);
    assert_eq!(states(&h.roster().quota.unwrap()), states(&blocks));
}
