//! Settings > Safety: the approval mode as one choice, and under Auto its arbiter: the
//! model it judges on and its review prompt.

use crate::{
    api,
    state::state,
    ui::{Row, Section, run},
};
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
    let auto =
        move || status.with(|s| s.as_ref().map(|s| s.approvals)) == Some(ApprovalPolicy::Arbiter);
    view! {
        <h2>"Safety"</h2>
        <p class="muted">"What the agents may do without asking."</p>
        {move || panel.get().map(|p| view! {
            <Section title="Approvals">{choices(p.sandbox, true)}</Section>
        })}
        {move || auto().then(|| panel.get()).flatten().map(|p| {
            view! { <ArbiterForm saved=p.arbiter default=p.arbiter_default_prompt reload=reload.clone() /> }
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
            <Row name="Model" hint="Judges the approvals; empty uses the chat's">
                <input class="wide" placeholder="the chat's model" aria-label="Arbiter model"
                    prop:value=move || model.get() on:input=move |ev| model.set(event_target_value(&ev)) />
            </Row>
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
                <button class="primary" on:click=move |_| save(false, Box::new(reload.clone()))>"Save"</button>
                <button class="ghost" on:click=move |_| save(true, Box::new(reset_reload.clone()))>"Reset to default"</button>
            </div>
        </Section>
    }
}
