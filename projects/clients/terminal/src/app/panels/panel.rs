//! The panel shown over the transcript, and the small views some panels hold.

use ratatui::layout::Rect;

use dusk_protocol::{
    client::{
        MissingPlugin, PluginKind,
        connect::{ConnectKind, LOCAL_SERVERS, Needs},
    },
    config::{ProviderKind, ProviderType},
    model::{Model, ProviderStatus},
    release::{InstallProgress, UpdateInfo},
    thread::{
        ContextReport, JobInfo, Message, MessageRole, PlanFile, Source, SourceKind, Thread,
        UndoPoint,
    },
};

use super::{AgentWindow, SettingsView};
use crate::app::{Input, PasteEditor};

pub enum Panel {
    Threads(ThreadList),
    Settings(Box<SettingsView>),
    Help,
    Paste(PasteEditor),
    Models(ModelList),
    Agent(AgentWindow),
    Connect(Connection),
    /// The plugins found, to switch on or off.
    Plugins {
        selected: usize,
        /// The masked form for a secret setting, while one is being typed.
        entry: Option<SecretEntry>,
    },
    /// The plugin store, opened from the plugins panel.
    Workshop(Box<super::Workshop>),
    Unsent {
        selected: usize,
    },
    /// The newest version and the button that installs it; `info` is `None` while the
    /// core asks GitHub, and `note` says what the last step did.
    Update {
        info: Option<UpdateInfo>,
        note: Option<String>,
        progress: Option<InstallProgress>,
        /// The update button on the last drawn frame, as (row, left, right).
        button: Option<(u16, u16, u16)>,
    },
    /// The reasoning efforts to choose from: default first.
    Effort {
        selected: usize,
    },
    /// The user's messages to take the thread back to, oldest first.
    Undo {
        points: Vec<UndoPoint>,
        selected: usize,
    },
    /// What the context holds; `row` is the line kept in view while scrolling.
    Context {
        report: ContextReport,
        row: usize,
    },
    /// How the thread's work stands, as text; read again while open.
    Overview(Box<OverviewView>),
    Jobs(JobsView),
    /// The chat's folder's changes: the files, or one of them open.
    Diff(DiffView),
    /// The timetable; `removing` asks to press the key again.
    Schedules {
        tasks: Vec<dusk_protocol::project::Schedule>,
        selected: usize,
        removing: bool,
    },
    /// What is attached to the thread; `removing` asks to press the key again.
    Sources {
        sources: Vec<Source>,
        selected: usize,
        removing: bool,
    },
    /// `/plans`: the chat's plans, newest written first; `asking` waits for `y`.
    Plans {
        plans: Vec<PlanFile>,
        selected: usize,
        asking: Option<PlansAsk>,
    },
    /// One source open to read, opened from the list of sources.
    Source(Box<SourceReader>),
    /// A skill diff, a shell block to run, what's new or the welcome; see `panels::sheet`.
    Sheet(Box<super::sheet::Sheet>),
    /// The team's tasks, the activity log or the pull requests.
    Work(Box<super::work::WorkPanel>),
    /// `/projects`: the projects, their form and the question before a deletion.
    Projects(Box<super::ProjectsView>),
    /// `/files`: the project's files, this chat's changes and the outputs.
    Files(Box<super::FilesView>),
    /// The form of a scheduled task, opened from `/schedules`.
    ScheduleEdit(Box<super::ScheduleEditor>),
    /// The tasks that ran while the user was away.
    Away(Box<super::AwayView>),
    /// A store listing's files, opened from the Workshop.
    Contents(Box<super::ContentsView>),
}

/// What the plans panel asks `y` for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlansAsk {
    /// `d`: delete the chosen plan.
    Delete,
    /// `o`: delete every old plan.
    Old,
}

/// A source being read, a part at a time; esc returns to the list it was opened from.
pub struct SourceReader {
    pub sources: Vec<Source>,
    pub selected: usize,
    pub source: Source,
    /// None until the first part came.
    pub kind: Option<SourceKind>,
    pub text: String,
    /// Where the next part starts; none at the end.
    pub next: Option<u64>,
    /// The line kept in view while scrolling.
    pub row: usize,
    /// A picture source, as read and decoded; none for text or while it is read.
    pub picture: Option<std::sync::Arc<image::RgbaImage>>,
}

impl SourceReader {
    /// The most text one reader holds, as the other clients; the rest is left to the
    /// file's own app, so a large file does not slow each draw.
    pub const MAX_SHOWN: usize = 1024 * 1024;

    /// Whether `m` reads on: a part is left and the reader is not full.
    pub fn reads_on(&self) -> bool {
        self.next.is_some() && self.text.len() < Self::MAX_SHOWN
    }
}

/// The core's Overview and context report for the /overview panel; the plan and team
/// are the app's, which the rail shows too.
pub struct OverviewView {
    pub overview: dusk_protocol::thread::Overview,
    pub context: ContextReport,
    /// The line kept in view while scrolling.
    pub row: usize,
    /// `s` asked "Stop team? y/n": `y` stops it, any other key answers no.
    pub stopping: bool,
    /// `r` asked "Retry the failed tasks? y/n": `y` retries them, any other key answers no.
    pub retrying: bool,
    /// How many members of the running team work at once, being changed.
    pub at_once: Option<AtOnceEdit>,
    /// The member row chosen with tab, which enter opens.
    pub member: Option<usize>,
}

impl OverviewView {
    pub fn new(overview: dusk_protocol::thread::Overview, context: ContextReport) -> Self {
        Self {
            overview,
            context,
            row: 0,
            stopping: false,
            retrying: false,
            at_once: None,
            member: None,
        }
    }
}

/// How many members of a running team work at once, stepped with left and right.
pub struct AtOnceEdit {
    pub at_once: u32,
    /// Why the last save was refused.
    pub error: Option<String>,
}

pub struct DiffView {
    pub files: Vec<dusk_protocol::project::FileDiff>,
    pub selected: usize,
    /// One file is open, scrolled to `scroll`.
    pub open: bool,
    pub scroll: usize,
    /// The git actions on the project's folder.
    pub git: super::GitBar,
}

/// The thread's background jobs and the output of the chosen one, read again every second
/// while the window is open.
pub struct JobsView {
    pub jobs: Vec<JobInfo>,
    pub selected: usize,
    /// The chosen job is unfolded to its command and output.
    pub open: bool,
    /// What the chosen job printed, as read at the last refresh.
    pub output: String,
    /// The choice or the jobs changed: read again at once.
    pub stale: bool,
}

/// The configured providers as the core found them, and their models to choose from.
pub struct ModelList {
    /// `provider/model` in use.
    pub current: Option<String>,
    /// `None` while the core checks the providers.
    pub providers: Option<Vec<ProviderStatus>>,
    /// Among `rows`.
    pub selected: usize,
    /// The provider a first `d` asked to remove; a second `d` removes it.
    pub removing: Option<String>,
    /// What `/` typed to filter the list by model or provider name; `None` when not filtering.
    pub filter: Option<String>,
    /// One provider's models, checks and a new key: `providers.rs`.
    pub view: super::providers::ProvidersView,
}

/// A row of the model list: a provider, which can be checked again or removed, or one of
/// its models, which can be chosen.
#[derive(Clone, PartialEq)]
pub enum ModelRow {
    Provider(String),
    Model { provider: String, name: String },
}

impl ModelRow {
    pub fn provider(&self) -> &str {
        match self {
            ModelRow::Provider(provider) | ModelRow::Model { provider, .. } => provider,
        }
    }
}

impl ModelList {
    pub fn checking(current: Option<String>) -> Self {
        Self {
            current,
            providers: None,
            selected: 0,
            removing: None,
            filter: None,
            view: Default::default(),
        }
    }

    pub fn checked(current: Option<String>, providers: Vec<ProviderStatus>) -> Self {
        let mut list = Self {
            current,
            providers: Some(providers),
            selected: 0,
            removing: None,
            filter: None,
            view: Default::default(),
        };
        list.selected = list
            .rows()
            .iter()
            .position(|row| matches!(row, ModelRow::Model { name, .. } if Some(name) == list.current.as_ref()))
            .unwrap_or(0);
        list
    }

    /// The providers as the list shows them, each with its models: those hidden in the
    /// settings are left out but for the one in use, and a filter keeps the providers whose
    /// name or models match it.
    pub fn shown(&self) -> Vec<(&ProviderStatus, Vec<&Model>)> {
        let wanted = self
            .filter
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let mut shown = Vec::new();
        for provider in self.providers.iter().flatten() {
            let name_matches = provider.name.to_lowercase().contains(&wanted);
            let models: Vec<&Model> = provider
                .models
                .as_deref()
                .unwrap_or_default()
                .iter()
                .filter(|model| {
                    !provider.is_hidden(&model.id)
                        || self.current.as_deref()
                            == Some(format!("{}/{}", provider.name, model.id).as_str())
                })
                .filter(|model| name_matches || model.id.to_lowercase().contains(&wanted))
                .collect();
            if name_matches || !models.is_empty() {
                shown.push((provider, models));
            }
        }
        shown
    }

    /// Each provider followed by its models, as `provider/model`, in order.
    pub fn rows(&self) -> Vec<ModelRow> {
        let mut rows = Vec::new();
        for (provider, models) in self.shown() {
            rows.push(ModelRow::Provider(provider.name.clone()));
            for model in models {
                rows.push(ModelRow::Model {
                    provider: provider.name.clone(),
                    name: format!("{}/{}", provider.name, model.id),
                });
            }
        }
        rows
    }
}

pub struct ThreadList {
    pub threads: Vec<Thread>,
    /// Among `rows()`.
    pub selected: usize,
    /// The selected thread at a glance, once loaded.
    pub preview: Option<Preview>,
    /// Search, pins, the Recent view, rename and delete; see `panels::threads`.
    pub view: super::threads::ListView,
}

/// What a thread is about without its whole history: how it began and how it stands.
pub struct Preview {
    pub thread_id: String,
    /// User messages and answers with text, oldest first.
    pub messages: Vec<(MessageRole, String)>,
    pub tool_calls: usize,
}

impl Preview {
    pub fn new(thread_id: String, history: &[Message]) -> Self {
        let messages = history
            .iter()
            .filter(|message| matches!(message.role, MessageRole::User | MessageRole::Assistant))
            .filter(|message| !message.content.trim().is_empty())
            .map(|message| (message.role, message.content.clone()))
            .collect();
        let tool_calls = history.iter().map(|message| message.tool_calls.len()).sum();
        Self {
            thread_id,
            messages,
            tool_calls,
        }
    }
}

/// A plugin as the plugins panel shows it.
pub struct PluginRow {
    pub name: String,
    /// Its title when the manifest gives one, else its name.
    pub label: String,
    pub version: String,
    pub duskcode_version: Option<String>,
    pub description: String,
    pub enabled: bool,
    /// What it brings, such as `mcp` or `platform`.
    pub parts: Vec<String>,
    /// Why it does not load or what its platform says, such as a code to pair with.
    pub note: Option<String>,
    /// Its secret settings and whether each is set for this session.
    pub secrets: Vec<(String, bool)>,
    /// The settings its manifest describes, by key, with their values; none for an action.
    pub fields: Vec<(String, Option<String>)>,
}

/// A plugin's secret being typed. It is shown as stars, kept in memory only and never
/// reaches the transcript, the history or a file.
pub struct SecretEntry {
    pub plugin: String,
    /// The secret's name; empty while a setting is typed as `key=value` instead, which is
    /// saved and shown.
    pub key: String,
    pub input: Input,
    pub error: Option<String>,
}

/// Where /connect starts: the providers to pick from, each with what it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    pub kind: ConnectKind,
    /// The address a local server's preset fills in.
    address: &'static str,
}

impl Preset {
    /// Custom, Ollama, Anthropic and Google AI, then the kinds the plugins that are on
    /// bring.
    pub fn all(plugin_kinds: &[PluginKind]) -> Vec<Self> {
        let mut presets: Vec<Self> = ConnectKind::all(plugin_kinds)
            .into_iter()
            .map(|kind| Self { kind, address: "" })
            .collect();
        // Ollama is a custom server with its address filled in.
        let ollama = Self {
            kind: presets[0].kind.clone(),
            address: LOCAL_SERVERS[0].1,
        };
        presets.insert(1, ollama);
        presets
    }

    fn ollama(&self) -> bool {
        !self.address.is_empty()
    }

    pub fn label(&self) -> String {
        match self.kind.needs {
            _ if self.ollama() => "Ollama, on this machine".into(),
            Needs::Address => "Custom, OpenAI-compatible".into(),
            Needs::SignIn => format!("{}, sign in", self.kind.title),
            Needs::Key => self.kind.title.clone(),
        }
    }

    pub fn about(&self) -> String {
        match &self.kind.kind {
            _ if self.ollama() => "Models Ollama serves locally, no key. For long tasks start \
                                    Ollama with a larger OLLAMA_CONTEXT_LENGTH; its default \
                                    window is small."
                .into(),
            ProviderType::Builtin(ProviderKind::Anthropic) => {
                "Claude models with an API key from the Anthropic console. A Claude \
                 subscription works only in Anthropic's own apps."
                    .into()
            }
            ProviderType::Builtin(ProviderKind::Google) => {
                "Gemini models with an API key from Google AI Studio.".into()
            }
            ProviderType::Builtin(_) => {
                "Any server with the OpenAI API: an HTTPS URL, a key if it needs one.".into()
            }
            ProviderType::Plugin(_) => match (self.kind.about.is_empty(), self.kind.needs) {
                (false, Needs::SignIn) => format!(
                    "{}. Enter opens the sign-in page in the browser.",
                    self.kind.about
                ),
                (true, Needs::SignIn) => "Enter opens the sign-in page in the browser.".into(),
                (false, _) => self.kind.about.clone(),
                (true, _) => "Models with an API key.".into(),
            },
        }
    }

    pub fn kind(&self) -> ProviderType {
        self.kind.kind.clone()
    }

    /// No form: the browser signs in, and the provider is saved once it comes back.
    pub fn signs_in(&self) -> bool {
        self.kind.needs == Needs::SignIn
    }

    fn name(&self) -> String {
        match self.kind.needs {
            _ if self.ollama() => "ollama".into(),
            Needs::Address => String::new(),
            _ => self.kind.id(),
        }
    }

    fn url(&self) -> String {
        match self.kind.needs {
            _ if self.ollama() => self.address.into(),
            _ => self.kind.base_url(""),
        }
    }

    /// Where a key is made, to open in the browser.
    pub fn key_page(&self) -> Option<&str> {
        self.kind.key_url.as_deref()
    }

    pub fn needs_key(&self) -> bool {
        self.kind.needs == Needs::Key
    }

    /// Whether the base URL may be left empty: a plugin's kind has its own.
    pub fn own_url(&self) -> bool {
        matches!(self.kind.kind, ProviderType::Plugin(_))
    }
}

pub struct Connection {
    /// What /connect offers, as the status told it when the panel opened.
    pub presets: Vec<Preset>,
    /// Saved providers that wait for a plugin, said over the list.
    pub missing: Vec<MissingPlugin>,
    /// None while the provider is picked from the list.
    pub preset: Option<Preset>,
    /// The provider under the cursor in the list.
    pub choice: usize,
    /// Name, base URL and API key.
    pub fields: [Input; 3],
    /// The field in focus.
    pub selected: usize,
    pub error: Option<String>,
    /// Visible list or field rows on the last drawn frame.
    pub field_areas: Vec<Option<Rect>>,
    /// What the last check of the form found: `providers.rs`.
    pub check: Option<super::providers::FormCheck>,
}

impl Default for Connection {
    fn default() -> Self {
        Self::new(&[], &[])
    }
}

impl Connection {
    pub const FIELDS: usize = 3;

    pub fn new(plugin_kinds: &[PluginKind], missing: &[MissingPlugin]) -> Self {
        let presets = Preset::all(plugin_kinds);
        Self {
            field_areas: vec![None; presets.len().max(Self::FIELDS)],
            presets,
            missing: missing.to_vec(),
            preset: None,
            choice: 0,
            fields: Default::default(),
            selected: 0,
            error: None,
            check: None,
        }
    }

    /// The form as the status offers it now.
    pub fn of(status: &dusk_protocol::client::Status) -> Self {
        Self::new(&status.plugin_kinds, &status.missing_plugins)
    }

    pub fn field(&mut self) -> Option<&mut Input> {
        self.preset.as_ref()?;
        self.fields.get_mut(self.selected)
    }

    /// Opens the form for `preset`, its name and URL filled in, focus where typing
    /// starts.
    pub fn pick(&mut self, preset: Preset) {
        self.fields = Default::default();
        self.fields[0].insert(&preset.name());
        self.fields[1].insert(&preset.url());
        self.selected = match preset.kind.needs {
            Needs::Address if !preset.ollama() => 1,
            _ => 2,
        };
        self.preset = Some(preset);
        self.error = None;
    }

    /// The preset of the list at `index`.
    pub fn preset_at(&self, index: usize) -> Option<Preset> {
        self.presets.get(index).cloned()
    }

    pub fn back(&mut self) {
        self.preset = None;
        self.error = None;
    }

    /// The first plugin the saved providers wait for, to open in the Workshop.
    pub fn missing_plugin(&self) -> Option<String> {
        self.missing.iter().find_map(|entry| entry.plugin.clone())
    }
}

/// Moves a selection within `len` items, stopping at the ends.
pub fn step(selected: &mut usize, len: usize, down: bool) {
    if down {
        *selected = (*selected + 1).min(len.saturating_sub(1));
    } else {
        *selected = selected.saturating_sub(1);
    }
}
