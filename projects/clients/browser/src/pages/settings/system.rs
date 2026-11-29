//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::{
    api,
    state::state,
    ui::{Row, Switch, run, size},
};
use dusk_protocol::{
    client::{Answer, Command, Switch as Flag},
    config::Settings,
    release::Channel,
};
use leptos::prelude::*;

use super::flip;

#[component]
pub fn Updates(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let app = state();
    let info = RwSignal::new(None::<dusk_protocol::release::UpdateInfo>);
    let check = move || {
        run(api::command(Command::Update { channel: None }), move |a| {
            if let Answer::Update(u) = a {
                info.set(Some(u));
            }
        })
    };
    check();
    let progress = move || app.status.with(|s| s.as_ref().and_then(|s| s.install));
    view! {
        {move || info.get().map(|u| {
            let tag = u.latest.clone();
            view! {
                <Row name="Running" hint=u.current.clone()><span></span></Row>
                <Row name="Newest" hint=format!("{}{}", u.latest, if u.prerelease { " (pre-release)" } else { "" })>
                    {(u.newer && u.ready).then(|| view! {
                        <button class="primary" on:click=move |_| {
                            let tag = tag.clone();
                            run(api::install_update(tag), move |path| app.fail(format!("Installed: {path}")));
                        }>"Install"</button>
                    })}
                </Row>
            }
        })}
        {move || progress().map(|p| view! {
            <p>{format!("{:?}: {} of {}", p.stage, size(p.downloaded), p.total.map(size).unwrap_or_else(|| "?".into()))}</p>
        })}
        <button class="ghost" on:click=move |_| check()>"Check again"</button>
        {move || panel.get().map(|p| {
            let reload = reload.clone();
            view! {
                <Row name="Dev channel" hint="Updates from the development channel">
                    <Switch on=p.update_channel == Channel::Dev
                        change=move |on| flip(Flag::DevChannel, on, reload.clone()) />
                </Row>
            }
        })}
    }
}

#[component]
pub fn Usage() -> impl IntoView {
    let report = RwSignal::new(None);
    run(api::system_report(), move |r| report.set(Some(r)));
    view! {
        {move || report.get().map(|r: dusk_protocol::system::SystemReport| view! {
            {r.total().map(|p| view! {
                <Row name="Memory" hint=""><span>{size(p.resident_bytes)}</span></Row>
                <Row name="CPU" hint=""><span>{format!("{:.1}%", p.cpu_percent)}</span></Row>
            })}
            <Row name="Database" hint=""><span>{size(r.database_bytes + r.wal_bytes)}</span></Row>
            <Row name="Artifacts" hint=""><span>{size(r.artifacts_bytes)}</span></Row>
            <Row name="Logs" hint=""><span>{size(r.logs_bytes)}</span></Row>
            <Row name="Chats" hint=""><span>{format!("{} threads, {} messages", r.threads, r.messages)}</span></Row>
        })}
    }
}
