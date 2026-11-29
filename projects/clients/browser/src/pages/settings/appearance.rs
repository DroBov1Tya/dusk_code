//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::{
    state::state,
    ui::{Icon, IconName, Section, theme::THEMES},
};
use dusk_protocol::{client::SettingsRequest, config::bounds::MAX_IDLE_SCREEN_MINUTES};
use leptos::prelude::*;

use super::number_row;

#[component]
pub fn Appearance() -> impl IntoView {
    let app = state();
    // The status carries the minutes and is sent again when they change; a memo, so a
    // push about something else does not drop a number being typed.
    let idle = Memo::new(move |_| {
        app.status
            .with(|s| s.as_ref().map(|s| s.idle_screen_minutes))
    });
    view! {
        <p class="muted">"The theme is kept in this browser."</p>
        <Section title="Theme">
            <div class="themes">
                {THEMES.iter().map(|name| view! {
                    <button class="theme-card" class:active=move || app.theme.get() == *name
                        aria-pressed=move || if app.theme.get() == *name { "true" } else { "false" }
                        on:click=move |_| app.theme.set((*name).to_owned())>
                        {*name}
                        <Show when=move || app.theme.get() == *name><Icon name=IconName::Check /></Show>
                    </button>
                }).collect_view()}
            </div>
        </Section>
        {move || idle.get().map(|idle| {
            number_row("Idle screen (minutes)", "Before the mist of the desktop app and the idle screen of the terminal; 0 is off", idle as usize, (0, MAX_IDLE_SCREEN_MINUTES as usize), |n| SettingsRequest::IdleScreenMinutes(n as u32), || ())
        })}
    }
}
