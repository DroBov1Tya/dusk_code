//! The settings view: its rows, selection and the actions a row gives.

use super::editor::{FileEditor, flatten};
use super::pages::keys::HIDE_KEYS_ROW;
use super::pages::{LineEdit, PageData, Picker};
use super::types::{
    AgentRow, EditTarget, FileButton, McpRow, SettingCategory, SettingsHit, SwitchKind,
};
use crate::app::{Action, Input};
use dusk_protocol::{
    catalog::{AgentTree, Problem, SkillInfo},
    client::{Command, Status},
    config::{
        ApprovalPolicy, Arbiter, ContextPolicy, ContextPreset, McpInfo, McpState, Memory, ModeInfo,
        Settings, TierStates, ToolInfo, WorkHistory,
        bounds::{
            MAX_AGENTS_AT_WORK, MAX_ATTEMPTS, MAX_MEMORY_CHARS, MAX_MODEL_TIMEOUT_SECONDS,
            MAX_RESUME_WITHIN_SECONDS, MAX_TEAM_AT_ONCE, MIN_AGENTS_AT_WORK, MIN_ATTEMPTS,
            MIN_MEMORY_CHARS, MIN_MODEL_TIMEOUT_SECONDS, MIN_RESUME_WITHIN_SECONDS,
            MIN_TEAM_AT_ONCE,
        },
    },
    model::Effort,
    release::Channel,
    system::SystemReport,
    theme::THEMES,
};
use std::{collections::BTreeSet, time::Instant};

/// The rows of the appearance page before its list of themes: the idle screen, and the
/// theme worn, changed with left and right.
pub const THEME_ROWS: usize = 2;

/// The rows of the models page: the model and effort of new chats, the context window
/// of that model (five presets and a typed count), a model typed by name, the three
/// subagent tiers, and last the providers, to connect, check or remove.
pub const MODEL_ROW: usize = 0;
pub const EFFORT_ROW: usize = 1;
pub const CONTEXT_ROW: usize = 2;
pub const MANUAL_ROW: usize = CONTEXT_ROW + 5;
pub const BY_NAME_ROW: usize = MANUAL_ROW + 1;
pub const TIER_ROW: usize = BY_NAME_ROW + 1;
pub const PROVIDERS_ROW: usize = TIER_ROW + 3;

/// The rows of the access page after the approval modes: Auto mode's arbiter.
pub const ARBITER_MODEL_ROW: usize = ApprovalPolicy::ALL.len();
pub const ARBITER_PROMPT_ROW: usize = ARBITER_MODEL_ROW + 1;

/// The rows of the limits page.
pub(super) const LIMIT_COUNT: usize = 7;

pub struct SettingsView {
    pub selected_model: Option<String>,
    pub context_policy: Option<ContextPolicy>,
    pub effective_limit: u64,
    pub effort: Option<Effort>,
    pub manual_context: Option<Input>,
    /// The branch prefix saved, and the box it is edited in while one is open.
    pub branch_prefix: String,
    pub branch_input: Option<Input>,
    pub model_error: Option<String>,
    pub max_agents_at_work: usize,
    /// Seconds a model call may stay silent before it is given up on.
    pub model_timeout_seconds: u32,
    /// Tries of one model call that wrote nothing, the first included.
    pub max_attempts: u32,
    /// Off, chats compact only with `/compact`.
    pub auto_compact: bool,
    /// The share of the context, in percent, at which a chat compacts.
    pub auto_compact_percent: u64,
    /// 0 never starts the idle screen. From the status, as `approvals`.
    pub idle_screen_minutes: u32,
    /// The id of the theme worn, from the status.
    pub theme: String,
    pub memory: Memory,
    pub work_history: WorkHistory,
    pub skill_nudges: bool,
    pub update_channel: Channel,
    pub approvals: ApprovalPolicy,
    pub sandbox: bool,
    pub logging: bool,
    /// The collector traces go to; none sends none.
    pub traces_endpoint: Option<String>,
    /// The box the collector is typed in, while it is open.
    pub traces_input: Option<Input>,
    pub record_reasoning: bool,
    pub record_changes: bool,
    pub team_at_once: u32,
    pub teams: bool,
    pub resume_within_seconds: u32,
    pub wait_for_provider: bool,
    pub drop_old_outputs: bool,
    pub drop_keep_turns: u32,
    pub stub_results: bool,
    pub shape_output: bool,
    pub compact_early: bool,
    pub stable_prefix: bool,
    /// From the status, as `approvals`.
    pub notifications: bool,
    pub sound_notifications: bool,
    /// Whether the keys found in a chat are drawn hidden; from the status.
    pub hide_keys: bool,
    /// The mode whose tools are shown.
    pub mode: String,
    pub tools: Vec<ToolInfo>,
    pub skills: Vec<SkillInfo>,
    pub mcp: Vec<McpInfo>,
    /// The MCP servers whose tools are listed under them.
    pub mcp_open: BTreeSet<String>,
    /// The chat first, then every agent under it.
    pub agents: Vec<AgentRow>,
    pub problems: Vec<Problem>,
    /// Links to agents that are not there; shown as notes, since the rest works.
    pub skipped: Vec<Problem>,
    /// `None` is the category menu.
    pub category: Option<SettingCategory>,
    pub selected: usize,
    /// The skill or MCP server open beside the list.
    pub editor: Option<FileEditor>,
    /// The system tab's numbers and when they were read; refreshed while it is open.
    pub system: Option<(SystemReport, Instant)>,
    /// What can be clicked on the last drawn frame.
    pub hits: Vec<SettingsHit>,
    /// The first list row shown.
    pub top: usize,
    /// What is typed after `/`; while open, the list is its hits.
    pub search: Option<Input>,
    /// The keys of the rows that differ from the default.
    pub changed: Vec<String>,
    /// The category's reset waits for a second `D`.
    pub confirm_reset: bool,
    /// Every mode, in the order Tab walks them.
    pub modes: Vec<ModeInfo>,
    pub arbiter: Arbiter,
    /// The built-in review prompt, shown and reset to.
    pub arbiter_default: String,
    /// The subagent tiers' models, from the status.
    pub tiers: TierStates,
    /// What the later pages read from the core.
    pub pages: PageData,
    /// The one-line box of a later page, while one is open.
    pub line: Option<LineEdit>,
    /// The list open over the page, while one is.
    pub picker: Option<Picker>,
}

/// The agent limit takes the first row of the agents list.
pub(super) const LIMIT_ROWS: usize = 1;

/// The memory's size moves in steps this large, within these bounds.
pub(super) const MEMORY_STEP: usize = 500;

pub(super) const MEMORY_CHARS: std::ops::RangeInclusive<usize> =
    MIN_MEMORY_CHARS..=MAX_MEMORY_CHARS;

pub(super) const PAGE: usize = 20;

pub(super) const WHEEL: usize = 3;

impl SettingsView {
    pub fn new(settings: Settings, status: &Status) -> Self {
        let mut agents = Vec::new();
        flatten(&settings.agents.root, 0, &[], true, true, &mut agents);
        let AgentTree {
            problems, skipped, ..
        } = settings.agents;
        Self {
            system: None,
            selected_model: None,
            context_policy: None,
            effective_limit: 0,
            effort: None,
            manual_context: None,
            branch_prefix: settings.version_control.branch_prefix,
            branch_input: None,
            model_error: None,
            max_agents_at_work: settings.max_agents_at_work,
            model_timeout_seconds: settings.model_timeout_seconds,
            max_attempts: settings.max_attempts,
            auto_compact: settings.auto_compact,
            auto_compact_percent: settings.auto_compact_percent,
            idle_screen_minutes: status.idle_screen_minutes,
            theme: status.theme.clone(),
            mode: settings.mode,
            memory: settings.memory,
            work_history: settings.work_history,
            skill_nudges: settings.skill_nudges,
            update_channel: settings.update_channel,
            approvals: status.approvals,
            sandbox: settings.sandbox,
            logging: settings.logging,
            traces_endpoint: settings.traces_endpoint,
            traces_input: None,
            record_reasoning: settings.record_reasoning,
            record_changes: settings.record_changes,
            team_at_once: settings.team_at_once,
            teams: settings.teams,
            resume_within_seconds: settings.resume_within_seconds,
            wait_for_provider: settings.wait_for_provider,
            drop_old_outputs: settings.drop_old_outputs,
            drop_keep_turns: settings.drop_keep_turns,
            stub_results: settings.stub_results,
            shape_output: settings.shape_output,
            compact_early: settings.compact_early,
            stable_prefix: settings.stable_prefix,
            notifications: status.notifications,
            sound_notifications: status.sound_notifications,
            hide_keys: status.hide_keys,
            tools: settings.tools,
            skills: settings.skills,
            mcp: settings.mcp,
            mcp_open: BTreeSet::new(),
            agents,
            problems,
            skipped,
            category: None,
            selected: 0,
            editor: None,
            hits: Vec::new(),
            top: 0,
            search: None,
            changed: settings.changed,
            confirm_reset: false,
            modes: settings.modes,
            arbiter: settings.arbiter,
            arbiter_default: settings.arbiter_default_prompt,
            tiers: status.model_tiers.clone(),
            pages: PageData::default(),
            line: None,
            picker: None,
        }
    }

    /// Fresh settings in place of these, keeping where the user is.
    pub fn refresh(&mut self, settings: Settings, status: &Status) {
        let mut next = Self::new(settings, status);
        next.selected_model = self.selected_model.clone();
        next.context_policy = self.context_policy;
        next.effective_limit = self.effective_limit;
        next.effort = self.effort;
        next.manual_context = self.manual_context.take();
        next.branch_input = self.branch_input.take();
        next.traces_input = self.traces_input.take();
        next.model_error = self.model_error.take();
        next.category = self.category;
        next.selected = self.selected.min(next.len().saturating_sub(1));
        next.editor = self.editor.take();
        next.system = self.system.take();
        next.mcp_open = std::mem::take(&mut self.mcp_open);
        next.top = self.top;
        next.search = self.search.take();
        next.pages = std::mem::take(&mut self.pages);
        next.line = self.line.take();
        next.picker = self.picker.take();
        *self = next;
    }

    pub fn len(&self) -> usize {
        if self.search.is_some() {
            return self.hits().len();
        }
        match self.category {
            None => SettingCategory::ALL.len(),
            Some(SettingCategory::Models) => PROVIDERS_ROW + 1,
            Some(SettingCategory::Chat) => super::pages::chat::CHAT_ROWS,
            Some(SettingCategory::Agents) => LIMIT_ROWS + self.agents.len(),
            Some(SettingCategory::Tools) => self.tools.len(),
            Some(SettingCategory::Personalize) => 5,
            Some(SettingCategory::Limits) => LIMIT_COUNT,
            Some(SettingCategory::Appearance) => THEME_ROWS + THEMES.len(),
            Some(SettingCategory::Notifications) => 2,
            Some(SettingCategory::Updates) => 2,
            Some(SettingCategory::Access) => ARBITER_PROMPT_ROW + 1,
            Some(SettingCategory::Advanced) => super::pages::keys::ADVANCED_ROWS,
            Some(SettingCategory::VersionControl) => 1,
            Some(SettingCategory::System) => 1,
            Some(SettingCategory::Skills) => self.skills.len(),
            Some(SettingCategory::Mcp) => self.mcp_rows().len(),
            Some(
                category @ (SettingCategory::WebAccess
                | SettingCategory::Secrets
                | SettingCategory::AboutMe
                | SettingCategory::StoreSources),
            ) => self.page_len(category),
        }
    }

    /// The MCP list as shown: each server, then its tools when they are open.
    pub fn mcp_rows(&self) -> Vec<McpRow<'_>> {
        let mut rows = Vec::new();
        for server in &self.mcp {
            rows.push(McpRow::Server(server));
            if self.mcp_open.contains(&server.name) {
                rows.extend(server.tools.iter().map(|tool| McpRow::Tool(server, tool)));
            }
        }
        rows
    }

    pub(super) fn mcp_server(&self, row: usize) -> Option<&McpInfo> {
        match self.mcp_rows().get(row)? {
            McpRow::Server(server) | McpRow::Tool(server, _) => Some(server),
        }
    }

    /// Lists the tools of the server on `row`, or hides them and selects the server.
    pub(super) fn toggle_mcp_tools(&mut self, row: usize) {
        let Some(name) = self.mcp_server(row).map(|server| server.name.clone()) else {
            return;
        };
        if !self.mcp_open.remove(&name) {
            self.mcp_open.insert(name);
            return;
        }
        self.selected = self
            .mcp_rows()
            .iter()
            .position(|row| matches!(row, McpRow::Server(server) if server.name == name))
            .unwrap_or(0);
    }

    pub(super) fn model_action(&self, row: usize) -> Option<Action> {
        // The providers open without a chosen model too: that is where one is connected.
        if row == PROVIDERS_ROW {
            return Some(Action::Command(Command::Model {
                name: None,
                thread_id: None,
            }));
        }
        self.selected_model.as_ref()?;
        match row.checked_sub(CONTEXT_ROW)? {
            0 => Some(Action::SetContextPolicy(ContextPolicy::Auto)),
            preset @ 1..=4 => Some(Action::SetContextPolicy(ContextPolicy::Fixed(
                ContextPreset::ALL[preset - 1],
            ))),
            _ => None,
        }
    }

    pub fn edit_branch_prefix(&mut self) {
        let mut input = Input::default();
        input.set(self.branch_prefix.clone());
        input.select_all();
        self.branch_input = Some(input);
    }

    pub(super) fn edit_traces(&mut self) {
        let mut input = Input::default();
        input.set(self.traces_endpoint.clone().unwrap_or_default());
        input.select_all();
        self.traces_input = Some(input);
    }

    pub(super) fn edit_manual_context(&mut self) {
        if self.selected_model.is_none() {
            self.model_error = Some("choose a model with /model first".into());
            return;
        }
        let tokens = match self.context_policy {
            Some(ContextPolicy::Manual(tokens)) => tokens,
            _ => self.effective_limit,
        };
        let mut input = Input::default();
        input.set(tokens.to_string());
        input.select_all();
        self.manual_context = Some(input);
        self.model_error = None;
    }

    /// The agent on a row of the agents list; the limit row and the chat have none.
    pub(super) fn agent(&self, row: usize) -> Option<&AgentRow> {
        let agent = self.agents.get(row.checked_sub(LIMIT_ROWS)?)?;
        (agent.depth > 0).then_some(agent)
    }

    /// The agent on a row that has an AGENT.md to edit.
    pub(super) fn agent_file(&self, row: usize) -> Option<String> {
        let agent = self.agent(row)?;
        agent.version.map(|_| agent.name.clone())
    }

    /// What moving the limit on the selected row asks of the core.
    pub(super) fn limit_action(&self, more: bool) -> Action {
        let step = |value: u32, floor: u32, ceil: u32| match more {
            true => (value + 1).min(ceil),
            false => value.saturating_sub(1).max(floor),
        };
        match self.selected {
            0 => Action::SetAgentLimit(step(
                self.max_agents_at_work as u32,
                MIN_AGENTS_AT_WORK as u32,
                MAX_AGENTS_AT_WORK as u32,
            ) as usize),
            1 => Action::SetModelTimeout(step(
                self.model_timeout_seconds,
                MIN_MODEL_TIMEOUT_SECONDS,
                MAX_MODEL_TIMEOUT_SECONDS,
            )),
            2 => Action::SetMaxAttempts(step(self.max_attempts, MIN_ATTEMPTS, MAX_ATTEMPTS)),
            // Right turns a switch on, left off.
            3 => turn(SwitchKind::Teams, "teams", self.teams, more),
            4 => Action::SetDefaultTeamAtOnce(step(
                self.team_at_once,
                MIN_TEAM_AT_ONCE,
                MAX_TEAM_AT_ONCE,
            )),
            5 => turn(
                SwitchKind::WaitForProvider,
                "waiting for the provider",
                self.wait_for_provider,
                more,
            ),
            6 => Action::SetResumeMinutes(step(
                self.resume_within_seconds / 60,
                MIN_RESUME_WITHIN_SECONDS / 60,
                MAX_RESUME_WITHIN_SECONDS / 60,
            )),
            _ => Action::None,
        }
    }

    /// A size changes nothing while its feature is off.
    pub(super) fn memory_size_action(&self, row: usize, more: bool) -> Action {
        let current = match row {
            1 if self.memory.enabled => self.memory.max_chars,
            3 if self.work_history.enabled => self.work_history.max_chars,
            _ => return Action::None,
        };
        let chars = current - current % MEMORY_STEP;
        let chars = if more {
            chars.saturating_add(MEMORY_STEP)
        } else if chars == current {
            chars.saturating_sub(MEMORY_STEP)
        } else {
            chars
        };
        let chars = chars.clamp(*MEMORY_CHARS.start(), *MEMORY_CHARS.end());
        if chars == current {
            return Action::None;
        }
        match row {
            1 => Action::SetMemoryChars(chars),
            _ => Action::SetWorkHistoryChars(chars),
        }
    }

    /// What switching `row` asks of the core.
    pub(super) fn switch(&self, row: usize) -> Option<Action> {
        let (kind, name, on) = match self.category? {
            SettingCategory::Models => return self.model_action(row),
            SettingCategory::Agents => {
                let agent = self.agent(row)?;
                (SwitchKind::Agent, agent.name.clone(), agent.enabled)
            }
            SettingCategory::Tools => {
                let tool = self.tools.get(row)?;
                (SwitchKind::Tool, tool.name.clone(), tool.enabled)
            }
            SettingCategory::Skills => {
                let skill = self.skills.get(row)?;
                (SwitchKind::Skill, skill.name.clone(), skill.enabled)
            }
            SettingCategory::Mcp => match *self.mcp_rows().get(row)? {
                McpRow::Server(server) => {
                    let on = server.state != McpState::Off;
                    (SwitchKind::Mcp, server.name.clone(), on)
                }
                McpRow::Tool(_, tool) => (SwitchKind::Tool, tool.name.clone(), tool.enabled),
            },
            SettingCategory::Personalize if row == 2 => (
                SwitchKind::WorkHistory,
                "work history".into(),
                self.work_history.enabled,
            ),
            SettingCategory::Personalize if row == 4 => (
                SwitchKind::SkillNudges,
                "skill fixes".into(),
                self.skill_nudges,
            ),
            SettingCategory::Personalize if row != 0 => return None,
            SettingCategory::Chat => return self.chat_switch(row),
            SettingCategory::Limits if row == 3 => (SwitchKind::Teams, "teams".into(), self.teams),
            SettingCategory::Limits if row == 5 => (
                SwitchKind::WaitForProvider,
                "waiting for the provider".into(),
                self.wait_for_provider,
            ),
            SettingCategory::Appearance => {
                let theme = THEMES.get(row.checked_sub(THEME_ROWS)?)?;
                return Some(Action::SetTheme(theme.id.to_owned()));
            }
            SettingCategory::Limits => return None,
            SettingCategory::VersionControl => return None,
            SettingCategory::Notifications if row == 0 => (
                SwitchKind::Notifications,
                "notifications".into(),
                self.notifications,
            ),
            SettingCategory::Notifications => (
                SwitchKind::SoundNotifications,
                "the bell".into(),
                self.sound_notifications,
            ),
            SettingCategory::Personalize => {
                (SwitchKind::Memory, "memory".into(), self.memory.enabled)
            }
            SettingCategory::Updates if row == 0 => {
                let dev = self.update_channel == Channel::Dev;
                (SwitchKind::DevChannel, "dev".into(), dev)
            }
            SettingCategory::Updates => {
                return Some(Action::Command(Command::Update { channel: None }));
            }
            // One mode at a time: choosing one is the only move, and Sandbox needs a
            // plugin that confines commands.
            SettingCategory::Access if row < ApprovalPolicy::ALL.len() => {
                let policy = ApprovalPolicy::ALL[row];
                if self.approvals == policy || policy == ApprovalPolicy::Sandbox && !self.sandbox {
                    return None;
                }
                (SwitchKind::Approvals(policy), policy.name().into(), false)
            }
            SettingCategory::Access => return None,
            SettingCategory::Secrets if row == HIDE_KEYS_ROW => (
                SwitchKind::HideKeys,
                "hiding keys in chat".into(),
                self.hide_keys,
            ),
            SettingCategory::WebAccess
            | SettingCategory::Secrets
            | SettingCategory::AboutMe
            | SettingCategory::StoreSources => return None,
            SettingCategory::Advanced if row == 0 => {
                (SwitchKind::Logging, "logs".into(), self.logging)
            }
            SettingCategory::Advanced if row == 2 => (
                SwitchKind::RecordReasoning,
                "reasoning in chats".into(),
                self.record_reasoning,
            ),
            SettingCategory::Advanced if row == 3 => (
                SwitchKind::RecordChanges,
                "recording file changes".into(),
                self.record_changes,
            ),
            SettingCategory::Advanced => return None,
            SettingCategory::System => return None,
        };
        Some(Action::Switch {
            kind,
            name,
            on: !on,
        })
    }
}

/// What left or right asks of a switch row: right turns it on, left off.
pub(super) fn turn(kind: SwitchKind, name: &str, on: bool, more: bool) -> Action {
    match more != on {
        true => Action::Switch {
            kind,
            name: name.into(),
            on: more,
        },
        false => Action::None,
    }
}

impl SettingsView {
    /// A click opens a category or a file, or selects a row; a second click on a selected
    /// row switches it.
    pub fn click_row(&mut self, row: usize) -> Action {
        if self.search.is_some() {
            if let Some(hit) = self.hits().get(row).copied() {
                self.open_hit(hit);
            }
            return Action::None;
        }
        if let Some(action) = self.page_click(row) {
            return action;
        }
        match self.category {
            None => {
                self.category = SettingCategory::ALL.get(row).copied();
                self.pages.problem = None;
                self.selected = 0;
                self.top = 0;
            }
            Some(SettingCategory::Appearance) if row >= THEME_ROWS => {
                self.selected = row;
                return self.switch(row).unwrap_or(Action::None);
            }
            Some(SettingCategory::VersionControl) => {
                self.selected = row;
                if self.branch_input.is_none() {
                    self.edit_branch_prefix();
                }
            }
            Some(SettingCategory::Advanced) if row == 1 => {
                self.selected = row;
                if self.traces_input.is_none() {
                    self.edit_traces();
                }
            }
            Some(SettingCategory::Models) => {
                self.selected = row;
                if row == MANUAL_ROW {
                    if self.manual_context.is_none() {
                        self.edit_manual_context();
                    }
                } else {
                    self.manual_context = None;
                    return self.model_action(row).unwrap_or(Action::None);
                }
            }
            Some(category) if self.opens_file(category, row) => {
                self.selected = row;
                let unsaved = self.editor.as_ref().is_some_and(FileEditor::changed);
                if let Some(editor) = self.editor.as_mut().filter(|_| unsaved) {
                    editor.error = Some("save or revert this one first".into());
                    return Action::None;
                }
                return match category {
                    SettingCategory::Access => {
                        self.open_arbiter_prompt();
                        None
                    }
                    SettingCategory::Agents => self.agent_file(row).map(Action::OpenAgentFile),
                    SettingCategory::Skills => self
                        .skills
                        .get(row)
                        .map(|skill| Action::OpenSkill(skill.name.clone())),
                    _ => self
                        .mcp_server(row)
                        .map(|server| Action::OpenMcp(Some(server.name.clone()))),
                }
                .unwrap_or(Action::None);
            }
            Some(_) if self.selected == row => return self.switch(row).unwrap_or(Action::None),
            Some(_) => self.selected = row,
        }
        Action::None
    }

    /// Whether a click on `row` opens a file beside the list rather than selecting it.
    pub(super) fn opens_file(&self, category: SettingCategory, row: usize) -> bool {
        match category {
            SettingCategory::Agents => self.agent_file(row).is_some(),
            SettingCategory::Skills => true,
            SettingCategory::Mcp => matches!(self.mcp_rows().get(row), Some(McpRow::Server(_))),
            SettingCategory::Access => row == ARBITER_PROMPT_ROW,
            SettingCategory::Models
            | SettingCategory::Chat
            | SettingCategory::WebAccess
            | SettingCategory::Secrets
            | SettingCategory::AboutMe
            | SettingCategory::StoreSources
            | SettingCategory::Tools
            | SettingCategory::Personalize
            | SettingCategory::Limits
            | SettingCategory::Appearance
            | SettingCategory::Notifications
            | SettingCategory::Updates
            | SettingCategory::VersionControl
            | SettingCategory::System
            | SettingCategory::Advanced => false,
        }
    }

    pub fn press(&mut self, button: FileButton) -> Action {
        let Some(editor) = &mut self.editor else {
            return Action::None;
        };
        let text = editor.text.text.clone();
        match (button, &editor.target) {
            (FileButton::Save, EditTarget::Skill(name)) => Action::SaveSkill {
                name: name.clone(),
                text,
            },
            (FileButton::Save, EditTarget::Agent(name)) => Action::SaveAgentFile {
                name: name.clone(),
                text,
            },
            (FileButton::Save, EditTarget::Mcp(old)) => Action::SaveMcp {
                old: old.clone(),
                text,
            },
            // Reading the file again drops every change.
            (FileButton::Revert, EditTarget::Skill(name)) => Action::OpenSkill(name.clone()),
            (FileButton::Revert, EditTarget::Agent(name)) => Action::OpenAgentFile(name.clone()),
            (FileButton::Revert, EditTarget::Mcp(name)) => Action::OpenMcp(name.clone()),
            (FileButton::Save, EditTarget::ArbiterPrompt) => {
                let prompt = text.trim().to_owned();
                let prompt = (prompt != self.arbiter_default.trim()).then_some(prompt);
                Action::Settings(super::SettingsAsk::Arbiter {
                    model: self.arbiter.model.clone(),
                    prompt,
                })
            }
            (FileButton::Revert, EditTarget::ArbiterPrompt) => {
                let original = editor.original.clone();
                editor.text = Input::holding(original);
                Action::None
            }
            (FileButton::Close, _) if editor.changed() => {
                editor.error = Some("unsaved: save with Ctrl+S or revert with Ctrl+R".into());
                Action::None
            }
            (FileButton::Close, _) => {
                self.editor = None;
                Action::None
            }
        }
    }
}
