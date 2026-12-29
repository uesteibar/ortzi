//! A bot has the face that the official apps of the gateway give it: the look that he saved for
//! it, else the one that they make from its name.

mod support;

use ortzi_core::{Face, FaceShape};
use serde_json::{Value, json};
use support::fake_gateway::FakeGateway;
use support::scene::*;

/// A bot with what the official apps keep of its look.
fn looks(name: &str, look: Value) -> Value {
    let mut profile = profile(name, None);
    profile["ui_meta"] = json!({"hermes-bots": look});
    profile
}

fn faces(profiles: Vec<Value>) -> Vec<Face> {
    let names: Vec<String> = profiles
        .iter()
        .map(|p| p["name"].as_str().unwrap().to_string())
        .collect();
    let mut state = state("atlas-3");
    state.profiles = profiles;
    let gateway = FakeGateway::start(state);
    let harness = connect(&gateway);
    wait_for("the bots are listed", || {
        harness.roster().bots.len() == names.len()
    });
    names.iter().map(|name| harness.bot(name).face).collect()
}

fn face(shape: FaceShape, color: &str) -> Face {
    Face {
        shape,
        color: color.to_string(),
        paths: Vec::new(),
    }
}

#[test]
fn a_bot_with_no_saved_look_has_the_face_of_its_name() {
    let listed = faces(vec![
        profile("alpha", None),
        profile("gamma", None),
        profile("default", None),
    ]);

    assert_eq!(
        listed,
        [
            face(FaceShape::Triangle, "#dda74b"),
            face(FaceShape::Cloud, "#88dd4b"),
            face(FaceShape::Squircle, "#8b5cf6"),
        ]
    );
}

#[test]
fn a_saved_shape_and_colour_are_the_face() {
    let listed = faces(vec![
        looks(
            "gamma",
            json!({"shape": "hexagon", "color": "hsl(210 68% 58%)", "custom": true}),
        ),
        looks("delta", json!({"shape": "pill", "color": "#16A36A"})),
        looks("zeta", json!({"shape": "drop", "color": null})),
    ]);

    assert_eq!(
        listed,
        [
            face(FaceShape::Hexagon, "#4b94dd"),
            face(FaceShape::Pill, "#16a36a"),
            face(FaceShape::Drop, "#724bdd"),
        ]
    );
}

#[test]
fn a_look_that_a_face_cannot_say_leaves_the_face_of_the_name() {
    let listed = faces(vec![looks(
        "epsilon",
        json!({"shape": "blobatar:abc:sun", "color": "tomato", "custom": true}),
    )]);

    assert_eq!(listed, [face(FaceShape::Pill, "#cedd4b")]);
}

#[test]
fn the_first_bot_is_violet_until_he_picks_its_look() {
    let untouched = faces(vec![looks("default", json!({"shape": "drop"}))]);
    let picked = faces(vec![looks(
        "default",
        json!({"shape": "cloud", "custom": true}),
    )]);

    assert_eq!(untouched, [face(FaceShape::Squircle, "#8b5cf6")]);
    assert_eq!(picked, [face(FaceShape::Cloud, "#8b5cf6")]);
}
