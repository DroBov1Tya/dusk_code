//! The archive, as the desktop app has it, simpler: projects and chats put away, newest
//! first, with a search, and Restore and Delete permanently on each. Nothing here runs.

use crate::{
    api,
    state::{AppState, View, state},
    ui::{confirm, run, when},
};
use dusk_protocol::project::{ArchivedChat, ArchivedProject};
use leptos::prelude::*;

/// Archives a chat from its row: it leaves the list at once.
pub fn archive_chat(id: String) {
    let app = state();
    app.threads.update(|threads| threads.retain(|t| t.id != id));
    let gone = id.clone();
    run(
        async move { api::archive_thread(&id, true).await },
        move |()| {
            if app.view.get_untracked() == View::Chat(Some(gone.clone())) {
                app.show(View::Chat(None));
            }
            app.chats.update(|chats| {
                chats.remove(&gone);
            });
            app.tell("Archived. It is in the Archive until you restore it.");
            app.refresh();
        },
    );
}

/// Archives a project with its chats; its folder is not touched.
pub fn archive_project(id: String, then: impl FnOnce() + 'static) {
    let app = state();
    run(
        async move { api::archive_project(&id, true).await },
        move |()| {
            app.tell("Project archived with its chats. It is in the Archive until you restore it.");
            app.refresh();
            then();
        },
    );
}

fn restore_chat(app: AppState, id: String) {
    // Dropped, so it is opened again as a chat that can be written to.
    app.chats.update(|chats| {
        chats.remove(&id);
    });
    let shown = app.view.get_untracked() == View::Chat(Some(id.clone()));
    let back = id.clone();
    run(
        async move { api::archive_thread(&id, false).await },
        move |()| {
            app.refresh();
            if shown {
                app.open_chat(back);
            }
        },
    );
}

fn restore_project(app: AppState, id: String) {
    // Its chats shown to read are opened again once they are back.
    let hidden = app.archive.with_untracked(|archive| {
        (archive.projects.iter())
            .find(|project| project.project.id == id)
            .map(|project| project.chats.clone())
            .unwrap_or_default()
    });
    app.chats
        .update(|chats| chats.retain(|chat, _| !hidden.contains(chat)));
    run(
        async move { api::archive_project(&id, false).await },
        move |()| app.refresh(),
    );
}

fn delete_chat(app: AppState, chat: &ArchivedChat) {
    let title = chat.title.clone().unwrap_or_else(|| "New chat".into());
    if !confirm(&format!(
        "Delete \"{title}\" for good? Its messages and files are erased. This cannot be undone."
    )) {
        return;
    }
    let id = chat.id.clone();
    run(async move { api::delete_thread(&id).await }, move |()| {
        app.refresh()
    });
}

/// Asks with the core's own summary of what goes, as deleting from the project does.
fn delete_project(app: AppState, id: String) {
    let asked = id.clone();
    run(
        async move { api::project_removal(&asked).await },
        move |removal| {
            if confirm(&removal.question()) {
                run(async move { api::remove_project(&id).await }, move |()| {
                    app.refresh()
                });
            }
        },
    );
}

/// In place of the composer while the shown chat is archived.
pub fn restore_bar(id: Option<String>) -> impl IntoView {
    let app = state();
    move || {
        let id = id.clone()?;
        let project = app.archive.with(|archive| {
            if !archive.hides(&id) {
                return None;
            }
            Some(
                archive
                    .projects
                    .iter()
                    .find(|project| project.chats.contains(&id))
                    .map(|project| (project.project.id.clone(), project.project.name.clone())),
            )
        })?;
        let line = match &project {
            Some((_, name)) => format!("This chat's project, {name}, is archived."),
            None => "This chat is archived.".to_owned(),
        };
        let restore = move |_| match project.clone() {
            Some((project, _)) => restore_project(app, project),
            None => restore_chat(app, id.clone()),
        };
        Some(view! {
            <div class="archive-bar">
                <span class="grow">{line}" Restore it to write here again."</span>
                <button class="primary" on:click=restore>"Restore"</button>
            </div>
        })
    }
}

fn keeps(query: &str, texts: &[Option<&str>]) -> bool {
    query.is_empty()
        || texts
            .iter()
            .flatten()
            .any(|text| text.to_lowercase().contains(query))
}

#[component]
pub fn ArchivePage() -> impl IntoView {
    let app = state();
    app.refresh();
    let search = RwSignal::new(String::new());
    let projects = move || {
        let query = search.get().trim().to_lowercase();
        app.archive.with(|archive| {
            (archive.projects.iter())
                .filter(|project| keeps(&query, &[Some(project.project.name.as_str())]))
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let chats = move || {
        let query = search.get().trim().to_lowercase();
        app.archive.with(|archive| {
            (archive.chats.iter())
                .filter(|chat| {
                    keeps(
                        &query,
                        &[chat.title.as_deref(), chat.project_name.as_deref()],
                    )
                })
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    view! {
        <div class="page archive">
            <div class="page-head">
                <div>
                    <h2>"Archive"</h2>
                    <p class="muted">"Projects and chats you put away. Nothing here runs; Restore puts one back where it was."</p>
                </div>
            </div>
            <input class="search" aria-label="Search the archive" placeholder="Search the archive"
                prop:value=move || search.get() on:input=move |ev| search.set(event_target_value(&ev)) />
            <Show when=move || app.archive.with(|archive| archive.is_empty())>
                <p class="muted">"Nothing is archived. Archive a chat from its row to put it away without deleting it."</p>
            </Show>
            <Show when=move || !projects().is_empty()>
                <h3 class="archive-head">"Projects"</h3>
                <div class="section">
                    {move || projects().into_iter().map(|project| project_row(app, project)).collect_view()}
                </div>
            </Show>
            <Show when=move || !chats().is_empty()>
                <h3 class="archive-head">"Chats"</h3>
                {move || groups(chats()).into_iter().map(|(name, group)| view! {
                    <p class="muted archive-group">{name}</p>
                    <div class="section">
                        {group.into_iter().map(|chat| chat_row(app, chat)).collect_view()}
                    </div>
                }).collect_view()}
            </Show>
        </div>
    }
}

/// The chats under the name of their project, newest first; those of no project last.
fn groups(chats: Vec<ArchivedChat>) -> Vec<(String, Vec<ArchivedChat>)> {
    let mut groups: Vec<(Option<String>, Vec<ArchivedChat>)> = Vec::new();
    for chat in chats {
        match groups
            .iter_mut()
            .find(|(name, _)| *name == chat.project_name)
        {
            Some((_, group)) => group.push(chat),
            None => groups.push((chat.project_name.clone(), vec![chat])),
        }
    }
    groups.sort_by_key(|(name, _)| name.is_none());
    groups
        .into_iter()
        .map(|(name, group)| (name.unwrap_or_else(|| "No project".into()), group))
        .collect()
}

fn project_row(app: AppState, archived: ArchivedProject) -> impl IntoView {
    let mut hint = vec![dusk_protocol::thread::plural(archived.chats.len(), "chat")];
    if archived.schedules > 0 {
        hint.push(format!(
            "{} paused",
            dusk_protocol::thread::plural(archived.schedules, "scheduled task")
        ));
    }
    hint.push(format!("archived {}", when(archived.archived_at / 1000)));
    let (restore, delete) = (archived.project.id.clone(), archived.project.id.clone());
    view! {
        <div class="row">
            <div class="row-text grow">
                <div class="tile-name">{archived.project.name.clone()}</div>
                <div class="row-hint">{hint.join(" · ")}</div>
            </div>
            <div class="row-control">
                <button class="ghost" on:click=move |_| restore_project(app, restore.clone())>"Restore"</button>
                <button class="ghost danger" on:click=move |_| delete_project(app, delete.clone())>"Delete permanently"</button>
            </div>
        </div>
    }
}

fn chat_row(app: AppState, chat: ArchivedChat) -> impl IntoView {
    let hint = format!(
        "{} · archived {}",
        dusk_protocol::thread::plural(chat.messages, "message"),
        when(chat.archived_at / 1000)
    );
    let title = chat.title.clone().unwrap_or_else(|| "New chat".into());
    let (open, restore) = (chat.id.clone(), chat.id.clone());
    view! {
        <div class="row">
            <div class="row-text grow clickable" title="Read it" on:click=move |_| app.open_chat(open.clone())>
                <div class="tile-name">{title}</div>
                <div class="row-hint">{hint}</div>
            </div>
            <div class="row-control">
                <button class="ghost" on:click=move |_| restore_chat(app, restore.clone())>"Restore"</button>
                <button class="ghost danger" on:click=move |_| delete_chat(app, &chat)>"Delete permanently"</button>
            </div>
        </div>
    }
}
