//! Panels shown over the transcript: threads to open with a preview of each, the
//! settings, and the keys.

mod agent_views;
pub mod agents;
pub mod archive;
mod contents;
mod files;
mod git;
pub mod graph;
mod panel;
mod projects;
pub mod providers;
mod schedule_editor;
pub mod settings;
pub mod sheet;
pub mod threads;
pub mod work;
mod workshop;

pub use agent_views::{ViewHit, ViewTarget};
pub use agents::{AgentWindow, SubagentView};
pub use contents::ContentsView;
pub use files::{FilesAction, FilesTab, FilesView, Viewer};
pub use git::{GitAction, GitAsk, GitBar, GitLine, GitProject};
pub use graph::{FileFocus, FileRow, GraphAction, GraphLevel, GraphRow, GraphView, UsersFocus};
pub use panel::{
    AtOnceEdit, Connection, DiffView, JobsView, ModelList, ModelRow, OverviewView, Panel, PlansAsk,
    PluginRow, Preset, Preview, SecretEntry, SourceReader, ThreadList, step,
};
pub use projects::{FormField, ProjectAction, ProjectForm, ProjectRow, ProjectsView};
pub use schedule_editor::{AwayView, Field, ScheduleEditor};
pub use settings::{
    AgentRow, FileButton, FileEditor, HitTarget, McpRow, SettingCategory, SettingsHit,
    SettingsView, SwitchKind, THEME_ROWS,
};
pub use work::{EventLog, PullList, TaskAsk, TaskList, WorkAction, WorkPanel};
pub use workshop::{
    Choice, Confirm, PackPage, Reviewed, Row, Step, Workshop, choices, order_word, reviewed_first,
};
