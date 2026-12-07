//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::pages::settings::Setting;
use crate::{
    api,
    state::state,
    ui::{Row, Switch, run, size},
};
use dusk_protocol::config::SettingRow;
use dusk_protocol::{
    client::{Answer, Command, SettingsRequest, Switch as Flag},
    config::Settings,
    release::Channel,
};
use leptos::prelude::*;

use crate::pages::settings::flip;

#[component]
pub fn Updates(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let app = state();
    let info = RwSignal::new(None::<dusk_protocol::release::UpdateInfo>);
    // When the answer came, and a clock that moves the "checked" line on each minute.
    let checked = RwSignal::new(None::<f64>);
    let now = RwSignal::new(js_sys::Date::now());
    let check = move || {
        run(api::command(Command::Update { channel: None }), move |a| {
            if let Answer::Update(u) = a {
                info.set(Some(u));
                checked.set(Some(js_sys::Date::now()));
                now.set(js_sys::Date::now());
            }
        })
    };
    check();
    if let Ok(handle) = set_interval_with_handle(
        move || now.set(js_sys::Date::now()),
        std::time::Duration::from_secs(30),
    ) {
        on_cleanup(move || handle.clear());
    }
    let ago = move || {
        let at = checked.get()?;
        let minutes = ((now.get() - at) / 60_000.0).max(0.0) as u64;
        Some(match minutes {
            0 => "Checked just now".to_owned(),
            1 => "Checked 1 minute ago".to_owned(),
            n => format!("Checked {n} minutes ago"),
        })
    };
    let progress = move || app.status.with(|s| s.as_ref().and_then(|s| s.install));
    view! {
        {move || info.get().map(|u| {
            let tag = u.latest.clone();
            view! {
                <Row name="Running" hint=u.current.clone()><span></span></Row>
                <Row name="Newest" hint=format!("{}{}{}", u.latest, if u.prerelease { " (pre-release)" } else { "" }, if u.newer { "" } else { ": nothing newer on this channel" })>
                    {u.to_install().then(|| view! {
                        <button class="primary" data-ui="settings.install_update" on:click=move |_| {
                            let tag = tag.clone();
                            run(api::install_update(tag), move |said| app.tell(format!("Installed: {said}")));
                        }>"Install"</button>
                    })}
                </Row>
            }
        })}
        {move || progress().map(|p| view! {
            <p>{format!("{:?}: {} of {}", p.stage, size(p.downloaded), p.total.map(size).unwrap_or_else(|| "?".into()))}</p>
        })}
        {move || view! {
            <Row name="Last check" hint=ago().unwrap_or_else(|| "Asking GitHub...".to_owned())>
                <button class="ghost" data-ui="settings.check_updates" on:click=move |_| check()>"Check again"</button>
            </Row>
        }}
        {move || panel.get().map(|p| {
            let reload = reload.clone();
            view! {
                <Setting row=SettingRow::DevBuilds>
                    <Switch on=p.update_channel == Channel::Dev
                        change=move |on| flip(Flag::DevChannel, on, reload.clone()) />
                </Setting>
            }
        })}
    }
}

#[component]
pub fn Usage() -> impl IntoView {
    let app = state();
    let report = RwSignal::new(None);
    let measure = move || run(api::system_report(), move |r| report.set(Some(r)));
    measure();
    let clear = move || {
        run(api::number(SettingsRequest::ClearLogs), move |freed| {
            app.tell(format!("Cleared {} of logs", size(freed)));
            measure();
        })
    };
    view! {
        {move || report.get().map(|r: dusk_protocol::system::SystemReport| view! {
            {r.total().map(|p| view! {
                <Row name="Memory" hint=""><span>{size(p.resident_bytes)}</span></Row>
                <Row name="CPU" hint=""><span>{format!("{:.1}%", p.cpu_percent)}</span></Row>
            })}
            <Row name="Database" hint=""><span>{size(r.database_bytes + r.wal_bytes)}</span></Row>
            <Row name="Artifacts" hint=""><span>{size(r.artifacts_bytes)}</span></Row>
            <Row name="Logs" hint="Written on the machine the core runs on; chats and pictures stay when they are cleared">
                <span>{size(r.logs_bytes)}</span>
                <button class="ghost" disabled=r.logs_bytes == 0 data-ui="settings.clear_logs" on:click=move |_| clear()>"Clear logs"</button>
            </Row>
            <Row name="Chats" hint=""><span>{format!("{} threads, {} messages", r.threads, r.messages)}</span></Row>
        })}
    }
}
