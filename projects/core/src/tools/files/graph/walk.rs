//! `uses`, `route` and `status`: the answers that follow edges, and what is left to
//! describe. `uses` is the question before a change: who calls this node, and who calls
//! them, to a depth, each once, so a cycle ends. `route` is the shortest recorded chain
//! from one node to another. `status` lists the files with no record or a stale one, for
//! an agent that describes the project step by step.

use std::fmt::Write;

use anyhow::{Context, Result, bail, ensure};
use chrono::DateTime;
use dusk_protocol::project::{GraphMark, graph::MAX_TREE_DEPTH};

use super::{Arguments, Graph, map::inside, text::Lines};
use crate::{state::graph::Target, tools::tool::ToolContext};

/// Levels of callers `uses` gives when none is asked for.
const DEPTH: u8 = 3;
/// Paths `status` lists of each kind.
const LISTED: usize = 60;

pub(super) async fn uses(
    context: &ToolContext,
    graph: &Graph<'_>,
    arguments: &Arguments,
) -> Result<String> {
    let target = target_of(context, graph, arguments).await?;
    let depth = arguments.depth.unwrap_or(DEPTH).clamp(1, MAX_TREE_DEPTH);
    let tree = graph
        .state
        .graph_tree(&graph.project, &target, true, depth)
        .await?;
    let mut out = Lines::default();
    if tree.rows.len() <= 1 {
        out.push(
            0,
            &format!(
                "nothing recorded uses {}; the graph knows only what agents recorded",
                target.label()
            ),
        );
        return Ok(out.finish());
    }
    out.push(
        0,
        &format!("uses of {} (callers, depth {depth}):", target.label()),
    );
    for row in tree.rows.iter().skip(1) {
        let who = Target {
            path: row.path.clone(),
            node: row.node.clone(),
        };
        let seen = if row.seen { " (seen above)" } else { "" };
        out.push(
            usize::from(row.depth),
            &format!("{} {}{seen}", who.label(), row.kind),
        );
    }
    if tree.more {
        out.push(0, "[more callers exist; ask with a larger `depth`]");
    }
    Ok(out.finish())
}

pub(super) async fn route(
    context: &ToolContext,
    graph: &Graph<'_>,
    arguments: &Arguments,
) -> Result<String> {
    let from = target_of(context, graph, arguments).await?;
    let to = arguments
        .to
        .as_deref()
        .map(str::trim)
        .filter(|to| !to.is_empty())
        .context("give `to`: a node name, `path#name` or a file")?;
    let to = named(context, graph, to, None).await?;
    let chain = graph
        .state
        .graph_route(&graph.project, &from, &to, MAX_TREE_DEPTH)
        .await?;
    let mut out = Lines::default();
    let Some(chain) = chain else {
        out.push(
            0,
            &format!(
                "no recorded chain of at most {MAX_TREE_DEPTH} edges from {} to {}",
                from.label(),
                to.label()
            ),
        );
        return Ok(out.finish());
    };
    out.push(
        0,
        &format!("route ({} edges):", chain.len().saturating_sub(1)),
    );
    for (step, kind) in &chain {
        match kind.is_empty() {
            true => out.push(1, &step.label()),
            false => out.push(1, &format!("{kind} {}", step.label())),
        }
    }
    Ok(out.finish())
}

pub(super) async fn status(
    context: &ToolContext,
    graph: &Graph<'_>,
    arguments: &Arguments,
) -> Result<String> {
    let folder = match arguments.path.as_deref() {
        Some(path) => inside(&context.scope, path).await?,
        None => None,
    };
    let overview = graph.state.graph_overview(&graph.project).await?;
    let mut text = String::new();
    let built = match &overview.commit {
        Some(commit) => format!(
            "built from {}{} ({})",
            commit.short(),
            if commit.dirty { "+" } else { "" },
            day(commit.time_ms)
        ),
        None => "no commit recorded".into(),
    };
    let _ = writeln!(
        text,
        "graph: {built}, {} of {} files described, {} stale",
        overview.described,
        overview.files.len(),
        overview.stale
    );
    let under = |path: &str| match &folder {
        Some(folder) => {
            path == folder
                || path
                    .strip_prefix(folder.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        }
        None => true,
    };
    for (mark, heading) in [
        (GraphMark::Stale, "stale"),
        (GraphMark::Missing, "not described"),
    ] {
        let paths: Vec<&str> = overview
            .files
            .iter()
            .filter(|file| file.mark == mark && under(&file.path))
            .map(|file| file.path.as_str())
            .collect();
        if paths.is_empty() {
            continue;
        }
        let _ = writeln!(text, "{heading} ({}):", paths.len());
        for path in paths.iter().take(LISTED) {
            let _ = writeln!(text, "  {path}");
        }
        if paths.len() > LISTED {
            let _ = writeln!(
                text,
                "  [{} more; give `path` of a folder]",
                paths.len() - LISTED
            );
        }
    }
    // Every node has a line saying what it does; one recorded without is work left.
    let bare: Vec<(&str, u32)> = overview
        .files
        .iter()
        .filter(|file| file.bare > 0 && under(&file.path))
        .map(|file| (file.path.as_str(), file.bare))
        .collect();
    if !bare.is_empty() {
        let nodes: u32 = bare.iter().map(|(_, count)| count).sum();
        let _ = writeln!(
            text,
            "nodes without a summary ({nodes} in {} files; record each file again with a \
             one-line `summary` for every node):",
            bare.len()
        );
        for (path, count) in bare.iter().take(LISTED) {
            let _ = writeln!(text, "  {path} ({count})");
        }
        if bare.len() > LISTED {
            let _ = writeln!(text, "  [{} more]", bare.len() - LISTED);
        }
    }
    if graph.pending > 0 {
        let _ = writeln!(
            text,
            "[{} new or changed files not counted yet]",
            graph.pending
        );
    }
    Ok(text)
}

/// The day of a Unix time in milliseconds, as `2026-11-30`.
fn day(time_ms: i64) -> String {
    DateTime::from_timestamp_millis(time_ms)
        .map(|time| time.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "unknown day".into())
}

/// The node or file the call is about: `node` (a name or `path#name`) with `path`, or
/// `path` alone for a file.
async fn target_of(
    context: &ToolContext,
    graph: &Graph<'_>,
    arguments: &Arguments,
) -> Result<Target> {
    let path = match arguments.path.as_deref() {
        Some(path) => Some(
            inside(&context.scope, path)
                .await?
                .context("give a file as `path`, not the project")?,
        ),
        None => None,
    };
    match (arguments.node.as_deref().map(str::trim), path) {
        (Some(node), path) if !node.is_empty() => {
            named(context, graph, node, path.as_deref()).await
        }
        (_, Some(path)) => Ok(Target::of(&path, None)),
        _ => bail!("give `node`, or `path` of a file"),
    }
}

/// What `name` means: `path#name`, a file of the project, or a node by its name, in
/// `path` when given, else in the one file that has it.
async fn named(
    context: &ToolContext,
    graph: &Graph<'_>,
    name: &str,
    path: Option<&str>,
) -> Result<Target> {
    if let Some((file, node)) = name.rsplit_once('#') {
        let file = inside(&context.scope, file)
            .await?
            .context("give a file before `#`")?;
        ensure!(!node.trim().is_empty(), "give a node name after `#`");
        return Ok(Target::of(&file, Some(node.trim())));
    }
    if let Some(path) = path {
        return Ok(Target::of(path, Some(name)));
    }
    let nodes = graph
        .state
        .graph_nodes_named(&graph.project, name, 8)
        .await?;
    let mut paths: Vec<&str> = nodes.iter().map(|node| node.path.as_str()).collect();
    paths.dedup();
    match paths.as_slice() {
        [only] => Ok(Target::of(only, Some(name))),
        [] => {
            // Not a node: a file named whole.
            if graph
                .state
                .graph_file(&graph.project, name)
                .await?
                .is_some()
            {
                return Ok(Target::of(name, None));
            }
            bail!("no node `{name}` in the graph; try `find`, or record its file")
        }
        many => bail!(
            "`{name}` is in several files; give `path`: {}",
            many.join(", ")
        ),
    }
}
