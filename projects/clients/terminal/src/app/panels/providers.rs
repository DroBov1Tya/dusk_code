//! The provider parts of /model and /connect beyond choosing a model: one provider's models
//! to hide or show, the check of one provider or of the connect form, and a new key for a
//! saved provider.

use std::hash::{DefaultHasher, Hash, Hasher};

use dusk_protocol::{
    client::Secret,
    config::ProviderKind,
    model::{CheckFailure, Model, ProviderStatus},
};
use ratatui::layout::Rect;

use super::{Connection, ModelList, ModelRow};
use crate::app::Input;

/// What a provider check is doing, or what it found.
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    Running,
    /// The provider answered, with this to say; or it did not, with this reason.
    Done(Result<String, String>),
}

impl Check {
    pub fn of(status: &ProviderStatus) -> Self {
        Self::Done(match &status.models {
            Ok(models) => {
                let count = dusk_protocol::thread::plural(models.len(), "model");
                Ok(match &status.balance {
                    Some(Ok(balance)) => format!("{count} \u{00B7} {}", balance.text()),
                    _ => count,
                })
            }
            Err(error) => Err(match failure_headline(status.failure) {
                Some(headline) => format!("{headline} {error}"),
                None => error.clone(),
            }),
        })
    }

    pub fn failed(error: &anyhow::Error) -> Self {
        Self::Done(Err(format!("{error:#}")))
    }
}

/// One plain sentence for the kind of failure, as the desktop says it.
pub fn failure_headline(failure: Option<CheckFailure>) -> Option<&'static str> {
    match failure? {
        CheckFailure::Unreachable => Some("Cannot reach this address."),
        CheckFailure::Refused => Some("The server refused the key."),
        CheckFailure::NotCompatible => {
            Some("The server did not answer like an OpenAI-compatible API.")
        }
    }
}

/// What the provider panel asks of the core. A typed key goes as a [`Secret`], so a
/// debug print of the ask does not show it.
#[derive(Debug, PartialEq)]
pub enum ProviderAsk {
    /// Ask one saved provider whether it answers.
    Check(String),
    /// Ask the provider typed in the connect form whether it answers; nothing is saved.
    CheckForm {
        kind: ProviderKind,
        base_url: String,
        api_key: Option<Secret>,
    },
    /// Build a saved provider's connection anew, with a new key when given. Its chats stay.
    Reconnect {
        name: String,
        api_key: Option<Secret>,
    },
    /// Hide models of a provider from the model list, or show them again.
    ModelsHidden {
        provider: String,
        models: Vec<String>,
        hidden: bool,
    },
}

/// The model list's provider state, kept with the list in its tab.
#[derive(Default)]
pub struct ProvidersView {
    /// The provider whose models are listed with a switch each.
    pub models_of: Option<ProviderModels>,
    /// What the last check of each provider found, by name.
    pub checks: Vec<(String, Check)>,
    /// A new key being typed for a saved provider.
    pub reconnect: Option<Reconnect>,
    /// Rows on the last drawn frame, as (area, index among the rows shown).
    pub hits: Vec<(Rect, usize)>,
}

impl ProvidersView {
    pub fn check(&self, provider: &str) -> Option<&Check> {
        self.checks
            .iter()
            .find(|(name, _)| name == provider)
            .map(|(_, check)| check)
    }

    pub fn set_check(&mut self, provider: &str, check: Check) {
        self.checks.retain(|(name, _)| name != provider);
        self.checks.push((provider.to_owned(), check));
    }

    /// Keeps where each row was drawn: `rows` are line indexes, `skip` the lines scrolled
    /// past and `inner` the lines that fit inside `area`'s border.
    pub fn place(&mut self, area: Rect, skip: usize, inner: usize, rows: Vec<usize>) {
        self.hits.clear();
        for (index, line) in rows.into_iter().enumerate() {
            if line >= skip && line < skip + inner {
                let y = area.y + 1 + (line - skip) as u16;
                let row = Rect::new(area.x + 1, y, area.width.saturating_sub(2), 1);
                self.hits.push((row, index));
            }
        }
    }

    /// The row under a point of the screen, if one was drawn there.
    pub fn hit(&self, column: u16, row: u16) -> Option<usize> {
        self.hits
            .iter()
            .find(|(area, _)| {
                (area.x..area.x + area.width).contains(&column)
                    && (area.y..area.y + area.height).contains(&row)
            })
            .map(|(_, index)| *index)
    }
}

/// One provider's models, each with a switch for whether the model list offers it.
pub struct ProviderModels {
    pub provider: String,
    pub selected: usize,
    /// What `/` typed to narrow the list; `None` when not filtering.
    pub filter: Option<String>,
}

/// A new key for a saved provider, shown as stars and kept in memory only. Left empty, the
/// saved key is used again.
pub struct Reconnect {
    pub provider: String,
    pub input: Input,
    pub error: Option<String>,
}

impl Reconnect {
    pub fn new(provider: String) -> Self {
        Self {
            provider,
            input: Input::default(),
            error: None,
        }
    }
}

impl ModelList {
    /// The provider of the selected row of the main list.
    pub fn selected_provider(&self) -> Option<String> {
        self.rows()
            .get(self.selected)
            .map(|row| row.provider().to_owned())
    }

    pub fn on_provider_row(&self) -> bool {
        matches!(self.rows().get(self.selected), Some(ModelRow::Provider(_)))
    }

    pub fn status(&self, provider: &str) -> Option<&ProviderStatus> {
        self.providers
            .iter()
            .flatten()
            .find(|status| status.name == provider)
    }

    /// Puts what a check found in place of what the list was loaded with.
    pub fn replace_status(&mut self, status: ProviderStatus) {
        if let Some(found) = self
            .providers
            .iter_mut()
            .flatten()
            .find(|found| found.name == status.name)
        {
            *found = status;
        }
    }

    /// The models of the open provider that its filter keeps, hidden ones too.
    pub fn switches(&self) -> Vec<&Model> {
        let Some(open) = &self.view.models_of else {
            return Vec::new();
        };
        let wanted = open
            .filter
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        self.status(&open.provider)
            .and_then(|status| status.models.as_ref().ok())
            .map(|models| {
                models
                    .iter()
                    .filter(|model| model.id.to_lowercase().contains(&wanted))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Opens the models of `provider` with their switches, when it has any listed.
    pub fn open_models(&mut self, provider: &str) -> bool {
        let listed = self
            .status(provider)
            .filter(|status| status.enabled)
            .and_then(|status| status.models.as_ref().ok())
            .is_some_and(|models| !models.is_empty());
        if listed {
            self.view.models_of = Some(ProviderModels {
                provider: provider.to_owned(),
                selected: 0,
                filter: None,
            });
        }
        listed
    }

    /// Back to the main list, on the provider's own row.
    pub fn close_models(&mut self) {
        let Some(open) = self.view.models_of.take() else {
            return;
        };
        if let Some(index) = self
            .rows()
            .iter()
            .position(|row| *row == ModelRow::Provider(open.provider.clone()))
        {
            self.selected = index;
        }
    }

    /// Keeps the list in step once the core has saved which models are hidden.
    pub fn models_hidden(&mut self, provider: &str, models: &[String], hidden: bool) {
        if let Some(status) = self
            .providers
            .iter_mut()
            .flatten()
            .find(|status| status.name == provider)
        {
            status.hidden.retain(|id| !models.contains(id));
            if hidden {
                status.hidden.extend(models.iter().cloned());
            }
        }
    }
}

/// A check of the connect form, and the form it was made for.
pub struct FormCheck {
    pub asked: u64,
    pub found: Check,
}

impl Connection {
    /// Stands for what the form holds now, so a check shows only while the form is as it
    /// was checked; the key is hashed, never kept twice.
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.preset.map(|preset| preset.label()).hash(&mut hasher);
        for field in &self.fields {
            field.text.trim().hash(&mut hasher);
        }
        hasher.finish()
    }

    /// The check made of the form as it is now, if any.
    pub fn current_check(&self) -> Option<&Check> {
        self.check
            .as_ref()
            .filter(|check| check.asked == self.fingerprint())
            .map(|check| &check.found)
    }

    /// The fields to check as typed, or why they cannot be checked yet.
    pub fn target(&self) -> Result<ProviderAsk, (&'static str, usize)> {
        let preset = self.preset.ok_or(("Pick a provider first", 0))?;
        let base_url = self.fields[1].text.trim().to_owned();
        if base_url.is_empty() {
            return Err(("Provider URL is required", 1));
        }
        if preset.needs_key() && self.fields[2].is_empty() {
            return Err(("This provider needs an API key", 2));
        }
        let api_key = Some(self.fields[2].text.trim().to_owned())
            .filter(|key| !key.is_empty())
            .map(Secret);
        Ok(ProviderAsk::CheckForm {
            kind: preset.kind(),
            base_url,
            api_key,
        })
    }
}
