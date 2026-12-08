//! Opening, saving and closing the file through the core, and the paths it shows.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use gpui_kit::*;

use dusk_protocol::{project::OutputKind, thread::ResolvedPath};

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

    /// Acts on a path a link in the chat names, such as `src/a.rs:42`. The core finds it
    /// in the folders the chat on screen works in, as its tools do, never in this app's
    /// own folder. A click shows it in Finder, selected in its folder. With Cmd (`open`)
    /// a text file opens in the editor Settings chose, at its line; with none chosen, or
    /// one no longer here, a text file of a project opens in the viewer. Another file
    /// opens in its own app; a folder, a program or a file without an extension, which no
    /// app reads, is shown in Finder all the same.
    pub fn open_link(&mut self, link: &str, open: bool, cx: &mut Context<Self>) {
        let Some((thread_id, written)) = link_request(self.shown.as_deref(), link) else {
            self.fail(
                anyhow::anyhow!("File not found: {link} (no chat is open)"),
                cx,
            );
            return;
        };
        let key = (thread_id.clone(), written.clone());
        self.core.call(
            cx,
            move |client| async move { client.threads().resolve_path(&thread_id, &written).await },
            move |ws, result, cx| match result {
                Ok(resolved) => {
                    ws.open_resolved(&resolved, open, cx);
                    cx.default_global::<ResolvedLinks>()
                        .0
                        .insert(key, Some(resolved));
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn open_resolved(&mut self, resolved: &ResolvedPath, open: bool, cx: &mut Context<Self>) {
        let found = resolved
            .path
            .as_ref()
            .and_then(|path| Some((path.clone(), std::fs::metadata(path).ok()?)));
        let Some((path, meta)) = found else {
            self.fail(anyhow::anyhow!(resolved.not_found()), cx);
            return;
        };
        // The viewer reads through the core, which opens a saved project's files.
        let readable = self
            .projects
            .iter()
            .any(|project| path.starts_with(&project.dir));
        let action = link_action(&path, &meta, readable, open);
        if action != LinkAction::Reveal
            && kind(&path) == OutputKind::Text
            && self.open_in_editor(&path, resolved.line, cx)
        {
            return;
        }
        match action {
            LinkAction::Reveal => cx.reveal_path(&path),
            LinkAction::Viewer => self.open_file(path, resolved.line, cx),
            LinkAction::App => cx.open_with_system(&path),
        }
    }

    /// Asks the core once where `link` goes, for the pointer's tooltip.
    pub fn ask_link(&mut self, link: &str, cx: &mut Context<Self>) {
        let Some(key) = link_request(self.shown.as_deref(), link) else {
            return;
        };
        let known = &mut cx.default_global::<ResolvedLinks>().0;
        if known.contains_key(&key) {
            return;
        }
        if known.len() >= MAX_RESOLVED {
            known.clear();
        }
        known.insert(key.clone(), None);
        let (thread_id, written) = key.clone();
        self.core.call(
            cx,
            move |client| async move { client.threads().resolve_path(&thread_id, &written).await },
            move |_, result, cx| {
                if let Ok(resolved) = result {
                    cx.default_global::<ResolvedLinks>()
                        .0
                        .insert(key, Some(resolved));
                    cx.refresh_windows();
                }
            },
        );
    }

    /// The file or folder a link names, in full, as the core found it for the chat on
    /// screen: what `open_link` opens. The link as written until the core answers.
    pub fn link_path(&self, link: &str, cx: &App) -> String {
        link_request(self.shown.as_deref(), link)
            .and_then(|key| cx.try_global::<ResolvedLinks>()?.0.get(&key)?.clone())
            .map_or_else(
                || link.to_owned(),
                |resolved| match &resolved.path {
                    Some(path) => path.display().to_string(),
                    None => resolved.not_found(),
                },
            )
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

/// A plain click shows the file in Finder; `open` (Cmd) opens it instead, a text file
/// the viewer can read (`readable`) there.
fn link_action(path: &Path, meta: &std::fs::Metadata, readable: bool, open: bool) -> LinkAction {
    // The viewer only reads, so a script of the project opens there too.
    if !open || meta.is_dir() || path.extension().is_none() || executable(meta) {
        LinkAction::Reveal
    } else if meta.is_file() && kind(path) == OutputKind::Text && readable {
        LinkAction::Viewer
    } else {
        LinkAction::App
    }
}

/// The most paths kept for tooltips; past it the window forgets them all and asks again.
const MAX_RESOLVED: usize = 256;

/// Where the core found each link, by chat and path as written; `None` while it looks.
#[derive(Default)]
struct ResolvedLinks(HashMap<(String, String), Option<ResolvedPath>>);

impl Global for ResolvedLinks {}

/// What the core is asked for a link: the chat on screen and the path as written, so it
/// finds the path where that chat works. `None` with no chat on screen.
fn link_request(shown: Option<&str>, link: &str) -> Option<(String, String)> {
    Some((shown?.to_owned(), link.to_owned()))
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
                link_action(path, &meta(path), true, false),
                LinkAction::Reveal
            );
        }
        assert_eq!(
            link_action(&text, &meta(&text), true, true),
            LinkAction::Viewer
        );
        assert_eq!(
            link_action(&picture, &meta(&picture), true, true),
            LinkAction::App
        );
        let folder = dir.join("folder");
        assert_eq!(
            link_action(&folder, &meta(&folder), true, true),
            LinkAction::Reveal
        );
        // A text file outside the projects opens in its own app, not the viewer.
        assert_eq!(
            link_action(&text, &meta(&text), false, true),
            LinkAction::App
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A click asks the core with the chat on screen, so the path is found where that
    /// chat works and not in the app's own folder or the project picked in the sidebar.
    #[::core::prelude::v1::test]
    fn a_link_is_resolved_for_the_chat_on_screen() {
        assert_eq!(
            link_request(Some("chat-1"), "src/lib.rs:3"),
            Some(("chat-1".into(), "src/lib.rs:3".into()))
        );
        assert_eq!(link_request(None, "src/lib.rs"), None);
    }
}
