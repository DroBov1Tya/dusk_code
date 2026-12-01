//! /diff with the core: the changes of the chat's folder and, when that folder is a saved
//! project's own, git on it: stage, unstage, commit, discard, fetch, pull, push and
//! branches. What git says, or why it refused, stays in the panel.

use anyhow::Result;
use dusk_core::client::Client;
use dusk_protocol::{
    client::GitRequest,
    project::{FileDiff, GitOutcome},
};

use super::projects::here;
use crate::app::{App, DiffView, GitAction, GitBar, GitProject, Panel};

pub async fn apply(client: &Client, app: &mut App, action: GitAction) {
    match action {
        GitAction::Open => open(client, app).await,
        GitAction::Run(request) => {
            let Some(project) = project(app) else {
                return;
            };
            let commit = matches!(request, GitRequest::Commit { .. });
            let result = client.projects().repository(&project.id, request).await;
            let note = said(result);
            if commit
                && note.is_ok()
                && let Some(bar) = bar(app)
            {
                bar.line = None;
            }
            refresh(client, app, &project, note).await;
        }
        GitAction::Switch(branch) => {
            let Some(project) = project(app) else {
                return;
            };
            let note = match client.projects().switch_branch(&project.id, &branch).await {
                Ok(()) => Ok(format!("On {branch}")),
                Err(error) => Err(format!("{error:#}")),
            };
            refresh(client, app, &project, note).await;
        }
    }
}

/// What git said in one line, conflicts first.
fn said(result: Result<GitOutcome>) -> Result<String, String> {
    match result {
        Ok(outcome) if !outcome.conflicts.is_empty() => {
            Err(format!("conflicts in {}", outcome.conflicts.join(", ")))
        }
        Ok(outcome) => {
            let last = outcome.message.lines().last().unwrap_or_default().trim();
            Ok(if last.is_empty() {
                "Done".into()
            } else {
                last.into()
            })
        }
        Err(error) => Err(format!("{error:#}")),
    }
}

fn bar(app: &mut App) -> Option<&mut GitBar> {
    match &mut app.panel {
        Some(Panel::Diff(view)) => Some(&mut view.git),
        _ => None,
    }
}

fn project(app: &mut App) -> Option<GitProject> {
    bar(app).and_then(|bar| bar.project.clone())
}

/// Reads the changes and the repository again after a git request.
async fn refresh(
    client: &Client,
    app: &mut App,
    project: &GitProject,
    note: Result<String, String>,
) {
    let projects = client.projects();
    let files = projects.diff(&project.id, None).await;
    let info = projects.git(&project.id).await;
    let Some(Panel::Diff(view)) = &mut app.panel else {
        return;
    };
    view.git.note = Some(note);
    match files {
        Ok(files) => {
            view.selected = view.selected.min(files.len().saturating_sub(1));
            view.files = files;
            if view.files.is_empty() {
                view.open = false;
            }
        }
        Err(error) => view.git.note = Some(Err(format!("{error:#}"))),
    }
    match info {
        Ok(info) => view.git.info = Some(info),
        Err(error) => view.git.note = Some(Err(format!("{error:#}"))),
    }
}

/// Opens the panel: a saved project's folder shows its own changes with git on them; a
/// chat elsewhere, or on a branch of its own, shows its folder's changes only.
async fn open(client: &Client, app: &mut App) {
    let mut git = GitBar::default();
    let found = match &app.branch {
        Some(own) => {
            git.why = Some(format!(
                "this chat works on {} in its own worktree; git actions work in the \
                 project's folder",
                own.branch
            ));
            Ok(None)
        }
        None => here(client).await,
    };
    let found = found.unwrap_or_else(|error| {
        git.why = Some(format!("cannot tell this folder's project: {error:#}"));
        None
    });
    let files: Result<Vec<FileDiff>> = match found {
        Some(project) => {
            let id = project.id.clone();
            git.project = Some(GitProject {
                id: id.clone(),
                dir: project.dir,
            });
            match client.projects().git(&id).await {
                Ok(info) => git.info = Some(info),
                Err(error) => git.note = Some(Err(format!("{error:#}"))),
            }
            client.projects().diff(&id, None).await
        }
        None => {
            if git.why.is_none() {
                git.why = Some("this folder is not a saved project; /projects adds it".into());
            }
            let Some(thread_id) = app.thread_id.clone() else {
                app.flash = Some("Send a message first; the changes belong to a chat".into());
                return;
            };
            client.work().diff(&thread_id, None).await
        }
    };
    match files {
        Ok(files) if files.is_empty() && git.project.is_none() => {
            app.flash = Some("No changes: the folder matches the last commit".into())
        }
        Ok(files) => {
            if files.is_empty() {
                git.note = Some(Ok("No changes: the folder matches the last commit".into()));
            }
            app.panel = Some(Panel::Diff(DiffView {
                files,
                selected: 0,
                open: false,
                scroll: 0,
                git,
            }))
        }
        Err(error) => app.error(format!("cannot read the changes: {error:#}")),
    }
}
