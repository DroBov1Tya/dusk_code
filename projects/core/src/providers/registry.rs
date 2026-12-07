//! Configured providers: built from the config by name, each dispatching to its protocol.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

use anyhow::Result;

use super::{
    anthropic::Anthropic,
    google::Google,
    openai::OpenAiCompatible,
    output::{ChatStream, ModelEvent},
    plugged::{self, SignedIn},
    request::ChatRequest,
    responses::Responses,
    transport::auth::Auth,
};
use crate::{
    BoxFuture,
    config::{Config, Price, ProviderConfig, ProviderKind, ProviderType},
    providers::output::inline_tags::TagSplitter,
};
use dusk_protocol::plugin::KindAuth;

pub use dusk_protocol::model::Model;

/// What the agent needs from a model provider. Tests put a scripted model behind it.
pub trait ModelProvider: Send + Sync {
    /// Returns the catalogue sorted by model ID.
    fn list_models(&self) -> BoxFuture<'_, Vec<Model>>;

    fn stream_chat<'a>(&'a self, request: ChatRequest<'a>) -> BoxFuture<'a, Box<dyn ChatStream>>;
}

/// Providers by config name, in name order.
pub struct ProviderRegistry {
    providers: BTreeMap<String, Arc<Provider>>,
}

pub struct Provider {
    adapter: ProviderAdapter,
    inline_tags: bool,
    prices: BTreeMap<String, Price>,
    rate: Option<super::rate::TokenBucket>,
    account: super::Account,
    /// The sign-in of a plugin's kind, which may list the models and the plan's use.
    signed_in: Option<SignedIn>,
}

enum ProviderAdapter {
    OpenAiCompatible(OpenAiCompatible),
    Responses(Responses),
    Anthropic(Anthropic),
    Google(Google),
}

struct ProviderStream {
    adapter: Box<dyn ChatStream>,
    tags: Option<TagSplitter>,
    pending: VecDeque<ModelEvent>,
    /// The model's price, for a usage report that comes without a cost.
    price: Option<Price>,
}

impl ProviderRegistry {
    /// Builds adapters without making any network requests. A provider switched off is
    /// left out, so nothing can ask it, choose it or discover a model on it; so is one of a
    /// plugin's kind while no plugin that is on brings it, and it is kept for when one does.
    pub fn from_config(config: &Config) -> Result<Self> {
        let mut providers = BTreeMap::new();
        for (name, settings) in &config.all_providers() {
            if !settings.enabled {
                continue;
            }
            if let ProviderType::Plugin(id) = &settings.kind
                && plugged::kind(id).is_none()
            {
                tracing::debug!("provider {name} waits for a plugin that brings {id}");
                continue;
            }
            providers.insert(name.clone(), Arc::new(Provider::new(name, settings)?));
        }
        Ok(Self { providers })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.providers.keys().map(String::as_str)
    }

    pub fn provider(&self, name: &str) -> Option<Arc<Provider>> {
        self.providers.get(name).cloned()
    }
}

/// Validates endpoint security and optional credentials without a network request.
pub fn validate_provider(name: &str, settings: &ProviderConfig) -> Result<()> {
    Provider::new(name, settings).map(drop)
}

impl Provider {
    /// The provider saved as `name`; a sign-in's session goes by that name.
    pub fn new(name: &str, settings: &ProviderConfig) -> Result<Self> {
        for (model, price) in &settings.prices {
            super::cost::check(model, price)?;
        }
        anyhow::ensure!(
            settings
                .requests_per_minute
                .is_none_or(|limit| (1..=100_000).contains(&limit)),
            "requests_per_minute must be from 1 to 100000"
        );
        let account = super::Account::of(settings);
        let (api, auth) = match &settings.kind {
            ProviderType::Builtin(api) => (*api, Auth::key(settings)?),
            ProviderType::Plugin(id) => {
                let kind =
                    plugged::kind(id).ok_or_else(|| anyhow::anyhow!(plugged::missing(id).1))?;
                let auth = match kind.spec.auth {
                    KindAuth::Key => Auth::key(settings)?,
                    KindAuth::SignIn => {
                        // The sign-in's headers are for the kind's own server alone.
                        anyhow::ensure!(
                            settings.base_url.trim_end_matches('/')
                                == kind.spec.base_url.trim_end_matches('/'),
                            "a sign-in to {} works only with {}",
                            kind.spec.title,
                            kind.spec.base_url
                        );
                        Auth::SignedIn(Box::new(SignedIn::new(
                            kind.clone(),
                            name,
                            &settings.api_key.0,
                            account,
                        )))
                    }
                };
                (kind.spec.api, auth)
            }
        };
        let signed_in = match &auth {
            Auth::SignedIn(signed_in) => Some((**signed_in).clone()),
            Auth::Key(_) => None,
        };
        let adapter = match api {
            ProviderKind::OpenAiCompatible => {
                ProviderAdapter::OpenAiCompatible(OpenAiCompatible::new(settings, auth)?)
            }
            ProviderKind::Responses => ProviderAdapter::Responses(Responses::new(settings, auth)?),
            ProviderKind::Anthropic => ProviderAdapter::Anthropic(Anthropic::new(settings)?),
            ProviderKind::Google => ProviderAdapter::Google(Google::new(settings)?),
        };
        Ok(Self {
            adapter,
            inline_tags: settings.inline_tags,
            prices: settings.prices.clone(),
            rate: settings
                .requests_per_minute
                .map(super::rate::TokenBucket::new),
            account,
            signed_in,
        })
    }

    /// The rate limits the account's last answer reported, to any provider built for it.
    pub fn limits(&self) -> Option<dusk_protocol::model::RateLimits> {
        self.account.limits()
    }
}

impl ModelProvider for Provider {
    fn list_models(&self) -> BoxFuture<'_, Vec<Model>> {
        Box::pin(async move {
            if let Some(signed_in) = &self.signed_in
                && let Some(models) = signed_in.models().await?
            {
                return Ok(models);
            }
            match &self.adapter {
                ProviderAdapter::OpenAiCompatible(adapter) => adapter.list_models().await,
                ProviderAdapter::Responses(adapter) => adapter.list_models().await,
                ProviderAdapter::Anthropic(adapter) => adapter.list_models().await,
                ProviderAdapter::Google(adapter) => adapter.list_models().await,
            }
        })
    }

    fn stream_chat<'a>(&'a self, request: ChatRequest<'a>) -> BoxFuture<'a, Box<dyn ChatStream>> {
        Box::pin(async move {
            if let Some(rate) = &self.rate {
                rate.take().await;
            }
            let price = self.prices.get(request.model).copied();
            let adapter: Box<dyn ChatStream> = match &self.adapter {
                ProviderAdapter::OpenAiCompatible(adapter) => {
                    Box::new(adapter.stream_chat(request).await?)
                }
                ProviderAdapter::Responses(adapter) => {
                    Box::new(adapter.stream_chat(request).await?)
                }
                ProviderAdapter::Anthropic(adapter) => {
                    Box::new(adapter.stream_chat(request).await?)
                }
                ProviderAdapter::Google(adapter) => Box::new(adapter.stream_chat(request).await?),
            };
            if let Some(signed_in) = &self.signed_in {
                signed_in.after_turn();
            }
            let stream = ProviderStream {
                adapter,
                tags: self.inline_tags.then(TagSplitter::default),
                pending: VecDeque::new(),
                price,
            };
            Ok(Box::new(stream) as Box<dyn ChatStream>)
        })
    }
}

impl ChatStream for ProviderStream {
    fn next_event(&mut self) -> BoxFuture<'_, Option<ModelEvent>> {
        Box::pin(async move {
            loop {
                if let Some(event) = self.pending.pop_front() {
                    return Ok(Some(event));
                }
                let mut event = self.adapter.next_event().await?;
                if let (Some(ModelEvent::Usage(usage)), Some(price)) = (&mut event, &self.price)
                    && usage.cost.is_none()
                {
                    usage.cost = super::cost::priced(price, usage);
                }
                let Some(tags) = &mut self.tags else {
                    return Ok(event);
                };
                match event {
                    Some(ModelEvent::Text(text)) => self.pending.extend(tags.feed(&text)?),
                    Some(finished @ ModelEvent::Finished(_)) => {
                        self.pending.extend(tags.finish()?);
                        self.pending.push_back(finished);
                    }
                    other => return Ok(other),
                }
            }
        })
    }
}
