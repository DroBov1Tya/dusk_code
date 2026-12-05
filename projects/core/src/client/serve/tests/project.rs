//! Removing a project: its running chat is stopped, its chats and what they left on disk
//! go, a worktree with work stays and is named first, and nothing else is touched.

use super::super::*;
use crate::{
    init::paths::Paths, providers::ToolCall, state::ThreadWorktree, state::TurnAnswer,
    testing::temp_dir, tools::project_folder,
};
use dusk_protocol::{
    client::ThreadRequest,
    project::{KeptBranch, ProjectRemoval},
};
use std::path::Path;

fn git(dir: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn worktree(thread: &str, dir: &Path, repo: &Path, branch: &str) -> ThreadWorktree {
    ThreadWorktree {
        thread_id: thread.into(),
        dir: dir.to_str().unwrap().into(),
        worktree_of: repo.to_str().unwrap().into(),
        project: repo.to_str().unwrap().into(),
        branch: branch.into(),
        base: "main".into(),
        made_by: "a".into(),
    }
}

#[tokio::test]
async fn a_removed_project_takes_its_chats_and_keeps_work() {
    let root = temp_dir("serve_remove_project");
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let repo = root.join("repo");
    let other = root.join("other");
    for dir in [&repo, &other] {
        std::fs::create_dir_all(dir).unwrap();
    }
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["config", "user.email", "test@example.invalid"]);
    git(&repo, &["config", "user.name", "test"]);
    git(&repo, &["config", "commit.gpgsign", "false"]);
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-qm", "first"]);
    let (clean, dirty) = (root.join("wt-clean"), root.join("wt-dirty"));
    for (dir, branch) in [(&clean, "agent/clean"), (&dirty, "agent/dirty")] {
        let dir = dir.to_str().unwrap();
        git(&repo, &["worktree", "add", "-q", "-b", branch, dir]);
    }
    std::fs::write(dirty.join("new.txt"), "work").unwrap();

    let paths = Paths::new(root.join("config"), root.join("work"));
    let chat_folder = paths.workspace_folder("2026-11/a").unwrap();
    std::fs::create_dir_all(&chat_folder).unwrap();
    let other_folder = paths.workspace_folder("2026-11/q").unwrap();
    std::fs::create_dir_all(&other_folder).unwrap();
    let memory = (paths.workspace_root().join("projects")).join(project_folder(&repo));
    std::fs::create_dir_all(&memory).unwrap();
    std::fs::write(memory.join("MEMORY.md"), "facts").unwrap();
    let runtime = Runtime::start(paths, Some(root.join("state.db")))
        .await
        .unwrap();
    let state = runtime.state();
    let (dir, elsewhere) = (repo.to_str().unwrap(), other.to_str().unwrap());
    state.create_project("p", "P", "", dir).await.unwrap();
    state.create_project("q", "Q", "", elsewhere).await.unwrap();
    for (id, project, folder) in [("a", dir, "2026-11/a"), ("q", elsewhere, "2026-11/q")] {
        state.create_thread(id, "test").await.unwrap();
        state.set_thread_project(id, project).await.unwrap();
        state.set_thread_folder(id, folder).await.unwrap();
        state
            .add_user_message(id, &format!("go-{id}"), "go")
            .await
            .unwrap();
    }
    state
        .create_agent_thread("a1", "a", "general", "helper")
        .await
        .unwrap();
    let records = [
        worktree("a", &clean, &repo, "agent/clean"),
        worktree("a1", &dirty, &repo, "agent/dirty"),
    ];
    for record in &records {
        state.add_thread_worktree(record).await.unwrap();
    }
    // A turn that waits for the user: the chat is at work when it is removed.
    let turn = state.start_turn("a").await.unwrap().unwrap();
    let call = ToolCall {
        id: "run".into(),
        name: "run_command".into(),
        arguments: serde_json::json!({ "command": "make" }),
    };
    let answer = TurnAnswer {
        content: String::new(),
        reasoning: None,
    };
    state
        .record_tool_calls(&turn.turn_id, answer, vec![call])
        .await
        .unwrap();

    let (mut server, _) = Server::new(runtime, Subscribers::default());
    let resume = ThreadRequest::Resume {
        thread_id: "a".into(),
        cwd: repo.clone(),
    };
    server.thread(resume).await.unwrap();
    assert!(server.threads.contains_key("a"));

    let asked = ProjectRequest::Removal { id: "p".into() };
    let removal = server.project(asked).await.unwrap();
    let kept = KeptBranch {
        branch: "agent/dirty".into(),
        dir: dirty.clone(),
        why: "1 uncommitted file".into(),
    };
    let expected = ProjectRemoval {
        chats: 1,
        kept: vec![kept],
    };
    assert_eq!(removal, Response::ProjectRemoval(expected));

    let removed = server.project(ProjectRequest::Remove { id: "p".into() });
    assert_eq!(removed.await.unwrap(), Response::Done);

    // The chat was closed and its records went; the other project's stayed.
    assert!(!server.threads.contains_key("a"));
    let state = server.runtime.state();
    let threads: Vec<String> = sqlx::query_scalar("SELECT id FROM threads ORDER BY id")
        .fetch_all(&state.pool)
        .await
        .unwrap();
    assert_eq!(threads, ["q"]);
    assert!(state.load_project("p").await.unwrap().is_none());
    assert!(state.load_project("q").await.unwrap().is_some());
    // On disk: the clean worktree and its merged branch go, the dirty one stays with
    // its branch, the chat folder and the memory go, the project's own folder stays.
    assert!(!clean.exists());
    assert!(dirty.join("new.txt").exists());
    let branches = git(&repo, &["branch", "--list", "--format=%(refname:short)"]);
    assert!(!branches.contains("agent/clean"), "{branches}");
    assert!(branches.contains("agent/dirty"), "{branches}");
    assert!(!chat_folder.exists());
    assert!(!memory.exists());
    assert!(other_folder.exists());
    assert!(repo.join("a.txt").exists());
    assert!(repo.join(".git").exists());
}
