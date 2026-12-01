//! Putting chats and projects in the archive, bringing them back and deleting them for
//! good, through the core; the window follows what it answers and what other clients do.

use std::time::{Duration, Instant};

use dusk_protocol::project::{ArchiveEffect, ProjectRemoval};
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
        self.archive_changed(cx);
    }

    /// Something went into the archive or out of it, here or in another client: the
    /// lists are read again, and the chats on the page follow what they say now.
    pub fn archive_changed(&mut self, cx: &mut Context<Self>) {
        self.reload_projects(cx);
        self.core.call(
            cx,
            |client| async move {
                let archive = client.projects().archived().await?;
                anyhow::Ok((archive, client.threads().list().await?))
            },
            |ws, result, cx| match result {
                Ok((list, threads)) => {
                    ws.list_threads(threads, cx);
                    // A selection keeps only what is still there.
                    let still = |entry: &Entry| match entry {
                        Entry::Project(id) => list.projects.iter().any(|p| p.project.id == *id),
                        Entry::Chat(id) => list.chats.iter().any(|chat| chat.id == *id),
                    };
                    ws.archive.picked.retain(still);
                    ws.archive.list = list;
                    ws.follow_archive(cx);
                    cx.notify();
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// Brings the chats on the page in line with the archive just read. One that went
    /// into it was closed by the core: its transcript stays to read, and is noted. One
    /// that came back is opened again, so it can be written to; one that is gone, deleted
    /// from the archive here or elsewhere, leaves the page.
    fn follow_archive(&mut self, cx: &mut Context<Self>) {
        let on_page: Vec<String> = self.chats.keys().cloned().collect();
        for id in on_page {
            if self.archive.hides(&id) {
                self.archive.closed.insert(id);
            }
        }
        let back: Vec<String> = (self.archive.closed.iter())
            .filter(|id| !self.archive.hides(id))
            .cloned()
            .collect();
        for id in back {
            self.archive.closed.remove(&id);
            if !self.threads.iter().any(|thread| thread.id == id) {
                self.forget_chat(&id, cx);
                continue;
            }
            self.chats.remove(&id);
            if self.shown.as_deref() == Some(id.as_str()) {
                self.shown = None;
                self.open_chat(&id, cx);
            }
        }
    }

    /// Whether the shown chat is archived: it is read, and nothing is done in it.
    pub fn reads_archived(&self) -> bool {
        (self.shown.as_deref()).is_some_and(|shown| self.archive.hides(shown))
    }

    /// For an action on the shown chat that an archived one does not take: says so and
    /// answers true.
    pub fn refuses_archived(&mut self, cx: &mut Context<Self>) -> bool {
        let archived = self.reads_archived();
        if archived {
            self.toast("This chat is archived. Restore it first.".to_owned(), cx);
        }
        archived
    }

    /// Archives a chat. When something runs in it the user is asked first, with what
    /// stops; the chat leaves the sidebar once the core has archived it.
    pub fn archive_chat(&mut self, thread_id: &str, cx: &mut Context<Self>) {
        self.chat_menu = None;
        cx.notify();
        let thread = self.threads.iter().find(|thread| thread.id == thread_id);
        if thread.is_some_and(|thread| thread.temporary) {
            return self.toast(
                "A temporary chat is not archived; it goes when duskcode closes.".to_owned(),
                cx,
            );
        }
        let name = thread
            .and_then(|thread| thread.title.clone())
            .unwrap_or_else(|| "New chat".to_owned());
        let id = thread_id.to_owned();
        let entry = Entry::Chat(id.clone());
        self.core.call(
            cx,
            move |client| async move { client.threads().archive_effect(&id).await },
            move |ws, result, cx| ws.archive_asked(entry, format!("\"{name}\""), result, cx),
        );
    }

    /// Archives a project with its chats; its folder is not touched. Asks first when
    /// something runs in them.
    pub fn archive_project(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(project) = self.projects.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        let id = id.to_owned();
        let entry = Entry::Project(id.clone());
        self.core.call(
            cx,
            move |client| async move { client.projects().archive_effect(&id).await },
            move |ws, result, cx| ws.archive_asked(entry, project.name, result, cx),
        );
    }

    /// With nothing running the entry is archived at once; else the user decides first.
    fn archive_asked(
        &mut self,
        entry: Entry,
        name: String,
        effect: anyhow::Result<ArchiveEffect>,
        cx: &mut Context<Self>,
    ) {
        match effect {
            Ok(effect) if effect.is_empty() => self.archive_now(entry, name, effect, cx),
            Ok(effect) => {
                self.modal = Some(Modal::Archive {
                    entry,
                    name,
                    effect,
                });
                cx.notify();
            }
            Err(error) => self.fail(error, cx),
        }
    }

    /// The yes of the question `archive_asked` put.
    pub fn archive_confirmed(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Archive {
            entry,
            name,
            effect,
        }) = &self.modal
        else {
            return;
        };
        let (entry, name, effect) = (entry.clone(), name.clone(), *effect);
        self.drop_modal();
        self.archive_now(entry, name, effect, cx);
    }

    /// Archives through the core. Only once it answered does the window forget the
    /// chats: a refusal leaves their drafts and pins as they were.
    fn archive_now(
        &mut self,
        entry: Entry,
        name: String,
        effect: ArchiveEffect,
        cx: &mut Context<Self>,
    ) {
        let asked = entry.clone();
        self.core.call(
            cx,
            move |client| async move {
                match &asked {
                    Entry::Chat(id) => client.threads().archive(id, true).await,
                    Entry::Project(id) => client.projects().archive(id, true).await,
                }
            },
            move |ws, result, cx| {
                match result {
                    Ok(()) => {
                        ws.archived(&entry, cx);
                        let text = match effect.is_empty() {
                            true => format!("Archived {name}"),
                            false => format!("Archived {name}; stopped {}", effect.words()),
                        };
                        ws.offer_undo(entry, text, cx);
                    }
                    Err(error) => ws.fail(error, cx),
                }
                ws.archive_changed(cx);
            },
        );
    }

    /// The entry was archived: its chats leave the sidebar, with their drafts and pins,
    /// which a restore does not give back.
    fn archived(&mut self, entry: &Entry, cx: &mut Context<Self>) {
        let chats: Vec<String> = match entry {
            Entry::Chat(id) => vec![id.clone()],
            Entry::Project(id) => {
                let dir = (self.projects.iter())
                    .find(|project| project.id == *id)
                    .map(|project| project.dir.to_string_lossy().into_owned());
                let chats = (self.threads.iter())
                    .filter(|thread| dir.is_some() && thread.project == dir)
                    .map(|thread| thread.id.clone())
                    .collect();
                self.projects.retain(|project| project.id != *id);
                if self.project.as_deref() == Some(id.as_str()) {
                    self.select_project(None, cx);
                }
                // The project's own window, which Archive was pressed in.
                if matches!(self.modal, Some(Modal::Project(_))) {
                    self.drop_modal();
                }
                chats
            }
        };
        for chat in &chats {
            self.forget_chat(chat, cx);
        }
        self.threads.retain(|thread| !chats.contains(&thread.id));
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

    /// Brings entries back. A chat shown to read is opened again as a chat to write to,
    /// once the lists say it is back (`follow_archive`).
    pub fn restore(&mut self, entries: Vec<Entry>, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move {
                for entry in entries {
                    match entry {
                        Entry::Chat(id) => client.threads().archive(&id, false).await?,
                        Entry::Project(id) => client.projects().archive(&id, false).await?,
                    }
                }
                anyhow::Ok(())
            },
            move |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
                ws.archive_changed(cx);
            },
        );
    }

    /// Asks before entries are deleted for good: one chat or one project as their own
    /// deletes ask; several at once in one window, each project with what the core says
    /// its removal takes and keeps.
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
            _ => {
                let projects: Vec<(String, String)> = (entries.iter())
                    .filter_map(|entry| match entry {
                        Entry::Project(id) => Some(id.clone()),
                        Entry::Chat(_) => None,
                    })
                    .map(|id| {
                        let name = (self.archive.list.projects.iter())
                            .find(|project| project.project.id == id)
                            .map_or_else(|| id.clone(), |project| project.project.name.clone());
                        (id, name)
                    })
                    .collect();
                self.core.call(
                    cx,
                    move |client| async move {
                        let mut removals = Vec::new();
                        for (id, name) in projects {
                            removals.push((name, client.projects().removal(&id).await?));
                        }
                        anyhow::Ok(removals)
                    },
                    move |ws, result, cx| match result {
                        Ok(removals) => {
                            ws.modal = Some(Modal::DeleteArchived { entries, removals });
                            cx.notify();
                        }
                        Err(error) => ws.fail(error, cx),
                    },
                );
            }
        }
        cx.notify();
    }

    /// Deletes the entries asked about, one by one through the core's own deletes.
    pub fn delete_archived(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::DeleteArchived { entries, .. }) = &self.modal else {
            return;
        };
        let entries = entries.clone();
        self.drop_modal();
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
                    ws.archive.closed.insert(id.clone());
                    ws.show(id, cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}

/// What deleting several entries of the archive asks: the count, then for each project
/// what its removal takes and keeps, then what holds for all of them.
pub fn question(entries: &[Entry], removals: &[(String, ProjectRemoval)]) -> (String, Vec<String>) {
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
    let mut about = Vec::new();
    for (name, removal) in removals {
        let mut line = format!(
            "{name}: {}",
            crate::ui::widgets::count(removal.chats as usize, "chat")
        );
        if !removal.kept.is_empty() {
            line.push_str("; these branches have work and are kept:");
        }
        about.push(line);
        for kept in &removal.kept {
            about.push(format!("- {} ({})", kept.branch, kept.why));
        }
    }
    about.push(
        "Their messages and files in the workspace are erased; branches with work and the \
         project folders stay. This cannot be undone."
            .to_owned(),
    );
    (format!("Delete {}?", parts.join(" and ")), about)
}
