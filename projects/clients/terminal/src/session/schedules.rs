//! The timetable from the terminal: listing, adding in the project of this folder or
//! with the form in any project, changing one, running now, switching on or off,
//! removing; and the report of the tasks that ran while the user was away.

use std::{path::PathBuf, sync::OnceLock};

use anyhow::{Context, Result};
use dusk_core::client::Client;
use dusk_protocol::{
    project::{Schedule, ScheduleDraft},
    system::now_ms,
};

use crate::app::{App, AwayView, Panel, ScheduleEditor, schedule::ScheduleAction};

/// Where "got it" is kept: the moment up to which the runs were seen, in Unix
/// milliseconds. The file is the client's own, beside the saved tabs.
static SEEN_FILE: OnceLock<PathBuf> = OnceLock::new();

pub async fn apply(client: &Client, app: &mut App, action: ScheduleAction) {
    let projects = client.projects();
    let result: Result<Option<Vec<Schedule>>> = async {
        Ok(match action {
            ScheduleAction::Open => Some(projects.schedules().await?),
            ScheduleAction::Add { repeat, prompt } => {
                let project_id = this_project(client).await?;
                let tasks = projects
                    .save_schedule(ScheduleDraft {
                        id: None,
                        project_id,
                        prompt,
                        repeat,
                        enabled: true,
                        model: None,
                    })
                    .await?;
                app.flash = Some("Task scheduled; /schedules lists them".into());
                Some(tasks)
            }
            ScheduleAction::Run(id) => {
                projects.run_schedule(id).await?;
                app.flash = Some("The task runs now in a new chat; /resume shows it".into());
                Some(projects.schedules().await?)
            }
            ScheduleAction::Delete(id) => Some(projects.delete_schedule(id).await?),
            ScheduleAction::Toggle { id, on } => {
                let tasks = projects.schedules().await?;
                let task = tasks
                    .into_iter()
                    .find(|t| t.id == id)
                    .context("no such task")?;
                Some(
                    projects
                        .save_schedule(ScheduleDraft {
                            id: Some(task.id),
                            project_id: task.project_id,
                            prompt: task.prompt,
                            repeat: task.repeat,
                            enabled: on,
                            model: task.model,
                        })
                        .await?,
                )
            }
            ScheduleAction::New => {
                let names = project_names(client).await?;
                // Without this folder's project the form starts at No project.
                let here = match super::actions::here(client).await {
                    Ok(here) => here,
                    Err(error) => {
                        tracing::warn!("cannot tell this folder's project: {error:#}");
                        None
                    }
                };
                let editor = ScheduleEditor::new(names, here.as_ref().map(|p| p.id.as_str()));
                app.panel = Some(Panel::ScheduleEdit(Box::new(editor)));
                None
            }
            ScheduleAction::Edit(id) => {
                let task = projects
                    .schedules()
                    .await?
                    .into_iter()
                    .find(|t| t.id == id)
                    .context("no such task")?;
                let editor = ScheduleEditor::editing(project_names(client).await?, &task);
                app.panel = Some(Panel::ScheduleEdit(Box::new(editor)));
                None
            }
            ScheduleAction::Save(draft) => {
                let added = draft.id.is_none();
                match projects.save_schedule(draft).await {
                    Ok(tasks) => {
                        app.flash = Some(
                            if added {
                                "Task scheduled"
                            } else {
                                "Task saved"
                            }
                            .into(),
                        );
                        app.panel = None;
                        Some(tasks)
                    }
                    // The form stays with what was typed, and says why.
                    Err(error) => {
                        if let Some(Panel::ScheduleEdit(editor)) = &mut app.panel {
                            editor.error = Some(format!("{error:#}"));
                        }
                        None
                    }
                }
            }
            ScheduleAction::Away => {
                let ran = ran_since(client, seen_until()).await?;
                if ran.is_empty() {
                    app.flash = Some("No task ran while you were away".into());
                } else {
                    app.panel = Some(Panel::Away(Box::new(AwayView {
                        ran,
                        selected: 0,
                        hits: Vec::new(),
                    })));
                }
                None
            }
            ScheduleAction::Seen => {
                keep_seen(now_ms())?;
                app.panel = None;
                None
            }
        })
    }
    .await;
    match result {
        Ok(Some(tasks)) => show(app, tasks),
        Ok(None) => {}
        Err(error) => app.error(format!("{error:#}")),
    }
}

/// At start: the tasks that ran since the user last said "got it", in their panel. A
/// first start only notes the moment, so old runs are not reported.
pub async fn away(client: &Client, app: &mut App, seen_file: PathBuf) {
    let _ = SEEN_FILE.set(seen_file);
    let until = seen_until();
    if until == 0 {
        if let Err(error) = keep_seen(now_ms()) {
            tracing::warn!("cannot keep when the scheduled runs were seen: {error:#}");
        }
        return;
    }
    match ran_since(client, until).await {
        Ok(ran) if ran.is_empty() => {}
        Ok(ran) => {
            app.panel = Some(Panel::Away(Box::new(AwayView {
                ran,
                selected: 0,
                hits: Vec::new(),
            })))
        }
        Err(error) => tracing::warn!("cannot read the scheduled runs: {error:#}"),
    }
}

/// When the runs were last seen; 0 when never or when the file cannot be read.
fn seen_until() -> i64 {
    let Some(path) = SEEN_FILE.get() else {
        return 0;
    };
    match std::fs::read_to_string(path) {
        Ok(text) => text.trim().parse().unwrap_or(0),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
        Err(error) => {
            tracing::warn!("cannot read when the scheduled runs were seen: {error}");
            0
        }
    }
}

fn keep_seen(until: i64) -> Result<()> {
    let path = SEEN_FILE.get().context("the client keeps no state here")?;
    let partial = path.with_extension("partial");
    std::fs::write(&partial, until.to_string())?;
    std::fs::rename(&partial, path)?;
    Ok(())
}

async fn ran_since(client: &Client, until: i64) -> Result<Vec<(Schedule, String)>> {
    let tasks = client.projects().schedules().await?;
    let names = project_names(client).await?;
    Ok(tasks
        .into_iter()
        .filter(|task| task.last_run_at.is_some_and(|at| at > until))
        .map(|task| {
            let name = names
                .iter()
                .find(|(id, _)| Some(id) == task.project_id.as_ref())
                .map_or_else(
                    || match task.project_id {
                        Some(_) => "a removed project".to_owned(),
                        None => crate::app::NO_PROJECT.to_owned(),
                    },
                    |(_, name)| name.clone(),
                );
            (task, name)
        })
        .collect())
}

async fn project_names(client: &Client) -> Result<Vec<(String, String)>> {
    Ok(client
        .projects()
        .list()
        .await?
        .into_iter()
        .map(|project| (project.id, project.name))
        .collect())
}

/// The saved project whose folder this terminal is in; a task runs only in one.
/// This folder's project; none outside a saved one, where the task runs without one.
async fn this_project(client: &Client) -> Result<Option<String>> {
    Ok(super::actions::here(client)
        .await?
        .map(|project| project.id))
}

fn show(app: &mut App, tasks: Vec<Schedule>) {
    let selected = match &app.panel {
        Some(Panel::Schedules { selected, .. }) => (*selected).min(tasks.len().saturating_sub(1)),
        _ => 0,
    };
    app.panel = Some(Panel::Schedules {
        tasks,
        selected,
        removing: false,
    });
}
