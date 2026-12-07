//! `/settings`: everything a client offers to switch, read fresh. The agents folder is
//! read again first, so an agent added a moment ago is in the tree.

use anyhow::Result;

use crate::runtime::Runtime;

pub use dusk_protocol::config::{Settings, ToolInfo};

pub async fn run(runtime: &Runtime) -> Result<Settings> {
    runtime.read_agents().await?;
    let config = runtime.config().current();
    let tools = runtime
        .tool_kinds()?
        .into_iter()
        .map(|(name, kind, description)| ToolInfo {
            enabled: config.mode_tool_enabled(config.mode(), &name, kind),
            name,
            kind,
            description,
        })
        .collect();
    Ok(Settings {
        max_agents_at_work: config.limits().max_agents_at_work,
        model_timeout_seconds: config.limits().model_timeout_seconds,
        max_attempts: config.limits().max_attempts,
        auto_compact: config.limits().auto_compact,
        auto_compact_percent: config.limits().auto_compact_percent,
        idle_screen_minutes: config.appearance().idle_screen_minutes,
        mode: config.mode().to_owned(),
        modes: runtime.mode_infos(),
        memory: config.memory(),
        work_history: config.work_history(),
        update_channel: config.update_channel(),
        approvals: config.approvals(),
        version_control: config.version_control().clone(),
        arbiter: config.arbiter().clone(),
        // Only shown; a missing resource must not take the whole settings page with it.
        arbiter_default_prompt: crate::runtime::arbiter::default_prompt().unwrap_or_default(),
        notifications: config.notifications(),
        sound_notifications: config.sound_notifications(),
        sandbox: config.command_wrapper().is_some(),
        logging: config.logging().enabled,
        traces_endpoint: config
            .logging()
            .traces
            .as_ref()
            .map(|traces| traces.endpoint.clone()),
        record_reasoning: config.thread().record.records_reasoning(),
        record_changes: config.limits().record_changes,
        skill_nudges: config.limits().skill_nudges,
        team_at_once: config.limits().team_at_once as u32,
        plan_text_chars: config.limits().plan_text_chars as u32,
        teams: config.limits().plan_graph,
        resume_within_seconds: config.limits().resume_within_seconds,
        wait_for_provider: config.limits().wait_for_provider,
        drop_old_outputs: config.limits().drop_old_outputs,
        drop_keep_turns: config.limits().drop_keep_turns,
        stub_results: config.limits().stub_results,
        shape_output: config.limits().shape_output,
        compact_early: config.limits().compact_early,
        stable_prefix: config.limits().stable_prefix,
        changed: config.changed_keys(),
        tools,
        skills: runtime.skills(),
        agents: runtime.agent_tree(),
        mcp: runtime.mcp_servers(),
    })
}
