//! Settings > Limits: how many agents run at once and how long a model call may take.

use dusk_protocol::{
    client::SettingsRequest,
    config::{
        Settings,
        bounds::{
            MAX_AGENTS_AT_WORK, MAX_ATTEMPTS, MAX_MODEL_TIMEOUT_SECONDS, MIN_AGENTS_AT_WORK,
            MIN_ATTEMPTS, MIN_MODEL_TIMEOUT_SECONDS,
        },
    },
};
use leptos::prelude::*;

use super::number_row;

#[component]
pub fn Limits(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        {move || panel.get().map(|p| {
            let (a, b, c) = (reload.clone(), reload.clone(), reload.clone());
            view! {
                {number_row("Agents at work", "How many subagents run at once", p.max_agents_at_work, (MIN_AGENTS_AT_WORK, MAX_AGENTS_AT_WORK), SettingsRequest::MaxAgentsAtWork, a)}
                {number_row("Model timeout (seconds)", "How long a silent model call waits before it is given up on", p.model_timeout_seconds as usize, (MIN_MODEL_TIMEOUT_SECONDS as usize, MAX_MODEL_TIMEOUT_SECONDS as usize), |n| SettingsRequest::ModelTimeout(n as u32), b)}
                {number_row("Tries per call", "Tries of one model call that wrote nothing, the first included", p.max_attempts as usize, (MIN_ATTEMPTS as usize, MAX_ATTEMPTS as usize), |n| SettingsRequest::MaxAttempts(n as u32), c)}
            }
        })}
    }
}
