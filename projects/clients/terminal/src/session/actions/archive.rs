//! The archive with the core: putting a chat away from the chats list, and the archive's
//! own view, which restores an entry or deletes it for good through the plain deletes.

use anyhow::Result;
use dusk_core::client::Client;

use crate::app::{
    App, Panel, ThreadList,
    archive::{ArchiveAction, ArchiveEntry, ArchiveView},
};
use crate::session::{
    prefs::Prefs,
    thread::{OpenThread, close},
};

pub async fn apply(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    action: ArchiveAction,
) {
    let result: Result<()> = async {
        match action {
            ArchiveAction::Open => {
                if !matches!(app.panel, Some(Panel::Threads(_))) {
                    let mut threads = client.threads().list().await?;
                    threads.retain(|thread| thread.parent_thread_id.is_none());
                    threads.sort_by_key(|thread| std::cmp::Reverse(thread.active_at));
                    let pinned = Prefs::load().pinned;
                    let list = ThreadList::new(threads, app.thread_id.as_deref(), pinned);
                    app.panel = Some(Panel::Threads(list));
                }
                reload(client, app).await?;
            }
            ArchiveAction::Refresh => {
                if matches!(&app.panel, Some(Panel::Threads(list)) if list.view.archive.is_some()) {
                    reload(client, app).await?;
                }
            }
            ArchiveAction::Chat(thread_id) => archive_chat(client, app, open, thread_id).await?,
            ArchiveAction::Restore(entry) => {
                match &entry {
                    ArchiveEntry::Chat(id) => client.threads().archive(id, false).await?,
                    ArchiveEntry::Project(id) => client.projects().archive(id, false).await?,
                }
                reload(client, app).await?;
                relist(client, app).await?;
                app.flash = Some("Restored".into());
            }
            ArchiveAction::Delete(entry) => {
                match &entry {
                    ArchiveEntry::Chat(id) => client.threads().delete(id).await?,
                    ArchiveEntry::Project(id) => client.projects().remove(id).await?,
                }
                reload(client, app).await?;
                app.flash = Some("Deleted".into());
            }
        }
        Ok(())
    }
    .await;
    if let Err(error) = result {
        app.flash = Some(format!("{error:#}"));
    }
}

/// Puts a chat away. The one on screen closes first and a new chat takes its place; a
/// tab that holds it let go of it before (`session::tabs::take`). Its pin goes and does
/// not come back.
async fn archive_chat(
    client: &Client,
    app: &mut App,
    open: &mut Option<OpenThread>,
    thread_id: String,
) -> Result<()> {
    if app.tab_of(&thread_id).is_some() {
        app.flash =
            Some("This chat is still open in another tab; close that tab, then archive it".into());
        return Ok(());
    }
    let shown = app.thread_id.as_deref() == Some(thread_id.as_str());
    // What it stops is said once it is archived; the second `x` was the yes.
    let effect = client.threads().archive_effect(&thread_id).await?;
    if shown {
        close(client, open.take()).await;
    }
    if let Err(error) = client.threads().archive(&thread_id, true).await {
        // The chat stays on screen; its next message opens it again.
        if shown {
            let mut kept = OpenThread::new(thread_id);
            kept.ended = true;
            *open = Some(kept);
        }
        return Err(error);
    }
    if shown {
        let panel = app.panel.take();
        app.open(None, None, &[]);
        app.panel = panel;
    }
    Prefs::change(|prefs| prefs.pin(&thread_id, false));
    if let Some(Panel::Threads(list)) = &mut app.panel {
        list.threads.retain(|thread| thread.id != thread_id);
        list.view.pinned.retain(|id| *id != thread_id);
        list.view
            .found
            .1
            .retain(|found| found.thread_id != thread_id);
        list.clamp();
    }
    app.flash = Some(match effect.is_empty() {
        true => "Archived; A in this list shows the archive".into(),
        false => format!(
            "Archived; stopped {}. A in this list shows the archive",
            effect.words()
        ),
    });
    Ok(())
}

/// Reads the archive into the open chats list, which shows it.
async fn reload(client: &Client, app: &mut App) -> Result<()> {
    let archive = client.projects().archived().await?;
    if let Some(Panel::Threads(list)) = &mut app.panel {
        let view = list.view.archive.get_or_insert_with(ArchiveView::default);
        view.list = archive;
        view.clamp();
    }
    Ok(())
}

/// Every project's chats again, with what came back.
async fn relist(client: &Client, app: &mut App) -> Result<()> {
    let mut threads = client.threads().list().await?;
    threads.retain(|thread| thread.parent_thread_id.is_none());
    threads.sort_by_key(|thread| std::cmp::Reverse(thread.active_at));
    if let Some(Panel::Threads(list)) = &mut app.panel {
        list.threads = threads;
        list.view.all = true;
        list.clamp();
    }
    Ok(())
}
