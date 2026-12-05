//! Settings > Memory: what is remembered between chats, each project's work history, and
//! whether the agent proposes fixes to the skills it used.

use crate::pages::settings::Setting;
use crate::ui::Switch;
use dusk_protocol::config::SettingRow;
use dusk_protocol::{
    client::{SettingsRequest, Switch as Flag},
    config::{
        Settings,
        bounds::{MAX_MEMORY_CHARS, MIN_MEMORY_CHARS},
    },
};
use leptos::prelude::*;

use crate::pages::settings::{flip, number_row};

#[component]
pub fn Memory(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    // A size means nothing while its feature is off, so its row is off too.
    view! {
        {move || panel.get().map(|p| {
            let (a, b, c, d, e) = (reload.clone(), reload.clone(), reload.clone(), reload.clone(), reload.clone());
            view! {
                <Setting row=SettingRow::Memory>
                    <Switch on=p.memory.enabled change=move |on| flip(Flag::Memory, on, a.clone()) />
                </Setting>
                <fieldset class="plain" disabled=!p.memory.enabled>
                    {number_row(SettingRow::MemorySize, p.memory.max_chars, (MIN_MEMORY_CHARS, MAX_MEMORY_CHARS), SettingsRequest::MemoryChars, b)}
                </fieldset>
                <Setting row=SettingRow::WorkHistory>
                    <Switch on=p.work_history.enabled change=move |on| flip(Flag::WorkHistory, on, c.clone()) />
                </Setting>
                <fieldset class="plain" disabled=!p.work_history.enabled>
                    {number_row(SettingRow::WorkHistorySize, p.work_history.max_chars, (MIN_MEMORY_CHARS, MAX_MEMORY_CHARS), SettingsRequest::WorkHistoryChars, d)}
                </fieldset>
                <Setting row=SettingRow::SkillNudges>
                    <Switch on=p.skill_nudges change=move |on| flip(Flag::SkillNudges, on, e.clone()) />
                </Setting>
            }
        })}
    }
}
