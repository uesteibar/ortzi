//! Made-up quotas of AI providers: one block for each state that a shell has to draw.

use crate::quota::{Limited, Login, Quotas, Reading, Said, Window};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// The bot that tells of them. That several do is a matter of a gateway.
const TELLER: &str = "orbit";

fn window(name: &str, left: f64, resets_ms: Option<i64>) -> Window {
    Window {
        name: name.to_string(),
        used: 100.0 - left,
        resets_ms,
        whole: true,
    }
}

fn login(reading: Reading) -> Login {
    Login {
        reading: Some(reading),
        ..Login::default()
    }
}

fn said(name: &str, logins: Vec<Login>) -> Said {
    Said {
        slug: name.to_lowercase().replace(' ', "-"),
        name: name.to_string(),
        in_vain: false,
        logins,
    }
}

pub(super) fn quotas(now_ms: i64) -> Quotas {
    let live = |windows: Vec<Window>| login(Reading::live(windows, now_ms));
    let at = |ms: i64| Some(now_ms + ms);
    let mut opus = window("Opus week", 3.0, at(4 * DAY));
    opus.whole = false;
    let claude = live(vec![
        window("Session", 63.0, at(156 * MINUTE)),
        window("Week", 38.0, at(4 * DAY)),
        opus,
    ]);
    let work = Login {
        id: Some("work".to_string()),
        label: "Work".to_string(),
        ..live(vec![
            window("Session", 0.0, at(186 * MINUTE)),
            window("Week", 74.0, at(2 * DAY)),
        ])
    };
    let home = Login {
        id: Some("home".to_string()),
        label: "Home".to_string(),
        ..live(vec![
            window("Session", 100.0, None),
            window("Month", 52.0, at(12 * DAY)),
        ])
    };
    let gemini = login(Reading {
        outdated: true,
        ..Reading::live(
            vec![window("Day", 16.0, at(9 * HOUR))],
            now_ms - 95 * MINUTE,
        )
    });
    let limited = Login {
        limited: Some(Limited {
            until_ms: at(40 * MINUTE),
        }),
        ..Login::default()
    };
    // No reading: given up below, but for the last one.
    let silent = vec![Login::default()];

    let mut quotas = Quotas::default();
    let bots = [TELLER.to_string()];
    let settled = vec![
        said("Claude", vec![claude]),
        said("Codex", vec![work, home]),
        said("Gemini", vec![gemini]),
        said("Mistral", vec![limited]),
        said("OpenCode Go", silent.clone()),
    ];
    let mut all = settled.clone();
    all.push(said("Kimi", silent));
    quotas.take(&bots, vec![(TELLER.to_string(), settled)]);
    quotas.give_up();
    quotas.take(&bots, vec![(TELLER.to_string(), all)]);
    quotas
}
