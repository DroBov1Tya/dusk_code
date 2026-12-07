//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::pages::settings::{Setting, flip};
use crate::{
    api,
    state::state,
    ui::{Row, Switch, confirm, run},
};
use dusk_protocol::client::{SettingsRequest, Switch as Flag};
use dusk_protocol::config::SettingRow;
use leptos::prelude::*;

/// Keys and tokens: whether each is set, never its value; and whether the keys found in
/// a chat are drawn hidden.
#[component]
pub fn Secrets() -> impl IntoView {
    let info = RwSignal::new(None::<dusk_protocol::config::SecretsInfo>);
    let load = move || run(api::secrets(), move |s| info.set(Some(s)));
    load();
    // The switch is part of the status, which the core sends again when it changes.
    let status = state().status;
    view! {
        {move || status.get().map(|s| view! {
            <Setting row=SettingRow::HideKeys>
                <Switch on=s.hide_keys change=move |on| flip(Flag::HideKeys, on, || ()) />
            </Setting>
        })}
        <p class="muted">"Values are never shown."</p>
        {move || info.get().map(|info| view! {
            {info.problem.clone().map(|p| view! { <p class="bad">{p}</p> })}
            {info.entries.clone().into_iter().map(|entry| {
                let value = RwSignal::new(String::new());
                let (set_name, delete_name) = (entry.name.clone(), entry.name.clone());
                let label = entry.label.clone();
                view! {
                    <Row name=entry.label.clone() hint=if entry.set { "set" } else { "not set" }>
                        {entry.editable.then(|| view! {
                            <input type="password" autocomplete="off" placeholder="new value"
                                prop:value=move || value.get() on:input=move |ev| value.set(event_target_value(&ev)) />
                            <button class="ghost" data-ui="settings.save_secret" on:click=move |_| {
                                let (name, v) = (set_name.clone(), value.get_untracked());
                                run(api::set_secret(name, v), move |()| { value.set(String::new()); load(); });
                            }>"Save"</button>
                            <button class="ghost danger" data-ui="settings.delete_secret" on:click=move |_| {
                                if !confirm(&format!("Delete {label}? It cannot be brought back.")) {
                                    return;
                                }
                                let name = delete_name.clone();
                                run(api::set(SettingsRequest::DeleteSecret { name }), move |()| load());
                            }>"Delete"</button>
                        })}
                    </Row>
                }
            }).collect_view()}
        })}
    }
}
