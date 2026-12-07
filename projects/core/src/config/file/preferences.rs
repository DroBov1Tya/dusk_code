//! What the user prefers: threads, limits, notifications, memory, speech, approvals and the like.

use super::Config;
use crate::config::{
    Appearance, ApprovalPolicy, Arbiter, Limits, Logging, Memory, RecordMode, Team, ThreadConfig,
    Traces, VersionControl, WorkHistory,
};
use crate::release::update::Channel;
use dusk_protocol::client::Saver;
use dusk_protocol::config::VoiceSettings;
use dusk_protocol::config::bounds::{
    MAX_AGENTS_AT_WORK, MAX_ATTEMPTS, MAX_DROP_KEEP_TURNS, MAX_IDLE_SCREEN_MINUTES,
    MAX_MEMORY_CHARS, MAX_MODEL_TIMEOUT_SECONDS, MAX_PLAN_TEXT_CHARS, MAX_RESUME_WITHIN_SECONDS,
    MAX_TEAM_AT_ONCE, MIN_AGENTS_AT_WORK, MIN_ATTEMPTS, MIN_DROP_KEEP_TURNS, MIN_MEMORY_CHARS,
    MIN_MODEL_TIMEOUT_SECONDS, MIN_PLAN_TEXT_CHARS, MIN_RESUME_WITHIN_SECONDS, MIN_TEAM_AT_ONCE,
};

impl Config {
    pub fn thread(&self) -> &ThreadConfig {
        &self.thread
    }

    pub fn set_record(&mut self, record: RecordMode) {
        self.thread.record = record;
    }

    pub fn team(&self) -> &Team {
        &self.team
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    pub fn sound_notifications(&self) -> bool {
        self.sound_notifications
    }

    /// Whether clients notify at all.
    pub fn notifications(&self) -> bool {
        self.notifications
    }

    pub fn set_notifications(&mut self, on: bool) {
        self.notifications = on;
    }

    pub fn set_sound_notifications(&mut self, on: bool) {
        self.sound_notifications = on;
    }

    /// The sound a notification plays; `None` is the default.
    pub fn notification_sound(&self) -> Option<&str> {
        self.notification_sound.as_deref()
    }

    /// The editor files are opened in; `None` is the system's opener.
    pub fn open_files_with(&self) -> Option<&str> {
        self.open_files_with.as_deref()
    }

    /// Whether clients hide the keys found in a chat until clicked.
    pub fn hide_keys(&self) -> bool {
        self.hide_keys
    }

    pub fn set_hide_keys(&mut self, on: bool) {
        self.hide_keys = on;
    }

    pub fn version_control(&self) -> &VersionControl {
        &self.version_control
    }

    pub fn set_branch_prefix(&mut self, prefix: &str) {
        self.version_control.branch_prefix = prefix.trim().to_owned();
    }

    pub fn arbiter(&self) -> &Arbiter {
        &self.arbiter
    }

    pub fn set_arbiter(&mut self, arbiter: Arbiter) {
        self.arbiter = arbiter;
    }

    pub fn appearance(&self) -> &Appearance {
        &self.appearance
    }

    pub fn set_idle_screen_minutes(&mut self, minutes: u32) {
        self.appearance.idle_screen_minutes = minutes.min(MAX_IDLE_SCREEN_MINUTES);
    }

    pub fn memory(&self) -> Memory {
        self.memory
    }

    pub fn set_memory_enabled(&mut self, enabled: bool) {
        self.memory.enabled = enabled;
    }

    pub fn set_memory_chars(&mut self, chars: usize) {
        self.memory.max_chars = chars.clamp(MIN_MEMORY_CHARS, MAX_MEMORY_CHARS);
    }

    pub fn work_history(&self) -> WorkHistory {
        self.work_history
    }

    pub fn set_work_history_enabled(&mut self, enabled: bool) {
        self.work_history.enabled = enabled;
    }

    pub fn set_work_history_chars(&mut self, chars: usize) {
        self.work_history.max_chars = chars.clamp(MIN_MEMORY_CHARS, MAX_MEMORY_CHARS);
    }

    pub fn update_channel(&self) -> Channel {
        self.update_channel.unwrap_or_default()
    }

    pub fn set_update_channel(&mut self, channel: Channel) {
        self.update_channel = (channel != Channel::Stable).then_some(channel);
    }

    pub fn voice(&self) -> &VoiceSettings {
        &self.voice
    }

    pub fn set_voice(&mut self, voice: VoiceSettings) {
        self.voice = voice;
    }

    pub fn approvals(&self) -> ApprovalPolicy {
        self.approvals
    }

    pub fn logging(&self) -> &Logging {
        &self.logging
    }

    pub fn set_logging_enabled(&mut self, enabled: bool) {
        self.logging.enabled = enabled;
    }

    /// The collector traces go to; empty sends none. Headers set by hand stay with it.
    pub fn set_traces_endpoint(&mut self, endpoint: &str) {
        let endpoint = endpoint.trim();
        if endpoint.is_empty() {
            self.logging.traces = None;
            return;
        }
        let headers = self
            .logging
            .traces
            .take()
            .map(|traces| traces.headers)
            .unwrap_or_default();
        self.logging.traces = Some(Traces {
            endpoint: endpoint.to_owned(),
            headers,
        });
    }

    pub fn set_approvals(&mut self, policy: ApprovalPolicy) {
        self.approvals = policy;
    }

    pub fn set_max_agents_at_work(&mut self, limit: usize) {
        self.limits.max_agents_at_work = limit.clamp(MIN_AGENTS_AT_WORK, MAX_AGENTS_AT_WORK);
    }

    pub fn set_model_timeout_seconds(&mut self, seconds: u32) {
        self.limits.model_timeout_seconds =
            seconds.clamp(MIN_MODEL_TIMEOUT_SECONDS, MAX_MODEL_TIMEOUT_SECONDS);
    }

    pub fn set_max_attempts(&mut self, attempts: u32) {
        self.limits.max_attempts = attempts.clamp(MIN_ATTEMPTS, MAX_ATTEMPTS);
    }

    pub fn set_auto_compact(&mut self, on: bool) {
        self.limits.auto_compact = on;
    }

    pub fn set_team_at_once(&mut self, at_once: u32) {
        self.limits.team_at_once = at_once.clamp(MIN_TEAM_AT_ONCE, MAX_TEAM_AT_ONCE) as usize;
    }

    pub fn set_plan_text_chars(&mut self, chars: u32) {
        self.limits.plan_text_chars =
            chars.clamp(MIN_PLAN_TEXT_CHARS, MAX_PLAN_TEXT_CHARS) as usize;
    }

    pub fn set_resume_within_seconds(&mut self, seconds: u32) {
        self.limits.resume_within_seconds =
            seconds.clamp(MIN_RESUME_WITHIN_SECONDS, MAX_RESUME_WITHIN_SECONDS);
    }

    pub fn set_wait_for_provider(&mut self, on: bool) {
        self.limits.wait_for_provider = on;
    }

    pub fn set_skill_nudges(&mut self, on: bool) {
        self.limits.skill_nudges = on;
    }

    /// Sets the group of safety settings a preset names, each of them and nothing else.
    pub fn apply_preset(&mut self, settings: dusk_protocol::config::PresetSettings) {
        self.set_approvals(settings.approvals);
        self.set_hide_keys(settings.hide_keys);
        self.set_record_changes(settings.record_changes);
    }

    /// The group as it stands, for a client to tell which preset it is, if any.
    pub fn preset_settings(&self) -> dusk_protocol::config::PresetSettings {
        dusk_protocol::config::PresetSettings {
            approvals: self.approvals(),
            hide_keys: self.hide_keys(),
            record_changes: self.limits.record_changes,
        }
    }

    pub fn set_record_changes(&mut self, on: bool) {
        self.limits.record_changes = on;
    }

    pub fn set_drop_keep_turns(&mut self, turns: u32) {
        self.limits.drop_keep_turns = turns.clamp(MIN_DROP_KEEP_TURNS, MAX_DROP_KEEP_TURNS);
    }

    /// Sets one of the switches that keep a chat's context small.
    pub fn set_saver(&mut self, saver: Saver, on: bool) {
        let limits = &mut self.limits;
        let switch = match saver {
            Saver::DropOldOutputs => &mut limits.drop_old_outputs,
            Saver::StubResults => &mut limits.stub_results,
            Saver::ShapeOutput => &mut limits.shape_output,
            Saver::CompactEarly => &mut limits.compact_early,
            Saver::StablePrefix => &mut limits.stable_prefix,
        };
        *switch = on;
    }

    pub fn set_teams(&mut self, on: bool) {
        self.limits.plan_graph = on;
    }

    /// Kept within 60 to 80, as on load.
    pub fn set_auto_compact_percent(&mut self, percent: u64) {
        self.limits.auto_compact_percent = crate::config::clamp_auto_compact_percent(percent);
    }

    /// Brings the sizes that older files could set to anything above zero within their
    /// bounds, so such a file still loads.
    pub(super) fn clamp_sizes(&mut self) {
        self.set_max_agents_at_work(self.limits.max_agents_at_work);
        self.set_memory_chars(self.memory.max_chars);
        self.set_work_history_chars(self.work_history.max_chars);
    }
}
