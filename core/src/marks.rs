//! Which mark stands for a provider: one of the files of `assets/provider-marks`, else the first
//! letter of its name. By the gateway's slug, so a model's maker does not count.

use crate::view::ProviderSign;

/// The providers of Hermes Agent by slug, each with its mark.
const MARKS: &[(&str, &str)] = &[
    ("ai-gateway", "vercel"),
    ("alibaba", "qwen"),
    ("alibaba-cn", "alibabacloud"),
    ("alibaba-coding-plan", "alibabacloud"),
    ("alibaba-coding-plan-cn", "alibabacloud"),
    ("alibaba-token-plan", "alibabacloud"),
    ("alibaba-token-plan-cn", "alibabacloud"),
    ("anthropic", "claude"),
    ("arcee", "arcee"),
    ("azure-foundry", "azureai"),
    ("bedrock", "bedrock"),
    ("commandcode", "commandcode"),
    ("commandcode-anthropic", "commandcode"),
    ("deepinfra", "deepinfra"),
    ("deepseek", "deepseek"),
    ("fireworks", "fireworks"),
    ("gmi", "gmicloud"),
    ("huggingface", "huggingface"),
    ("kilocode", "kilocode"),
    ("kimi-coding", "kimi"),
    ("kimi-coding-cn", "moonshot"),
    ("lmstudio", "lmstudio"),
    ("meta-ai", "metaai"),
    ("minimax", "minimax"),
    ("minimax-cn", "minimax"),
    ("minimax-oauth", "minimax"),
    ("nebius-token-factory", "nebius"),
    ("nous", "nousresearch"),
    ("novita", "novita"),
    ("nvidia", "nvidia"),
    ("ollama-cloud", "ollama"),
    ("openai", "openai"),
    ("openai-api", "openai"),
    ("openai-codex", "codex"),
    ("opencode-go", "opencode"),
    ("opencode-zen", "opencode"),
    ("openrouter", "openrouter"),
    ("qwen-oauth", "qwen"),
    ("stepfun", "stepfun"),
    ("tencent-tokenhub", "tencentcloud"),
    ("tencent-tokenplan", "tencentcloud"),
    ("upstage", "upstage"),
    ("vertex", "vertexai"),
    ("xai", "xai"),
    ("xai-oauth", "grok"),
    ("xiaomi", "xiaomimimo"),
    ("zai", "zai"),
];

/// The sign of the provider of this slug, that the gateway calls `name`.
pub(crate) fn sign(slug: &str, name: &str) -> ProviderSign {
    let mark = MARKS
        .iter()
        .find_map(|&(known, mark)| (known == slug).then_some(mark))
        // A plugin provider has a slug of its own.
        .or_else(|| slug.starts_with("claude").then_some("claude"));
    // A provider of his own is named `custom:` and its name where the gateway lists none.
    let name = name.strip_prefix("custom:").unwrap_or(name);
    let letter = name.chars().find(|c| c.is_alphanumeric());
    ProviderSign {
        name: name.to_string(),
        mark: mark.map(str::to_string),
        letter: letter.map_or_else(String::new, |c| c.to_uppercase().collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_that_the_core_names_has_its_drawing() {
        let folder =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/provider-marks");
        for (slug, mark) in MARKS {
            let file = folder.join(format!("{mark}.svg"));
            assert!(
                file.is_file(),
                "no drawing of `{mark}`, the mark of `{slug}`"
            );
        }
    }
}
