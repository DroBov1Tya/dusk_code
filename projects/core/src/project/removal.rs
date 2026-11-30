//! What removing a project leaves on disk: the worktrees of its chats with no work in
//! them, the chats' folders and the project's memory go; a worktree with work stays with
//! its branch. The project's own folder and repository are never touched.

use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};
use dusk_protocol::project::{KeptBranch, Project};
use tracing::warn;

use super::git;
use crate::{init::paths::Paths, state::ThreadWorktree, tools::project_folder};

/// Why the worktree must stay, or `None` when removing it loses nothing. A worktree
/// that cannot be read stays: what is in it is not known.
pub async fn work_left(worktree: &ThreadWorktree) -> Option<KeptBranch> {
    let dir = Path::new(&worktree.dir);
    if !dir.exists() {
        return None;
    }
    let why = match (
        git::unsaved(dir, true).await,
        git::apart(dir, &worktree.base, &worktree.branch).await,
    ) {
        (Ok(unsaved), Ok((ahead, _))) => {
            let mut why = Vec::new();
            if !unsaved.is_empty() {
                why.push(count(unsaved.len() as u64, "uncommitted file"));
            }
            if ahead > 0 {
                why.push(format!("{} not merged", count(ahead, "commit")));
            }
            if why.is_empty() {
                return None;
            }
            why.join(", ")
        }
        _ => "its state cannot be read".to_owned(),
    };
    Some(KeptBranch {
        branch: worktree.branch.clone(),
        dir: dir.to_owned(),
        why,
    })
}

fn count(n: u64, what: &str) -> String {
    match n {
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    }
}

/// Removes the worktree when it has no work, and its branch when that is merged. Git
/// itself refuses the main worktree and one with files in it.
pub async fn remove_worktree(worktree: &ThreadWorktree) {
    if work_left(worktree).await.is_some() || !Path::new(&worktree.dir).exists() {
        return;
    }
    let origin = Path::new(&worktree.worktree_of);
    let repository = Project {
        id: String::new(),
        name: String::new(),
        description: String::new(),
        dir: origin.to_owned(),
        created_at: 0,
    };
    if let Err(error) = git::remove_worktree(&repository, Path::new(&worktree.dir)).await {
        return warn!("cannot remove the worktree {}: {error:#}", worktree.dir);
    }
    if let Err(error) = git::remove_merged(origin, &worktree.branch).await {
        warn!("cannot delete the branch {}: {error:#}", worktree.branch);
    }
}

/// The deleted chats' folders, by their names under the workspace root, and the
/// project's memory.
pub async fn remove_folders(paths: &Paths, project: &Project, folders: &[String]) {
    let mut doomed = Vec::new();
    for folder in folders {
        // Only plain names under the workspace root are taken.
        match paths.workspace_folder(folder) {
            Ok(path) => doomed.push(path),
            Err(error) => warn!("a deleted chat's folder is not removed: {error:#}"),
        }
    }
    match memory_folder(paths, &project.dir) {
        Ok(path) => doomed.push(path),
        Err(error) => warn!("the project's memory is not removed: {error:#}"),
    }
    for path in doomed {
        match tokio::fs::remove_dir_all(&path).await {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => warn!("cannot remove {}: {error}", path.display()),
        }
    }
}

/// Where `remember_project` keeps the memory of the project in `dir`.
fn memory_folder(paths: &Paths, dir: &Path) -> Result<PathBuf> {
    let name = project_folder(dir);
    ensure!(
        !name.is_empty() && !name.contains(['/', '\\', '.']),
        "the memory folder has no plain name"
    );
    Ok(paths.workspace_root().join("projects").join(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp_dir;

    #[tokio::test]
    async fn only_folders_under_the_workspace_root_are_removed() {
        let root = temp_dir("removal-folders");
        let outside = temp_dir("removal-outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("keep"), "x").unwrap();
        let paths = Paths::new(root.join("config"), root.join("workspace"));
        let chat = paths.workspace_folder("2026-11/chat").unwrap();
        std::fs::create_dir_all(&chat).unwrap();
        let project = Project {
            id: "p".into(),
            name: "P".into(),
            description: String::new(),
            dir: outside.clone(),
            created_at: 0,
        };
        let memory = memory_folder(&paths, &outside).unwrap();
        assert!(memory.starts_with(paths.workspace_root().join("projects")));
        std::fs::create_dir_all(&memory).unwrap();
        let escape = format!("../../{}", outside.display());
        let folders = ["2026-11/chat".to_owned(), escape, "/etc".to_owned()];
        remove_folders(&paths, &project, &folders).await;
        assert!(!chat.exists());
        assert!(!memory.exists());
        assert!(outside.join("keep").exists());
    }
}
