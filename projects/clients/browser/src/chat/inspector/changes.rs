//! The Changes tab: the branches the chat works on with their lines and files, its pull
//! requests, and the files its commands changed, each with its diff.

use crate::{api, pages::review::DiffView, ui::run};
use dusk_protocol::{
    project::{Change, ChangeKind, ChatChanges, FileDiff},
    thread::plural,
};
use leptos::prelude::*;

pub fn change_mark(kind: ChangeKind) -> &'static str {
    match kind {
        ChangeKind::Added => "A",
        ChangeKind::Modified => "M",
        ChangeKind::Deleted => "D",
        ChangeKind::Renamed => "R",
        ChangeKind::Untracked => "?",
        ChangeKind::Conflicted => "!",
    }
}

#[component]
pub fn ChangesTab(id: String) -> impl IntoView {
    let changes = RwSignal::new(Vec::<Change>::new());
    let diff = RwSignal::new(Vec::<FileDiff>::new());
    let thread = id.clone();
    let load = move || {
        let thread = thread.clone();
        run(
            async move { api::changed_files(&thread).await },
            move |list| changes.set(list),
        );
    };
    load();
    let show = {
        let id = id.clone();
        move |path: Option<String>| {
            let id = id.clone();
            run(
                async move { api::chat_diff(&id, path).await },
                move |files| diff.set(files),
            );
        }
    };
    let show_all = show.clone();
    // The branches the chat and its agents work on, and their pull requests.
    let branches = RwSignal::new(ChatChanges::default());
    let thread = id.clone();
    let load_branches = move || {
        let thread = thread.clone();
        run(
            async move { api::chat_changes(&thread).await },
            move |changes| branches.set(changes),
        );
    };
    load_branches();
    let load = move || {
        load();
        load_branches();
    };
    view! {
        <div class="changes">
            {move || branches.with(|changes| (!changes.branches.is_empty()).then(|| view! {
                <ul class="branches">
                    {changes.branches.iter().map(|branch| {
                        let name = branch.branch.clone().unwrap_or_else(|| "detached".to_owned());
                        let place = match &branch.base {
                            Some(base) => format!("from {base}"),
                            None => "the chat's folder".to_owned(),
                        };
                        let stat = branch.stat;
                        view! {
                            <li title=branch.dir.display().to_string()>
                                <span class="branch-name">{name}</span>
                                <span class="muted">{place}</span>
                                <span class="grow"></span>
                                <span class="add">{format!("+{}", stat.added)}</span>
                                <span class="del">{format!("\u{2212}{}", stat.removed)}</span>
                                <span class="muted">{plural(stat.files, "file")}</span>
                            </li>
                        }
                    }).collect_view()}
                </ul>
            }))}
            {move || branches.with(|changes| (!changes.pulls.is_empty()).then(|| view! {
                <ul class="pulls">
                    {changes.pulls.iter().map(|kept| match &kept.pull {
                        Some(pull) => crate::pages::project::pull_row(&kept.repository, pull).into_any(),
                        None => view! {
                            <li><span class="muted">{format!("{} #{}", kept.repository, kept.number)}</span><span class="muted">"State unknown"</span></li>
                        }.into_any(),
                    }).collect_view()}
                </ul>
            }))}
            <div class="row-actions">
                <button class="ghost" data-ui="inspector.refresh_changes" on:click=move |_| load()>"Refresh"</button>
                <button class="ghost" data-ui="inspector.all_changes" on:click=move |_| show_all(None)>"All changes"</button>
            </div>
            <ul class="files">
                {move || changes.get().into_iter().map(|change| {
                    let path = change.path.clone();
                    let show = show.clone();
                    view! {
                        <li><button class="file" data-ui="inspector.open_change" on:click=move |_| show(Some(path.clone()))>
                            <span class="mark">{change_mark(change.kind)}</span>{change.path.clone()}
                        </button></li>
                    }
                }).collect_view()}
            </ul>
            <DiffView files=diff />
        </div>
    }
}
