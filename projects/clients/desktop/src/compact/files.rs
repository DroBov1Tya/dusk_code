//! Only a regular file confirmed by the core may be handed to the desktop.
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use dusk_core::{app::resolve_project_path, client::Client};
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct FileAction {
    path: PathBuf,
    action: String,
    editor: Option<String>,
}

impl FileAction {
    pub(super) async fn run(self, owner: &Client) -> Result<()> {
        let action = Action::parse(&self.action, self.editor.as_deref())?;
        ensure!(self.path.is_absolute(), "Choose an absolute file path.");
        let mut roots = vec![owner.status.borrow().workspace_dir.clone()];
        roots.extend(
            owner
                .projects()
                .list()
                .await?
                .into_iter()
                .map(|project| project.dir),
        );
        let path = regular_file(&self.path, &roots).await?;
        if let Action::Edit(_) = action {
            // ReadFile checks the type, size and UTF-8, including changes since preview.
            let file = owner.projects().read_file(path.clone()).await?;
            ensure!(
                plain_text(&file.text),
                "Choose a text file to open in the editor."
            );
        }
        tokio::task::spawn_blocking(move || action.launch(&path))
            .await
            .context("The desktop launcher stopped.")??;
        Ok(())
    }
}

async fn regular_file(path: &Path, roots: &[PathBuf]) -> Result<PathBuf> {
    let path = resolve_project_path(path, roots).await?;
    ensure!(
        tokio::fs::symlink_metadata(&path).await?.is_file(),
        "Choose a regular file."
    );
    Ok(path)
}

fn plain_text(text: &str) -> bool {
    !text
        .chars()
        .any(|c| c < ' ' && !matches!(c, '\n' | '\r' | '\t' | '\x0c'))
}

#[derive(Clone, Copy)]
enum Action {
    Reveal,
    Edit(&'static str),
}

impl Action {
    fn parse(action: &str, editor: Option<&str>) -> Result<Self> {
        match action {
            "reveal" => Ok(Self::Reveal),
            "editor" => {
                let (mac, linux) = match editor.unwrap_or("code") {
                    "code" => ("Visual Studio Code", "code"),
                    "cursor" => ("Cursor", "cursor"),
                    "windsurf" => ("Windsurf", "windsurf"),
                    "zed" => ("Zed", "zed"),
                    _ => bail!("Choose VS Code, Cursor, Windsurf or Zed in Settings."),
                };
                Ok(Self::Edit(if cfg!(target_os = "macos") {
                    mac
                } else {
                    linux
                }))
            }
            _ => bail!("Unknown file action."),
        }
    }

    fn launch(self, path: &Path) -> Result<()> {
        match self {
            Self::Edit(app) => open::with_detached(path, app).with_context(|| {
                format!("Could not open the file in {app}. Is the editor installed?")
            }),
            #[cfg(target_os = "macos")]
            Self::Reveal => {
                let status = std::process::Command::new("/usr/bin/open")
                    .arg("-R")
                    .arg(path)
                    .status()
                    .context("Could not open Finder.")?;
                ensure!(status.success(), "Finder could not show the file.");
                Ok(())
            }
            #[cfg(not(target_os = "macos"))]
            Self::Reveal => {
                open::that_detached(path.parent().context("This file has no parent folder.")?)
                    .context("Could not open the file manager.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_is_selected_from_fixed_applications() {
        for editor in ["code", "cursor", "windsurf", "zed"] {
            assert!(matches!(
                Action::parse("editor", Some(editor)),
                Ok(Action::Edit(_))
            ));
        }
        assert!(Action::parse("editor", Some("/bin/sh")).is_err());
        assert!(Action::parse("open", Some("code")).is_err());
        assert!(plain_text("hello\tworld\n"));
        assert!(!plain_text("MZ\0\u{1}"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn reveal_resolves_only_regular_files_inside_the_allowed_roots() {
        let root = std::env::temp_dir().join(format!("dusk-file-action-{}", std::process::id()));
        let saved = root.join("project");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(&saved).unwrap();
        std::fs::write(saved.join("safe"), "ok").unwrap();
        std::fs::write(root.join("outside"), "outside").unwrap();
        std::os::unix::fs::symlink(root.join("outside"), saved.join("link")).unwrap();
        let roots = std::slice::from_ref(&saved);
        assert_eq!(
            regular_file(&saved.join("safe"), roots).await.unwrap(),
            saved.join("safe").canonicalize().unwrap()
        );
        assert!(regular_file(&saved.join("link"), roots).await.is_err());
        assert!(regular_file(&saved, roots).await.is_err());
        assert!(regular_file(&saved.join("absent"), roots).await.is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
