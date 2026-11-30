//! Removing a project with its chats.

use crate::{
    project::{self, removal},
    runtime::{Runtime, agent::Input},
};
use anyhow::Result;
use dusk_protocol::project::ProjectRemoval;
use tracing::info;

impl Runtime {
    /// What removing the project would delete, and the branches it would keep.
    pub async fn project_removal(&self, id: &str) -> Result<ProjectRemoval> {
        let state = &self.launcher.state;
        project::find(state, id).await?;
        let chats = state.project_chats(id).await?.len();
        let threads = state.project_threads_all(id).await?;
        let mut kept = Vec::new();
        for worktree in state.worktrees_of(&threads).await? {
            kept.extend(removal::work_left(&worktree).await);
        }
        Ok(ProjectRemoval {
            chats: u32::try_from(chats).unwrap_or(u32::MAX),
            kept,
        })
    }

    /// Deletes the project and its chats: their agents and jobs are stopped first, then
    /// the records go in one transaction, then what they left on disk. The caller has
    /// closed the chats it keeps open.
    pub async fn remove_project(&self, id: &str) -> Result<()> {
        let launcher = &self.launcher;
        let state = &launcher.state;
        let project = project::find(state, id).await?;
        let threads = state.project_threads_all(id).await?;
        for thread in &threads {
            if let Some(mailbox) = launcher.mailboxes.get(thread).await {
                mailbox.send(Input::Cancel);
            }
        }
        launcher.jobs.stop_owned(&threads).await;
        let worktrees = state.worktrees_of(&threads).await?;
        let folders = state.remove_project(id).await?;
        for worktree in &worktrees {
            removal::remove_worktree(worktree).await;
        }
        removal::remove_folders(&launcher.paths, &project, &folders).await;
        info!("project {id} removed with {} threads", threads.len());
        Ok(())
    }
}
