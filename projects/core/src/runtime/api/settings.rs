//! The settings a client changes: modes, tools, memory, limits and policies.

use crate::runtime::Runtime;
use crate::{
    catalog::modes::Modes,
    config::ApprovalPolicy,
    release::update::Channel,
    tools::{ToolKind, ToolScope},
};
use anyhow::Result;
use std::sync::Arc;

impl Runtime {
    /// Every mode of the chat, in the order Tab walks them.
    pub fn modes(&self) -> Vec<String> {
        Modes::new(&self.launcher.paths.modes_dir()).list()
    }

    /// Every mode with the first sentence of its prompt, for a client to describe it.
    pub fn mode_infos(&self) -> Vec<dusk_protocol::config::ModeInfo> {
        let dir = self.launcher.paths.modes_dir();
        let modes = Modes::new(&dir);
        modes
            .list()
            .into_iter()
            .map(|name| {
                // The prompt the thread uses, so a built-in mode without a file shows
                // its template's summary.
                let prompt = modes.prompt(&name).ok().flatten().unwrap_or_default();
                let flat = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
                let end = flat.find(". ").map_or(flat.len(), |at| at + 1);
                let summary = flat[..end].chars().take(200).collect();
                dusk_protocol::config::ModeInfo { name, summary }
            })
            .collect()
    }

    /// Moves the chat to the next mode; its prompt and tools apply from the next step.
    pub fn next_mode(&self) -> Result<String> {
        let current = self.config().current().mode().to_owned();
        let next = Modes::new(&self.launcher.paths.modes_dir()).next(&current);
        self.config()
            .update(|config| config.set_mode(next.clone()))?;
        Ok(next)
    }

    /// Moves the chat to the mode named, one of [`Runtime::modes`].
    pub fn set_mode(&self, name: &str) -> Result<()> {
        anyhow::ensure!(
            self.modes().iter().any(|mode| mode == name),
            "no mode is named {name}; /mode lists them"
        );
        self.config()
            .update(|config| config.set_mode(name.to_owned()))?;
        Ok(())
    }

    pub fn set_tool_enabled(&self, name: &str, enabled: bool) -> Result<()> {
        self.launcher.config.update(|config| {
            let mode = config.mode().to_owned();
            config.set_mode_tool_enabled(&mode, name, enabled);
        })?;
        Ok(())
    }

    pub fn set_memory_enabled(&self, enabled: bool) -> Result<()> {
        self.config()
            .update(|config| config.set_memory_enabled(enabled))?;
        Ok(())
    }

    pub fn set_memory_chars(&self, chars: usize) -> Result<()> {
        self.config()
            .update(|config| config.set_memory_chars(chars))?;
        Ok(())
    }

    pub fn set_work_history_enabled(&self, enabled: bool) -> Result<()> {
        self.config()
            .update(|config| config.set_work_history_enabled(enabled))?;
        Ok(())
    }

    pub fn set_work_history_chars(&self, chars: usize) -> Result<()> {
        self.config()
            .update(|config| config.set_work_history_chars(chars))?;
        Ok(())
    }

    pub fn set_update_channel(&self, channel: Channel) -> Result<()> {
        self.config()
            .update(|config| config.set_update_channel(channel))?;
        Ok(())
    }

    pub fn set_max_agents_at_work(&self, limit: usize) -> Result<()> {
        self.launcher
            .config
            .update(|config| config.set_max_agents_at_work(limit))?;
        Ok(())
    }

    /// Turns every log and trace of the process off or on again, at once.
    pub fn set_logging_enabled(&self, enabled: bool) -> Result<()> {
        self.config()
            .update(|config| config.set_logging_enabled(enabled))?;
        crate::init::logs::set_enabled(enabled);
        Ok(())
    }

    /// Removes these keys of the file, each one of a row, so they take their defaults.
    pub fn reset_settings(&self, keys: &[String]) -> Result<()> {
        let config = self.config().try_update(|config| config.reset_keys(keys))?;
        crate::init::logs::set_enabled(config.logging().enabled);
        Ok(())
    }

    /// Sets one key of the file as typed; returns the value saved.
    pub fn set_config_key(&self, key: &str, value: &str) -> Result<String> {
        let mut shown = String::new();
        let config = self.config().try_update(|config| {
            let (config, saved) = config.set_key(key, value)?;
            shown = saved;
            Ok(config)
        })?;
        crate::init::logs::set_enabled(config.logging().enabled);
        Ok(shown)
    }

    pub fn set_idle_screen_minutes(&self, minutes: u32) -> Result<()> {
        self.config()
            .update(|config| config.set_idle_screen_minutes(minutes))?;
        Ok(())
    }

    pub fn set_notifications(&self, on: bool) -> Result<()> {
        self.config()
            .update(|config| config.set_notifications(on))?;
        Ok(())
    }

    /// The version control branch prefix; empty adds none.
    pub fn set_branch_prefix(&self, prefix: &str) -> Result<()> {
        self.config()
            .update(|config| config.set_branch_prefix(prefix))?;
        Ok(())
    }

    pub fn set_arbiter(&self, arbiter: crate::config::Arbiter) -> Result<()> {
        let arbiter = arbiter.normalized();
        arbiter.validate().map_err(anyhow::Error::msg)?;
        self.config().update(|config| config.set_arbiter(arbiter))?;
        Ok(())
    }

    pub fn set_sound_notifications(&self, on: bool) -> Result<()> {
        self.config()
            .update(|config| config.set_sound_notifications(on))?;
        Ok(())
    }

    /// Full access answers every approval request with yes.
    /// Sets every setting of a preset in one save, so the file never holds half of one.
    pub fn apply_preset(&self, preset: dusk_protocol::config::Preset) -> Result<()> {
        let sandbox = self.config().current().command_wrapper().is_some();
        let settings = preset.settings(sandbox);
        self.config()
            .update(|config| config.apply_preset(settings))?;
        Ok(())
    }

    pub fn set_approvals(&self, policy: ApprovalPolicy) -> Result<()> {
        self.config()
            .update(|config| config.set_approvals(policy))?;
        Ok(())
    }

    /// Seconds a model call may stay silent before it is given up on.
    pub fn set_model_timeout(&self, seconds: u32) -> Result<()> {
        self.launcher
            .config
            .update(|config| config.set_model_timeout_seconds(seconds))?;
        Ok(())
    }

    /// Tries of one model call that wrote nothing, the first included.
    pub fn set_max_attempts(&self, attempts: u32) -> Result<()> {
        self.launcher
            .config
            .update(|config| config.set_max_attempts(attempts))?;
        Ok(())
    }

    /// Whether chats compact their context on its own; every chat reads it at its next check.
    pub fn set_auto_compact(&self, on: bool) -> Result<()> {
        self.launcher
            .config
            .update(|config| config.set_auto_compact(on))?;
        Ok(())
    }

    /// The share of the input limit at which chats compact, kept within 60 to 80.
    pub fn set_auto_compact_percent(&self, percent: u64) -> Result<()> {
        self.launcher
            .config
            .update(|config| config.set_auto_compact_percent(percent))?;
        Ok(())
    }

    /// Members of one team at work at once, for the teams that start from now.
    pub fn set_default_team_at_once(&self, at_once: u32) -> Result<()> {
        self.config()
            .update(|config| config.set_team_at_once(at_once))?;
        Ok(())
    }

    /// The longest a task's text, acceptance or brief may be in a team's plan.
    pub fn set_plan_text_chars(&self, chars: u32) -> Result<()> {
        self.config()
            .update(|config| config.set_plan_text_chars(chars))?;
        Ok(())
    }

    pub fn set_resume_within_seconds(&self, seconds: u32) -> Result<()> {
        self.config()
            .update(|config| config.set_resume_within_seconds(seconds))?;
        Ok(())
    }

    /// The collector traces go to; the exporter is built at start, so it applies then.
    pub fn set_traces_endpoint(&self, endpoint: Option<&str>) -> Result<()> {
        let endpoint = endpoint.unwrap_or_default();
        self.config()
            .update(|config| config.set_traces_endpoint(endpoint))?;
        Ok(())
    }

    /// The tools a chat gets, by name.
    /// Every tool with its kind, by kind and then by name.
    /// Every switchable tool with its kind and what it tells the model.
    pub fn tool_kinds(&self) -> Result<Vec<(String, ToolKind, String)>> {
        // Tools do not depend on the thread.
        let tools = self.launcher.tools("", None, 0);
        let root = self.launcher.paths.workspace_root();
        let scope = Arc::new(ToolScope::new(root, root)?);
        let mut descriptions = tools.descriptions(&scope, &self.launcher.config.current());
        Ok(tools
            .kinds()
            .into_iter()
            .map(|(name, kind)| {
                let description = descriptions.remove(&name).unwrap_or_default();
                (name, kind, description)
            })
            .collect())
    }
}
