//! What the model picker of the official Hermes app offers, of what `model.options` lists. The
//! gateway leaves out what was not set up; the rest of the rules are the app's own.

use super::wire::ProviderModels;

/// The most models of one provider that show without a search, when it features none.
const SHOWN_PER_PROVIDER: usize = 50;
/// Its models are names that he gave, so none of them is a variant of another.
pub(super) const PRESETS: &str = "moa";
/// The app does not add the model in use to the list of this provider.
const CLOSED_LIST: &str = "openai-codex";
const FAST_SUFFIX: &str = "-fast";
const LARGE_CONTEXT_SUFFIX: &str = "-900k";
/// The digits of the date in the name of a dated snapshot.
const DATE_DIGITS: usize = 8;

/// A model that the picker offers.
pub(crate) struct Offered<'a> {
    pub name: &'a str,
    /// False: only a search finds it.
    pub shown: bool,
}

/// The models of a provider, in the order of the gateway. `current` is the model in use, when
/// this is its provider: it always shows.
pub(crate) fn offered<'a>(
    provider: &'a ProviderModels,
    current: Option<&'a str>,
) -> Vec<Offered<'a>> {
    let mut at = 0;
    let mut offered: Vec<_> = provider
        .models
        .iter()
        .filter_map(|name| {
            let name = name.as_str();
            let in_use = current == Some(name);
            if is_variant(provider, name) {
                return in_use.then_some(Offered { name, shown: true });
            }
            let usual = if provider.featured_models.is_empty() {
                at < SHOWN_PER_PROVIDER
            } else {
                provider.featured_models.iter().any(|m| m == name)
            };
            at += 1;
            let shown = usual || in_use;
            Some(Offered { name, shown })
        })
        .collect();
    if let Some(name) = current
        && !provider.models.iter().any(|m| m == name)
        && (provider.slug != CLOSED_LIST || provider.is_user_defined)
    {
        offered.insert(0, Offered { name, shown: true });
    }
    offered
}

/// Whether a model is a setting of another one in the list: its fast or large form, or a dated
/// copy.
fn is_variant(provider: &ProviderModels, name: &str) -> bool {
    if provider.slug == PRESETS {
        return false;
    }
    let listed = |base: &str| provider.models.iter().any(|m| m == base);
    let without = |suffix: &str| {
        let cut = name.len().checked_sub(suffix.len())?;
        let (base, end) = name.split_at_checked(cut)?;
        end.eq_ignore_ascii_case(suffix).then_some(base)
    };
    let undated = name
        .rsplit_once('-')
        .filter(|(_, date)| date.len() == DATE_DIGITS && date.bytes().all(|b| b.is_ascii_digit()))
        .map(|(base, _)| base);
    [without(FAST_SUFFIX), without(LARGE_CONTEXT_SUFFIX), undated]
        .into_iter()
        .flatten()
        .any(listed)
}
