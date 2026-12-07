//! Signing in to a kind of provider a plugin brings, and keeping what the sign-in gave.
//! The core opens the page and waits for the browser on this machine; the plugin's
//! program makes the page and turns the answer into a record, which is kept where a
//! provider's key is kept.

use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result, anyhow, ensure};
use dusk_protocol::{
    client::{MissingPlugin, PluginKind, SignIn},
    config::ProviderType,
    plugin::{
        KindAuth,
        contract::provider::{FinishAnswer, FinishArgs, MAX_CREDENTIAL, SignInAnswer, SignInArgs},
    },
};
use tokio::net::TcpListener;
use tracing::{info, warn};

use crate::{
    config::{ApiKey, Config, ProviderConfig, live::LiveConfig},
    providers::{Provider, plugged},
    runtime::{Runtime, start::pick_if_empty},
};

const CALLBACK: &str = "/auth/callback";
/// The browser has this long to come back.
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);

/// The provider a sign-in is kept as: the record stands where a key would.
fn provider(kind: &plugged::Kind, credential: String) -> ProviderConfig {
    ProviderConfig {
        kind: ProviderType::Plugin(kind.id.clone()),
        base_url: kind.spec.base_url.clone(),
        api_key: ApiKey(credential),
        inline_tags: false,
        allow_http: false,
        prices: Default::default(),
        balance: None,
        requests_per_minute: None,
        enabled: true,
        hidden_models: Default::default(),
    }
}

/// The first provider of the config of kind `id`, by name, with its record.
fn signed_in(config: &Config, id: &str) -> Option<(String, String)> {
    config
        .providers()
        .iter()
        .find(|(_, provider)| provider.kind == ProviderType::Plugin(id.to_owned()))
        .map(|(name, provider)| (name.clone(), provider.api_key.0.clone()))
}

/// Keeps the records the plugins renew, and gives the stored one before a renewal: the
/// refresh token may rotate, and another process of this program may have renewed it.
pub(crate) fn keep_renewed(config: Arc<LiveConfig>) {
    let stored = Arc::clone(&config);
    plugged::keep_in(plugged::Store {
        load: Box::new(move |name| {
            // The file and the keychain as they are now, not as this process last saw them.
            let _ = stored.reload();
            let current = stored.current();
            let provider = current.providers().get(name)?;
            Some(provider.api_key.0.clone())
        }),
        save: Box::new(move |name, credential| {
            // Removed meanwhile: nothing to keep.
            config.update(|config| {
                if let Some(saved) = config.providers().get(name) {
                    let mut renewed = saved.clone();
                    renewed.api_key = ApiKey(credential.to_owned());
                    config.set_provider(name.to_owned(), renewed);
                }
            })?;
            Ok(())
        }),
    });
}

impl Runtime {
    /// The kinds the plugins that are on bring, with how their sign-ins stand.
    pub fn plugin_kinds(&self) -> Vec<PluginKind> {
        let config = self.launcher.config.current();
        let notes = self.sign_ins.lock().clone();
        plugged::kinds()
            .into_iter()
            .map(|kind| {
                let sign_in = match (notes.get(&kind.id), signed_in(&config, &kind.id)) {
                    _ if kind.spec.auth == KindAuth::Key => SignIn::SignedOut,
                    (Some(note @ (SignIn::Waiting | SignIn::Failed(_))), _) => note.clone(),
                    (Some(SignIn::SignedIn { account }), Some(_)) => SignIn::SignedIn {
                        account: account.clone(),
                    },
                    // Signed in before this run: who it was is the plugin's to know.
                    (_, Some(_)) => SignIn::SignedIn {
                        account: String::new(),
                    },
                    _ => SignIn::SignedOut,
                };
                PluginKind {
                    id: kind.id,
                    plugin: kind.plugin,
                    spec: kind.spec,
                    sign_in,
                }
            })
            .collect()
    }

    /// The providers of the config that wait for a plugin to bring their kind, by plugin.
    pub fn missing_plugins(&self) -> Vec<MissingPlugin> {
        let mut missing: Vec<MissingPlugin> = Vec::new();
        for (name, provider) in self.launcher.config.current().providers() {
            let ProviderType::Plugin(id) = &provider.kind else {
                continue;
            };
            if plugged::kind(id).is_some() {
                continue;
            }
            let (plugin, notice) = plugged::missing(id);
            match missing.iter_mut().find(|entry| entry.notice == notice) {
                Some(entry) => entry.providers.push(name.clone()),
                None => missing.push(MissingPlugin {
                    plugin: plugin.map(str::to_owned),
                    notice,
                    providers: vec![name.clone()],
                }),
            }
        }
        missing
    }

    /// Starts the sign-in to kind `id`: returns the page for the user's browser, and saves
    /// the provider once they come back from it. Signed in before, the same account signs
    /// in again, under the same name.
    pub async fn sign_in(&self, id: &str) -> Result<String> {
        let kind = plugged::kind(id).ok_or_else(|| anyhow!(plugged::missing(id).1))?;
        ensure!(
            kind.spec.auth == KindAuth::SignIn,
            "{} is connected with a key, not by signing in",
            kind.spec.title
        );
        let config = Arc::clone(&self.launcher.config);
        let earlier = signed_in(&config.current(), id);
        let name = earlier.as_ref().map_or(id, |(name, _)| name).to_owned();
        ensure!(
            earlier.is_some() || !config.current().all_providers().contains_key(&name),
            "a provider named {name} exists; remove or rename it first"
        );
        // One at a time: checked and marked in one step, before anything waits.
        {
            let mut notes = self.sign_ins.lock();
            ensure!(
                notes.get(id) != Some(&SignIn::Waiting),
                "a sign-in is already waiting for the browser"
            );
            notes.insert(id.to_owned(), SignIn::Waiting);
        }
        let started = start(&kind, earlier.map(|(_, record)| record)).await;
        let (url, finish) = match started {
            Ok(started) => started,
            Err(error) => {
                self.sign_ins.lock().remove(id);
                return Err(error);
            }
        };
        let (launcher, notes) = (self.launcher.clone(), Arc::clone(&self.sign_ins));
        let id = id.to_owned();
        tokio::spawn(async move {
            let saved = async {
                let (credential, account) = finish.await?;
                let settings = provider(&kind, credential);
                // Saved first: the session reads the stored record before it renews.
                launcher.config.update(|config| {
                    let mut settings = settings.clone();
                    if let Some(saved) = config.providers().get(&name) {
                        settings.hidden_models = saved.hidden_models.clone();
                    }
                    config.set_provider(name.clone(), settings);
                })?;
                plugged::forget(&name);
                launcher
                    .model
                    .replace_provider(&name, Arc::new(Provider::new(&name, &settings)?));
                anyhow::Ok(account)
            };
            let saved = saved.await;
            let connected = saved.is_ok();
            let note = match saved {
                Ok(account) => {
                    info!("signed in to {}", kind.spec.title);
                    SignIn::SignedIn { account }
                }
                Err(error) => {
                    let error: String = format!("{error:#}").chars().take(200).collect();
                    warn!("sign-in to {} failed: {error}", kind.spec.title);
                    SignIn::Failed(error)
                }
            };
            notes.lock().insert(id, note);
            // The first provider becomes the model; one chosen before stays.
            if connected {
                pick_if_empty(&launcher).await;
            }
        });
        Ok(url)
    }
}

type Finish = std::pin::Pin<Box<dyn std::future::Future<Output = Result<(String, String)>> + Send>>;

/// Asks the plugin for the page, and the wait for the browser that then finishes the
/// sign-in: the record to keep and who signed in.
async fn start(kind: &plugged::Kind, earlier: Option<String>) -> Result<(String, Finish)> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .context("cannot listen for the sign-in redirect")?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}{CALLBACK}");
    let earlier = earlier.filter(|record| !record.is_empty() && record.len() <= MAX_CREDENTIAL);
    let page: SignInAnswer = kind
        .call(
            "sign_in",
            SignInArgs {
                kind: kind.id.clone(),
                redirect_uri,
                earlier: earlier.clone(),
            },
        )
        .await
        .map_err(|error| {
            anyhow!(
                "{} could not start the sign-in: {}",
                kind.plugin,
                error.message
            )
        })?;
    let url = reqwest::Url::parse(&page.url).context("the sign-in page is not an address")?;
    ensure!(url.scheme() == "https", "the sign-in page is not https");
    ensure!(!page.state.is_empty(), "the sign-in has no state to check");
    let kind = kind.clone();
    let finish = async move {
        let wait = crate::mcp::oauth::redirected(&listener, port, CALLBACK, &page.state);
        let callback = tokio::time::timeout(SIGN_IN_TIMEOUT, wait)
            .await
            .map_err(|_| anyhow!("the browser did not come back in time"))??;
        let done: FinishAnswer = kind
            .call(
                "finish_sign_in",
                FinishArgs {
                    kind: kind.id.clone(),
                    callback,
                    pending: page.pending,
                    earlier,
                },
            )
            .await
            .map_err(|error| match error.message.is_empty() {
                true => anyhow!("{} did not finish the sign-in", kind.plugin),
                false => anyhow!("{}", error.message),
            })?;
        ensure!(
            !done.credential.is_empty() && done.credential.len() <= MAX_CREDENTIAL,
            "{} gave no sign-in to keep",
            kind.plugin
        );
        let account = crate::plugins::contract::untrusted::line(&done.account, 100);
        Ok((done.credential, account))
    };
    Ok((page.url, Box::pin(finish) as Finish))
}
