//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::{
    api,
    state::state,
    ui::{Section, Switch, run},
};
use dusk_protocol::{
    client::{Saver, SettingsRequest, Switch as Flag},
    config::{
        Settings,
        bounds::{MAX_DROP_KEEP_TURNS, MIN_DROP_KEEP_TURNS},
    },
    thread::{MAX_AUTO_COMPACT_PERCENT, MIN_AUTO_COMPACT_PERCENT},
};

use crate::pages::settings::Setting;
use crate::pages::settings::{flip, number_row};
use dusk_protocol::config::SettingRow;
use leptos::prelude::*;

#[component]
pub fn ChatPage(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    // The mode is part of the status, which the core sends again when it changes.
    let status = state().status;
    let mode = move || status.with(|s| s.as_ref().map(|s| s.mode.clone()).unwrap_or_default());
    view! {
        {move || panel.get().map(|p| {
            let (reload, compacted, saved) = (reload.clone(), reload.clone(), reload.clone());
            let economy = p.clone();
            view! {
                <Section title="Mode">
                    <select prop:value=mode on:change=move |ev| {
                        let (name, reload) = (event_target_value(&ev), reload.clone());
                        run(api::set(SettingsRequest::Mode(name)), move |()| reload());
                    }>
                        {p.modes.clone().into_iter().map(|m| view! {
                            <option value=m.name.clone() selected=mode() == m.name title=m.summary.clone()>{m.name.clone()}</option>
                        }).collect_view()}
                    </select>
                </Section>
                <AutoCompaction on=p.auto_compact percent=p.auto_compact_percent reload=compacted />
                <Economy p=economy reload=saved />
            }
        })}
    }
}

/// The switch of auto-compaction and the share of the context it starts at. The slider
/// is off with the switch, and a warning says what that costs.
#[component]
fn AutoCompaction(
    on: bool,
    percent: u64,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let shown = RwSignal::new(percent);
    let flipped = reload.clone();
    view! {
        <div class="compaction">
            <Setting row=SettingRow::AutoCompact>
                <Switch on change=move |on| flip(Flag::AutoCompact, on, flipped.clone()) />
            </Setting>
            <Setting row=SettingRow::CompactAt>
                <input type="range" min=MIN_AUTO_COMPACT_PERCENT.to_string()
                    max=MAX_AUTO_COMPACT_PERCENT.to_string() step="1" disabled=!on
                    aria-label="Compact at"
                    prop:value=move || shown.get().to_string()
                    on:input=move |ev| if let Ok(n) = event_target_value(&ev).parse() { shown.set(n) }
                    on:change=move |_| {
                        let reload = reload.clone();
                        let request = SettingsRequest::AutoCompactPercent(shown.get_untracked());
                        run(api::number(request), move |_| reload());
                    } />
                <span class="range-value" class:muted=!on>{move || format!("{}%", shown.get())}</span>
            </Setting>
            {(!on).then(|| view! { <p class="row-warning">"Chats will stop when the context fills up."</p> })}
        </div>
    }
}

/// The switches that keep what a chat sends the model small, each with what it costs.
#[component]
fn Economy(p: Settings, reload: impl Fn() + Clone + Send + Sync + 'static) -> impl IntoView {
    let flipped = reload.clone();
    let saver = move |row: SettingRow, on: bool, saver: Saver| {
        let reload = flipped.clone();
        view! {
            <Setting row>
                <Switch on change=move |on| flip(Flag::Saver(saver), on, reload.clone()) />
            </Setting>
        }
    };
    let kept = number_row(
        SettingRow::DropKeepTurns,
        p.drop_keep_turns as usize,
        (MIN_DROP_KEEP_TURNS as usize, MAX_DROP_KEEP_TURNS as usize),
        |n| SettingsRequest::DropKeepTurns(n as u32),
        reload.clone(),
    );
    view! {
        <Section title="Economy">
            {saver(SettingRow::DropOldOutputs, p.drop_old_outputs, Saver::DropOldOutputs)}
            {kept}
            {saver(SettingRow::StubResults, p.stub_results, Saver::StubResults)}
            {saver(SettingRow::ShapeOutput, p.shape_output, Saver::ShapeOutput)}
            {saver(SettingRow::CompactEarly, p.compact_early, Saver::CompactEarly)}
            {saver(SettingRow::StablePrefix, p.stable_prefix, Saver::StablePrefix)}
        </Section>
    }
}
