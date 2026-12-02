//! Tasks on branches of their own and the team's merge queue: each isolated task branches
//! from the team branch, the queue lands them on it one at a time, a conflict goes back
//! to its member and a gate runs again on what the sync brought, a restart goes on with
//! the head, and the user's branch is touched once, by the delivery they said yes to.

use std::{
    path::Path,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use dusk_protocol::thread::{DeliveryState, QueueStep as Shown, TaskMerge};
use serde_json::json;

use super::*;
use crate::{
    config::ApprovalPolicy,
    state::{QueueStep, TaskFiles, WaitsOn, timestamp_ms},
};

pub(super) fn git(dir: &Path, args: &[&str]) -> String {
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
pub(super) fn repository(rig: &Rig) {
    let dir = &rig.folder;
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.email", "team@example.invalid"]);
    git(dir, &["config", "user.name", "Team"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    std::fs::write(dir.join("src/a.rs"), "base\n").unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "base"]);
}

pub(super) async fn full_access(rig: &Rig) {
    rig.state()
        .set_thread_approvals(&rig.lead, Some(ApprovalPolicy::FullAccess))
        .await
        .unwrap();
}

/// An isolated task that may change `src/`, checked by `gate`.
fn gated(text: &str, gate: &str) -> NewTask {
    NewTask {
        files: TaskFiles::new(["src/"]).unwrap(),
        acceptance: "the line is there".into(),
        gate: Some(crate::state::GoalCheck::Command {
            command: gate.into(),
        }),
        isolated: Some(true),
        ..task(text)
    }
}

pub(super) fn isolated(text: &str) -> NewTask {
    gated(text, "true")
}

/// A member writes what its card names, then hands in. Sent back to resolve a merge, it
/// writes both lines.
pub(super) fn writer(asked: &Asked) -> Out {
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
    } else if asked.user.contains("make c") {
        "echo c > src/c.rs"
    } else {
        return Out::Say(DONE.into());
    };
    Out::Call("run_command", json!({ "command": command }))
}

async fn merged(rig: &Rig, id: &str) -> bool {
    let task = rig.task(id).await;
    task.status == PlanStatus::Done && task.merge == Some(TaskMerge::Merged)
}

/// The team branch's name, as the team records it.
async fn team_branch(rig: &Rig) -> String {
    rig.state()
        .team_run(&rig.lead)
        .await
        .unwrap()
        .unwrap()
        .branch
        .unwrap()
        .name
}

async fn delivery(rig: &Rig) -> Option<dusk_protocol::thread::TeamDelivery> {
    let team = rig
        .state()
        .team(&rig.lead, timestamp_ms().unwrap())
        .await
        .unwrap()
        .unwrap();
    team.branch.and_then(|branch| branch.delivery)
}

pub(super) fn branches(rig: &Rig) -> Vec<String> {
    git(
        &rig.folder,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
    )
    .lines()
    .map(str::to_owned)
    .collect()
}

/// Runs `ids` to a done team with a delivery asked for; answers the team branch.
async fn until_offered(rig: &Rig, ids: &[String]) -> String {
    until("all landed", || async {
        let mut all = true;
        for id in ids {
            all &= merged(rig, id).await;
        }
        all
    })
    .await;
    until("the team ended", || async { rig.ended().await.is_some() }).await;
    assert_eq!(rig.ended().await, Some(TeamEnd::Done));
    until("the user is asked", || async {
        delivery(rig).await.map(|asked| asked.state) == Some(DeliveryState::PendingApproval)
    })
    .await;
    team_branch(rig).await
}

#[tokio::test]
async fn tasks_land_on_the_team_branch_in_queue_order_and_one_yes_delivers_them() {
    let rig = Rig::new("team_queue_order", writer).await;
    repository(&rig);
    full_access(&rig).await;
    let main_before = git(&rig.folder, &["rev-parse", "main"]);
    let ids = rig.plan(&[isolated("append a"), isolated("make b")]).await;

    // Both hold `src/`, which two tasks in the one folder could not.
    assert_eq!(rig.run().await, 2);
    let trunk = team_branch(&rig).await;
    assert!(trunk.starts_with("team/"), "{trunk}");
    let first = rig.task(&ids[0]).await;
    let dir = first.worktree.clone().unwrap();
    assert!(!Path::new(&dir).starts_with(&rig.folder), "beside it");
    // Cut from the team branch, which starts where main is.
    assert_eq!(
        git(Path::new(&dir), &["merge-base", "HEAD", &trunk]).trim(),
        main_before.trim()
    );

    let branch = until_offered(&rig, &ids).await;
    assert_eq!(branch, trunk);
    // Nothing reached the user's checkout before the yes.
    assert_eq!(git(&rig.folder, &["rev-parse", "main"]), main_before);
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\n"
    );
    // One merge commit a task on the team branch, in the order they entered the queue.
    let subjects = git(
        &rig.folder,
        &[
            "log",
            "--first-parent",
            "--merges",
            "--reverse",
            "--format=%s",
            &format!("main..{trunk}"),
        ],
    );
    let mut queued = Vec::new();
    for id in &ids {
        let task = rig.task(id).await;
        queued.push((task.queued_at.unwrap(), task.task_id.clone()));
    }
    queued.sort();
    let landed: Vec<String> = queued
        .iter()
        .map(|(_, id)| format!("Team task #{}", &id[id.len() - 8..]))
        .collect();
    let order: Vec<&str> = subjects.lines().collect();
    assert_eq!(order.len(), 2, "{subjects}");
    for (subject, expected) in order.iter().zip(&landed) {
        assert!(subject.starts_with(expected.as_str()), "{subjects}");
    }
    // The task worktrees went once landed; their branches stay until the delivery.
    assert!(!Path::new(&dir).exists());
    assert_eq!(rig.task(&ids[0]).await.worktree, None);
    assert!(branches(&rig).iter().any(|name| name.starts_with("agent/")));
    let asked = delivery(&rig).await.unwrap();
    assert_eq!((asked.files, asked.tasks.len()), (2, 2));

    // The yes: main moves up to the team branch, and what the team made is gone.
    rig.launcher().team_deliver(&rig.lead, true).await.unwrap();
    let done = delivery(&rig).await.unwrap();
    assert_eq!(done.state, DeliveryState::Delivered, "{}", done.note);
    assert!(done.note.contains("fast-forwarded"), "{}", done.note);
    assert_eq!(
        git(&rig.folder, &["rev-parse", "main"]),
        git(&rig.folder, &["rev-parse", "HEAD"])
    );
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\na\n"
    );
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/b.rs")).unwrap(),
        "b\n"
    );
    assert_eq!(git(&rig.folder, &["status", "--porcelain"]), "");
    assert_eq!(branches(&rig), ["main"]);
    // A second answer finds no question.
    assert!(rig.launcher().team_deliver(&rig.lead, true).await.is_err());
}

#[tokio::test]
async fn a_conflict_goes_back_to_its_member_and_lands_once_resolved() {
    let rig = Rig::new("team_queue_conflict", writer).await;
    repository(&rig);
    full_access(&rig).await;
    let ids = rig
        .plan(&[isolated("append a"), isolated("append b")])
        .await;
    rig.run().await;

    let branch = until_offered(&rig, &ids).await;
    // One of them conflicted once and its member resolved it in its worktree.
    let mut tries = Vec::new();
    for id in &ids {
        tries.push(rig.task(id).await.sync_attempts);
    }
    tries.sort();
    assert_eq!(tries, [0, 1]);
    let resolved = git(&rig.folder, &["show", &format!("{branch}:src/a.rs")]);
    assert_eq!(resolved, "base\na\nb\n");
    // It was told what the other side was for.
    let member = rig
        .task(if rig.task(&ids[0]).await.sync_attempts == 1 {
            &ids[0]
        } else {
            &ids[1]
        })
        .await
        .owner_thread_id
        .unwrap();
    let told: Vec<String> = sqlx::query_scalar(
        "SELECT content FROM messages WHERE thread_id = ? AND content LIKE '%merge queue%'",
    )
    .bind(&member)
    .fetch_all(&rig.state().pool)
    .await
    .unwrap();
    assert!(
        told.iter()
            .any(|text| text.contains("src/a.rs") && text.contains("The other side: #")),
        "{told:?}"
    );
    // The user's checkout never saw any of it.
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\n"
    );
    assert_eq!(git(&rig.folder, &["status", "--porcelain"]), "");
}

#[tokio::test]
async fn a_conflict_held_for_the_lead_stays_and_lands_once_its_member_resolves_it() {
    // Members leave the conflict as it is until the lead sends one back.
    let resolve = Arc::new(AtomicBool::new(false));
    let told = resolve.clone();
    let rig = Rig::new("team_queue_held_conflict", move |asked| {
        if !asked.lead
            && asked.result.is_none()
            && asked.user.contains("left conflicts in src/a.rs")
            && !told.load(Ordering::SeqCst)
        {
            return Out::Say(DONE.into());
        }
        writer(asked)
    })
    .await;
    repository(&rig);
    full_access(&rig).await;
    let ids = rig
        .plan(&[isolated("append a"), isolated("append b")])
        .await;
    rig.run().await;

    let held_one = || async {
        for id in &ids {
            let task = rig.task(id).await;
            if task.waits_on == Some(WaitsOn::Lead) {
                return Some(task);
            }
        }
        None
    };
    until("held for the lead", || async { held_one().await.is_some() }).await;
    let held = held_one().await.unwrap();
    assert_eq!(held.merge, Some(TaskMerge::Conflict), "{}", held.merge_note);
    assert_eq!(held.sync_attempts, 2);
    // The conflict and what its member left in it stay in its worktree: nothing undone.
    let dir = held.worktree.clone().unwrap();
    git(
        Path::new(&dir),
        &["rev-parse", "-q", "--verify", "MERGE_HEAD"],
    );
    assert!(
        std::fs::read_to_string(Path::new(&dir).join("src/a.rs"))
            .unwrap()
            .contains("<<<<<<<")
    );

    // The lead's reject: its member resolves the conflict, and it lands with fresh tries.
    resolve.store(true, Ordering::SeqCst);
    rig.state()
        .rework_task(
            &rig.lead,
            &held.task_id,
            "resolve it",
            timestamp_ms().unwrap(),
        )
        .await
        .unwrap();
    rig.pass().await;
    until("landed", || async { merged(&rig, &held.task_id).await }).await;
    // Its tries started again with the lead's decision; the count only grows.
    let landed = rig.task(&held.task_id).await;
    assert_eq!((landed.sync_attempts, landed.sync_tries()), (3, 0));
    let trunk = team_branch(&rig).await;
    assert_eq!(
        git(&rig.folder, &["show", &format!("{trunk}:src/a.rs")]),
        "base\na\nb\n"
    );
}

#[tokio::test]
async fn the_gate_runs_again_on_what_the_sync_brought_and_holds_after_two_tries() {
    let rig = Rig::new("team_queue_gate", |asked| {
        if asked.lead {
            return Out::Say("Noted.".into());
        }
        // The second task hands in only once the test lets it, after the first landed.
        match (asked.user.contains("make b"), &asked.result) {
            (true, None) => Out::Call("run_command", json!({ "command": "echo b > src/b.rs" })),
            (true, Some(_)) => Out::Held(DONE.into()),
            _ => writer(asked),
        }
    })
    .await;
    repository(&rig);
    full_access(&rig).await;
    // The second task's gate fails once the first task's file is in its branch.
    let ids = rig
        .plan(&[isolated("make c"), gated("make b", "test ! -f src/c.rs")])
        .await;
    rig.run().await;
    until("the first landed", || async { merged(&rig, &ids[0]).await }).await;
    rig.let_through();

    until("held for the lead", || async {
        rig.task(&ids[1]).await.merge == Some(TaskMerge::Held)
    })
    .await;
    let held = rig.task(&ids[1]).await;
    assert_eq!(held.gate_attempts, 2);
    assert_eq!(held.sync_attempts, 0);
    assert_eq!(
        (held.status, held.waits_on.clone()),
        (PlanStatus::Review, Some(WaitsOn::Lead))
    );
    assert!(
        held.merge_note.contains("gate failed"),
        "{}",
        held.merge_note
    );
    until("the lead read of it", || async {
        rig.lines()
            .await
            .iter()
            .any(|line| line.contains("did not land on the team branch"))
    })
    .await;
    // Its member was sent the gate's output twice.
    let member = held.owner_thread_id.unwrap();
    let uids = rig.uids(&member).await;
    assert!(uids.iter().any(|uid| uid.ends_with(":2")), "{uids:?}");
    // The team branch holds only the first.
    let trunk = team_branch(&rig).await;
    let landed = git(&rig.folder, &["ls-tree", "--name-only", &trunk, "src/"]);
    assert_eq!(landed, "src/a.rs\nsrc/c.rs\n");
}

#[tokio::test]
async fn a_restart_mid_queue_goes_on_with_the_head() {
    let rig = Rig::new("team_queue_restart", writer).await;
    repository(&rig);
    full_access(&rig).await;
    // A worker that died with the old process: it holds the queue and does nothing.
    rig.launcher().team.queues.lock().insert(rig.lead.clone());
    let ids = rig.plan(&[isolated("append a")]).await;
    rig.run().await;
    until("in the queue", || async {
        rig.task(&ids[0]).await.waits_on == Some(WaitsOn::Merge)
    })
    .await;
    // It was cut off as it merged.
    rig.state()
        .set_queue_step(&rig.lead, &ids[0], QueueStep::Merging, false)
        .await
        .unwrap();
    let team = rig
        .state()
        .team(&rig.lead, timestamp_ms().unwrap())
        .await
        .unwrap()
        .unwrap();
    let queue = team.branch.unwrap().queue;
    assert_eq!(queue.len(), 1);
    assert_eq!(queue[0].step, Shown::Merging);
    assert_eq!(
        rig.state()
            .plan_task_view(&rig.lead, &ids[0])
            .await
            .unwrap()
            .branch
            .unwrap()
            .queue,
        Some(1)
    );

    // A new process: nothing of the queue is in memory.
    rig.runtime.team_tick.abort();
    let restarted = Launcher {
        team: Arc::default(),
        ..rig.launcher().clone()
    };
    restarted
        .team_pass_at(&rig.lead, timestamp_ms().unwrap())
        .await
        .unwrap();
    until("landed", || async { merged(&rig, &ids[0]).await }).await;
    let trunk = team_branch(&rig).await;
    assert_eq!(
        git(&rig.folder, &["show", &format!("{trunk}:src/a.rs")]),
        "base\na\n"
    );
}

#[tokio::test]
async fn a_dirty_checkout_or_a_no_keeps_the_team_branch_and_touches_nothing() {
    let rig = Rig::new("team_queue_keep", writer).await;
    repository(&rig);
    full_access(&rig).await;
    let ids = rig.plan(&[isolated("append a")]).await;
    rig.run().await;
    let trunk = until_offered(&rig, &ids).await;
    let main_before = git(&rig.folder, &["rev-parse", "main"]);

    // The user's uncommitted change: the yes merges nothing and says so.
    std::fs::write(rig.folder.join("src/a.rs"), "base\nmine\n").unwrap();
    rig.launcher().team_deliver(&rig.lead, true).await.unwrap();
    let kept = delivery(&rig).await.unwrap();
    assert_eq!(kept.state, DeliveryState::Kept);
    assert!(
        kept.note.contains("uncommitted changes") && kept.note.contains(&trunk),
        "{}",
        kept.note
    );
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\nmine\n"
    );
    assert_eq!(git(&rig.folder, &["rev-parse", "main"]), main_before);
    assert!(branches(&rig).contains(&trunk));
}

#[tokio::test]
async fn a_no_keeps_every_branch_and_a_yes_never_deletes_unmerged_work() {
    let rig = Rig::new("team_queue_no", writer).await;
    repository(&rig);
    full_access(&rig).await;
    let ids = rig.plan(&[isolated("append a")]).await;
    rig.run().await;
    let trunk = until_offered(&rig, &ids).await;
    let task_branch = rig.task(&ids[0]).await.branch.unwrap();

    // While the queue lands a task, the team branch may still change: no answer counts.
    rig.launcher().team.queues.lock().insert(rig.lead.clone());
    assert!(rig.launcher().team_deliver(&rig.lead, true).await.is_err());
    rig.launcher().team.queues.lock().remove(&rig.lead);
    assert_eq!(
        delivery(&rig).await.map(|asked| asked.state),
        Some(DeliveryState::PendingApproval)
    );

    rig.launcher().team_deliver(&rig.lead, false).await.unwrap();
    let kept = delivery(&rig).await.unwrap();
    assert_eq!(kept.state, DeliveryState::Kept);
    // The kept team branch holds the task's work: its branch, all merged there, goes.
    let names = branches(&rig);
    assert!(
        names.contains(&trunk) && !names.contains(&task_branch),
        "{names:?}"
    );
    let first = trunk.clone();
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/a.rs")).unwrap(),
        "base\n"
    );

    // A second team: a task branch gets a commit the team branch never had.
    let more = rig.plan(&[isolated("make b")]).await;
    rig.run().await;
    let trunk = until_offered(&rig, &more).await;
    let late = rig.task(&more[0]).await.branch.unwrap();
    let side = rig.folder.parent().unwrap().join("side");
    git(
        &rig.folder,
        &["worktree", "add", "-q", side.to_str().unwrap(), &late],
    );
    std::fs::write(side.join("src/late.rs"), "late\n").unwrap();
    git(&side, &["add", "-A"]);
    git(&side, &["commit", "-q", "-m", "late"]);
    git(&rig.folder, &["worktree", "remove", side.to_str().unwrap()]);
    // The user's branch moved on meanwhile: the yes is a merge commit.
    std::fs::write(rig.folder.join("notes.md"), "mine\n").unwrap();
    git(&rig.folder, &["add", "notes.md"]);
    git(&rig.folder, &["commit", "-q", "-m", "mine"]);

    rig.launcher().team_deliver(&rig.lead, true).await.unwrap();
    let done = delivery(&rig).await.unwrap();
    assert_eq!(done.state, DeliveryState::Delivered, "{}", done.note);
    assert!(done.note.contains("merge commit"), "{}", done.note);
    assert!(done.note.contains(&late), "{}", done.note);
    let names = branches(&rig);
    assert!(names.contains(&late), "unmerged work stays: {names:?}");
    assert!(!names.contains(&trunk), "{names:?}");
    // The first team's kept branch is the user's.
    assert!(names.contains(&first), "{names:?}");
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/b.rs")).unwrap(),
        "b\n"
    );
    assert!(!rig.folder.join("src/late.rs").exists());
}

/// What a team leaves that holds nothing of its own goes once the user answers: a team
/// branch made again after its end, with its clean worktree. The kept branch stays.
#[tokio::test]
async fn an_empty_branch_left_by_the_team_goes_with_its_clean_worktree() {
    let rig = Rig::new("team_queue_sweep", writer).await;
    repository(&rig);
    full_access(&rig).await;
    let ids = rig.plan(&[isolated("append a")]).await;
    rig.run().await;
    let trunk = until_offered(&rig, &ids).await;
    let stray = format!("{trunk}-2");
    let dir = rig.folder.parent().unwrap().join("stray");
    git(
        &rig.folder,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            &stray,
            dir.to_str().unwrap(),
            "main",
        ],
    );
    rig.launcher().team_deliver(&rig.lead, false).await.unwrap();
    let names = branches(&rig);
    assert!(!names.contains(&stray), "{names:?}");
    assert!(!dir.exists(), "its worktree went with it");
    assert!(names.contains(&trunk), "the kept branch stays: {names:?}");
}

#[tokio::test]
async fn a_stop_keeps_the_worktree_with_work_and_the_next_run_finds_it() {
    let go = Arc::new(AtomicBool::new(false));
    let going = Arc::clone(&go);
    let rig = Rig::new("team_branches_stop", move |asked| {
        if asked.lead {
            return Out::Say("Noted.".into());
        }
        // After it, each hands in what its worktree holds; the one whose worktree was
        // clean makes its file first, since a branch with nothing on it never lands.
        if going.load(Ordering::SeqCst) {
            let make = "[ -n \"$(git status --porcelain)\" ] || echo b > src/b.rs";
            return match asked.result {
                None => Out::Call("run_command", json!({ "command": make })),
                Some(_) => Out::Say(DONE.into()),
            };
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
    // stays, and the lead reads so. Nothing landed, so the user is asked nothing.
    assert!(!Path::new(&clean).exists());
    let second = rig.task(&ids[1]).await;
    assert_eq!((second.worktree, second.branch.is_some()), (None, true));
    assert!(Path::new(&dirty).is_dir());
    assert_eq!(delivery(&rig).await, None);
    until("the end line names it", || async {
        rig.lines()
            .await
            .iter()
            .any(|line| line.starts_with("Team ended") && line.contains("keeps its worktree"))
    })
    .await;

    // A new process finds the worktree again, and the work in it lands.
    go.store(true, Ordering::SeqCst);
    let restarted = Launcher {
        team: Arc::default(),
        ..rig.launcher().clone()
    };
    restarted.team_settle(&rig.lead).await;
    rig.run().await;
    let trunk = until_offered(&rig, &ids).await;
    assert_eq!(
        git(&rig.folder, &["show", &format!("{trunk}:src/a.rs")]),
        "base\na\n"
    );
    assert!(!Path::new(&dirty).exists());
}
