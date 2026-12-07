//! The Model page: the connect form of the Model settings, the kinds first. Once saved,
//! the core picks the provider's first model itself while none is chosen.

use super::Welcome;
use crate::{
    pages::settings::{ConnectForm, MissingPlugins},
    state::state,
};
use leptos::prelude::*;

#[component]
pub fn Provider(welcome: Welcome) -> impl IntoView {
    view! {
        <div class="welcome-page form">
            <h2>"Connect a model"</h2>
            <p class="muted">"A provider with a key, an account to sign in to, or a server on this machine."</p>
            {move || match welcome.connected.get() {
                Some(name) => view! { <Connected name /> }.into_any(),
                None => view! { <Form welcome /> }.into_any(),
            }}
        </div>
    }
}

/// The provider is saved; the model is the one the core picked, once its status says so.
#[component]
fn Connected(name: String) -> impl IntoView {
    let model = move || {
        state()
            .status
            .with(|s| s.as_ref().and_then(|s| s.model.clone()))
    };
    view! {
        <div class="welcome-connected" role="status">
            <span class="welcome-tick" aria-hidden="true">"\u{2713}"</span>
            <div>
                <b>{format!("Connected to {name}")}</b>
                <p class="muted small">{move || match model() {
                    Some(model) => format!("Chats will use {model}. Change it any time from the model menu."),
                    None => "Choosing its first model\u{2026}".to_owned(),
                }}</p>
            </div>
        </div>
    }
}

#[component]
fn Form(welcome: Welcome) -> impl IntoView {
    view! {
        <MissingPlugins />
        <ConnectForm taken=Signal::derive(Vec::new) connected=move |name: String| welcome.connected.set(Some(name)) />
    }
}
