//! The graph of a branch: a copy of its project's graph a thread in a worktree reads and
//! writes, keyed apart from every project (`branch_key`), so what changes on the branch
//! changes nowhere else. The files a thread wrote facts about there are noted; a merge
//! folds those into the graph merged into, and the copy goes with the worktree's record.

use anyhow::{Context, Result};
use sqlx::{Row, SqliteConnection};

use super::facts::check_counts;
use crate::state::{State, timestamp_ms};

/// What starts the key of a branch's rows. A project's key is an absolute folder, so
/// the two never meet.
const PREFIX: &str = "worktree:";

/// The key of the graph rows of the worktree at `worktree`.
pub fn branch_key(worktree: &str) -> String {
    format!("{PREFIX}{worktree}")
}

impl State {
    /// Whether the worktree at `worktree` has a graph of its own.
    pub async fn graph_branch(&self, worktree: &str) -> Result<bool> {
        let found: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM graph_branches WHERE worktree = ?")
                .bind(worktree)
                .fetch_optional(&self.pool)
                .await
                .context("read the branch's graph")?;
        Ok(found.is_some())
    }

    /// Gives the worktree at `worktree`, a record of `thread_worktrees`, a graph of its
    /// own for the saved project `project`: a copy of the graph keyed `from`, files and
    /// facts. Nothing changes when it has one.
    pub async fn graph_branch_open(&self, worktree: &str, project: &str, from: &str) -> Result<()> {
        let key = branch_key(worktree);
        let mut transaction = self
            .pool
            .begin()
            .await
            .context("begin the branch's graph")?;
        let made = sqlx::query(
            "INSERT INTO graph_branches (worktree, project, created_at) VALUES (?, ?, ?)
             ON CONFLICT (worktree) DO NOTHING",
        )
        .bind(worktree)
        .bind(project)
        .bind(timestamp_ms()?)
        .execute(&mut *transaction)
        .await
        .context("make the branch's graph")?
        .rows_affected();
        if made == 0 {
            return Ok(());
        }
        sqlx::query(
            "INSERT INTO graph_files (project, path, lines, bytes, hash, modified_ms, summary,
                 summary_hash, written_by, by_user, updated_at, commit_sha, commit_ms,
                 commit_dirty, recorded_at)
             SELECT ?1, path, lines, bytes, hash, modified_ms, summary, summary_hash,
                 written_by, by_user, updated_at, commit_sha, commit_ms, commit_dirty,
                 recorded_at
             FROM graph_files WHERE project = ?2",
        )
        .bind(&key)
        .bind(from)
        .execute(&mut *transaction)
        .await
        .context("copy the graph's files")?;
        sqlx::query(
            "INSERT INTO graph_nodes (file_id, name, kind, line, end_line, summary, tags,
                 source_hash, written_by, by_user, updated_at)
             SELECT b.id, n.name, n.kind, n.line, n.end_line, n.summary, n.tags, n.source_hash,
                 n.written_by, n.by_user, n.updated_at
             FROM graph_nodes n
             JOIN graph_files f ON f.id = n.file_id
             JOIN graph_files b ON b.project = ?1 AND b.path = f.path
             WHERE f.project = ?2",
        )
        .bind(&key)
        .bind(from)
        .execute(&mut *transaction)
        .await
        .context("copy the graph's nodes")?;
        sqlx::query(
            "INSERT INTO graph_edges (from_file, from_node, to_name, kind, removed, source_hash,
                 written_by, by_user, updated_at)
             SELECT * FROM (
                 SELECT b.id AS from_file,
                     CASE e.from_node WHEN 0 THEN 0 ELSE (
                         SELECT bn.id FROM graph_nodes fn
                         JOIN graph_nodes bn ON bn.file_id = b.id AND bn.name = fn.name
                             AND bn.kind = fn.kind
                         WHERE fn.id = e.from_node) END AS from_node,
                     e.to_name, e.kind, e.removed, e.source_hash, e.written_by, e.by_user,
                     e.updated_at
                 FROM graph_edges e
                 JOIN graph_files f ON f.id = e.from_file
                 JOIN graph_files b ON b.project = ?1 AND b.path = f.path
                 WHERE f.project = ?2)
             WHERE from_node IS NOT NULL",
        )
        .bind(&key)
        .bind(from)
        .execute(&mut *transaction)
        .await
        .context("copy the graph's edges")?;
        transaction
            .commit()
            .await
            .context("store the branch's graph")?;
        Ok(())
    }

    /// Notes that a thread writes facts about `path` on the branch, so a merge folds
    /// them. Nothing for a worktree with no graph of its own.
    pub async fn graph_branch_touch(&self, worktree: &str, path: &str) -> Result<()> {
        touch(&mut *self.pool.acquire().await?, worktree, path).await
    }

    /// Folds the facts of the files a thread wrote about on the branch into the graph
    /// keyed `into`: each such file's summary, nodes and edges replace the ones there, so
    /// the branch's corrections and deletions carry over too. A file the target does
    /// not list yet comes with the branch's numbers and a change time that makes the
    /// next refresh measure it. Facts stay tied to the hash they were written against:
    /// where the merged file differs, they are stale. Says how many files it folded.
    pub async fn graph_branch_fold(&self, worktree: &str, into: &str) -> Result<usize> {
        let key = branch_key(worktree);
        let mut transaction = self.pool.begin().await.context("begin the fold")?;
        let paths: Vec<String> = sqlx::query_scalar(
            "SELECT path FROM graph_branch_touched WHERE worktree = ? ORDER BY path",
        )
        .bind(worktree)
        .fetch_all(&mut *transaction)
        .await
        .context("read the branch's files")?;
        let now = timestamp_ms()?;
        let mut folded = 0;
        for path in paths {
            let Some(from) =
                sqlx::query("SELECT * FROM graph_files WHERE project = ? AND path = ?")
                    .bind(&key)
                    .bind(&path)
                    .fetch_optional(&mut *transaction)
                    .await
                    .context("read a file of the branch")?
            else {
                // Gone on the branch: the next refresh drops it where it is merged.
                continue;
            };
            let source: i64 = from.try_get("id")?;
            let target: i64 = sqlx::query_scalar(
                "INSERT INTO graph_files (project, path, lines, bytes, hash, modified_ms,
                     updated_at)
                 VALUES (?, ?, ?, ?, ?, 0, ?)
                 ON CONFLICT (project, path) DO UPDATE SET path = excluded.path
                 RETURNING id",
            )
            .bind(into)
            .bind(&path)
            .bind(from.try_get::<i64, _>("lines")?)
            .bind(from.try_get::<i64, _>("bytes")?)
            .bind(from.try_get::<String, _>("hash")?)
            .bind(now)
            .fetch_one(&mut *transaction)
            .await
            .context("find the file to fold into")?;
            sqlx::query(
                "UPDATE graph_files SET summary = ?, summary_hash = ?, written_by = ?,
                     by_user = ?, updated_at = ?, commit_sha = ?, commit_ms = ?,
                     commit_dirty = ?, recorded_at = ? WHERE id = ?",
            )
            .bind(from.try_get::<String, _>("summary")?)
            .bind(from.try_get::<Option<String>, _>("summary_hash")?)
            .bind(from.try_get::<Option<String>, _>("written_by")?)
            .bind(from.try_get::<bool, _>("by_user")?)
            .bind(from.try_get::<i64, _>("updated_at")?)
            .bind(from.try_get::<Option<String>, _>("commit_sha")?)
            .bind(from.try_get::<Option<i64>, _>("commit_ms")?)
            .bind(from.try_get::<bool, _>("commit_dirty")?)
            .bind(from.try_get::<Option<i64>, _>("recorded_at")?)
            .bind(target)
            .execute(&mut *transaction)
            .await
            .context("fold a summary")?;
            copy_facts(&mut transaction, source, target).await?;
            check_counts(&mut transaction, into, target).await?;
            if let Some(parent) = into.strip_prefix(PREFIX) {
                touch(&mut transaction, parent, &path).await?;
            }
            folded += 1;
        }
        transaction.commit().await.context("store the fold")?;
        Ok(folded)
    }
}

async fn touch(connection: &mut SqliteConnection, worktree: &str, path: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO graph_branch_touched (worktree, path)
         SELECT worktree, ? FROM graph_branches WHERE worktree = ?
         ON CONFLICT (worktree, path) DO NOTHING",
    )
    .bind(path)
    .bind(worktree)
    .execute(connection)
    .await
    .context("note the branch's file")?;
    Ok(())
}

/// Replaces the nodes and edges of the file `target` with those of `source`.
async fn copy_facts(connection: &mut SqliteConnection, source: i64, target: i64) -> Result<()> {
    // The nodes' trigger takes their edges; the file's own edges go here.
    sqlx::query("DELETE FROM graph_nodes WHERE file_id = ?")
        .bind(target)
        .execute(&mut *connection)
        .await
        .context("clear the nodes folded over")?;
    sqlx::query("DELETE FROM graph_edges WHERE from_file = ?")
        .bind(target)
        .execute(&mut *connection)
        .await
        .context("clear the edges folded over")?;
    sqlx::query(
        "INSERT INTO graph_nodes (file_id, name, kind, line, end_line, summary, tags,
             source_hash, written_by, by_user, updated_at)
         SELECT ?1, name, kind, line, end_line, summary, tags, source_hash, written_by,
             by_user, updated_at
         FROM graph_nodes WHERE file_id = ?2",
    )
    .bind(target)
    .bind(source)
    .execute(&mut *connection)
    .await
    .context("fold the nodes")?;
    sqlx::query(
        "INSERT INTO graph_edges (from_file, from_node, to_name, kind, removed, source_hash,
             written_by, by_user, updated_at)
         SELECT * FROM (
             SELECT ?1 AS from_file,
                 CASE e.from_node WHEN 0 THEN 0 ELSE (
                     SELECT t.id FROM graph_nodes s
                     JOIN graph_nodes t ON t.file_id = ?1 AND t.name = s.name
                         AND t.kind = s.kind
                     WHERE s.id = e.from_node) END AS from_node,
                 e.to_name, e.kind, e.removed, e.source_hash, e.written_by, e.by_user,
                 e.updated_at
             FROM graph_edges e WHERE e.from_file = ?2)
         WHERE from_node IS NOT NULL",
    )
    .bind(target)
    .bind(source)
    .execute(&mut *connection)
    .await
    .context("fold the edges")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::branch_key;
    use crate::state::{State, ThreadWorktree, graph::WalkedFile};

    /// The graph has no foreign key to the projects any more: a removed project still
    /// takes its graph along, and its branches' copies too.
    #[tokio::test]
    async fn a_removed_project_takes_its_graph_and_its_branches_along() {
        let state = State::in_memory().await.unwrap();
        state.create_project("p", "p", "", "/p").await.unwrap();
        state.create_thread("chat", "test").await.unwrap();
        state
            .add_thread_worktree(&ThreadWorktree {
                thread_id: "chat".into(),
                dir: "/w".into(),
                worktree_of: "/p".into(),
                project: "/p".into(),
                branch: "agent/w".into(),
                base: "main".into(),
                made_by: "chat".into(),
            })
            .await
            .unwrap();
        let file = WalkedFile {
            path: "a.rs".into(),
            lines: 1,
            bytes: 1,
            hash: "1".repeat(64),
            modified_ms: 1,
        };
        state.graph_update("/p", &[file], &[]).await.unwrap();
        state.graph_branch_open("/w", "/p", "/p").await.unwrap();
        assert_eq!(
            state
                .graph_map(&branch_key("/w"), None)
                .await
                .unwrap()
                .len(),
            1
        );
        state.remove_project("p").await.unwrap();
        assert!(state.graph_map("/p", None).await.unwrap().is_empty());
        assert!(!state.graph_branch("/w").await.unwrap());
        assert!(
            state
                .graph_map(&branch_key("/w"), None)
                .await
                .unwrap()
                .is_empty()
        );
    }
}
