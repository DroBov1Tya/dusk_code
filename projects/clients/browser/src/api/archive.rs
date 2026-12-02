//! The archive: putting chats and projects away, bringing them back, and listing it.

use dusk_protocol::{
    client::{ProjectRequest, Response, ThreadRequest},
    project::{Archive, ArchiveEffect},
};

use super::*;

/// Puts the chat in the archive, or (`false`) brings it back.
pub async fn archive_thread(thread_id: &str, archived: bool) -> Res<()> {
    let thread_id = thread_id.to_owned();
    done(thread(match archived {
        true => ThreadRequest::Archive { thread_id },
        false => ThreadRequest::Unarchive { thread_id },
    }))
    .await
}

/// Puts the project with its chats in the archive, or (`false`) brings it back.
pub async fn archive_project(id: &str, archived: bool) -> Res<()> {
    let id = id.to_owned();
    done(project(match archived {
        true => ProjectRequest::Archive { id },
        false => ProjectRequest::Unarchive { id },
    }))
    .await
}

/// What archiving the chat would stop: its turn, its team, its jobs.
pub async fn thread_archive_effect(thread_id: &str) -> Res<ArchiveEffect> {
    let thread_id = thread_id.to_owned();
    ask!(thread(ThreadRequest::ArchiveEffect { thread_id }), Response::ArchiveEffect(e) => e)
}

/// What archiving the project would stop in its chats.
pub async fn project_archive_effect(id: &str) -> Res<ArchiveEffect> {
    let id = id.to_owned();
    ask!(project(ProjectRequest::ArchiveEffect { id }), Response::ArchiveEffect(e) => e)
}

pub async fn archived() -> Res<Archive> {
    ask!(project(ProjectRequest::Archived), Response::Archive(a) => a)
}
