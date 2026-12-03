//! The left column: new chat, search, projects with their chats, and the pages.

use crate::{
    api,
    pages::{customize::Tab, project::ProjectDialog, settings::Page},
    state::{AppState, View, state},
    ui::{Icon, IconName, confirm, run},
};
use dusk_protocol::{project::Project, thread::Thread};
use leptos::prelude::*;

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
    view! {
        <aside class="sidebar">
            <button class="new-chat" on:click=move |_| app.new_chat(app.project.get_untracked())>
                <Icon name=IconName::Plus />"New chat"
            </button>
            <button class="temporary-chat" title="Kept in memory only; gone when duskcode stops" on:click=move |_| app.new_temporary_chat()>
                <Icon name=IconName::Temporary />"Temporary chat"
            </button>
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
                    <button class="icon" title="Add a project" aria-label="Add a project" on:click=move |_| editing.set(Some(None))>
                        <Icon name=IconName::Plus />
                    </button>
                </div>
                <Show when=move || app.projects.with(|p| p.is_empty())><p class="sidebar-empty">"Add a project to keep its chats together."</p></Show>
                <For each=move || app.projects.get() key=|p| p.id.clone() let:project>
                    {project_group(app, project, listed, editing)}
                </For>
                <div class="group-head"><span>"Chats"</span></div>
                <Show when=move || listed.with(|t| t.is_empty())><p class="sidebar-empty">{move || if search.get().is_empty() { "Your chats will appear here." } else { "No matching chats." }}</p></Show>
                <For each=loose key=|t| (t.id.clone(), chat_title(t), t.unread) let:thread>
                    <ChatRow thread />
                </For>
            </div>
            <nav class="nav" aria-label="Workspace and account">
                <div class="sidebar-destinations">
                    <NavButton label="Scheduled tasks" target=View::Schedules />
                    <NavButton label="Customize" target=View::Customize(Tab::Agents) />
                    <NavButton label="Artifacts" target=View::Artifacts />
                    <NavButton label="Archive" target=View::Archive />
                    <NavButton label="Settings" target=View::Settings(Page::Appearance) />
                </div>
                <button class="nav-item" on:click=move |_| leptos::task::spawn_local(async {
                    crate::auth::sign_out().await;
                    if let Some(window) = web_sys::window() {
                        let _ = window.location().reload();
                    }
                })>"Sign out"</button>
                {move || app.status.with(|s| s.as_ref().and_then(|s| s.available_update.clone())).map(|tag| view! {
                    <button class="update" on:click=move |_| app.show(View::Settings(Page::Updates))>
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
) -> impl IntoView {
    let dir = project.dir.display().to_string();
    let id = project.id.clone();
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
    let (new_id, graph_id, edit_project) = (id.clone(), id.clone(), project.clone());
    view! {
        <div class="project" class:selected=selected>
            <div class="project-head">
                <button class="project-name" title=project.description.clone()
                    on:click=move |_| { app.project.set(Some(id.clone())); crate::pages::project::open(id.clone()); }>
                    {project.name.clone()}
                </button>
                <button class="icon" title="Project graph" aria-label="Project graph"
                    on:click={let id = graph_id.clone(); move |_| { app.project.set(Some(id.clone())); crate::pages::graph::open(id.clone()); }}>
                    <Icon name=IconName::Map />
                </button>
                <button class="icon" title="New chat here" aria-label="New chat here"
                    on:click=move |_| app.new_chat(Some(new_id.clone()))>
                    <Icon name=IconName::Plus />
                </button>
                <button class="icon" title="Edit project" aria-label="Edit project"
                    on:click=move |_| editing.set(Some(Some(edit_project.clone())))>
                    <Icon name=IconName::Ellipsis />
                </button>
            </div>
            <For each=chats key=|t| (t.id.clone(), chat_title(t), t.unread) let:thread>
                <ChatRow thread />
            </For>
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
                on:click=move |_| app.open_chat(open_id.clone())>
                {title}
            </button>
            <super::chat_pulls::ChatPulls id=thread.id.clone() />
            <Show when=working><span class="spinner" title="working"></span></Show>
            <Show when=lit><span class="unread-dot" title="unread"></span></Show>
            // A temporary chat is never archived: it goes when the core stops.
            {(!temporary).then(|| view! {
                <button class="icon hover" title="Archive chat" aria-label="Archive chat" on:click=move |_| {
                    crate::pages::archive::archive_chat(archive_id.clone(), archive_title.clone())
                }><Icon name=IconName::Archive /></button>
            })}
            <button class="icon hover" title="Delete chat" aria-label="Delete chat" on:click=move |_| {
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
fn NavButton(label: &'static str, target: View) -> impl IntoView {
    let app = state();
    let same = {
        let target = target.clone();
        move || std::mem::discriminant(&app.view.get()) == std::mem::discriminant(&target)
    };
    view! {
        <button class="nav-item" class:active=same.clone() aria-current=move || same().then_some("page")
            on:click=move |_| app.show(target.clone())>
            {label}
        </button>
    }
}
