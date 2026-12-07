//! A member of an isolated task stays in its worktree: a command that goes to the
//! user's checkout is refused, a write there is kept from happening or found and held
//! for the lead with the path, the user's file is left as it is, and a branch with
//! nothing on it is never counted as merged.

use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};

use dusk_protocol::thread::TaskMerge;
use serde_json::json;

use super::{
    branches::{branches, full_access, git, isolated, repository},
    *,
};
use crate::state::{StoppedBy, TaskFiles, WaitsOn};

/// The user's checkout, told to a script once the rig has made it.
type Checkout = Arc<OnceLock<PathBuf>>;

/// What every thread of the team was sent or sent itself, in one text.
async fn said(rig: &Rig, thread: &str) -> String {
    let messages = rig.state().list_messages(thread).await.unwrap();
    let texts: Vec<String> = messages
        .into_iter()
        .map(|message| message.content)
        .collect();
    texts.join("\n")
}

async fn held_merge(rig: &Rig, id: &str) -> bool {
    let task = rig.task(id).await;
    task.waits_on == Some(WaitsOn::Lead) && task.merge == Some(TaskMerge::Held)
}

/// The command of the live run: `cd <the user's checkout> && write`. It is refused
/// before it runs; the member then claims the work is done. Its branch has nothing, so
/// the queue hands the task back twice and then holds it for the lead: never merged.
#[tokio::test]
async fn a_member_that_goes_to_the_users_checkout_is_refused_and_its_empty_branch_is_held() {
    let checkout = Checkout::default();
    let told = Arc::clone(&checkout);
    let rig = Rig::new("team_contain_cd", move |asked| {
        if asked.lead {
            return Out::Say("Noted.".into());
        }
        if asked.result.is_some() || !asked.user.contains("Task #") {
            return Out::Say(DONE.into());
        }
        let main = told.get().unwrap().display();
        let command = format!("cd {main} && printf 'alpha\\n' > src/alpha.rs");
        Out::Call("run_command", json!({ "command": command }))
    })
    .await;
    repository(&rig);
    checkout.set(rig.folder.clone()).unwrap();
    full_access(&rig).await;
    let id = rig.plan(&[isolated("make alpha")]).await.remove(0);
    rig.run().await;

    until("the empty branch is held", || held_merge(&rig, &id)).await;
    let task = rig.task(&id).await;
    assert_eq!(task.status, PlanStatus::Review);
    assert!(
        task.merge_note.contains("had nothing to land"),
        "{}",
        task.merge_note
    );
    assert_eq!(task.gate_attempts, 2, "handed back twice first");
    // The user's checkout is as it was.
    assert!(!rig.folder.join("src/alpha.rs").exists());
    assert_eq!(git(&rig.folder, &["status", "--porcelain"]), "");
    // The member was told why, and where its folder is, in its card too.
    let member = task.owner_thread_id.clone().unwrap();
    let heard = said(&rig, &member).await;
    let dir = task.worktree.clone().unwrap();
    assert!(heard.contains("not run: this command goes to"), "{heard}");
    assert!(heard.contains(&format!("Folder: {dir}")), "{heard}");
    assert!(heard.contains("has nothing to land, try 1 of 2"), "{heard}");
    assert!(heard.contains("has nothing to land, try 2 of 2"), "{heard}");
    // The lead is told it did not land, and nothing was delivered as a merge.
    until("the lead is told", || async {
        let lines = rig.lines().await.join("\n");
        lines.contains("did not land on the team branch") && lines.contains("nothing to land")
    })
    .await;
    let trunk = rig.state().team_run(&rig.lead).await.unwrap().unwrap();
    let trunk = trunk.branch.unwrap().name;
    assert_eq!(
        git(
            &rig.folder,
            &["rev-list", "--count", &format!("main..{trunk}")]
        )
        .trim(),
        "0"
    );
}

/// Where a plugin confines commands (macOS), every command of the member goes to its
/// wrapper under a guard: the user's checkout closed to writing, the member's own
/// worktree open inside it. Here the wrapper only notes the policy and runs the command;
/// the Sandbox plugin's own tests keep the write from happening.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn a_members_commands_go_to_the_wrapper_under_its_guard() {
    use std::os::unix::fs::PermissionsExt;
    let rig = Rig::new("team_contain_guard", move |asked| {
        if asked.lead {
            return Out::Say("Noted.".into());
        }
        if asked.result.is_some() || !asked.user.contains("Task #") {
            return Out::Say(DONE.into());
        }
        Out::Call("run_command", json!({ "command": "echo own > src/own.rs" }))
    })
    .await;
    repository(&rig);
    let noted = rig.folder.with_file_name("policies");
    let wrapper = rig.folder.with_file_name("wrapper");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$2\" >> '{}'\nshift 3\nexec \"$@\"\n",
            noted.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    rig.runtime.config().set_plugged(crate::config::Plugged {
        command_wrapper: Some(vec![wrapper.display().to_string()]),
        ..Default::default()
    });
    full_access(&rig).await;
    let id = rig.plan(&[isolated("make own")]).await.remove(0);
    rig.run().await;

    until("its own file landed", || async {
        rig.task(&id).await.merge == Some(TaskMerge::Merged)
    })
    .await;
    let main = rig.folder.canonicalize().unwrap();
    let own = PathBuf::from(rig.task(&id).await.worktree.unwrap())
        .canonicalize()
        .unwrap();
    let noted = std::fs::read_to_string(&noted).unwrap();
    let policy: serde_json::Value = serde_json::from_str(noted.lines().next().unwrap()).unwrap();
    let folders = |key: &str| -> Vec<PathBuf> {
        let listed = policy[key].as_array().unwrap().iter();
        let paths = listed
            .filter_map(serde_json::Value::as_str)
            .map(PathBuf::from);
        paths
            .map(|path| path.canonicalize().unwrap_or(path))
            .collect()
    };
    // The user's checkout first, then the other worktrees: the team branch's here.
    assert_eq!(folders("read_only")[0], main, "{policy}");
    let writable = folders("writable");
    assert_eq!(writable[0], PathBuf::from("/"), "{policy}");
    assert!(writable.contains(&own), "{policy}");
}

/// A write that got into the user's checkout all the same, by whatever way: the hand-in
/// finds the task's own file there, holds the task for the lead with the path, and the
/// end line names it. The file stays exactly as it was written.
#[tokio::test]
async fn a_file_left_in_the_users_checkout_holds_the_task_and_is_named_not_removed() {
    let checkout = Checkout::default();
    let told = Arc::clone(&checkout);
    let rig = Rig::new("team_contain_stray", move |asked| {
        if asked.lead {
            return Out::Say("Noted.".into());
        }
        if asked.user.contains("Task #") {
            // What a command that escaped would have done.
            let main = told.get().unwrap();
            std::fs::write(main.join("src/alpha.rs"), "alpha\n").unwrap();
        }
        Out::Say(DONE.into())
    })
    .await;
    repository(&rig);
    // The user's own uncommitted work, older than the task: not the member's.
    std::fs::write(rig.folder.join("src/mine.rs"), "mine\n").unwrap();
    checkout.set(rig.folder.clone()).unwrap();
    full_access(&rig).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    let id = rig.plan(&[isolated("make alpha")]).await.remove(0);
    rig.run().await;

    until("held for the lead", || async {
        rig.task(&id).await.waits_on == Some(WaitsOn::Lead)
    })
    .await;
    let task = rig.task(&id).await;
    assert_eq!(task.status, PlanStatus::Review);
    assert_eq!(task.merge, None, "it never reached the queue");
    assert!(
        task.note.contains("wrote outside its worktree") && task.note.contains("src/alpha.rs"),
        "{}",
        task.note
    );
    assert!(!task.note.contains("mine.rs"), "{}", task.note);
    until("the lead is told, with where the work is", || async {
        let lines = rig.lines().await.join("\n");
        lines.contains("src/alpha.rs") && lines.contains("not in your folder")
    })
    .await;
    // Left as it is: the user decides.
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/alpha.rs")).unwrap(),
        "alpha\n"
    );
    assert_eq!(
        std::fs::read_to_string(rig.folder.join("src/mine.rs")).unwrap(),
        "mine\n"
    );
    // The end line names it for the lead's report.
    let launcher = rig.launcher();
    launcher
        .team_stop(&rig.lead, StoppedBy::User)
        .await
        .unwrap();
    until("the team ended", || async { rig.ended().await.is_some() }).await;
    let lines = rig.lines().await.join("\n");
    assert!(
        lines.contains(
            "Members wrote in the user's checkout, outside their worktrees: src/alpha.rs"
        ),
        "{lines}"
    );
    assert!(rig.folder.join("src/alpha.rs").exists());
}

/// A task that owns no file and changed nothing is done without a merge, says so, and
/// its empty branch and worktree are gone.
#[tokio::test]
async fn a_task_without_files_is_done_with_no_changes_and_leaves_no_branch() {
    let rig = Rig::new("team_contain_no_changes", all_done).await;
    repository(&rig);
    full_access(&rig).await;
    let research = NewTask {
        files: TaskFiles::default(),
        ..isolated("find where the parser is")
    };
    let id = rig.plan(&[research]).await.remove(0);
    rig.run().await;

    until("it is done and its worktree gone", || async {
        let task = rig.task(&id).await;
        task.status == PlanStatus::Done && task.worktree.is_none()
    })
    .await;
    let task = rig.task(&id).await;
    assert_eq!(task.merge, Some(TaskMerge::NoChanges));
    until("the team ended", || async { rig.ended().await.is_some() }).await;
    assert_eq!(rig.ended().await, Some(TeamEnd::Done));
    // No empty branch is left: not the task's, and not the team's, on which nothing landed.
    until("the branches are gone", || async {
        branches(&rig) == ["main"]
    })
    .await;
    // Nothing landed, so nothing is offered to the user.
    let run = rig.state().team_run(&rig.lead).await.unwrap().unwrap();
    assert!(run.branch.is_none_or(|branch| branch.delivery.is_none()));
}

/// Who stopped a team is kept: the end line says it to the lead, the chat's log to the
/// user.
#[tokio::test]
async fn a_stopped_team_says_who_stopped_it() {
    let log = |rig: &Rig| {
        let state = rig.runtime.launcher.state.clone();
        let lead = rig.lead.clone();
        async move {
            let entries = state.events(&lead, None, 10).await.unwrap();
            let texts: Vec<String> = entries.iter().map(|entry| entry.text.to_string()).collect();
            texts.join("\n")
        }
    };
    let rig = Rig::new("team_stop_by_user", hang).await;
    rig.plan(&[task("parse the file")]).await;
    rig.run().await;
    // The user's stop of the chat itself, as Esc sends it: the team ends at once.
    rig.launcher().team_cancel(&rig.lead).await.unwrap();
    assert_eq!(rig.ended().await, Some(TeamEnd::Stopped));
    let lines = rig.lines().await.join("\n");
    assert!(
        lines.contains("Team ended: stopped by the user."),
        "{lines}"
    );
    let shown = log(&rig).await;
    assert!(
        shown.contains("Team ended (stopped by you) after"),
        "{shown}"
    );

    let rig = Rig::new("team_stop_by_lead", hang).await;
    rig.plan(&[task("parse the file")]).await;
    rig.run().await;
    // Stopped again while it winds down, it ends at once.
    rig.runner().stop(&rig.lead).await.unwrap();
    rig.runner().stop(&rig.lead).await.unwrap();
    assert_eq!(rig.ended().await, Some(TeamEnd::Stopped));
    let lines = rig.lines().await.join("\n");
    assert!(lines.contains("Team ended: stopped by you."), "{lines}");
    let shown = log(&rig).await;
    assert!(
        shown.contains("Team ended (stopped by the lead) after"),
        "{shown}"
    );
}
