//! The model list: what the official picker of the gateway offers for a bot, in its order.

use std::collections::HashMap;

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, State, runs};
use crate::support::scene::*;
use ortzi_core::{Effort, ModelList, ModelPrefs, ModelPrice, PlaceRef};
use serde_json::{Value, json};

const SESSION: &str = "slow";

/// Ortzi's gateway where `alpha` has these providers and uses `model` of `provider`.
fn offering(providers: Value, provider: &str, model: &str) -> State {
    let mut state = state(SESSION);
    let options = json!({"providers": providers, "provider": provider, "model": model});
    state.options.insert("alpha".into(), options);
    state
}

/// An open session of `alpha`, on a gateway whose models are known.
fn choosing(gateway: &FakeGateway) -> Harness {
    let harness = opened(gateway, SESSION);
    wait_for("the models", || {
        !of_bot(&harness, "alpha").groups.is_empty()
    });
    harness
}

fn of_bot(harness: &Harness, bot: &str) -> ModelList {
    harness
        .core
        .models(String::new(), Some(bot.to_string()), None, true, None)
}

fn names(list: &ModelList) -> Vec<&str> {
    let models = list.groups.iter().flat_map(|g| &g.models);
    models.map(|m| m.name.as_str()).collect()
}

/// The providers of a list, each with the names under it.
fn grouped(list: &ModelList) -> Vec<(&str, Vec<&str>)> {
    let named = list.groups.iter().map(|g| {
        let names = g.models.iter().map(|m| m.name.as_str());
        (g.provider.as_str(), names.collect())
    });
    named.collect()
}

/// `m00`, `m01`, and so on.
fn numbered(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("m{n:02}")).collect()
}

#[test]
fn only_what_he_set_up_shows_in_the_order_of_the_gateway() {
    let providers = json!([
        {"slug": "zed", "name": "Zed", "models": [
            "zeta", "alpha-1", "alpha-1-fast", "alpha-1-900k", "alpha-1-20260101",
            "beta-20260101", "gamma-fast",
        ]},
        {"slug": "found", "name": "Found by itself", "ambient": true, "models": ["ambient-1"]},
        {"slug": "amp", "name": "Amp", "models": ["delta"]},
    ]);
    let gateway = FakeGateway::start(offering(providers, "zed", "zeta"));
    let harness = choosing(&gateway);

    let list = of_bot(&harness, "alpha");

    // A fast one, a large one and a dated one are settings of their model, not models.
    let expected = ["zeta", "alpha-1", "beta-20260101", "gamma-fast", "delta"];
    assert_eq!(names(&list), expected);
    let groups: Vec<_> = list.groups.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(groups, ["zed", "amp"]);
}

#[test]
fn every_model_of_a_long_provider_is_listed_and_found() {
    let providers = json!([
        {"slug": "many", "name": "Many", "models": numbered(60)},
        {"slug": "route", "name": "Route", "models": ["lab/a", "lab/b", "lab/c"],
         "featured_models": ["lab/b"]},
    ]);
    let gateway = FakeGateway::start(offering(providers, "many", "m00"));
    let harness = choosing(&gateway);

    let list = of_bot(&harness, "alpha");

    let mut expected = numbered(60);
    expected.extend(["lab/a", "lab/b", "lab/c"].map(String::from));
    assert_eq!(names(&list), expected);
    let search = |query: &str| {
        let found = harness
            .core
            .models(query.to_string(), Some("alpha".into()), None, false, None);
        let found = names(&found).into_iter().map(String::from);
        found.collect::<Vec<_>>()
    };
    assert_eq!(search("m55"), ["m55"]);
    assert_eq!(search("lab/c"), ["lab/c"]);
}

#[test]
fn a_search_is_under_the_providers_of_the_list_in_their_order() {
    let providers = json!([
        {"slug": "zed", "name": "Zed", "models": ["sonnet", "opus-2"]},
        {"slug": "bare", "name": "Bare", "models": ["haiku"]},
        {"slug": "amp", "name": "Amp", "models": ["opus-1"]},
    ]);
    // The bot uses a model that the gateway does not list.
    let gateway = FakeGateway::start(offering(providers, "zed", "my-own"));
    let harness = choosing(&gateway);
    let search = |query: &str, all: bool| {
        let bot = Some("alpha".into());
        harness.core.models(query.into(), bot, None, all, None)
    };

    // A provider with no match is not there. In "Edit list" the search is the same.
    let expected = [("Zed", vec!["opus-2"]), ("Amp", vec!["opus-1"])];
    assert_eq!(grouped(&search("opus", false)), expected);
    assert_eq!(grouped(&search("opus", true)), expected);
    // Its one match came after those of the others, and its provider stays in its place.
    let expected = [("Zed", vec!["my-own"]), ("Amp", vec!["opus-1"])];
    assert_eq!(grouped(&search("m", false)), expected);
    // The provider's name finds its models.
    assert_eq!(grouped(&search("amp", false)), [("Amp", vec!["opus-1"])]);
}

#[test]
fn the_model_that_the_bot_uses_is_always_in_its_list() {
    let providers = json!([
        {"slug": "many", "name": "Many", "models": numbered(60)},
        {"slug": "quick", "name": "Quick", "models": ["one", "one-fast"]},
    ]);
    let listed = |provider: &str, model: &str| {
        let gateway = FakeGateway::start(offering(providers.clone(), provider, model));
        let harness = choosing(&gateway);
        let list = of_bot(&harness, "alpha");
        let ids = list.groups.iter().flat_map(|g| &g.models);
        ids.map(|m| m.id.clone()).collect::<Vec<_>>()
    };

    // A variant that he chose.
    assert_eq!(
        listed("quick", "one-fast")[60..],
        ["quick/one", "quick/one-fast"]
    );
    // One that the gateway does not list.
    assert_eq!(listed("quick", "my-own")[60], "quick/my-own");
}

#[test]
fn each_bot_has_the_models_of_its_own_profile() {
    let providers = json!([{"slug": "mine", "name": "Mine", "models": ["for-alpha"]}]);
    let mut state = offering(providers, "mine", "for-alpha");
    let other = json!({
        "providers": [{"slug": "theirs", "name": "Theirs", "models": ["for-beta"]}],
        "provider": "theirs",
        "model": "for-beta",
    });
    state.options.insert("beta".into(), other);
    let gateway = FakeGateway::start(state);
    let harness = choosing(&gateway);

    assert_eq!(names(&of_bot(&harness, "alpha")), ["for-alpha"]);
    assert_eq!(names(&of_bot(&harness, "beta")), ["for-beta"]);
    // A conversation has the models of its bot, and the one that it uses itself.
    let list = harness
        .core
        .models(String::new(), None, Some(SESSION.into()), false, None);
    assert_eq!(names(&list), ["for-alpha", "fake-model"]);
}

#[test]
fn the_list_of_a_session_holds_the_model_that_the_session_uses() {
    let providers = json!([{"slug": "many", "name": "Many", "models": numbered(60)}]);
    let gateway = FakeGateway::start(offering(providers, "many", "m00"));
    let harness = choosing(&gateway);

    // Another client chose a model that the usual list leaves out.
    let info = json!({"model": "m55", "provider": "many"});
    gateway.event(Some(SESSION), "session.info", info);
    wait_for("the model of the session", || {
        harness.conversation(SESSION).composer.model_name == "m55"
    });

    let of_session = harness
        .core
        .models(String::new(), None, Some(SESSION.into()), false, None);
    assert_eq!(names(&of_session).last(), Some(&"m55"));
    let of_draft = harness
        .core
        .models(String::new(), Some("alpha".into()), None, false, None);
    assert!(!names(&of_draft).contains(&"m55"));
}

#[test]
fn a_model_carries_the_price_that_the_gateway_says() {
    let providers = json!([{"slug": "paid", "name": "Paid", "models": ["dear", "unknown"],
        "pricing": {"dear": {"input": "$3.00", "output": "$15.00", "cache": null,
                             "free": false}}}]);
    let gateway = FakeGateway::start(offering(providers, "paid", "dear"));
    let harness = choosing(&gateway);

    let list = of_bot(&harness, "alpha");

    let prices: Vec<_> = list.groups[0].models.iter().map(|m| &m.price).collect();
    let dear = ModelPrice {
        input: "$3.00".to_string(),
        output: "$15.00".to_string(),
        free: false,
    };
    assert_eq!(prices, [&Some(dear), &None]);
}

/// A row of the gateway's usage: a model that sessions of a bot talked with.
fn used(provider: &str, model: &str) -> Value {
    json!({"model": model, "provider": provider, "input_tokens": 900, "output_tokens": 100,
           "avg_tokens_per_session": 1000.0, "sessions": 1})
}

/// A row for a model that only did errands, such as naming sessions. Nobody chose it.
fn aside(provider: &str, model: &str) -> Value {
    json!({"model": model, "provider": provider, "input_tokens": 900, "output_tokens": 100,
           "avg_tokens_per_session": 0, "sessions": 1})
}

/// `alpha` is offered five models of each of two providers, and `beta` one of another.
fn two_providers() -> State {
    let providers = json!([
        {"slug": "zed", "name": "Zed", "models": ["a1", "a2", "a3", "a4", "a5"]},
        {"slug": "amp", "name": "Amp", "models": ["b1", "b2", "b3", "b4", "b5"]},
    ]);
    let mut state = offering(providers, "zed", "a1");
    let other = json!({
        "providers": [{"slug": "theirs", "name": "Theirs", "models": ["for-beta"]}],
        "provider": "theirs",
        "model": "for-beta",
    });
    state.options.insert("beta".into(), other);
    state
}

/// The names in the list of a draft of `alpha`, as the selector shows it.
fn shown(harness: &Harness) -> Vec<String> {
    let list = harness
        .core
        .models(String::new(), Some("alpha".into()), None, false, None);
    names(&list).into_iter().map(String::from).collect()
}

fn keeping(ids: &[&str]) -> ModelPrefs {
    ModelPrefs {
        kept: Some(ids.iter().map(|id| id.to_string()).collect()),
        efforts: HashMap::new(),
    }
}

fn remembering(efforts: &[(&str, Effort)]) -> ModelPrefs {
    ModelPrefs {
        kept: None,
        efforts: efforts.iter().map(|(id, e)| (id.to_string(), *e)).collect(),
    }
}

#[test]
fn the_first_list_holds_what_he_chose_on_the_gateway_lately() {
    let mut state = two_providers();
    let rows = json!([
        used("zed", "a4"),
        aside("zed", "a5"),
        used("gone", "retired")
    ]);
    state.used.insert("alpha".into(), rows);
    state.used.insert("beta".into(), json!([used("amp", "b5")]));
    let gateway = FakeGateway::start(state);
    let harness = choosing(&gateway);

    assert_eq!(shown(&harness), ["a4", "b5"]);
    assert_eq!(shown(&harness), ["a4", "b5"]);
    // Once for each profile, however often the list is looked at.
    let seen = gateway.state.lock().unwrap().seen.clone();
    let asked = seen
        .iter()
        .filter(|r| r.starts_with("get /api/analytics/models"));
    let asked: Vec<_> = asked.collect();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert!(asked.iter().all(|r| r.contains("days=90")), "{asked:?}");
}

#[test]
fn with_no_use_the_first_list_is_the_first_three_of_each_provider() {
    let gateway = FakeGateway::start(two_providers());
    let harness = choosing(&gateway);

    assert_eq!(shown(&harness), ["a1", "a2", "a3", "b1", "b2", "b3"]);
}

#[test]
fn the_list_that_he_keeps_holds_those_and_the_model_of_the_conversation() {
    let gateway = FakeGateway::start(two_providers());
    let harness = choosing(&gateway);
    let core = &harness.core;

    core.set_model_prefs(keeping(&["zed/a5", "amp/b4"]))
        .unwrap();

    assert_eq!(shown(&harness), ["a5", "b4"]);
    let of_session = core.models(String::new(), None, Some(SESSION.into()), false, None);
    assert_eq!(names(&of_session), ["a5", "b4", "fake-model"]);
    // Everything of this bot, and nothing of another.
    let all = of_bot(&harness, "alpha");
    let expected = ["a1", "a2", "a3", "a4", "a5", "b1", "b2", "b3", "b4", "b5"];
    assert_eq!(names(&all), expected);
    let found = core.models("a2".into(), Some("alpha".into()), None, false, None);
    let found = found.groups.iter().flat_map(|g| &g.models);
    let found: Vec<_> = found.map(|m| (&*m.name, m.kept)).collect();
    assert_eq!(found, [("a2", false)]);
}

#[test]
fn the_first_change_of_the_list_makes_it_his_own_and_the_shell_is_told() {
    let mut state = two_providers();
    state
        .used
        .insert("alpha".into(), json!([used("zed", "a4")]));
    let gateway = FakeGateway::start(state);
    let harness = choosing(&gateway);

    harness.core.keep_model("amp/b2".into(), true).unwrap();

    assert_eq!(shown(&harness), ["a4", "b2"]);
    wait_for("the list to store", || {
        harness.stored_prefs() == Some(keeping(&["zed/a4", "amp/b2"]))
    });
}

#[test]
fn a_model_brings_back_the_effort_that_he_used_with_it() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let core = &harness.core;

    core.set_effort(SESSION.into(), Effort::Low).unwrap();
    gateway.called("session.mutate");
    core.set_model(SESSION.into(), "custom/other-model".into())
        .unwrap();
    gateway.called("session.mutate");
    core.set_effort(SESSION.into(), Effort::Max).unwrap();
    gateway.called("session.mutate");
    core.set_model(SESSION.into(), "custom/fake-model".into())
        .unwrap();

    // The model and its effort are one change: the gateway takes both or none.
    let sent = gateway.called("session.mutate");
    assert_eq!(sent["operation"], "model");
    let payload = json!({"model": "fake-model", "provider": "custom", "reasoning": "low"});
    assert_eq!(sent["payload"], payload);
    assert_eq!(harness.conversation(SESSION).composer.effort, Effort::Low);
    let efforts = remembering(&[
        ("custom/fake-model", Effort::Low),
        ("custom/other-model", Effort::Max),
    ]);
    wait_for("the efforts to store", || {
        harness.stored_prefs().as_ref() == Some(&efforts)
    });
}

#[test]
fn a_model_with_no_effort_of_his_gets_the_nearest_that_it_offers() {
    let providers = json!([{"slug": "custom", "name": "Custom",
    "models": ["fake-model", "two", "plain"],
    "capabilities": {
        "two": {"reasoning": true, "reasoning_efforts": ["low", "high"],
                "can_disable_reasoning": false},
        "plain": {"reasoning": false},
    }}]);
    let gateway = FakeGateway::start(offering(providers, "custom", "fake-model"));
    let harness = switching(&gateway);
    let info = json!({"reasoning_effort": "medium"});
    gateway.event(Some(SESSION), "session.info", info);
    wait_for("the effort of the session", || {
        harness.conversation(SESSION).composer.effort == Effort::Medium
    });
    let sent = |model: &str| {
        harness
            .core
            .set_model(SESSION.into(), model.into())
            .unwrap();
        gateway.called("session.mutate")["payload"].clone()
    };

    // `low` and `high` are as near to `medium`: the lower one.
    assert_eq!(sent("custom/two")["reasoning"], "low");
    assert_eq!(sent("custom/plain").get("reasoning"), None);
}

#[test]
fn a_choice_of_effort_during_a_turn_is_not_undone_by_the_model_chosen_before_it() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let info = |payload| gateway.event(Some(SESSION), "session.info", payload);
    info(json!({"running": true, "reasoning_effort": "medium"}));
    wait_for("the turn", || {
        harness.conversation(SESSION).composer.effort == Effort::Medium
    });
    let core = &harness.core;

    core.set_model(SESSION.into(), "custom/other-model".into())
        .unwrap();
    gateway.called("session.mutate");
    core.set_effort(SESSION.into(), Effort::Max).unwrap();
    gateway.called("session.mutate");
    info(json!({"running": false}));

    let again = [(); 2].map(|_| gateway.called("session.mutate"));
    let model = again.iter().find(|s| s["operation"] == "model").unwrap();
    assert_eq!(model["payload"]["reasoning"], "max");
}

#[test]
fn a_new_session_starts_with_the_effort_that_its_model_remembers() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let core = &harness.core;
    core.set_model_prefs(remembering(&[("custom/fake-model", Effort::Low)]))
        .unwrap();
    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    };

    assert_eq!(
        core.draft(place.clone()).unwrap().composer.effort,
        Effort::Low
    );
    core.create_session(place, "Go.".into(), None, None, None)
        .unwrap();

    assert_eq!(gateway.called("session.create")["reasoning"], "low");
}

#[test]
fn a_model_and_an_effort_chosen_for_a_new_session_are_remembered() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    };

    let model = Some("custom/fake-model".into());
    harness
        .core
        .create_session(place, "Go.".into(), model, Some(Effort::Low), None)
        .unwrap();

    let stored = harness.stored_prefs().expect("the prefs to store");
    assert_eq!(stored.efforts.get("custom/fake-model"), Some(&Effort::Low));
}

/// The default endpoint and a named one that offer the same model, as `model.options` says it.
fn shared() -> State {
    let providers = json!([
        {"slug": "custom", "name": "Custom endpoint", "source": "model-config",
         "models": ["fake-model", "only-default"], "aliases": ["custom"]},
        {"slug": "second", "name": "second", "source": "user-config",
         "models": ["fake-model"], "aliases": ["custom:second", "second"]},
    ]);
    offering(providers, "custom", "fake-model")
}

/// `state`, where `session.resume` says that the session runs `fake-model` of this provider.
fn running(mut state: State, provider: &str) -> State {
    let answer = json!({
        "session_id": SESSION, "prompts": [], "revision": 1, "execution_generation": 1,
        "info": {"model": "fake-model", "provider": provider, "reasoning_effort": ""},
    });
    state.answers.insert("session.resume".into(), answer);
    state
}

fn wait_for_model(harness: &Harness, id: &str) {
    wait_for(id, || harness.conversation(SESSION).composer.model_id == id);
}

#[test]
fn the_provider_shown_is_the_one_that_the_gateway_names_in_any_spelling() {
    let gateway = FakeGateway::start(running(shared(), "custom:second"));
    let harness = switching(&gateway);
    wait_for_model(&harness, "second/fake-model");

    // A model that the named provider does not list is not one of another provider.
    let info = json!({"model": "only-default", "provider": "custom:second"});
    gateway.event(Some(SESSION), "session.info", info);
    wait_for_model(&harness, "only-default");
}

#[test]
fn a_provider_that_changes_is_shown_when_the_model_keeps_its_name() {
    let gateway = FakeGateway::start(shared());
    let harness = switching(&gateway);
    wait_for_model(&harness, "custom/fake-model");

    let info = json!({"model": "fake-model", "provider": "second"});
    gateway.event(Some(SESSION), "session.info", info);

    wait_for_model(&harness, "second/fake-model");
}

#[test]
fn a_pick_that_the_gateway_did_not_follow_shows_the_provider_in_use() {
    // Hermes takes a change to `custom` for the named provider, and stays on it.
    let gateway = FakeGateway::start(running(shared(), "custom:second"));
    let harness = switching(&gateway);
    wait_for_model(&harness, "second/fake-model");

    harness
        .core
        .set_model(SESSION.into(), "custom/fake-model".into())
        .unwrap();

    assert_eq!(
        gateway.called("session.mutate")["payload"]["provider"],
        "custom"
    );
    wait_for_model(&harness, "second/fake-model");
}

#[test]
fn another_model_of_the_default_endpoint_is_asked_for_without_its_provider() {
    // By the name `custom` the gateway would take the session to the named provider.
    let gateway = FakeGateway::start(shared());
    let harness = switching(&gateway);
    wait_for_model(&harness, "custom/fake-model");

    harness
        .core
        .set_model(SESSION.into(), "custom/only-default".into())
        .unwrap();

    let payload = gateway.called("session.mutate")["payload"].clone();
    assert_eq!(payload["model"], "only-default");
    assert_eq!(payload.get("provider"), None);
}

#[test]
fn a_pick_of_the_model_that_runs_sends_no_model_change() {
    // A request for a model that a named provider offers too takes the session there.
    let gateway = FakeGateway::start(shared());
    let harness = switching(&gateway);
    wait_for_model(&harness, "custom/fake-model");

    let pick = |model: &str| {
        harness
            .core
            .set_model(SESSION.into(), model.into())
            .unwrap();
    };
    pick("custom/fake-model");
    pick("custom/only-default");

    // A pick carries its effort, which goes out alone.
    let asked = std::iter::repeat_with(|| gateway.called("session.mutate"))
        .find(|change| change["operation"] == "model")
        .unwrap();
    assert_eq!(asked["payload"]["model"], "only-default");
}

/// An open session, on a gateway with two plain models.
/// What the gateway runs the session with: the model and the level.
fn gateway_runs(gateway: &FakeGateway) -> (Value, Value) {
    let now = runs(&gateway.state.lock().unwrap(), SESSION);
    (now["model"].clone(), now["reasoning_effort"].clone())
}

/// A pick of a model and at once of a level, with every answer held back and then let go in
/// rounds: each round as the answers were asked for, or the newest first.
fn a_model_then_a_level(newest_first: bool) {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let core = &harness.core;
    let held = ["session.resume", "session.mutate"].map(String::from);
    gateway.state.lock().unwrap().holding = held.to_vec();

    core.set_model(SESSION.into(), "custom/other-model".into())
        .unwrap();
    core.set_effort(SESSION.into(), Effort::Max).unwrap();
    let efforts = remembering(&[("custom/other-model", Effort::Max)]);
    wait_for("the efforts to store", || {
        if !gateway.state.lock().unwrap().held.is_empty() {
            gateway.let_go(newest_first);
        }
        harness.stored_prefs().as_ref() == Some(&efforts)
    });
    gateway.release();

    assert_eq!(gateway_runs(&gateway), (json!("other-model"), json!("max")));
    let composer = harness.conversation(SESSION).composer;
    assert_eq!(composer.model_id, "custom/other-model");
    assert_eq!(composer.effort, Effort::Max);
}

#[test]
fn a_model_and_then_a_level_answered_late_are_both_what_runs() {
    a_model_then_a_level(false);
}

#[test]
fn a_model_and_then_a_level_answered_out_of_order_are_both_what_runs() {
    a_model_then_a_level(true);
}

#[test]
fn a_refused_model_is_taken_back_and_the_level_chosen_after_it_stays() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let core = &harness.core;
    {
        let mut state = gateway.state.lock().unwrap();
        state
            .refusals
            .insert("session.mutate/model".into(), "model_unavailable".into());
        state.holding.push("session.mutate".into());
    }

    core.set_model(SESSION.into(), "custom/other-model".into())
        .unwrap();
    core.set_effort(SESSION.into(), Effort::Max).unwrap();
    gateway.called("session.mutate");
    gateway.release();

    wait_for_model(&harness, "custom/fake-model");
    wait_for("the level on the gateway", || {
        gateway_runs(&gateway) == (json!("fake-model"), json!("max"))
    });
    let efforts = remembering(&[("custom/fake-model", Effort::Max)]);
    wait_for("the level stored", || {
        harness.stored_prefs().as_ref() == Some(&efforts)
    });
    let composer = harness.conversation(SESSION).composer;
    assert_eq!(composer.model_id, "custom/fake-model");
    assert_eq!(composer.effort, Effort::Max);
}

#[test]
fn a_refusal_of_an_older_pick_keeps_the_pick_that_waits_for_the_turn_to_end() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let core = &harness.core;
    let info = |payload| gateway.event(Some(SESSION), "session.info", payload);
    info(json!({"running": true, "reasoning_effort": "medium"}));
    wait_for("the turn", || {
        harness.conversation(SESSION).composer.effort == Effort::Medium
    });
    {
        let mut state = gateway.state.lock().unwrap();
        state
            .refusals
            .insert("session.mutate".into(), "model_unavailable".into());
        state.holding.push("session.mutate".into());
    }

    core.set_model(SESSION.into(), "custom/other-model".into())
        .unwrap();
    gateway.called("session.mutate");
    gateway.state.lock().unwrap().refusals.clear();
    core.set_model(SESSION.into(), "custom/fake-model".into())
        .unwrap();
    gateway.release();
    gateway.called("session.mutate");
    // Queue behind the picks in `in_order` and flush the engine so `Note::Changed` has run.
    core.queue(SESSION.into(), "Hold.".into()).unwrap();
    gateway.called("prompt.submit");
    wait_for_listing(&gateway);
    info(json!({"running": false}));

    let again = gateway.called("session.mutate");
    assert_eq!(again["payload"]["model"], "fake-model");
    // The refusal of the pick that he replaced is not news.
    assert_eq!(refusal(&harness), None);
}

#[test]
fn the_provider_in_use_shows_when_the_level_was_chosen_right_after_the_pick() {
    // The gateway takes the pick and runs `second` all the same.
    let gateway = FakeGateway::start(running(shared(), "second"));
    let harness = switching(&gateway);
    wait_for_model(&harness, "second/fake-model");
    let core = &harness.core;

    core.set_model(SESSION.into(), "custom/only-default".into())
        .unwrap();
    core.set_effort(SESSION.into(), Effort::Max).unwrap();

    gateway.called("session.mutate");
    gateway.called("session.mutate");
    wait_for_model(&harness, "second/fake-model");
}

/// The gateway refuses this kind of change from now on.
fn refuse(gateway: &FakeGateway, operation: &str, reason: &str) {
    let mut state = gateway.state.lock().unwrap();
    let key = format!("session.mutate/{operation}");
    state.refusals.insert(key, reason.into());
}

fn refusal(harness: &Harness) -> Option<String> {
    harness.conversation(SESSION).composer.refused
}

fn wait_for_refusal(harness: &Harness, sentence: &str) {
    wait_for(sentence, || refusal(harness).as_deref() == Some(sentence));
}

#[test]
fn a_refused_model_says_why_until_his_next_choice_or_message() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let core = &harness.core;
    refuse(&gateway, "model", "model_unavailable");
    let pick = || {
        core.set_model(SESSION.into(), "custom/other-model".into())
            .unwrap();
        let sentence = "The gateway refused the model other-model: model_unavailable.";
        wait_for_refusal(&harness, sentence);
    };

    pick();
    core.set_effort(SESSION.into(), Effort::Low).unwrap();
    assert_eq!(refusal(&harness), None);

    pick();
    core.send(SESSION.into(), "Go.".into(), None).unwrap();
    assert_eq!(refusal(&harness), None);
}

#[test]
fn a_refused_level_is_not_remembered() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let core = &harness.core;
    let taken = remembering(&[("custom/fake-model", Effort::Low)]);
    core.set_effort(SESSION.into(), Effort::Low).unwrap();
    wait_for("the level to store", || {
        harness.stored_prefs().as_ref() == Some(&taken)
    });

    refuse(&gateway, "reasoning", "invalid_params");
    core.set_effort(SESSION.into(), Effort::Max).unwrap();

    wait_for_refusal(
        &harness,
        "The gateway refused the effort Max: invalid_params.",
    );
    assert_eq!(harness.stored_prefs(), Some(taken));
}

#[test]
fn a_level_is_remembered_for_the_model_that_runs() {
    // The gateway takes the pick and runs `second` all the same.
    let gateway = FakeGateway::start(running(shared(), "second"));
    let harness = switching(&gateway);
    wait_for_model(&harness, "second/fake-model");
    let core = &harness.core;

    core.set_model(SESSION.into(), "custom/only-default".into())
        .unwrap();
    core.set_effort(SESSION.into(), Effort::Max).unwrap();

    let efforts = remembering(&[("second/fake-model", Effort::Max)]);
    wait_for("the level of the model that runs", || {
        harness.stored_prefs().as_ref() == Some(&efforts)
    });
}

#[test]
fn a_level_chosen_during_a_turn_is_remembered_once_the_model_that_takes_it_is_known() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let core = &harness.core;
    let info = |payload| gateway.event(Some(SESSION), "session.info", payload);
    info(json!({"running": true, "reasoning_effort": "medium"}));
    wait_for("the turn", || {
        harness.conversation(SESSION).composer.effort == Effort::Medium
    });
    // A gateway keeps a pick for the next turn, and names what runs until then.
    let during = running(state(SESSION), "custom").answers;
    gateway.state.lock().unwrap().answers.extend(during);

    core.set_model(SESSION.into(), "custom/other-model".into())
        .unwrap();
    core.set_effort(SESSION.into(), Effort::Max).unwrap();
    gateway.called("session.mutate");
    gateway.called("session.mutate");
    core.queue(SESSION.into(), "Hold.".into()).unwrap();
    gateway.called("prompt.submit");
    wait_for_listing(&gateway);
    assert_eq!(harness.stored_prefs(), None);

    gateway
        .state
        .lock()
        .unwrap()
        .answers
        .remove("session.resume");
    info(json!({"running": false}));

    let efforts = remembering(&[("custom/other-model", Effort::Max)]);
    wait_for("the level to store", || {
        harness.stored_prefs().as_ref() == Some(&efforts)
    });
}

#[test]
fn a_message_sent_right_after_a_pick_reaches_the_gateway_after_it() {
    let gateway = FakeGateway::start(state(SESSION));
    let harness = switching(&gateway);
    let core = &harness.core;
    gateway.state.lock().unwrap().holding = vec!["session.mutate".into()];

    core.set_model(SESSION.into(), "custom/other-model".into())
        .unwrap();
    core.send(SESSION.into(), "Go.".into(), None).unwrap();
    gateway.called("session.mutate");
    // Another conversation does not wait; seeing its submit first proves `SESSION` is waiting.
    core.send(CHAT.into(), "Other.".into(), None).unwrap();
    let first = gateway.called("prompt.submit");
    assert_eq!(first["session_id"], CHAT);
    gateway.release();

    let second = gateway.called("prompt.submit");
    assert_eq!(second["session_id"], SESSION);
}

#[test]
fn the_short_list_of_a_draft_holds_the_model_that_the_draft_holds() {
    let gateway = FakeGateway::start(two_providers());
    let harness = choosing(&gateway);
    let core = &harness.core;
    core.set_model_prefs(keeping(&["zed/a5"])).unwrap();

    let in_use = Some("amp/b4".into());
    let list = core.models(String::new(), Some("alpha".into()), None, false, in_use);

    assert_eq!(names(&list), ["a5", "b4"]);
}

fn switching(gateway: &FakeGateway) -> Harness {
    let harness = opened(gateway, SESSION);
    wait_for("the models", || {
        !harness
            .core
            .models(String::new(), None, None, false, None)
            .groups
            .is_empty()
    });
    harness
}
