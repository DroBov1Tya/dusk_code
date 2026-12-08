//! The provider contract, version 1: a plugin brings kinds of model provider. The core
//! makes every model request itself; the plugin says which API a kind speaks and, for a
//! kind the user signs in to, runs the sign-in and gives the headers each request carries.
//! A sign-in's record is the plugin's own, opaque to the core, which keeps it in the
//! system keychain as the provider's key and hands it in with each call. A `key` kind may
//! also read its account (balance and usage windows) with the provider's key, which the
//! core's broker puts into the plugin's requests; the plugin never sees it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::ProviderKind;
use crate::model::{Balance, WindowAmount};

/// The versions the core speaks, newest last.
pub const VERSIONS: [u32; 1] = [1];
/// A plugin brings this many kinds at most.
pub const MAX_KINDS: usize = 8;
/// A sign-in's record, as a call carries it, is at most this long.
pub const MAX_CREDENTIAL: usize = 64 * 1024;

/// What `provides.provider` says in a manifest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderProvides {
    pub versions: Vec<u32>,
    /// By the id a provider's `kind:` names.
    pub kinds: BTreeMap<String, KindSpec>,
}

/// One kind of provider a plugin brings.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindSpec {
    /// What the connect form calls it.
    pub title: String,
    /// A line under the title.
    #[serde(default)]
    pub about: String,
    /// The API its server speaks: `openai_compatible` or `responses`.
    pub api: ProviderKind,
    pub base_url: String,
    pub auth: KindAuth,
    /// Where the user gets a key, for a `key` kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_url: Option<String>,
    /// Where the user sees what the account has used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_url: Option<String>,
    /// A `key` kind whose program answers `account`: the core asks it for the balance
    /// and usage windows when the provider is checked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub account: bool,
}

/// How a kind's requests are let in.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindAuth {
    /// An API key the user pastes; the core sends it as a bearer token.
    Key,
    /// A sign-in in the browser, run by the plugin's program.
    SignIn,
}

/// `sign_in`: the page to send the user to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInArgs {
    pub kind: String,
    /// Where the browser comes back to; the core listens there.
    pub redirect_uri: String,
    /// The record of the account signed in before, to sign it in again.
    pub earlier: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInAnswer {
    pub url: String,
    /// The `state` the page carries; the callback must bring it back.
    pub state: String,
    /// Handed back to `finish_sign_in` unchanged.
    #[serde(default)]
    pub pending: String,
}

/// `finish_sign_in`: what the browser came back with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishArgs {
    pub kind: String,
    /// The whole callback URL, its query included.
    pub callback: String,
    pub pending: String,
    pub earlier: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishAnswer {
    pub credential: String,
    /// Who signed in, for "Signed in as ...".
    #[serde(default)]
    pub account: String,
}

/// `headers`, `models` and `usage`: a call about a signed-in provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedInArgs {
    pub kind: String,
    pub credential: String,
    /// `headers` only: the server refused the headers given last; renew them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refused: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadersAnswer {
    pub headers: BTreeMap<String, String>,
    /// Seconds the headers may be used for.
    #[serde(default)]
    pub expires_in: Option<u64>,
    /// The record renewed, to keep in place of the old one.
    #[serde(default)]
    pub credential: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelsAnswer {
    #[serde(default)]
    pub models: Vec<ModelEntry>,
    #[serde(default)]
    pub usage: Vec<UsageWindow>,
    #[serde(default)]
    pub credential: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelEntry {
    pub id: String,
    #[serde(default)]
    pub context_window: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UsageAnswer {
    #[serde(default)]
    pub usage: Vec<UsageWindow>,
    #[serde(default)]
    pub credential: Option<String>,
}

/// One window of an account's use, as a share.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageWindow {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub minutes: Option<u64>,
    pub used_percent: f64,
    /// Seconds until it is empty again.
    #[serde(default)]
    pub resets_in: Option<u64>,
    /// What was used of how much, when the provider counts it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<WindowAmount>,
}

/// `account`: a call about a provider of a `key` kind that reads its account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountArgs {
    pub kind: String,
    /// The provider's base URL; its origin is where `key` is put in.
    pub base_url: String,
    /// Written where the key goes, in a header value or the URL of a request to the
    /// origin of `base_url`: the core's broker puts the key in on the way.
    pub key: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AccountAnswer {
    /// The money left on the account; none when the provider says nothing of it.
    #[serde(default)]
    pub balance: Option<Balance>,
    #[serde(default)]
    pub usage: Vec<UsageWindow>,
}

impl ProviderProvides {
    /// What is wrong with the declaration, if anything.
    pub fn problem(&self) -> Option<String> {
        if self.versions.is_empty() || self.versions.len() > 4 || self.versions.contains(&0) {
            return Some("provider versions are 1 to 4 positive numbers".into());
        }
        if self.kinds.is_empty() || self.kinds.len() > MAX_KINDS {
            return Some(format!("a plugin brings 1 to {MAX_KINDS} provider kinds"));
        }
        for (id, spec) in &self.kinds {
            let plain = !id.is_empty()
                && id.len() <= 32
                && id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
            if !plain || ProviderKind::NAMES.contains(&id.as_str()) {
                return Some(format!("`{id}` cannot name a provider kind"));
            }
            let title = spec.title.trim();
            if title.is_empty() || title.chars().count() > 40 || title.contains('\n') {
                return Some(format!(
                    "the title of `{id}` is one line of 1 to 40 characters"
                ));
            }
            if spec.about.chars().count() > 120 || spec.about.contains('\n') {
                return Some(format!(
                    "the about of `{id}` is one line of 120 characters at most"
                ));
            }
            if !matches!(
                spec.api,
                ProviderKind::OpenAiCompatible | ProviderKind::Responses
            ) {
                return Some(format!("`{id}` speaks openai_compatible or responses"));
            }
            let links = [
                Some(&spec.base_url),
                spec.key_url.as_ref(),
                spec.usage_url.as_ref(),
            ];
            if links
                .into_iter()
                .flatten()
                .any(|link| !link.starts_with("https://"))
            {
                return Some(format!("the addresses of `{id}` are https"));
            }
            if spec.account && spec.auth != KindAuth::Key {
                return Some(format!("only a key kind reads its account, not `{id}`"));
            }
        }
        None
    }

    /// The line the user is asked about.
    pub fn line(&self) -> String {
        let titles: Vec<&str> = self
            .kinds
            .values()
            .map(|spec| spec.title.as_str())
            .collect();
        let signs_in = self
            .kinds
            .values()
            .any(|spec| spec.auth == KindAuth::SignIn);
        let mut line = format!("brings the model providers {}", titles.join(", "));
        if signs_in {
            line.push_str("; it runs their sign-in and is handed that sign-in on each use");
        }
        if self.kinds.values().any(|spec| spec.account) {
            line.push_str(
                "; it reads their balance and usage with your key, which the core puts into \
                 its requests to the provider without showing it",
            );
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(auth: KindAuth) -> KindSpec {
        KindSpec {
            title: "ChatGPT".into(),
            about: String::new(),
            api: ProviderKind::Responses,
            base_url: "https://api.openai.com/v1".into(),
            auth,
            key_url: None,
            usage_url: None,
            account: false,
        }
    }

    #[test]
    fn a_kind_is_checked_and_shown_as_a_line() {
        let mut provides = ProviderProvides {
            versions: vec![1],
            kinds: [("chatgpt".to_owned(), spec(KindAuth::SignIn))].into(),
        };
        assert_eq!(provides.problem(), None);
        assert!(provides.line().contains("ChatGPT; it runs their sign-in"));
        provides.kinds.insert("google".into(), spec(KindAuth::Key));
        assert!(provides.problem().is_some());
        provides.kinds.remove("google");
        provides.kinds.get_mut("chatgpt").unwrap().base_url = "http://x".into();
        assert!(provides.problem().is_some());
    }

    #[test]
    fn only_a_key_kind_reads_its_account_and_says_so() {
        let mut provides = ProviderProvides {
            versions: vec![1],
            kinds: [("nanogpt".to_owned(), spec(KindAuth::Key))].into(),
        };
        provides.kinds.get_mut("nanogpt").unwrap().account = true;
        assert_eq!(provides.problem(), None);
        assert!(
            provides
                .line()
                .contains("reads their balance and usage with your key")
        );
        provides.kinds.get_mut("nanogpt").unwrap().auth = KindAuth::SignIn;
        assert!(provides.problem().is_some());
    }
}
