//! The archive inside the chats list (Ctrl+L, then `A`, or /archive): the projects and
//! chats put away, newest first, to restore or delete for good. Nothing in it runs.

use dusk_protocol::project::Archive;

/// One entry of the archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveEntry {
    Project(String),
    Chat(String),
}

/// What the archive asks of the core.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveAction {
    /// Opens the chats list on its archive, read from the core.
    Open,
    /// Reads the archive again where it is shown: another client changed it.
    Refresh,
    /// Puts a chat away, after `x` twice on its row.
    Chat(String),
    Restore(ArchiveEntry),
    /// Deletes for good, after `y`: the chat delete or the project removal.
    Delete(ArchiveEntry),
}

#[derive(Default)]
pub struct ArchiveView {
    pub list: Archive,
    pub selected: usize,
    /// `d` asked "Delete for good? y/n" for the chosen entry.
    pub deleting: bool,
}

impl ArchiveView {
    /// The projects, then the chats, each newest first as the core lists them.
    pub fn rows(&self) -> Vec<ArchiveEntry> {
        let projects = (self.list.projects.iter())
            .map(|project| ArchiveEntry::Project(project.project.id.clone()));
        let chats = (self.list.chats.iter()).map(|chat| ArchiveEntry::Chat(chat.id.clone()));
        projects.chain(chats).collect()
    }

    pub fn chosen(&self) -> Option<ArchiveEntry> {
        self.rows().get(self.selected).cloned()
    }

    /// The chosen entry's name, for the delete question.
    pub fn name(&self, entry: &ArchiveEntry) -> String {
        match entry {
            ArchiveEntry::Project(id) => (self.list.projects.iter())
                .find(|project| project.project.id == *id)
                .map(|project| format!("the project {}", project.project.name)),
            ArchiveEntry::Chat(id) => (self.list.chats.iter())
                .find(|chat| chat.id == *id)
                .map(|chat| format!("\"{}\"", chat.title.as_deref().unwrap_or("New chat"))),
        }
        .unwrap_or_else(|| "this entry".to_owned())
    }

    pub fn clamp(&mut self) {
        self.selected = self.selected.min(self.rows().len().saturating_sub(1));
    }
}
