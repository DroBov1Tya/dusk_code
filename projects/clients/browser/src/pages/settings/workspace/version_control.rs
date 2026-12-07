//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::pages::settings::Setting;
use crate::{api, ui::run};
use dusk_protocol::config::SettingRow;
use dusk_protocol::{client::SettingsRequest, config::Settings};
use leptos::prelude::*;

#[component]
pub fn VersionControl(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        {move || panel.get().map(|p| {
            let reload = reload.clone();
            let prefix = RwSignal::new(p.version_control.branch_prefix.clone());
            view! {
                <Setting row=SettingRow::BranchPrefix>
                    <input prop:value=move || prefix.get() on:input=move |ev| prefix.set(event_target_value(&ev)) />
                    <button class="ghost" data-ui="settings.save_branch_prefix" on:click=move |_| {
                        let (value, reload) = (prefix.get_untracked(), reload.clone());
                        run(api::set(SettingsRequest::BranchPrefix(value)), move |()| reload());
                    }>"Save"</button>
                </Setting>
            }
        })}
    }
}
