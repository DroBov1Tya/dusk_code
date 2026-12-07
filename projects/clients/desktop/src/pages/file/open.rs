//! Opening, saving and closing the file through the core, and the paths it shows.

use std::path::{Path, PathBuf};

use gpui_kit::*;

use dusk_protocol::project::OutputKind;

use super::Load;
use crate::{
    modal::viewer::kind,
    workspace::{Center, Workspace},
};

impl Workspace {
    /// Opens `path` in the middle column, at `line` when given. The core reads it, so only
    /// a file of a project or of the chat folders opens.
    pub fn open_file(&mut self, path: PathBuf, line: Option<u32>, cx: &mut Context<Self>) {
        if self.unsaved_file(cx) {
            return;
        }
        if self.center != Center::File {
            self.file.back = self.center;
        }
        self.file.shown = self.shown_name(&path);
        self.file.path = path.clone();
        self.file.load = Load::Loading;
        self.file.editor = None;
        self.file._changes = None;
        self.file.stamp = None;
        self.file.dirty = false;
        self.center = Center::File;
        cx.notify();
        let asked = path.clone();
        self.core.call(
            cx,
            move |client| async move { client.projects().read_file(asked).await },
            move |ws, result, cx| {
                // A file opened since is not this one's answer.
                if ws.file.path != path {
                    return;
                }
                match result {
                    Ok(file) => {
                        ws.file.stamp = Some(file.stamp);
                        ws.file.pending = Some((file.text, line));
                    }
                    Err(error) => ws.file.load = Load::Failed(format!("{error:#}")),
                }
                cx.notify();
            },
        );
    }

    pub fn close_file(&mut self, cx: &mut Context<Self>) {
        if self.unsaved_file(cx) {
            return;
        }
        self.center = self.file.back;
        cx.notify();
    }

    /// Whether the open file has changes that leaving it would lose; says so when it has.
    pub(crate) fn unsaved_file(&mut self, cx: &mut Context<Self>) -> bool {
        if self.file.dirty {
            self.center = Center::File;
            self.fail(
                anyhow::anyhow!(
                    "{} has unsaved changes: save or discard them first",
                    self.file.shown
                ),
                cx,
            );
        }
        self.file.dirty
    }

    /// Writes the editor's text through the core. The stamp read with the file goes
    /// along, so a file something else changed meanwhile is not written over.
    pub fn save_file(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.file.editor.clone() else {
            return;
        };
        if !self.file.dirty || self.file.saving || self.center != Center::File {
            return;
        }
        let text = editor.read(cx).value().to_string();
        let (path, seen) = (self.file.path.clone(), self.file.stamp);
        let (asked, written) = (path.clone(), text.clone());
        self.file.saving = true;
        cx.notify();
        self.core.call(
            cx,
            move |client| async move { client.projects().write_file(asked, text, seen).await },
            move |ws, result, cx| {
                // Another file opened since is not this one's answer.
                if ws.file.path != path {
                    return;
                }
                ws.file.saving = false;
                match result {
                    Ok(stamp) => {
                        ws.file.stamp = Some(stamp);
                        ws.file.dirty = ws
                            .file
                            .editor
                            .as_ref()
                            .is_some_and(|editor| editor.read(cx).value().as_ref() != written);
                        ws.file.saved = written;
                        ws.refresh_inspector(cx);
                    }
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
    }

    /// Reads the file again, dropping what was typed.
    pub fn discard_file(&mut self, cx: &mut Context<Self>) {
        self.file.dirty = false;
        let path = self.file.path.clone();
        self.open_file(path, None, cx);
    }

    /// The file's path relative to the chosen project, or as it is.
    fn shown_name(&self, path: &Path) -> String {
        self.projects
            .iter()
            .filter(|project| Some(&project.id) == self.project.as_ref())
            .find_map(|project| path.strip_prefix(&project.dir).ok())
            .unwrap_or(path)
            .display()
            .to_string()
    }

    /// Acts on a path a link in the chat names, `path` or `path:line`, relative to the
    /// project, absolute or under `~/`. A click shows it in Finder, selected in its folder.
    /// With Cmd (`open`) a text file opens in the editor Settings chose, at its line; with
    /// none chosen, or one no longer here, a text file of the project opens in the viewer.
    /// Another file opens in its own app; a folder, a program or a file without an
    /// extension, which no app reads, is shown in Finder all the same.
    pub fn open_link(&mut self, link: &str, open: bool, cx: &mut Context<Self>) {
        let (name, line) = split_line(link);
        let dir = self.project_dir().unwrap_or_else(|| self.home.clone());
        let path = resolve(name, &dir);
        let Ok(meta) = std::fs::metadata(&path) else {
            self.fail(anyhow::anyhow!("{} was not found", path.display()), cx);
            return;
        };
        let action = link_action(&path, &meta, &dir, open);
        if action != LinkAction::Reveal
            && kind(&path) == OutputKind::Text
            && self.open_in_editor(&path, line, cx)
        {
            return;
        }
        match action {
            LinkAction::Reveal => cx.reveal_path(&path),
            LinkAction::Viewer => self.open_file(path, line, cx),
            LinkAction::App => cx.open_with_system(&path),
        }
    }

    /// The file or folder a link names, in full: what `open_link` would open.
    pub fn link_path(&self, link: &str) -> PathBuf {
        let dir = self.project_dir().unwrap_or_else(|| self.home.clone());
        resolve(split_line(link).0, &dir)
    }

    /// Opens the file in the editor Settings chose; false when none is chosen or the
    /// chosen one is not on this machine, so the file opens as it would without one.
    fn open_in_editor(&mut self, path: &Path, line: Option<u32>, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self
            .status
            .open_files_with
            .as_deref()
            .and_then(crate::platform::editors::known)
        else {
            return false;
        };
        let Some(launch) = editor.find() else {
            return false;
        };
        if let Err(error) = editor.open(&launch, path, line) {
            self.fail(anyhow::anyhow!("cannot start {}: {error}", editor.name), cx);
        }
        true
    }

    /// The chosen project's folder.
    pub fn project_dir(&self) -> Option<PathBuf> {
        self.projects
            .iter()
            .find(|project| Some(&project.id) == self.project.as_ref())
            .map(|project| project.dir.clone())
    }
}

/// What a click on a link to an existing file does.
#[derive(Debug, PartialEq, Eq)]
enum LinkAction {
    /// Shown in Finder, selected in its folder.
    Reveal,
    /// Opened in the app's viewer.
    Viewer,
    /// Opened in its own app.
    App,
}

/// A plain click shows the file in Finder; `open` (Cmd) opens it instead.
fn link_action(path: &Path, meta: &std::fs::Metadata, dir: &Path, open: bool) -> LinkAction {
    // The viewer only reads, so a script of the project opens there too.
    if !open || meta.is_dir() || path.extension().is_none() || executable(meta) {
        LinkAction::Reveal
    } else if meta.is_file() && kind(path) == OutputKind::Text && path.starts_with(dir) {
        LinkAction::Viewer
    } else {
        LinkAction::App
    }
}

/// `name` as a path: under the home folder for `~/`, as it is when absolute, else in `dir`.
fn resolve(name: &str, dir: &Path) -> PathBuf {
    match name.strip_prefix("~/") {
        Some(rest) => std::env::var_os("HOME")
            .map_or_else(|| dir.join(name), |home| PathBuf::from(home).join(rest)),
        None => dir.join(name),
    }
}

/// Whether the file is a program, which opening would run.
#[cfg(unix)]
fn executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn executable(_: &std::fs::Metadata) -> bool {
    false
}

/// A link's file and the line after its last `:`, when that is a number.
fn split_line(link: &str) -> (&str, Option<u32>) {
    match link.rsplit_once(':') {
        Some((name, line)) if line.bytes().all(|b| b.is_ascii_digit()) => (name, line.parse().ok()),
        _ => (link, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn a_click_shows_a_file_in_finder_and_cmd_opens_it() {
        let dir = std::env::temp_dir().join(format!("dusk-link-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("folder")).unwrap();
        let text = dir.join("a.rs");
        let picture = dir.join("b.png");
        std::fs::write(&text, "fn main() {}").unwrap();
        std::fs::write(&picture, [0u8; 4]).unwrap();
        let meta = |path: &Path| std::fs::metadata(path).unwrap();
        for path in [&text, &picture, &dir.join("folder")] {
            assert_eq!(
                link_action(path, &meta(path), &dir, false),
                LinkAction::Reveal
            );
        }
        assert_eq!(
            link_action(&text, &meta(&text), &dir, true),
            LinkAction::Viewer
        );
        assert_eq!(
            link_action(&picture, &meta(&picture), &dir, true),
            LinkAction::App
        );
        let folder = dir.join("folder");
        assert_eq!(
            link_action(&folder, &meta(&folder), &dir, true),
            LinkAction::Reveal
        );
        // A text file outside the project opens in its own app, not the viewer.
        assert_eq!(
            link_action(&text, &meta(&text), Path::new("/elsewhere"), true),
            LinkAction::App
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[::core::prelude::v1::test]
    fn a_link_resolves_in_the_project_unless_absolute() {
        let dir = Path::new("/p");
        assert_eq!(resolve("shots/a.png", dir), Path::new("/p/shots/a.png"));
        assert_eq!(resolve("/tmp/a.png", dir), Path::new("/tmp/a.png"));
        if let Some(home) = std::env::var_os("HOME") {
            assert_eq!(resolve("~/a.pdf", dir), PathBuf::from(home).join("a.pdf"));
        }
    }
}
