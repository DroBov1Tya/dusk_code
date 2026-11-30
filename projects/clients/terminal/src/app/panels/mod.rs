//! Panels shown over the transcript: threads to open with a preview of each, the
//! settings, and the keys.

pub mod agents;
mod panel;
pub mod providers;
pub mod settings;
pub mod sheet;
pub mod threads;
pub mod work;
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
pub use work::{EventLog, PullList, TaskAsk, TaskList, WorkAction, WorkPanel};
pub use workshop::{
    Choice, Confirm, PackPage, Reviewed, Row, Step, Workshop, choices, order_word, reviewed_first,
};
