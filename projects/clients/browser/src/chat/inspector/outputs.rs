//! The Outputs tab: the files the chat and its agents created that are still there,
//! newest first, each by name and folder, with its path to copy.

use crate::{api, ui::run};
use dusk_protocol::project::OutputFile;
use leptos::prelude::*;

#[component]
pub fn OutputsTab(id: String) -> impl IntoView {
    let files = RwSignal::new(Vec::<OutputFile>::new());
    let load = move || {
        let id = id.clone();
        run(async move { api::chat_outputs(&id).await }, move |list| {
            files.set(list)
        });
    };
    load();
    view! {
        <div class="outputs">
            <button class="ghost" data-ui="inspector.refresh_outputs" on:click=move |_| load()>"Refresh"</button>
            <Show when=move || !files.with(Vec::is_empty) fallback=|| view! { <p class="muted">"Files the agent creates appear here."</p> }>
                <ul class="files">
                    {move || files.get().into_iter().map(|file| {
                        let path = file.path.display().to_string();
                        let (name, folder) = match path.rsplit_once('/') {
                            Some((folder, name)) => (name.to_owned(), folder.to_owned()),
                            None => (path.clone(), String::new()),
                        };
                        let copied = path.clone();
                        view! {
                            <li class="output">
                                <div class="output-text" title=path.clone()>
                                    <div class="job-name">{name}</div>
                                    <div class="muted output-folder">{folder}</div>
                                </div>
                                <button class="ghost" title="Copy the file's path" data-ui="inspector.copy_output" on:click=move |_| crate::chat::blocks::copy(&copied)>"Copy path"</button>
                            </li>
                        }
                    }).collect_view()}
                </ul>
            </Show>
        </div>
    }
}
