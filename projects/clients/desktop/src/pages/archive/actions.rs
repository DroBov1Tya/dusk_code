//! Putting chats and projects in the archive, bringing them back and deleting them for
//! good, through the core; the window follows what it answers and what other clients do.

use std::time::{Duration, Instant};

use gpui_kit::*;

use super::Entry;
use crate::{
    modal::Modal,
    pages::chat::transcript::Transcript,
    workspace::{Center, Workspace},
};

/// How long Undo is offered after something was archived.
const UNDO_SHOWN: Duration = Duration::from_secs(6);

impl Workspace {
    pub fn open_archive(&mut self, cx: &mut Context<Self>) {
        self.center = Center::Archive;
        self.reload_archive(cx);
    }

    pub fn reload_archive(&mut self, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            |client| async move { client.projects().archived().await },
            |ws, result, cx| match result {
                Ok(list) => {
                    // A selection keeps only what is still there.
                    let still = |entry: &Entry| match entry {
                        Entry::Project(id) => list.projects.iter().any(|p| p.project.id == *id),
                        Entry::Chat(id) => list.chats.iter().any(|chat| chat.id == *id),
                    };
                    ws.archive.picked.retain(still);
                    ws.archive.list = list;
                    cx.notify();
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// Something went into the archive or out of it, here or in another client: the
    /// lists are read again.
    pub fn archive_changed(&mut self, cx: &mut Context<Self>) {
        self.reload_threads(cx);
        self.reload_projects(cx);
        self.reload_archive(cx);
    }

    /// Archives a chat: it leaves the sidebar at once and loses its pin, which a restore
    /// does not give back.
    pub fn archive_chat(&mut self, thread_id: &str, cx: &mut Context<Self>) {
        self.chat_menu = None;
        let title = (self.threads.iter())
            .find(|thread| thread.id == thread_id)
            .and_then(|thread| thread.title.clone())
            .unwrap_or_else(|| "New chat".to_owned());
        self.threads.retain(|thread| thread.id != thread_id);
        self.forget_chat(thread_id, cx);
        let id = thread_id.to_owned();
        let entry = Entry::Chat(id.clone());
        self.core.call(
            cx,
            move |client| async move { client.threads().archive(&id, true).await },
            move |ws, result, cx| {
                match result {
                    Ok(()) => ws.offer_undo(entry, format!("Archived \"{title}\""), cx),
                    Err(error) => ws.fail(error, cx),
                }
                ws.archive_changed(cx);
            },
        );
        cx.notify();
    }

    /// Archives a project with its chats; its folder is not touched.
    pub fn archive_project(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(project) = self.projects.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        let dir = project.dir.to_string_lossy().into_owned();
        let chats: Vec<String> = (self.threads.iter())
            .filter(|thread| thread.project.as_deref() == Some(dir.as_str()))
            .map(|thread| thread.id.clone())
            .collect();
        for chat in &chats {
            self.forget_chat(chat, cx);
        }
        self.threads.retain(|thread| !chats.contains(&thread.id));
        self.projects.retain(|p| p.id != id);
        if self.project.as_deref() == Some(id) {
            self.select_project(None, cx);
        }
        self.modal = None;
        let id = id.to_owned();
        let entry = Entry::Project(id.clone());
        self.core.call(
            cx,
            move |client| async move { client.projects().archive(&id, true).await },
            move |ws, result, cx| {
                match result {
                    Ok(()) => ws.offer_undo(entry, format!("Archived {}", project.name), cx),
                    Err(error) => ws.fail(error, cx),
                }
                ws.archive_changed(cx);
            },
        );
        cx.notify();
    }

    fn offer_undo(&mut self, entry: Entry, text: String, cx: &mut Context<Self>) {
        let since = Instant::now();
        self.archive.undo = Some((since, entry, text));
        cx.notify();
        cx.spawn(async move |ws, cx| {
            cx.background_executor().timer(UNDO_SHOWN).await;
            let _ = ws.update(cx, |ws, cx| {
                if ws
                    .archive
                    .undo
                    .as_ref()
                    .is_some_and(|(at, ..)| *at == since)
                {
                    ws.archive.undo = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Brings entries back. A chat shown to read is shown again as an open chat.
    pub fn restore(&mut self, entries: Vec<Entry>, cx: &mut Context<Self>) {
        let shown = self.shown.clone().filter(|id| self.archive.hides(id));
        if let Some(shown) = &shown {
            // Opened again once it is back, so it is resumed and can be written to.
            self.chats.remove(shown);
        }
        self.core.call(
            cx,
            move |client| async move {
                for entry in entries {
                    match entry {
                        Entry::Chat(id) => client.threads().archive(&id, false).await?,
                        Entry::Project(id) => client.projects().archive(&id, false).await?,
                    }
                }
                client.threads().list().await
            },
            move |ws, result, cx| {
                match result {
                    Ok(mut threads) => {
                        threads.retain(|thread| thread.parent_thread_id.is_none());
                        threads.sort_by_key(|thread| std::cmp::Reverse(thread.active_at));
                        ws.threads = threads;
                        if let Some(shown) = shown {
                            ws.shown = None;
                            ws.open_chat(&shown, cx);
                        }
                    }
                    Err(error) => ws.fail(error, cx),
                }
                ws.archive_changed(cx);
            },
        );
    }

    /// Asks before entries are deleted for good: one chat or one project as their own
    /// deletes ask, several at once by counting them.
    pub fn ask_delete_archived(&mut self, entries: Vec<Entry>, cx: &mut Context<Self>) {
        match entries.as_slice() {
            [] => {}
            [Entry::Chat(id)] => {
                let title = (self.archive.list.chats.iter())
                    .find(|chat| chat.id == *id)
                    .and_then(|chat| chat.title.clone())
                    .unwrap_or_else(|| "New chat".to_owned());
                self.modal = Some(Modal::Delete {
                    thread_id: id.clone(),
                    title,
                });
            }
            [Entry::Project(id)] => self.ask_remove_project(id, cx),
            _ => self.modal = Some(Modal::DeleteArchived { entries }),
        }
        cx.notify();
    }

    /// Deletes the entries asked about, one by one through the core's own deletes.
    pub fn delete_archived(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::DeleteArchived { entries }) = self.modal.take() else {
            return;
        };
        self.archive.picked.clear();
        self.core.call(
            cx,
            move |client| async move {
                for entry in entries {
                    match entry {
                        Entry::Chat(id) => client.threads().delete(&id).await?,
                        Entry::Project(id) => client.projects().remove(&id).await?,
                    }
                }
                anyhow::Ok(())
            },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
                ws.archive_changed(cx);
            },
        );
        cx.notify();
    }

    /// An archived chat opened by its id, from the archive, a link or a badge: its
    /// messages are read and shown, and nothing is started in it.
    pub fn open_archived(&mut self, thread_id: &str, cx: &mut Context<Self>) {
        if self.chats.contains_key(thread_id) {
            self.show(thread_id.to_owned(), cx);
            return;
        }
        let id = thread_id.to_owned();
        let asked = id.clone();
        self.core.call(
            cx,
            move |client| async move { client.threads().messages(&asked).await },
            move |ws, result, cx| match result {
                Ok(history) => {
                    ws.chats
                        .insert(id.clone(), Transcript::from_history(&history));
                    ws.show(id, cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}

/// What deleting several entries of the archive asks.
pub fn question(entries: &[Entry]) -> (String, String) {
    let chats = entries
        .iter()
        .filter(|entry| matches!(entry, Entry::Chat(_)))
        .count();
    let projects = entries.len() - chats;
    let mut parts = Vec::new();
    if projects > 0 {
        parts.push(format!(
            "{} with their chats",
            crate::ui::widgets::count(projects, "project")
        ));
    }
    if chats > 0 {
        parts.push(crate::ui::widgets::count(chats, "chat"));
    }
    (
        format!("Delete {}?", parts.join(" and ")),
        "Their messages and files in the workspace are erased; branches with work and the \
         project folders stay. This cannot be undone."
            .to_owned(),
    )
}
