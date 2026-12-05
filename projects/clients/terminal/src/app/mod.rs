//! The client state: the open thread as entries, what is being typed, what the agent is
//! doing and which panel is open. Events from the core and keys from the user change it;
//! anything that needs the core goes back to the session as an `Action`. Other open
//! threads wait in tabs (`tabs`).

mod action;
mod composer;
mod events;
mod hits;
mod keys;
mod mouse;
mod panels;
pub mod schedule;
mod state;
mod submit;
mod tabs;
mod thread;

pub use action::{Action, PinAsk, commands};
pub use composer::PathPopup;
pub use composer::{EditorButton, EditorHit, EditorTarget, Input, PasteEditor, paste, shell};
pub use hits::{
    Activity, Button, ButtonHit, ChipHit, Focus, InputRow, PRESS, Pressed, Selection, TEXT_COLUMN,
    TranscriptHit,
};
pub use keys::EFFORTS;
pub use panels::providers;
pub use panels::settings;
pub use panels::{
    AgentRow, AgentWindow, AtOnceEdit, Connection, DiffView, FileButton, FileEditor, HitTarget,
    JobsView, McpRow, ModelList, OverviewView, Panel, PlansAsk, PluginRow, Preset, Preview,
    SecretEntry, SettingCategory, SettingsHit, SettingsView, SourceReader, SubagentView,
    SwitchKind, THEME_ROWS, ThreadList,
};
pub use panels::{
    AwayView, ContentsView, Field, FilesAction, FilesTab, FilesView, FormField, GitAction, GitAsk,
    GitBar, GitLine, GitProject, ProjectAction, ProjectForm, ProjectRow, ProjectsView,
    ScheduleEditor, Viewer,
};
pub use panels::{
    Choice, Confirm, PackPage, Reviewed, Row, Step, Workshop, choices, order_word, reviewed_first,
};
pub use panels::{EventLog, PullList, TaskAsk, TaskList, WorkAction, WorkPanel, work};
pub use panels::{
    FileFocus, FileRow, GraphAction, GraphLevel, GraphRow, GraphView, UsersFocus, graph,
};
pub use panels::{ViewHit, ViewTarget};
pub use panels::{archive, sheet, threads as thread_list, threads::ListRow};
pub use state::{App, OwnModel, compact_number};
#[cfg(test)]
pub(crate) use tabs::tests::app as test_app;
pub use tabs::{MAX_TABS, PLUS, Strip, Tab, TabHit, TabMove, TabTarget};
#[cfg(test)]
pub(crate) use thread::approval::tests::batch as approval_batch;
pub use thread::approval::{ApprovalHit, Asked};
pub use thread::goal::{GoalButton, GoalHit, buttons as goal_buttons};
pub use thread::poll::{Poll, PollHit, PollTarget};
pub use thread::queue::{QueueButton, QueueHit};
pub use thread::requests::ChatAction;
pub use thread::transcript::offers::allow_runs;
pub use thread::transcript::{CommandRun, keys_hidden, skill_line};
pub use thread::transcript::{Entry, ImageSpot, Layout, ShownPreview, Tone, Transcript};
