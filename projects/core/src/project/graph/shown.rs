//! The graph as a client asks for it: the whole with every file's mark, one file with
//! its edges resolved, a tree of callers or callees, a search, and the user's
//! corrections. A client names a saved project and paths relative to it; a path is
//! taken only when the graph lists it, so nothing outside the project is read.

use std::time::Duration;

use anyhow::{Context, Result, ensure};
use dusk_protocol::project::{
    GraphEdges, GraphFile, GraphFix, GraphHit, GraphOverview, GraphProgress, GraphTree, Project,
    graph::{MAX_EDGES_PAGE, MAX_TREE_DEPTH},
};

use super::{measure, refresh_within};
use crate::state::{
    State,
    graph::{Author, EdgeKind, FixTarget, Target},
};

/// A read measures the project's files first unless that started this recently.
const FRESH_ENOUGH: Duration = Duration::from_secs(5);
/// How long a read may wait for files to be listed and read.
const READ_BUDGET: Duration = Duration::from_secs(3);
/// Rows of each kind a search gives.
const HITS: i64 = 40;
/// Longest text searched for, in characters.
const MAX_FIND_CHARS: usize = 256;

pub async fn overview(state: &State, project: &Project) -> Result<GraphOverview> {
    refresh_within(state, &project.dir, &[], FRESH_ENOUGH, READ_BUDGET).await?;
    state.graph_overview(&key(project)?).await
}

/// How much of the project is described, from what is stored: nothing is measured.
pub async fn counts(state: &State, project: &Project) -> Result<GraphProgress> {
    let overview = state.graph_overview(&key(project)?).await?;
    Ok(GraphProgress {
        files: u32::try_from(overview.files.len()).unwrap_or(u32::MAX),
        described: overview.described,
        stale: overview.stale,
    })
}

/// A page of the graph's edges, resolved, in the order of the files they start in.
pub async fn edges(
    state: &State,
    project: &Project,
    after: Option<&str>,
    limit: Option<u32>,
) -> Result<GraphEdges> {
    let limit = limit.unwrap_or(MAX_EDGES_PAGE).clamp(1, MAX_EDGES_PAGE);
    state
        .graph_edges_page(&key(project)?, after, limit as usize)
        .await
}

pub async fn file(state: &State, project: &Project, path: &str) -> Result<Option<GraphFile>> {
    state.graph_focus(&key(project)?, path).await
}

pub async fn tree(
    state: &State,
    project: &Project,
    path: &str,
    node: Option<&str>,
    callers: bool,
    depth: u8,
) -> Result<GraphTree> {
    let root = Target::of(path, node);
    state
        .graph_tree(&key(project)?, &root, callers, depth.min(MAX_TREE_DEPTH))
        .await
}

pub async fn find(state: &State, project: &Project, text: &str) -> Result<Vec<GraphHit>> {
    let text = text.trim();
    ensure!(
        text.chars().count() <= MAX_FIND_CHARS,
        "the text is longer than {MAX_FIND_CHARS} characters"
    );
    if text.is_empty() {
        return Ok(Vec::new());
    }
    state.graph_hits(&key(project)?, text, HITS).await
}

/// Writes the user's correction to the record of `path` and answers with the file as
/// it is now. The file is measured first: who corrects a fact says it is right for the
/// file as it is.
pub async fn fix(state: &State, project: &Project, path: &str, fix: GraphFix) -> Result<GraphFile> {
    let key = key(project)?;
    ensure!(
        state.graph_file(&key, path).await?.is_some(),
        "`{path}` is not in the project graph"
    );
    let root = project.dir.clone();
    let relative = path.to_owned();
    let measured = tokio::task::spawn_blocking(move || measure(&root, &relative))
        .await
        .context("the reading of the file stopped")?
        .with_context(|| format!("cannot read `{path}`"))?;
    let hash = measured.hash.clone();
    state.graph_update(&key, &[measured], &[]).await?;
    let (target, text) = match fix {
        GraphFix::Summary { text } => (FixTarget::Summary, Some(one_line(&text))),
        GraphFix::Node { name, text } => {
            (FixTarget::Node { name, kind: None }, Some(one_line(&text)))
        }
        GraphFix::RemoveEdge { from, to, kind } => (
            FixTarget::Edge {
                from,
                to,
                kind: EdgeKind::parse(&kind).context("no such kind of edge")?,
            },
            None,
        ),
    };
    let author = Author {
        thread: None,
        by_user: true,
    };
    let fixed = state
        .graph_fix(&key, path, &hash, &target, text.as_deref(), author)
        .await?;
    ensure!(fixed, "no such entry of `{path}`");
    state
        .graph_focus(&key, path)
        .await?
        .context("the file left the graph")
}

/// The key of the project's graph rows: its folder.
fn key(project: &Project) -> Result<String> {
    Ok(project
        .dir
        .to_str()
        .context("the project folder is not valid UTF-8")?
        .to_owned())
}

/// A text the user typed, on one line.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
