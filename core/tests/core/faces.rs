//! A bot has the name and the face that the official apps of the gateway give it: what he saved
//! for it, else what they make from the name of its profile.

use crate::support::fake_gateway::FakeGateway;
use crate::support::scene::*;
use ortzi_core::{Face, FaceShape};
use serde_json::{Value, json};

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
        image: None,
    }
}

/// A profile with a display name and, where it has one, a title of its bot.
fn named(name: &str, display_name: &str, title: Option<&str>) -> Value {
    let mut profile = looks(name, json!({"title": title}));
    profile["display_name"] = json!(display_name);
    profile
}

#[test]
fn a_bot_is_called_what_the_official_apps_call_it() {
    let listed = [
        // The title of the bot comes before the display name of its profile.
        (named("default", "Harbor", Some(" Keeper ")), "Keeper"),
        (named("alpha", "Scout", Some("  ")), "Scout"),
        (profile("data-lab_two", None), "Data Lab Two"),
    ];
    let mut state = state("atlas-3");
    state.profiles = listed.iter().map(|(profile, _)| profile.clone()).collect();
    let gateway = FakeGateway::start(state);
    let harness = connect(&gateway);
    wait_for("the bots are listed", || {
        harness.roster().bots.len() == listed.len()
    });

    for (profile, name) in &listed {
        let id = profile["name"].as_str().unwrap();
        assert_eq!(harness.bot(id).name, *name, "{id}");
    }
}

/// The profile that he did not name reads as Hermes, never as `default`.
#[test]
fn the_first_bot_with_no_name_of_its_own_is_hermes() {
    let mut state = state("atlas-3");
    state.profiles = vec![profile("default", None)];
    let gateway = FakeGateway::start(state);
    let harness = connect(&gateway);
    wait_for("the bot is listed", || harness.roster().bots.len() == 1);

    assert_eq!(harness.bot("default").name, "Hermes");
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

/// The outline shapes of older versions are drawn as the official apps draw them now: as the
/// flat shape that is nearest, and a name that means nothing as a circle.
#[test]
fn an_old_or_unknown_shape_is_the_nearest_flat_shape() {
    let listed = faces(vec![
        looks("alpha", json!({"shape": "tetrahedron", "color": "#16a36a"})),
        looks(
            "gamma",
            json!({"shape": "something-new", "color": "tomato"}),
        ),
    ]);

    assert_eq!(
        listed,
        [
            face(FaceShape::Triangle, "#16a36a"),
            face(FaceShape::Circle, "#88dd4b"),
        ]
    );
}

fn fills(face: &Face) -> Vec<&str> {
    face.paths.iter().map(|path| path.fill.as_str()).collect()
}

/// Each path is filled outlines in absolute commands, inside the square of 0 to 100.
fn assert_drawable(face: &Face) {
    assert!(!face.paths.is_empty());
    for path in &face.paths {
        assert!(
            path.d.starts_with('M') && path.d.ends_with('Z'),
            "{}",
            path.d
        );
        let numbers = path
            .d
            .split(|c: char| c.is_ascii_alphabetic() || c == ' ')
            .filter(|part| !part.is_empty());
        for number in numbers {
            let number: f64 = number.parse().expect("a number in a path");
            assert!((0.0..=100.0).contains(&number), "{number} in {}", path.d);
        }
    }
}

/// The colours are the ones that the library of the official apps gives these seeds.
#[test]
fn a_blobatar_is_drawn_from_its_seed() {
    let profiles = || {
        vec![
            looks("gamma", json!({"shape": "blobatar"})),
            looks("epsilon", json!({"shape": "blobatar:delta"})),
            looks(
                "zeta",
                json!({"shape": "blobatar:abc:sun", "color": "#000000"}),
            ),
        ]
    };
    let listed = faces(profiles());

    listed.iter().for_each(assert_drawable);
    assert_eq!(
        listed.iter().map(|f| f.color.as_str()).collect::<Vec<_>>(),
        ["#f8bce2", "#d4cdff", "#c9e35e"]
    );
    // A body and two eyes; a sun has its rays too, as many as the seed gives.
    assert_eq!(fills(&listed[0]), ["#f8bce2", "#150c12", "#150c12"]);
    assert_eq!(fills(&listed[1]), ["#d4cdff", "#0f0e18", "#0f0e18"]);
    assert_eq!(listed[2].paths.len(), 8 + 1 + 2);
    assert_eq!(faces(profiles()), listed);
}

/// The artwork of an orb is a picture, so its face is the disc in the colour of the orb.
#[test]
fn an_orb_is_a_disc_in_the_nearest_of_its_colours() {
    let profiles = || {
        vec![
            looks(
                "alpha",
                json!({"shape": "orb:30", "color": "hsl(140 68% 58%)"}),
            ),
            looks("gamma", json!({"shape": "orb:7:inv"})),
            looks("delta", json!({"shape": "orb:7", "color": "violet"})),
        ]
    };
    let listed = faces(profiles());

    listed.iter().for_each(assert_drawable);
    assert_eq!(
        listed.iter().map(fills).collect::<Vec<_>>(),
        [["#007a3d"], ["#9e7400"], ["#6d28d9"],]
    );
    assert_eq!(faces(profiles()), listed);
}

#[test]
fn a_sigil_is_its_strokes_and_two_eyes_in_its_colour() {
    let profiles = || {
        vec![
            looks("alpha", json!({"shape": "sigil-3", "color": "#2f8ef0"})),
            looks("gamma", json!({"shape": "sigil-3", "color": "#2f8ef0"})),
        ]
    };
    let listed = faces(profiles());

    listed.iter().for_each(assert_drawable);
    assert!(listed[0].paths.len() > 8);
    assert!(fills(&listed[0]).contains(&"#2f8ef0"));
    assert_ne!(listed[0], listed[1], "the strokes follow the name");
    assert_eq!(faces(profiles()), listed);
}

#[test]
fn a_blob_is_a_lumpy_disc_with_eyes_that_show_on_it() {
    let profiles = || {
        vec![
            looks("alpha", json!({"shape": "blob", "color": "#f5a524"})),
            looks("gamma", json!({"shape": "blob", "color": "#1d1d1f"})),
        ]
    };
    let listed = faces(profiles());

    listed.iter().for_each(assert_drawable);
    // The body, two eyes and the light in each: dark eyes on a light body, light on a dark one.
    assert_eq!(
        fills(&listed[0]),
        ["#f5a524", "#251905", "#251905", "#deddda", "#deddda"]
    );
    assert_eq!(listed[1].paths.len(), 5);
    assert_eq!(fills(&listed[1])[0], "#1d1d1f");
    assert_eq!(faces(profiles()), listed);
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
