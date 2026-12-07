//! The left column: new chat, search, projects with their chats, and the pages.

use crate::{
    api,
    pages::{customize::Tab, project::ProjectDialog, settings::Page},
    state::{AppState, View, state},
    ui::{Icon, IconName, confirm, run},
};
use dusk_protocol::{project::Project, thread::Thread};
use leptos::prelude::*;
use std::collections::BTreeSet;

/// Where this browser keeps the projects folded in the list.
const FOLDED_KEY: &str = "duskcode-folded-projects";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// The projects folded here before, by ID; none when the browser keeps nothing.
fn folded_projects() -> BTreeSet<String> {
    storage()
        .and_then(|storage| storage.get_item(FOLDED_KEY).ok().flatten())
        .map(|kept| {
            kept.split(',')
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The fold survives a reload, as the desktop keeps it across restarts.
fn keep_folded(folded: &BTreeSet<String>) {
    if let Some(storage) = storage() {
        let kept: Vec<&str> = folded.iter().map(String::as_str).collect();
        let _ = storage.set_item(FOLDED_KEY, &kept.join(","));
    }
}

/// The name a chat has in the list, with any key in it hidden.
pub fn chat_title(thread: &Thread) -> String {
    let title = thread.title.as_ref().or(thread.name.as_ref());
    title.map_or_else(
        || "New chat".to_owned(),
        |title| crate::chat::keys::masked(title),
    )
}

#[component]
pub fn Sidebar() -> impl IntoView {
    let app = state();
    let search = RwSignal::new(String::new());
    let editing = RwSignal::new(None::<Option<Project>>);
    let folded = RwSignal::new(folded_projects());
    Effect::new(move |_| folded.with(keep_folded));
    // One click folds every project, or opens them all when all are folded.
    let fold_all = move || {
        app.projects
            .with(|projects| projects.iter().any(|p| !folded.with(|f| f.contains(&p.id))))
    };
    // Subagent threads belong to their parent chat, not to this list.
    let listed = Memo::new(move |_| {
        let query = search.get().to_lowercase();
        let mut threads: Vec<Thread> = app.threads.with(|threads| {
            threads
                .iter()
                .filter(|t| t.parent_thread_id.is_none())
                .filter(|t| query.is_empty() || chat_title(t).to_lowercase().contains(&query))
                .cloned()
                .collect()
        });
        threads.sort_by_key(|t| std::cmp::Reverse(t.active_at));
        threads
    });
    let loose = move || {
        let dirs: Vec<String> = app.projects.with(|projects| {
            projects
                .iter()
                .map(|p| p.dir.display().to_string())
                .collect()
        });
        listed
            .get()
            .into_iter()
            .filter(|t| t.project.as_ref().is_none_or(|dir| !dirs.contains(dir)))
            .collect::<Vec<_>>()
    };
    let temporary = Signal::derive(move || app.temporary_shown());
    let archive = Signal::derive(move || matches!(app.view.get(), View::Archive));
    view! {
        <aside class="sidebar">
            <div class="sidebar-head">
                <button class="new-chat" data-ui="sidebar.new_chat" on:click=move |_| app.new_chat(app.project.get_untracked())>
                    <Icon name=IconName::Plus />"New chat"
                </button>
                <button class="icon" class:active=temporary aria-pressed=move || temporary.get().to_string()
                    title="Temporary chat: kept in memory only; gone when duskcode stops" aria-label="Temporary chat" data-ui="sidebar.temporary_chat" on:click=move |_| app.toggle_temporary_chat()>
                    <Icon name=IconName::Temporary filled=temporary />
                </button>
                <button class="icon" class:active=archive aria-current=move || archive.get().then_some("page")
                    title="Archive" aria-label="Archive" data-ui="sidebar.archive" on:click=move |_| app.show(View::Archive)>
                    <Icon name=IconName::Archive filled=archive />
                </button>
            </div>
            <div class="search-field">
                <Icon name=IconName::Search />
                <input
                    class="search"
                    aria-label="Search chats"
                    placeholder="Search chats"
                    prop:value=move || search.get()
                    on:input=move |ev| search.set(event_target_value(&ev))
                />
            </div>
            <div class="scroll">
                <div class="group-head">
                    <span>"Projects"</span>
                    <span class="grow"></span>
                    <Show when=move || app.projects.with(|p| !p.is_empty())>
                        <button class="icon" title=move || if fold_all() { "Collapse all projects" } else { "Expand all projects" }
                            aria-label=move || if fold_all() { "Collapse all projects" } else { "Expand all projects" }
                            data-ui="sidebar.fold_projects" on:click=move |_| {
                                let fold = fold_all();
                                folded.set(match fold {
                                    true => app.projects.with(|p| p.iter().map(|p| p.id.clone()).collect()),
                                    false => BTreeSet::new(),
                                });
                            }>
                            <Icon name=IconName::ChevronsUpDown />
                        </button>
                    </Show>
                    <button class="icon" title="Add a project" aria-label="Add a project" data-ui="sidebar.add_project" on:click=move |_| editing.set(Some(None))>
                        <Icon name=IconName::Plus />
                    </button>
                </div>
                <Show when=move || app.projects.with(|p| p.is_empty())><p class="sidebar-empty">"Add a project to keep its chats together."</p></Show>
                <For each=move || app.projects.get() key=|p| p.id.clone() let:project>
                    {project_group(app, project, listed, editing, folded)}
                </For>
                <div class="group-head"><span>"Chats"</span></div>
                <Show when=move || listed.with(|t| t.is_empty())><p class="sidebar-empty">{move || if search.get().is_empty() { "Your chats will appear here." } else { "No matching chats." }}</p></Show>
                <For each=loose key=|t| (t.id.clone(), chat_title(t), t.unread) let:thread>
                    <ChatRow thread />
                </For>
            </div>
            <nav class="nav" aria-label="Workspace and account">
                <div class="sidebar-destinations">
                    <NavButton label="Scheduled tasks" ui="sidebar.schedules" target=View::Schedules />
                    <NavButton label="Customize" ui="sidebar.customize" target=View::Customize(Tab::Agents) />
                    <NavButton label="Artifacts" ui="sidebar.artifacts" target=View::Artifacts />
                    <NavButton label="Settings" ui="sidebar.settings" target=View::Settings(Page::Appearance) />
                </div>
                <button class="nav-item" data-ui="sidebar.sign_out" on:click=move |_| leptos::task::spawn_local(async {
                    crate::auth::sign_out().await;
                    if let Some(window) = web_sys::window() {
                        let _ = window.location().reload();
                    }
                })>"Sign out"</button>
                {move || app.status.with(|s| s.as_ref().and_then(|s| s.available_update.clone())).map(|tag| view! {
                    <button class="update" data-ui="sidebar.update" on:click=move |_| app.show(View::Settings(Page::Updates))>
                        {format!("Update {tag}")}
                    </button>
                })}
            </nav>
            <ProjectDialog editing />
        </aside>
    }
}

fn project_group(
    app: AppState,
    project: Project,
    listed: Memo<Vec<Thread>>,
    editing: RwSignal<Option<Option<Project>>>,
    folded: RwSignal<BTreeSet<String>>,
) -> impl IntoView {
    let dir = project.dir.display().to_string();
    let id = project.id.clone();
    let open = {
        let id = id.clone();
        move || !folded.with(|folded| folded.contains(&id))
    };
    let fold_id = id.clone();
    let toggle = move |_| {
        folded.update(|folded| {
            if !folded.remove(&fold_id) {
                folded.insert(fold_id.clone());
            }
        })
    };
    let (shown, expanded) = (open.clone(), open.clone());
    let label = format!("Chats of {}", project.name);
    let selected = {
        let id = id.clone();
        move || app.project.get().as_deref() == Some(id.as_str())
    };
    let chats = move || {
        listed
            .get()
            .into_iter()
            .filter(|t| t.project.as_deref() == Some(dir.as_str()))
            .collect::<Vec<_>>()
    };
    let (new_id, edit_project) = (id.clone(), project.clone());
    view! {
        <div class="project" class:selected=selected>
            <div class="project-head">
                <button class="icon fold" aria-label=label aria-expanded=move || expanded().to_string()
                    title=move || if open() { "Collapse" } else { "Expand" } data-ui="sidebar.fold_project" on:click=toggle>
                    <Icon name=IconName::ChevronDown />
                </button>
                <button class="project-name" title=project.description.clone()
                    data-ui="sidebar.open_project" on:click=move |_| { app.project.set(Some(id.clone())); crate::pages::project::open(id.clone()); }>
                    {project.name.clone()}
                </button>
                <button class="icon tool" title="New chat here" aria-label="New chat here"
                    data-ui="sidebar.project_new_chat" on:click=move |_| app.new_chat(Some(new_id.clone()))>
                    <Icon name=IconName::Plus />
                </button>
                <button class="icon tool" title="Edit project" aria-label="Edit project"
                    data-ui="sidebar.edit_project" on:click=move |_| editing.set(Some(Some(edit_project.clone())))>
                    <Icon name=IconName::Pencil />
                </button>
            </div>
            <Show when=shown>
                <For each=chats.clone() key=|t| (t.id.clone(), chat_title(t), t.unread) let:thread>
                    <ChatRow thread />
                </For>
            </Show>
        </div>
    }
}

#[component]
fn ChatRow(thread: Thread) -> impl IntoView {
    let app = state();
    let id = thread.id.clone();
    let active = {
        let id = id.clone();
        move || app.view.get() == View::Chat(Some(id.clone()))
    };
    let current = active.clone();
    let working = {
        let id = id.clone();
        move || {
            app.chat(&id)
                .is_some_and(|chat| chat.with(|c| c.working || c.agents_working))
        }
    };
    let title = chat_title(&thread);
    let (open_id, archive_id) = (id.clone(), id.clone());
    let (temporary, archive_title) = (thread.temporary, title.clone());
    let unread = thread.unread;
    let lit = {
        let working = working.clone();
        move || unread && !working()
    };
    view! {
        <div class="chat-row" class:active=active class:unread=unread>
            <button class="chat-title" aria-current=move || current().then_some("page")
                data-ui="sidebar.open_chat" on:click=move |_| app.open_chat(open_id.clone())>
                {title}
            </button>
            <super::chat_pulls::ChatPulls id=thread.id.clone() />
            <Show when=working><span class="spinner" title="working"></span></Show>
            <Show when=lit><span class="unread-dot" title="unread"></span></Show>
            // A temporary chat is never archived: it goes when the core stops.
            {(!temporary).then(|| view! {
                <button class="icon hover" title="Archive chat" aria-label="Archive chat" data-ui="sidebar.archive_chat" on:click=move |_| {
                    crate::pages::archive::archive_chat(archive_id.clone(), archive_title.clone())
                }><Icon name=IconName::Archive /></button>
            })}
            <button class="icon hover" title="Delete chat" aria-label="Delete chat" data-ui="sidebar.delete_chat" on:click=move |_| {
                let id = id.clone();
                if confirm("Delete this chat for good?") {
                    let doomed = id.clone();
                    run(async move { api::delete_thread(&doomed).await }, move |()| {
                        app.chats.update(|chats| { chats.remove(&id); });
                        app.drop_draft(&id);
                        app.refresh();
                        if app.view.get_untracked() == View::Chat(Some(id.clone())) {
                            app.show(View::Chat(None));
                        }
                    });
                }
            }><Icon name=IconName::Delete /></button>
        </div>
    }
}

#[component]
fn NavButton(label: &'static str, ui: &'static str, target: View) -> impl IntoView {
    let app = state();
    let same = {
        let target = target.clone();
        move || std::mem::discriminant(&app.view.get()) == std::mem::discriminant(&target)
    };
    view! {
        <button class="nav-item" class:active=same.clone() aria-current=move || same().then_some("page")
            data-ui=ui on:click=move |_| app.show(target.clone())>
            {label}
        </button>
    }
}
