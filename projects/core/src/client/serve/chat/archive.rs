//! Putting chats and projects in the archive and bringing them back: the mark is set
//! first, then what is open of them closes and what runs in them stops, and every client
//! that lists them hears `Event::ArchiveChanged`.

use super::super::Server;
use super::super::publish::{archive_changed, publish};
use anyhow::Result;
use dusk_protocol::client::{Event, Response};

impl Server {
    /// Archives the chat, then closes it as deleting it does and stops what runs in it.
    pub(in crate::client::serve) async fn archive_thread(
        &mut self,
        thread_id: String,
    ) -> Result<Response> {
        // Refused before anything is stopped: an agent's thread, a temporary chat.
        let changed = self.runtime.archive_thread(&thread_id).await?;
        self.close(&thread_id).await;
        self.user_runs
            .stop_threads(std::slice::from_ref(&thread_id));
        let stopped = self
            .runtime
            .stop_archived(std::slice::from_ref(&thread_id))
            .await;
        if changed {
            self.archive_changed_thread(thread_id);
        }
        stopped?;
        Ok(Response::Done)
    }

    pub(in crate::client::serve) async fn unarchive_thread(
        &mut self,
        thread_id: String,
    ) -> Result<Response> {
        if self.runtime.unarchive_thread(&thread_id).await? {
            self.archive_changed_thread(thread_id);
        }
        Ok(Response::Done)
    }

    /// Archives the project, then closes its chats as removing it does and stops what
    /// runs in them.
    pub(in crate::client::serve) async fn archive_project(
        &mut self,
        id: String,
    ) -> Result<Response> {
        let changed = self.runtime.archive_project(&id).await?;
        let state = self.runtime.state();
        let threads = state.project_threads_all(&id).await?;
        let chats = state.project_chats(&id).await?;
        for thread in &threads {
            self.close(thread).await;
        }
        self.user_runs.stop_threads(&threads);
        let stopped = self.runtime.stop_archived(&chats).await;
        if changed {
            archive_changed(&self.subscribers, &id);
        }
        stopped?;
        Ok(Response::Done)
    }

    pub(in crate::client::serve) async fn unarchive_project(
        &mut self,
        id: String,
    ) -> Result<Response> {
        if self.runtime.unarchive_project(&id).await? {
            archive_changed(&self.subscribers, &id);
        }
        Ok(Response::Done)
    }

    pub(in crate::client::serve) fn archive_changed_thread(&self, thread_id: String) {
        let event = Event::ArchiveChanged {
            thread_id: Some(thread_id),
        };
        publish(&self.subscribers, event);
    }
}
