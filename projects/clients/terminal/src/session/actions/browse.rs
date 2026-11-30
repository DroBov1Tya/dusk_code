//! /files with the core: the project's folders, the files this chat changed, the outputs
//! the agents wrote, a text file read into the viewer, and an output deleted.

use std::path::Path;

use anyhow::{Result, bail};
use dusk_core::client::Client;
use dusk_protocol::project::{MAX_PREVIEW_BYTES, OutputKind};

use super::projects::here;
use crate::app::{App, FilesAction, FilesTab, FilesView, Panel, Viewer};

pub async fn apply(client: &Client, app: &mut App, action: FilesAction) {
    let projects = client.projects();
    let result: Result<()> = async {
        match action {
            FilesAction::Open => {
                let mut view = FilesView::default();
                match here(client).await? {
                    Some(project) => {
                        // A chat on a branch of its own works in its worktree.
                        let root = app
                            .branch
                            .as_ref()
                            .map_or_else(|| project.dir.clone(), |own| own.dir.clone());
                        view.root = Some(root);
                        view.entries = projects.files(&project.id, "").await?;
                        view.project_id = Some(project.id);
                    }
                    None => {
                        view.note = Some(Err(
                            "this folder is not a saved project; /projects adds it".into(),
                        ));
                    }
                }
                app.panel = Some(Panel::Files(Box::new(view)));
            }
            FilesAction::Folder(folder) => {
                let Some(id) = files_view(app).and_then(|view| view.project_id.clone()) else {
                    bail!("this folder is not a saved project; /projects adds it");
                };
                let entries = projects.files(&id, &folder).await?;
                if let Some(view) = files_view(app) {
                    view.entries = entries;
                    view.folder = folder;
                    view.selected = 0;
                    view.tab = FilesTab::Project;
                }
            }
            FilesAction::Changed => {
                let Some(thread_id) = app.thread_id.clone() else {
                    bail!("no chat yet: send a message first");
                };
                let changed = client.work().changed_files(&thread_id).await?;
                if let Some(view) = files_view(app) {
                    view.changed = changed;
                    view.selected = 0;
                }
            }
            FilesAction::Outputs => {
                let outputs = projects.outputs().await?;
                if let Some(view) = files_view(app) {
                    view.outputs = outputs;
                    view.selected = view.selected.min(view.outputs.len().saturating_sub(1));
                }
            }
            FilesAction::Read(path) => {
                let file = projects.read_file(path.clone()).await?;
                show(app, Viewer::new(title(&path), Some(file.text)));
            }
            FilesAction::ReadOutput(path) => {
                let kind = files_view(app).and_then(|view| {
                    view.outputs
                        .iter()
                        .find(|output| output.path == path)
                        .map(|output| (output.kind, output.bytes))
                });
                let viewer = match kind {
                    Some((OutputKind::Text, bytes)) if bytes <= MAX_PREVIEW_BYTES => {
                        let text = projects.read_output(path.clone()).await?;
                        Viewer::new(title(&path), Some(text))
                    }
                    _ => Viewer::new(title(&path), None),
                };
                show(app, viewer);
            }
            FilesAction::DeleteOutput(path) => {
                projects.delete_output(path.clone()).await?;
                let outputs = projects.outputs().await?;
                if let Some(view) = files_view(app) {
                    view.outputs = outputs;
                    view.selected = view.selected.min(view.outputs.len().saturating_sub(1));
                    view.note = Some(Ok(format!("{} deleted", title(&path))));
                }
            }
        }
        Ok(())
    }
    .await;
    if let Err(error) = result {
        let text = format!("{error:#}");
        match files_view(app) {
            Some(view) => view.note = Some(Err(text)),
            None => app.error(text),
        }
    }
}

fn files_view(app: &mut App) -> Option<&mut FilesView> {
    match &mut app.panel {
        Some(Panel::Files(view)) => Some(view),
        _ => None,
    }
}

fn show(app: &mut App, viewer: Viewer) {
    if let Some(view) = files_view(app) {
        view.viewer = Some(viewer);
        view.note = None;
    }
}

fn title(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.display().to_string(), |name| {
            name.to_string_lossy().into_owned()
        })
}
