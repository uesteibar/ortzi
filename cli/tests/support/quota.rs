//! The quota of made-up AI providers on a rig gateway: `rig-plans` adds them.

use std::time::Duration;

use ortzi_core::{QuotaBlock, QuotaState};
use serde_json::{Value, json};

use super::shell::Shell;
use crate::Rig;

const ASTER: &str = "made-up-aster";
/// The core asks for a new round, and the gateway a provider, no more often than this.
const GAP: Duration = Duration::from_secs(120);

fn blocks(shell: &Shell) -> Vec<(String, QuotaState, Option<u32>)> {
    let line = |b: &QuotaBlock| {
        let account = b.account.as_ref().map(|account| format!(" {account}"));
        let name = b.name.clone() + &account.unwrap_or_default();
        (name, b.state, b.used)
    };
    let quota = shell.roster().quota.as_ref();
    quota.expect("the core sends it").iter().map(line).collect()
}

fn state_of(shell: &Shell, name: &str) -> Option<QuotaState> {
    let mut blocks = blocks(shell).into_iter();
    blocks.find(|b| b.0 == name).map(|(_, state, _)| state)
}

/// How often the gateway read Aster for a bot.
fn reads(rig: &Rig, bot: &str) -> usize {
    let log = std::fs::read_to_string(rig.home.join("made-up-plans.log")).expect("the log");
    let line = format!("{bot} {ASTER}");
    log.lines().filter(|l| **l == line).count()
}

/// The first read of a gateway that just started, up to a reading, and one that fails later.
pub async fn the_tally(rig: &Rig) {
    let mut shell = Shell::start(&rig.url, &rig.token).await;
    let reading = |s: &Shell| state_of(s, "Aster") == Some(QuotaState::Reading);
    shell.until("the first read", reading).await;
    let all = [
        ("Aster".to_string(), QuotaState::Live, Some(61)),
        ("Birch Work".to_string(), QuotaState::Live, Some(100)),
        ("Birch Home".to_string(), QuotaState::Live, Some(100)),
        ("Cedar".to_string(), QuotaState::None, None),
    ];
    shell.until("the tally", |s| blocks(s) == all).await;
    println!("the tally: {:?}", blocks(&shell));
    // One login of both bots, and each of them was asked for it once.
    assert_eq!((reads(rig, "alpha"), reads(rig, "beta")), (1, 1));

    // From here on the read of Aster fails.
    let file = rig.home.join("made-up-plans.json");
    let plans = std::fs::read(&file).expect("the plans");
    let mut plans: Value = serde_json::from_slice(&plans).expect("JSON");
    plans[ASTER] = Value::Null;
    std::fs::write(&file, plans.to_string()).expect("the plans are written");
    shell.listen(GAP + Duration::from_secs(1)).await;
    let refreshed = shell.ask("refreshQuota", json!({})).await;
    refreshed.expect("refreshQuota");
    let old = |s: &Shell| matches!(state_of(s, "Aster"), Some(QuotaState::Old { .. }));
    shell.until("an old reading", old).await;
    println!("after a failed read: {:?}", blocks(&shell));
    assert_eq!((reads(rig, "alpha"), reads(rig, "beta")), (2, 1));
}
