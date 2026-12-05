//! Durable job outcomes and the completion events waiting for their owning thread.

use anyhow::{Context, Result, ensure};
use sqlx::Row;

use super::{State, timestamp_ms};

#[derive(Debug, Clone)]
pub struct BackgroundJob {
    pub job_id: String,
    /// What it does; named from its command when it was stored without a name.
    pub name: String,
    pub command: String,
    pub status: String,
    pub output: String,
    pub owner_runtime_id: Option<String>,
    pub owner_lease_path: Option<String>,
}

/// A job without its output, for lists that are read again and again.
#[derive(Debug, Clone)]
pub struct JobSummary {
    pub job_id: String,
    pub name: String,
    pub command: String,
    pub status: String,
    pub created_at: i64,
    pub finished_at: Option<i64>,
    pub owner_runtime_id: Option<String>,
    pub owner_lease_path: Option<String>,
}

/// The model's `run_command` call a job comes from, as recorded for its turn.
#[derive(Debug, Clone, Copy)]
pub enum JobCall<'a> {
    /// The model asked for the background itself: the call says `background=true`.
    Launched(&'a str),
    /// The user sent the running foreground call to the background.
    Adopted(&'a str),
}

impl State {
    #[cfg(test)]
    pub async fn create_job(
        &self,
        thread_id: &str,
        job_id: &str,
        command: &str,
        runtime_id: &str,
        lease_path: &str,
    ) -> Result<()> {
        self.create_job_for_call(thread_id, job_id, "", command, runtime_id, lease_path, None)
            .await
    }

    /// A job from a call must match the call recorded for it, still running: one the
    /// model launched in the background, or a foreground one the user sent there.
    #[allow(clippy::too_many_arguments, reason = "one row's columns")]
    pub async fn create_job_for_call(
        &self,
        thread_id: &str,
        job_id: &str,
        name: &str,
        command: &str,
        runtime_id: &str,
        lease_path: &str,
        call: Option<JobCall<'_>>,
    ) -> Result<()> {
        let mut transaction = self.begin().await.context("begin background job")?;
        if let Some(call) = call {
            let (call_id, background) = match call {
                JobCall::Launched(call_id) => (call_id, true),
                JobCall::Adopted(call_id) => (call_id, false),
            };
            let recorded: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM tool_executions e
                JOIN turns t ON t.turn_id = e.turn_id AND t.thread_id = e.thread_id
                WHERE e.thread_id = ? AND e.call_id = ? AND e.tool_name = 'run_command'
                    AND e.outcome = 'pending' AND t.status = 'running'
                    AND json_extract(e.arguments_json, '$.command') = ?
                    AND COALESCE(json_extract(e.arguments_json, '$.background'), 0) = ?)",
            )
            .bind(thread_id)
            .bind(call_id)
            .bind(command)
            .bind(background)
            .fetch_one(&mut *transaction)
            .await?;
            ensure!(
                recorded,
                "background job launch has no matching recorded call"
            );
        }
        // Only finished history is pruned. Its completion event/message keeps the result.
        sqlx::query(
            "DELETE FROM background_jobs WHERE status != 'running' AND job_id NOT IN
             (SELECT job_id FROM background_jobs WHERE thread_id = ? ORDER BY created_at DESC, job_id DESC LIMIT 31)
             AND thread_id = ?",
        )
        .bind(thread_id).bind(thread_id).execute(&mut *transaction).await?;
        sqlx::query(
            "DELETE FROM background_jobs WHERE status != 'running' AND job_id NOT IN
             (SELECT job_id FROM background_jobs ORDER BY created_at DESC, job_id DESC LIMIT 127)",
        )
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO background_jobs (job_id, thread_id, name, command, status, created_at,
                owner_runtime_id, owner_lease_path) VALUES (?, ?, ?, ?, 'running', ?, ?, ?)",
        )
        .bind(job_id)
        .bind(thread_id)
        .bind(name)
        .bind(command)
        .bind(timestamp_ms()?)
        .bind(runtime_id)
        .bind(lease_path)
        .execute(&mut *transaction)
        .await
        .context("store background job")?;
        transaction.commit().await.context("commit background job")
    }

    pub async fn remove_unstarted_job(&self, job_id: &str, runtime_id: &str) -> Result<()> {
        sqlx::query("DELETE FROM background_jobs WHERE job_id = ? AND owner_runtime_id = ? AND status = 'running'")
            .bind(job_id)
            .bind(runtime_id)
            .execute(&self.pool)
            .await
            .context("remove unstarted job")?;
        Ok(())
    }

    /// Outcome and notification are committed together, at most once per job. A replay
    /// after admission cannot enqueue another event, because the status is already final.
    pub async fn finish_job(
        &self,
        job_id: &str,
        runtime_id: &str,
        status: &str,
        output: &str,
    ) -> Result<()> {
        let mut transaction = self.begin().await.context("begin job completion")?;
        let owner: Option<(String, String, String)> = sqlx::query_as(
            "UPDATE background_jobs SET status = ?, output = ?, finished_at = ?
             WHERE job_id = ? AND owner_runtime_id = ? AND status = 'running'
             RETURNING thread_id, name, command",
        )
        .bind(status)
        .bind(output)
        .bind(timestamp_ms()?)
        .bind(job_id)
        .bind(runtime_id)
        .fetch_optional(&mut *transaction)
        .await
        .context("store job outcome")?;
        if let Some((owner, name, command)) = owner {
            let name = named(name, &command);
            let content = dusk_protocol::thread::job_message(job_id, &name, status, output);
            sqlx::query(
                "INSERT INTO pending_messages (thread_id, request_uid, content, created_at, from_job_id)
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(owner).bind(format!("job:{job_id}")).bind(content).bind(timestamp_ms()?).bind(job_id)
            .execute(&mut *transaction).await.context("queue job completion")?;
        }
        transaction.commit().await.context("commit job completion")
    }

    pub async fn unfinished_job_owners(&self) -> Result<Vec<(String, String)>> {
        sqlx::query_as("SELECT DISTINCT owner_runtime_id, owner_lease_path FROM background_jobs
            WHERE status = 'running' AND owner_runtime_id IS NOT NULL AND owner_lease_path IS NOT NULL")
            .fetch_all(&self.pool).await.context("find background job owners")
    }

    /// The caller must hold the owner's abandoned lease through this whole operation.
    /// Its processes may have taken effect. Never start them again.
    pub async fn interrupt_jobs(&self, runtime_id: &str) -> Result<()> {
        let unfinished: Vec<String> = sqlx::query_scalar(
            "SELECT job_id FROM background_jobs WHERE status = 'running' AND owner_runtime_id = ?",
        )
        .bind(runtime_id)
        .fetch_all(&self.pool)
        .await
        .context("find interrupted jobs")?;
        for job_id in unfinished {
            self.finish_job(&job_id, runtime_id, "interrupted",
                "The application stopped before this job's outcome was recorded. Its effects are unknown; it was not restarted.")
                .await?;
        }
        Ok(())
    }

    /// One snapshot closes the race between a foreign job leaving 'running' and
    /// its completion joining pending_messages in the same transaction.
    pub async fn job_wake_state(&self, thread_id: &str, runtime_id: &str) -> Result<(bool, bool)> {
        sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM pending_messages WHERE thread_id = ?),
                EXISTS(SELECT 1 FROM background_jobs WHERE thread_id = ? AND status = 'running'
                    AND (owner_runtime_id IS NULL OR owner_runtime_id != ?))",
        )
        .bind(thread_id)
        .bind(thread_id)
        .bind(runtime_id)
        .fetch_one(&self.pool)
        .await
        .context("check foreign job wake state")
    }

    pub async fn jobs(&self, thread_id: &str) -> Result<Vec<BackgroundJob>> {
        let rows = sqlx::query(
            "SELECT job_id, name, command, status, output, owner_runtime_id, owner_lease_path FROM background_jobs WHERE thread_id = ? ORDER BY created_at, job_id",
        ).bind(thread_id).fetch_all(&self.pool).await.context("list background jobs")?;
        rows.into_iter()
            .map(|row| {
                let command: String = row.try_get("command")?;
                Ok(BackgroundJob {
                    job_id: row.try_get("job_id")?,
                    name: named(row.try_get("name")?, &command),
                    command,
                    status: row.try_get("status")?,
                    output: row.try_get("output")?,
                    owner_runtime_id: row.try_get("owner_runtime_id")?,
                    owner_lease_path: row.try_get("owner_lease_path")?,
                })
            })
            .collect()
    }

    pub async fn job_summaries(&self, thread_id: &str) -> Result<Vec<JobSummary>> {
        let rows = sqlx::query(
            "SELECT job_id, name, command, status, created_at, finished_at, owner_runtime_id,
                owner_lease_path FROM background_jobs WHERE thread_id = ?
             ORDER BY created_at, job_id",
        )
        .bind(thread_id)
        .fetch_all(&self.pool)
        .await
        .context("list background jobs")?;
        rows.into_iter()
            .map(|row| {
                let command: String = row.try_get("command")?;
                Ok(JobSummary {
                    job_id: row.try_get("job_id")?,
                    name: named(row.try_get("name")?, &command),
                    command,
                    status: row.try_get("status")?,
                    created_at: row.try_get("created_at")?,
                    finished_at: row.try_get("finished_at")?,
                    owner_runtime_id: row.try_get("owner_runtime_id")?,
                    owner_lease_path: row.try_get("owner_lease_path")?,
                })
            })
            .collect()
    }

    pub async fn job(&self, thread_id: &str, job_id: &str) -> Result<BackgroundJob> {
        self.jobs(thread_id)
            .await?
            .into_iter()
            .find(|job| job.job_id == job_id)
            .with_context(|| format!("no background job {job_id} in this thread"))
    }
}

/// The stored name, or one from the command for a job stored without a name.
fn named(name: String, command: &str) -> String {
    if name.is_empty() {
        dusk_protocol::thread::job_name_from_command(command)
    } else {
        name
    }
}
