//! What the second live run got wrong, kept from coming back: a gate runs and does not go to
//! the user's checkout, only the user answers the delivery and the lead can only raise
//! it, a team that stalls again and again ends itself, an empty branch does not ask its
//! member to invent a change, and a task with files works on a branch of its own unless
//! the lead opts it out.

use dusk_protocol::thread::{DeliveryState, TaskMerge};
use serde_json::json;

use super::super::{
    branches::queue::{EMPTY, NO_CHANGE, empty_note},
    end::MAX_STALLS,
    members::hand_in::Report,
};
use super::{
    branches::{full_access, git, isolated, repository, writer},
    *,
};
use crate::{
    state::{GoalCheck, PassedBy, TaskFiles, WaitsOn},
    tools::TeamRunner,
};

/// A member that writes `src/b.rs` in its own folder, then says it is done.
fn writes_b(asked: &Asked) -> Out {
    if asked.lead {
        return Out::Say("Noted.".into());
    }
    if asked.result.is_some() || !asked.user.contains("Task #") {
        return Out::Say(DONE.into());
    }
    Out::Call("run_command", json!({ "command": "echo b > src/b.rs" }))
}

fn with_gate(text: &str, gate: &str) -> NewTask {
    NewTask {
        gate: Some(GoalCheck::Command {
            command: gate.into(),
        }),
        ..isolated(text)
    }
}

/// The gate of the live run: `git -C <the user's checkout> merge --ff-only <branch>`.
/// The core does not run it: the task waits for the lead with the reason, and the
/// user's branch is where it was.
#[tokio::test]
async fn a_gate_that_goes_to_the_users_checkout_is_not_run() {
    let rig = Rig::new("team_guard_gate_cd", writes_b).await;
    repository(&rig);
    full_access(&rig).await;
    let main = rig.folder.canonicalize().unwrap();
    let before = git(&rig.folder, &["rev-parse", "main"]);
    let gate = format!("git -C {} merge --ff-only agent/team-x", main.display());
    let id = rig.plan(&[with_gate("make b", &gate)]).await.remove(0);
    rig.run().await;

    until("the task waits for the lead", || async {
        rig.task(&id).await.waits_on == Some(WaitsOn::Lead)
    })
    .await;
    let task = rig.task(&id).await;
    assert!(task.note.contains("its gate was not run"), "{}", task.note);
    assert!(task.note.contains("a gate is a check"), "{}", task.note);
    assert_eq!(git(&rig.folder, &["rev-parse", "main"]), before);
    assert_eq!(git(&rig.folder, &["status", "--porcelain"]), "");
}

/// The gate of a task in a worktree of its own runs whether or not a plugin confines
/// commands. Without a command wrapper it runs unconfined: the core confines nothing.
#[tokio::test]
async fn a_gate_runs_without_a_sandbox_plugin() {
    let rig = Rig::new("team_guard_gate_plain", writes_b).await;
    repository(&rig);
    full_access(&rig).await;
    let marker = rig.folder.with_file_name("gate-ran");
    let gate = format!("echo ran > {}", marker.display());
    let id = rig.plan(&[with_gate("make b", &gate)]).await.remove(0);
    rig.run().await;

    until("the gate ran", || async { marker.exists() }).await;
    until("the task passed its gate and landed", || async {
        rig.task(&id).await.merge == Some(TaskMerge::Merged)
    })
    .await;
    let task = rig.task(&id).await;
    assert!(!task.note.contains("gate failed"), "{}", task.note);
}

/// Where a plugin confines commands (macOS), the gate goes to its wrapper under the
/// guard, as a member's commands do: the user's checkout closed to writing, the task's
/// own worktree open inside it. Here the wrapper only notes the policy and runs the
/// command; the Sandbox plugin's own tests keep the write from happening.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn a_gate_goes_to_the_wrapper_under_the_guard() {
    use std::os::unix::fs::PermissionsExt;
    let rig = Rig::new("team_guard_gate_write", writes_b).await;
    repository(&rig);
    let noted = rig.folder.with_file_name("gate-policies");
    let wrapper = rig.folder.with_file_name("gate-wrapper");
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
    let main = rig.folder.canonicalize().unwrap();
    let marker = rig.folder.with_file_name("gate-ran-wrapped");
    let gate = format!("echo ran > {}", marker.display());
    let id = rig.plan(&[with_gate("make b", &gate)]).await.remove(0);
    rig.run().await;

    until("the gate ran", || async { marker.exists() }).await;
    let own = PathBuf::from(rig.task(&id).await.worktree.unwrap())
        .canonicalize()
        .unwrap();
    // The member's own command went through the wrapper first, the gate's is the last line.
    let noted = std::fs::read_to_string(&noted).unwrap();
    let policy: serde_json::Value = serde_json::from_str(noted.lines().last().unwrap()).unwrap();
    let folders = |key: &str| -> Vec<PathBuf> {
        let listed = policy[key].as_array().unwrap().iter();
        let paths = listed
            .filter_map(serde_json::Value::as_str)
            .map(PathBuf::from);
        paths
            .map(|path| path.canonicalize().unwrap_or(path))
            .collect()
    };
    assert_eq!(folders("read_only")[0], main, "{policy}");
    let writable = folders("writable");
    assert_eq!(writable[0], PathBuf::from("/"), "{policy}");
    assert!(writable.contains(&own), "{policy}");
}

/// The lead's `deliver` only asks: the question is the user's before and after it,
/// nothing is merged, and a branch the user kept is offered again.
#[tokio::test]
async fn deliver_raises_the_users_question_and_merges_nothing() {
    let rig = Rig::new("team_guard_deliver", writes_b).await;
    repository(&rig);
    full_access(&rig).await;
    let id = rig.plan(&[isolated("make b")]).await.remove(0);
    let before = git(&rig.folder, &["rev-parse", "main"]);
    // While it runs there is nothing to ask.
    rig.run().await;
    until("it landed and the team ended", || async {
        rig.task(&id).await.merge == Some(TaskMerge::Merged) && rig.ended().await.is_some()
    })
    .await;
    let asked = || async {
        let run = rig.state().team_run(&rig.lead).await.unwrap().unwrap();
        run.branch.and_then(|branch| branch.delivery)
    };
    until("the user is asked", || async {
        asked().await == Some(DeliveryState::PendingApproval)
    })
    .await;
    // The lead reads what landed from git, with the end line.
    until("the lead is told what landed", || async {
        let lines = rig.lines().await.join("\n");
        lines.contains("Landed on") && lines.contains("src/b.rs")
    })
    .await;

    let said = rig.runner().deliver(&rig.lead).await.unwrap();
    assert!(said.starts_with("asked:"), "{said}");
    // A suggested reply does not stand in for the question while it is asked.
    let scope = crate::tools::ToolScope::new(&rig.folder, &rig.folder).unwrap();
    let context = crate::tools::ToolContext {
        state: Some(std::sync::Arc::clone(&rig.launcher().state)),
        thread_id: rig.lead.clone(),
        ..crate::testing::tool_context(&scope)
    };
    let suggest = |text: &str| {
        use crate::tools::Tool;
        let context = context.clone();
        let arguments = json!({ "text": text });
        async move { crate::tools::SuggestNext.call(arguments, context).await }
    };
    let merge = suggest("Merge the team branch into main").await.unwrap();
    assert!(merge.starts_with("Not suggested"), "{merge}");
    // Any other suggestion goes on to the chat, which this context does not have.
    let other = suggest("run the tests").await.unwrap_err();
    assert!(format!("{other:#}").contains("no user to suggest to"));
    assert_eq!(asked().await, Some(DeliveryState::PendingApproval));
    assert_eq!(git(&rig.folder, &["rev-parse", "main"]), before);
    assert!(!rig.folder.join("src/b.rs").exists());

    // The user says no; later they tell the lead to merge after all.
    rig.launcher().team_deliver(&rig.lead, false).await.unwrap();
    assert_eq!(asked().await, Some(DeliveryState::Kept));
    rig.runner().deliver(&rig.lead).await.unwrap();
    assert_eq!(asked().await, Some(DeliveryState::PendingApproval));
    assert_eq!(git(&rig.folder, &["rev-parse", "main"]), before);
    // Only their yes merges.
    rig.launcher().team_deliver(&rig.lead, true).await.unwrap();
    assert_eq!(asked().await, Some(DeliveryState::Delivered));
    assert!(rig.folder.join("src/b.rs").exists());
    // Nothing is left to raise.
    let again = rig.runner().deliver(&rig.lead).await.unwrap_err();
    assert!(format!("{again:#}").contains("merged already"), "{again:#}");
}

/// A lead that answers every stall by running the same plan again: the third stall in
/// a row with no task finished ends the team, says so, and does not wake the lead.
#[tokio::test]
async fn a_team_that_stalls_again_and_again_ends_itself() {
    let rig = Rig::new("team_guard_stalls", all_done).await;
    let ids = rig
        .plan(&[
            NewTask {
                key: Some("a".into()),
                ..task("given up")
            },
            NewTask {
                after: vec!["a".into()],
                ..task("behind it")
            },
        ])
        .await;
    rig.state()
        .fail_task(&rig.lead, &ids[0], "no")
        .await
        .unwrap();

    // The first stall: one line, the lead answers and changes nothing, the team ends.
    assert_eq!(rig.run().await, 0);
    until("the lead answered", || async {
        rig.turns(&rig.lead).await == (1, false)
    })
    .await;
    rig.pass().await;
    assert_eq!(rig.ended().await, Some(TeamEnd::Stalled));
    until("the lead read the end", || async {
        rig.turns(&rig.lead).await == (2, false) && rig.lead_rests().await
    })
    .await;
    // Its runner is past the look for more to read that follows a turn.
    tokio::time::sleep(Duration::from_millis(200)).await;

    // It runs the same plan again: the third stall in a row.
    assert_eq!(rig.run().await, 0);
    assert_eq!(rig.ended().await, Some(TeamEnd::Stalled));
    let lines = rig.lines().await;
    let last = lines.last().unwrap();
    assert!(
        last.contains(&format!("{MAX_STALLS} times in a row")),
        "{last}"
    );
    assert!(last.contains("The lead was not woken"), "{last}");
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with("Nothing can start"))
            .count(),
        1,
        "{lines:?}"
    );
    // The line waits for the user's next message: no turn of the lead starts on it.
    for _ in 0..3 {
        rig.pass().await;
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    assert_eq!(rig.turns(&rig.lead).await, (2, false));
    // The same plan is not run a fourth time; a change of it is.
    let refused = rig.try_run().await.unwrap_err();
    assert!(format!("{refused:#}").contains("stalled 3 times in a row"));
    rig.state().reopen_task(&rig.lead, &ids[0]).await.unwrap();
    assert_eq!(rig.run().await, 1);
}

/// What a member with an empty branch reads asks for the brief's change or for the
/// words that none is needed, and never for a change by itself.
#[test]
fn the_empty_branch_note_asks_for_no_invented_change() {
    let note = empty_note("agent/team-1", &["d.txt".to_owned()]);
    assert!(note.starts_with(EMPTY), "{note}");
    assert!(!note.contains("Make the changes"), "{note}");
    for said in [
        "nothing was committed",
        "If it asks for a change",
        "If it asks for no change, create and change nothing, no placeholder either",
        "Status: blocked",
        "no change needed",
    ] {
        assert!(note.contains(said), "{said}: {note}");
    }
    assert!(note.len() <= crate::state::MAX_NOTE, "{}", note.len());

    let done = Report::of(
        "Looked.\n\nStatus: done\nResult: no change needed, the brief asks for none\nChecked: ls\nNot checked: nothing\nOpen: nothing",
    );
    assert!(done.no_change);
    let blocked = Report::of(
        "Status: blocked\nResult: ran ls only\nChecked: ls\nNot checked: nothing\nOpen: No change needed: the brief says to change no file",
    );
    assert!(blocked.no_change && blocked.blocked.is_some());
    assert!(!Report::of(DONE).no_change);
}

/// The task of the live run: files named, a brief that asks for none to change. Its
/// member says so; the task is held for the lead as a question and never enters the
/// queue, and the lead's accept ends it with no change and no file made up.
#[tokio::test]
async fn no_change_needed_is_a_question_for_the_lead_and_lands_nothing() {
    let rig = Rig::new("team_guard_no_change", |asked| match asked.lead {
        true => Out::Say("Noted.".into()),
        false => Out::Say(
            "Ran ls.\n\nStatus: done\nResult: no change needed: the brief says to change no \
             file\nChecked: ls\nNot checked: nothing\nOpen: nothing"
                .into(),
        ),
    })
    .await;
    repository(&rig);
    full_access(&rig).await;
    let id = rig.plan(&[isolated("only run ls")]).await.remove(0);
    rig.run().await;

    until("it waits for the lead", || async {
        rig.task(&id).await.waits_on == Some(WaitsOn::Lead)
    })
    .await;
    let task = rig.task(&id).await;
    assert!(task.note.starts_with(NO_CHANGE), "{}", task.note);
    assert_eq!(task.gate_attempts, 0, "the queue never had it");
    until("the lead is asked", || async {
        rig.lines().await.join("\n").contains(NO_CHANGE)
    })
    .await;

    rig.state()
        .pass_task(&rig.lead, &id, PassedBy::Lead)
        .await
        .unwrap();
    rig.launcher().team_changed(&rig.lead).await;
    until("it is done with no changes", || async {
        rig.task(&id).await.merge == Some(TaskMerge::NoChanges)
    })
    .await;
    assert_eq!(rig.status(&id).await, PlanStatus::Done);
    until("the lead is told nothing landed", || async {
        rig.lines().await.join("\n").contains("Landed: nothing")
    })
    .await;
    assert_eq!(rig.ended().await, Some(TeamEnd::Done));
    assert_eq!(git(&rig.folder, &["status", "--porcelain"]), "");
}

/// In a repository a task that names files gets a branch of its own without being
/// asked; `isolated: false` keeps one in the user's checkout, and two of those never
/// work there at once, whatever their files.
#[tokio::test]
async fn a_task_with_files_is_isolated_unless_the_lead_opts_it_out() {
    let settings = format!("{ON}  team_at_once: 3\n");
    let rig = Rig::with("team_guard_isolated", &settings, hang).await;
    repository(&rig);
    full_access(&rig).await;
    let files = |text: &str, file: &str, isolated: Option<bool>| NewTask {
        files: TaskFiles::new([file]).unwrap(),
        isolated,
        ..task(text)
    };
    let ids = rig
        .plan(&[
            files("by default", "src/one.rs", None),
            files("in place", "src/two.rs", Some(false)),
            files("in place too", "src/three.rs", Some(false)),
        ])
        .await;

    assert_eq!(rig.run().await, 2, "the second in-place task waits");
    let default = rig.task(&ids[0]).await;
    assert_eq!(default.isolated, Some(true));
    assert!(default.branch.is_some() && default.worktree.is_some());
    let opted_out = rig.task(&ids[1]).await;
    assert_eq!(opted_out.isolated, Some(false));
    assert!(opted_out.branch.is_none());
    assert_eq!(rig.status(&ids[2]).await, PlanStatus::Open);
    assert_eq!(rig.pass().await, 0);
    assert_eq!(rig.status(&ids[2]).await, PlanStatus::Open);
}

/// What makes a commit on the team branch: a task's work and the one merge that lands
/// it. Two tasks without a gate that do not conflict land with four commits, each
/// merge named for its task by a short subject; no sync commit stands between them.
#[tokio::test]
async fn two_tasks_land_with_their_work_and_one_merge_each() {
    let settings = format!("{ON}  team_at_once: 2\n");
    let rig = Rig::with("team_guard_history", &settings, writer).await;
    repository(&rig);
    full_access(&rig).await;
    let ungated = |text: &str| NewTask {
        gate: None,
        ..isolated(text)
    };
    let ids = rig
        .plan(&[
            ungated("make b in /tmp/some/absolute/place/b.rs. Then say so"),
            ungated("make c"),
        ])
        .await;
    rig.run().await;
    // Without a gate each waits for the lead, one after the other, so the second is
    // behind the team branch when it lands.
    for id in &ids {
        until("it waits for the lead", || async {
            let task = rig.task(id).await;
            task.status == PlanStatus::Review && task.waits_on.is_none()
        })
        .await;
        rig.state()
            .pass_task(&rig.lead, id, PassedBy::Lead)
            .await
            .unwrap();
        rig.launcher().team_changed(&rig.lead).await;
        until("it landed", || async {
            rig.task(id).await.merge == Some(TaskMerge::Merged)
        })
        .await;
    }
    let run = rig.state().team_run(&rig.lead).await.unwrap().unwrap();
    let range = format!("main..{}", run.branch.unwrap().name);
    assert_eq!(
        git(&rig.folder, &["rev-list", "--count", &range]).trim(),
        "4"
    );
    let merges = git(&rig.folder, &["log", "--merges", "--format=%s", &range]);
    let merges: Vec<&str> = merges.lines().collect();
    assert_eq!(merges.len(), 2, "{merges:?}");
    for (subject, id) in merges.iter().rev().zip(&ids) {
        let short = crate::state::short_task_id(id);
        assert!(
            subject.starts_with(&format!("Team task #{short}: make ")),
            "{subject}"
        );
        assert!(
            subject.chars().count() <= 72 && !subject.contains('/'),
            "{subject}"
        );
    }
}
