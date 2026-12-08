//! The core's requests as typed calls, so a view says what it wants and not which
//! response variant carries it. Every error is the core's own text.

use crate::link::request;
use dusk_protocol::{
    client::{Response, WorkRequest},
    project::{Change, FileDiff},
    thread::{JobInfo, LogEntry, Overview, PlanCounts, PlanFile, Source, SourceChunk, Team},
};

use super::*;

pub async fn jobs(thread_id: &str) -> Res<Vec<JobInfo>> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::Jobs { thread_id }), Response::Jobs(j) => j)
}

/// What the thread's steps changed in files, newest first, as the change ledger holds it.
pub async fn file_changes(thread_id: &str) -> Res<Vec<dusk_protocol::project::FileChange>> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::FileChanges { thread_id }), Response::FileChanges(c) => c)
}

pub async fn job_output(thread_id: &str, job_id: &str) -> Res<String> {
    let (thread_id, job_id) = (thread_id.to_owned(), job_id.to_owned());
    ask!(work(WorkRequest::JobOutput { thread_id, job_id }), Response::Text(t) => t)
}

pub async fn stop_job(thread_id: &str, job_id: &str) -> Res<String> {
    let (thread_id, job_id) = (thread_id.to_owned(), job_id.to_owned());
    ask!(work(WorkRequest::StopJob { thread_id, job_id }), Response::Text(t) => t)
}

pub async fn plan(thread_id: &str) -> Res<Option<String>> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::Plan { thread_id }), Response::Plan(p) => p)
}

pub async fn save_plan(thread_id: &str, text: String) -> Res<()> {
    let thread_id = thread_id.to_owned();
    done(work(WorkRequest::SavePlan { thread_id, text })).await
}

/// Every plan of the chat, newest written first.
pub async fn plans(thread_id: &str) -> Res<Vec<PlanFile>> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::Plans { thread_id }), Response::Plans(p) => p)
}

/// Deletes the plans a newer one replaced and finished ones; says how many.
pub async fn remove_old_plans(thread_id: &str) -> Res<u64> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::RemoveOldPlans { thread_id }), Response::Number(n) => n)
}

/// Forgets a source of the chat, such as a plan, and deletes its file.
pub async fn remove_source(thread_id: &str, id: &str) -> Res<()> {
    let (thread_id, id) = (thread_id.to_owned(), id.to_owned());
    done(work(WorkRequest::RemoveSource { thread_id, id })).await
}

pub async fn chat_diff(thread_id: &str, path: Option<String>) -> Res<Vec<FileDiff>> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::Diff { thread_id, path }), Response::Diff(d) => d)
}

/// The files the chat and its agents made that are still there, newest first.
pub async fn chat_outputs(thread_id: &str) -> Res<Vec<dusk_protocol::project::OutputFile>> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::ChatOutputs { thread_id }), Response::Outputs(o) => o)
}

/// The branches the chat and its agents worked on, and their pull requests.
pub async fn chat_changes(thread_id: &str) -> Res<dusk_protocol::project::ChatChanges> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::ChatChanges { thread_id }), Response::ChatChanges(c) => c)
}

pub async fn changed_files(thread_id: &str) -> Res<Vec<Change>> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::ChangedFiles { thread_id }), Response::Changes(c) => c)
}

/// Keeps a picture among the thread's sources; answers with the tag for the message.
pub async fn upload_picture(thread_id: &str, name: String, bytes: Vec<u8>) -> Res<String> {
    let thread_id = thread_id.to_owned();
    ask!(
        work(WorkRequest::UploadPicture { thread_id, name, bytes }),
        Response::Text(tag) => tag
    )
}

/// The thread's sources, oldest first.
pub async fn sources(thread_id: &str) -> Res<Vec<Source>> {
    let thread_id = Some(thread_id.to_owned());
    match command(dusk_protocol::client::Command::Sources {
        thread_id,
        add: None,
    })
    .await?
    {
        dusk_protocol::client::Answer::Sources(sources) => Ok(sources),
        other => Err(format!("The core answered {other:?}, not the sources.")),
    }
}

/// A part of the source `source_id` from byte `offset`, for the reader.
pub async fn source_text(thread_id: &str, source_id: &str, offset: u64) -> Res<SourceChunk> {
    let (thread_id, source_id) = (thread_id.to_owned(), source_id.to_owned());
    ask!(
        work(WorkRequest::SourceText { thread_id, source_id, offset }),
        Response::SourceText(chunk) => chunk
    )
}

/// The bytes of the picture source `source_id`, or else the newest named `name`, a PNG
/// or JPEG the core checked.
pub async fn source_picture(thread_id: &str, name: &str, source_id: Option<&str>) -> Res<Vec<u8>> {
    let (thread_id, name) = (thread_id.to_owned(), name.to_owned());
    let source_id = source_id.map(str::to_owned);
    ask!(
        work(WorkRequest::SourcePicture { thread_id, name, source_id }),
        Response::Picture(bytes) => bytes
    )
}

/// How the thread's work stands: activity, changes and the newest log lines.
pub async fn overview(thread_id: &str) -> Res<Overview> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::Overview { thread_id }), Response::Overview(o) => o)
}

/// A page of the thread's event log older than `before`, newest first.
pub async fn events(thread_id: &str, before: Option<i64>, limit: u32) -> Res<Vec<LogEntry>> {
    let thread_id = thread_id.to_owned();
    ask!(
        work(WorkRequest::Events { thread_id, before, limit }),
        Response::Events(entries) => entries
    )
}

/// How many tasks of the chat's plan are in each status.
pub async fn plan_counts(thread_id: &str) -> Res<PlanCounts> {
    let thread_id = thread_id.to_owned();
    ask!(
        work(WorkRequest::PlanTasks { thread_id, done_before: None, limit: 1 }),
        Response::PlanPage(page) => page.counts
    )
}

/// The team running the chat's plan, or none before one ran.
pub async fn team(thread_id: &str) -> Res<Option<Team>> {
    let thread_id = thread_id.to_owned();
    ask!(work(WorkRequest::Team { thread_id }), Response::Team(t) => t)
}

/// Ends the chat's running team as stopped; its events move the plan and the team.
pub async fn stop_team(thread_id: &str) -> Res<()> {
    let thread_id = thread_id.to_owned();
    done(work(WorkRequest::StopTeam { thread_id })).await
}

/// Answers the ended team's question: `approve` merges its team branch into the user's
/// branch, else the branch is kept; the team's event says how it went.
pub async fn deliver_team(thread_id: &str, approve: bool) -> Res<()> {
    let thread_id = thread_id.to_owned();
    done(work(WorkRequest::DeliverTeam { thread_id, approve })).await
}

/// Sets how many members of the chat's running team work at once, 1 to the setting's.
pub async fn set_team_at_once(thread_id: &str, at_once: u32) -> Res<()> {
    let thread_id = thread_id.to_owned();
    done(work(WorkRequest::SetTeamAtOnce { thread_id, at_once })).await
}

/// Retries a failed task in place; its own event moves the row.
pub async fn retry_task(thread_id: &str, task_id: &str) -> Res<()> {
    let (thread_id, task_id) = (thread_id.to_owned(), task_id.to_owned());
    done(work(WorkRequest::RetryTask { thread_id, task_id })).await
}

/// Passes a task that waits for the user's confirmation; its own event moves the row.
pub async fn confirm_task(thread_id: &str, task_id: &str) -> Res<()> {
    let (thread_id, task_id) = (thread_id.to_owned(), task_id.to_owned());
    done(work(WorkRequest::ConfirmTask { thread_id, task_id })).await
}
