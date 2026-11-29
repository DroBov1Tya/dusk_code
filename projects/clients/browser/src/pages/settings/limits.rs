//! Settings > Limits: how much runs at once, how long a model call may take, and when a
//! turn cut off by a restart goes on.

use crate::ui::{Row, Section, Switch};
use dusk_protocol::{
    client::{SettingsRequest, Switch as Flag},
    config::{
        Settings,
        bounds::{
            MAX_AGENTS_AT_WORK, MAX_ATTEMPTS, MAX_MODEL_TIMEOUT_SECONDS, MAX_RESUME_WITHIN_SECONDS,
            MAX_TEAM_AT_ONCE, MIN_AGENTS_AT_WORK, MIN_ATTEMPTS, MIN_MODEL_TIMEOUT_SECONDS,
            MIN_RESUME_WITHIN_SECONDS, MIN_TEAM_AT_ONCE,
        },
    },
};
use leptos::prelude::*;

use super::{flip, number_row};

#[component]
pub fn Limits(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        {move || panel.get().map(|p| {
            let [agents, teams, team, timeout, tries, wait, resume] =
                std::array::from_fn(|_| reload.clone());
            view! {
                <Section title="Agents">
                    {number_row("Agents at work", "How many subagents run at once, in all chats", p.max_agents_at_work, (MIN_AGENTS_AT_WORK, MAX_AGENTS_AT_WORK), SettingsRequest::MaxAgentsAtWork, agents)}
                    <Row name="Teams" hint="In TEAM mode, a plan runs as a team of agents. Off, it stays a task list">
                        <Switch on=p.teams change=move |on| flip(Flag::Teams, on, teams.clone()) />
                    </Row>
                    {number_row("Team members at once", "Members of one team at work together, never more than the agents above", p.team_at_once as usize, (MIN_TEAM_AT_ONCE as usize, MAX_TEAM_AT_ONCE as usize), |n| SettingsRequest::TeamAtOnce(n as u32), team)}
                </Section>
                <Section title="Model calls">
                    {number_row("Model timeout (seconds)", "How long a silent model call waits before it is given up on", p.model_timeout_seconds as usize, (MIN_MODEL_TIMEOUT_SECONDS as usize, MAX_MODEL_TIMEOUT_SECONDS as usize), |n| SettingsRequest::ModelTimeout(n as u32), timeout)}
                    {number_row("Tries per call", "Tries of one model call that wrote nothing, the first included", p.max_attempts as usize, (MIN_ATTEMPTS as usize, MAX_ATTEMPTS as usize), |n| SettingsRequest::MaxAttempts(n as u32), tries)}
                    <Row name="Wait for the provider" hint="When a provider is busy, out of quota or out of reach, wait and go on by itself instead of failing">
                        <Switch on=p.wait_for_provider change=move |on| flip(Flag::WaitForProvider, on, wait.clone()) />
                    </Row>
                </Section>
                <Section title="Restarts">
                    {number_row("Resume within (minutes)", "A turn cut off by a restart goes on by itself if it was this recent; an older one asks first", p.resume_within_seconds as usize / 60, (MIN_RESUME_WITHIN_SECONDS as usize / 60, MAX_RESUME_WITHIN_SECONDS as usize / 60), |n| SettingsRequest::ResumeWithinSeconds(n as u32 * 60), resume)}
                </Section>
            }
        })}
    }
}
