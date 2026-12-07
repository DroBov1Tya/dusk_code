//! Settings > Approvals: the approval mode as one choice, and under Auto its arbiter: the
//! model it judges on and its review prompt.

use crate::pages::settings::Setting;
use crate::{
    api,
    state::state,
    ui::{Section, run},
};
use dusk_protocol::config::SettingRow;
use dusk_protocol::{
    client::SettingsRequest,
    config::{ApprovalPolicy, Arbiter, MAX_ARBITER_PROMPT_CHARS, Settings},
};
use leptos::prelude::*;

use crate::pages::welcome::access::choices;

#[component]
pub fn Safety(
    panel: RwSignal<Option<Settings>>,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let status = state().status;
    // Auto's arbiter means nothing under another mode, so it shows only under Auto.
    // Memos, so a status or settings push that changes something else does not remount
    // the form and drop what the user typed and has not saved yet.
    let auto = Memo::new(move |_| {
        status.with(|s| s.as_ref().map(|s| s.approvals)) == Some(ApprovalPolicy::Arbiter)
    });
    let form = Memo::new(move |_| {
        auto.get()
            .then(|| {
                panel.with(|p| {
                    p.as_ref()
                        .map(|p| (p.arbiter.clone(), p.arbiter_default_prompt.clone()))
                })
            })
            .flatten()
    });
    view! {
        {move || panel.get().map(|p| view! {
            <Section title="Approvals">{choices(p.sandbox, true)}</Section>
        })}
        {move || form.get().map(|(saved, default)| {
            view! { <ArbiterForm saved default reload=reload.clone() /> }
        })}
    }
}

/// The prompt is saved only when it differs from the built-in one, so a later update of
/// the built-in prompt still reaches a user who never changed it.
#[component]
fn ArbiterForm(
    saved: Arbiter,
    default: String,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let model = RwSignal::new(saved.model.unwrap_or_default());
    let prompt = RwSignal::new(saved.prompt.unwrap_or_else(|| default.clone()));
    let default = StoredValue::new(default);
    let save = move |reset: bool, reload: Box<dyn Fn() + Send + Sync>| {
        let text = prompt.get_untracked().trim().to_owned();
        let changed = !reset && text != default.get_value().trim();
        let arbiter = Arbiter {
            model: Some(model.get_untracked().trim().to_owned()),
            prompt: changed.then_some(text),
        };
        run(api::set(SettingsRequest::Arbiter(arbiter)), move |()| {
            reload()
        });
    };
    let reset_reload = reload.clone();
    view! {
        <Section title="Auto mode">
            <Setting row=SettingRow::ArbiterModel>
                <input class="wide" placeholder="the chat's model" aria-label="Arbiter model"
                    prop:value=move || model.get() on:input=move |ev| model.set(event_target_value(&ev)) />
            </Setting>
            <label class="arbiter-field">
                <span>"Review prompt"</span>
                <span class="muted small">{format!(
                    "Guides the judgment only; it cannot widen what the approval mode allows. \
                     Unclear answers go to you. Up to {MAX_ARBITER_PROMPT_CHARS} characters."
                )}</span>
                <textarea rows="10" maxlength=MAX_ARBITER_PROMPT_CHARS.to_string()
                    prop:value=move || prompt.get() on:input=move |ev| prompt.set(event_target_value(&ev))></textarea>
            </label>
            <div class="row-actions">
                <button class="primary" data-ui="settings.save_approvals" on:click=move |_| save(false, Box::new(reload.clone()))>"Save"</button>
                <button class="ghost" data-ui="settings.reset_approvals" on:click=move |_| save(true, Box::new(reset_reload.clone()))>"Reset to default"</button>
            </div>
        </Section>
    }
}
