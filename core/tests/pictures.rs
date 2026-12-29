//! A bot with a picture has it as its face. The picture is fetched apart from the roster, once,
//! and one that cannot be used leaves the drawn face.

mod support;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use support::fake_gateway::{FakeGateway, State};
use support::scene::*;

const FETCH: &str = "profiles.get_asset";
/// The largest picture that the core takes.
const MOST_BYTES: usize = 512 * 1024;

/// A PNG of `edge` pixels, as far as the core reads one: its signature and its size.
fn png(edge: u32, bytes: usize) -> String {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(edge.to_be_bytes());
    png.extend(edge.to_be_bytes());
    png.resize(bytes.max(png.len()), 0);
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

/// The gateway with these bots, where each of `stored` has a picture.
fn with_pictures(names: &[&str], stored: &[(&str, String)]) -> State {
    let mut state = state("atlas-3");
    state.profiles = names
        .iter()
        .map(|name| {
            let mut bot = profile(name, None);
            bot["has_avatar"] = json!(stored.iter().any(|(pictured, _)| pictured == name));
            bot
        })
        .collect();
    state.pictures = stored
        .iter()
        .map(|(name, data)| (name.to_string(), data.clone()))
        .collect();
    state
}

fn look(bot: &mut Value, look: Value) {
    bot["ui_meta"] = json!({"hermes-bots": look});
}

#[test]
fn a_picture_that_he_uploaded_is_the_face_of_the_bot() {
    let (stored, inline) = (png(256, 2000), png(96, 900));
    let mut state = with_pictures(&["alpha", "gamma", "delta"], &[("alpha", stored.clone())]);
    // Older apps kept the picture with the look, in the list itself.
    look(&mut state.profiles[1], json!({"image": inline}));
    let gateway = FakeGateway::start(state);
    let harness = connect(&gateway);

    wait_for("the picture is there", || {
        harness.roster().bots.len() == 3 && harness.bot("alpha").face.image.is_some()
    });
    assert_eq!(harness.bot("alpha").face.image, Some(stored.clone()));
    assert_eq!(harness.bot("gamma").face.image, Some(inline));
    assert_eq!(harness.bot("delta").face.image, None);

    gateway.state.lock().unwrap().profiles[2]["display_name"] = json!("Delta");
    gateway.event(None, "sessions.changed", json!({}));
    wait_for("the bots are listed again", || {
        harness.bot("delta").name == "Delta"
    });
    assert_eq!(harness.bot("alpha").face.image, Some(stored));
    assert_eq!(gateway.calls(FETCH), 1);
}

#[test]
fn a_picture_that_is_too_large_or_only_a_copy_of_a_face_is_not_used() {
    let good = png(256, MOST_BYTES);
    let state = with_pictures(
        &["alpha", "gamma", "delta"],
        &[
            ("alpha", png(256, MOST_BYTES + 1)),
            // The official desktop stores a 160 pixel copy of a face that it drew.
            ("gamma", png(160, 2000)),
            ("delta", good.clone()),
        ],
    );
    let gateway = FakeGateway::start(state);
    let harness = connect(&gateway);

    wait_for("the last picture is there", || {
        harness.roster().bots.len() == 3 && harness.bot("delta").face.image.is_some()
    });
    assert_eq!(harness.bot("delta").face.image, Some(good));
    assert_eq!(harness.bot("alpha").face.image, None);
    assert_eq!(harness.bot("gamma").face.image, None);
}

#[test]
fn a_picture_that_cannot_be_fetched_leaves_the_face_until_a_new_connection() {
    let stored = png(256, 2000);
    let mut state = with_pictures(&["alpha"], &[("alpha", stored.clone())]);
    state
        .refusals
        .insert(FETCH.to_string(), "broken".to_string());
    let gateway = FakeGateway::start(state);
    let harness = connect(&gateway);

    gateway.called(FETCH);
    wait_for("the bot is listed all the same", || {
        harness.roster().bots.len() == 1
    });
    assert_eq!(harness.bot("alpha").face.image, None);

    gateway.state.lock().unwrap().refusals.clear();
    gateway.drop_clients();
    wait_for("the picture comes with the next connection", || {
        harness.bot("alpha").face.image == Some(stored.clone())
    });
}
