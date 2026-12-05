//! Panels shown over the transcript: threads to open with a preview of each, the
//! settings, and the keys. `panel` is the panel itself; the rest hold the state of the
//! panels of one area each:
//!
//! - `chats`: the chats list, its archive and the small windows of the chats work;
//! - `folders`: projects, /diff with git, /files, the schedule form and the graph;
//! - `agents`: subagents' cards and windows; `work`: the team's panels;
//! - `providers`: /model and /connect beyond choosing; `workshop`: the store;
//! - `settings`: the settings panel.

pub mod agents;
mod chats;
mod folders;
mod panel;
pub mod providers;
pub mod settings;
pub mod work;
mod workshop;

pub use agents::{AgentWindow, SubagentView, ViewHit, ViewTarget};
pub use chats::{archive, sheet, threads};
pub use folders::graph;
pub use folders::{
    AwayView, Field, FileFocus, FileRow, FilesAction, FilesTab, FilesView, FormField, GitAction,
    GitAsk, GitBar, GitLine, GitProject, GraphAction, GraphLevel, GraphRow, GraphView,
    ProjectAction, ProjectForm, ProjectRow, ProjectsView, ScheduleEditor, UsersFocus, Viewer,
};
pub use panel::{
    AtOnceEdit, Connection, DiffView, JobsView, ModelList, ModelRow, OverviewView, Panel, PlansAsk,
    PluginRow, Preset, Preview, SecretEntry, SourceReader, ThreadList, step,
};
pub use settings::{
    AgentRow, FileButton, FileEditor, HitTarget, McpRow, SettingCategory, SettingsHit,
    SettingsView, SwitchKind, THEME_ROWS,
};
pub use work::{EventLog, PullList, TaskAsk, TaskList, WorkAction, WorkPanel};
pub use workshop::{
    Choice, Confirm, ContentsView, PackPage, Reviewed, Row, Step, Workshop, choices, order_word,
    reviewed_first,
};
