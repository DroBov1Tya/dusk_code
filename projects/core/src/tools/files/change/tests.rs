//! `edit_file` and `write_file` on real files: what they change, what they refuse, what
//! they keep of the file, and what they leave in the ledger and ask the user.

use std::{fs, path::PathBuf, sync::Arc};

use dusk_protocol::project::EditKind;
use serde_json::{Value, json};

use super::super::{EditFile, ReadFile, WriteFile};
use crate::{
    runtime::ThreadEvent,
    state::{ChangeQuery, State},
    testing::{temp_dir, temp_state, tool_context},
    tools::{Approvals, Decision, Progress, Request, Tool, ToolContext, ToolScope},
};

/// A project folder with a folder beside it that no scope covers.
fn scope(name: &str) -> (ToolScope, PathBuf) {
    let root = temp_dir(name);
    let (cwd, workspace) = (root.join("cwd"), root.join("workspace"));
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(&workspace).unwrap();
    fs::create_dir_all(root.join("outside")).unwrap();
    let scope = ToolScope::new(&cwd, &workspace).unwrap();
    (scope, root.canonicalize().unwrap().join("outside"))
}

/// A context of a thread of its own, so what one test read is unknown to the others.
fn context(scope: &ToolScope, thread: &str) -> ToolContext {
    ToolContext {
        thread_id: thread.to_owned(),
        ..tool_context(scope)
    }
}

async fn read(context: &ToolContext, path: &str) {
    let read = ReadFile.call(json!({ "path": path }), context.clone());
    read.await.unwrap();
}

async fn edit(context: &ToolContext, arguments: Value) -> Result<String, String> {
    let edit = EditFile.call(arguments, context.clone());
    edit.await.map_err(|error| format!("{error:#}"))
}

async fn write(context: &ToolContext, path: &str, content: &str) -> Result<String, String> {
    let write = WriteFile.call(json!({ "path": path, "content": content }), context.clone());
    write.await.map_err(|error| format!("{error:#}"))
}

#[tokio::test]
async fn an_exact_unique_piece_is_replaced_and_the_rest_is_refused_plainly() {
    let (scope, _) = scope("edit_exact");
    let file = scope.cwd().join("a.rs");
    let text = "fn a() {\n    let x = 1;\n}\nfn b() {\n    let x = 1;\n}\n";
    fs::write(&file, text).unwrap();
    let context = context(&scope, "edit_exact");
    read(&context, "a.rs").await;

    let done = edit(
        &context,
        json!({ "path": "a.rs", "old": "fn a() {\n    let x = 1;", "new": "fn a() {\n    let x = 2;" }),
    )
    .await
    .unwrap();
    assert_eq!(done, "edited a.rs: lines 1-2 (+1 -1)");
    let after = fs::read_to_string(&file).unwrap();
    assert_eq!(after, text.replacen("x = 1", "x = 2", 1));

    // Absent: one space of indentation less is not the file's text.
    let absent = edit(
        &context,
        json!({ "path": "a.rs", "old": "   let x = 9;", "new": "y" }),
    );
    assert_eq!(absent.await.unwrap_err(), "old was not found in a.rs");
    // Not unique.
    let twice = edit(
        &context,
        json!({ "path": "a.rs", "old": "let x", "new": "let y" }),
    );
    assert_eq!(
        twice.await.unwrap_err(),
        "old was found 2 times in a.rs; add context to make it unique or set replace_all"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), after, "nothing written");
    // Every occurrence, when asked.
    let all = edit(
        &context,
        json!({ "path": "a.rs", "old": "let x", "new": "let y", "replace_all": true }),
    );
    assert_eq!(all.await.unwrap(), "edited a.rs: 2 replacements (+2 -2)");
    assert!(!fs::read_to_string(&file).unwrap().contains("let x"));
    let missing = edit(&context, json!({ "path": "no.rs", "old": "a", "new": "b" }));
    assert!(missing.await.unwrap_err().contains("no such file"));
}

#[tokio::test]
async fn a_file_is_read_before_it_is_changed_and_not_changed_behind_the_model() {
    let (scope, _) = scope("edit_seen");
    let file = scope.cwd().join("notes.md");
    fs::write(&file, "one\ntwo\n").unwrap();
    let context = context(&scope, "edit_seen");
    let change = json!({ "path": "notes.md", "old": "one", "new": "1" });

    assert_eq!(
        edit(&context, change.clone()).await.unwrap_err(),
        "read the file first"
    );
    let unread = write(&context, "notes.md", "all new\n").await;
    assert_eq!(unread.unwrap_err(), "read the file first");
    // Another thread's read is not this one's.
    read(&self::context(&scope, "edit_seen_other"), "notes.md").await;
    assert_eq!(
        edit(&context, change.clone()).await.unwrap_err(),
        "read the file first"
    );

    read(&context, "notes.md").await;
    fs::write(&file, "one\ntwo\nthree\n").unwrap();
    let stale = "the file changed since you read it; read it again";
    assert_eq!(edit(&context, change.clone()).await.unwrap_err(), stale);
    assert_eq!(write(&context, "notes.md", "x\n").await.unwrap_err(), stale);
    assert_eq!(fs::read_to_string(&file).unwrap(), "one\ntwo\nthree\n");

    // Read again, and its own edits need no read between them.
    read(&context, "notes.md").await;
    edit(&context, change).await.unwrap();
    edit(
        &context,
        json!({ "path": "notes.md", "old": "two", "new": "2" }),
    )
    .await
    .unwrap();
    assert_eq!(
        write(&context, "notes.md", "done").await.unwrap(),
        "wrote notes.md (+1 -3)"
    );
    // The file ended with a newline and still does.
    assert_eq!(fs::read_to_string(&file).unwrap(), "done\n");
}

#[tokio::test]
async fn line_endings_the_mark_the_last_line_and_the_mode_are_kept() {
    let (scope, _) = scope("edit_keep");
    let context = context(&scope, "edit_keep");
    let cwd = scope.cwd().to_owned();

    // CRLF with a byte-order mark and no newline at the end.
    let dos = cwd.join("dos.txt");
    fs::write(&dos, "\u{FEFF}first\r\nsecond\r\nlast").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dos, fs::Permissions::from_mode(0o750)).unwrap();
    }
    read(&context, "dos.txt").await;
    edit(
        &context,
        json!({ "path": "dos.txt", "old": "first\nsecond", "new": "first\nmiddle\nsecond" }),
    )
    .await
    .unwrap();
    assert_eq!(
        fs::read(&dos).unwrap(),
        "\u{FEFF}first\r\nmiddle\r\nsecond\r\nlast".as_bytes()
    );
    write(&context, "dos.txt", "a\nb").await.unwrap();
    assert_eq!(fs::read(&dos).unwrap(), "\u{FEFF}a\r\nb".as_bytes());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&dos).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o750);
    }

    // A file that is not text is left to a command.
    fs::write(cwd.join("blob"), [0u8, 159, 146, 150]).unwrap();
    let binary = ReadFile.call(json!({ "path": "blob" }), context.clone());
    assert!(binary.await.is_err());
    fs::write(cwd.join("nul.txt"), "a\0b").unwrap();
    read(&context, "nul.txt").await;
    let nul = edit(
        &context,
        json!({ "path": "nul.txt", "old": "a", "new": "c" }),
    );
    assert!(nul.await.unwrap_err().contains("not UTF-8 text"));
    assert_eq!(fs::read(cwd.join("nul.txt")).unwrap(), b"a\0b");

    // A new file is written as given, in folders made for it.
    let made = write(&context, "deep/er/new.txt", "x\ny").await.unwrap();
    assert_eq!(made, "created deep/er/new.txt: 2 lines");
    assert_eq!(
        fs::read_to_string(cwd.join("deep/er/new.txt")).unwrap(),
        "x\ny"
    );
}

/// With nobody to ask, nothing outside the folders is written: not through `..`, an
/// absolute path, or a link that leads out. The config folder is closed whoever asks.
#[tokio::test]
async fn nothing_is_written_outside_the_scope() {
    let (scope, outside) = scope("edit_escape");
    fs::create_dir_all(scope.cwd().join("config")).unwrap();
    let scope = scope.clone().protect(&scope.cwd().join("config"));
    let context = context(&scope, "edit_escape");
    let secret = outside.join("secret.txt");
    fs::write(&secret, "theirs\n").unwrap();
    let mut paths = vec![
        "../outside/secret.txt".to_owned(),
        secret.display().to_string(),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&secret, scope.cwd().join("link.txt")).unwrap();
        std::os::unix::fs::symlink(&outside, scope.cwd().join("dir")).unwrap();
        std::os::unix::fs::symlink(outside.join("gone"), scope.cwd().join("dangling")).unwrap();
        paths.extend(["link.txt", "dir/secret.txt", "dir/new.txt", "dangling"].map(String::from));
    }
    // The model may well have read the file: reading outside is asked for separately.
    super::known::note("edit_escape", &secret, b"theirs\n");
    for path in &paths {
        let edited = edit(
            &context,
            json!({ "path": path, "old": "theirs", "new": "mine" }),
        );
        assert!(edited.await.is_err(), "edit {path}");
        assert!(
            write(&context, path, "mine\n").await.is_err(),
            "write {path}"
        );
    }
    assert!(write(&context, "config/config.yml", "x").await.is_err());
    assert_eq!(fs::read_to_string(&secret).unwrap(), "theirs\n");
    assert_eq!(
        fs::read_dir(&outside).unwrap().count(),
        1,
        "nothing was made"
    );
    assert!(!scope.cwd().join("config/config.yml").exists());
}

async fn thread_in_turn(state: &State, thread: &str) -> String {
    state.create_thread(thread, "test").await.unwrap();
    let pending = state.add_pending(thread, "go").await.unwrap();
    state.admit_pending(thread, &pending).await.unwrap();
    state.start_turn(thread).await.unwrap().unwrap().turn_id
}

#[tokio::test]
async fn an_edit_leaves_its_row_in_the_ledger_under_its_call() {
    let state = Arc::new(temp_state("edit_ledger").await);
    let turn = thread_in_turn(&state, "edit_ledger").await;
    let (scope, _) = scope("edit_ledger");
    fs::write(scope.cwd().join("a.txt"), "one\ntwo\n").unwrap();
    let (events, _) = tokio::sync::mpsc::unbounded_channel();
    let context = ToolContext {
        state: Some(Arc::clone(&state)),
        progress: Some(Progress {
            call_id: "call-1".into(),
            events,
        }),
        ..context(&scope, "edit_ledger")
    };
    read(&context, "a.txt").await;
    edit(
        &context,
        json!({ "path": "a.txt", "old": "two", "new": "2" }),
    )
    .await
    .unwrap();
    write(&context, "b.txt", "new\n").await.unwrap();

    let project = scope.cwd().to_string_lossy().into_owned();
    let rows = state
        .changes(&ChangeQuery {
            project: &project,
            thread_id: Some("edit_ledger"),
            path: None,
            since: None,
            limit: 10,
        })
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    let (created, edited) = (&rows[0], &rows[1]);
    assert_eq!(
        (created.path.as_str(), created.kind),
        ("b.txt", EditKind::Created)
    );
    assert_eq!(
        (edited.path.as_str(), edited.kind),
        ("a.txt", EditKind::Modified)
    );
    assert_eq!(edited.call_id.as_deref(), Some("call-1"));
    assert_eq!(edited.turn_id.as_deref(), Some(turn.as_str()));
    assert_eq!((edited.size_before, edited.size_after), (Some(8), Some(6)));
    let diff = edited.diff.as_deref().unwrap();
    assert!(diff.contains("-two\n+2\n"), "{diff}");
}

/// Outside the folders the user is asked and shown the diff; a yes writes exactly that,
/// and a file that changed while the question was open is not written.
#[tokio::test]
async fn the_user_is_shown_the_diff_that_a_yes_applies() {
    let (scope, outside) = scope("edit_ask");
    let file = outside.join("theirs.txt");
    fs::write(&file, "one\ntwo\n").unwrap();
    let approvals = Arc::new(Approvals::default());
    let (events, mut asked) = tokio::sync::mpsc::unbounded_channel();
    let context = ToolContext {
        approvals: Some(Arc::clone(&approvals)),
        progress: Some(Progress {
            call_id: "c".into(),
            events,
        }),
        ..context(&scope, "edit_ask")
    };
    super::known::note("edit_ask", &file, b"one\ntwo\n");
    let change = json!({ "path": file.display().to_string(), "old": "two", "new": "2" });

    // Each round: the edit asks, `meanwhile` runs, then the user says yes.
    let mut round = async |meanwhile: Option<&str>| {
        let call = edit(&context, change.clone());
        let answer = async {
            let request = loop {
                match asked.recv().await.unwrap() {
                    ThreadEvent::Approval(request) => break request,
                    _ => continue,
                }
            };
            if let Some(text) = meanwhile {
                fs::write(&file, text).unwrap();
            }
            assert!(approvals.answer(request.id, Decision::Once));
            request
        };
        tokio::join!(call, answer)
    };

    let (refused, _) = round(Some("one\ntwo\nthree\n")).await;
    assert_eq!(
        refused.unwrap_err(),
        "the file changed since you read it; read it again"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "one\ntwo\nthree\n");

    super::known::note("edit_ask", &file, b"one\ntwo\nthree\n");
    let (done, request) = round(None).await;
    done.unwrap();
    assert_eq!(
        request.request,
        Request::Path {
            path: file.clone(),
            write: true
        }
    );
    let diff = request.diff.unwrap();
    assert!(diff.contains(" one\n-two\n+2\n three\n"), "{diff}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "one\n2\nthree\n");

    // A no writes nothing.
    let call = edit(
        &context,
        json!({ "path": file.display().to_string(), "old": "2", "new": "3" }),
    );
    let deny = async {
        let request = loop {
            match asked.recv().await.unwrap() {
                ThreadEvent::Approval(request) => break request,
                _ => continue,
            }
        };
        approvals.answer(request.id, Decision::Deny);
    };
    let (denied, ()) = tokio::join!(call, deny);
    assert!(denied.unwrap_err().contains("denied"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "one\n2\nthree\n");
}
