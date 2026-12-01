//! The settings panel: the state of its rows and selection (`view`), what keys, paste and
//! the mouse do in it (`input`), the editor of a skill, agent or MCP server file
//! (`editor`), and the plain types they share (`types`). The chat page has its own file
//! (`chat`); the later pages keep what they read in `pages`, handle their keys in
//! `page_keys` and ask the session through `SettingsAsk` (`ask`). Saving goes back to the
//! session as an `Action`.

mod ask;
mod chat;
mod editor;
mod find;
mod input;
mod page_keys;
mod pages;
mod types;
mod view;

pub use ask::SettingsAsk;
pub use chat::MODE_ROW;
pub use editor::FileEditor;
pub use page_keys::{AboutRow, HIDE_KEYS_ROW, REMOVE_PROVIDERS_ROW, SOURCE_FORM_ROWS};
#[cfg(test)]
pub use pages::LineEdit;
pub use pages::{LineTarget, PickFor, REMOVE_WORD};
pub use types::{
    AgentRow, EditTarget, FileButton, HitTarget, McpRow, SettingCategory, SettingsHit, SwitchKind,
};
#[cfg(test)]
pub use view::ARBITER_PROMPT_ROW;
pub use view::{ARBITER_MODEL_ROW, SettingsView, THEME_ROWS};

#[cfg(test)]
pub(crate) mod tests {
    use super::SettingsView;
    use dusk_protocol::{
        catalog::{AgentNode, AgentTree},
        config::{Memory, ModeInfo, Settings, WorkHistory},
    };

    /// A view over settings as a fresh install has them.
    pub(crate) fn view() -> SettingsView {
        let settings = Settings {
            max_agents_at_work: 4,
            model_timeout_seconds: 120,
            max_attempts: 3,
            auto_compact: true,
            auto_compact_percent: 80,
            idle_screen_minutes: 0,
            memory: Memory::default(),
            work_history: WorkHistory::default(),
            update_channel: Default::default(),
            approvals: Default::default(),
            version_control: Default::default(),
            arbiter: Default::default(),
            arbiter_default_prompt: "Judge the call.".into(),
            notifications: true,
            sound_notifications: false,
            sandbox: true,
            logging: true,
            traces_endpoint: None,
            record_reasoning: true,
            record_changes: true,
            skill_nudges: true,
            team_at_once: 2,
            teams: true,
            resume_within_seconds: 600,
            wait_for_provider: true,
            drop_old_outputs: false,
            drop_keep_turns: 2,
            stub_results: true,
            shape_output: true,
            compact_early: true,
            stable_prefix: true,
            changed: Vec::new(),
            mode: "main".into(),
            modes: vec![
                ModeInfo {
                    name: "main".into(),
                    summary: "Works on the task.".into(),
                },
                ModeInfo {
                    name: "plan".into(),
                    summary: "Plans first.".into(),
                },
            ],
            tools: Vec::new(),
            skills: Vec::new(),
            agents: AgentTree {
                root: AgentNode {
                    name: "chat".into(),
                    description: String::new(),
                    version: None,
                    enabled: true,
                    links: Vec::new(),
                    children: Vec::new(),
                    source: None,
                },
                problems: Vec::new(),
                skipped: Vec::new(),
            },
            mcp: Vec::new(),
        };
        SettingsView::new(settings, &crate::app::test_app().status)
    }
}
