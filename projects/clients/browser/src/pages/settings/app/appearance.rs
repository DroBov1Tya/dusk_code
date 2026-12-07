//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::{
    api,
    state::state,
    ui::{Icon, IconName, Section, Switch, run},
};
use dusk_protocol::config::{SettingRow, TimeFormat};
use dusk_protocol::{
    client::SettingsRequest, config::bounds::MAX_IDLE_SCREEN_MINUTES, theme::THEMES,
};
use leptos::prelude::*;

use crate::pages::settings::{Setting, marks::Marks, number_row};

#[component]
pub fn Appearance() -> impl IntoView {
    let app = state();
    // The status carries the minutes and is sent again when they change; a memo, so a
    // push about something else does not drop a number being typed.
    let idle = Memo::new(move |_| {
        app.status
            .with(|s| s.as_ref().map(|s| s.idle_screen_minutes))
    });
    let diffs = Memo::new(move |_| app.status.with(|s| s.as_ref().map(|s| s.edit_diffs)));
    let answer_time = Memo::new(move |_| app.status.with(|s| s.as_ref().map(|s| s.answer_time)));
    let message_time = Memo::new(move |_| app.status.with(|s| s.as_ref().map(|s| s.message_time)));
    let link_previews =
        Memo::new(move |_| app.status.with(|s| s.as_ref().map(|s| s.link_previews)));
    let glow = Memo::new(move |_| app.status.with(|s| s.as_ref().map(|s| s.composer_glow)));
    let time_format = Memo::new(move |_| app.status.with(|s| s.as_ref().map(|s| s.time_format)));
    let marks = use_context::<Marks>();
    view! {
        <p class="muted">"Every client wears the theme chosen here."</p>
        <Section title="Theme">
            <div class="themes" role="list">
                {THEMES.iter().map(|theme| {
                    let id = theme.id;
                    let worn = move || app.theme.get() == id;
                    view! {
                        <button class="theme-row" role="listitem" class:active=worn
                            aria-pressed=move || if worn() { "true" } else { "false" }
                            on:click=move |_| {
                                // Worn at once; the status brings it back from the core.
                                app.theme.set(id.to_owned());
                                run(api::config("appearance.theme", id), |_| ());
                            }>
                            <span class="swatches" aria-hidden="true">
                                {theme.swatches().into_iter().map(|color| view! {
                                    <span style:background-color=color></span>
                                }).collect_view()}
                            </span>
                            <span class="grow">{theme.name}</span>
                            <Show when=worn><Icon name=IconName::Check /></Show>
                        </button>
                    }
                }).collect_view()}
            </div>
        </Section>
        {move || idle.get().map(|idle| {
            number_row(SettingRow::IdleMinutes, idle as usize, (0, MAX_IDLE_SCREEN_MINUTES as usize), |n| SettingsRequest::IdleScreenMinutes(n as u32), || ())
        })}
        // In the core's config, so the desktop client follows the same switch.
        {move || diffs.get().map(|on| view! {
            <Setting row=SettingRow::EditDiffs>
                <Switch on change=move |on: bool| {
                    let value = if on { "true" } else { "false" };
                    run(api::config("appearance.edit_diffs", value), move |_| {
                        if let Some(marks) = marks {
                            marks.reload.run(());
                        }
                    });
                } />
            </Setting>
        })}
        {move || answer_time.get().map(|on| view! {
            <Setting row=SettingRow::AnswerTime>
                <Switch on change=move |on: bool| {
                    let value = if on { "true" } else { "false" };
                    run(api::config("appearance.answer_time", value), move |_| {
                        if let Some(marks) = marks {
                            marks.reload.run(());
                        }
                    });
                } />
            </Setting>
        })}
        {move || message_time.get().map(|on| view! {
            <Setting row=SettingRow::MessageTime>
                <Switch on change=move |on: bool| {
                    let value = if on { "true" } else { "false" };
                    run(api::config("appearance.message_time", value), move |_| {
                        if let Some(marks) = marks {
                            marks.reload.run(());
                        }
                    });
                } />
            </Setting>
        })}
        {move || link_previews.get().map(|on| view! {
            <Setting row=SettingRow::LinkPreviews>
                <Switch on change=move |on: bool| {
                    let value = if on { "true" } else { "false" };
                    run(api::config("appearance.link_previews", value), move |_| {
                        if let Some(marks) = marks {
                            marks.reload.run(());
                        }
                    });
                } />
            </Setting>
        })}
        {move || time_format.get().map(|current| view! {
            <Setting row=SettingRow::TimeFormat>
                <select aria-label="Time format" on:change=move |ev| {
                    let chosen = event_target_value(&ev);
                    if let Some(format) = TimeFormat::ALL.into_iter().find(|f| f.name() == chosen) {
                        run(api::config("appearance.time_format", format.name()), move |_| {
                            if let Some(marks) = marks {
                                marks.reload.run(());
                            }
                        });
                    }
                }>
                    {TimeFormat::ALL.into_iter().map(|format| view! {
                        <option value=format.name() selected=format == current>{format.label()}</option>
                    }).collect_view()}
                </select>
            </Setting>
        })}
        {move || glow.get().map(|on| view! {
            <Setting row=SettingRow::ComposerGlow>
                <Switch on change=move |on: bool| {
                    let value = if on { "true" } else { "false" };
                    run(api::config("appearance.composer_glow", value), |_| ());
                } />
            </Setting>
        })}
    }
}
