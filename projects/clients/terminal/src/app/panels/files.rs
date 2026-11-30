//! /files: the project's folder to browse, the files this chat changed, and the outputs
//! the agents wrote, with a read-only viewer for a text file.

use std::path::PathBuf;

use dusk_protocol::project::{Change, FileEntry, OutputFile};

/// What the files panel asks of the core.
pub enum FilesAction {
    /// Find this session's project and open the panel at its top folder.
    Open,
    /// The entries of a folder of the project, relative to it; `""` is its top.
    Folder(String),
    Changed,
    Outputs,
    /// A project file, by its absolute path, into the viewer.
    Read(PathBuf),
    /// An output, by its absolute path, into the viewer.
    ReadOutput(PathBuf),
    DeleteOutput(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FilesTab {
    #[default]
    Project,
    Changed,
    Outputs,
}

impl FilesTab {
    pub const ALL: [Self; 3] = [Self::Project, Self::Changed, Self::Outputs];

    pub fn label(self) -> &'static str {
        match self {
            Self::Project => "files",
            Self::Changed => "changed by this chat",
            Self::Outputs => "outputs",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Project => Self::Changed,
            Self::Changed => Self::Outputs,
            Self::Outputs => Self::Project,
        }
    }
}

#[derive(Default)]
pub struct FilesView {
    pub tab: FilesTab,
    /// The folder project paths are relative to: the project's, or the chat's worktree.
    pub root: Option<PathBuf>,
    pub project_id: Option<String>,
    /// The folder browsed, relative to `root`; `""` is its top.
    pub folder: String,
    pub entries: Vec<FileEntry>,
    pub changed: Vec<Change>,
    pub outputs: Vec<OutputFile>,
    pub selected: usize,
    pub viewer: Option<Viewer>,
    /// The chosen output's deletion waits for `y`.
    pub deleting: bool,
    pub note: Option<Result<String, String>>,
    pub hits: Vec<(u16, usize)>,
}

impl FilesView {
    /// How many rows the tab shown lists.
    pub fn count(&self) -> usize {
        match self.tab {
            FilesTab::Project => self.entries.len() + usize::from(!self.folder.is_empty()),
            FilesTab::Changed => self.changed.len(),
            FilesTab::Outputs => self.outputs.len(),
        }
    }

    /// The folder above the browsed one, `""` at the top.
    pub fn parent(&self) -> String {
        match self.folder.rsplit_once('/') {
            Some((parent, _)) => parent.to_owned(),
            None => String::new(),
        }
    }

    /// The project entry of a row: in a subfolder row 0 goes up.
    pub fn entry(&self, row: usize) -> Option<&FileEntry> {
        let skip = usize::from(!self.folder.is_empty());
        row.checked_sub(skip).and_then(|row| self.entries.get(row))
    }

    /// What Enter does on the chosen row.
    pub fn open(&self) -> Option<FilesAction> {
        match self.tab {
            FilesTab::Project if !self.folder.is_empty() && self.selected == 0 => {
                Some(FilesAction::Folder(self.parent()))
            }
            FilesTab::Project => {
                let entry = self.entry(self.selected)?;
                if entry.is_dir {
                    Some(FilesAction::Folder(entry.path.clone()))
                } else {
                    Some(FilesAction::Read(self.root.as_ref()?.join(&entry.path)))
                }
            }
            FilesTab::Changed => {
                let change = self.changed.get(self.selected)?;
                Some(FilesAction::Read(self.root.as_ref()?.join(&change.path)))
            }
            FilesTab::Outputs => {
                let output = self.outputs.get(self.selected)?;
                Some(FilesAction::ReadOutput(output.path.clone()))
            }
        }
    }
}

/// A file open to read, cut to the window; markdown drawn, other text numbered.
pub struct Viewer {
    pub title: String,
    /// `None`: not text, so not shown.
    pub text: Option<String>,
    /// The file is longer than what is shown.
    pub truncated: bool,
    /// The top line in view.
    pub row: usize,
}

impl Viewer {
    pub fn new(title: String, text: Option<String>) -> Self {
        Self {
            title,
            text,
            truncated: false,
            row: 0,
        }
    }

    /// Whether it is drawn as markdown rather than as numbered lines.
    pub fn markdown(&self) -> bool {
        let lower = self.title.to_ascii_lowercase();
        lower.ends_with(".md") || lower.ends_with(".markdown")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, is_dir: bool) -> FileEntry {
        FileEntry {
            path: path.into(),
            is_dir,
            change: None,
        }
    }

    #[test]
    fn enter_goes_into_a_folder_up_from_one_and_opens_a_file_under_the_root() {
        let mut view = FilesView {
            root: Some("/work/p".into()),
            entries: vec![entry("src", true), entry("README.md", false)],
            ..FilesView::default()
        };
        assert!(matches!(view.open(), Some(FilesAction::Folder(path)) if path == "src"));
        view.selected = 1;
        assert!(
            matches!(view.open(), Some(FilesAction::Read(path)) if path == PathBuf::from("/work/p/README.md"))
        );
        view.folder = "src/app".into();
        view.selected = 0;
        assert_eq!(view.count(), 3);
        assert!(matches!(view.open(), Some(FilesAction::Folder(path)) if path == "src"));
    }
}
