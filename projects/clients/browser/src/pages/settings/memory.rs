//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::ui::{Row, Switch};
use dusk_protocol::{
    client::{SettingsRequest, Switch as Flag},
    config::{
        Settings,
        bounds::{MAX_MEMORY_CHARS, MIN_MEMORY_CHARS},
    },
};
use leptos::prelude::*;

use super::{flip, number_row};

#[component]
pub fn Memory(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        {move || panel.get().map(|p| {
            let (a, b, c, d) = (reload.clone(), reload.clone(), reload.clone(), reload.clone());
            view! {
                <Row name="Memory" hint="Notes the agents keep about you and your work">
                    <Switch on=p.memory.enabled change=move |on| flip(Flag::Memory, on, a.clone()) />
                </Row>
                {number_row("Memory size", "Characters of memory in each request", p.memory.max_chars, (MIN_MEMORY_CHARS, MAX_MEMORY_CHARS), SettingsRequest::MemoryChars, b)}
                <Row name="Work history" hint="A short record of recent work in new chats">
                    <Switch on=p.work_history.enabled change=move |on| flip(Flag::WorkHistory, on, c.clone()) />
                </Row>
                {number_row("Work history size", "Characters of history", p.work_history.max_chars, (MIN_MEMORY_CHARS, MAX_MEMORY_CHARS), SettingsRequest::WorkHistoryChars, d)}
            }
        })}
    }
}
