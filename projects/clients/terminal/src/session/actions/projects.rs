//! /projects with the core: the list with chat counts, switching this session's folder,
//! adding or changing a project with its variables, and deleting one after its question.

use std::{collections::HashMap, path::Path};

use anyhow::{Context, Result};
use dusk_core::client::Client;
use dusk_protocol::{client::Command, project::Project};

use crate::app::{App, Panel, ProjectAction, ProjectForm, ProjectRow, ProjectsView, Tone};
use crate::session::{answers::answer, thread::OpenThread};

pub async fn apply(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    action: ProjectAction,
) {
    let projects = client.projects();
    let result: Result<()> = async {
        match action {
            ProjectAction::Open => {
                app.panel = Some(Panel::Projects(Box::default()));
                reload(client, app).await?;
            }
            ProjectAction::Switch(id) => {
                let project = find(client, &id).await?;
                switch(client, app, open, &project).await?;
            }
            ProjectAction::Edit(id) => {
                let project = find(client, &id).await?;
                let vars = projects.env(&id).await?;
                if let Some(view) = projects_view(app) {
                    view.form = Some(ProjectForm::editing(&project, vars));
                }
            }
            ProjectAction::Save {
                id,
                name,
                dir,
                description,
                vars,
            } => {
                let dir = dusk_core::app::expand_home(dir.trim());
                let added = id.is_none();
                let project = projects.save(id, name, description, dir).await?;
                // Saved: the form closes, so a variable refused below cannot save the
                // project twice; the note says which.
                if let Some(view) = projects_view(app) {
                    view.form = None;
                    let what = if added { "added" } else { "saved" };
                    view.note = Some(Ok(format!("{} {what}", project.name)));
                }
                reload(client, app).await?;
                for (name, value) in vars {
                    projects
                        .set_env(&project.id, &name, &value)
                        .await
                        .with_context(|| format!("{} is saved, but not {name}", project.name))?;
                }
                if let Some(view) = projects_view(app)
                    && let Some(at) = view
                        .projects
                        .iter()
                        .position(|r| r.project.id == project.id)
                {
                    view.selected = at;
                }
            }
            ProjectAction::SetEnv { id, name, value } => {
                let names = projects.set_env(&id, &name, &value).await?;
                form_vars(app, names, format!("{name} set"));
            }
            ProjectAction::RemoveEnv { id, name } => {
                let names = projects.remove_env(&id, &name).await?;
                form_vars(app, names, format!("{name} removed"));
            }
            ProjectAction::Archive(id) => {
                // The chat on screen stops with its project; a new one takes its place.
                let dir = find(client, &id).await?.dir.to_string_lossy().into_owned();
                let shown = match &app.thread_id {
                    Some(thread_id) => (client.threads().list().await?.iter())
                        .any(|t| t.id == *thread_id && t.project.as_deref() == Some(dir.as_str())),
                    None => false,
                };
                let effect = projects.archive_effect(&id).await?;
                // Something runs in it: said first, and a second `x` is the yes.
                if !effect.is_empty()
                    && let Some(view) = projects_view(app)
                    && view.archiving.as_deref() != Some(id.as_str())
                {
                    view.archiving = Some(id);
                    view.note = Some(Ok(format!(
                        "This stops {}; x again archives the project",
                        effect.words()
                    )));
                    return Ok(());
                }
                projects.archive(&id, true).await?;
                if shown {
                    crate::session::thread::close(client, open.take()).await;
                    let panel = app.panel.take();
                    app.open(None, None, &[]);
                    app.panel = panel;
                }
                if let Some(view) = projects_view(app) {
                    view.note = Some(Ok(match effect.is_empty() {
                        true => "Archived with its chats; u restores it".into(),
                        false => format!(
                            "Archived with its chats; stopped {}. u restores it",
                            effect.words()
                        ),
                    }));
                }
                reload(client, app).await?;
            }
            ProjectAction::Unarchive(id) => {
                projects.archive(&id, false).await?;
                if let Some(view) = projects_view(app) {
                    view.note = Some(Ok("Restored with its chats".into()));
                }
                reload(client, app).await?;
            }
            ProjectAction::AskRemove(id) => {
                let removal = projects.removal(&id).await?;
                if let Some(view) = projects_view(app) {
                    view.removing = Some((id, removal));
                }
            }
            ProjectAction::Remove(id) => {
                projects.remove(&id).await?;
                if let Some(view) = projects_view(app) {
                    view.note = Some(Ok("Project deleted; its folder stays".into()));
                }
                reload(client, app).await?;
            }
        }
        Ok(())
    }
    .await;
    if let Err(error) = result {
        let text = format!("{error:#}");
        match projects_view(app) {
            Some(view) => match &mut view.form {
                Some(form) => form.error = Some(text),
                None => view.note = Some(Err(text)),
            },
            None => app.error(text),
        }
    }
}

fn projects_view(app: &mut App) -> Option<&mut ProjectsView> {
    match &mut app.panel {
        Some(Panel::Projects(view)) => Some(view),
        _ => None,
    }
}

fn form_vars(app: &mut App, names: Vec<String>, note: String) {
    if let Some(view) = projects_view(app)
        && let Some(form) = &mut view.form
    {
        form.vars = names;
        form.error = None;
        view.note = Some(Ok(note));
    }
}

/// Reads the projects and counts each one's chats into the open panel.
async fn reload(client: &Client, app: &mut App) -> Result<()> {
    let projects = client.projects().list().await?;
    let archived = client.projects().archived().await?.projects;
    let threads = client.threads().list().await?;
    let mut chats: HashMap<String, usize> = HashMap::new();
    for thread in threads.iter().filter(|t| t.parent_thread_id.is_none()) {
        if let Some(dir) = &thread.project {
            *chats.entry(dir.clone()).or_default() += 1;
        }
    }
    let here = std::env::current_dir()
        .and_then(|dir| dir.canonicalize())
        .ok()
        .and_then(|dir| containing(&projects, &dir).map(|project| project.id.clone()));
    let rows: Vec<ProjectRow> = projects
        .into_iter()
        .map(|project| ProjectRow {
            chats: chats
                .get(&project.dir.to_string_lossy().into_owned())
                .copied()
                .unwrap_or(0),
            project,
        })
        .collect();
    if let Some(view) = projects_view(app) {
        view.selected = view
            .selected
            .min((rows.len() + archived.len()).saturating_sub(1));
        view.projects = rows;
        view.archived = archived;
        view.here = here;
        view.removing = None;
    }
    Ok(())
}

async fn find(client: &Client, id: &str) -> Result<Project> {
    client
        .projects()
        .list()
        .await?
        .into_iter()
        .find(|project| project.id == id)
        .context("no such project")
}

/// New chats start in the project's folder from now on: the session moves there and a
/// new chat opens in this tab. Other tabs keep their chats.
async fn switch(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    project: &Project,
) -> Result<()> {
    std::env::set_current_dir(&project.dir)
        .with_context(|| format!("cannot work in {}", project.dir.display()))?;
    app.folder = project.dir.file_name().map_or_else(
        || project.name.clone(),
        |name| name.to_string_lossy().into_owned(),
    );
    answer(client, app, open, Command::New).await;
    app.transcript.notice(
        format!(
            "New chats start in {} ({})",
            project.name,
            project.dir.display()
        ),
        Tone::Info,
    );
    Ok(())
}

/// The saved project whose folder holds `dir`, the deepest when they nest.
pub fn containing<'a>(projects: &'a [Project], dir: &Path) -> Option<&'a Project> {
    projects
        .iter()
        .filter(|project| dir.starts_with(&project.dir))
        .max_by_key(|project| project.dir.components().count())
}

/// The saved project this session's folder is in, if any.
pub async fn here(client: &Client) -> Result<Option<Project>> {
    let dir = std::env::current_dir()?.canonicalize()?;
    let projects = client.projects().list().await?;
    Ok(containing(&projects, &dir).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(id: &str, dir: &str) -> Project {
        Project {
            id: id.into(),
            name: id.into(),
            description: String::new(),
            dir: dir.into(),
            created_at: 0,
        }
    }

    #[test]
    fn the_deepest_project_holding_a_folder_is_its_own() {
        let projects = vec![project("outer", "/w"), project("inner", "/w/app")];
        let found = |dir: &str| containing(&projects, Path::new(dir)).map(|p| p.id.as_str());
        assert_eq!(found("/w/app/src"), Some("inner"));
        assert_eq!(found("/w/other"), Some("outer"));
        assert_eq!(found("/wx"), None, "a prefix of the name is not the folder");
        assert_eq!(found("/elsewhere"), None);
    }
}
