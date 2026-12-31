//! What `model.options` says of the quota of a provider, in the words of the core.

use super::catalog::PRESETS;
use super::map::millis_of;
use super::wire::{Gauge, ModelOptions, ProviderModels, UsageAccount, UsageWindow};
use crate::quota::{Limited, Login, Reading, Said, Window};

const WHOLE_ACCOUNT: &str = "account";
const ALL_MODELS: &str = "all";
/// The states of an account that is refused for its rate, and of one that is signed out.
const LIMITED: &str = "limited";
const SIGNED_OUT: &str = "unavailable";

/// The words of the providers and of the gateway for the usual limits, and the ones to show.
const NAMES: [(&str, &str); 9] = [
    ("Current session", "Session"),
    ("Current week", "Week"),
    ("Weekly", "Week"),
    ("Monthly", "Month"),
    ("Rolling window", "Rolling"),
    // The ids of the gauges of a plan.
    ("day", "Day"),
    ("week", "Week"),
    ("month", "Month"),
    ("top_tier", "Large models"),
];

fn known_name(label: &str) -> Option<&'static str> {
    let known = NAMES.iter().find(|(said, _)| *said == label);
    known.map(|(_, name)| *name)
}

fn window(said: &UsageWindow) -> Window {
    let scope = said.scope.as_deref();
    Window {
        name: known_name(&said.label).unwrap_or(&said.label).to_string(),
        used: said.used_percent,
        resets_ms: said.resets_at.as_deref().and_then(millis_of),
        whole: scope.is_none_or(|scope| scope == WHOLE_ACCOUNT),
    }
}

fn gauge(said: &Gauge) -> Window {
    let title = Some(said.title.as_str()).filter(|title| !title.is_empty());
    let name = known_name(&said.label).or(title).unwrap_or(&said.label);
    let scope = said.scope.as_deref();
    Window {
        name: name.to_string(),
        used: (1.0 - said.left_fraction) * 100.0,
        resets_ms: said.resets_at_ms,
        whole: scope.is_none_or(|scope| scope == ALL_MODELS),
    }
}

fn live(windows: Vec<Window>, now_ms: i64) -> Option<Reading> {
    (!windows.is_empty()).then(|| Reading::live(windows, now_ms))
}

fn limited(resets_at: Option<&str>) -> Limited {
    Limited {
        until_ms: resets_at.and_then(millis_of),
    }
}

/// Whether the provider has only been told to be read on demand.
pub(super) fn on_demand(provider: &ProviderModels) -> bool {
    let usage = provider.usage.as_ref();
    usage.is_some_and(|usage| usage.on_demand == Some(true) && usage.windows.is_empty())
}

/// The quota of the providers that each bot is signed in to. One that he defined himself has none
/// that the gateway knows of.
pub(super) fn said(answers: &[(String, ModelOptions)], now_ms: i64) -> Vec<(String, Vec<Said>)> {
    let of_bot = |options: &ModelOptions| {
        let known = options.providers.iter().filter(|provider| {
            !provider.is_user_defined
                && provider.slug != PRESETS
                && provider.authenticated != Some(false)
        });
        let said = known.map(|provider| Said {
            slug: provider.slug.clone(),
            name: provider.name.clone(),
            logins: logins(provider, now_ms),
            in_vain: (provider.usage.as_ref()).is_some_and(|u| u.unavailable == Some(true)),
        });
        said.filter(|said| !said.logins.is_empty()).collect()
    };
    let answers = answers.iter();
    answers
        .map(|(bot, options)| (bot.clone(), of_bot(options)))
        .collect()
}

fn logins(provider: &ProviderModels, now_ms: i64) -> Vec<Login> {
    let usage = provider.usage.as_ref();
    if let Some(accounts) = usage.and_then(|usage| usage.accounts.as_ref()) {
        let signed_in = accounts.iter().filter(|a| a.state != SIGNED_OUT);
        return signed_in.map(|a| account(a, now_ms)).collect();
    }
    let known = usage.and_then(|usage| usage.last_known.as_ref());
    let outdated = known.and_then(|known| {
        Some(Reading {
            windows: known.windows.iter().map(window).collect(),
            read_ms: millis_of(&known.as_of)?,
            gone_ms: millis_of(&known.expires_at)?,
            outdated: true,
        })
    });
    // The gauges come before the windows that the gateway makes of them: those are missing when a
    // limit of the plan is used up.
    let gauges = provider.plan_usage.iter().flat_map(|plan| &plan.gauges);
    let windows = usage.into_iter().flat_map(|usage| &usage.windows);
    let limit = provider.limit.as_ref();
    let limit = limit.filter(|limit| limit.scope == WHOLE_ACCOUNT);
    vec![Login {
        id: None,
        label: String::new(),
        reading: live(gauges.map(gauge).collect(), now_ms)
            .or_else(|| live(windows.map(window).collect(), now_ms))
            .or(outdated),
        limited: limit.map(|limit| limited(limit.resets_at.as_deref())),
    }]
}

fn account(said: &UsageAccount, now_ms: i64) -> Login {
    let is_limited = said.state == LIMITED;
    Login {
        id: Some(said.id.clone()),
        label: said.label.clone(),
        reading: live(said.windows.iter().map(window).collect(), now_ms),
        limited: is_limited.then(|| limited(said.resets_at.as_deref())),
    }
}
