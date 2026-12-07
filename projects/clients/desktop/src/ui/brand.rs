//! Whose model a name is, as a small mark before it: the maker's, drawn in one colour and
//! tinted like the text beside it, or a neutral chip for a name that says nothing.
//!
//! The Workshop's Compact interface reads a model's maker the same way: from the words of
//! the model's own name first (a gateway serves many makers' models), then from the
//! provider's name, then from the kind of API the provider speaks. The marks are in
//! `assets/icons/brand` with their license; they only say whose model it is.

use dusk_protocol::config::ProviderKind;
use gpui_kit::component::{Icon, IconName};

/// A maker's mark and the words of a model's name that lead to it.
const MAKERS: &[(&str, &[&str])] = &[
    (
        "openai",
        &["gpt", "chatgpt", "codex", "openai", "o1", "o3", "o4"],
    ),
    ("anthropic", &["claude", "anthropic"]),
    ("google", &["gemini", "gemma", "google"]),
    ("deepseek", &["deepseek"]),
    (
        "mistral",
        &[
            "mistral",
            "mixtral",
            "codestral",
            "devstral",
            "magistral",
            "ministral",
            "pixtral",
        ],
    ),
    ("meta", &["llama", "meta"]),
    ("xai", &["grok", "xai"]),
    ("qwen", &["qwen", "qwq"]),
    ("moonshot", &["kimi", "moonshot"]),
    ("zai", &["glm", "zai", "zhipu"]),
];

/// The marks of those who serve other makers' models: read from a provider's name only.
const HOSTS: &[&str] = &["ollama", "openrouter", "groq", "lmstudio"];

/// The mark before the model `provider/model`, whose provider speaks `kind` when known.
pub fn model(name: &str, kind: Option<ProviderKind>) -> Icon {
    let (provider, model) = name.split_once('/').unwrap_or(("", name));
    icon(maker(model).or_else(|| of_provider(provider, kind)))
}

/// The mark before a provider's own name.
pub fn provider(name: &str, kind: Option<ProviderKind>) -> Icon {
    icon(of_provider(name, kind))
}

fn icon(mark: Option<&'static str>) -> Icon {
    match mark {
        Some(mark) => Icon::default().path(format!("icons/brand/{mark}.svg")),
        // A name that says nothing: the neutral chip the model button always had.
        None => IconName::Cpu.into(),
    }
}

fn of_provider(name: &str, kind: Option<ProviderKind>) -> Option<&'static str> {
    let joined: String = words(name).collect();
    HOSTS
        .iter()
        .copied()
        .find(|host| joined.contains(host))
        .or_else(|| maker(name))
        .or_else(|| match kind? {
            ProviderKind::Anthropic => Some("anthropic"),
            ProviderKind::Google => Some("google"),
            // An API many servers speak says nothing of whose they are.
            ProviderKind::OpenAiCompatible | ProviderKind::Responses => None,
        })
}

/// The maker the first telling word of `name` leads to. A word counts as written and
/// without the digits at its end, so `qwen3` and `llama4` are read as their families.
fn maker(name: &str) -> Option<&'static str> {
    words(name).find_map(|word| {
        let family = word.trim_end_matches(|c: char| c.is_ascii_digit());
        MAKERS
            .iter()
            .find(|(_, leads)| leads.contains(&word.as_str()) || leads.contains(&family))
            .map(|(mark, _)| *mark)
    })
}

/// The runs of letters and digits of `name`, lowercased.
fn words(name: &str) -> impl Iterator<Item = String> + '_ {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
}

#[cfg(test)]
mod tests {
    use super::{ProviderKind, maker, of_provider};

    #[test]
    fn a_model_name_tells_its_maker_through_a_gateway_too() {
        for (name, mark) in [
            ("gpt-5.2-codex", "openai"),
            ("o3-mini", "openai"),
            ("claude-sonnet-4-5", "anthropic"),
            ("gemini-3-pro-preview", "google"),
            ("deepseek-chat", "deepseek"),
            ("meta-llama/llama-4-70b-instruct", "meta"),
            ("EVA-Qwen2.5-32B-v0.2", "qwen"),
            ("grok-4", "xai"),
            ("kimi-k2", "moonshot"),
            ("glm-4.6", "zai"),
            ("devstral-small", "mistral"),
        ] {
            assert_eq!(maker(name), Some(mark), "{name}");
        }
        assert_eq!(maker("my-local-model"), None);
        // A word is whole: `o3` inside another word is not OpenAI's.
        assert_eq!(maker("solo3"), None);
    }

    #[test]
    fn a_provider_is_read_from_its_name_then_from_its_kind() {
        assert_eq!(of_provider("openrouter", None), Some("openrouter"));
        assert_eq!(of_provider("LM Studio", None), Some("lmstudio"));
        assert_eq!(of_provider("ollama-home", None), Some("ollama"));
        assert_eq!(of_provider("work-anthropic", None), Some("anthropic"));
        assert_eq!(
            of_provider("provider-1", Some(ProviderKind::Google)),
            Some("google")
        );
        assert_eq!(
            of_provider("provider-1", Some(ProviderKind::OpenAiCompatible)),
            None
        );
        assert_eq!(of_provider("custom", None), None);
    }
}
