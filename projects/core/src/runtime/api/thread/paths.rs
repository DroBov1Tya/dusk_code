//! A path an agent wrote, found in the folders the chat's agents work in.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use dusk_protocol::thread::ResolvedPath;

use crate::runtime::{Runtime, thread::start};

/// Agents nest no deeper than this; a longer chain is cut, never followed forever.
const MAX_DEPTH: usize = 16;

impl Runtime {
    /// Finds `written` as the thread's tools would: in the thread's worktree, then its
    /// project, then those of the threads above it up to the chat (for a chat with no
    /// stored folder, the core's own), then the worktrees of the chat's other agents,
    /// then the threads' own folders, where a chat without a project keeps its files.
    pub async fn resolve_path(&self, thread_id: &str, written: &str) -> Result<ResolvedPath> {
        let bases = self.path_bases(thread_id).await?;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        Ok(crate::tools::links::resolve(
            written,
            &bases,
            home.as_deref(),
            Path::exists,
        ))
    }

    /// The folders a relative path written in the thread is looked for in, in order.
    async fn path_bases(&self, thread_id: &str) -> Result<Vec<PathBuf>> {
        let launcher = self.of(thread_id).await;
        let state = &launcher.state;
        let mut chain = Vec::new();
        let mut next = Some(thread_id.to_owned());
        while let Some(id) = next.take().filter(|_| chain.len() <= MAX_DEPTH) {
            let thread = state
                .load_thread(&id)
                .await?
                .with_context(|| format!("thread {id} does not exist"))?;
            next = thread.parent_thread_id.clone();
            chain.push(thread);
        }
        let mut bases = Vec::new();
        for thread in &chain {
            if let Some(worktree) = state.thread_worktree(&thread.id).await? {
                bases.push(PathBuf::from(worktree.dir));
            }
            bases.extend(thread.project.as_deref().map(PathBuf::from));
        }
        // A chat older than its stored folder works where the core runs, as it goes on.
        if chain.last().is_some_and(|chat| chat.project.is_none()) {
            bases.extend(std::env::current_dir().ok());
        }
        let chat = chain.last().map(|thread| thread.id.clone());
        for worktree in state.thread_worktrees().await? {
            if chain.iter().all(|thread| thread.id != worktree.thread_id)
                && state.root_thread(&worktree.thread_id).await.ok() == chat
            {
                bases.push(PathBuf::from(worktree.dir));
            }
        }
        for thread in &chain {
            bases.push(start::workspace(state, &launcher.paths, &thread.id).await?);
        }
        Ok(bases)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::{init::paths::Paths, runtime::Runtime, state::ThreadWorktree, testing::temp_dir};

    /// A chat in a project, then the same chat moved to a worktree, and an agent of it
    /// in a worktree of its own: a link the agent wrote lands where each one works,
    /// whatever folder the app was started in.
    #[tokio::test]
    async fn a_link_lands_in_the_folder_the_chat_works_in() {
        let root = temp_dir("resolve_path");
        let paths = Paths::new(root.join("config"), root.join("work"));
        let runtime = Runtime::start(paths, Some(root.join("state.db")))
            .await
            .unwrap();
        let project = root.join("dusk_code");
        let tree = root.join("trees/fix");
        let agent_tree = root.join("trees/agent");
        for (dir, line) in [(&project, "root"), (&tree, "tree"), (&agent_tree, "agent")] {
            fs::create_dir_all(dir.join("src")).unwrap();
            fs::write(dir.join("src/lib.rs"), line).unwrap();
        }
        fs::write(agent_tree.join("src/only_agent.rs"), "").unwrap();
        let state = runtime.state();
        state.create_thread("chat", "test").await.unwrap();
        state
            .set_thread_project("chat", &project.to_string_lossy())
            .await
            .unwrap();
        state
            .create_agent_thread("agent", "chat", "general", "agent")
            .await
            .unwrap();

        let resolved = runtime.resolve_path("chat", "src/lib.rs:3").await.unwrap();
        assert_eq!(resolved.path, Some(project.join("src/lib.rs")));
        assert_eq!(resolved.line, Some(3));
        let named = runtime.resolve_path("chat", "dusk_code/src/lib.rs").await;
        assert_eq!(named.unwrap().path, Some(project.join("src/lib.rs")));

        let worktree = |thread: &str, dir: &std::path::Path| ThreadWorktree {
            thread_id: thread.into(),
            dir: dir.to_string_lossy().into_owned(),
            worktree_of: project.to_string_lossy().into_owned(),
            project: project.to_string_lossy().into_owned(),
            branch: format!("agent/{thread}"),
            base: "main".into(),
            made_by: thread.into(),
        };
        state
            .add_thread_worktree(&worktree("chat", &tree))
            .await
            .unwrap();
        state
            .add_thread_worktree(&worktree("agent", &agent_tree))
            .await
            .unwrap();
        let resolved = runtime.resolve_path("chat", "src/lib.rs").await.unwrap();
        assert_eq!(resolved.path, Some(tree.join("src/lib.rs")));
        // The chat's agent wrote it in its own worktree.
        let resolved = runtime.resolve_path("chat", "src/only_agent.rs").await;
        assert_eq!(
            resolved.unwrap().path,
            Some(agent_tree.join("src/only_agent.rs"))
        );
        let resolved = runtime.resolve_path("agent", "src/lib.rs").await.unwrap();
        assert_eq!(resolved.path, Some(agent_tree.join("src/lib.rs")));

        let missing = runtime
            .resolve_path("chat", "src/missing.rs")
            .await
            .unwrap();
        assert_eq!(missing.path, None);
        assert_eq!(missing.looked_in[..2], [tree.clone(), project.clone()]);
    }
}
