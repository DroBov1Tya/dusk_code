//! The core's requests as typed calls, so a view says what it wants and not which
//! response variant carries it. Every error is the core's own text.

use crate::link::request;
use dusk_protocol::client::{Response, Secret, SettingsRequest, Switch};

use super::*;

pub async fn set(call: SettingsRequest) -> Res<()> {
    done(settings(call)).await
}

pub async fn switch(switch: Switch, on: bool) -> Res<()> {
    set(SettingsRequest::Switch { switch, on }).await
}

pub async fn next_mode() -> Res<String> {
    ask!(settings(SettingsRequest::NextMode), Response::Text(t) => t)
}

/// A change that answers with what was saved, or only that it was.
pub async fn save(call: SettingsRequest) -> Res<Option<u64>> {
    match request(settings(call)).await? {
        Response::Done => Ok(None),
        Response::Number(n) => Ok(Some(n)),
        other => unexpected(other),
    }
}

pub async fn number(call: SettingsRequest) -> Res<u64> {
    ask!(settings(call), Response::Number(n) => n)
}

/// The chats whose own model runs on provider `name`.
pub async fn provider_chats(name: String) -> Res<Vec<String>> {
    ask!(settings(SettingsRequest::ProviderChats { name }), Response::Names(n) => n)
}

/// Sets one key of `config.yml`; answers with the value saved.
pub async fn config(key: &str, value: &str) -> Res<String> {
    let (key, value) = (key.to_owned(), value.to_owned());
    ask!(settings(SettingsRequest::Config { key, value }), Response::Text(t) => t)
}

pub async fn connect_provider(call: SettingsRequest) -> Res<String> {
    ask!(settings(call), Response::Text(t) => t)
}

pub async fn set_secret(name: String, value: String) -> Res<()> {
    let value = Secret(value);
    set(SettingsRequest::SetSecret { name, value }).await
}

/// Removes these keys of `config.yml`, so each takes its default.
pub async fn reset_settings(keys: Vec<String>) -> Res<()> {
    set(SettingsRequest::Reset(keys)).await
}

/// Asks a provider whether it answers; nothing is saved.
pub async fn check_provider(
    target: dusk_protocol::client::ProviderTarget,
) -> Res<dusk_protocol::model::ProviderStatus> {
    ask!(settings(SettingsRequest::CheckProvider(target)), Response::Provider(p) => p)
}

/// The page to open in the browser to sign in to a plugin's kind of provider.
pub async fn sign_in(kind: String) -> Res<String> {
    ask!(settings(SettingsRequest::SignIn { kind }), Response::Text(t) => t)
}
