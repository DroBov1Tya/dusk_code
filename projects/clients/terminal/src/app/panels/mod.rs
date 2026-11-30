//! Panels shown over the transcript: threads to open with a preview of each, the
//! settings, and the keys.

pub mod agents;
mod contents;
mod files;
mod git;
mod panel;
mod projects;
mod schedule_editor;
pub mod settings;
mod workshop;

pub use agents::{AgentWindow, SubagentView};
pub use panel::{
    AtOnceEdit, Connection, DiffView, JobsView, ModelList, ModelRow, OverviewView, Panel, PlansAsk,
    PluginRow, Preset, Preview, SecretEntry, SourceReader, ThreadList, step,
};
pub use settings::{
    AgentRow, FileButton, FileEditor, HitTarget, McpRow, SettingCategory, SettingsHit,
    SettingsView, SwitchKind, THEME_ROWS,
};
pub use contents::ContentsView;
pub use files::{FilesAction, FilesTab, FilesView, Viewer};
pub use git::{GitAction, GitAsk, GitBar, GitLine, GitProject};
pub use projects::{FormField, ProjectAction, ProjectForm, ProjectRow, ProjectsView};
pub use schedule_editor::{AwayView, Field, ScheduleEditor};
pub use workshop::{
    Choice, Confirm, PackPage, Reviewed, Row, Step, Workshop, choices, order_word, reviewed_first,
};
