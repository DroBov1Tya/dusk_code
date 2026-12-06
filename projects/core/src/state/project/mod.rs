//! Projects: named folders. Their chats are found by folder, so none is stored here.
//! `env` keeps a project's variables, `schedules` its scheduled tasks, `episodes` what
//! ended a problem in it, `graph` its files and what agents wrote about them.

mod env;
mod episodes;
pub mod graph;
mod schedules;

use std::path::PathBuf;

use anyhow::{Context, Result};
use sqlx::{Row, sqlite::SqliteRow};

use super::{State, timestamp_ms};

pub use dusk_protocol::project::Project;
pub use episodes::{Episode, EpisodeKind, NewEpisode, Recall};

/// `$rest` over `chats(id)`: the chats of the project bound as `?1`, found as
/// `project_threads` lists them, without the arbiter's.
macro_rules! chats {
    ($rest:literal) => {
        concat!(
            "WITH RECURSIVE chats(id) AS (SELECT threads.id FROM threads
                JOIN thread_projects ON thread_projects.thread_id = threads.id
                JOIN projects ON projects.dir = thread_projects.dir
                WHERE projects.id = ?1 AND threads.parent_thread_id IS NULL
                    AND threads.source NOT IN ('arbiter', 'graph')) ",
            $rest
        )
    };
}

impl State {
    pub async fn list_projects(&self) -> Result<Vec<Project>> {
        sqlx::query("SELECT * FROM projects ORDER BY name COLLATE NOCASE")
            .try_map(project_from_row)
            .fetch_all(&self.pool)
            .await
            .context("list projects")
    }

    pub async fn load_project(&self, id: &str) -> Result<Option<Project>> {
        sqlx::query("SELECT * FROM projects WHERE id = ?")
            .bind(id)
            .try_map(project_from_row)
            .fetch_optional(&self.pool)
            .await
            .context("read the project")
    }

    pub async fn create_project(
        &self,
        id: &str,
        name: &str,
        description: &str,
        dir: &str,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO projects (id, name, description, dir, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(name)
        .bind(description)
        .bind(dir)
        .bind(timestamp_ms()?)
        .execute(&self.pool)
        .await
        .context("save the project; is its folder another project's?")?;
        Ok(())
    }

    /// Changes a project; false when there is none with `id`. A new folder starts with
    /// no episodes: they describe the old folder, and an episode written from one
    /// repository must not be recalled in another. The foreign key would carry them over
    /// (`ON UPDATE CASCADE`), so they are deleted first, in the same transaction. The
    /// project graph describes the old folder too and goes the same way.
    pub async fn update_project(
        &self,
        id: &str,
        name: &str,
        description: &str,
        dir: &str,
    ) -> Result<bool> {
        let mut transaction = self.begin().await.context("begin the project save")?;
        let old: Option<String> = sqlx::query_scalar("SELECT dir FROM projects WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await
            .context("read the project")?;
        let Some(old) = old else {
            return Ok(false);
        };
        let moved = old != dir;
        if moved {
            sqlx::query("DELETE FROM episodes WHERE project = ?")
                .bind(&old)
                .execute(&mut *transaction)
                .await
                .context("forget what the old folder held")?;
            graph::forget(&mut transaction, &old).await?;
        }
        sqlx::query("UPDATE projects SET name = ?, description = ?, dir = ? WHERE id = ?")
            .bind(name)
            .bind(description)
            .bind(dir)
            .bind(id)
            .execute(&mut *transaction)
            .await
            .context("save the project; is its folder another project's?")?;
        transaction.commit().await.context("save the project")?;
        if moved {
            self.load_episode_counts().await?;
        }
        Ok(true)
    }

    /// The project's chats: the threads a client lists in its folder. A chat older than
    /// the record of folders is no project's and stays.
    pub async fn project_chats(&self, id: &str) -> Result<Vec<String>> {
        sqlx::query_scalar(chats!("SELECT id FROM chats ORDER BY id"))
            .bind(id)
            .fetch_all(&self.pool)
            .await
            .context("list the project's chats")
    }

    /// The project's chats and their agents' threads, at any depth.
    pub async fn project_threads_all(&self, id: &str) -> Result<Vec<String>> {
        sqlx::query_scalar(chats!(
            ", family(id) AS (SELECT id FROM chats UNION SELECT threads.id FROM threads
                JOIN family ON threads.parent_thread_id = family.id)
             SELECT id FROM family ORDER BY id"
        ))
        .bind(id)
        .fetch_all(&self.pool)
        .await
        .context("list the project's threads")
    }

    /// Deletes the project and its chats with all their records, in one transaction:
    /// a crash leaves both or neither. Its variables, schedules, episodes and graph go
    /// by their keys. Answers with the chats' files folders, for the caller to remove.
    pub async fn remove_project(&self, id: &str) -> Result<Vec<String>> {
        let mut transaction = self.begin().await.context("begin the delete")?;
        sqlx::query("PRAGMA defer_foreign_keys = ON")
            .execute(&mut *transaction)
            .await?;
        let chats: Vec<String> = sqlx::query_scalar(chats!("SELECT id FROM chats"))
            .bind(id)
            .fetch_all(&mut *transaction)
            .await
            .context("list the project's chats")?;
        let mut folders = Vec::new();
        for chat in &chats {
            folders.extend(super::thread::erase_chat(&mut transaction, chat).await?);
        }
        sqlx::query("DELETE FROM projects WHERE id = ?")
            .bind(id)
            .execute(&mut *transaction)
            .await
            .context("remove the project")?;
        transaction.commit().await.context("commit the delete")?;
        // Its episodes went with it.
        self.load_episode_counts().await?;
        Ok(folders)
    }
}

fn project_from_row(row: SqliteRow) -> sqlx::Result<Project> {
    Ok(Project {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        dir: PathBuf::from(row.try_get::<String, _>("dir")?),
        created_at: row.try_get("created_at")?,
    })
}

#[cfg(test)]
mod tests {
    use crate::{
        state::{EpisodeKind, NewEpisode, State},
        testing::temp_state,
    };

    #[tokio::test]
    async fn a_folder_is_one_project() {
        let state = temp_state("projects").await;
        state.create_project("a", "A", "", "/x").await.unwrap();
        assert!(state.create_project("b", "B", "", "/x").await.is_err());
        assert!(state.update_project("a", "A2", "d", "/y").await.unwrap());
        let projects = state.list_projects().await.unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].name, "A2");
        state.remove_project("a").await.unwrap();
        assert!(state.load_project("a").await.unwrap().is_none());
    }

    async fn count(state: &State, sql: &'static str, project: &str) -> i64 {
        sqlx::query_scalar(sql)
            .bind(project)
            .fetch_one(&state.pool)
            .await
            .unwrap()
    }

    /// Episodes describe a folder: a project moved to another folder keeps none, under
    /// the old name or the new one.
    #[tokio::test]
    async fn a_project_moved_to_another_folder_forgets_the_old_one() {
        let (a, b) = ("/work/repo-a", "/work/repo-b");
        let state = temp_state("project-moved").await;
        state.create_project("p", "P", "", a).await.unwrap();
        state
            .record_episode(&NewEpisode {
                project: a.into(),
                thread_id: None,
                turn_id: None,
                kind: EpisodeKind::Fixed,
                signature: format!("{:064x}", 1),
                tool: "run_command".into(),
                model: "m".into(),
                problem: "error: the linker of repo-a".into(),
                failed: String::new(),
                worked: "cargo build".into(),
                lesson: String::new(),
            })
            .await
            .unwrap();
        state.note_episode(a);
        assert!(state.has_episodes(a));

        // Only the name changes: what the folder held stays.
        assert!(state.update_project("p", "P2", "", a).await.unwrap());
        assert!(state.has_episodes(a));

        assert!(state.update_project("p", "P2", "", b).await.unwrap());
        for project in [a, b] {
            let episodes = "SELECT COUNT(*) FROM episodes WHERE project = ?";
            assert_eq!(count(&state, episodes, project).await, 0, "{project}");
            assert!(!state.has_episodes(project), "{project}");
        }
        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM episodes_search")
            .fetch_one(&state.pool)
            .await
            .unwrap();
        assert_eq!(rows, 0);
        assert!(!state.update_project("missing", "M", "", b).await.unwrap());
    }

    #[tokio::test]
    async fn a_removed_project_or_episode_is_not_counted() {
        let state = temp_state("project-removed").await;
        state.create_project("p", "P", "", "/work/p").await.unwrap();
        let episode = NewEpisode {
            project: "/work/p".into(),
            thread_id: None,
            turn_id: None,
            kind: EpisodeKind::Fixed,
            signature: format!("{:064x}", 1),
            tool: "run_command".into(),
            model: "m".into(),
            problem: "error".into(),
            failed: String::new(),
            worked: "cargo build".into(),
            lesson: String::new(),
        };
        let id = state.record_episode(&episode).await.unwrap();
        state.note_episode("/work/p");
        assert!(state.remove_episode("/work/p", id).await.unwrap());
        assert!(!state.has_episodes("/work/p"));

        state.record_episode(&episode).await.unwrap();
        state.note_episode("/work/p");
        state.remove_project("p").await.unwrap();
        assert!(!state.has_episodes("/work/p"));
    }

    /// A removed project takes its chats with every record they own, the agents' threads
    /// under them included; another project's chats, and a chat of no known folder, stay.
    #[tokio::test]
    async fn a_removed_project_takes_its_chats_and_nothing_else() {
        let state = temp_state("project-remove-chats").await;
        state.create_project("a", "A", "", "/work/a").await.unwrap();
        state.create_project("b", "B", "", "/work/b").await.unwrap();
        state.set_project_env("a", "KEY", "1").await.unwrap();
        for (id, dir) in [
            ("a1", Some("/work/a")),
            ("a2", Some("/work/a")),
            ("b1", Some("/work/b")),
            ("old", None),
        ] {
            state.create_thread(id, "gui").await.unwrap();
            if let Some(dir) = dir {
                state.set_thread_project(id, dir).await.unwrap();
            }
            state
                .set_thread_folder(id, &format!("2026-11/{id}"))
                .await
                .unwrap();
            state
                .add_user_message(id, &format!("r-{id}"), "hello")
                .await
                .unwrap();
            state.add_local_unsent(id, "later").await.unwrap();
            state.add_pending(id, "queued").await.unwrap();
            state
                .add_task(id, "work", &["one".to_owned()])
                .await
                .unwrap();
            state
                .create_job(id, &format!("job-{id}"), "sleep 1", "rt", "/lease")
                .await
                .unwrap();
            let source = crate::state::Source {
                source_id: format!("s-{id}"),
                name: "notes.md".into(),
                file: "notes.md".into(),
                bytes: 1,
                pinned: false,
                delivered: false,
                plan: false,
            };
            state.add_source(id, &source).await.unwrap();
        }
        state
            .create_agent_thread("agent", "a1", "general", "Fable-1")
            .await
            .unwrap();
        state
            .set_thread_folder("agent", "2026-11/agent")
            .await
            .unwrap();
        state
            .add_user_message("agent", "r-agent", "hi")
            .await
            .unwrap();
        let worktree = crate::state::ThreadWorktree {
            thread_id: "agent".into(),
            dir: "/work/a-worktrees/agent".into(),
            worktree_of: "/work/a".into(),
            project: "/work/a".into(),
            branch: "agent/x".into(),
            base: "main".into(),
            made_by: "a1".into(),
        };
        state.add_thread_worktree(&worktree).await.unwrap();

        assert_eq!(state.project_chats("a").await.unwrap(), ["a1", "a2"]);
        assert_eq!(
            state.project_threads_all("a").await.unwrap(),
            ["a1", "a2", "agent"]
        );
        assert_eq!(state.worktrees_of(&["a1".into()]).await.unwrap().len(), 1);

        let mut folders = state.remove_project("a").await.unwrap();
        folders.sort();
        assert_eq!(folders, ["2026-11/a1", "2026-11/a2", "2026-11/agent"]);
        assert!(state.load_project("a").await.unwrap().is_none());
        assert!(state.load_project("b").await.unwrap().is_some());
        let left: Vec<String> = sqlx::query_scalar("SELECT id FROM threads ORDER BY id")
            .fetch_all(&state.pool)
            .await
            .unwrap();
        assert_eq!(left, ["b1", "old"]);
        for table in [
            "messages",
            "local_unsent",
            "pending_messages",
            "sources",
            "background_jobs",
            "thread_folders",
            "thread_projects",
        ] {
            let sql = format!("SELECT COUNT(DISTINCT thread_id) FROM {table}");
            let threads: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
                .fetch_one(&state.pool)
                .await
                .unwrap();
            let expected = if table == "thread_projects" { 1 } else { 2 };
            assert_eq!(threads, expected, "{table}");
        }
        let worktrees: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM thread_worktrees")
            .fetch_one(&state.pool)
            .await
            .unwrap();
        assert_eq!(worktrees, 0);
        let env: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM project_env")
            .fetch_one(&state.pool)
            .await
            .unwrap();
        assert_eq!(env, 0);
        let dangling = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&state.pool)
            .await
            .unwrap();
        assert!(dangling.is_empty());
        assert!(state.remove_project("a").await.unwrap().is_empty());
    }

    /// A delete that fails partway leaves every chat as it was: one transaction.
    #[tokio::test]
    async fn a_failed_removal_leaves_every_chat() {
        let state = temp_state("project-remove-atomic").await;
        state.create_project("a", "A", "", "/work/a").await.unwrap();
        for id in ["a1", "a2"] {
            state.create_thread(id, "gui").await.unwrap();
            state.set_thread_project(id, "/work/a").await.unwrap();
            state
                .add_user_message(id, &format!("r-{id}"), "hello")
                .await
                .unwrap();
        }
        // The last step, after both chats were erased, fails.
        sqlx::query(
            "CREATE TRIGGER fail_remove BEFORE DELETE ON projects
             BEGIN SELECT RAISE(ABORT, 'crash'); END",
        )
        .execute(&state.pool)
        .await
        .unwrap();
        assert!(state.remove_project("a").await.is_err());
        assert_eq!(state.project_chats("a").await.unwrap(), ["a1", "a2"]);
        let messages: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
            .fetch_one(&state.pool)
            .await
            .unwrap();
        assert_eq!(messages, 2);
    }
}
