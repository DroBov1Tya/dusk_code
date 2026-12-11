//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::pages::settings::Setting;
use crate::{
    api,
    chat::data::now_ms,
    state::state,
    ui::{Icon, IconName, Section, Switch, UsageStrip, confirm, run},
};
use dusk_protocol::config::{RESERVED_NAME_WARNING, SettingRow, is_reserved_name};
use dusk_protocol::{
    client::{Answer, Command, ProviderTarget, SettingsRequest},
    config::{ContextPolicy, ContextPreset, is_model_name},
    model::{Effort, ProviderStatus, RateLimits, chats_moved_note},
};
use leptos::prelude::*;

use super::connect::{ConnectForm, MissingPlugins};
use super::model_tiers::ModelTiers;

#[component]
pub fn ModelPage() -> impl IntoView {
    let app = state();
    // Opened from a chat's model button, the page chooses for that chat; each chat keeps
    // its own, and new chats start with the last chosen.
    let chat_id = StoredValue::new(app.model_chat.get_untracked());
    app.model_chat.set(None);
    let chat = chat_id.get_value().and_then(|id| app.chat(&id));
    let providers = RwSignal::new(Vec::<ProviderStatus>::new());
    let current = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    // The providers whose connection is being checked now, each on its own.
    let checking = RwSignal::new(Vec::<String>::new());
    // Asks one saved provider whether it answers; its row takes what it answered.
    let check = move |name: String| {
        checking.update(|names| names.push(name.clone()));
        leptos::task::spawn_local(async move {
            let target = ProviderTarget::Saved { name: name.clone() };
            let found = api::check_provider(target).await;
            checking.update(|names| names.retain(|n| *n != name));
            match found {
                Ok(status) => {
                    // A failure shows in its row; a success says so here.
                    if let Ok(models) = &status.models {
                        app.tell(format!(
                            "{name} is connected: {}",
                            dusk_protocol::thread::plural(models.len(), "model")
                        ));
                    }
                    providers.update(|list| {
                        if let Some(slot) = list.iter_mut().find(|p| p.name == name) {
                            *slot = status;
                        }
                    });
                }
                Err(error) => {
                    providers.update(|list| {
                        if let Some(slot) = list.iter_mut().find(|p| p.name == name) {
                            slot.models = Err(error);
                        }
                    });
                }
            }
        });
    };
    // Filters the models below by model or provider name.
    let query = RwSignal::new(String::new());
    let load = move || {
        busy.set(true);
        let thread_id = chat_id.get_value();
        run(
            api::command(Command::Model {
                name: None,
                thread_id,
            }),
            move |answer| {
                busy.set(false);
                if let Answer::Providers {
                    current: now,
                    providers: list,
                } = answer
                {
                    current.set(now);
                    providers.set(list);
                }
            },
        );
    };
    load();
    let effort = move || match chat.filter(|chat| chat.with(|c| c.model.is_some())) {
        Some(chat) => chat.with(|c| c.effort),
        None => app.status.with(|s| s.as_ref().and_then(|s| s.effort)),
    };
    let scope = if chat.is_some() {
        "For this chat and the chats started from now on; other chats keep their own."
    } else {
        "What new chats start with; each chat keeps its own model and effort."
    };
    let typed = RwSignal::new(String::new());
    let choose = move |name: String| {
        let thread_id = chat_id.get_value();
        run(
            api::command(Command::Model {
                name: Some(name),
                thread_id,
            }),
            move |_| load(),
        );
    };
    let use_typed = move || {
        let name = typed.get_untracked().trim().to_owned();
        if typed_reserved(&name) {
            app.fail(RESERVED_NAME_WARNING);
        } else if is_model_name(&name) {
            typed.set(String::new());
            choose(name);
        } else {
            app.fail("write the model as provider/model");
        }
    };
    view! {
        <MissingPlugins />
        <p class="muted">{scope}</p>
        <Section title="Model">
            // The search heads the card whose models and providers it filters.
            <div class="row search-row">
                <div class="search-field">
                    <Icon name=IconName::Search />
                    <input type="search" class="search" placeholder="Find a model or provider" aria-label="Find a model"
                        prop:value=move || query.get() on:input=move |ev| query.set(event_target_value(&ev)) />
                </div>
            </div>
            <Setting row=SettingRow::Model>
                <select aria-label="Model" on:change=move |ev| choose(event_target_value(&ev))>
                    {move || model_options(providers.get(), current.get(), query.get())}
                </select>
            </Setting>
            <Setting row=SettingRow::Effort>
                <select aria-label="Effort" prop:value=move || effort().map(|e| e.name()).unwrap_or("default") on:change=move |ev| {
                    let level = Some(event_target_value(&ev));
                    let thread_id = chat_id.get_value();
                    run(api::command(Command::Effort { level, thread_id }), |_| ());
                }>
                    <option value="default">"default"</option>
                    {Effort::ALL.map(|e| view! { <option value=e.name()>{e.name()}</option> })}
                </select>
            </Setting>
            <ContextPicker />
            <Setting row=SettingRow::ModelByName>
                <input class="wide" placeholder="provider/model" aria-label="Model by name"
                    prop:value=move || typed.get() on:input=move |ev| typed.set(event_target_value(&ev))
                    on:keydown=move |ev| if ev.key() == "Enter" { use_typed() } />
                <button class="ghost" disabled=move || typed_reserved(&typed.get()) data-ui="settings.use_model" on:click=move |_| use_typed()>"Use"</button>
            </Setting>
            <Show when=move || typed_reserved(&typed.get())><p class="error">{RESERVED_NAME_WARNING}</p></Show>
        </Section>
        <Section title="Providers">
            <Show when=move || busy.get()><p class="muted">"Checking the providers…"</p></Show>
            {move || {
                let wanted = query.get().trim().to_lowercase();
                providers.get().into_iter().filter_map(|mut provider| {
                    // A provider's name matching keeps all its models; otherwise the matching ones.
                    if !wanted.is_empty() && !provider.name.to_lowercase().contains(&wanted) {
                        let models = provider.models.as_mut().ok()?;
                        models.retain(|model| model.id.to_lowercase().contains(&wanted));
                        if models.is_empty() {
                            return None;
                        }
                    }
                    Some(provider)
                }).collect::<Vec<_>>()
            }.into_iter().map(|provider| {
                let name = provider.name.clone();
                let removing = name.clone();
                let switched = name.clone();
                let enabled = provider.enabled;
                let named = name.clone();
                let (checked, asked) = (name.clone(), name.clone());
                let running = Signal::derive(move || checking.with(|names| names.contains(&asked)));
                let health = move || app.status.with(|status| {
                    let found = status.as_ref()?.provider_health.iter().find(|h| h.name == named)?;
                    Some(found.calls.text(now_ms()))
                });
                view! {
                    <div class="provider" style:opacity=if enabled { "1" } else { "0.5" }>
                        <div class="provider-head">
                            <b>{name.clone()}</b>
                            {provider.balance.as_ref().and_then(|b| b.as_ref().ok()).map(|b| view! { <span class="muted">{b.text()}</span> })}
                            {move || health().map(|text| view! { <span class="muted">{text}</span> })}
                            <span class="grow"></span>
                            <span class="provider-actions">
                            <Show when=move || enabled>
                                <button class="ghost" data-ui="settings.check_provider" title="Check the connection now and reload its models"
                                    disabled=running on:click={
                                        let checked = checked.clone();
                                        move |_| check(checked.clone())
                                    }>
                                    {move || if running.get() { "Checking\u{2026}" } else { "Check" }}
                                </button>
                            </Show>
                            <button class="ghost" data-ui="settings.toggle_provider" on:click=move |_| {
                                let name = switched.clone();
                                if !enabled {
                                    return run(api::set(SettingsRequest::ProviderEnabled { name, enabled: true }), move |()| load());
                                }
                                // The chats on it move to the last chosen model: asked first.
                                run(api::provider_chats(name.clone()), move |chats| {
                                    let asked = chats_moved_note(&name, &chats)
                                        .map(|note| format!("{note} Turn {name} off?"));
                                    if asked.is_none_or(|text| confirm(&text)) {
                                        run(api::set(SettingsRequest::ProviderEnabled { name, enabled: false }), move |()| load());
                                    }
                                });
                            }>{if enabled { "Turn off" } else { "Turn on" }}</button>
                            <button class="ghost danger" data-ui="settings.remove_provider" on:click=move |_| {
                                let name = removing.clone();
                                run(api::provider_chats(name.clone()), move |chats| {
                                    let text = match chats_moved_note(&name, &chats) {
                                        Some(note) => format!("Remove this provider and its key? {note}"),
                                        None => "Remove this provider and its key?".to_owned(),
                                    };
                                    if confirm(&text) {
                                        run(api::set(SettingsRequest::RemoveProvider { name }), move |()| load());
                                    }
                                });
                            }>"Remove"</button>
                            </span>
                        </div>
                        {provider.limits.as_ref().filter(|_| enabled).map(|limits| {
                            // The usage windows as bars; the limits per minute as words.
                            let per_minute = RateLimits { plan: Vec::new(), ..limits.clone() };
                            let words = (per_minute.requests.is_some() || per_minute.tokens.is_some())
                                .then(|| view! { <p class="muted">{format!("Limits: {}", per_minute.text())}</p> });
                            view! { {words} <UsageStrip limits=limits.clone() /> }
                        })}
                        {match &provider.models {
                            _ if !enabled => view! { <p class="muted">"Off: not asked, its key is kept"</p> }.into_any(),
                            Err(error) => view! { <p class="bad">{error.clone()}</p> }.into_any(),
                            Ok(models) => {
                            // Shows or hides every model the search left in one go.
                            let ids: Vec<String> = models.iter().map(|model| model.id.clone()).collect();
                            let what = if query.with_untracked(|q| q.trim().is_empty()) { "all" } else { "these" };
                            let set_all = {
                                let owner = provider.name.clone();
                                move |hidden: bool| {
                                    let (owner, ids) = (owner.clone(), ids.clone());
                                    let request = SettingsRequest::ModelsHidden {
                                        provider: owner.clone(),
                                        models: ids.clone(),
                                        hidden,
                                    };
                                    run(api::set(request), move |()| providers.update(|list| {
                                        if let Some(status) = list.iter_mut().find(|p| p.name == owner) {
                                            status.hidden.retain(|id| !ids.contains(id));
                                            if hidden {
                                                status.hidden.extend(ids);
                                            }
                                        }
                                    }));
                                }
                            };
                            let hide_all = set_all.clone();
                            let bulk = (!models.is_empty()).then(|| view! {
                                <div class="model-bulk">
                                    <span class="muted">"Offered in the model menus"</span>
                                    <span class="grow"></span>
                                    <button class="ghost" data-ui="settings.show_models" on:click=move |_| set_all(false)>{format!("Show {what}")}</button>
                                    <button class="ghost" data-ui="settings.hide_models" on:click=move |_| hide_all(true)>{format!("Hide {what}")}</button>
                                </div>
                            });
                            let rows = models.iter().map(|model| {
                                let full = format!("{}/{}", provider.name, model.id);
                                let active = current.get_untracked().as_deref() == Some(full.as_str());
                                let pick = full.clone();
                                let shown = !provider.is_hidden(&model.id);
                                let (owner, id) = (provider.name.clone(), model.id.clone());
                                view! {
                                    <div class="model-row" class:hidden=!shown>
                                        <button class="model" class:active=active data-ui="settings.pick_model" on:click=move |_| {
                                            let pick = pick.clone();
                                            let thread_id = chat_id.get_value();
                                            run(api::command(Command::Model { name: Some(pick), thread_id }), move |_| load());
                                        }>
                                            <span>{model.id.clone()}</span>
                                            <span class="muted">{model.context_window.map(crate::ui::compact).unwrap_or_default()}</span>
                                        </button>
                                        <span title=if shown { "Offered in the model menus" } else { "Hidden from the model menus" }>
                                            <Switch on=shown change=move |on: bool| {
                                                let (owner, id) = (owner.clone(), id.clone());
                                                let request = SettingsRequest::ModelsHidden {
                                                    provider: owner.clone(),
                                                    models: vec![id.clone()],
                                                    hidden: !on,
                                                };
                                                run(api::set(request), move |()| providers.update(|list| {
                                                    if let Some(status) = list.iter_mut().find(|p| p.name == owner) {
                                                        status.hidden.retain(|hidden| *hidden != id);
                                                        if !on {
                                                            status.hidden.push(id.clone());
                                                        }
                                                    }
                                                }));
                                            } />
                                        </span>
                                    </div>
                                }
                            }).collect_view();
                            view! { {bulk} {rows} }.into_any()
                            }
                        }}
                    </div>
                }
            }).collect_view()}
        </Section>
        <ModelTiers providers />
        <Section title="Connect a provider">
            <div class="form-card">
                <p class="muted small">"Several can be connected at once; the model menu lists the models of each."</p>
                <ConnectForm taken=Signal::derive(move || providers.with(|list| list.iter().map(|p: &ProviderStatus| p.name.clone()).collect()))
                    connected=move |name: String| { load(); app.tell(format!("Connected {name}; its models are listed above")); } />
            </div>
        </Section>
    }
}

/// The options of the model choice: each enabled provider's models but the hidden ones,
/// those matching the search, grouped by provider. The model in use stays, so the choice
/// never claims another one.
fn model_options(
    providers: Vec<ProviderStatus>,
    current: Option<String>,
    query: String,
) -> impl IntoView {
    let wanted = query.trim().to_lowercase();
    let chosen = current.unwrap_or_default();
    let groups = providers
        .iter()
        .filter(|provider| provider.enabled)
        .filter_map(|provider| {
            let models = provider.models.as_ref().ok()?;
            let name_matches = provider.name.to_lowercase().contains(&wanted);
            let options: Vec<String> = models
                .iter()
                .map(|model| (format!("{}/{}", provider.name, model.id), model))
                .filter(|(full, model)| !provider.is_hidden(&model.id) || *full == chosen)
                .filter(|(_, model)| name_matches || model.id.to_lowercase().contains(&wanted))
                .map(|(full, _)| full)
                .collect();
            (!options.is_empty()).then(|| (provider.name.clone(), options))
        })
        .collect::<Vec<_>>();
    let listed = groups.iter().any(|(_, options)| options.contains(&chosen));
    let kept = (!listed).then(|| {
        let label = if chosen.is_empty() {
            "No model chosen".to_owned()
        } else {
            chosen.clone()
        };
        view! { <option value=chosen.clone() selected disabled=chosen.is_empty()>{label}</option> }
    });
    view! {
        {kept}
        {groups.into_iter().map(|(provider, options)| view! {
            <optgroup label=provider.clone()>
                {options.into_iter().map(|full| {
                    let selected = full == chosen;
                    let label = full.split_once('/').map_or(full.clone(), |(_, id)| id.to_owned());
                    view! { <option value=full selected=selected>{label}</option> }
                }).collect_view()}
            </optgroup>
        }).collect_view()}
    }
}

/// Whether the model typed as `provider/model`, or either half of it, is the reserved
/// name; the core has the last word on a provider that really lists such a model.
fn typed_reserved(name: &str) -> bool {
    name.split('/').any(is_reserved_name)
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
        <Setting row=SettingRow::ContextWindow>
            {move || typed.get().map(|text| view! {
                <input type="number" min="1" step="1000" aria-label="Context tokens" prop:value=text
                    on:input=move |ev| typed.set(Some(event_target_value(&ev)))
                    on:keydown=move |ev| match ev.key().as_str() {
                        "Enter" => save_typed(),
                        "Escape" => typed.set(None),
                        _ => {}
                    } />
                <button class="ghost" data-ui="settings.save_context" on:click=move |_| save_typed()>"Save"</button>
            })}
            <select aria-label="Context size" prop:value=selected on:change=pick>
                <option value="auto" selected=move || selected() == "auto">"Auto (the model's window)"</option>
                {ContextPreset::ALL.map(|p| view! { <option value=p.name() selected=move || selected() == p.name()>{p.name()}</option> })}
                <option value="manual" selected=move || selected() == "manual">{manual_label}</option>
            </select>
            {move || (typed.get().is_none() && matches!(current(), Some(ContextPolicy::Manual(_)))).then(|| view! {
                <button class="ghost" title="Change the number of tokens" data-ui="settings.edit_context" on:click=move |_| {
                    if let Some(ContextPolicy::Manual(tokens)) = current() {
                        typed.set(Some(tokens.to_string()));
                    }
                }>"Edit"</button>
            })}
        </Setting>
    }
}
