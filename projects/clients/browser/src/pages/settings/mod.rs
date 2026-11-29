//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::{
    api,
    state::{View, state},
    ui::{Icon, IconName, Row, run},
};
use dusk_protocol::{
    client::{SettingsRequest, Switch as Flag},
    config::Settings,
};
use leptos::prelude::*;

use dusk_protocol::config::SettingsGroup;
pub use dusk_protocol::config::SettingsPage as Page;

/// The pages this page has, with their icons; their order, groups and names are the
/// protocol's, so every client lists them alike.
fn icon(page: Page) -> Option<IconName> {
    Some(match page {
        Page::Models => IconName::Cpu,
        Page::Chat => IconName::Inbox,
        Page::Approvals => IconName::CircleCheck,
        Page::Secrets => IconName::Eye,
        Page::Limits => IconName::Settings,
        Page::Memory => IconName::MemoryStick,
        Page::AboutMe => IconName::User,
        Page::VersionControl => IconName::GitBranch,
        Page::Appearance => IconName::Palette,
        Page::Notifications => IconName::Bell,
        Page::Updates => IconName::RefreshCw,
        Page::Usage => IconName::ChartPie,
        Page::Advanced => IconName::Settings2,
        // The desktop's or the terminal's own pages; Customize holds the rest here.
        Page::Agents
        | Page::Skills
        | Page::Tools
        | Page::Mcp
        | Page::Plugins
        | Page::Voice
        | Page::WebAccess
        | Page::StoreSources
        | Page::Keyboard => return None,
    })
}

#[component]
pub fn SettingsPage(page: Page) -> impl IntoView {
    let app = state();
    let panel = RwSignal::new(None::<Settings>);
    let reload = move || run(api::settings_panel(), move |p| panel.set(Some(p)));
    reload();
    view! {
        <div class="settings">
            <nav class="settings-nav" aria-label="Settings">
                {SettingsGroup::ALL.map(|group| view! {
                    <div class="nav-group">{group.label()}</div>
                    {Page::ALL.into_iter().filter(|p| p.group() == group).filter_map(|p| Some((p, icon(p)?))).map(|(p, icon)| view! {
                        <button class="nav-item" class:active=move || p == page
                            aria-current=move || (p == page).then_some("page")
                            on:click=move |_| app.show(View::Settings(p))>
                            <Icon name=icon />{p.label()}
                        </button>
                    }).collect_view()}
                })}
            </nav>
            <div class="page">
                <h2>{page.label()}</h2>
                <p class="muted">{page.about()}</p>
                {match page {
                    Page::Appearance => view! { <Appearance /> }.into_any(),
                    Page::Models => view! { <ModelPage /> }.into_any(),
                    Page::Chat => view! { <ChatPage panel reload /> }.into_any(),
                    Page::Approvals => view! { <Safety panel reload /> }.into_any(),
                    Page::Secrets => view! { <Secrets /> }.into_any(),
                    Page::Limits => view! { <Limits panel reload /> }.into_any(),
                    Page::AboutMe => view! { <AboutMe /> }.into_any(),
                    Page::Notifications => view! { <Notifications panel reload /> }.into_any(),
                    Page::VersionControl => view! { <VersionControl panel reload /> }.into_any(),
                    Page::Memory => view! { <Memory panel reload /> }.into_any(),
                    Page::Advanced => view! { <Advanced panel reload /> }.into_any(),
                    Page::Updates => view! { <Updates panel reload /> }.into_any(),
                    Page::Usage => view! { <Usage /> }.into_any(),
                    _ => ().into_any(),
                }}
            </div>
        </div>
    }
}

/// Sets a switch in the core, then loads the panel again.
pub fn flip(flag: Flag, on: bool, reload: impl Fn() + 'static) {
    run(api::switch(flag, on), move |()| reload());
}

mod about_me;
mod advanced;
mod appearance;
mod chat;
mod limits;
mod memory;
mod model;
mod model_tiers;
mod notifications;
mod safety;
mod secrets;
mod system;
mod version_control;

use about_me::AboutMe;
use advanced::Advanced;
use appearance::Appearance;
use chat::ChatPage;
use limits::Limits;
use memory::Memory;
use model::ModelPage;
use notifications::Notifications;
use safety::Safety;
use secrets::Secrets;
use system::{Updates, Usage};
use version_control::VersionControl;

/// A row with a number to save: the limits, the memory sizes and the idle screen.
pub fn number_row(
    name: &'static str,
    hint: &'static str,
    value: usize,
    (min, max): (usize, usize),
    save: impl Fn(usize) -> SettingsRequest + Clone + Send + Sync + 'static,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let text = RwSignal::new(value.to_string());
    view! {
        <Row name hint>
            <input type="number" min=min.to_string() max=max.to_string() prop:value=move || text.get() on:input=move |ev| text.set(event_target_value(&ev)) />
            <button class="ghost" on:click=move |_| {
                let Ok(number) = text.get_untracked().trim().parse::<usize>() else { return };
                let number = number.clamp(min, max);
                text.set(number.to_string());
                let (request, reload) = (save(number), reload.clone());
                run(api::set(request), move |()| reload());
            }>"Save"</button>
        </Row>
    }
}
