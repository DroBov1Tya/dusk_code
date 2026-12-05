//! What keys and clicks do on the rows the later pages added: the defaults of new chats
//! and the subagent tiers, the mode, the arbiter, web access, secrets, the profile, the
//! store sources, clearing the logs and the danger zone; and in the picker and the
//! one-line box those rows open.

use super::super::editor::FileEditor;
use super::super::input::edit_line;
use super::super::types::{EditTarget, SettingCategory};
use super::super::view::{
    ARBITER_MODEL_ROW, ARBITER_PROMPT_ROW, BY_NAME_ROW, EFFORT_ROW, MODEL_ROW, SettingsView,
    TIER_ROW,
};
use super::SettingsAsk;
use super::chat::MODE_ROW;
use super::{LineEdit, LineTarget, PickFor, PickOption, Picker, REMOVE_WORD};
use crate::app::panels::step as panel_step;
use crate::app::{Action, EFFORTS};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use dusk_protocol::{
    config::{HUGGINGFACE, MAX_ARBITER_PROMPT_CHARS, ModelTier},
    model::{Effort, ProviderStatus},
};

/// The advanced page's rows: logs, traces, reasoning, file changes, then the danger
/// zone's one action. Uninstalling stays the `duskcode remove` command.
pub const ADVANCED_ROWS: usize = 5;
pub const REMOVE_PROVIDERS_ROW: usize = 4;

/// The rows of the store sources page before the sources added.
pub const SOURCE_FORM_ROWS: usize = 4;

/// The rows of the web access page while the server is stopped; the address follows
/// while it runs.
pub const WEB_ROWS: usize = 3;

/// The secrets page's first row, the switch that hides keys in chats; the secrets follow.
pub const HIDE_KEYS_ROW: usize = 0;
const SECRETS_START: usize = HIDE_KEYS_ROW + 1;

/// A secret as the page lists it.
pub struct SecretRow {
    pub name: String,
    pub label: String,
    pub set: bool,
    pub editable: bool,
}

/// A row of the about-me page.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AboutRow {
    /// What `@me` says, edited with `/me`.
    Me,
    /// A profile file, by its index.
    File(usize),
    /// A snippet, by its index.
    Snippet(usize),
}

impl SettingsView {
    pub(in crate::app::panels::settings) fn page_len(&self, category: SettingCategory) -> usize {
        match category {
            SettingCategory::WebAccess => WEB_ROWS + self.pages.web.url.is_some() as usize,
            SettingCategory::Secrets => SECRETS_START + self.secret_rows().len(),
            SettingCategory::AboutMe => self.about_rows().len(),
            SettingCategory::StoreSources => {
                SOURCE_FORM_ROWS + self.pages.sources.as_ref().map_or(0, Vec::len)
            }
            _ => 0,
        }
    }

    /// The keychain's entries; the Hugging Face token is offered even before it is set.
    pub fn secret_rows(&self) -> Vec<SecretRow> {
        let Some(info) = &self.pages.secrets else {
            return Vec::new();
        };
        let mut rows: Vec<SecretRow> = info
            .entries
            .iter()
            .map(|entry| SecretRow {
                name: entry.name.clone(),
                label: entry.label.clone(),
                set: entry.set,
                editable: entry.editable,
            })
            .collect();
        if info.keychain && !rows.iter().any(|row| row.name == HUGGINGFACE) {
            rows.insert(
                0,
                SecretRow {
                    name: HUGGINGFACE.to_owned(),
                    label: "Hugging Face token".to_owned(),
                    set: false,
                    editable: true,
                },
            );
        }
        rows
    }

    pub fn about_rows(&self) -> Vec<AboutRow> {
        let mut rows = vec![AboutRow::Me];
        if let Some(profile) = &self.pages.profile {
            rows.extend((0..profile.files.len()).map(AboutRow::File));
        }
        if let Some(snippets) = &self.pages.snippets {
            rows.extend((0..snippets.len()).map(AboutRow::Snippet));
        }
        rows
    }

    /// Opens Auto mode's review prompt beside the list, as saved or the built-in one.
    pub(in crate::app::panels::settings) fn open_arbiter_prompt(&mut self) {
        let text = self
            .arbiter
            .prompt
            .clone()
            .unwrap_or_else(|| self.arbiter_default.clone());
        let about = format!(
            "Guides the judgment only; it cannot widen what the approval mode allows. \
             Unclear answers go to you. Up to {MAX_ARBITER_PROMPT_CHARS} characters."
        );
        self.editor = Some(FileEditor::new(
            EditTarget::ArbiterPrompt,
            vec![("description".to_owned(), about)],
            text,
        ));
    }

    /// A click on a row of a later page: the first selects it, the second does what
    /// Enter does. `None` leaves the row to the first pages' handling.
    pub(in crate::app::panels::settings) fn page_click(&mut self, row: usize) -> Option<Action> {
        if !self.page_row(row) {
            return None;
        }
        if self.selected != row {
            self.selected = row;
            return Some(Action::None);
        }
        Some(self.activate(row))
    }

    /// A click on the switch of a later page's row: what Enter does there.
    pub(in crate::app::panels::settings) fn page_switch(&mut self, row: usize) -> Option<Action> {
        if !self.page_row(row) {
            return None;
        }
        self.selected = row;
        Some(self.activate(row))
    }

    /// Whether `row` of the open category is one this file handles.
    fn page_row(&self, row: usize) -> bool {
        match self.category {
            Some(SettingCategory::Models) => {
                matches!(row, MODEL_ROW | EFFORT_ROW | BY_NAME_ROW)
                    || (TIER_ROW..TIER_ROW + 3).contains(&row)
            }
            Some(SettingCategory::Chat) => row == MODE_ROW,
            Some(SettingCategory::Access) => row >= ARBITER_MODEL_ROW,
            Some(
                SettingCategory::WebAccess
                | SettingCategory::Secrets
                | SettingCategory::AboutMe
                | SettingCategory::StoreSources,
            ) => true,
            Some(SettingCategory::System) => row == 0,
            Some(SettingCategory::Advanced) => row == REMOVE_PROVIDERS_ROW,
            _ => false,
        }
    }

    /// What Enter, Space or a second click does on a row of a later page.
    fn activate(&mut self, row: usize) -> Action {
        self.pages.problem = None;
        match self.category {
            Some(SettingCategory::Models) => self.models_activate(row),
            Some(SettingCategory::Chat) => {
                let options = self
                    .modes
                    .iter()
                    .map(|mode| PickOption {
                        value: Some(mode.name.clone()),
                        label: mode.name.to_lowercase(),
                        note: mode.summary.clone(),
                        current: mode.name.eq_ignore_ascii_case(&self.mode),
                    })
                    .collect();
                self.picker = Some(Picker::new(PickFor::Mode, options));
                Action::None
            }
            Some(SettingCategory::Access) if row == ARBITER_PROMPT_ROW => {
                let unsaved = self.editor.as_ref().is_some_and(FileEditor::changed);
                match self.editor.as_mut().filter(|_| unsaved) {
                    Some(editor) => editor.error = Some("save or revert this one first".into()),
                    None => self.open_arbiter_prompt(),
                }
                Action::None
            }
            Some(SettingCategory::Access) => {
                let model = self.arbiter.model.clone().unwrap_or_default();
                self.line = Some(LineEdit::new(LineTarget::ArbiterModel, &model));
                Action::None
            }
            Some(SettingCategory::WebAccess) => self.web_activate(row),
            Some(SettingCategory::Secrets) if row == HIDE_KEYS_ROW => {
                self.switch(row).unwrap_or(Action::None)
            }
            Some(SettingCategory::Secrets) => {
                let secret = row
                    .checked_sub(SECRETS_START)
                    .and_then(|n| self.secret_rows().into_iter().nth(n));
                if let Some(secret) = secret.filter(|row| row.editable) {
                    self.line = Some(LineEdit::new(LineTarget::Secret(secret.name.clone()), ""));
                }
                Action::None
            }
            Some(SettingCategory::AboutMe) => self.about_activate(row),
            Some(SettingCategory::StoreSources) => self.sources_activate(row),
            Some(SettingCategory::System) => Action::Settings(SettingsAsk::ClearLogs),
            Some(SettingCategory::Advanced) => {
                self.line = Some(LineEdit::new(LineTarget::RemoveProviders, ""));
                Action::None
            }
            _ => Action::None,
        }
    }

    fn models_activate(&mut self, row: usize) -> Action {
        match row {
            MODEL_ROW => {
                let mut picker = Picker::new(PickFor::Model, Vec::new());
                picker.loading = true;
                self.picker = Some(picker);
                Action::Settings(SettingsAsk::LoadModels)
            }
            EFFORT_ROW => {
                let current = self.effort.map_or("default", Effort::name);
                let options = EFFORTS
                    .iter()
                    .map(|level| PickOption {
                        value: Some((*level).to_owned()),
                        label: (*level).to_owned(),
                        note: String::new(),
                        current: *level == current,
                    })
                    .collect();
                self.picker = Some(Picker::new(PickFor::Effort, options));
                Action::None
            }
            BY_NAME_ROW => {
                self.line = Some(LineEdit::new(LineTarget::ModelByName, ""));
                Action::None
            }
            row => match ModelTier::ALL.get(row.wrapping_sub(TIER_ROW)) {
                Some(tier) => {
                    let mut picker = Picker::new(PickFor::Tier(*tier), Vec::new());
                    picker.loading = true;
                    self.picker = Some(picker);
                    Action::Settings(SettingsAsk::LoadModels)
                }
                None => Action::None,
            },
        }
    }

    fn web_activate(&mut self, row: usize) -> Action {
        let running = self.pages.web.url.clone();
        match (row, running) {
            (0, running) => Action::Settings(SettingsAsk::Web(running.is_none())),
            (1 | 2, Some(_)) => {
                self.pages.problem = Some("stop web access to change this".into());
                Action::None
            }
            (1, None) => {
                self.pages.web.others = !self.pages.web.others;
                Action::None
            }
            (2, None) => {
                let port = self.pages.web.port.to_string();
                self.line = Some(LineEdit::new(LineTarget::Port, &port));
                Action::None
            }
            (_, Some(url)) => Action::Copy(url),
            _ => Action::None,
        }
    }

    fn about_activate(&mut self, row: usize) -> Action {
        match self.about_rows().get(row) {
            Some(AboutRow::Me) => Action::OpenMe,
            Some(AboutRow::File(index)) => {
                let Some(profile) = &mut self.pages.profile else {
                    return Action::None;
                };
                let Some(file) = profile.files.get_mut(*index) else {
                    return Action::None;
                };
                file.send = !file.send;
                Action::Settings(SettingsAsk::SaveProfile(profile.clone()))
            }
            Some(AboutRow::Snippet(index)) => self
                .pages
                .snippets
                .as_ref()
                .and_then(|snippets| snippets.get(*index))
                .map_or(Action::None, |snippet| {
                    Action::OpenSnippet(snippet.name.clone())
                }),
            None => Action::None,
        }
    }

    fn sources_activate(&mut self, row: usize) -> Action {
        let (url, key) = (self.pages.source_url.clone(), self.pages.source_key.clone());
        match row {
            0 => self.line = Some(LineEdit::new(LineTarget::SourceUrl, &url)),
            1 => self.line = Some(LineEdit::new(LineTarget::SourceKey, &key)),
            2 if url.is_empty() => {
                self.pages.problem = Some("type the repository's address first".into())
            }
            2 => return Action::Settings(SettingsAsk::ProbeSource { url, key }),
            3 if self.pages.probe.is_none() => {
                self.pages.problem = Some("check the repository first".into())
            }
            3 => return Action::Settings(SettingsAsk::AddSource { url, key }),
            _ => {}
        }
        Action::None
    }

    /// The name of what `x` removes on `row`, when it removes anything there.
    fn removable(&self, row: usize) -> Option<(String, SettingsAsk)> {
        match self.category? {
            SettingCategory::Secrets => {
                let secret = self
                    .secret_rows()
                    .into_iter()
                    .nth(row.checked_sub(SECRETS_START)?)?;
                (secret.editable && secret.set).then(|| {
                    (
                        secret.label.clone(),
                        SettingsAsk::DeleteSecret(secret.name.clone()),
                    )
                })
            }
            SettingCategory::StoreSources => {
                let source = self
                    .pages
                    .sources
                    .as_ref()?
                    .get(row.checked_sub(SOURCE_FORM_ROWS)?)?;
                Some((
                    source.name.clone(),
                    SettingsAsk::RemoveSource(source.name.clone()),
                ))
            }
            SettingCategory::AboutMe => match self.about_rows().get(row)? {
                AboutRow::Snippet(index) => {
                    let name = self.pages.snippets.as_ref()?.get(*index)?.name.clone();
                    Some((format!("@{name}"), SettingsAsk::DeleteSnippet(name)))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// What `x` would remove now, said in the hints while it waits for the second `x`.
    pub fn removing_name(&self) -> Option<String> {
        let row = self.pages.removing?;
        self.removable(row).map(|(name, _)| name)
    }

    /// Keys of a later page, before the first pages' keys; `None` leaves the key to them.
    pub(in crate::app::panels::settings) fn page_key(&mut self, key: KeyEvent) -> Option<Action> {
        let removing = self.pages.removing.take();
        let category = self.category?;
        let row = self.selected;
        match key.code {
            KeyCode::Char('x') if self.removable(row).is_some() => {
                if removing == Some(row) {
                    return self.removable(row).map(|(_, ask)| Action::Settings(ask));
                }
                self.pages.removing = Some(row);
                Some(Action::None)
            }
            KeyCode::Char('r')
                if matches!(
                    category,
                    SettingCategory::Secrets
                        | SettingCategory::AboutMe
                        | SettingCategory::StoreSources
                ) =>
            {
                // Read again by the session's loop.
                match category {
                    SettingCategory::Secrets => self.pages.secrets = None,
                    SettingCategory::AboutMe => {
                        self.pages.profile = None;
                        self.pages.snippets = None;
                    }
                    _ => self.pages.sources = None,
                }
                self.pages.problem = None;
                Some(Action::None)
            }
            KeyCode::Enter | KeyCode::Char(' ') if self.page_row(row) => Some(self.activate(row)),
            _ => None,
        }
    }

    /// Keys while the picker or a one-line box is open; `None` when neither is.
    pub(in crate::app::panels::settings) fn overlay_key(
        &mut self,
        key: KeyEvent,
    ) -> Option<Action> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if let Some(picker) = &mut self.picker {
            let count = picker.shown().len();
            match key.code {
                KeyCode::Esc => self.picker = None,
                KeyCode::Up => panel_step(&mut picker.selected, count, false),
                KeyCode::Down => panel_step(&mut picker.selected, count, true),
                KeyCode::Char('p') if ctrl => panel_step(&mut picker.selected, count, false),
                KeyCode::Char('n') if ctrl => panel_step(&mut picker.selected, count, true),
                KeyCode::Enter => return Some(self.pick(None)),
                KeyCode::Backspace => {
                    picker.filter.pop();
                    picker.selected = 0;
                }
                KeyCode::Char(c) if !ctrl => {
                    picker.filter.push(c);
                    picker.selected = 0;
                }
                _ => {}
            }
            return Some(Action::None);
        }
        let line = self.line.as_mut()?;
        match key.code {
            KeyCode::Esc => self.line = None,
            KeyCode::Enter => return Some(self.submit_line()),
            code => {
                edit_line(&mut line.input, code, ctrl);
                line.error = None;
            }
        }
        Some(Action::None)
    }

    /// Chooses the picker's option at `index` among those shown, or the selected one.
    pub fn pick(&mut self, index: Option<usize>) -> Action {
        let Some(picker) = &self.picker else {
            return Action::None;
        };
        let shown = picker.shown();
        let Some(option) = shown.get(index.unwrap_or(picker.selected)) else {
            return Action::None;
        };
        let value = option.value.clone();
        let target = picker.target;
        self.picker = None;
        let ask = match (target, value) {
            (PickFor::Tier(tier), value) => SettingsAsk::Tier(tier, value),
            (_, None) => return Action::None,
            (PickFor::Model, Some(name)) => SettingsAsk::DefaultModel(name),
            (PickFor::Effort, Some(level)) => SettingsAsk::DefaultEffort(level),
            (PickFor::Mode, Some(mode)) => SettingsAsk::Mode(mode),
        };
        Action::Settings(ask)
    }

    /// Fills the open model picker with the enabled providers' models; a tier offers the
    /// chat's model first.
    pub fn fill_models(&mut self, current: Option<&str>, providers: &[ProviderStatus]) {
        let Some(picker) = &mut self.picker else {
            return;
        };
        let chosen = match picker.target {
            PickFor::Model => current.map(str::to_owned),
            PickFor::Tier(tier) => self.tiers.get(tier).chosen.clone(),
            PickFor::Effort | PickFor::Mode => return,
        };
        let mut options = Vec::new();
        if let PickFor::Tier(_) = picker.target {
            options.push(PickOption {
                value: None,
                label: "same as the chat".to_owned(),
                note: "the model of the chat that asks".to_owned(),
                current: chosen.is_none(),
            });
        }
        for provider in providers.iter().filter(|provider| provider.enabled) {
            let Ok(models) = &provider.models else {
                continue;
            };
            for model in models {
                // The menus leave hidden models out, as the desktop's do.
                if provider.hidden.contains(&model.id) {
                    continue;
                }
                let name = format!("{}/{}", provider.name, model.id);
                options.push(PickOption {
                    current: chosen.as_deref() == Some(name.as_str()),
                    value: Some(name.clone()),
                    label: name,
                    note: String::new(),
                });
            }
        }
        picker.selected = options
            .iter()
            .position(|option| option.current)
            .unwrap_or(0);
        picker.options = options;
        picker.loading = false;
    }

    fn submit_line(&mut self) -> Action {
        let Some(line) = &mut self.line else {
            return Action::None;
        };
        let text = line.input.text.trim().to_owned();
        let ask = match &line.target {
            LineTarget::ArbiterModel => SettingsAsk::Arbiter {
                model: (!text.is_empty()).then_some(text),
                prompt: self.arbiter.prompt.clone(),
            },
            LineTarget::ModelByName => {
                if text
                    .split_once('/')
                    .is_none_or(|(provider, model)| provider.is_empty() || model.is_empty())
                {
                    line.error = Some("write the model as provider/model".into());
                    return Action::None;
                }
                SettingsAsk::DefaultModel(text)
            }
            LineTarget::Secret(_) if text.is_empty() => {
                self.line = None;
                return Action::None;
            }
            LineTarget::Secret(name) => SettingsAsk::SetSecret {
                name: name.clone(),
                value: text,
            },
            LineTarget::SourceUrl | LineTarget::SourceKey => {
                match line.target {
                    LineTarget::SourceUrl => self.pages.source_url = text,
                    _ => self.pages.source_key = text,
                }
                // A probe holds for what was typed when it ran.
                self.pages.probe = None;
                self.line = None;
                return Action::None;
            }
            LineTarget::Port => match text.parse::<u16>() {
                Ok(port) if port > 0 => {
                    self.pages.web.port = port;
                    self.line = None;
                    return Action::None;
                }
                _ => {
                    line.error = Some(format!("{text:?} is not a port number"));
                    return Action::None;
                }
            },
            LineTarget::RemoveProviders if text != REMOVE_WORD => {
                line.error = Some(format!("type {REMOVE_WORD} to go on"));
                return Action::None;
            }
            LineTarget::RemoveProviders => SettingsAsk::RemoveAllProviders,
        };
        // The box closes as the value leaves it; a secret is held nowhere after this.
        self.line = None;
        Action::Settings(ask)
    }

    /// What `Ctrl+D` asks in the review prompt's editor: the built-in prompt again.
    pub(in crate::app::panels::settings) fn arbiter_default_action(&self) -> Option<Action> {
        let editor = self.editor.as_ref()?;
        (editor.target == EditTarget::ArbiterPrompt).then(|| {
            Action::Settings(SettingsAsk::Arbiter {
                model: self.arbiter.model.clone(),
                prompt: None,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A secret leaves the box in the request and is never held in the view after it.
    #[test]
    fn a_secret_leaves_the_box_when_kept() {
        let mut line = LineEdit::new(LineTarget::Secret(HUGGINGFACE.into()), "");
        line.input.insert("hf_secret");
        assert!(line.masked());
        let mut view = crate::app::panels::settings::tests::view();
        view.line = Some(line);
        let action = view.submit_line();
        assert!(view.line.is_none());
        assert!(matches!(
            action,
            Action::Settings(SettingsAsk::SetSecret { ref name, ref value })
                if name == HUGGINGFACE && value == "hf_secret"
        ));
    }

    /// Removing every provider takes the word typed exactly.
    #[test]
    fn removing_providers_needs_the_word() {
        let mut view = crate::app::panels::settings::tests::view();
        view.line = Some(LineEdit::new(LineTarget::RemoveProviders, "remove"));
        assert!(matches!(view.submit_line(), Action::None));
        assert!(view.line.as_ref().is_some_and(|line| line.error.is_some()));
        view.line = Some(LineEdit::new(LineTarget::RemoveProviders, REMOVE_WORD));
        assert!(matches!(
            view.submit_line(),
            Action::Settings(SettingsAsk::RemoveAllProviders)
        ));
    }
}
