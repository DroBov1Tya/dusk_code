//! Settings: every page of the desktop app, each a view over the same core settings.

use crate::{
    api,
    state::{View, state},
    ui::{Icon, IconName, run},
};
use dusk_protocol::{
    client::{SettingsRequest, Switch as Flag},
    config::{SettingRow, Settings},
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
        Page::Plugins => IconName::Blocks,
        // The desktop's or the terminal's own pages; Customize holds the rest here.
        Page::Agents
        | Page::Skills
        | Page::Tools
        | Page::Mcp
        | Page::Voice
        | Page::Permissions
        | Page::WebAccess
        | Page::StoreSources
        | Page::Keyboard => return None,
    })
}

/// Whether the menu lists the page: one this page has, and Plugins only while a plugin
/// has settings to change.
fn listed(page: Page) -> bool {
    icon(page).is_some() && (page != Page::Plugins || agent::plugins::any())
}

#[component]
pub fn SettingsPage(page: Page) -> impl IntoView {
    let app = state();
    let panel = RwSignal::new(None::<Settings>);
    let reload = move || run(api::settings_panel(), move |p| panel.set(Some(p)));
    reload();
    provide_context(marks::Marks {
        panel,
        reload: Callback::new(move |()| reload()),
    });
    let searching = move || !marks::query().with(|q| q.trim().is_empty());
    view! {
        <div class="settings">
            <nav class="settings-nav" aria-label="Settings">
                <Search has=listed />
                <Show when=move || !searching()>
                {SettingsGroup::ALL.map(|group| view! {
                    <div class="nav-group">{group.label()}</div>
                    {Page::ALL.into_iter().filter(|p| p.group() == group).filter_map(|p| Some((p, icon(p)?))).map(|(p, icon)| view! {
                        <Show when=move || listed(p)>
                        <button class="nav-item" class:active=move || p == page
                            aria-current=move || (p == page).then_some("page")
                            data-ui="settings.page" on:click=move |_| {
                                marks::focus().set(None);
                                app.show(View::Settings(p));
                            }>
                            <Icon name=icon filled=Signal::derive(move || p == page) />{p.label()}
                        </button>
                        </Show>
                    }).collect_view()}
                })}
                </Show>
            </nav>
            <div class="page">
                <div class="page-head">
                    <h2>{page.label()}</h2>
                    <PageReset page />
                </div>
                <p class="muted">{page.about()}</p>
                <Show when=move || reads_panel(page) && panel.with(Option::is_none)>
                    <p class="muted">"Loading settings..."</p>
                </Show>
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
                    Page::Plugins => view! { <PluginsPage /> }.into_any(),
                    _ => ().into_any(),
                }}
            </div>
        </div>
    }
}

/// Whether the page draws from the settings panel, and so waits for it.
fn reads_panel(page: Page) -> bool {
    matches!(
        page,
        Page::Chat
            | Page::Approvals
            | Page::Limits
            | Page::VersionControl
            | Page::Memory
            | Page::Advanced
    )
}

/// Sets a switch in the core, then loads the panel again.
pub fn flip(flag: Flag, on: bool, reload: impl Fn() + 'static) {
    run(api::switch(flag, on), move |()| reload());
}

pub mod address;
mod agent;
pub use agent::{ConnectForm, MissingPlugins};
mod app;
mod marks;
mod safety;
mod workspace;

use agent::{ChatPage, ModelPage, PluginsPage};
use app::{Advanced, Appearance, Notifications, Updates, Usage};
pub use marks::Setting;
use marks::{PageReset, Search};
use safety::{Limits, Safety, Secrets};
use workspace::{AboutMe, Memory, VersionControl};

/// A row with a number to save: the limits, the memory sizes and the idle screen. A
/// number outside its bounds is refused with the reason, not brought in silently.
pub fn number_row(
    row: SettingRow,
    value: usize,
    (min, max): (usize, usize),
    save: impl Fn(usize) -> SettingsRequest + Clone + Send + Sync + 'static,
    reload: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    let app = state();
    let text = RwSignal::new(value.to_string());
    let name = row.label();
    view! {
        <Setting row>
            <input type="number" min=min.to_string() max=max.to_string() prop:value=move || text.get() on:input=move |ev| text.set(event_target_value(&ev)) />
            <button class="ghost" data-ui="settings.save_number" on:click=move |_| {
                let typed = text.get_untracked();
                let number = match typed.trim().parse::<usize>() {
                    Ok(number) if (min..=max).contains(&number) => number,
                    Ok(number) => return app.fail(format!("{name} takes {min} to {max}, not {number}.")),
                    Err(_) => return app.fail(format!("{name} takes a whole number from {min} to {max}.")),
                };
                let (request, reload) = (save(number), reload.clone());
                run(api::save(request), move |saved| {
                    if let Some(saved) = saved {
                        text.set(saved.to_string());
                    }
                    reload();
                });
            }>"Save"</button>
        </Setting>
    }
}
