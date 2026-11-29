//! The Access page: one choice per approval mode, what the agent does in it without
//! asking and what it still asks for. A pick is saved at once as the default for new
//! chats, the setting Safety shows; nothing is picked for the user, so Next keeps it.

use crate::{api, state::state, ui::run};
use dusk_protocol::{
    client::Switch as Flag,
    config::{ApprovalPolicy, NO_SANDBOX, Settings},
};
use leptos::prelude::*;

#[component]
pub fn Access() -> impl IntoView {
    let panel = RwSignal::new(None::<Settings>);
    run(api::settings_panel(), move |p| panel.set(Some(p)));
    view! {
        <div class="welcome-page">
            <h2>"How much may the agent do on its own?"</h2>
            <p class="muted">"This is the default for new chats."</p>
            {move || panel.get().map(|p| choices(p.sandbox, false))}
            <p class="muted small">"Change it any time in Settings, under Safety, or for one chat with the access menu by the message box."</p>
        </div>
    }
}

/// One choice per approval mode, the chosen one checked; a pick saves it as the default
/// for new chats. The welcome recommends Full access to whoever does not want to be
/// asked; the settings (`settings`) only warn of it.
pub fn choices(sandbox: bool, settings: bool) -> impl IntoView {
    // The policy is part of the status, which the core sends again when it changes.
    let status = state().status;
    let chosen = move || status.with(|s| s.as_ref().map_or(ApprovalPolicy::Ask, |s| s.approvals));
    let group = if settings {
        "settings-access"
    } else {
        "welcome-access"
    };
    let rows = ApprovalPolicy::ALL.map(|policy| {
        let usable = policy != ApprovalPolicy::Sandbox || sandbox;
        let about = if usable { policy.about() } else { NO_SANDBOX };
        let full = policy == ApprovalPolicy::FullAccess;
        view! {
            <label class="option" class:disabled=!usable>
                <input type="radio" name=group disabled=!usable
                    prop:checked=move || chosen() == policy
                    on:change=move |_| run(api::switch(Flag::Approvals(policy), true), |()| ()) />
                <span class="welcome-access-text">
                    <span class="welcome-access-name">
                        <b class:risky=full && settings>{policy.title()}</b>
                        {(full && !settings).then(|| view! {
                            <span class="welcome-badge">"Recommended if you don't want to be asked"</span>
                        })}
                    </span>
                    <span class="muted small">{about}</span>
                </span>
            </label>
        }
    });
    view! { <div class="welcome-access">{rows.into_iter().collect_view()}</div> }
}
