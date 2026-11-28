//! Which graph a folder reads. A saved project's folder reads its own. A thread's
//! worktree reads its branch's copy of the graph it branched from, made on the first ask
//! and measured against the worktree's files; a merge folds what was written there into
//! the graph merged into, and the copy goes with the worktree's record.

use std::path::Path;

use anyhow::Result;

use crate::{
    project::episodes::saved_dir,
    state::{State, ThreadWorktree, graph::branch_key},
};

/// The graph of a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    /// The key of its rows: the project's folder, or `branch_key` of the worktree's.
    pub key: String,
    /// The worktree's folder, for a branch's graph.
    pub worktree: Option<String>,
}

/// The graph `dir` reads and writes; `None` when it has none. A worktree of a saved
/// project gets its own on the first ask with `open`; without it, only one made before
/// counts, so a background refresh never makes one nobody asked for.
pub async fn owner(state: &State, dir: &Path, open: bool) -> Result<Option<Owner>> {
    if let Some(project) = saved_dir(state, dir).await? {
        return Ok(Some(Owner {
            key: project,
            worktree: None,
        }));
    }
    let Some(text) = dir.to_str() else {
        return Ok(None);
    };
    let Some(worktree) = state.worktree_at(text).await? else {
        return Ok(None);
    };
    if saved_dir(state, Path::new(&worktree.project))
        .await?
        .is_none()
    {
        return Ok(None);
    }
    if !state.graph_branch(&worktree.dir).await? {
        if !open {
            return Ok(None);
        }
        let from = existing(state, &worktree.worktree_of)
            .await?
            .unwrap_or_else(|| worktree.project.clone());
        state
            .graph_branch_open(&worktree.dir, &worktree.project, &from)
            .await?;
    }
    Ok(Some(Owner {
        key: branch_key(&worktree.dir),
        worktree: Some(worktree.dir),
    }))
}

/// The key of the graph `dir` has now, made by no one here: a saved project's, or a
/// worktree's that has one.
async fn existing(state: &State, dir: &str) -> Result<Option<String>> {
    if let Some(project) = saved_dir(state, Path::new(dir)).await? {
        return Ok(Some(project));
    }
    Ok(state.graph_branch(dir).await?.then(|| branch_key(dir)))
}

/// Folds the graph of `worktree`'s branch into the graph of the folder it merges into,
/// before the record goes and takes the copy along. Says how many files it folded.
pub async fn fold(state: &State, worktree: &ThreadWorktree) -> Result<usize> {
    if !state.graph_branch(&worktree.dir).await? {
        return Ok(0);
    }
    let into = owner(state, Path::new(&worktree.worktree_of), true)
        .await?
        .map_or_else(|| worktree.project.clone(), |owner| owner.key);
    state.graph_branch_fold(&worktree.dir, &into).await
}
