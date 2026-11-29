//! Settings > Advanced: logs, traces and what a chat records, in titled groups.

use crate::{
    api,
    state::state,
    ui::{Row, Section, Switch, run},
};
use dusk_protocol::{
    client::{SettingsRequest, Switch as Flag},
    config::Settings,
};
use leptos::prelude::*;

use super::flip;

#[component]
pub fn Advanced(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let app = state();
    view! {
        {move || panel.get().map(|p| {
            let (logs, reasoning, changes, saved) = (reload.clone(), reload.clone(), reload.clone(), reload.clone());
            let endpoint = RwSignal::new(p.traces_endpoint.clone().unwrap_or_default());
            let hint = match &p.traces_endpoint {
                Some(_) => "Where traces go; used from the next start. Empty sends none",
                None => "An OpenTelemetry collector to send traces to; none now",
            };
            view! {
                <Section title="Logging">
                    <Row name="Log files" hint="Written on the machine the core runs on. Off, no traces are sent either">
                        <Switch on=p.logging change=move |on| flip(Flag::Logging, on, logs.clone()) />
                    </Row>
                </Section>
                <Section title="Telemetry">
                    <Row name="Traces" hint=hint>
                        <input type="url" placeholder="https://collector.example.com"
                            prop:value=move || endpoint.get() on:input=move |ev| endpoint.set(event_target_value(&ev)) />
                        <button class="ghost" on:click=move |_| {
                            let typed = endpoint.get_untracked().trim().to_owned();
                            let request = SettingsRequest::TracesEndpoint((!typed.is_empty()).then_some(typed));
                            let saved = saved.clone();
                            run(api::set(request), move |()| {
                                app.tell("Saved; traces follow it from the next start");
                                saved();
                            });
                        }>"Save"</button>
                    </Row>
                </Section>
                <Section title="Thread record">
                    <Row name="Keep reasoning" hint="Chats keep the model's reasoning and tool calls. Off, only its answers">
                        <Switch on=p.record_reasoning change=move |on| flip(Flag::RecordReasoning, on, reasoning.clone()) />
                    </Row>
                    <Row name="Record file changes" hint="Files a command changes are noted with their diffs, for the changes list">
                        <Switch on=p.record_changes change=move |on| flip(Flag::RecordChanges, on, changes.clone()) />
                    </Row>
                </Section>
            }
        })}
    }
}
