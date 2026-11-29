//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::{
    api,
    state::state,
    ui::{Row, Switch, run},
};
use dusk_protocol::{
    client::{SettingsRequest, Switch as Flag},
    config::{
        ContextPolicy, ContextPreset, Settings,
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
    let app = state();
    let _ = app;
    view! {
        <h2>"Memory and context"</h2>
        <p class="muted">"What is remembered between chats, and how much context is kept."</p>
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
                <ContextPicker />
            }
        })}
    }
}

/// The context size: the model's window, a preset, or a number of tokens typed in.
#[component]
pub fn ContextPicker() -> impl IntoView {
    let app = state();
    let current = move || {
        app.status
            .with(|s| s.as_ref().and_then(|s| s.context_policy))
    };
    // The tokens being typed for a manual size; `None` while no manual size is edited.
    let typed = RwSignal::new(None::<String>);
    let save = move |policy: ContextPolicy| {
        run(
            api::number(SettingsRequest::ContextPolicy(policy)),
            move |_| typed.set(None),
        );
    };
    let pick = move |ev| {
        let value = event_target_value(&ev);
        let policy = match value.as_str() {
            "auto" => ContextPolicy::Auto,
            "manual" => {
                let tokens = match current() {
                    Some(ContextPolicy::Manual(tokens)) => tokens,
                    _ => app
                        .status
                        .with_untracked(|s| s.as_ref().map_or(0, |s| s.input_limit)),
                };
                typed.set(Some(tokens.to_string()));
                return;
            }
            other => match ContextPreset::ALL.iter().find(|p| p.name() == other) {
                Some(preset) => ContextPolicy::Fixed(*preset),
                None => return,
            },
        };
        save(policy);
    };
    let save_typed = move || {
        let text = typed.get_untracked().unwrap_or_default();
        match text.trim().parse::<u64>() {
            Ok(tokens) if tokens > 0 => save(ContextPolicy::Manual(tokens)),
            _ => app.fail("type the tokens as a number above zero"),
        }
    };
    let selected = move || match (typed.get(), current()) {
        (Some(_), _) | (_, Some(ContextPolicy::Manual(_))) => "manual".to_owned(),
        (_, Some(ContextPolicy::Fixed(p))) => p.name().to_owned(),
        _ => "auto".to_owned(),
    };
    let manual_label = move || match current() {
        Some(ContextPolicy::Manual(tokens)) => format!("Manual: {tokens} tokens"),
        _ => "Manual".to_owned(),
    };
    view! {
        <Row name="Context size" hint="The largest request to the model">
            {move || typed.get().map(|text| view! {
                <input type="number" min="1" step="1000" aria-label="Context tokens" prop:value=text
                    on:input=move |ev| typed.set(Some(event_target_value(&ev)))
                    on:keydown=move |ev| match ev.key().as_str() {
                        "Enter" => save_typed(),
                        "Escape" => typed.set(None),
                        _ => {}
                    } />
                <button class="ghost" on:click=move |_| save_typed()>"Save"</button>
            })}
            <select aria-label="Context size" prop:value=selected on:change=pick>
                <option value="auto" selected=move || selected() == "auto">"Auto (the model's window)"</option>
                {ContextPreset::ALL.map(|p| view! { <option value=p.name() selected=move || selected() == p.name()>{p.name()}</option> })}
                <option value="manual" selected=move || selected() == "manual">{manual_label}</option>
            </select>
            {move || (typed.get().is_none() && matches!(current(), Some(ContextPolicy::Manual(_)))).then(|| view! {
                <button class="ghost" title="Change the number of tokens" on:click=move |_| {
                    if let Some(ContextPolicy::Manual(tokens)) = current() {
                        typed.set(Some(tokens.to_string()));
                    }
                }>"Edit"</button>
            })}
        </Row>
    }
}
