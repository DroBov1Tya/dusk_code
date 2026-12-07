use std::{fs, sync::Arc};

use serde_json::{Value, json};

use super::{
    ProjectGraph,
    text::{MAX_BYTES, MAX_LINES},
};
use crate::{
    state::State,
    testing::{temp_dir, tool_context},
    tools::{
        ToolScope,
        tool::{Tool, ToolContext},
    },
};

async fn run(scope: &ToolScope, arguments: Value) -> anyhow::Result<String> {
    ProjectGraph.call(arguments, tool_context(scope)).await
}

fn scope(name: &str) -> ToolScope {
    let root = temp_dir(name);
    let (cwd, workspace) = (root.join("cwd"), root.join("workspace"));
    fs::create_dir_all(cwd.join("src/tools")).unwrap();
    fs::create_dir_all(cwd.join("target")).unwrap();
    fs::create_dir_all(&workspace).unwrap();
    fs::write(cwd.join(".gitignore"), "target/\n").unwrap();
    fs::write(cwd.join("target/out.rlib"), "x").unwrap();
    fs::write(cwd.join("src/main.rs"), "fn main() {}").unwrap();
    fs::write(cwd.join("src/tools/read_file.rs"), "x").unwrap();
    fs::write(cwd.join("README.md"), "x").unwrap();
    ToolScope::new(&cwd, &workspace).unwrap()
}

#[tokio::test]
async fn maps_by_name_and_finds_by_part_or_glob() {
    let scope = scope("map_find");
    let map = run(&scope, json!({})).await.unwrap();
    assert_eq!(
        map,
        "./ (4 files)\n  src/\n    tools/\n      read_file.rs\n    main.rs\n  .gitignore\n  \
         README.md\n"
    );
    let found = run(&scope, json!({ "find": "READ" })).await.unwrap();
    assert_eq!(found, "README.md\nsrc/tools/read_file.rs\n");
    let found = run(&scope, json!({ "find": "*.rs", "path": "src/tools" }))
        .await
        .unwrap();
    assert_eq!(found, "src/tools/read_file.rs\n");
    let none = run(&scope, json!({ "find": "*.rlib" })).await.unwrap();
    assert!(none.starts_with("no path matches"), "{none}");
}

#[tokio::test]
async fn a_large_tree_folds_deep_folders_under_the_caps() {
    let scope = scope("map_fold");
    for crate_name in ["core", "tui"] {
        for module in 0..40 {
            let dir = scope.cwd().join(format!("projects/{crate_name}/m{module}"));
            fs::create_dir_all(&dir).unwrap();
            for file in 0..10 {
                fs::write(dir.join(format!("f{file}.rs")), "x").unwrap();
            }
        }
    }
    let map = run(&scope, json!({})).await.unwrap();
    assert!(map.lines().count() <= MAX_LINES + 2, "{map}");
    assert!(map.len() <= MAX_BYTES + 200, "{map}");
    assert!(map.contains("\n    core/\n      m0/ (10 files)\n"), "{map}");
    // A folded folder opens when asked for.
    let one = run(&scope, json!({ "path": "projects/core/m7" }))
        .await
        .unwrap();
    assert!(
        one.starts_with("projects/core/m7/ (10 files)\n  f0.rs\n"),
        "{one}"
    );
}

#[tokio::test]
async fn a_path_out_of_the_project_is_refused() {
    let scope = scope("map_out");
    assert!(
        run(&scope, json!({ "path": "../workspace" }))
            .await
            .is_err()
    );
    assert!(run(&scope, json!({ "path": "/etc" })).await.is_err());
    #[cfg(unix)]
    {
        let outside = temp_dir("map_out_target");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), "x").unwrap();
        std::os::unix::fs::symlink(&outside, scope.cwd().join("link")).unwrap();
        let error = run(&scope, json!({ "path": "link" })).await.unwrap_err();
        assert!(error.to_string().contains("inside the project"), "{error}");
        let map = run(&scope, json!({})).await.unwrap();
        assert!(!map.contains("secret"), "{map}");
    }
}

/// A saved project with a store, as a thread of it runs the tool.
async fn saved(name: &str, thread: &str) -> (ToolScope, ToolContext) {
    let scope = scope(name);
    let cwd = scope.cwd().canonicalize().unwrap();
    let scope = ToolScope::new(&cwd, scope.workspace()).unwrap();
    let state = State::in_memory().await.unwrap();
    state
        .create_project("p", "p", "", cwd.to_str().unwrap())
        .await
        .unwrap();
    let context = ToolContext {
        state: Some(Arc::new(state)),
        thread_id: thread.into(),
        ..tool_context(&scope)
    };
    (scope, context)
}

async fn call(context: &ToolContext, arguments: Value) -> anyhow::Result<String> {
    ProjectGraph.call(arguments, context.clone()).await
}

#[tokio::test]
async fn an_agent_records_a_file_and_the_map_and_about_show_it() {
    let (scope, context) = saved("graph_record", "").await;
    fs::write(
        scope.cwd().join("src/main.rs"),
        "fn main() {\n    run();\n}\n",
    )
    .unwrap();
    let map = call(&context, json!({})).await.unwrap();
    assert!(
        map.starts_with("./ (4 files, 4 lines)\n  src/ 3\n"),
        "{map}"
    );
    assert!(map.contains("    main.rs 3\n"), "{map}");

    let recorded = call(
        &context,
        json!({
            "action": "record",
            "path": "src/main.rs",
            "summary": "Starts the program.\nCalls run.",
            "nodes": [{"name": "main", "kind": "function", "line": 1, "end_line": 3,
                       "summary": "Starts it."}],
            "edges": [{"from": "main", "to": "run", "kind": "calls"}]
        }),
    )
    .await
    .unwrap();
    assert!(recorded.contains("summary, 1 nodes, 1 edges"), "{recorded}");
    let map = call(&context, json!({})).await.unwrap();
    assert!(
        map.contains("main.rs 3: Starts the program. Calls run.\n"),
        "{map}"
    );
    let about = call(&context, json!({"action": "about", "path": "src/main.rs"}))
        .await
        .unwrap();
    assert!(
        about.contains("  calls out (1):\n    function main 1-3: Starts it.\n"),
        "{about}"
    );
    assert!(
        about.contains("      calls run (not in the graph)\n"),
        "{about}"
    );
    let found = call(&context, json!({"action": "find", "find": "MAIN"}))
        .await
        .unwrap();
    assert!(found.contains("function main (src/main.rs:1-3)"), "{found}");

    // The file changes: the map marks the summary until it is recorded again.
    fs::write(scope.cwd().join("src/main.rs"), "fn main() {}\n").unwrap();
    let path = scope.cwd().join("src/main.rs");
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(later)
        .unwrap();
    crate::project::graph::refresh_within(
        context.state.as_deref().unwrap(),
        scope.cwd(),
        &[],
        std::time::Duration::ZERO,
        std::time::Duration::from_secs(30),
    )
    .await
    .unwrap();
    let map = call(&context, json!({})).await.unwrap();
    assert!(
        map.contains("main.rs 1: Starts the program. Calls run. (stale)"),
        "{map}"
    );

    let fixed = call(
        &context,
        json!({"action": "fix", "path": "src/main.rs", "summary": "Does nothing yet."}),
    )
    .await
    .unwrap();
    assert!(fixed.starts_with("fixed the summary"), "{fixed}");
    let about = call(&context, json!({"action": "about", "path": "src/main.rs"}))
        .await
        .unwrap();
    assert!(
        about.contains("summary (by the user): Does nothing yet.\n"),
        "{about}"
    );
}

#[tokio::test]
async fn record_refuses_paths_out_of_the_project_and_files_of_secrets() {
    let (scope, context) = saved("graph_paths", "").await;
    fs::write(
        scope.cwd().join(".env"),
        "KEY=sk-123456789012345678901234\n",
    )
    .unwrap();
    let mut bad = vec![
        json!("../workspace/x"),
        json!("/etc/hosts"),
        json!("src/../../x"),
        json!(".env"),
        json!("src"),
        json!("none.rs"),
        // Ignored: the next refresh would drop its facts.
        json!("target/out.rlib"),
    ];
    #[cfg(unix)]
    {
        let outside = temp_dir("graph_paths_outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.rs"), "x").unwrap();
        std::os::unix::fs::symlink(outside.join("secret.rs"), scope.cwd().join("link.rs")).unwrap();
        bad.push(json!("link.rs"));
    }
    for path in bad {
        for action in ["record", "fix"] {
            let result = call(
                &context,
                json!({"action": action, "path": path, "summary": "x"}),
            )
            .await;
            assert!(result.is_err(), "{action} {path}");
        }
    }
    // Untrusted shapes: an unknown field, too many nodes, a summary too long, nothing.
    for arguments in [
        json!({"action": "record", "path": "README.md", "summary": "x", "sql": "drop"}),
        json!({"action": "record", "path": "README.md",
               "nodes": (0..65).map(|n| json!({"name": format!("n{n}"), "kind": "other"}))
                   .collect::<Vec<_>>()}),
        json!({"action": "record", "path": "README.md", "summary": "s".repeat(401)}),
        json!({"action": "record", "path": "README.md"}),
    ] {
        assert!(
            call(&context, arguments.clone()).await.is_err(),
            "{arguments}"
        );
    }
    // A secret in a summary is not stored.
    call(
        &context,
        json!({"action": "record", "path": "README.md",
               "summary": "Uses token sk-abcdefghijklmnopqrstuvwxyz0123456789"}),
    )
    .await
    .unwrap();
    let about = call(&context, json!({"action": "about", "path": "README.md"}))
        .await
        .unwrap();
    assert!(!about.contains("sk-abcdefghijklmnopqrstuvwxyz"), "{about}");
}

#[tokio::test]
async fn a_member_records_only_the_files_of_its_task() {
    let (_scope, context) = saved("graph_member", "m1").await;
    let state = context.state.as_deref().unwrap();
    state.create_thread("lead", "test").await.unwrap();
    state
        .create_member_thread("m1", "lead", "general", "m1")
        .await
        .unwrap();
    let record = |path: &str| json!({"action": "record", "path": path, "summary": "x"});
    // No task held: nothing may be written.
    assert!(call(&context, record("src/main.rs")).await.is_err());
    let task = crate::state::NewTask {
        description: "t".into(),
        files: crate::state::TaskFiles::new(["src/"]).unwrap(),
        ..Default::default()
    };
    let added = state.add_plan_tasks("lead", &[task]).await.unwrap();
    let claim = crate::state::Claim {
        owner: "m1",
        at_once: 4,
        model: None,
        isolated: false,
        now: 1,
    };
    state
        .claim_task("lead", &added[0].task_id, claim)
        .await
        .unwrap();
    call(&context, record("src/main.rs")).await.unwrap();
    let error = call(&context, record("README.md")).await.unwrap_err();
    assert!(error.to_string().contains("task's files"), "{error}");
    // Reads are not cut.
    call(&context, json!({"action": "about", "path": "README.md"}))
        .await
        .unwrap();
}

#[tokio::test]
async fn answers_stay_under_the_caps() {
    let (scope, context) = saved("graph_caps", "").await;
    let nodes: Vec<Value> = (0..64)
        .map(|n| {
            json!({"name": format!("handler_{n}_{}", "x".repeat(100)), "kind": "function",
                        "summary": "y".repeat(200)})
        })
        .collect();
    for file in 0..4 {
        let path = format!("src/f{file}.rs");
        fs::write(scope.cwd().join(&path), "x\n").unwrap();
        call(
            &context,
            json!({"action": "record", "path": path, "summary": "x", "nodes": nodes}),
        )
        .await
        .unwrap();
    }
    let found = call(&context, json!({"action": "find", "find": "handler"}))
        .await
        .unwrap();
    assert!(found.len() <= MAX_BYTES + 200, "{}", found.len());
    assert!(found.lines().count() <= MAX_LINES + 2);
    let about = call(
        &context,
        json!({"action": "about", "node": "handler_1_".to_owned() + &"x".repeat(100)}),
    )
    .await
    .unwrap();
    assert!(about.contains("more nodes named") || about.lines().count() <= MAX_LINES + 2);
    assert!(about.len() <= MAX_BYTES + 200);
}

#[tokio::test]
async fn only_record_and_fix_write() {
    for (action, reads) in [
        (None, true),
        (Some("map"), true),
        (Some("about"), true),
        (Some("find"), true),
        (Some("impact"), true),
        (Some("record"), false),
        (Some("fix"), false),
    ] {
        let arguments = match action {
            Some(action) => json!({"action": action}),
            None => json!({}),
        };
        assert_eq!(ProjectGraph.read_only(&arguments), reads, "{arguments}");
        assert_eq!(ProjectGraph.repeatable(&arguments), reads, "{arguments}");
    }
}

#[tokio::test]
async fn outside_a_saved_project_only_the_map_answers() {
    let scope = scope("graph_unsaved");
    let context = tool_context(&scope);
    assert!(run(&scope, json!({})).await.is_ok());
    let error = ProjectGraph
        .call(json!({"action": "find", "find": "x"}), context)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("not a saved project"), "{error}");
}

/// What a weak model sends: kinds by other words, a kind that is none, tags that are
/// none, lines that cannot be, a field the tool does not know. The record is taken, a
/// kind is never free text, and the answer says what was changed.
#[tokio::test]
async fn a_loose_record_is_taken_and_its_kinds_stay_a_closed_set() {
    let (_scope, context) = saved("graph_loose", "").await;
    let recorded = call(
        &context,
        json!({
            "action": "record",
            "path": "src/main.rs",
            "summary": "Starts the program.",
            "nodes": [
                {"name": "Config", "kind": "struct", "description": "Settings read at start.",
                 "tags": ["Configuration", "shiny"], "line": 0, "end_line": 3, "visibility": "pub"},
                {"name": "main", "tags": ["entry point"], "summary": "Starts it."},
                {"name": "odd", "kind": "virus", "line": 9, "end_line": 2, "desc": "Odd."}
            ],
            "edges": [
                {"from": "main", "to": "Config", "kind": "use"},
                {"from": "main", "to": "tools/read_file.rs"},
                {"from": "main", "to": "nowhere", "kind": "teleports"}
            ]
        }),
    )
    .await
    .unwrap();
    assert!(recorded.contains("summary, 3 nodes, 3 edges"), "{recorded}");
    assert!(recorded.contains("no tag `shiny`, left out"), "{recorded}");
    assert!(
        recorded.contains("no node kind `virus`, kept as other"),
        "{recorded}"
    );
    assert!(
        recorded.contains("no edge kind `teleports`, kept as uses"),
        "{recorded}"
    );
    assert!(
        recorded.contains("edges to names not in the graph yet: `nowhere`"),
        "{recorded}"
    );
    let about = call(&context, json!({"action": "about", "path": "src/main.rs"}))
        .await
        .unwrap();
    assert!(
        about.contains(
            "  leaf (2):\n    other odd 9: Odd.\n    type Config [config]: Settings read at start.\n"
        ),
        "{about}"
    );
    assert!(
        about.contains("    function main [entry]: Starts it.\n"),
        "{about}"
    );
    assert!(about.contains("      uses Config\n"), "{about}");
    // A path written by its end is stored whole, so the file it leads to finds it.
    assert!(
        about.contains("      calls src/tools/read_file.rs\n"),
        "{about}"
    );
    let used = call(
        &context,
        json!({"action": "about", "path": "src/tools/read_file.rs"}),
    )
    .await
    .unwrap();
    assert!(
        used.contains("  used by (1):\n    src/main.rs#main calls\n"),
        "{used}"
    );
}

#[tokio::test]
async fn uses_lists_callers_of_callers_and_status_what_is_left() {
    let (_scope, context) = saved("graph_uses", "").await;
    for (path, node, to) in [
        ("src/tools/read_file.rs", "read", None),
        ("src/main.rs", "main", Some("src/tools/read_file.rs#read")),
        ("README.md", "intro", Some("src/main.rs#main")),
    ] {
        let edges = match to {
            Some(to) => json!([{"from": node, "to": to}]),
            None => json!([]),
        };
        call(
            &context,
            json!({"action": "record", "path": path, "summary": "x",
                   "nodes": [{"name": node, "summary": "Does it."}], "edges": edges}),
        )
        .await
        .unwrap();
    }
    let uses = call(&context, json!({"action": "uses", "node": "read"}))
        .await
        .unwrap();
    assert_eq!(
        uses,
        "uses of src/tools/read_file.rs#read (callers, depth 3):\n  src/main.rs#main calls\n    \
         README.md#intro calls\n"
    );
    let shallow = call(
        &context,
        json!({"action": "uses", "node": "src/tools/read_file.rs#read", "depth": 1}),
    )
    .await
    .unwrap();
    assert!(
        shallow.ends_with("[more callers exist; ask with a larger `depth`]\n"),
        "{shallow}"
    );
    let none = call(&context, json!({"action": "uses", "node": "intro"}))
        .await
        .unwrap();
    assert!(
        none.starts_with("nothing recorded uses README.md#intro"),
        "{none}"
    );
    assert!(
        call(&context, json!({"action": "uses", "node": "ghost"}))
            .await
            .is_err()
    );
    let route = call(
        &context,
        json!({"action": "route", "node": "intro", "to": "read"}),
    )
    .await
    .unwrap();
    assert_eq!(
        route,
        "route (2 edges):\n  README.md#intro\n  calls src/main.rs#main\n  calls \
         src/tools/read_file.rs#read\n"
    );
    let status = call(&context, json!({"action": "status"})).await.unwrap();
    assert!(
        status.starts_with("graph: no commit recorded, 3 of 4 files described, 0 stale\n"),
        "{status}"
    );
    assert!(
        status.contains("not described (1):\n  .gitignore\n"),
        "{status}"
    );
    // Reading stays read-only for the runtime; writing does not.
    assert!(ProjectGraph.read_only(&json!({"action": "uses", "node": "read"})));
    assert!(!ProjectGraph.read_only(&json!({"action": "record"})));
}

#[tokio::test]
async fn the_first_record_in_an_unsaved_folder_saves_it_as_a_project() {
    let scope = scope("graph_unsaved");
    let cwd = scope.cwd().canonicalize().unwrap();
    let scope = ToolScope::new(&cwd, scope.workspace()).unwrap();
    let state = Arc::new(State::in_memory().await.unwrap());
    let context = ToolContext {
        state: Some(Arc::clone(&state)),
        ..tool_context(&scope)
    };
    // Reading does not save anything.
    assert!(
        call(&context, json!({"action": "about", "path": "README.md"}))
            .await
            .is_err()
    );
    assert!(state.list_projects().await.unwrap().is_empty());
    let recorded = call(
        &context,
        json!({"action": "record", "path": "README.md", "summary": "Says what this is."}),
    )
    .await
    .unwrap();
    assert!(recorded.starts_with("recorded `README.md`"), "{recorded}");
    assert!(
        recorded.ends_with("this folder was not a saved project, so it was saved as project `cwd`"),
        "{recorded}"
    );
    let projects = state.list_projects().await.unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].dir, cwd);
    // The second record finds the project and says nothing of saving.
    let again = call(
        &context,
        json!({"action": "record", "path": "src/main.rs", "summary": "Starts it."}),
    )
    .await
    .unwrap();
    assert!(!again.contains("saved as project"), "{again}");
    assert_eq!(state.list_projects().await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_scratch_folder_is_not_saved_as_a_project() {
    let scope = scope("graph_scratch");
    let cwd = scope.cwd().canonicalize().unwrap();
    // The thread works in its own workspace: no project to make of it.
    let scope = ToolScope::new(&cwd, &cwd).unwrap();
    let state = Arc::new(State::in_memory().await.unwrap());
    let context = ToolContext {
        state: Some(Arc::clone(&state)),
        ..tool_context(&scope)
    };
    let refused = call(
        &context,
        json!({"action": "record", "path": "README.md", "summary": "x"}),
    )
    .await
    .unwrap_err();
    assert!(refused.to_string().contains("not one to save"), "{refused}");
    assert!(state.list_projects().await.unwrap().is_empty());
}

/// Runs git in `dir` with an identity of its own, so the test needs none of the user's.
fn git(dir: &std::path::Path, args: &[&str]) {
    let done = std::process::Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

#[tokio::test]
async fn a_record_is_stamped_with_the_commit_and_goes_stale_when_the_file_changes() {
    let (scope, context) = saved("graph_commit", "").await;
    let dir = scope.cwd();
    git(dir, &["init", "-q"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", "first"]);
    let head = std::process::Command::new("git")
        .current_dir(dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    let head = String::from_utf8(head.stdout).unwrap();
    let short = &head[..8];

    let clean = call(
        &context,
        json!({"action": "record", "path": "src/main.rs", "summary": "Starts it."}),
    )
    .await
    .unwrap();
    assert!(
        clean.starts_with(&format!("recorded `src/main.rs` at {short}: ")),
        "{clean}"
    );
    // A file with changes that are not committed is marked with `+`.
    fs::write(dir.join("README.md"), "changed\n").unwrap();
    let dirty = call(
        &context,
        json!({"action": "record", "path": "README.md", "summary": "Says what this is."}),
    )
    .await
    .unwrap();
    assert!(
        dirty.starts_with(&format!("recorded `README.md` at {short}+: ")),
        "{dirty}"
    );
    let status = call(&context, json!({"action": "status"})).await.unwrap();
    assert!(
        status.starts_with(&format!("graph: built from {short}+ (")),
        "{status}"
    );
    assert!(
        status.contains("), 2 of 4 files described, 0 stale\n"),
        "{status}"
    );
    let about = call(&context, json!({"action": "about", "path": "src/main.rs"}))
        .await
        .unwrap();
    assert!(
        about.contains(&format!("; recorded at {short}\n")),
        "{about}"
    );

    // The file changes after its record: the graph counts it stale and lists it.
    let path = dir.join("src/main.rs");
    fs::write(&path, "fn main() { run() }\n").unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(later)
        .unwrap();
    crate::project::graph::refresh_within(
        context.state.as_deref().unwrap(),
        dir,
        &[],
        std::time::Duration::ZERO,
        std::time::Duration::from_secs(30),
    )
    .await
    .unwrap();
    let status = call(&context, json!({"action": "status"})).await.unwrap();
    assert!(
        status.contains("2 of 4 files described, 1 stale\n"),
        "{status}"
    );
    assert!(status.contains("stale (1):\n  src/main.rs\n"), "{status}");
    // Recorded again, it is fresh, and still tied to the commit it was read at.
    call(
        &context,
        json!({"action": "record", "path": "src/main.rs", "summary": "Starts it and runs."}),
    )
    .await
    .unwrap();
    let status = call(&context, json!({"action": "status"})).await.unwrap();
    assert!(status.contains("0 stale\n"), "{status}");
}

/// Every node says what it does, as every file does: a record that leaves one bare, or
/// a file with no summary, is refused whole with what to send again, and `status` lists
/// the nodes an older record left bare.
#[tokio::test]
async fn a_record_needs_a_summary_for_the_file_and_for_every_node() {
    let (_scope, context) = saved("graph_bare", "").await;
    let bare = call(
        &context,
        json!({"action": "record", "path": "src/main.rs", "summary": "Starts the program.",
               "nodes": [{"name": "main", "summary": "Starts it."}, {"name": "run"},
                         {"name": "stop", "summary": "  "}]}),
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(bare.contains("nothing was recorded"), "{bare}");
    assert!(bare.contains("these have none: `run`, `stop`"), "{bare}");
    let fileless = call(
        &context,
        json!({"action": "record", "path": "src/main.rs",
               "nodes": [{"name": "main", "summary": "Starts it."}]}),
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(fileless.contains("has no summary yet"), "{fileless}");
    let about = call(&context, json!({"action": "about", "path": "src/main.rs"}))
        .await
        .unwrap();
    assert!(!about.contains("function main"), "{about}");
    call(
        &context,
        json!({"action": "record", "path": "src/main.rs", "summary": "Starts the program.",
               "nodes": [{"name": "main", "summary": "Starts it."}]}),
    )
    .await
    .unwrap();
    // The file has its summary now: nodes alone are taken.
    call(
        &context,
        json!({"action": "record", "path": "src/main.rs",
               "nodes": [{"name": "run", "summary": "Runs it."}]}),
    )
    .await
    .unwrap();
    let status = call(&context, json!({"action": "status"})).await.unwrap();
    assert!(!status.contains("nodes without a summary"), "{status}");
    // A node from before the rule: the store still holds it, and `status` names its file.
    let state = context.state.as_deref().unwrap();
    sqlx::query("UPDATE graph_nodes SET summary = '' WHERE name = 'run'")
        .execute(&state.pool)
        .await
        .unwrap();
    let status = call(&context, json!({"action": "status"})).await.unwrap();
    assert!(
        status.contains("nodes without a summary (1 in 1 files;"),
        "{status}"
    );
    assert!(status.contains("  src/main.rs (1)\n"), "{status}");
}
