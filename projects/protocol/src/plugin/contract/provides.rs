//! What a plugin's manifest says it implements: one optional field per contract the
//! core knows. The values are checked when the manifest loads; this is their shape.

use std::collections::BTreeMap;

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

/// No `deny_unknown_fields`: `unknown` catches a contract this core does not know, so
/// the manifest's error can name it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Provides {
    /// The contract program, one for all the plugin's contracts; `./` is the plugin's
    /// folder.
    #[serde(default)]
    pub command: Vec<String>,
    #[serde(default)]
    pub forge: Option<ForgeProvides>,
    #[serde(default)]
    pub provider: Option<super::provider::ProviderProvides>,
    #[serde(flatten, skip_serializing)]
    pub unknown: BTreeMap<String, IgnoredAny>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForgeProvides {
    /// Contract versions the program speaks.
    pub versions: Vec<u32>,
    /// Git remote hosts it serves.
    pub hosts: Vec<String>,
}

impl Provides {
    /// One line per contract, as the user is asked.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(forge) = &self.forge {
            lines.push(format!(
                "serves pull requests and CI for {}",
                forge.hosts.join(", ")
            ));
        }
        if let Some(provider) = &self.provider {
            lines.push(provider.line());
        }
        lines
    }

    /// Whether `self` serves every contract and host `wanted` does; an update that
    /// fails this asks for more than the installed plugin was allowed.
    pub fn covers(&self, wanted: &Provides) -> bool {
        let forge = match (&wanted.forge, &self.forge) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(want), Some(have)) => want.hosts.iter().all(|host| have.hosts.contains(host)),
        };
        // The same kinds, each let in the same way: a kind that comes to sign in, or to
        // read its account with the key, is more.
        let provider = match (&wanted.provider, &self.provider) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(want), Some(have)) => want.kinds.iter().all(|(id, spec)| {
                have.kinds
                    .get(id)
                    .is_some_and(|had| had.auth == spec.auth && (had.account || !spec.account))
            }),
        };
        forge && provider
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(yaml: &str) -> Provides {
        serde_json::from_str(yaml).unwrap()
    }

    #[test]
    fn unknown_contract_is_named_and_unknown_field_refused() {
        let provides = read(r#"{"command":["./p"],"speech":{"x":1}}"#);
        assert_eq!(provides.unknown.keys().collect::<Vec<_>>(), ["speech"]);
        assert!(
            serde_json::from_str::<Provides>(r#"{"forge":{"versions":[1],"hosts":[],"x":1}}"#)
                .is_err()
        );
    }

    #[test]
    fn lines_and_covers() {
        let forge = |hosts: &[&str]| Provides {
            forge: Some(ForgeProvides {
                versions: vec![1],
                hosts: hosts.iter().map(|h| h.to_string()).collect(),
            }),
            ..Default::default()
        };
        let both = forge(&["a.com", "b.com"]);
        assert_eq!(
            both.lines(),
            ["serves pull requests and CI for a.com, b.com"]
        );
        assert!(both.covers(&forge(&["b.com"])));
        assert!(!forge(&["a.com"]).covers(&both));
        assert!(!Provides::default().covers(&both));
        assert!(Provides::default().covers(&Provides::default()));

        let kind = |account: bool| Provides {
            provider: Some(crate::plugin::ProviderProvides {
                versions: vec![1],
                kinds: [(
                    "k".to_owned(),
                    crate::plugin::KindSpec {
                        title: "K".into(),
                        about: String::new(),
                        api: crate::config::ProviderKind::OpenAiCompatible,
                        base_url: "https://k.example/v1".into(),
                        auth: crate::plugin::KindAuth::Key,
                        key_url: None,
                        usage_url: None,
                        account,
                    },
                )]
                .into(),
            }),
            ..Default::default()
        };
        // Reading the account with the key is asking for more.
        assert!(!kind(false).covers(&kind(true)));
        assert!(kind(true).covers(&kind(false)));
    }
}
