//! The connect form every client draws: the kinds of provider to choose from, what each
//! needs filled in, and the checks of what is typed before anything is sent.

use crate::{
    client::{PluginKind, SignIn},
    config::{ProviderKind, ProviderType},
    model::CheckFailure,
    plugin::KindAuth,
};

/// What a kind of provider asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// A server's address, and a key only if it wants one.
    Address,
    /// A key for the kind's own server.
    Key,
    /// A sign-in in the browser, run by the plugin that brings the kind.
    SignIn,
}

/// One kind the form offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectKind {
    pub kind: ProviderType,
    pub title: String,
    pub about: String,
    pub needs: Needs,
    /// Where the user gets a key, for a key kind.
    pub key_url: Option<String>,
    /// How its sign-in stands, for a sign-in kind.
    pub sign_in: SignIn,
}

/// Local servers people run, as `(title, address)`, to fill the address with one click.
pub const LOCAL_SERVERS: [(&str, &str); 2] = [
    ("Ollama", "http://127.0.0.1:11434/v1"),
    ("LM Studio", "http://127.0.0.1:1234/v1"),
];

impl ConnectKind {
    /// Custom, Anthropic and Google AI, then the kinds the plugins that are on bring.
    pub fn all(plugin_kinds: &[PluginKind]) -> Vec<Self> {
        let builtin = |kind: ProviderKind, title: &str, about: &str, needs, key_url: &str| Self {
            kind: kind.into(),
            title: title.into(),
            about: about.into(),
            needs,
            key_url: Some(key_url.to_owned()).filter(|url| !url.is_empty()),
            sign_in: SignIn::SignedOut,
        };
        let mut kinds = vec![
            builtin(
                ProviderKind::OpenAiCompatible,
                "Custom",
                "Any server with the OpenAI API",
                Needs::Address,
                "",
            ),
            builtin(
                ProviderKind::Anthropic,
                "Anthropic",
                "Claude models with an API key",
                Needs::Key,
                "https://console.anthropic.com/settings/keys",
            ),
            builtin(
                ProviderKind::Google,
                "Google AI",
                "Gemini models with an API key",
                Needs::Key,
                "https://aistudio.google.com/apikey",
            ),
        ];
        kinds.extend(plugin_kinds.iter().map(|plugged| Self {
            kind: ProviderType::Plugin(plugged.id.clone()),
            title: plugged.spec.title.clone(),
            about: plugged.spec.about.clone(),
            needs: match plugged.spec.auth {
                KindAuth::Key => Needs::Key,
                KindAuth::SignIn => Needs::SignIn,
            },
            key_url: plugged.spec.key_url.clone(),
            sign_in: plugged.sign_in.clone(),
        }));
        kinds
    }

    /// The kind of `all` that `kind` names.
    pub fn find(plugin_kinds: &[PluginKind], kind: &ProviderType) -> Option<Self> {
        Self::all(plugin_kinds)
            .into_iter()
            .find(|offered| offered.kind == *kind)
    }

    /// The id the kind's mark and a provider's default name are read from.
    pub fn id(&self) -> String {
        self.kind.name()
    }

    /// The address to connect to: the one typed for a custom server, else the kind's own;
    /// empty for a plugin's kind, which the core fills in.
    pub fn base_url(&self, typed: &str) -> String {
        match (&self.kind, self.needs) {
            (_, Needs::Address) => check_address(typed).unwrap_or_default(),
            (ProviderType::Builtin(kind), _) => kind.base_url().unwrap_or_default().to_owned(),
            (ProviderType::Plugin(_), _) => String::new(),
        }
    }

    /// Whether what is typed is enough to connect.
    pub fn ready(&self, address: &str, key: &str) -> bool {
        match self.needs {
            Needs::Address => check_address(address).is_ok(),
            Needs::Key => !key.trim().is_empty(),
            Needs::SignIn => false,
        }
    }

    /// The name the provider is saved under when none is typed: a custom server's host,
    /// a local one's server by its port, or the kind's id, numbered past the names `taken`.
    pub fn default_name(&self, address: &str, taken: &[&str]) -> Option<String> {
        let base = match self.needs {
            Needs::Address => local_name(address).or_else(|| host(address))?,
            _ => self.id(),
        };
        (1..100)
            .map(|n| match n {
                1 => base.clone(),
                n => format!("{base}-{n}"),
            })
            .find(|name| !taken.contains(&name.as_str()))
    }
}

/// The name of a server on this machine: the local server whose address it has, else
/// `local`; none for another machine.
fn local_name(address: &str) -> Option<String> {
    let address = check_address(address).ok()?;
    if !matches!(host(&address)?.as_str(), "127.0.0.1" | "::1" | "localhost") {
        return None;
    }
    let known = LOCAL_SERVERS
        .iter()
        .find(|(_, url)| address == *url)
        .map(|(title, _)| title.to_ascii_lowercase().replace(' ', "-"));
    Some(known.unwrap_or_else(|| "local".into()))
}

/// The address as it is sent: trimmed and without a slash at its end; or why it cannot be.
pub fn check_address(typed: &str) -> Result<String, &'static str> {
    let address = typed.trim().trim_end_matches('/');
    if address.is_empty() {
        return Err("Type the server's address.");
    }
    let Some((scheme, rest)) = address.split_once("://") else {
        return Err("Start the address with http:// or https://.");
    };
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return Err("Start the address with http:// or https://.");
    }
    if rest.chars().any(char::is_whitespace) {
        return Err("An address has no spaces.");
    }
    if host(address).is_none() {
        return Err("Name the server after the //, such as 127.0.0.1:11434.");
    }
    Ok(address.to_owned())
}

/// The core's own limit on a provider's name.
const MAX_NAME: usize = 40;

/// `api.example.com` from `https://user@API.example.com:8443/v1?x`; nothing for odd input.
pub fn host(address: &str) -> Option<String> {
    let address = address.trim();
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match host_port.strip_prefix('[') {
        Some(bracketed) => bracketed.split_once(']')?.0,
        None => host_port.split(':').next()?,
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let plain = host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'));
    (!host.is_empty() && host.len() <= MAX_NAME && plain).then_some(host)
}

/// Whether the sign-in page the core answered may be opened in the browser.
pub fn sign_in_page(url: &str) -> bool {
    url.starts_with("https://")
}

/// One plain line for the kind of a failed check, before the core's own words.
pub fn failure_headline(failure: Option<CheckFailure>) -> Option<&'static str> {
    match failure? {
        CheckFailure::Unreachable => Some("Cannot reach this address."),
        CheckFailure::Refused => Some("The server refused the key."),
        CheckFailure::NotCompatible => Some("The server did not answer like the API it should."),
    }
}

/// How a sign-in stands, as one line; none while signed out.
pub fn sign_in_line(sign_in: &SignIn) -> Option<String> {
    match sign_in {
        SignIn::SignedOut => None,
        SignIn::Waiting => Some("Waiting for the sign-in in your browser...".into()),
        SignIn::SignedIn { account } if account.is_empty() => Some("Signed in".into()),
        SignIn::SignedIn { account } => Some(format!("Signed in as {account}")),
        SignIn::Failed(error) => Some(format!("Failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_trimmed_or_said_wrong() {
        assert_eq!(
            check_address(" http://127.0.0.1:11434/v1/ "),
            Ok("http://127.0.0.1:11434/v1".into())
        );
        assert!(check_address("").is_err());
        assert!(check_address("localhost:11434").is_err());
        assert!(check_address("ftp://host").is_err());
        assert!(check_address("https://").is_err());
        assert!(check_address("https://a b/v1").is_err());
    }

    #[test]
    fn takes_the_host_and_refuses_odd_input() {
        assert_eq!(
            host(" https://user:pw@API.Example.com.:8443/v1?x#y "),
            Some("api.example.com".into())
        );
        assert_eq!(host("http://localhost:11434/v1"), Some("localhost".into()));
        assert_eq!(host("http://[::1]:8080/v1"), Some("::1".into()));
        assert_eq!(host("192.168.1.5:1234"), Some("192.168.1.5".into()));
        for odd in ["", "   ", "https://", "http://[::1", "http://a b/v1"] {
            assert_eq!(host(odd), None, "{odd:?}");
        }
        assert_eq!(host(&format!("https://{}.com", "a".repeat(40))), None);
    }

    #[test]
    fn a_kind_says_what_it_needs_and_names_itself() {
        let kinds = ConnectKind::all(&[]);
        let custom = &kinds[0];
        assert_eq!(custom.needs, Needs::Address);
        assert!(custom.ready("http://127.0.0.1:1234/v1", ""));
        assert!(!custom.ready("localhost", "key"));
        assert_eq!(
            custom.default_name("http://127.0.0.1:1234/v1", &["lm-studio"]),
            Some("lm-studio-2".into())
        );
        assert_eq!(
            custom.default_name("http://[::1]:8080/v1", &[]),
            Some("local".into())
        );
        assert_eq!(
            custom.default_name("https://api.example.com/v1", &[]),
            Some("api.example.com".into())
        );
        let anthropic = &kinds[1];
        assert!(!anthropic.ready("", " "));
        assert!(anthropic.ready("", "sk"));
        assert_eq!(anthropic.default_name("", &[]), Some("anthropic".into()));
        assert_eq!(
            anthropic.base_url("ignored"),
            "https://api.anthropic.com/v1"
        );
    }
}
