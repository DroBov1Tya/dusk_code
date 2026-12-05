//! The state of the later pages of the settings: what the core read for them, the
//! one-line box being typed in and the picker open over the list.
//! The chat page has its own file (`chat`); the later pages handle their keys in `keys`
//! and ask the session through `SettingsAsk` (`ask`).

pub mod ask;
pub mod chat;
pub mod keys;

pub use ask::SettingsAsk;
pub use chat::MODE_ROW;
pub use keys::{AboutRow, HIDE_KEYS_ROW, REMOVE_PROVIDERS_ROW, SOURCE_FORM_ROWS};

use crate::app::Input;
use dusk_protocol::{
    config::{ModelTier, Profile, SecretsInfo, Snippet},
    plugin::{Probe, SourceRow},
};

/// What the core read for the pages that ask for it when they open; `None` is not read
/// yet, and reading it again starts with setting it back to `None`.
#[derive(Default)]
pub struct PageData {
    pub secrets: Option<SecretsInfo>,
    pub sources: Option<Vec<SourceRow>>,
    /// The probe of the address and key typed now; Add is offered only with it.
    pub probe: Option<Probe>,
    pub source_url: String,
    pub source_key: String,
    pub profile: Option<Profile>,
    pub snippets: Option<Vec<Snippet>>,
    /// Why the last request of the open page failed, shown on it.
    pub problem: Option<String>,
    pub web: WebState,
    /// The row a first `x` asked to remove; a second `x` on it removes.
    pub removing: Option<usize>,
}

/// The web server of this process, as the session last saw it.
pub struct WebState {
    /// The address to open once, with the token of this run; `None` while stopped.
    pub url: Option<String>,
    /// Listen on every address, not this machine only. Set before the server starts.
    pub others: bool,
    pub port: u16,
}

impl Default for WebState {
    fn default() -> Self {
        Self {
            url: None,
            others: false,
            port: dusk_server::DEFAULT_PORT,
        }
    }
}

/// What a one-line box sets.
#[derive(Clone, PartialEq, Eq)]
pub enum LineTarget {
    ArbiterModel,
    ModelByName,
    /// A secret by its name; typed masked.
    Secret(String),
    SourceUrl,
    SourceKey,
    Port,
    /// The word that removes every provider.
    RemoveProviders,
}

/// The word typed to remove every provider.
pub const REMOVE_WORD: &str = "REMOVE";

pub struct LineEdit {
    pub target: LineTarget,
    pub input: Input,
    pub error: Option<String>,
}

impl LineEdit {
    pub fn new(target: LineTarget, text: &str) -> Self {
        let mut input = Input::default();
        input.set(text.to_owned());
        input.select_all();
        Self {
            target,
            input,
            error: None,
        }
    }

    /// A secret is never drawn, only a bullet for each character.
    pub fn masked(&self) -> bool {
        matches!(self.target, LineTarget::Secret(_))
    }
}

/// What a picker chooses.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickFor {
    /// The model new chats start with.
    Model,
    /// The effort new chats start with.
    Effort,
    Mode,
    Tier(ModelTier),
}

pub struct PickOption {
    /// `None` is the empty choice, such as a tier on the chat's model.
    pub value: Option<String>,
    pub label: String,
    /// A second, dim part, such as what a mode is for.
    pub note: String,
    pub current: bool,
}

/// A list chosen from with up, down and Enter, narrowed by what is typed.
pub struct Picker {
    pub target: PickFor,
    pub options: Vec<PickOption>,
    /// Among the options shown.
    pub selected: usize,
    pub filter: String,
    /// The models are being read.
    pub loading: bool,
}

impl Picker {
    pub fn new(target: PickFor, options: Vec<PickOption>) -> Self {
        let selected = options.iter().position(|option| option.current);
        Self {
            target,
            options,
            selected: selected.unwrap_or(0),
            filter: String::new(),
            loading: false,
        }
    }

    pub fn title(&self) -> String {
        match self.target {
            PickFor::Model => "model for new chats".to_owned(),
            PickFor::Effort => "effort for new chats".to_owned(),
            PickFor::Mode => "mode".to_owned(),
            PickFor::Tier(tier) => format!("{} subagent model", tier.name()),
        }
    }

    /// The options whose label holds what is typed, case aside.
    pub fn shown(&self) -> Vec<&PickOption> {
        let filter = self.filter.to_lowercase();
        self.options
            .iter()
            .filter(|option| option.label.to_lowercase().contains(&filter))
            .collect()
    }
}
