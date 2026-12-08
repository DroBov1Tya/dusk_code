//! Kinds of provider that plugins bring, and the sign-ins their programs keep.
//!
//! A kind says which API its server speaks; the requests are the core's own. A kind the
//! user signs in to keeps its record where a provider's key is kept, and the plugin's
//! program turns that record into the headers each request carries. The record's refresh
//! token may rotate, so one provider has one session in the process, the stored record is
//! read again before the program is asked, and a renewed one is saved before it is used.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, OnceLock},
    time::{Duration, Instant},
};

use anyhow::{Result, anyhow};
use dusk_protocol::{
    config::{MOVED_KINDS, ProviderKind, ProviderType},
    model::{Balance, WindowKind},
    plugin::{
        KindAuth, KindSpec,
        contract::{
            ContractError, ErrorKind,
            provider::{
                AccountAnswer, AccountArgs, HeadersAnswer, MAX_CREDENTIAL, ModelsAnswer,
                SignedInArgs, UsageAnswer, UsageWindow,
            },
        },
    },
};
use parking_lot::{Mutex, RwLock};
use reqwest::{
    Url,
    header::{HeaderMap, HeaderName, HeaderValue},
};
use serde::de::DeserializeOwned;

use super::{
    Account,
    account::{balance, limits::Polled},
    errors::{ProviderError, ProviderErrorKind},
    registry::Model,
    transport::http,
};
use crate::{
    config::ProviderConfig,
    plugins::{
        broker::Origin,
        contract::{Contracts, provider::ServedKind},
    },
};

/// Headers are asked for again this long before the plugin said they end.
const MARGIN: Duration = Duration::from_secs(60);
/// The longest the core keeps headers without asking again.
const LONGEST: Duration = Duration::from_secs(3600);
/// A plan's use is asked at most this often after turns.
const USAGE_EVERY: Duration = Duration::from_secs(60);
const SIGN_IN_AGAIN: &str = "the sign-in has ended; sign in again in the provider settings";

/// The kinds the plugins that are on bring, and the way to call them.
#[derive(Default)]
struct Plugged {
    kinds: Vec<ServedKind>,
    contracts: Option<Arc<Contracts>>,
}

static PLUGGED: LazyLock<RwLock<Plugged>> = LazyLock::new(Default::default);

/// Takes the kinds the plugins bring now; called after every scan of the plugins.
pub fn set(contracts: &Arc<Contracts>) {
    *PLUGGED.write() = Plugged {
        kinds: contracts.provider_kinds(),
        contracts: Some(Arc::clone(contracts)),
    };
}

/// A kind a plugin that is on brings.
#[derive(Clone)]
pub struct Kind {
    pub id: String,
    pub plugin: String,
    pub spec: KindSpec,
    served: ServedKind,
}

pub fn kind(id: &str) -> Option<Kind> {
    PLUGGED
        .read()
        .kinds
        .iter()
        .find(|kind| kind.id == id)
        .map(Kind::of)
}

pub fn kinds() -> Vec<Kind> {
    PLUGGED.read().kinds.iter().map(Kind::of).collect()
}

impl Kind {
    fn of(served: &ServedKind) -> Self {
        Self {
            id: served.id.clone(),
            plugin: served.served.plugin.clone(),
            spec: served.spec.clone(),
            served: served.clone(),
        }
    }

    /// Asks the plugin `op`, and reads its answer in the shape `T`.
    pub async fn call<T: DeserializeOwned>(
        &self,
        op: &str,
        args: impl serde::Serialize,
    ) -> Result<T, ContractError> {
        let contracts = PLUGGED.read().contracts.clone();
        let Some(contracts) = contracts else {
            return Err(contract_failure("the plugins are not read yet"));
        };
        let args = serde_json::to_value(args).map_err(|_| contract_failure("bad arguments"))?;
        let ok = contracts
            .call_provider(&self.served.served, op, args)
            .await?;
        serde_json::from_value(ok).map_err(|_| {
            contract_failure(&format!("{} answered {op} in another shape", self.plugin))
        })
    }
}

fn contract_failure(message: &str) -> ContractError {
    ContractError {
        kind: ErrorKind::Failed,
        message: message.to_owned(),
        hint: String::new(),
    }
}

/// The API a provider of `kind` speaks; a plugin's kind that is not brought now reads as
/// the default.
pub fn api(kind: &ProviderType) -> ProviderKind {
    match kind {
        ProviderType::Builtin(api) => *api,
        ProviderType::Plugin(id) => self::kind(id).map(|kind| kind.spec.api).unwrap_or_default(),
    }
}

/// Why a provider of the plugin's kind `id` cannot be built: no plugin that is on brings
/// it. A kind that moved out of the core names the plugin to install.
pub fn missing(id: &str) -> (Option<&'static str>, String) {
    match MOVED_KINDS.iter().find(|(kind, ..)| *kind == id) {
        Some((_, plugin, title, used_for)) => (
            Some(*plugin),
            format!("Install the {title} plugin from the Workshop to keep using {used_for}"),
        ),
        None => (
            None,
            format!(
                "No plugin that is on brings the provider kind {id}; install or switch on the plugin that does"
            ),
        ),
    }
}

/// A plugin's account reads stop after this long, as the core's own did.
const ACCOUNT_TIMEOUT: Duration = Duration::from_secs(10);
/// More windows than this are not one account's.
const MAX_WINDOWS: usize = 16;

/// The `key` kind whose plugin reads the account of a provider: the provider's own kind
/// when it says `account`, or, for a provider saved as a plain OpenAI-compatible one,
/// such a kind whose `base_url` is on the same origin, so a provider connected before
/// the plugin was installed is read without connecting it again.
pub fn account_kind(settings: &ProviderConfig) -> Option<Kind> {
    match &settings.kind {
        ProviderType::Plugin(id) => kind(id).filter(|kind| reads_account(settings, &kind.spec)),
        ProviderType::Builtin(_) => kinds()
            .into_iter()
            .find(|kind| reads_account(settings, &kind.spec)),
    }
}

/// Whether a kind's plugin reads the account of the provider: one of its own kind, or a
/// plain OpenAI-compatible one on the origin of its `base_url`.
fn reads_account(settings: &ProviderConfig, spec: &KindSpec) -> bool {
    if !spec.account || spec.auth != KindAuth::Key {
        return false;
    }
    match &settings.kind {
        ProviderType::Plugin(_) => true,
        ProviderType::Builtin(ProviderKind::OpenAiCompatible) => {
            origin_of(&settings.base_url).is_some_and(|at| origin_of(&spec.base_url) == Some(at))
        }
        ProviderType::Builtin(_) => false,
    }
}

fn origin_of(url: &str) -> Option<Origin> {
    Origin::parse(
        Url::parse(url)
            .ok()?
            .origin()
            .ascii_serialization()
            .as_str(),
    )
    .ok()
}

/// The balance and usage windows a plugin reads for the provider, the windows kept with
/// the account's other limits; none when no plugin reads its account. The provider's key
/// is lent to the plugin's broker for the call, for the provider's origin only: the
/// plugin writes the placeholder it is given and never sees the key.
pub async fn read_account(settings: &ProviderConfig) -> Option<Result<Balance, String>> {
    let kind = account_kind(settings)?;
    let read = async {
        let origin = origin_of(&settings.base_url)
            .ok_or_else(|| "the provider's address is not https".to_owned())?;
        let lent = kind
            .served
            .served
            .isolation
            .lent()
            .ok_or_else(|| format!("{} may not connect anywhere", kind.plugin))?
            .lend(
                dusk_protocol::client::Secret(settings.api_key.0.clone()),
                origin,
            );
        let args = AccountArgs {
            kind: kind.id.clone(),
            base_url: settings.base_url.clone(),
            key: lent.placeholder(),
        };
        let answer: AccountAnswer =
            kind.call("account", args)
                .await
                .map_err(|error| match error.message.is_empty() {
                    true => format!("{} did not answer", kind.plugin),
                    false => format!("{}: {}", kind.plugin, error.message),
                })?;
        drop(lent);
        Ok(answer)
    };
    let answer = match tokio::time::timeout(ACCOUNT_TIMEOUT, read).await {
        Ok(Ok(answer)) => answer,
        Ok(Err(error)) => {
            tracing::debug!("the account was not read: {error}");
            return Some(Err(error));
        }
        Err(_) => return Some(Err("no answer in time".into())),
    };
    let windows = answer.usage.iter().take(MAX_WINDOWS).map(polled).collect();
    Account::of(settings).note_polled(windows);
    let balance = answer.balance?;
    Some(balance::checked(balance).ok_or_else(|| {
        format!(
            "{} gave a balance that is not a number and a currency",
            kind.plugin
        )
    }))
}

/// Reads the record kept for the provider of a name.
pub type Load = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;
/// Keeps a renewed record for the provider of a name.
pub type Save = Box<dyn Fn(&str, &str) -> Result<()> + Send + Sync>;

/// Where a sign-in's record is kept: with the provider of that name in the config.
pub struct Store {
    pub load: Load,
    pub save: Save,
}

static STORE: OnceLock<Store> = OnceLock::new();

/// Set once, by the runtime that owns the config.
pub fn keep_in(store: Store) {
    let _ = STORE.set(store);
}

/// One provider's sign-in, shared by every adapter built for it.
struct Session {
    held: tokio::sync::Mutex<Held>,
    /// When its plan's use was asked last.
    usage_asked: Mutex<Option<Instant>>,
}

struct Held {
    credential: String,
    headers: Option<(HeaderMap, Instant)>,
    /// A renewal that could not be saved: it is the latest record there is, so the stored
    /// one, whose refresh token it spent, is not read again until it is saved.
    unsaved: bool,
}

static SESSIONS: LazyLock<Mutex<HashMap<String, Arc<Session>>>> = LazyLock::new(Default::default);

/// Forgets the session of provider `name`, as after a new sign-in or its removal.
pub fn forget(name: &str) {
    SESSIONS.lock().remove(name);
}

/// A provider of a kind the user signs in to.
#[derive(Clone)]
pub struct SignedIn {
    kind: Kind,
    name: String,
    session: Arc<Session>,
    account: Account,
}

impl SignedIn {
    pub fn new(kind: Kind, name: &str, credential: &str, account: Account) -> Self {
        let session = SESSIONS
            .lock()
            .entry(name.to_owned())
            .or_insert_with(|| {
                Arc::new(Session {
                    held: tokio::sync::Mutex::new(Held {
                        credential: credential.to_owned(),
                        headers: None,
                        unsaved: false,
                    }),
                    usage_asked: Mutex::new(None),
                })
            })
            .clone();
        Self {
            kind,
            name: name.to_owned(),
            session,
            account,
        }
    }

    /// The headers a request carries now; renewed first when they are about to end, or
    /// when the server refused the ones given last.
    pub async fn headers(&self, refused: bool) -> Result<HeaderMap> {
        let mut held = self.session.held.lock().await;
        if !refused
            && let Some((headers, until)) = &held.headers
            && Instant::now() < *until
        {
            return Ok(headers.clone());
        }
        let answer: HeadersAnswer = self.ask(&mut held, "headers", refused).await?;
        let mut headers = HeaderMap::new();
        for (name, value) in &answer.headers {
            let name = HeaderName::from_bytes(name.as_bytes())
                .map_err(|_| anyhow!("{} gave a header that is not one", self.kind.plugin))?;
            let mut value = HeaderValue::from_str(value)
                .map_err(|_| anyhow!("{} gave an unusable header", self.kind.plugin))?;
            value.set_sensitive(true);
            headers.insert(name, value);
        }
        let lasts = Duration::from_secs(answer.expires_in.unwrap_or(600)).min(LONGEST);
        held.headers = Some((
            headers.clone(),
            Instant::now() + lasts.saturating_sub(MARGIN),
        ));
        Ok(headers)
    }

    /// The models of the account, when the plugin lists them; none when it leaves that
    /// to the API's own list.
    pub async fn models(&self) -> Result<Option<Vec<Model>>> {
        let mut held = self.session.held.lock().await;
        let answer: ModelsAnswer = match self.ask(&mut held, "models", false).await {
            Ok(answer) => answer,
            Err(error) if is_unsupported(&error) => return Ok(None),
            Err(error) => return Err(error),
        };
        self.note_usage(&answer.usage);
        let mut models = std::collections::BTreeMap::new();
        for model in answer.models {
            http::check_model_id(&model.id)?;
            models.insert(model.id, (model.context_window, None));
        }
        Ok(Some(http::models(models)))
    }

    /// Asks for the plan's use, at most once a minute, without waiting for the answer.
    pub fn after_turn(&self) {
        {
            let mut asked = self.session.usage_asked.lock();
            if asked.is_some_and(|at| at.elapsed() < USAGE_EVERY) {
                return;
            }
            *asked = Some(Instant::now());
        }
        let this = self.clone();
        tokio::spawn(async move {
            let mut held = this.session.held.lock().await;
            match this.ask::<UsageAnswer>(&mut held, "usage", false).await {
                Ok(answer) => this.note_usage(&answer.usage),
                Err(error) if is_unsupported(&error) => {}
                Err(error) => tracing::debug!("the usage of {} was not read: {error:#}", this.name),
            }
        });
    }

    fn note_usage(&self, usage: &[UsageWindow]) {
        if usage.is_empty() {
            return;
        }
        self.account.note_polled(usage.iter().map(polled).collect());
    }

    /// One call about the signed-in account, with the newest record, keeping the one it
    /// gives back.
    async fn ask<T: DeserializeOwned + Renewed>(
        &self,
        held: &mut Held,
        op: &str,
        refused: bool,
    ) -> Result<T> {
        if !held.unsaved
            && let Some(stored) = STORE.get().and_then(|store| (store.load)(&self.name))
        {
            held.credential = stored;
        }
        anyhow::ensure!(
            held.credential.len() <= MAX_CREDENTIAL,
            "the saved sign-in is too large; sign in again"
        );
        let args = SignedInArgs {
            kind: self.kind.id.clone(),
            credential: held.credential.clone(),
            refused,
        };
        let mut answer: T = self.kind.call(op, args).await.map_err(|error| {
            let kind = match error.kind {
                ErrorKind::SignedOut => ProviderErrorKind::Auth,
                ErrorKind::Unavailable => ProviderErrorKind::Unreachable,
                ErrorKind::Unsupported => return anyhow!(Unsupported),
                _ => ProviderErrorKind::Refused,
            };
            let message = match error.kind {
                ErrorKind::SignedOut => SIGN_IN_AGAIN.to_owned(),
                _ if error.message.is_empty() => format!("{} did not answer", self.kind.plugin),
                _ => format!("{}: {}", self.kind.plugin, error.message),
            };
            ProviderError::new(kind, message).into()
        })?;
        if let Some(renewed) = answer.renewed().filter(|renewed| !renewed.is_empty()) {
            anyhow::ensure!(
                renewed.len() <= MAX_CREDENTIAL,
                "{} gave a sign-in too large to keep",
                self.kind.plugin
            );
            held.credential = renewed;
            held.unsaved = true;
        }
        if held.unsaved
            && let Some(store) = STORE.get()
        {
            match (store.save)(&self.name, &held.credential) {
                Ok(()) => held.unsaved = false,
                Err(error) => tracing::warn!("the renewed sign-in is not saved yet: {error:#}"),
            }
        }
        Ok(answer)
    }
}

/// An operation the plugin leaves out.
#[derive(Debug)]
struct Unsupported;

impl std::fmt::Display for Unsupported {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the plugin does not support this")
    }
}

impl std::error::Error for Unsupported {}

fn is_unsupported(error: &anyhow::Error) -> bool {
    error.is::<Unsupported>()
}

/// An answer that may carry a renewed record.
trait Renewed {
    fn renewed(&mut self) -> Option<String>;
}

impl Renewed for HeadersAnswer {
    fn renewed(&mut self) -> Option<String> {
        self.credential.take()
    }
}

impl Renewed for ModelsAnswer {
    fn renewed(&mut self) -> Option<String> {
        self.credential.take()
    }
}

impl Renewed for UsageAnswer {
    fn renewed(&mut self) -> Option<String> {
        self.credential.take()
    }
}

/// A window as a plugin reports it, as the account keeps it.
fn polled(window: &UsageWindow) -> Polled {
    let kind = match window.minutes {
        Some(300) => WindowKind::FiveHour,
        Some(1440) => WindowKind::Daily,
        Some(10080) => WindowKind::Weekly,
        None if window.name == "monthly" => WindowKind::Monthly,
        _ => WindowKind::Other(crate::plugins::contract::untrusted::line(&window.name, 40)),
    };
    Polled {
        kind,
        minutes: window.minutes,
        used_percent: window.used_percent,
        amount: window.amount,
        reset: window.resets_in.map(Duration::from_secs),
    }
}

/// Whether a kind is one the user signs in to.
pub fn signs_in(kind: &ProviderType) -> bool {
    matches!(kind, ProviderType::Plugin(id) if self::kind(id).is_some_and(|kind| kind.spec.auth == KindAuth::SignIn))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_kind_names_its_plugin() {
        let (plugin, notice) = missing("chatgpt");
        assert_eq!(plugin, Some("openai"));
        assert_eq!(
            notice,
            "Install the OpenAI plugin from the Workshop to keep using your ChatGPT account"
        );
        assert_eq!(missing("other").0, None);
    }

    #[test]
    fn a_kind_reads_the_account_of_its_own_and_of_a_plain_provider_on_its_origin() {
        let spec = |account, auth| KindSpec {
            title: "NanoGPT".into(),
            about: String::new(),
            api: ProviderKind::OpenAiCompatible,
            base_url: "https://nano-gpt.com/api/v1".into(),
            auth,
            key_url: None,
            usage_url: None,
            account,
        };
        let provider = |yaml: &str| -> ProviderConfig { serde_saphyr::from_str(yaml).unwrap() };
        let reads = spec(true, KindAuth::Key);
        // Saved before the plugin, as a plain OpenAI-compatible provider.
        let saved =
            provider("base_url: https://nano-gpt.com/api/v1/\napi_key: k\nbalance: nanogpt\n");
        assert!(reads_account(&saved, &reads));
        assert!(!reads_account(&saved, &spec(false, KindAuth::Key)));
        assert!(!reads_account(&saved, &spec(true, KindAuth::SignIn)));
        assert!(reads_account(
            &provider("kind: nanogpt\nbase_url: https://nano-gpt.com/api/v1\n"),
            &reads
        ));
        for elsewhere in [
            "base_url: https://api.nano-gpt.com/api/v1\n",
            "base_url: https://nano-gpt.com.evil.example/api/v1\n",
            "base_url: http://nano-gpt.com/api/v1\n",
            "kind: anthropic\nbase_url: https://nano-gpt.com/api/v1\n",
        ] {
            assert!(!reads_account(&provider(elsewhere), &reads), "{elsewhere}");
        }
    }

    #[test]
    fn a_window_is_known_by_its_length() {
        let window = |minutes| UsageWindow {
            name: "x\u{202e}y".into(),
            minutes,
            used_percent: 5.0,
            resets_in: Some(60),
            amount: None,
        };
        assert_eq!(polled(&window(Some(300))).kind, WindowKind::FiveHour);
        assert_eq!(polled(&window(Some(10080))).kind, WindowKind::Weekly);
        assert_eq!(polled(&window(None)).kind, WindowKind::Other("xy".into()));
        let month = UsageWindow {
            name: "monthly".into(),
            amount: Some(dusk_protocol::model::WindowAmount {
                used: 2,
                limit: 10,
                unit: dusk_protocol::model::UsageUnit::Images,
            }),
            ..window(None)
        };
        assert_eq!(polled(&month).kind, WindowKind::Monthly);
        assert_eq!(polled(&month).amount.map(|a| a.limit), Some(10));
    }
}
