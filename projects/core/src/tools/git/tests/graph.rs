//! The project graph across a branch's life: a thread in its worktree reads its
//! project's graph, sees a file changed on the branch as stale there and nowhere else,
//! writes facts only about the worktree's files, and those facts reach the project on a
//! merge and go on an abandon.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use dusk_protocol::tools::Decision;
use serde_json::{Value, json};

use super::super::{follow, work};
use super::{answering, commit_in, repository};
use crate::{
    project::graph::refresh_within,
    state::{State, ThreadWorktree, graph::branch_key},
    tools::{ToolContext, files::ProjectGraph, tool::Tool},
};

const LONG: Duration = Duration::from_secs(30);

/// A saved project in a repository, a branch of it, and contexts for the thread at
/// home and in the worktree, whose approvals are all answered yes.
struct Setup {
    state: Arc<State>,
    repo: PathBuf,
    made: ThreadWorktree,
    home: ToolContext,
    there: ToolContext,
}

async fn setup(name: &str) -> Setup {
    let (state, home, repo) = repository(name).await;
    state
        .create_project("p", "p", "", repo.to_str().unwrap())
        .await
        .unwrap();
    let (home_context, _) = answering(&state, &home, Decision::Once);
    let made = work::start(&state, "chat", "chat", &home, Some("g"))
        .await
        .unwrap();
    let home = Arc::new(home);
    let there = follow::scope_for(&state, "chat", &home, &home).await;
    assert_eq!(there.cwd(), Path::new(&made.dir));
    let (there, _) = answering(&state, &there, Decision::Once);
    Setup {
        state,
        repo,
        made,
        home: home_context,
        there,
    }
}

async fn call(context: &ToolContext, arguments: Value) -> anyhow::Result<String> {
    ProjectGraph.call(arguments, context.clone()).await
}

/// Writes `text` to `file` with a change time a refresh cannot miss.
fn edit(dir: &Path, file: &str, text: &str) {
    let path = dir.join(file);
    std::fs::write(&path, text).unwrap();
    let later = SystemTime::now() + Duration::from_secs(5);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(later)
        .unwrap();
}

async fn refreshed(state: &State, dir: &Path) {
    refresh_within(state, dir, &[], Duration::ZERO, LONG)
        .await
        .unwrap()
        .expect("the folder has a graph");
}

fn summary(recorded: &str) -> Value {
    json!({"action": "record", "path": "a.txt", "summary": recorded})
}

#[tokio::test]
async fn a_worktree_reads_its_projects_graph_and_its_changes_stay_there() {
    let Setup {
        state,
        repo,
        made,
        home,
        there,
    } = setup("graph-branch-read").await;
    let project = repo.to_str().unwrap();
    call(&home, summary("Counts to two.")).await.unwrap();

    // The worktree reads the project's facts, by its own path or the project's.
    let map = call(&there, json!({})).await.unwrap();
    assert!(map.contains("a.txt 2: Counts to two.\n"), "{map}");
    let about = call(
        &there,
        json!({"action": "about", "path": repo.join("a.txt")}),
    )
    .await
    .unwrap();
    assert!(about.contains("Counts to two."), "{about}");
    assert!(!about.contains("stale"), "{about}");

    // Changed on the branch: stale in the worktree, fresh in the project.
    edit(Path::new(&made.dir), "a.txt", "one\ntwo\nthree\n");
    refreshed(&state, Path::new(&made.dir)).await;
    let map = call(&there, json!({})).await.unwrap();
    assert!(map.contains("a.txt 3: Counts to two. (stale)"), "{map}");
    refreshed(&state, &repo).await;
    let main = state.graph_file(project, "a.txt").await.unwrap().unwrap();
    assert_eq!((main.lines, main.stale), (2, false));

    // Written on the branch: there only, until it merges.
    call(&there, summary("Counts to three.")).await.unwrap();
    let about = call(&there, json!({"action": "about", "path": "a.txt"}))
        .await
        .unwrap();
    assert!(about.contains("Counts to three."), "{about}");
    let main = state.graph_file(project, "a.txt").await.unwrap().unwrap();
    assert_eq!(main.summary, "Counts to two.");
}

#[tokio::test]
async fn facts_written_on_a_branch_reach_the_project_when_it_merges() {
    let Setup {
        state,
        repo,
        made,
        home,
        there,
    } = setup("graph-branch-merge").await;
    let project = repo.to_str().unwrap();
    call(&home, summary("Counts to two.")).await.unwrap();
    let worktree = Path::new(&made.dir);
    commit_in(worktree, "b.txt", "new\n");
    call(&there, summary("Lists numbers.")).await.unwrap();
    call(
        &there,
        json!({"action": "record", "path": "b.txt", "summary": "New on the branch.",
               "nodes": [{"name": "b", "kind": "doc", "summary": "Says new."}]}),
    )
    .await
    .unwrap();
    let a = state.graph_file(project, "a.txt").await.unwrap().unwrap();
    assert_eq!(a.summary, "Counts to two.");
    assert!(state.graph_file(project, "b.txt").await.unwrap().is_none());

    let work::Done::Finished(text) = work::merge(&there, &state, &made).await.unwrap() else {
        panic!("the merge waits");
    };
    assert!(text.contains("Merged"), "{text}");
    assert!(!state.graph_branch(&made.dir).await.unwrap());
    assert!(
        state
            .graph_map(&branch_key(&made.dir), None)
            .await
            .unwrap()
            .is_empty(),
        "the branch's copy goes with it"
    );
    refreshed(&state, &repo).await;
    let a = state.graph_file(project, "a.txt").await.unwrap().unwrap();
    assert_eq!((a.summary.as_str(), a.stale), ("Lists numbers.", false));
    let b = state.graph_file(project, "b.txt").await.unwrap().unwrap();
    assert_eq!((b.summary.as_str(), b.stale), ("New on the branch.", false));
    let about = call(&home, json!({"action": "about", "path": "b.txt"}))
        .await
        .unwrap();
    assert!(about.contains("doc b"), "{about}");
}

#[tokio::test]
async fn an_abandoned_branch_takes_its_facts_along() {
    let Setup {
        state,
        repo,
        made,
        home,
        there,
    } = setup("graph-branch-abandon").await;
    let project = repo.to_str().unwrap();
    call(&home, summary("Counts to two.")).await.unwrap();
    call(&there, summary("Only a guess.")).await.unwrap();
    assert!(state.graph_branch(&made.dir).await.unwrap());

    let work::Done::Finished(_) = work::abandon(&there, &state, &made).await.unwrap() else {
        panic!("not abandoned");
    };
    assert!(!state.graph_branch(&made.dir).await.unwrap());
    assert!(
        state
            .graph_map(&branch_key(&made.dir), None)
            .await
            .unwrap()
            .is_empty()
    );
    let a = state.graph_file(project, "a.txt").await.unwrap().unwrap();
    assert_eq!(a.summary, "Counts to two.");
}

#[tokio::test]
async fn a_worktree_thread_writes_facts_only_inside_its_worktree() {
    let Setup {
        state,
        repo,
        made,
        home: _,
        there,
    } = setup("graph-branch-escape").await;
    let project = repo.to_str().unwrap();
    let outside = |path: PathBuf| json!({"action": "record", "path": path, "summary": "x"});

    // The project's own copy of a file is not the worktree's.
    let error = call(&there, outside(repo.join("a.txt"))).await.unwrap_err();
    assert!(
        error.to_string().contains("outside this worktree"),
        "{error}"
    );
    let climbs = json!({"action": "record", "path": "../repo/a.txt", "summary": "x"});
    assert!(call(&there, climbs).await.is_err());
    assert!(
        call(&there, outside(PathBuf::from("/etc/hosts")))
            .await
            .is_err()
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(repo.join("a.txt"), Path::new(&made.dir).join("link")).unwrap();
        let linked = json!({"action": "record", "path": "link", "summary": "x"});
        let error = call(&there, linked).await.unwrap_err();
        assert!(error.to_string().contains("inside the project"), "{error}");
    }
    let fix = json!({"action": "fix", "path": repo.join("a.txt"), "summary": "x"});
    assert!(call(&there, fix).await.is_err());

    // Nothing was written, there or in the project.
    for key in [project.to_owned(), branch_key(&made.dir)] {
        for file in state.graph_map(&key, None).await.unwrap() {
            assert!(file.summary.is_empty(), "{key}: {}", file.path);
        }
    }
}
