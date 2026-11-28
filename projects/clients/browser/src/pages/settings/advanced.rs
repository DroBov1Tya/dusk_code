//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::{
    state::state,
    ui::{Row, Switch},
};
use dusk_protocol::{
    client::{SettingsRequest, Switch as Flag},
    config::{
        Settings,
        bounds::{
            MAX_AGENTS_AT_WORK, MAX_ATTEMPTS, MAX_IDLE_SCREEN_MINUTES, MAX_MODEL_TIMEOUT_SECONDS,
            MIN_AGENTS_AT_WORK, MIN_ATTEMPTS, MIN_MODEL_TIMEOUT_SECONDS,
        },
    },
};
use leptos::prelude::*;

use super::{flip, number_row};

#[component]
pub fn Advanced(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let status = state().status;
    view! {
        <h2>"Advanced"</h2>
        <p class="muted">"Limits and timings. The defaults suit most work."</p>
        {move || panel.get().map(|p| {
            let (a, c, d, e, f, g) = (reload.clone(), reload.clone(), reload.clone(), reload.clone(), reload.clone(), reload.clone());
            let idle = status.with_untracked(|s| s.as_ref().map_or(0, |s| s.idle_screen_minutes));
            view! {
                {number_row("Agents at work", "How many subagents run at once", p.max_agents_at_work, (MIN_AGENTS_AT_WORK, MAX_AGENTS_AT_WORK), SettingsRequest::MaxAgentsAtWork, a)}
                {number_row("Model timeout (seconds)", "How long a silent model call waits before it is given up on", p.model_timeout_seconds as usize, (MIN_MODEL_TIMEOUT_SECONDS as usize, MAX_MODEL_TIMEOUT_SECONDS as usize), |n| SettingsRequest::ModelTimeout(n as u32), c)}
                {number_row("Tries per call", "Tries of one model call that wrote nothing, the first included", p.max_attempts as usize, (MIN_ATTEMPTS as usize, MAX_ATTEMPTS as usize), |n| SettingsRequest::MaxAttempts(n as u32), d)}
                {number_row("Idle screen (minutes)", "Before the idle screen of the desktop app", idle as usize, (0, MAX_IDLE_SCREEN_MINUTES as usize), |n| SettingsRequest::IdleScreenMinutes(n as u32), e)}
                <Row name="Logging" hint="Write logs to the logs folder">
                    <Switch on=p.logging change=move |on| flip(Flag::Logging, on, f.clone()) />
                </Row>
                <Row name="Dev channel" hint="Updates from the development channel">
                    <Switch on=p.update_channel == dusk_protocol::release::Channel::Dev
                        change=move |on| flip(Flag::DevChannel, on, g.clone()) />
                </Row>
            }
        })}
    }
}
