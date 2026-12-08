//! What a plugin's broker lets out: the origins it may reach, the public addresses they
//! resolve to, and the keys it puts into requests for the origins each was given for.

use std::{net::SocketAddr, sync::Arc};

use anyhow::{Context, Result, ensure};
use dusk_protocol::client::Secret;
use parking_lot::Mutex;
use reqwest::Url;

use crate::net::public;

const KEY_OPEN: &str = "{{key:";
const KEY_CLOSE: &str = "}}";

/// Scheme, host and port: where a request goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub(super) scheme: String,
    pub(super) host: String,
    pub(super) port: u16,
}

impl Origin {
    /// An origin as a manifest names it: `https://host[:port]`, nothing more.
    pub fn parse(text: &str) -> Result<Self> {
        let url = Url::parse(text).with_context(|| format!("{text} is not an origin"))?;
        ensure!(
            url.path() == "/" && url.query().is_none() && url.fragment().is_none(),
            "{text} is not an origin: no path, query or fragment"
        );
        ensure!(
            url.username().is_empty() && url.password().is_none(),
            "{text} is not an origin: no user or password"
        );
        let origin = Self::of(&url)?;
        ensure!(
            origin.scheme == "https",
            "{text}: a plugin reaches https origins only"
        );
        Ok(origin)
    }

    /// The origin of an address the user typed into a plugin's setting: https anywhere,
    /// or http to this machine or a private network, as a provider's address may be.
    pub fn typed(text: &str) -> Result<Self> {
        let url = Url::parse(text.trim()).with_context(|| format!("{text} is not an address"))?;
        ensure!(
            url.username().is_empty() && url.password().is_none(),
            "{text}: no user or password in the address"
        );
        let plain_here = crate::providers::is_loopback(&url)
            || crate::providers::transport::http::is_private(&url);
        ensure!(
            url.scheme() == "https" || plain_here,
            "{text}: https, or http to this machine or a private network"
        );
        Self::of(&url)
    }

    pub(super) fn of(url: &Url) -> Result<Self> {
        Ok(Self {
            scheme: url.scheme().to_owned(),
            host: url
                .host_str()
                .context("the target has no host")?
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_ascii_lowercase(),
            port: url
                .port_or_known_default()
                .context("the target has no port")?,
        })
    }
}

/// One of the plugin's keys, with the origins it may go to.
#[derive(Clone)]
pub struct Key {
    pub name: String,
    pub value: Secret,
    pub origins: Vec<Origin>,
}

pub struct Policy {
    /// What the plugin's programs prove they are with.
    pub token: Secret,
    pub origins: Vec<Origin>,
    /// Origins the user typed into the plugin's settings, which may be on this machine
    /// or a private network, and over http there.
    pub typed: Vec<Origin>,
    pub keys: Vec<Key>,
    /// Keys the core lends for one call, such as a provider's key for reading its
    /// account; shared by every policy the broker is given, so a new one keeps them.
    pub(super) lent: Lent,
    /// Off only in tests, which serve on this machine.
    pub(crate) public_only: bool,
}

/// The keys lent now, each until its [`LentKey`] is dropped.
#[derive(Clone, Default)]
pub struct Lent(Arc<Mutex<Vec<Key>>>);

impl Lent {
    /// Lends `value` under a name of its own for requests to `origin`, until the guard
    /// is dropped. The guard's `placeholder` is what a request carries in its place.
    pub fn lend(&self, value: Secret, origin: Origin) -> LentKey {
        let name = format!("lent-{}", uuid::Uuid::new_v4().simple());
        self.0.lock().push(Key {
            name: name.clone(),
            value,
            origins: vec![origin],
        });
        LentKey {
            lent: self.clone(),
            name,
        }
    }
}

/// A key lent to the broker; taken back when dropped.
pub struct LentKey {
    lent: Lent,
    name: String,
}

impl LentKey {
    /// `{{key:<name>}}`, which the broker replaces with the key.
    pub fn placeholder(&self) -> String {
        format!("{KEY_OPEN}{}{KEY_CLOSE}", self.name)
    }
}

impl Drop for LentKey {
    fn drop(&mut self) {
        self.lent.0.lock().retain(|key| key.name != self.name);
    }
}

impl Policy {
    pub fn new(token: Secret, origins: Vec<Origin>, keys: Vec<Key>) -> Self {
        Self {
            token,
            origins,
            typed: Vec::new(),
            keys,
            lent: Lent::default(),
            public_only: true,
        }
    }

    pub(super) fn allows(&self, origin: &Origin) -> bool {
        self.origins.contains(origin) || self.typed.contains(origin)
    }

    /// Whether requests to `origin` must be public and over https: all but the ones the
    /// user typed.
    pub(super) fn public_for(&self, origin: &Origin) -> bool {
        self.public_only && !self.typed.contains(origin)
    }

    /// Where `origin`'s host resolves to, when every address is a public one or the user
    /// typed the origin. A name a fake-IP proxy answered passes: the addresses are pinned,
    /// and its tunnel catches them.
    pub(super) async fn resolve(&self, origin: &Origin) -> Result<Vec<SocketAddr>> {
        let (host, port) = (origin.host.as_str(), origin.port);
        if self.public_for(origin) {
            return public::resolve(host, port).await;
        }
        let addresses = public::lookup(host, port)
            .await
            .context("cannot resolve the host")?;
        ensure!(!addresses.is_empty(), "the host has no address");
        Ok(addresses)
    }

    /// `text` with each `{{key:name}}` replaced by the key, when `origin` is one the key
    /// was given for. The values put in, to keep them out of the answer.
    pub(super) fn put_keys(&self, text: &str, origin: &Origin) -> Result<(String, Vec<Secret>)> {
        let mut out = String::with_capacity(text.len());
        let mut used = Vec::new();
        if !text.contains(KEY_OPEN) {
            return Ok((text.to_owned(), used));
        }
        let lent = self.lent.0.lock();
        let mut rest = text;
        while let Some(start) = rest.find(KEY_OPEN) {
            out.push_str(&rest[..start]);
            let after = &rest[start + KEY_OPEN.len()..];
            let end = after
                .find(KEY_CLOSE)
                .context("a key placeholder is not closed")?;
            let name = &after[..end];
            let key = self
                .keys
                .iter()
                .chain(lent.iter())
                .find(|key| key.name == name)
                .with_context(|| format!("the plugin has no key {name}"))?;
            ensure!(
                key.origins.contains(origin),
                "the key {name} is not for this origin"
            );
            out.push_str(&key.value.0);
            used.push(key.value.clone());
            rest = &after[end + KEY_CLOSE.len()..];
        }
        out.push_str(rest);
        Ok((out, used))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_https_origin_is_one() {
        let origin = Origin::parse("https://API.telegram.org").unwrap();
        assert_eq!(origin.host, "api.telegram.org");
        assert_eq!(origin.port, 443);
        for wrong in [
            "http://api.telegram.org",
            "https://api.telegram.org/bot",
            "https://user:pass@api.telegram.org",
            "https://api.telegram.org?x=1",
            "api.telegram.org",
        ] {
            assert!(Origin::parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_typed_address_may_be_plain_only_here_or_on_a_private_network() {
        assert_eq!(
            Origin::typed("https://collector.example.com/v1/metrics").unwrap(),
            Origin::parse("https://collector.example.com").unwrap()
        );
        for plain in [
            "http://127.0.0.1:4318/v1/metrics",
            "http://localhost:4318",
            "http://10.0.0.5:4318",
        ] {
            assert!(Origin::typed(plain).is_ok(), "{plain}");
        }
        for wrong in [
            "http://collector.example.com",
            "https://u:p@example.com",
            "ftp://x",
            "x",
        ] {
            assert!(Origin::typed(wrong).is_err(), "{wrong}");
        }
        let mut policy = Policy::new(Secret("t".into()), Vec::new(), Vec::new());
        let typed = Origin::typed("http://127.0.0.1:4318").unwrap();
        assert!(!policy.allows(&typed));
        policy.typed.push(typed.clone());
        assert!(policy.allows(&typed) && !policy.public_for(&typed));
    }

    #[test]
    fn a_key_goes_only_to_its_origin() {
        let telegram = Origin::parse("https://api.telegram.org").unwrap();
        let other = Origin::parse("https://example.com").unwrap();
        let policy = Policy::new(
            Secret("capability".into()),
            vec![telegram.clone(), other.clone()],
            vec![Key {
                name: "token".into(),
                value: Secret("123:abc".into()),
                origins: vec![telegram.clone()],
            }],
        );
        let (text, used) = policy
            .put_keys("/bot{{key:token}}/getMe", &telegram)
            .unwrap();
        assert_eq!(text, "/bot123:abc/getMe");
        assert_eq!(used.len(), 1);
        assert!(policy.put_keys("/{{key:token}}", &other).is_err());
        assert!(policy.put_keys("/{{key:other}}", &telegram).is_err());
        assert!(policy.put_keys("/{{key:token", &telegram).is_err());
    }

    #[test]
    fn a_lent_key_goes_only_to_its_origin_and_only_while_lent() {
        let provider = Origin::parse("https://api.example.com").unwrap();
        let other = Origin::parse("https://example.com").unwrap();
        let policy = Policy::new(Secret("t".into()), vec![provider.clone()], Vec::new());
        let lent = policy.lent.lend(Secret("sk-1".into()), provider.clone());
        let header = lent.placeholder();
        assert_eq!(policy.put_keys(&header, &provider).unwrap().0, "sk-1");
        assert!(policy.put_keys(&header, &other).is_err());
        drop(lent);
        assert!(policy.put_keys(&header, &provider).is_err());
    }
}
