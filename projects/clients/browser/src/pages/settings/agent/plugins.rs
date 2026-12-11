//! Settings, Plugins: one tab for each plugin whose manifest describes settings, with a
//! row for each of them. Its actions are left out: a browser may not run a plugin's
//! programs, so they are named as the desktop app's.

use crate::{
    api,
    state::state,
    ui::{Row, Switch, run},
};
use dusk_protocol::{
    client::SettingsRequest,
    config::{FieldKind, PluginField, PluginInfo},
    plugin::Client,
};
use leptos::prelude::*;

/// Whether a field is edited here: every kind but an action.
fn editable(field: &PluginField) -> bool {
    field.kind != FieldKind::Action
}

/// The plugins with a setting to edit here.
fn with_settings(plugins: &[PluginInfo]) -> Vec<PluginInfo> {
    plugins
        .iter()
        .filter(|plugin| plugin.supports(Client::Web) && plugin.fields.iter().any(editable))
        .cloned()
        .collect()
}

/// Whether the Plugins page has anything to show, so whether the menu lists it.
pub fn any() -> bool {
    state().status.with(|status| {
        status
            .as_ref()
            .is_some_and(|status| !with_settings(&status.plugins).is_empty())
    })
}

#[component]
pub fn PluginsPage() -> impl IntoView {
    let status = state().status;
    // Drawn again only when a plugin's settings change, not on every status: a field
    // being typed in keeps its text.
    let plugins = Memo::new(move |_| {
        status.with(|status| {
            status
                .as_ref()
                .map(|status| with_settings(&status.plugins))
                .unwrap_or_default()
        })
    });
    let chosen = RwSignal::new(None::<String>);
    let shown = Memo::new(move |_| {
        plugins.with(|plugins| {
            let wanted = chosen.get();
            plugins
                .iter()
                .find(|plugin| Some(&plugin.name) == wanted.as_ref())
                .or(plugins.first())
                .cloned()
        })
    });
    view! {
        <Show when=move || plugins.with(|p| !p.is_empty())
            fallback=|| view! { <p class="muted">"No plugin has settings to change."</p> }>
            <div class="tabs">
                {move || plugins.get().into_iter().map(|plugin| {
                    let name = plugin.name.clone();
                    let label = plugin.label().to_owned();
                    let picked = name.clone();
                    view! {
                        <button class="tab" class:active=move || shown.with(|p| p.as_ref().is_some_and(|p| p.name == name))
                            data-ui="settings.plugin_tab" on:click=move |_| chosen.set(Some(picked.clone()))>
                            {label}
                        </button>
                    }
                }).collect_view()}
            </div>
            {move || shown.get().map(|plugin| view! { <PluginForm plugin /> })}
        </Show>
    }
}

/// The plugin's name and description over a row for each of its settings.
#[component]
fn PluginForm(plugin: PluginInfo) -> impl IntoView {
    let actions: Vec<String> = plugin
        .fields
        .iter()
        .filter(|field| !editable(field))
        .map(|field| field.title.clone())
        .collect();
    let rows = plugin
        .fields
        .iter()
        .filter(|field| editable(field))
        .map(|field| field_row(plugin.name.clone(), field.clone()))
        .collect_view();
    view! {
        <section class="section">
            <h3>{plugin.label().to_owned()}</h3>
            <p class="muted">{plugin.description.clone()}</p>
            {rows}
            {(!actions.is_empty()).then(|| view! {
                <p class="muted">{format!("Run in the desktop app: {}", actions.join(", "))}</p>
            })}
        </section>
    }
}

/// One setting: its control saves what it holds once it fits the field's kind.
fn field_row(plugin: String, field: PluginField) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    let name = match field.required {
        true => format!("{} (required)", field.title),
        false => field.title.clone(),
    };
    let hint = field.description.clone().unwrap_or_default();
    let current = field.value.clone().unwrap_or_default();
    let key = field.key.clone();
    let kind = field.kind.clone();
    // An empty box clears the setting back to the plugin's default.
    let save = move |value: String| {
        let value = (!value.is_empty()).then_some(value);
        if let Some(text) = &value
            && !kind.accepts(text)
        {
            return error.set(Some(refusal(&kind).to_owned()));
        }
        error.set(None);
        let request = SettingsRequest::PluginSetting {
            plugin: plugin.clone(),
            key: key.clone(),
            value,
        };
        // The core sends the status again with the plugin's new values.
        run(api::set(request), |()| ());
    };
    let control = match field.kind {
        FieldKind::Toggle => {
            let on = current == "true";
            view! { <Switch on=on change=move |on: bool| save(on.to_string()) /> }.into_any()
        }
        FieldKind::Select { options } => view! {
            <select prop:value=current.clone() on:change=move |ev| save(event_target_value(&ev))>
                {options.into_iter().map(|option| view! {
                    <option value=option.clone() selected=option == current>{option.clone()}</option>
                }).collect_view()}
            </select>
        }
        .into_any(),
        FieldKind::Number => view! {
            <input type="number" prop:value=current on:change=move |ev| save(event_target_value(&ev)) />
        }
        .into_any(),
        _ => {
            let kind = if field.kind == FieldKind::Url { "url" } else { "text" };
            view! {
                <input type=kind class="wide" prop:value=current
                    on:change=move |ev| save(event_target_value(&ev)) />
            }
            .into_any()
        }
    };
    view! {
        <Row name hint>{control}</Row>
        {move || error.get().map(|why| view! { <p class="bad small">{why}</p> })}
    }
}

/// Why a value was refused, by what the field holds.
fn refusal(kind: &FieldKind) -> &'static str {
    match kind {
        FieldKind::Url => "Give an address that starts with http:// or https://.",
        FieldKind::Number => "Give a number.",
        FieldKind::Select { .. } => "Pick one of the choices.",
        _ => "This value has a character it cannot hold.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin(name: &str, kinds: &[&str]) -> PluginInfo {
        let fields: Vec<_> = kinds
            .iter()
            .map(|kind| serde_json::json!({ "key": "k", "title": "K", "kind": kind }))
            .collect();
        serde_json::from_value(serde_json::json!({
            "name": name, "version": "1", "description": "", "enabled": true, "parts": [],
            "missing_settings": [], "secrets": [], "fields": fields,
        }))
        .unwrap()
    }

    #[test]
    fn a_tab_is_for_a_plugin_with_a_setting_to_edit() {
        let plugins = [
            plugin("none", &[]),
            plugin("actions", &["action"]),
            plugin("mixed", &["action", "toggle"]),
        ];
        let names: Vec<_> = with_settings(&plugins)
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names, ["mixed"]);
    }
}
