//! Settings > Advanced: logs and what a chat records, in titled groups.

use crate::pages::settings::Setting;
use crate::ui::{Section, Switch};
use dusk_protocol::config::SettingRow;
use dusk_protocol::{client::Switch as Flag, config::Settings};
use leptos::prelude::*;

use crate::pages::settings::flip;

#[component]
pub fn Advanced(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        {move || panel.get().map(|p| {
            let (logs, reasoning, changes) = (reload.clone(), reload.clone(), reload.clone());
            view! {
                <Section title="Logging">
                    <Setting row=SettingRow::LogFiles>
                        <Switch on=p.logging change=move |on| flip(Flag::Logging, on, logs.clone()) />
                    </Setting>
                </Section>
                <Section title="Thread record">
                    <Setting row=SettingRow::KeepReasoning>
                        <Switch on=p.record_reasoning change=move |on| flip(Flag::RecordReasoning, on, reasoning.clone()) />
                    </Setting>
                    <Setting row=SettingRow::RecordChanges>
                        <Switch on=p.record_changes change=move |on| flip(Flag::RecordChanges, on, changes.clone()) />
                    </Setting>
                </Section>
            }
        })}
    }
}
