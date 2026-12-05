//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::pages::settings::Setting;
use crate::{state::state, ui::Switch};
use dusk_protocol::config::SettingRow;
use dusk_protocol::{client::Switch as Flag, config::Settings};
use leptos::prelude::*;

use crate::pages::settings::flip;

#[component]
pub fn Notifications(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    // The switches are part of the status, which the core sends again when they change.
    let status = state().status;
    let _ = panel;
    view! {
        <p class="muted">"These apply to the desktop app and the terminal too."</p>
        {move || status.get().map(|s| {
            let (a, b) = (reload.clone(), reload.clone());
            view! {
                <Setting row=SettingRow::Notifications>
                    <Switch on=s.notifications change=move |on| flip(Flag::Notifications, on, a.clone()) />
                </Setting>
                <Setting row=SettingRow::Sound>
                    <Switch on=s.sound_notifications change=move |on| flip(Flag::SoundNotifications, on, b.clone()) />
                </Setting>
            }
        })}
    }
}
