//! The model list: what the official picker of the gateway offers for a bot, in its order.

mod support;

use ortzi_core::{ModelList, ModelPrice};
use serde_json::{Value, json};
use support::Harness;
use support::fake_gateway::{FakeGateway, State};
use support::scene::*;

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
        .models(String::new(), Some(bot.to_string()), None, true)
}

fn names(list: &ModelList) -> Vec<&str> {
    let models = list.groups.iter().flat_map(|g| &g.models);
    models.map(|m| m.name.as_str()).collect()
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
            .models(query.to_string(), Some("alpha".into()), None, false);
        let found = found.matches.into_iter().map(|m| m.name);
        found.collect::<Vec<_>>()
    };
    assert_eq!(search("m55"), ["m55"]);
    assert_eq!(search("lab/c"), ["lab/c"]);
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
        .models(String::new(), None, Some(SESSION.into()), false);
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
        .models(String::new(), None, Some(SESSION.into()), false);
    assert_eq!(names(&of_session).last(), Some(&"m55"));
    let of_draft = harness
        .core
        .models(String::new(), Some("alpha".into()), None, false);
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
