//! Tasks on branches of their own: members whose files overlap work at once in their own
//! worktrees, and the core merges each branch back once its task passed; a conflict and
//! a merge that cannot run wait for the lead; a stop keeps the worktrees with work in
//! them, and the next run and a restart find them again.

use std::{
    path::Path,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use dusk_protocol::thread::TaskMerge;
use serde_json::json;

use super::*;
use crate::{
    config::ApprovalPolicy,
    state::{PassedBy, TaskFiles, WaitsOn, timestamp_ms},
    tools::Decision,
};

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The rig's folder as a repository on `main` with `src/a.rs` committed.
fn repository(rig: &Rig) {
    let dir = &rig.folder;
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.email", "team@example.invalid"]);
    git(dir, &["config", "user.name", "Team"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    std::fs::write(dir.join("src/a.rs"), "base\n").unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "base"]);
}

async fn full_access(rig: &Rig) {
    rig.state()
        .set_thread_approvals(&rig.lead, Some(ApprovalPolicy::FullAccess))
        .await
        .unwrap();
}

/// An isolated task that may change `src/`, checked by a gate that always passes.
fn isolated(text: &str) -> NewTask {
    NewTask {
        files: TaskFiles::new(["src/"]).unwrap(),
        acceptance: "the line is there".into(),
        gate: Some(crate::state::GoalCheck::Command {
            command: "true".into(),
        }),
        isolated: Some(true),
        ..task(text)
    }
}

/// A member writes what its card names, then hands in. Sent back to resolve a merge, it
/// writes both lines.
fn writer(asked: &Asked) -> Out {
    if asked.lead {
        return Out::Say("Noted.".into());
    }
    if asked.result.is_some() {
        return Out::Say(DONE.into());
    }
    let command = if asked.user.contains("left conflicts in src/a.rs") {
        "printf 'base\\na\\nb\\n' > src/a.rs"
    } else if asked.user.contains("append a") {
        "echo a >> src/a.rs"
    } else if asked.user.contains("append b") {
        "echo b >> src/a.rs"
    } else if asked.user.contains("make b") {
        "echo b > src/b.rs"
    } else {
        return Out::Say(DONE.into());
    };
    Out::Call("run_command", json!({ "command": command }))
}

async fn merged(rig: &Rig, id: &str) -> bool {
    let task = rig.task(id).await;
    task.status == PlanStatus::Done && task.merge == Some(TaskMerge::Merged)
}

#[tokio::test]
async fn overlapping_tasks_work_at_once_and_each_branch_is_merged_back() {
    let rig = Rig::new("team_branches_merge", writer).await;
    repository(&rig);
    full_access(&rig).await;
    let ids = rig.plan(&[isolated("append a"), isolated("make b")]).await;

    // Both hold `src/`, which two tasks in the one folder could not.
    assert_eq!(rig.run().await, 2);
    let first = rig.task(&ids[0]).await;
    assert_eq!(first.isolated, Some(true));
    assert_eq!(
        first.branch.as_deref(),
        Some(format!("agent/team-{}", &ids[0][ids[0].len() - 8..]).as_str())
    );
    let dir = first.worktree.clone().unwrap();
    assert!(
        !Path::new(&dir).starts_with(&rig.folder),
        "beside the repository"
    );

    until("both merged", || async {
        merged(&rig, &ids[0]).await && merged(&rig, &ids[1]).await
    })
    .await;
    until("the team ended", || async { rig.ended().await.is_some() }).await;
    assert_eq!(rig.ended().await, Some(TeamEnd::Done));
    // The work is in the user's branch, each task as a merge commit, and nothing of
    // the branches or worktrees is left.
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\na\n"
    );
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/b.rs")).unwrap(),
        "b\n"
    );
    assert_eq!(
        git(&rig.folder, &["branch", "--show-current"]).trim(),
        "main"
    );
    // One merge commit a task on the user's branch; the base came into the second
    // branch first, in its worktree.
    let merges = git(
        &rig.folder,
        &["log", "--merges", "--first-parent", "--format=%s"],
    );
    assert_eq!(merges.lines().count(), 2, "{merges}");
    assert!(git(&rig.folder, &["status", "--porcelain"]).is_empty());
    assert_eq!(git(&rig.folder, &["branch", "--list", "agent/*"]), "");
    assert!(!Path::new(&dir).exists());
    for id in &ids {
        let task = rig.task(id).await;
        assert_eq!(task.worktree, None);
        let owner = task.owner_thread_id.unwrap();
        assert_eq!(rig.state().thread_worktree(&owner).await.unwrap(), None);
    }
}

#[tokio::test]
async fn a_conflict_waits_for_the_lead_and_the_member_resolves_it() {
    let rig = Rig::new("team_branches_conflict", writer).await;
    repository(&rig);
    full_access(&rig).await;
    let ids = rig
        .plan(&[isolated("append a"), isolated("append b")])
        .await;
    rig.run().await;

    until("one merged, one in conflict", || async {
        merged(&rig, &ids[0]).await && rig.task(&ids[1]).await.merge == Some(TaskMerge::Conflict)
    })
    .await;
    let held = rig.task(&ids[1]).await;
    assert_eq!(
        (held.status, held.waits_on.clone()),
        (PlanStatus::Review, Some(WaitsOn::Lead))
    );
    assert!(held.merge_note.contains("src/a.rs"), "{}", held.merge_note);
    // The user's folder is on its branch and not mid-merge; the worktree is clean of it.
    assert_eq!(git(&rig.folder, &["status", "--porcelain"]), "");
    let worktree = Path::new(held.worktree.as_deref().unwrap());
    assert_eq!(git(worktree, &["status", "--porcelain"]), "");
    until("the lead read of it", || async {
        rig.lines()
            .await
            .iter()
            .any(|line| line.contains("passed but is not merged") && line.contains("src/a.rs"))
    })
    .await;
    // The view says where its merge stands.
    let shown = rig
        .state()
        .plan_task_view(&rig.lead, &ids[1])
        .await
        .unwrap();
    let branch = shown.branch.unwrap();
    assert_eq!(branch.merge, Some(TaskMerge::Conflict));
    assert_eq!(shown.waits_on, Some(dusk_protocol::thread::WaitsOn::Lead));

    // The lead sends it back: its member resolves the conflict in its worktree.
    let now = timestamp_ms().unwrap();
    rig.state()
        .rework_task(&rig.lead, &ids[1], "resolve the merge", now)
        .await
        .unwrap();
    rig.launcher().team_changed(&rig.lead).await;
    until("resolved and merged", || async {
        merged(&rig, &ids[1]).await
    })
    .await;
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\na\nb\n"
    );
    assert_eq!(git(&rig.folder, &["status", "--porcelain"]), "");
}

#[tokio::test]
async fn a_merge_held_by_the_users_changes_goes_on_when_the_lead_accepts_it() {
    let rig = Rig::new("team_branches_retry", writer).await;
    repository(&rig);
    full_access(&rig).await;
    // The user edits the file the task changes and has not committed it.
    std::fs::write(rig.folder.join("src/a.rs"), "base\nmine\n").unwrap();
    let ids = rig.plan(&[isolated("append a")]).await;
    rig.run().await;

    until("held", || async {
        rig.task(&ids[0]).await.merge == Some(TaskMerge::Held)
    })
    .await;
    let held = rig.task(&ids[0]).await;
    assert!(
        held.merge_note.contains("uncommitted changes in src/a.rs"),
        "{}",
        held.merge_note
    );
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\nmine\n",
        "the user's change is untouched"
    );

    // The user puts it away; the lead's accept merges.
    git(&rig.folder, &["checkout", "--", "src/a.rs"]);
    let waiting = rig
        .state()
        .pass_task(&rig.lead, &ids[0], PassedBy::Lead)
        .await
        .unwrap();
    assert_eq!(waiting.merge, Some(TaskMerge::Waiting));
    rig.launcher().team_changed(&rig.lead).await;
    until("merged", || async { merged(&rig, &ids[0]).await }).await;
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\na\n"
    );
}

#[tokio::test]
async fn the_user_is_asked_before_a_merge_and_a_no_holds_it_for_the_lead() {
    let rig = Rig::new("team_branches_ask", writer).await;
    repository(&rig);
    rig.state()
        .set_thread_approvals(&rig.lead, Some(ApprovalPolicy::Sandbox))
        .await
        .unwrap();
    let ids = rig.plan(&[isolated("append a")]).await;
    rig.run().await;

    let asked = || {
        rig.events
            .lock()
            .unwrap()
            .iter()
            .find_map(|event| match event {
                ThreadEvent::Approval(asked)
                    if asked.request.what().contains("merge team task") =>
                {
                    Some(asked.id)
                }
                _ => None,
            })
    };
    until("the user is asked", || async { asked().is_some() }).await;
    assert_eq!(rig.task(&ids[0]).await.merge, Some(TaskMerge::Waiting));
    assert!(
        rig.launcher()
            .approvals
            .answer(asked().unwrap(), Decision::Deny)
    );

    until("held", || async {
        rig.task(&ids[0]).await.merge == Some(TaskMerge::Held)
    })
    .await;
    let held = rig.task(&ids[0]).await;
    assert!(
        held.merge_note.contains("not allowed"),
        "{}",
        held.merge_note
    );
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\n"
    );
}

#[tokio::test]
async fn a_stop_keeps_the_worktree_with_work_and_the_next_run_finds_it() {
    let go = Arc::new(AtomicBool::new(false));
    let going = Arc::clone(&go);
    let rig = Rig::new("team_branches_stop", move |asked| {
        if asked.lead {
            return Out::Say("Noted.".into());
        }
        // After it, each hands in what its worktree holds.
        if going.load(Ordering::SeqCst) {
            return Out::Say(DONE.into());
        }
        // Before the stop: the first writes and then works on; the second only works on.
        match (&asked.result, asked.user.contains("append a")) {
            (None, true) => Out::Call("run_command", json!({ "command": "echo a >> src/a.rs" })),
            _ => Out::Hang,
        }
    })
    .await;
    repository(&rig);
    full_access(&rig).await;
    let ids = rig.plan(&[isolated("append a"), isolated("make b")]).await;
    rig.run().await;
    let dirty = rig.task(&ids[0]).await.worktree.unwrap();
    let clean = rig.task(&ids[1]).await.worktree.unwrap();
    until("the first wrote its line", || async {
        std::fs::read_to_string(Path::new(&dirty).join("src/a.rs")).unwrap() == "base\na\n"
    })
    .await;

    rig.runner().stop(&rig.lead).await.unwrap();
    rig.pass_after(GRACE_MS).await;
    assert_eq!(rig.ended().await, Some(TeamEnd::Stopped));
    // The clean worktree is gone, its branch named for the next run; the one with work
    // stays, and the lead reads so.
    assert!(!Path::new(&clean).exists());
    let second = rig.task(&ids[1]).await;
    assert_eq!((second.worktree, second.branch.is_some()), (None, true));
    assert!(Path::new(&dirty).is_dir());
    assert_eq!(
        rig.task(&ids[0]).await.worktree.as_deref(),
        Some(dirty.as_str())
    );
    until("the end line names it", || async {
        rig.lines()
            .await
            .iter()
            .any(|line| line.starts_with("Team ended") && line.contains("keeps its worktree"))
    })
    .await;

    // A new process finds the worktree again, and the work in it is merged.
    go.store(true, Ordering::SeqCst);
    let restarted = Launcher {
        team: Arc::default(),
        ..rig.launcher().clone()
    };
    restarted.team_settle(&rig.lead).await;
    rig.run().await;
    assert_eq!(
        rig.task(&ids[0]).await.worktree.as_deref(),
        Some(dirty.as_str())
    );
    until("both merged", || async {
        merged(&rig, &ids[0]).await && merged(&rig, &ids[1]).await
    })
    .await;
    // The line written before the stop is in, once.
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\na\n"
    );
    assert!(!Path::new(&dirty).exists());
}

#[tokio::test]
async fn a_merge_that_waits_runs_again_after_a_restart() {
    let rig = Rig::new("team_branches_restart", writer).await;
    repository(&rig);
    let ids = rig.plan(&[isolated("append a")]).await;
    // Asked of a user who never answers, the merge waits.
    rig.state()
        .set_thread_approvals(&rig.lead, Some(ApprovalPolicy::Sandbox))
        .await
        .unwrap();
    rig.run().await;
    until("the user is asked", || async {
        rig.events
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(event, ThreadEvent::Approval(_)))
    })
    .await;
    assert_eq!(rig.task(&ids[0]).await.waits_on, Some(WaitsOn::Merge));

    // A new process, in full access now: nothing of the merge is in memory.
    rig.runtime.team_tick.abort();
    full_access(&rig).await;
    let restarted = Launcher {
        team: Arc::default(),
        ..rig.launcher().clone()
    };
    restarted
        .team_pass_at(&rig.lead, timestamp_ms().unwrap())
        .await
        .unwrap();
    until("merged", || async { merged(&rig, &ids[0]).await }).await;
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\na\n"
    );
}
