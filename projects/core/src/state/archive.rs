//! The archive: chats and projects the user put away, marked with when. A project's chats
//! are not marked with it, so restoring it brings back exactly the chats it hid.

use anyhow::{Context, Result, ensure};
use dusk_protocol::project::{Archive, ArchivedChat, ArchivedProject};
use sqlx::Row;

use super::{State, timestamp_ms};

impl State {
    /// Puts a chat away; `false` when it was archived already. An agent's thread is never
    /// archived on its own: it goes with its chat.
    pub async fn archive_thread(&self, id: &str) -> Result<bool> {
        self.ensure_chat(id).await?;
        let done =
            sqlx::query("UPDATE threads SET archived_at = ? WHERE id = ? AND archived_at IS NULL")
                .bind(timestamp_ms()?)
                .bind(id)
                .execute(&self.pool)
                .await
                .context("archive the chat")?;
        Ok(done.rows_affected() == 1)
    }

    /// Brings a chat back; `false` when it was not archived.
    pub async fn unarchive_thread(&self, id: &str) -> Result<bool> {
        self.ensure_chat(id).await?;
        let done = sqlx::query("UPDATE threads SET archived_at = NULL WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .context("restore the chat")?;
        Ok(done.rows_affected() == 1)
    }

    async fn ensure_chat(&self, id: &str) -> Result<()> {
        let parent: Option<Option<String>> =
            sqlx::query_scalar("SELECT parent_thread_id FROM threads WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .context("find the chat")?;
        match parent {
            None => anyhow::bail!("no such chat"),
            Some(parent) => ensure!(parent.is_none(), "an agent's thread goes with its chat"),
        }
        Ok(())
    }

    /// Puts a project away with its chats; `false` when it was archived already.
    pub async fn archive_project(&self, id: &str) -> Result<bool> {
        self.set_project_archived(id, Some(timestamp_ms()?)).await
    }

    /// Brings a project back with the chats it hid; `false` when it was not archived.
    pub async fn unarchive_project(&self, id: &str) -> Result<bool> {
        self.set_project_archived(id, None).await
    }

    async fn set_project_archived(&self, id: &str, at: Option<i64>) -> Result<bool> {
        let done = sqlx::query(
            "UPDATE projects SET archived_at = ?1 WHERE id = ?2 AND (archived_at IS NULL) = (?1 IS NOT NULL)",
        )
        .bind(at)
        .bind(id)
        .execute(&self.pool)
        .await
        .context("archive the project")?;
        if done.rows_affected() == 0 {
            ensure!(self.load_project(id).await?.is_some(), "no such project");
        }
        Ok(done.rows_affected() == 1)
    }

    /// Whether the chat `id` belongs to, or that chat's project, is archived: nothing is
    /// sent to it then. `false` for an unknown thread.
    pub async fn thread_archived(&self, id: &str) -> Result<bool> {
        let Some(chat) = super::thread::chat_of(&self.pool, id).await? else {
            return Ok(false);
        };
        let archived: i64 = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM threads WHERE id = ?1 AND archived_at IS NOT NULL)
                OR EXISTS (SELECT 1 FROM thread_projects
                    JOIN projects ON projects.dir = thread_projects.dir
                    WHERE thread_projects.thread_id = ?1 AND projects.archived_at IS NOT NULL)",
        )
        .bind(&chat)
        .fetch_one(&self.pool)
        .await
        .context("read whether the chat is archived")?;
        Ok(archived != 0)
    }

    /// Whether the project is archived, so its schedules do not run.
    pub async fn project_archived(&self, id: &str) -> Result<bool> {
        let archived: Option<Option<i64>> =
            sqlx::query_scalar("SELECT archived_at FROM projects WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .context("read whether the project is archived")?;
        Ok(archived.flatten().is_some())
    }

    /// The projects a client lists: those not archived, by name.
    pub async fn shown_projects(&self) -> Result<Vec<dusk_protocol::project::Project>> {
        let mut projects = self.list_projects().await?;
        let archived: Vec<String> =
            sqlx::query_scalar("SELECT id FROM projects WHERE archived_at IS NOT NULL")
                .fetch_all(&self.pool)
                .await
                .context("list the archived projects")?;
        projects.retain(|project| !archived.contains(&project.id));
        Ok(projects)
    }

    /// What is in the archive, the most recently archived first.
    pub async fn archive(&self) -> Result<Archive> {
        let mut projects = Vec::new();
        let rows = sqlx::query(
            "SELECT id, archived_at,
                (SELECT COUNT(*) FROM schedules WHERE schedules.project_id = projects.id) AS schedules
             FROM projects WHERE archived_at IS NOT NULL ORDER BY archived_at DESC, id",
        )
        .fetch_all(&self.pool)
        .await
        .context("list the archived projects")?;
        for row in rows {
            let id: String = row.try_get("id")?;
            let Some(project) = self.load_project(&id).await? else {
                continue;
            };
            let chats: Vec<String> = sqlx::query_scalar(
                "SELECT threads.id FROM threads
                 JOIN thread_projects ON thread_projects.thread_id = threads.id
                 WHERE thread_projects.dir = ? AND threads.parent_thread_id IS NULL
                    AND threads.source != 'arbiter' AND threads.archived_at IS NULL
                 ORDER BY threads.id",
            )
            .bind(project.dir.to_string_lossy().as_ref())
            .fetch_all(&self.pool)
            .await
            .context("list the archived project's chats")?;
            projects.push(ArchivedProject {
                project,
                archived_at: row.try_get("archived_at")?,
                chats,
                schedules: u32::try_from(row.try_get::<i64, _>("schedules")?).unwrap_or(0),
            });
        }
        // A chat archived on its own inside an archived project waits under it: it shows
        // here again once the project is back.
        let chats = sqlx::query(
            "SELECT threads.id, threads.title, threads.archived_at, thread_projects.dir,
                projects.id AS project_id, projects.name AS project_name,
                (SELECT COUNT(*) FROM messages WHERE messages.thread_id = threads.id) AS messages
             FROM threads
             LEFT JOIN thread_projects ON thread_projects.thread_id = threads.id
             LEFT JOIN projects ON projects.dir = thread_projects.dir
             WHERE threads.archived_at IS NOT NULL AND threads.parent_thread_id IS NULL
                AND projects.archived_at IS NULL
             ORDER BY threads.archived_at DESC, threads.id",
        )
        .fetch_all(&self.pool)
        .await
        .context("list the archived chats")?
        .into_iter()
        .map(|row| {
            Ok(ArchivedChat {
                id: row.try_get("id")?,
                title: row.try_get("title")?,
                dir: row.try_get("dir")?,
                project_id: row.try_get("project_id")?,
                project_name: row.try_get("project_name")?,
                archived_at: row.try_get("archived_at")?,
                messages: u32::try_from(row.try_get::<i64, _>("messages")?).unwrap_or(0),
            })
        })
        .collect::<Result<Vec<_>>>()?;
        Ok(Archive { projects, chats })
    }
}

#[cfg(test)]
mod tests;
