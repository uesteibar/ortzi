//! A turn that failed: why, in words for the one line that stands where its reply would be.

use super::map::millis;
use super::wire::{Complete, ErrorSurface};
use crate::view::ItemBody;

/// The status of a turn whose end is a failure of the model.
const ERROR: &str = "error";

/// The paragraph of Hermes's sentence of an error that quotes the provider.
const PROVIDER_SAID: &str = "Provider said: ";

const TOO_LONG: &str = "The chat is too long for the model";
const FAILED: &str = "The model call failed";

/// The line of a failure. `said`: what the provider said.
pub(crate) fn line(surface: Option<&ErrorSurface>, code: Option<&str>, said: &str) -> ItemBody {
    let code = surface.and_then(|s| s.code.as_deref()).or(code);
    let provider = surface.and_then(|s| s.provider_label.as_deref());
    ItemBody::Failed {
        reason: reason(code.unwrap_or_default(), provider),
        resets_ms: surface.and_then(|s| s.resets_at).map(millis),
        said: said.trim().to_string(),
    }
}

/// The line of a live turn that ended this way, if it failed. The words of a stop are no failure,
/// and neither is an error that says nothing of itself.
pub(crate) fn of(end: &Complete) -> Option<ItemBody> {
    let told = end.error_surface.is_some() || end.failure_reason.is_some();
    (end.status.as_deref() == Some(ERROR) && told).then(|| {
        // Its text is Hermes's own sentence: what the provider said is a part of it. The stored
        // row has that part alone, and takes the place of this.
        let text = end.text.as_deref().unwrap_or_default();
        let mut paragraphs = text.split("\n\n");
        let quoted = paragraphs.find_map(|p| p.trim().strip_prefix(PROVIDER_SAID));
        let said = quoted.or_else(|| text.split("\n\n").next());
        line(
            end.error_surface.as_ref(),
            end.failure_reason.as_deref(),
            said.unwrap_or_default(),
        )
    })
}

fn reason(code: &str, provider: Option<&str>) -> String {
    let did = match code {
        "context_overflow" | "payload_too_large" => return TOO_LONG.to_string(),
        "rate_limit" | "upstream_rate_limit" | "free_tier_rate_limited" => "is rate limiting",
        "billing" | "billing_unverified" | "usage_window" | "free_plan_limit" => {
            "has no quota left"
        }
        "auth" | "auth_permanent" | "claude_code_refresh_blocked" => "refused the sign-in",
        "overloaded" | "free_tier_at_capacity" => "is overloaded",
        "server_error" => "had a server error",
        "timeout" => "did not answer in time",
        "model_not_found" => "does not have this model",
        "format_error"
        | "content_policy_blocked"
        | "provider_policy_blocked"
        | "data_policy_denied"
        | "guardrail_blocked"
        | "region_blocked"
        | "upstream_blocked" => "refused the request",
        _ => return FAILED.to_string(),
    };
    match provider.filter(|provider| !provider.is_empty()) {
        Some(provider) => format!("{provider} {did}"),
        None => FAILED.to_string(),
    }
}
