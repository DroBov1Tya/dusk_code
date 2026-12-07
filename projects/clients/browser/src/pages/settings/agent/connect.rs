//! Connecting a provider, as the desktop app does it: the kinds first as tiles, then only
//! the fields the chosen kind needs, the address and key checked as they are typed and the
//! server asked by itself once the typing stops; Connect waits for a complete form. Over
//! it, a notice for each plugin saved providers wait for.

use dusk_protocol::{
    client::{
        ProviderTarget, Secret, SettingsRequest, SignIn,
        connect::{
            ConnectKind, LOCAL_SERVERS, Needs, check_address, failure_headline, sign_in_line,
            sign_in_page,
        },
    },
    config::{ProviderType, RESERVED_NAME_WARNING, is_reserved_name},
};
use leptos::{prelude::*, task::spawn_local};

use crate::{
    api,
    state::state,
    ui::{Icon, IconName, run, sleep},
};

/// How long the address and key stay untouched before the form asks the server.
const SETTLE_MS: i32 = 600;

/// What the server said to the last check of the form.
#[derive(Clone)]
enum Check {
    Running,
    Found(String),
    Failed {
        headline: Option<&'static str>,
        said: String,
    },
}

/// The saved providers that wait for a plugin, each with the way to it in the Workshop.
#[component]
pub fn MissingPlugins() -> impl IntoView {
    let app = state();
    let missing = move || {
        app.status
            .with(|s| s.as_ref().map(|s| s.missing_plugins.clone()))
            .unwrap_or_default()
    };
    view! {
        {move || missing().into_iter().map(|entry| {
            let plugin = entry.plugin.clone();
            view! {
                <div class="missing-plugin" role="status">
                    <Icon name=IconName::TriangleAlert />
                    <div class="missing-plugin-words">
                        <span>{entry.notice.clone()}</span>
                        <span class="muted small">{format!("Saved and waiting: {}", entry.providers.join(", "))}</span>
                    </div>
                    <button class="ghost" data-ui="settings.open_workshop" on:click=move |_| app.open_workshop(plugin.clone())>"Open in the Workshop"</button>
                </div>
            }
        }).collect_view()}
    }
}

/// The form; `connected` is told the name the provider was saved under.
/// `taken`: the names of the saved providers, which a default name steps past.
#[component]
pub fn ConnectForm(
    #[prop(into)] taken: Signal<Vec<String>>,
    connected: impl Fn(String) + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let app = state();
    let connected = StoredValue::new(connected);
    let kinds = move || {
        app.status
            .with(|s| s.as_ref().map(|s| ConnectKind::all(&s.plugin_kinds)))
            .unwrap_or_else(|| ConnectKind::all(&[]))
    };
    let chosen = RwSignal::new(None::<ProviderType>);
    let kind = move || {
        let wanted = chosen.get()?;
        kinds().into_iter().find(|kind| kind.kind == wanted)
    };
    let (name, address, key) = (
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    let check = RwSignal::new(None::<Check>);
    // Counts the edits of the address and key: a check waits for the typing to stop, and
    // an answer to an older form is dropped.
    let typed = RwSignal::new(0u64);
    let busy = RwSignal::new(false);
    let ask = move || {
        let Some(kind) = kind() else {
            return;
        };
        let (url, secret) = (address.get_untracked(), key.get_untracked());
        if !kind.ready(&url, &secret) {
            check.set(None);
            return;
        }
        let asked = typed.get_untracked();
        check.set(Some(Check::Running));
        let target = ProviderTarget::New {
            kind: kind.kind.clone(),
            base_url: kind.base_url(&url),
            api_key: Some(secret).filter(|k| !k.is_empty()).map(Secret),
        };
        spawn_local(async move {
            let found = match api::check_provider(target).await {
                Ok(status) => match status.models {
                    Ok(models) => {
                        Check::Found(dusk_protocol::thread::plural(models.len(), "model"))
                    }
                    Err(said) => Check::Failed {
                        headline: failure_headline(status.failure),
                        said,
                    },
                },
                Err(said) => Check::Failed {
                    headline: None,
                    said,
                },
            };
            if typed.get_untracked() == asked {
                check.set(Some(found));
            }
        });
    };
    let edited = move || {
        typed.update(|n| *n += 1);
        check.set(None);
        let at = typed.get_untracked();
        spawn_local(async move {
            sleep(SETTLE_MS).await;
            if typed.get_untracked() == at {
                ask();
            }
        });
    };
    let pick = move |picked: Option<ProviderType>| {
        chosen.set(picked);
        for field in [name, address, key] {
            field.set(String::new());
        }
        check.set(None);
        typed.update(|n| *n += 1);
    };
    let ready = move || {
        kind().is_some_and(|kind| kind.ready(&address.get(), &key.get()))
            && !is_reserved_name(name.get().trim())
            && !busy.get()
    };
    let connect = move || {
        let Some(kind) = kind() else {
            return;
        };
        if !ready() {
            return;
        }
        let typed_name = name.get_untracked().trim().to_owned();
        let taken = taken.get_untracked();
        let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
        let url = address.get_untracked();
        let request = SettingsRequest::Connect {
            kind: kind.kind.clone(),
            name: Some(typed_name)
                .filter(|n| !n.is_empty())
                .or_else(|| kind.default_name(&url, &taken)),
            base_url: kind.base_url(&url),
            api_key: Some(key.get_untracked())
                .filter(|k| !k.is_empty())
                .map(Secret),
        };
        key.set(String::new());
        busy.set(true);
        spawn_local(async move {
            let result = api::connect_provider(request).await;
            busy.set(false);
            match result {
                Ok(saved) => {
                    pick(None);
                    state().refresh();
                    connected.with_value(|told| told(saved));
                }
                Err(error) => state().fail(error),
            }
        });
    };
    let on_key = move |ev: leptos::ev::KeyboardEvent| {
        if ev.key() == "Enter" {
            connect();
        }
    };
    let tiles = move || {
        let tiles = kinds()
            .into_iter()
            .map(|kind| {
                let picked = kind.kind.clone();
                let about = match (kind.about.is_empty(), kind.needs) {
                    (false, _) => kind.about.clone(),
                    (true, Needs::SignIn) => "Sign in with your account".to_owned(),
                    (true, _) => "With an API key".to_owned(),
                };
                view! {
                    <button class="connect-kind" data-ui="settings.connect_kind" on:click=move |_| pick(Some(picked.clone()))>
                        <b>{kind.title.clone()}</b>
                        <span class="muted small">{about}</span>
                    </button>
                }
            })
            .collect_view();
        view! {
            <div class="connect-kinds">
                {tiles}
                <button class="connect-kind" data-ui="settings.open_workshop" on:click=move |_| app.open_workshop(None)>
                    <b>"More in the Workshop"</b>
                    <span class="muted small">"Plugins bring more providers"</span>
                </button>
            </div>
        }
    };
    let fields = move |kind: ConnectKind| {
        let head = view! {
            <div class="connect-head">
                <button class="icon" title="All kinds of provider" aria-label="All kinds of provider"
                    data-ui="settings.connect_back" on:click=move |_| pick(None)><Icon name=IconName::ChevronLeft /></button>
                <div>
                    <b>{kind.title.clone()}</b>
                    <p class="muted small">{kind.about.clone()}</p>
                </div>
            </div>
        };
        if kind.needs == Needs::SignIn {
            return view! { {head} <SignInRow kind /> }.into_any();
        }
        let local = kind.needs == Needs::Address;
        let key_url = kind.key_url.clone();
        let wrong = move || {
            let typed = address.get();
            (!typed.trim().is_empty())
                .then(|| check_address(&typed).err())
                .flatten()
        };
        view! {
            {head}
            <div class="connect-fields" on:keydown=on_key>
                <Show when=move || local>
                    <label class="field">
                        <span>"Address"<small class="muted">" where the server is"</small></span>
                        <input placeholder=LOCAL_SERVERS[0].1 prop:value=move || address.get()
                            on:input=move |ev| { address.set(event_target_value(&ev)); edited(); }
                            on:blur=move |_| ask() />
                    </label>
                    {move || wrong().map(|wrong| view! { <p class="error small">{wrong}</p> })}
                    <div class="connect-presets">
                        {LOCAL_SERVERS.map(|(title, url)| view! {
                            <button class="chip" title=url data-ui="settings.local_preset" on:click=move |_| { address.set(url.to_owned()); typed.update(|n| *n += 1); ask(); }>{title}</button>
                        })}
                    </div>
                </Show>
                <label class="field">
                    <span>"API key"<small class="muted">{if local { " empty for a local server; kept in the system keychain" } else { " kept in the system keychain" }}</small></span>
                    <input type="password" autocomplete="off" placeholder="Paste the key" prop:value=move || key.get()
                        on:input=move |ev| { key.set(event_target_value(&ev)); edited(); }
                        on:blur=move |_| ask() />
                </label>
                {key_url.map(|url| view! {
                    <a class="connect-key-url small" href=url target="_blank" rel="noopener noreferrer">"Get a key"</a>
                })}
                <label class="field">
                    <span>"Name"<small class="muted">" optional; how the model menu calls it"</small></span>
                    <input placeholder="Optional" prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                </label>
                <Show when=move || is_reserved_name(name.get().trim())><p class="error">{RESERVED_NAME_WARNING}</p></Show>
                {move || check.get().map(|found| {
                    let (class, line, detail) = match found {
                        Check::Running => ("connect-check wait", "Checking\u{2026}".to_owned(), None),
                        Check::Found(found) => ("connect-check good", format!("Reachable: {found}"), None),
                        Check::Failed { headline: Some(headline), said } => ("connect-check bad", headline.to_owned(), Some(said)),
                        Check::Failed { headline: None, said } => ("connect-check bad", said, None),
                    };
                    let done = !class.ends_with("wait");
                    view! {
                        <div class=class role="status">
                            <span class="dot"></span>
                            <div>
                                <span>{line}</span>
                                {detail.map(|detail| view! { <p class="muted small">{detail}</p> })}
                            </div>
                            <Show when=move || done>
                                <button class="ghost" data-ui="settings.check_provider" on:click=move |_| ask()>"Check again"</button>
                            </Show>
                        </div>
                    }
                })}
                <div class="form-actions">
                    <button class="primary" disabled=move || !ready() data-ui="settings.connect" on:click=move |_| connect()>
                        {move || if busy.get() { "Connecting\u{2026}" } else { "Connect" }}
                    </button>
                </div>
            </div>
        }
        .into_any()
    };
    view! {
        <div class="connect-form">
            {move || match kind() {
                Some(kind) => fields(kind),
                None => tiles().into_any(),
            }}
        </div>
    }
}

/// A kind the user signs in to: the button, and how the sign-in stands.
#[component]
fn SignInRow(kind: ConnectKind) -> impl IntoView {
    let page = RwSignal::new(None::<String>);
    let id = kind.id();
    let state_of = move || {
        let id = id.clone();
        state()
            .status
            .with(|s| {
                s.as_ref().and_then(|s| {
                    s.plugin_kinds
                        .iter()
                        .find(|plugged| plugged.id == id)
                        .map(|plugged| plugged.sign_in.clone())
                })
            })
            .unwrap_or_default()
    };
    let state_line = state_of.clone();
    let state_wait = state_of.clone();
    let title = kind.title.clone();
    let kind_id = kind.id();
    let sign_in = move |_| {
        let kind_id = kind_id.clone();
        run(api::sign_in(kind_id), move |url| {
            if !sign_in_page(&url) {
                return state().fail("refused to open the sign-in page");
            }
            if let Some(window) = web_sys::window() {
                let _ = window.open_with_url_and_target(&url, "_blank");
            }
            page.set(Some(url));
        });
    };
    view! {
        <div class="connect-fields">
            <div class="form-actions">
                <button class="primary" disabled=move || state_wait() == SignIn::Waiting data-ui="settings.sign_in" on:click=sign_in>
                    {move || match state_of() {
                        SignIn::SignedIn { .. } => "Sign in again".to_owned(),
                        _ => format!("Sign in with {title}"),
                    }}
                </button>
                {move || page.get().map(|url| view! {
                    <a class="small" href=url target="_blank" rel="noopener noreferrer">"Open the sign-in page"</a>
                })}
            </div>
            {move || {
                let now = state_line();
                let class = match now {
                    SignIn::Failed(_) => "error small",
                    _ => "muted small",
                };
                sign_in_line(&now).map(|line| view! { <p class=class>{line}</p> })
            }}
        </div>
    }
}
