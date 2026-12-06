//! Settings > Limits: how much runs at once, how long a model call may take, and when a
//! turn cut off by a restart goes on.

use crate::pages::settings::Setting;
use crate::ui::{Section, Switch};
use dusk_protocol::config::SettingRow;
use dusk_protocol::{
    client::{SettingsRequest, Switch as Flag},
    config::{
        Settings,
        bounds::{
            MAX_AGENTS_AT_WORK, MAX_ATTEMPTS, MAX_MODEL_TIMEOUT_SECONDS, MAX_PLAN_TEXT_CHARS,
            MAX_RESUME_WITHIN_SECONDS, MAX_TEAM_AT_ONCE, MIN_AGENTS_AT_WORK, MIN_ATTEMPTS,
            MIN_MODEL_TIMEOUT_SECONDS, MIN_PLAN_TEXT_CHARS, MIN_RESUME_WITHIN_SECONDS,
            MIN_TEAM_AT_ONCE,
        },
    },
};
use leptos::prelude::*;

use crate::pages::settings::{flip, number_row};

#[component]
pub fn Limits(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        {move || panel.get().map(|p| {
            let [agents, teams, team, plan, timeout, tries, wait, resume] =
                std::array::from_fn(|_| reload.clone());
            view! {
                <Section title="Agents">
                    {number_row(SettingRow::AgentsAtOnce, p.max_agents_at_work, (MIN_AGENTS_AT_WORK, MAX_AGENTS_AT_WORK), SettingsRequest::MaxAgentsAtWork, agents)}
                    <Setting row=SettingRow::Teams>
                        <Switch on=p.teams change=move |on| flip(Flag::Teams, on, teams.clone()) />
                    </Setting>
                    {number_row(SettingRow::TeamAtOnce, p.team_at_once as usize, (MIN_TEAM_AT_ONCE as usize, MAX_TEAM_AT_ONCE as usize), |n| SettingsRequest::TeamAtOnce(n as u32), team)}
                    {number_row(SettingRow::PlanText, p.plan_text_chars as usize, (MIN_PLAN_TEXT_CHARS as usize, MAX_PLAN_TEXT_CHARS as usize), |n| SettingsRequest::PlanTextChars(n as u32), plan)}
                </Section>
                <Section title="Model calls">
                    {number_row(SettingRow::ModelTimeout, p.model_timeout_seconds as usize, (MIN_MODEL_TIMEOUT_SECONDS as usize, MAX_MODEL_TIMEOUT_SECONDS as usize), |n| SettingsRequest::ModelTimeout(n as u32), timeout)}
                    {number_row(SettingRow::Attempts, p.max_attempts as usize, (MIN_ATTEMPTS as usize, MAX_ATTEMPTS as usize), |n| SettingsRequest::MaxAttempts(n as u32), tries)}
                    <Setting row=SettingRow::WaitForProvider>
                        <Switch on=p.wait_for_provider change=move |on| flip(Flag::WaitForProvider, on, wait.clone()) />
                    </Setting>
                </Section>
                <Section title="Restarts">
                    {number_row(SettingRow::ResumeWithin, p.resume_within_seconds as usize / 60, (MIN_RESUME_WITHIN_SECONDS as usize / 60, MAX_RESUME_WITHIN_SECONDS as usize / 60), |n| SettingsRequest::ResumeWithinSeconds(n as u32 * 60), resume)}
                </Section>
            }
        })}
    }
}
