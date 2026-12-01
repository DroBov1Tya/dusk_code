//! Putting chats and projects in the archive and bringing them back. Nothing archived
//! runs: its turns, jobs and team stop before it is marked.

use crate::{
    project,
    runtime::{Launcher, Runtime, agent::Input},
    state::TeamError,
};
use anyhow::Result;
use dusk_protocol::project::Archive;
use tracing::warn;

impl Runtime {
    /// Stops what runs in the chat and archives it; `false` when it was archived
    /// already. The caller has closed the chat it keeps open.
    pub async fn archive_thread(&self, thread_id: &str) -> Result<bool> {
        let launcher = self.of(thread_id).await;
        stop_chats(launcher, &[thread_id.to_owned()]).await?;
        launcher.state.archive_thread(thread_id).await
    }

    pub async fn unarchive_thread(&self, thread_id: &str) -> Result<bool> {
        self.state_of(thread_id)
            .await
            .unarchive_thread(thread_id)
            .await
    }

    /// Stops what runs in the project's chats and archives it with them. The caller has
    /// closed the chats it keeps open.
    pub async fn archive_project(&self, id: &str) -> Result<bool> {
        let launcher = &self.launcher;
        project::find(&launcher.state, id).await?;
        let chats = launcher.state.project_chats(id).await?;
        stop_chats(launcher, &chats).await?;
        launcher.state.archive_project(id).await
    }

    pub async fn unarchive_project(&self, id: &str) -> Result<bool> {
        self.launcher.state.unarchive_project(id).await
    }

    pub async fn archive(&self) -> Result<Archive> {
        self.launcher.state.archive().await
    }

    /// Whether the chat of `thread_id`, or its project, is archived; temporary chats
    /// are never.
    pub async fn thread_archived(&self, thread_id: &str) -> Result<bool> {
        self.state_of(thread_id)
            .await
            .thread_archived(thread_id)
            .await
    }
}

/// Ends the chats' teams at once, then cancels the turns of the chats and their agents
/// and stops their jobs, as deleting them does.
async fn stop_chats(launcher: &Launcher, chats: &[String]) -> Result<()> {
    let mut threads = Vec::new();
    for chat in chats {
        match launcher.team_cancel(chat).await {
            Ok(_) | Err(TeamError::NoTeam | TeamError::Ended(_)) => {}
            Err(error) => warn!("thread {chat}: cannot stop its team: {error}"),
        }
        threads.push(chat.clone());
        threads.extend(launcher.state.descendant_threads(chat).await?);
    }
    for thread in &threads {
        if let Some(mailbox) = launcher.mailboxes.get(thread).await {
            mailbox.send(Input::Cancel);
        }
    }
    launcher.jobs.stop_owned(&threads).await;
    Ok(())
}
