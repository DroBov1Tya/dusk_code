//! Settings > Advanced: log files, where traces and the thread record are set, in
//! titled groups.

use crate::ui::{Row, Section, Switch};
use dusk_protocol::{client::Switch as Flag, config::Settings};
use leptos::prelude::*;

use super::flip;

#[component]
pub fn Advanced(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        {move || panel.get().map(|p| {
            let reload = reload.clone();
            view! {
                <Section title="Logging">
                    <Row name="Log files" hint="Written on the machine the core runs on. Off, no traces are sent either">
                        <Switch on=p.logging change=move |on| flip(Flag::Logging, on, reload.clone()) />
                    </Row>
                </Section>
            }
        })}
        <Section title="Telemetry">
            <Row name="Traces" hint="Sent to an OpenTelemetry collector only when logging.traces in config.yml names one"><span></span></Row>
        </Section>
        <Section title="Thread record">
            <Row name="What a chat keeps" hint="thread.record in config.yml: full keeps reasoning and tool calls, answer keeps the answer only"><span></span></Row>
        </Section>
    }
}
