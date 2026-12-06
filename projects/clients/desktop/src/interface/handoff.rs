//! What an interface asks the app to do because its sandbox keeps it from doing it: open
//! a link, show a file in the file manager, open one in an editor. Each is checked here
//! again: a link is `http` or `https`, a file is a regular one inside a saved project,
//! and an editor is one of four known applications, never a path of the program's.

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context, Result, bail, ensure};
use dusk_core::{app::resolve_project_path, client::Client};
use dusk_server::interface::HostOp;

/// Does `op`, or says in one line why not. `Use` is the launcher's own.
pub async fn answer(op: &HostOp, owner: &Client) -> Result<(), String> {
    let done = match op {
        HostOp::OpenLink { url } => open_link(url).await,
        HostOp::Reveal { path } => file(Action::Reveal, path, owner).await,
        HostOp::Edit { path, editor } => match Action::edit(editor) {
            Ok(action) => file(action, path, owner).await,
            Err(error) => Err(error),
        },
        HostOp::Use { .. } => Err(anyhow::anyhow!("unsupported")),
    };
    done.map_err(|error| format!("{error:#}"))
}

async fn open_link(url: &str) -> Result<()> {
    // The server let only these through; checked again where the link is handed on.
    let web = url.starts_with("http://") || url.starts_with("https://");
    let plain = !url.chars().any(|c| c.is_control() || c.is_whitespace());
    ensure!(web && plain, "only http and https links are opened");
    let url = url.to_owned();
    launch(move || {
        let opener = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        };
        run(Command::new(opener).arg(url)).context("could not open the browser")
    })
    .await
}

async fn file(action: Action, path: &str, owner: &Client) -> Result<()> {
    let path = PathBuf::from(path);
    ensure!(path.is_absolute(), "choose an absolute file path");
    let mut roots = vec![owner.status.borrow().workspace_dir.clone()];
    let projects = owner.projects().list().await?;
    roots.extend(projects.into_iter().map(|project| project.dir));
    let path = regular_file(&path, &roots).await?;
    if let Action::Edit(_) = action {
        // ReadFile checks the type, the size and UTF-8, as the file is now.
        let file = owner.projects().read_file(path.clone()).await?;
        ensure!(
            plain_text(&file.text),
            "choose a text file to open in the editor"
        );
    }
    launch(move || action.launch(&path)).await
}

async fn launch(work: impl FnOnce() -> Result<()> + Send + 'static) -> Result<()> {
    tokio::task::spawn_blocking(work)
        .await
        .context("the launcher stopped")?
}

async fn regular_file(path: &Path, roots: &[PathBuf]) -> Result<PathBuf> {
    let path = resolve_project_path(path, roots).await?;
    ensure!(
        tokio::fs::symlink_metadata(&path).await?.is_file(),
        "choose a regular file"
    );
    Ok(path)
}

fn plain_text(text: &str) -> bool {
    !text
        .chars()
        .any(|c| c < ' ' && !matches!(c, '\n' | '\r' | '\t' | '\x0c'))
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Reveal,
    /// The editor: the application's name on a Mac, its command elsewhere.
    Edit(&'static str),
}

impl Action {
    fn edit(editor: &str) -> Result<Self> {
        let (mac, command) = match editor {
            "code" => ("Visual Studio Code", "code"),
            "cursor" => ("Cursor", "cursor"),
            "windsurf" => ("Windsurf", "windsurf"),
            "zed" => ("Zed", "zed"),
            _ => bail!("the editor is one of code, cursor, windsurf and zed"),
        };
        Ok(Self::Edit(if cfg!(target_os = "macos") {
            mac
        } else {
            command
        }))
    }

    fn launch(self, path: &Path) -> Result<()> {
        match self {
            #[cfg(target_os = "macos")]
            Self::Edit(app) => run(Command::new("/usr/bin/open").arg("-a").arg(app).arg(path))
                .with_context(|| format!("could not open the file in {app}; is it installed?")),
            #[cfg(not(target_os = "macos"))]
            Self::Edit(command) => Command::new(command)
                .arg(path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map(drop)
                .with_context(|| format!("could not start {command}; is it installed?")),
            #[cfg(target_os = "macos")]
            Self::Reveal => run(Command::new("/usr/bin/open").arg("-R").arg(path))
                .context("the file manager could not show the file"),
            #[cfg(not(target_os = "macos"))]
            Self::Reveal => {
                let folder = path.parent().context("this file has no folder")?;
                run(Command::new("xdg-open").arg(folder)).context("could not open the file manager")
            }
        }
    }
}

/// Runs an opener of the system to its end; it only hands the path on and returns.
fn run(command: &mut Command) -> Result<()> {
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    ensure!(status.success(), "it ended with {status}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_editor_is_one_of_the_known_applications() {
        for editor in ["code", "cursor", "windsurf", "zed"] {
            assert!(matches!(Action::edit(editor), Ok(Action::Edit(_))));
        }
        assert!(Action::edit("/bin/sh").is_err());
        assert!(Action::edit("").is_err());
        assert!(plain_text("hello\tworld\n"));
        assert!(!plain_text("MZ\0\u{1}"));
    }

    #[tokio::test]
    async fn a_link_that_is_not_web_is_not_opened() {
        for url in ["file:///etc/passwd", "javascript:1", "https://a b", "-R"] {
            assert!(open_link(url).await.is_err(), "{url}");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn only_regular_files_inside_the_roots_are_handed_on() {
        let root = std::env::temp_dir().join(format!("dusk-handoff-{}", std::process::id()));
        let saved = root.join("project");
        std::fs::create_dir_all(&saved).unwrap();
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
