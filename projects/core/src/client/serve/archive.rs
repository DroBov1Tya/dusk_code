//! Putting chats and projects in the archive and bringing them back: what is open of
//! them closes first, and every client that lists them hears `Event::ArchiveChanged`.

use super::Server;
use super::publish::{archive_changed, publish};
use anyhow::Result;
use dusk_protocol::client::{Event, Response};

impl Server {
    /// Closes the chat, as deleting it does, and archives it.
    pub(super) async fn archive_thread(&mut self, thread_id: String) -> Result<Response> {
        self.close(&thread_id).await;
        self.user_runs
            .stop_threads(std::slice::from_ref(&thread_id));
        if self.runtime.archive_thread(&thread_id).await? {
            self.archive_changed_thread(thread_id);
        }
        Ok(Response::Done)
    }

    pub(super) async fn unarchive_thread(&mut self, thread_id: String) -> Result<Response> {
        if self.runtime.unarchive_thread(&thread_id).await? {
            self.archive_changed_thread(thread_id);
        }
        Ok(Response::Done)
    }

    /// Closes the project's chats, as removing it does, and archives it.
    pub(super) async fn archive_project(&mut self, id: String) -> Result<Response> {
        let threads = self.runtime.state().project_threads_all(&id).await?;
        for thread in &threads {
            self.close(thread).await;
        }
        self.user_runs.stop_threads(&threads);
        if self.runtime.archive_project(&id).await? {
            archive_changed(&self.subscribers, &id);
        }
        Ok(Response::Done)
    }

    pub(super) async fn unarchive_project(&mut self, id: String) -> Result<Response> {
        if self.runtime.unarchive_project(&id).await? {
            archive_changed(&self.subscribers, &id);
        }
        Ok(Response::Done)
    }

    pub(super) fn archive_changed_thread(&self, thread_id: String) {
        let event = Event::ArchiveChanged {
            thread_id: Some(thread_id),
        };
        publish(&self.subscribers, event);
    }
}
