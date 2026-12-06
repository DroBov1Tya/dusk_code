//! `record` and `fix`: an agent's facts about one file, and the user's corrections. The
//! input is the model's and untrusted: the file must be a regular file inside the
//! project that the core hashed (no secrets, not too large), a team member writes only
//! about the files of its task, every text is made plain and cleared of secrets, and
//! the store checks kinds, sizes and counts again. The file is measured now, so each
//! fact is tied to the version the agent read.

use std::{path::Path, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use dusk_protocol::project::graph::TAGS;

use super::{Arguments, EdgeArgument, Graph, READ_BUDGET, map::inside_worktree};
use crate::{
    project::{
        episodes::forwarded,
        graph::{MAX_READ_BYTES, measure, refresh_within, stamp},
        ledger::may_keep_text,
    },
    runtime::team::is_member,
    state::{
        graph::{Author, EdgeKind, FixTarget, NewEdge, NewNode, NodeKind, Record},
        overlaps,
    },
    tools::{console::skipped_folders, tool::ToolContext},
};

/// Nodes and edges one `record` takes.
const MAX_NODES: usize = 64;
const MAX_EDGES: usize = 128;
/// Longest summary taken: a file's; the store checks a node's own cap.
const MAX_SUMMARY: usize = 400;
/// A node's line is cut to this, as the store takes no more.
const MAX_NODE_SUMMARY: usize = 200;

/// Edge targets that lead nowhere, named in a record's answer.
const LOOSE_ENDS: usize = 6;

/// Saves the thread's folder as a project, so its graph has a place: what the first
/// `record` does in a folder that is none. Says the project's name. A scratch folder
/// (the thread's workspace, the home folder, a root) is refused: it is no project.
pub(super) async fn save_folder(context: &ToolContext) -> Result<String> {
    let state = context
        .state
        .as_deref()
        .context("no store runs the tools, so nothing can be recorded")?;
    let dir = context.scope.cwd();
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    ensure!(
        dir.parent().is_some()
            && home.as_deref() != Some(dir)
            && !dir.starts_with(context.scope.workspace())
            && context.scope.project_dir() == dir,
        "this folder is not a saved project and is not one to save (a scratch or home \
         folder); open the project's folder as a project first"
    );
    let name = dir
        .file_name()
        .and_then(|name| name.to_str())
        .context("the folder has no name to save it under")?;
    let name: String = name
        .chars()
        .take(dusk_protocol::project::MAX_NAME_CHARS)
        .collect();
    let project = crate::project::save(state, None, &name, "", dir).await?;
    Ok(project.name)
}

pub(super) async fn record(
    context: &ToolContext,
    graph: &Graph<'_>,
    arguments: Arguments,
    saved: Option<String>,
) -> Result<String> {
    let path = file_of(context, arguments.path.as_deref()).await?;
    may_write(context, graph, &path).await?;
    let nodes = arguments.nodes.unwrap_or_default();
    let edges = arguments.edges.unwrap_or_default();
    ensure!(
        arguments.summary.is_some() || !nodes.is_empty() || !edges.is_empty(),
        "give `summary`, `nodes` or `edges` to record"
    );
    ensure!(nodes.len() <= MAX_NODES, "at most {MAX_NODES} nodes a call");
    ensure!(edges.len() <= MAX_EDGES, "at most {MAX_EDGES} edges a call");
    // The project's variables are its secrets, wherever the thread works.
    let dir = context.scope.project_dir();
    let mut record = Record {
        summary: match arguments.summary.as_deref() {
            Some(summary) => Some(cleaned(graph, dir, summary).await?),
            None => None,
        },
        ..Record::default()
    };
    // What was taken with a change, said once so the model can do better next time.
    let mut notes: Vec<String> = Vec::new();
    for node in nodes {
        let mut tags = Vec::new();
        for tag in node.tags.unwrap_or_default() {
            match known_tag(&tag) {
                Some(tag) => tags.push(tag.to_owned()),
                None => note(&mut notes, format!("no tag `{}`, left out", plain(&tag))),
            }
        }
        record.nodes.push(NewNode {
            name: node.name.trim().to_owned(),
            kind: node_kind(node.kind.as_deref(), &mut notes),
            tags,
            // A line that cannot be is left out, not a reason to lose the node.
            line: node.line.filter(|line| *line > 0),
            end_line: match (node.line, node.end_line) {
                (Some(line), Some(end)) if line > 0 && end >= line => Some(end),
                _ => None,
            },
            summary: match node.summary.as_deref() {
                Some(summary) => cleaned(graph, dir, &clipped(summary, MAX_NODE_SUMMARY))
                    .await?
                    .chars()
                    .take(MAX_NODE_SUMMARY)
                    .collect(),
                None => String::new(),
            },
        });
    }
    // Every node says what it does, as every file does: a name alone tells the next
    // reader nothing it could not grep.
    let bare: Vec<String> = record
        .nodes
        .iter()
        .filter(|node| node.summary.trim().is_empty())
        .map(|node| format!("`{}`", plain(&node.name)))
        .collect();
    if !bare.is_empty() {
        let more = match bare.len() > 12 {
            true => format!(" and {} more", bare.len() - 12),
            false => String::new(),
        };
        bail!(
            "nothing was recorded: every node needs a one-line `summary` of what it does, \
             and these have none: {}{more}. Send the record again with a `summary` for each",
            bare[..bare.len().min(12)].join(", ")
        );
    }
    if record
        .summary
        .as_deref()
        .is_none_or(|text| text.trim().is_empty())
    {
        let stored = graph.state.graph_file(&graph.project, &path).await?;
        ensure!(
            stored.is_some_and(|file| !file.summary.trim().is_empty()),
            "nothing was recorded: `{path}` has no summary yet; send the record again with \
             `summary`, what the file is for in one or two sentences"
        );
    }
    record.edges = edges
        .into_iter()
        .map(|edge| new_edge(edge, &mut notes))
        .collect();
    let hash = measured(context, graph, &path).await?;
    for edge in &mut record.edges {
        edge.to = graph
            .state
            .graph_stored_target(&graph.project, &edge.to)
            .await?;
    }
    record.commit = stamp(context.scope.cwd(), &path).await;
    let done = graph
        .state
        .graph_record(
            &graph.project,
            &path,
            &hash,
            &record,
            author(context, false),
        )
        .await?;
    touch(graph, &path).await?;
    let mut parts = Vec::new();
    if record.summary.is_some() {
        parts.push("summary".to_owned());
    }
    if done.nodes > 0 {
        parts.push(format!("{} nodes", done.nodes));
    }
    if done.edges > 0 {
        parts.push(format!("{} edges", done.edges));
    }
    let at = match &record.commit {
        Some(commit) => format!(
            " at {}{}",
            commit.sha.get(..8).unwrap_or(&commit.sha),
            if commit.dirty { "+" } else { "" }
        ),
        None => String::new(),
    };
    let mut answer = format!("recorded `{path}`{at}: {}", parts.join(", "));
    if done.replaced > 0 {
        answer.push_str(&format!("; replaced {} stale", done.replaced));
    }
    if done.kept > 0 {
        answer.push_str(&format!(
            "; kept {} the user corrected (use `fix` if the user asks)",
            done.kept
        ));
    }
    if !record.edges.is_empty() {
        let loose = graph
            .state
            .graph_loose_ends(&graph.project, &path, LOOSE_ENDS + 1)
            .await?;
        if !loose.is_empty() {
            let more = if loose.len() > LOOSE_ENDS {
                ", ..."
            } else {
                ""
            };
            let names: Vec<String> = loose
                .iter()
                .take(LOOSE_ENDS)
                .map(|name| format!("`{name}`"))
                .collect();
            answer.push_str(&format!(
                "; edges to names not in the graph yet: {}{more} (they join once their \
                 file is recorded; name another file's node `path#name`)",
                names.join(", ")
            ));
        }
    }
    for note in notes {
        answer.push_str("; ");
        answer.push_str(&note);
    }
    if let Some(name) = saved {
        answer.push_str(&format!(
            "; this folder was not a saved project, so it was saved as project `{name}`"
        ));
    }
    Ok(answer)
}

pub(super) async fn fix(
    context: &ToolContext,
    graph: &Graph<'_>,
    arguments: Arguments,
) -> Result<String> {
    let path = file_of(context, arguments.path.as_deref()).await?;
    may_write(context, graph, &path).await?;
    let delete = arguments.delete.unwrap_or(false);
    let target = match (arguments.node, arguments.edge) {
        (Some(_), Some(_)) => bail!("give `node` or `edge`, not both"),
        (Some(name), None) => FixTarget::Node {
            name: name.trim().to_owned(),
            kind: arguments.kind.as_deref().and_then(NodeKind::parse),
        },
        (None, Some(edge)) => {
            let edge = new_edge(edge, &mut Vec::new());
            FixTarget::Edge {
                from: edge.from,
                to: edge.to,
                kind: edge.kind,
            }
        }
        (None, None) => FixTarget::Summary,
    };
    let text = match (delete, arguments.summary.as_deref()) {
        (true, None) => None,
        (true, Some(_)) => bail!("give `summary` or `delete`, not both"),
        (false, Some(summary)) => Some(cleaned(graph, context.scope.project_dir(), summary).await?),
        (false, None) => bail!("give the right `summary`, or `delete`"),
    };
    let hash = measured(context, graph, &path).await?;
    let fixed = graph
        .state
        .graph_fix(
            &graph.project,
            &path,
            &hash,
            &target,
            text.as_deref(),
            author(context, true),
        )
        .await?;
    ensure!(fixed, "no such entry of `{path}`; see `about`");
    touch(graph, &path).await?;
    let what = match &target {
        FixTarget::Summary => "the summary".to_owned(),
        FixTarget::Node { name, .. } => format!("node `{name}`"),
        FixTarget::Edge { to, kind, .. } => format!("edge {} `{to}`", kind.as_str()),
    };
    let done = if text.is_some() { "fixed" } else { "deleted" };
    Ok(format!("{done} {what} of `{path}`, marked as the user's"))
}

/// `path` as a file of the project, relative with `/`, that the graph may hold facts
/// about.
async fn file_of(context: &ToolContext, path: Option<&str>) -> Result<String> {
    let path = path.context("give `path` of a file")?;
    let path = inside_worktree(&context.scope, path)
        .await?
        .context("give a file as `path`, not the project")?;
    ensure!(
        may_keep_text(&path),
        "the graph keeps no facts about files that hold secrets"
    );
    let meta = tokio::fs::symlink_metadata(context.scope.cwd().join(&path))
        .await
        .with_context(|| format!("no file `{path}` in the project"))?;
    ensure!(meta.is_file(), "`{path}` is not a file");
    ensure!(
        meta.len() <= MAX_READ_BYTES,
        "`{path}` is too large for the graph to keep facts about"
    );
    Ok(path)
}

/// On a branch, the file's facts are folded into the project's when it merges.
async fn touch(graph: &Graph<'_>, path: &str) -> Result<()> {
    match &graph.worktree {
        Some(worktree) => graph.state.graph_branch_touch(worktree, path).await,
        None => Ok(()),
    }
}

/// A team member writes only about the files of the task it holds.
async fn may_write(context: &ToolContext, graph: &Graph<'_>, path: &str) -> Result<()> {
    if context.thread_id.is_empty() {
        return Ok(());
    }
    let Some(thread) = graph.state.load_thread(&context.thread_id).await? else {
        return Ok(());
    };
    if !is_member(&thread) {
        return Ok(());
    }
    let files = graph
        .state
        .held_task_files(&context.thread_id)
        .await
        .context("read the task's files")?
        .context("a team member records facts only while it holds a task")?;
    ensure!(
        files.entries().iter().any(|entry| overlaps(entry, path)),
        "`{path}` is not among this task's files, so a member cannot write about it"
    );
    Ok(())
}

/// Measures the file as it is now and stores that; its hash, which the facts are
/// written against. A file the graph does not list (ignored, or so new that no refresh
/// saw it yet) is looked for once more: facts about a file the next refresh drops would
/// be lost without a word.
async fn measured(context: &ToolContext, graph: &Graph<'_>, path: &str) -> Result<String> {
    let state = graph.state;
    if state.graph_file(&graph.project, path).await?.is_none() {
        let skip = skipped_folders(&context.scope);
        refresh_within(
            state,
            context.scope.cwd(),
            &skip,
            Duration::ZERO,
            READ_BUDGET,
        )
        .await?;
        ensure!(
            state.graph_file(&graph.project, path).await?.is_some(),
            "`{path}` is not in the project graph: ignored files are left out"
        );
    }
    let root = context.scope.cwd().to_owned();
    let relative = path.to_owned();
    let file = tokio::task::spawn_blocking(move || measure(&root, &relative))
        .await
        .context("the reading of the file stopped")?
        .with_context(|| format!("cannot read `{path}`"))?;
    ensure!(
        !file.hash.is_empty(),
        "the graph keeps no facts about `{path}`"
    );
    let hash = file.hash.clone();
    graph
        .state
        .graph_update(&graph.project, &[file], &[])
        .await?;
    Ok(hash)
}

/// `text` on one line, cleared of the project's secrets and what looks like one, cut to
/// the cap.
async fn cleaned(graph: &Graph<'_>, dir: &Path, text: &str) -> Result<String> {
    ensure!(
        text.chars().count() <= MAX_SUMMARY,
        "a summary is at most {MAX_SUMMARY} characters"
    );
    let one_line = text.replace(['\n', '\r'], " ");
    let clean = forwarded(graph.state, dir, &one_line).await?;
    Ok(clean.chars().take(MAX_SUMMARY).collect())
}

fn author(context: &ToolContext, by_user: bool) -> Author<'_> {
    Author {
        thread: (!context.thread_id.is_empty()).then_some(context.thread_id.as_str()),
        by_user,
    }
}

fn new_edge(edge: EdgeArgument, notes: &mut Vec<String>) -> NewEdge {
    let kind = match edge.kind.as_deref() {
        None => EdgeKind::Calls,
        Some(text) => EdgeKind::parse(text).unwrap_or_else(|| {
            note(
                notes,
                format!("no edge kind `{}`, kept as uses", plain(text)),
            );
            EdgeKind::Uses
        }),
    };
    NewEdge {
        from: edge
            .from
            .map(|from| from.trim().to_owned())
            .filter(|from| !from.is_empty()),
        to: edge.to.trim().to_owned(),
        kind,
    }
}

fn node_kind(kind: Option<&str>, notes: &mut Vec<String>) -> NodeKind {
    match kind {
        None => NodeKind::Function,
        Some(text) => NodeKind::parse(text).unwrap_or_else(|| {
            note(
                notes,
                format!("no node kind `{}`, kept as other", plain(text)),
            );
            NodeKind::Other
        }),
    }
}

/// The tag of the closed set `text` means.
fn known_tag(text: &str) -> Option<&'static str> {
    let text = text.trim().to_lowercase();
    let text = match text.as_str() {
        "entrypoint" | "entry point" | "entry_point" | "main" => "entry",
        "serialization" | "serialise" | "serialisation" | "encode" => "serialize",
        "deserialization" | "deserialise" | "deserialisation" | "decode" | "parse" => "deserialize",
        "i/o" | "file" | "files" | "fs" => "io",
        "net" | "http" => "network",
        "db" | "database" | "persistence" => "storage",
        "gui" | "view" => "ui",
        "tests" => "test",
        "configuration" | "settings" => "config",
        other => other,
    };
    TAGS.into_iter().find(|tag| *tag == text)
}

/// At most `cap` characters of `text`.
fn clipped(text: &str, cap: usize) -> String {
    text.trim().chars().take(cap).collect()
}

/// A few notes at most, each once.
fn note(notes: &mut Vec<String>, text: String) {
    if notes.len() < 4 && !notes.contains(&text) {
        notes.push(text);
    }
}

/// A word of the model's quoted back: short, one line.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() && *c != '`')
        .take(24)
        .collect()
}
