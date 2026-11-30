//! Actions on what a thread works on: its plan, changes, sources and jobs.

use dusk_core::client::Client;
use std::{sync::Arc, time::Duration};

use dusk_protocol::{
    client::Command,
    project::{PullStatus, PullSummary, ThreadPull},
    thread::SourceKind,
};

use crate::app::{
    App, DiffView, OverviewView, Panel, PasteEditor, SourceReader, WorkAction, WorkPanel,
    work::{LOG_PAGE, same_page},
};
use crate::session::{
    answers::answer,
    thread::{OpenThread, ensure_open},
};

pub async fn open_plan(client: &Client, app: &mut App) {
    let Some(thread_id) = app.thread_id.clone() else {
        app.flash = Some("Send a message first; the plan belongs to a chat".into());
        return;
    };
    match client.work().plan(&thread_id).await {
        Ok(plan) => {
            let text = plan.unwrap_or_default();
            app.panel = Some(Panel::Paste(PasteEditor::plan(text)));
        }
        Err(error) => app.error(format!("cannot read the plan: {error:#}")),
    }
}

/// Opens the Overview; the clock keeps it current while it is open.
pub async fn overview(client: &Client, app: &mut App) {
    let Some(thread_id) = app.thread_id.clone() else {
        app.flash = Some("Send a message first; the Overview belongs to a chat".into());
        return;
    };
    match crate::session::answers::read_overview(client, &thread_id).await {
        Ok((overview, context)) => {
            app.panel = Some(Panel::Overview(Box::new(OverviewView::new(
                overview, context,
            ))));
            app.overview_stale = true;
        }
        Err(error) => app.error(format!("cannot read the Overview: {error:#}")),
    }
}

/// Stops the chat's running team; its events move the plan, the clock reads the team.
pub async fn stop_team(client: &Client, app: &mut App) {
    let Some(thread_id) = app.thread_id.clone() else {
        return;
    };
    match client.work().stop_team(&thread_id).await {
        Ok(()) => {
            app.flash = Some("Team stopped; its tasks at work went back to open".into());
            app.overview_stale = true;
        }
        Err(error) => app.error(format!("cannot stop the team: {error:#}")),
    }
}

/// Retries failed tasks of the chat's plan in place; their own events move the plan.
pub async fn retry_tasks(client: &Client, app: &mut App, ids: Vec<String>) {
    let Some(thread_id) = app.thread_id.clone() else {
        return;
    };
    for task_id in &ids {
        if let Err(error) = client.work().retry_task(&thread_id, task_id).await {
            return app.error(format!("cannot retry the task: {error:#}"));
        }
    }
    app.flash = Some(match ids.len() {
        1 => "Retrying the failed task".into(),
        count => format!("Retrying {count} failed tasks"),
    });
    app.overview_stale = true;
}

/// Lets `at_once` members of the chat's running team work at once; a refusal stays under
/// the stepper.
pub async fn set_team_at_once(client: &Client, app: &mut App, at_once: u32) {
    let Some(thread_id) = app.thread_id.clone() else {
        return;
    };
    let result = client.work().set_team_at_once(&thread_id, at_once).await;
    let Some(Panel::Overview(view)) = &mut app.panel else {
        return;
    };
    match result {
        Ok(()) => {
            view.at_once = None;
            app.flash = Some(format!("{at_once} members at once"));
            app.overview_stale = true;
        }
        Err(error) => {
            if let Some(edit) = &mut view.at_once {
                edit.error = Some(format!("{error:#}"));
            }
        }
    }
}

pub async fn save_plan(client: &Client, app: &mut App, text: String) {
    if let Some(thread_id) = app.thread_id.clone() {
        match client.work().save_plan(&thread_id, &text).await {
            Ok(()) => {
                app.flash = Some(match text.trim().is_empty() {
                    true => "Plan removed".to_owned(),
                    false => "Plan saved; the model reads it with every message".to_owned(),
                })
            }
            Err(error) => app.error(format!("cannot save the plan: {error:#}")),
        }
    }
}

/// Opens the plans panel, or reads it again, keeping the row chosen; none closes it.
pub async fn plans(client: &Client, app: &mut App) {
    let Some(thread_id) = app.thread_id.clone() else {
        app.flash = Some("Send a message first; the plans belong to a chat".into());
        return;
    };
    match client.work().plans(&thread_id).await {
        Ok(plans) if plans.is_empty() => {
            app.panel = None;
            app.flash = Some("No plans; the agent pins one when the work needs it".into());
        }
        Ok(plans) => {
            let selected = match &app.panel {
                Some(Panel::Plans { selected, .. }) => (*selected).min(plans.len() - 1),
                _ => 0,
            };
            app.panel = Some(Panel::Plans {
                plans,
                selected,
                asking: None,
            });
        }
        Err(error) => app.error(format!("cannot read the plans: {error:#}")),
    }
}

/// Deletes the plan with the source ID `id`, or with none every old plan, then lists
/// what is left.
pub async fn remove_plan(client: &Client, app: &mut App, id: Option<String>) {
    let Some(thread_id) = app.thread_id.clone() else {
        return;
    };
    let work = client.work();
    let done = match id {
        Some(id) => work.remove_source(&thread_id, &id).await.map(|()| 1),
        None => work.remove_old_plans(&thread_id).await,
    };
    match done {
        Ok(count) => app.flash = Some(format!("{count} plan{} deleted", plural(count))),
        Err(error) => return app.error(format!("cannot delete the plan: {error:#}")),
    }
    plans(client, app).await;
}

fn plural(count: u64) -> &'static str {
    if count == 1 { "" } else { "s" }
}

pub async fn diff(client: &Client, app: &mut App) {
    let Some(thread_id) = app.thread_id.clone() else {
        app.flash = Some("Send a message first; the changes belong to a chat".into());
        return;
    };
    match client.work().diff(&thread_id, None).await {
        Ok(files) if files.is_empty() => {
            app.flash = Some("No changes: the folder matches the last commit".into())
        }
        Ok(files) => {
            app.panel = Some(Panel::Diff(DiffView {
                files,
                selected: 0,
                open: false,
                scroll: 0,
            }))
        }
        Err(error) => app.error(format!("cannot read the changes: {error:#}")),
    }
}

pub async fn changed_files(client: &Client, app: &mut App) {
    let Some(thread_id) = app.thread_id.clone() else {
        app.flash = Some("Send a message first; the files belong to a chat".into());
        return;
    };
    match client.work().changed_files(&thread_id).await {
        Ok(files) if files.is_empty() => {
            app.flash = Some("No commands of this chat changed a file yet".into())
        }
        Ok(files) => {
            let shown: Vec<_> = files.iter().take(5).map(|f| f.path.as_str()).collect();
            let more = files.len() - shown.len();
            let tail = if more > 0 {
                format!(" +{more}")
            } else {
                String::new()
            };
            app.flash = Some(format!("Changed: {}{tail}", shown.join(", ")));
        }
        Err(error) => app.error(format!("cannot read the files: {error:#}")),
    }
}

pub async fn sources(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    add: Option<String>,
) {
    // A file can be the first thing a chat gets.
    if add.is_some()
        && let Err(error) = ensure_open(client, app, open).await
    {
        app.error(format!("cannot open a thread: {error:#}"));
        return;
    }
    let thread_id = app.thread_id.clone();
    let command = Command::Sources { thread_id, add };
    answer(client, app, open, command).await;
}

pub async fn pin_source(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    id: String,
    pinned: bool,
) {
    if let Some(thread_id) = app.thread_id.clone() {
        if let Err(error) = client.work().pin_source(&thread_id, &id, pinned).await {
            app.error(format!("cannot pin the source: {error:#}"));
        }
        let command = Command::Sources {
            thread_id: Some(thread_id),
            add: None,
        };
        answer(client, app, open, command).await;
    }
}

pub async fn remove_source(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    id: String,
) {
    if let Some(thread_id) = app.thread_id.clone() {
        if let Err(error) = client.work().remove_source(&thread_id, &id).await {
            app.error(format!("cannot remove the source: {error:#}"));
        }
        let command = Command::Sources {
            thread_id: Some(thread_id),
            add: None,
        };
        answer(client, app, open, command).await;
    }
}

/// Opens a source of the list to read, or adds its next part to the one being read.
pub async fn read_source(client: &Client, app: &mut App, id: String, offset: u64) {
    let Some(thread_id) = app.thread_id.clone() else {
        return;
    };
    let chunk = match client.work().source_text(&thread_id, &id, offset).await {
        Ok(chunk) => chunk,
        Err(error) => return app.error(format!("cannot read the source: {error:#}")),
    };
    // A picture comes as its bytes, decoded here within bounds; one that does not decode
    // is named, as a binary file is.
    let name = match &app.panel {
        Some(Panel::Sources { sources, .. }) => sources
            .iter()
            .find(|source| source.source_id == id)
            .map(|source| source.name.clone()),
        _ => None,
    }
    .unwrap_or_default();
    let picture = match chunk.kind {
        SourceKind::Picture => match client
            .work()
            .source_picture(&thread_id, &name, Some(&id))
            .await
        {
            Ok(bytes) => decode_picture(&bytes).map(Arc::new),
            Err(error) => {
                app.error(format!("cannot read the picture: {error:#}"));
                None
            }
        },
        _ => None,
    };
    match app.panel.take() {
        Some(Panel::Sources {
            sources, selected, ..
        }) => {
            let Some(source) = sources
                .iter()
                .find(|source| source.source_id == id)
                .cloned()
            else {
                app.panel = Some(Panel::Sources {
                    sources,
                    selected,
                    removing: false,
                });
                return;
            };
            app.panel = Some(Panel::Source(Box::new(SourceReader {
                sources,
                selected,
                source,
                kind: Some(chunk.kind),
                text: chunk.text,
                next: chunk.next,
                row: 0,
                picture,
            })));
        }
        Some(Panel::Source(mut reader)) if reader.source.source_id == id => {
            reader.text.push_str(&chunk.text);
            reader.next = chunk.next;
            app.panel = Some(Panel::Source(reader));
        }
        // The panel changed while the part was read; leave it as it is.
        other => app.panel = other,
    }
}

pub async fn jobs(client: &Client, app: &mut App, open: &mut Option<OpenThread>) {
    let thread_id = app.thread_id.clone();
    answer(client, app, open, Command::Jobs { thread_id }).await;
}

pub async fn background(client: &Client, app: &mut App, call_id: String) {
    if let Some(thread_id) = app.thread_id.clone() {
        match client
            .threads()
            .send_to_background(&thread_id, &call_id)
            .await
        {
            Ok(()) => app.flash = Some("the command goes on in the background".into()),
            Err(error) => app.error(format!("cannot send it to the background: {error:#}")),
        }
        app.jobs_stale = true;
    }
}

pub async fn stop_job(client: &Client, app: &mut App, job_id: String) {
    if let Some(thread_id) = app.thread_id.clone() {
        match client.work().stop_job(&thread_id, &job_id).await {
            Ok(_) => app.flash = Some("stopping the job".into()),
            Err(error) => app.error(format!("cannot stop the job: {error:#}")),
        }
        app.jobs_stale = true;
    }
}

/// The most a picture source may take decoded, and its longest edge; the core keeps
/// pictures well under both.
const PICTURE_ALLOC: u64 = 64 * 1024 * 1024;
const PICTURE_EDGE: u32 = 8192;
/// The edge it is kept at once read: more than the reader's half blocks need.
const PICTURE_KEPT: u32 = 512;

/// A PNG or JPEG from the core, decoded within bounds and made small; `None` when it is
/// anything else or broken. The bytes are untrusted.
fn decode_picture(bytes: &[u8]) -> Option<image::RgbaImage> {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(PICTURE_EDGE);
    limits.max_image_height = Some(PICTURE_EDGE);
    limits.max_alloc = Some(PICTURE_ALLOC);
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
    ) {
        return None;
    }
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let image = match image.width().max(image.height()) > PICTURE_KEPT {
        true => image.thumbnail(PICTURE_KEPT, PICTURE_KEPT),
        false => image,
    };
    Some(image.to_rgba8())
}

/// What the team's panels ask of the core.
pub async fn apply(client: &Client, app: &mut App, action: WorkAction) {
    match action {
        WorkAction::Confirm(task_id) => confirm_task(client, app, task_id).await,
        WorkAction::Log { before } => event_log(client, app, before).await,
        WorkAction::Pulls => read_pulls(client, app).await,
    }
}

/// Passes a task that waits at the user's confirmation; its events move the plan.
async fn confirm_task(client: &Client, app: &mut App, task_id: String) {
    let Some(thread_id) = app.thread_id.clone() else {
        return;
    };
    match client.work().confirm_task(&thread_id, &task_id).await {
        Ok(()) => {
            app.flash = Some("Confirmed; the team goes on".into());
            app.overview_stale = true;
        }
        Err(error) => app.error(format!("cannot confirm the task: {error:#}")),
    }
}

/// A page of the activity log into its panel: the newest, or the one older than
/// `before`. The panel may have closed or changed while it was read.
async fn event_log(client: &Client, app: &mut App, before: Option<i64>) {
    let Some(thread_id) = app.thread_id.clone() else {
        return;
    };
    let page = client.work().events(&thread_id, before, LOG_PAGE).await;
    let Some(Panel::Work(panel)) = &mut app.panel else {
        return;
    };
    let WorkPanel::Log(log) = &mut **panel else {
        return;
    };
    match page {
        Ok(page) => log.add(page, before.is_none()),
        Err(error) => {
            log.reading = false;
            app.error(format!("cannot read the log: {error:#}"));
        }
    }
}

/// How long a read of the chat's pull requests may hold the screen. The core goes on
/// with a forge slower than this and keeps what it finds, so `r` shows it later.
const PULL_WAIT: Duration = Duration::from_millis(400);

/// Reads the chat's pull requests again with their checks. What the core holds of the
/// projects' repositories comes at once and without the forge; only the rest is asked
/// of the forge, all at once and for `PULL_WAIT` at most, since this runs in the loop
/// that draws the screen. One not read keeps what the chat holds.
async fn read_pulls(client: &Client, app: &mut App) {
    let wanted: Vec<_> = app.pulls.clone();
    let mut note = None;
    let held = match client.projects().pull_summaries().await {
        Ok(held) => held,
        Err(error) => {
            note = Some(format!("cannot read the pull requests: {error:#}"));
            Vec::new()
        }
    };
    let (mut read, missing) = held_pulls(&held, &wanted);
    if !missing.is_empty() {
        let here = this_project(client).await.ok().flatten();
        let asks = missing.iter().filter_map(|kept| {
            let project = project_of(&held, kept).or_else(|| here.clone())?;
            Some(async move {
                let answer = client.projects().pull_status(&project, kept.number).await;
                (*kept, answer)
            })
        });
        match tokio::time::timeout(PULL_WAIT, futures::future::join_all(asks)).await {
            Ok(answers) => {
                for (kept, answer) in answers {
                    match answer {
                        Ok(Some(pull)) if same_page(&pull.url, &kept.url) => read.push(pull),
                        Ok(_) => {}
                        Err(error) => note = Some(format!("cannot ask the forge: {error:#}")),
                    }
                }
            }
            Err(_) => {
                note = Some("The forge is slow to answer; shown as last read, r reads again".into())
            }
        }
    }
    let Some(Panel::Work(panel)) = &mut app.panel else {
        return;
    };
    if let WorkPanel::Pulls(list) = &mut **panel {
        list.read = read;
        list.note = note;
        list.reading = false;
    }
}

/// The chat's pull requests the core holds in full, and the ones it does not.
fn held_pulls<'a>(
    held: &[PullSummary],
    wanted: &'a [ThreadPull],
) -> (Vec<PullStatus>, Vec<&'a ThreadPull>) {
    let mut read = Vec::new();
    let mut missing = Vec::new();
    for kept in wanted {
        let found = held
            .iter()
            .flat_map(|summary| &summary.pulls)
            .find(|pull| pull.number == kept.number && same_page(&pull.url, &kept.url));
        match found {
            Some(pull) => read.push(pull.clone()),
            None => missing.push(kept),
        }
    }
    (read, missing)
}

/// The project whose repository a pull request belongs to: the one holding another pull
/// request whose page starts as this one's does.
fn project_of(held: &[PullSummary], kept: &ThreadPull) -> Option<String> {
    let prefix = |url: &str| -> Option<String> {
        let url = url.trim_end_matches('/');
        let at = url.rfind('/')?;
        Some(url[..=at].to_ascii_lowercase())
    };
    let wanted = prefix(&kept.url)?;
    held.iter()
        .find(|summary| {
            summary
                .pulls
                .iter()
                .any(|pull| prefix(&pull.url).as_deref() == Some(wanted.as_str()))
        })
        .map(|summary| summary.project_id.clone())
}

/// The saved project this folder is in, if any: the last guess for a pull request no
/// held one names.
async fn this_project(client: &Client) -> anyhow::Result<Option<String>> {
    let here = std::env::current_dir()?.canonicalize()?;
    Ok(client
        .projects()
        .list()
        .await?
        .into_iter()
        .find(|project| here.starts_with(&project.dir))
        .map(|project| project.id))
}

#[cfg(test)]
mod tests {
    use super::{PullStatus, PullSummary, ThreadPull, decode_picture, held_pulls, project_of};

    /// A pull request the core holds is taken as held, without the forge; another
    /// repository's of the same number is not, and the one left is asked of the project
    /// holding its repository's pull requests.
    #[test]
    fn held_pulls_skip_the_forge_and_name_their_project() {
        let status = |number: u64, url: &str| PullStatus {
            number,
            title: String::new(),
            state: dusk_protocol::project::PullState::Open,
            branch: String::new(),
            author: String::new(),
            created: None,
            updated: None,
            added: 0,
            removed: 0,
            files: None,
            url: url.into(),
            checks_url: String::new(),
            checks: Default::default(),
        };
        let kept = |number: u64, url: &str| ThreadPull {
            repository: String::new(),
            number,
            pull: None,
            url: url.into(),
        };
        let held = vec![
            PullSummary {
                project_id: "x".into(),
                pulls: vec![status(7, "https://github.com/x/r/pull/7")],
                checks: None,
            },
            PullSummary {
                project_id: "o".into(),
                pulls: vec![status(5, "https://github.com/o/r/pull/5")],
                checks: None,
            },
        ];
        let wanted = vec![
            kept(5, "https://github.com/o/r/pull/5"),
            kept(7, "https://github.com/o/r/pull/7"),
        ];
        let (read, missing) = held_pulls(&held, &wanted);
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].url, "https://github.com/o/r/pull/5");
        assert_eq!(missing.len(), 1);
        assert_eq!(project_of(&held, missing[0]).as_deref(), Some("o"));
        assert_eq!(
            project_of(&held, &kept(1, "https://gitlab.com/o/r/-/1")),
            None
        );
    }

    /// A picture source is untrusted bytes: a broken or foreign one is refused, a small
    /// PNG decodes.
    #[test]
    fn only_a_sound_png_or_jpeg_decodes() {
        assert!(decode_picture(b"").is_none());
        assert!(decode_picture(b"\x89PNG\r\n\x1a\nbroken").is_none());
        assert!(decode_picture(b"GIF89a\x01\x00\x01\x00").is_none());
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(3, 2, image::Rgba([200, 10, 10, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("png");
        let image = decode_picture(&png).expect("decodes");
        assert_eq!((image.width(), image.height()), (3, 2));
    }
}
