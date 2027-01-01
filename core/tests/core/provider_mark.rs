//! The mark in the composer: of the provider that serves its model, not of the model's maker.

use crate::support::Harness;
use crate::support::fake_gateway::{FakeGateway, State};
use crate::support::scene::*;
use ortzi_core::{PlaceRef, ProviderSign};
use serde_json::{Value, json};

const SESSION: &str = "slow";

/// One model of one maker from three providers, and a provider of his own. The session holds
/// `model` of `provider`.
fn served_by(provider: &str, model: &str) -> State {
    let providers = json!([
        {"slug": "anthropic", "name": "Anthropic", "models": ["claude-x"]},
        {"slug": "openrouter", "name": "OpenRouter", "models": ["claude-x"]},
        {"slug": "claude-sub", "name": "Homemade", "models": ["claude-x"]},
        {"slug": "custom:homelab", "name": "Homelab", "models": ["own-1"]},
    ]);
    let mut state = state(SESSION);
    let options = json!({"providers": providers, "provider": "openrouter", "model": "claude-x"});
    state.options.insert("alpha".into(), options);
    let held = json!({"model": model, "provider": provider, "reasoning_effort": ""});
    state.picked.insert(SESSION.into(), held);
    state
}

/// The session open, with the models of the gateway known.
fn open(gateway: &FakeGateway) -> Harness {
    let harness = opened(gateway, SESSION);
    wait_for("the models", || {
        !harness
            .core
            .models(String::new(), Some("alpha".into()), None, true, None)
            .groups
            .is_empty()
    });
    harness
}

fn sign(harness: &Harness) -> Option<ProviderSign> {
    harness.conversation(SESSION).composer.provider
}

fn marked(name: &str, mark: &str) -> ProviderSign {
    ProviderSign {
        name: name.into(),
        mark: Some(mark.into()),
        letter: name[..1].to_uppercase(),
    }
}

fn lettered(name: &str, letter: &str) -> ProviderSign {
    ProviderSign {
        name: name.into(),
        mark: None,
        letter: letter.into(),
    }
}

fn wait_for_sign(harness: &Harness, wanted: &ProviderSign) {
    wait_for(&format!("{wanted:?}"), || {
        sign(harness).as_ref() == Some(wanted)
    });
}

fn pick(harness: &Harness, model_id: &str) {
    harness
        .core
        .set_model(SESSION.into(), model_id.into())
        .unwrap();
}

#[test]
fn the_mark_is_of_the_provider_that_serves_and_follows_a_switch() {
    let gateway = FakeGateway::start(served_by("openrouter", "claude-x"));
    let harness = open(&gateway);
    wait_for_sign(&harness, &marked("OpenRouter", "openrouter"));

    pick(&harness, "anthropic/claude-x");
    wait_for_sign(&harness, &marked("Anthropic", "claude"));

    // A provider that has no mark: the first letter of its name.
    pick(&harness, "custom:homelab/own-1");
    wait_for_sign(&harness, &lettered("Homelab", "H"));

    // A plugin's own slug that starts with `claude` is Claude.
    pick(&harness, "claude-sub/claude-x");
    wait_for_sign(&harness, &marked("Homemade", "claude"));
}

#[test]
fn a_model_that_is_not_listed_has_the_mark_of_the_provider_that_the_gateway_names() {
    let gateway = FakeGateway::start(served_by("openrouter", "claude-x"));
    let harness = open(&gateway);
    wait_for_sign(&harness, &marked("OpenRouter", "openrouter"));

    let info = |provider: &str| {
        let info = json!({"model": format!("new-of-{provider}"), "provider": provider});
        gateway.event(Some(SESSION), "session.info", info);
    };
    info("claude-max");
    wait_for_sign(&harness, &marked("claude-max", "claude"));
    info("custom:mine");
    wait_for_sign(&harness, &lettered("mine", "M"));
    info("openrouter");
    wait_for_sign(&harness, &marked("OpenRouter", "openrouter"));
}

#[test]
fn the_mark_follows_a_fallback_to_another_provider() {
    let gateway = FakeGateway::start(served_by("anthropic", "claude-x"));
    let harness = open(&gateway);
    wait_for_sign(&harness, &marked("Anthropic", "claude"));

    let say = |kind, payload: Value| gateway.event(Some(SESSION), kind, payload);
    say("message.start", json!({"turn_id": "t1"}));
    let text = "⚠️ Model fallback: claude-x via anthropic could not respond (rate limited); \
                using claude-x via openrouter. Primary retry eligible in ~55 s; recovery is not \
                guaranteed.";
    say("status.update", json!({"kind": "fallback", "text": text}));

    wait_for_sign(&harness, &marked("OpenRouter", "openrouter"));
}

/// The listing names the model of a fallback and not its provider.
#[test]
fn a_fallback_whose_provider_nobody_named_has_no_mark_when_several_offer_its_model() {
    let mut state = served_by("custom:homelab", "own-1");
    let row = state.sessions.iter_mut().find(|s| s["id"] == SESSION);
    row.unwrap()["model"] = json!("claude-x");
    let gateway = FakeGateway::start(state);

    let harness = open(&gateway);

    wait_for("the fallback", || {
        harness.conversation(SESSION).composer.fallback.is_some()
    });
    wait_for("no mark", || sign(&harness).is_none());
}

#[test]
fn a_new_session_and_each_model_of_the_list_have_their_marks() {
    let gateway = FakeGateway::start(served_by("openrouter", "claude-x"));
    let harness = open(&gateway);
    let place = PlaceRef {
        bot_id: "alpha".into(),
        project_id: None,
    };

    let draft = harness.core.draft(place).unwrap().composer;
    assert_eq!(draft.provider, Some(marked("OpenRouter", "openrouter")));

    // A shell keeps the pick of a draft itself, so each option brings its sign.
    let list = harness
        .core
        .models(String::new(), Some("alpha".into()), None, true, None);
    let signs: Vec<_> = list
        .groups
        .iter()
        .flat_map(|group| &group.models)
        .map(|model| (model.id.as_str(), model.sign.clone()))
        .collect();
    assert!(signs.contains(&("anthropic/claude-x", marked("Anthropic", "claude"))));
    assert!(signs.contains(&("custom:homelab/own-1", lettered("Homelab", "H"))));
}
