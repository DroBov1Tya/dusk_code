//! The graph resolved: every edge with the file and node it leads to, for a client's
//! view of one file and for the questions that walk edges (who uses a node, what it
//! uses, how one reaches another). An edge stores only a name (`facts`); here the name
//! is looked up each time, so recording one file never rewrites another's rows.
//!
//! A target resolves, in order: `path#name` to that file's node; a path to that file
//! (the end of a path will do when one file ends so); a bare name to the node of the
//! same file, else to the one file of the project that has a node of that name. A name
//! in several other files, or in none, stays unresolved.

use std::collections::{HashMap, HashSet, VecDeque};

use anyhow::{Context, Result};
use dusk_protocol::project::{
    GraphBranch, GraphCommit, GraphEdge, GraphEdges, GraphEntry, GraphFile, GraphHit, GraphLink,
    GraphMark, GraphNode, GraphOverview, GraphTree,
};
use sqlx::Row;

use super::{
    ask::{EdgeView, Found},
    facts::{MAX_FILE_EDGES, MAX_FILE_NODES, Stamp},
    like_escaped,
};
use crate::state::State;

/// Rows a tree holds before it is cut.
const TREE_ROWS: usize = 300;
/// Edges read for one step of a walk.
const STEP_EDGES: i64 = 400;
/// Nodes a search for a route looks at before it gives up.
const ROUTE_NODES: usize = 2000;

/// Where an edge leads, or where it starts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Target {
    /// None when the name is in no recorded file.
    pub path: Option<String>,
    /// None for a file itself.
    pub node: Option<String>,
}

impl Target {
    pub fn of(path: &str, node: Option<&str>) -> Self {
        Self {
            path: Some(path.to_owned()),
            node: node.map(str::to_owned),
        }
    }

    /// `path#node`, a path, or a bare name: as an edge's target is written.
    pub fn label(&self) -> String {
        match (&self.path, &self.node) {
            (Some(path), Some(node)) => format!("{path}#{node}"),
            (Some(path), None) => path.clone(),
            (None, Some(node)) => format!("{node} (not in the graph)"),
            (None, None) => String::new(),
        }
    }
}

/// Targets looked up during one answer.
#[derive(Default)]
struct Resolved(HashMap<(String, String), Target>);

impl State {
    /// The graph of `project` as a whole: its newest record's commit and every file
    /// the core hashed, with its mark.
    pub async fn graph_overview(&self, project: &str) -> Result<GraphOverview> {
        let rows = sqlx::query(
            "SELECT f.path, f.lines, f.summary != '' AS described,
                 f.summary_hash IS NOT NULL AND f.summary_hash != f.hash AS stale,
                 (SELECT COUNT(*) FROM graph_nodes n WHERE n.file_id = f.id) AS nodes,
                 (SELECT COUNT(*) FROM graph_nodes n
                  WHERE n.file_id = f.id AND n.source_hash != f.hash) AS stale_nodes,
                 (SELECT COUNT(*) FROM graph_nodes n
                  WHERE n.file_id = f.id AND trim(n.summary) = '') AS bare
             FROM graph_files f WHERE f.project = ? AND f.hash != '' ORDER BY f.path",
        )
        .bind(project)
        .fetch_all(&self.pool)
        .await
        .context("read the graph's files")?;
        let mut overview = GraphOverview::default();
        for row in rows {
            let nodes: i64 = row.try_get("nodes")?;
            let stale_nodes: i64 = row.try_get("stale_nodes")?;
            let lines: i64 = row.try_get("lines")?;
            let mark = mark(
                row.try_get("described")?,
                row.try_get("stale")?,
                nodes,
                stale_nodes,
            );
            if mark != GraphMark::Missing {
                overview.described += 1;
            }
            if mark == GraphMark::Stale {
                overview.stale += 1;
            }
            overview.files.push(GraphEntry {
                path: row.try_get("path")?,
                lines: u64::try_from(lines).unwrap_or(0),
                mark,
                nodes: u32::try_from(nodes).unwrap_or(u32::MAX),
                bare: u32::try_from(row.try_get::<i64, _>("bare")?).unwrap_or(u32::MAX),
            });
        }
        let newest = sqlx::query(
            "SELECT commit_sha, commit_ms, commit_dirty FROM graph_files
             WHERE project = ? AND recorded_at IS NOT NULL
             ORDER BY recorded_at DESC, id DESC LIMIT 1",
        )
        .bind(project)
        .fetch_optional(&self.pool)
        .await
        .context("read the graph's commit")?;
        if let Some(row) = newest
            && let Some(sha) = row.try_get::<Option<String>, _>("commit_sha")?
        {
            overview.commit = Some(GraphCommit {
                sha,
                time_ms: row.try_get::<Option<i64>, _>("commit_ms")?.unwrap_or(0),
                dirty: row.try_get("commit_dirty")?,
            });
        }
        Ok(overview)
    }

    /// The file `path` with its nodes and every edge from and into them, resolved; none
    /// when the graph does not list the file.
    pub async fn graph_focus(&self, project: &str, path: &str) -> Result<Option<GraphFile>> {
        let Some(file) = self.graph_file(project, path).await? else {
            return Ok(None);
        };
        let mut resolved = Resolved::default();
        let views = self.graph_file_nodes(project, path, MAX_FILE_NODES).await?;
        let stale_nodes = views.iter().filter(|node| node.stale).count();
        let mut nodes: Vec<GraphNode> = views
            .into_iter()
            .map(|node| GraphNode {
                name: node.name,
                kind: node.kind,
                line: node.line,
                end_line: node.end_line,
                summary: node.summary,
                tags: node.tags,
                stale: node.stale,
                by_user: node.by_user,
                out: Vec::new(),
                used_by: Vec::new(),
            })
            .collect();
        let mut out = Vec::new();
        let mut inner = Vec::new();
        for edge in self
            .graph_edges_from(project, path, None, MAX_FILE_EDGES)
            .await?
        {
            let target = self
                .graph_resolve(project, path, &edge.to, &mut resolved)
                .await?;
            if target.path.as_deref() == Some(path) {
                inner.push((edge.clone(), target.clone()));
            }
            let link = link(&edge, target);
            match edge
                .from
                .as_deref()
                .and_then(|from| nodes.iter_mut().find(|node| node.name == from))
            {
                Some(node) => node.out.push(link),
                None => out.push(link),
            }
        }
        let mut used_by = Vec::new();
        let outside = self
            .graph_edges_into_file(project, path, STEP_EDGES)
            .await?;
        let mut incoming = Vec::new();
        for edge in outside {
            let target = self
                .graph_resolve(project, &edge.path, &edge.to, &mut resolved)
                .await?;
            if target.path.as_deref() == Some(path) {
                incoming.push((edge, target));
            }
        }
        incoming.extend(inner);
        for (edge, target) in incoming {
            let link = GraphLink {
                kind: edge.kind,
                to: edge.to,
                path: Some(edge.path),
                node: edge.from,
                stale: edge.stale,
            };
            match target
                .node
                .as_deref()
                .and_then(|name| nodes.iter_mut().find(|node| node.name == name))
            {
                Some(node) => node.used_by.push(link),
                // An edge of the file into itself says nothing about who uses it.
                None if link.path.as_deref() != Some(path) => used_by.push(link),
                None => {}
            }
        }
        Ok(Some(GraphFile {
            mark: mark(
                !file.summary.is_empty(),
                file.stale,
                nodes.len() as i64,
                stale_nodes as i64,
            ),
            path: file.path,
            lines: file.lines,
            summary: file.summary,
            by_user: file.by_user,
            commit: file.commit.map(commit),
            recorded_at: file.recorded_at,
            nodes,
            out,
            used_by,
        }))
    }

    /// The edges of the files after `after` in path order, resolved, whole files at a
    /// time until `limit` edges are passed: `next` names the last file taken when files
    /// with edges are left.
    pub async fn graph_edges_page(
        &self,
        project: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<GraphEdges> {
        let paths: Vec<String> = sqlx::query_scalar(
            "SELECT f.path FROM graph_files f
             WHERE f.project = ?1 AND (?2 IS NULL OR f.path > ?2)
                 AND EXISTS (SELECT 1 FROM graph_edges e
                     WHERE e.from_file = f.id AND e.removed = 0)
             ORDER BY f.path",
        )
        .bind(project)
        .bind(after)
        .fetch_all(&self.pool)
        .await
        .context("read the files with edges")?;
        let mut resolved = Resolved::default();
        let mut page = GraphEdges::default();
        let mut files = paths.iter().peekable();
        while let Some(path) = files.next() {
            for edge in self
                .graph_edges_from(project, path, None, MAX_FILE_EDGES)
                .await?
            {
                let target = self
                    .graph_resolve(project, path, &edge.to, &mut resolved)
                    .await?;
                page.edges.push(GraphEdge {
                    path: edge.path,
                    from: edge.from,
                    kind: edge.kind,
                    to: edge.to,
                    to_path: target.path,
                    to_node: target.node,
                    stale: edge.stale,
                });
            }
            if page.edges.len() >= limit && files.peek().is_some() {
                page.next = Some(path.clone());
                break;
            }
        }
        Ok(page)
    }

    /// What uses `root` (`callers`), or what it uses, as a tree to `depth` levels. A
    /// node met again is shown and not opened twice, so a cycle ends.
    pub async fn graph_tree(
        &self,
        project: &str,
        root: &Target,
        callers: bool,
        depth: u8,
    ) -> Result<GraphTree> {
        let mut tree = GraphTree::default();
        let mut resolved = Resolved::default();
        let mut opened: HashSet<Target> = HashSet::new();
        // Depth first, a row's children pushed in reverse so they come out in order.
        let mut stack = vec![(root.clone(), String::new(), 0u8)];
        while let Some((target, kind, level)) = stack.pop() {
            if tree.rows.len() >= TREE_ROWS {
                tree.more = true;
                break;
            }
            let seen = !opened.insert(target.clone());
            tree.rows.push(GraphBranch {
                depth: level,
                path: target.path.clone(),
                node: target.node.clone(),
                kind,
                seen,
            });
            if seen || target.path.is_none() {
                continue;
            }
            let next = self
                .graph_step(project, &target, callers, &mut resolved)
                .await?;
            if level >= depth {
                tree.more |= !next.is_empty();
                continue;
            }
            for (target, kind) in next.into_iter().rev() {
                stack.push((target, kind, level + 1));
            }
        }
        Ok(tree)
    }

    /// The shortest chain of edges from `from` to `to`, each step with its kind; none
    /// when no chain of at most `depth` edges is recorded.
    pub async fn graph_route(
        &self,
        project: &str,
        from: &Target,
        to: &Target,
        depth: u8,
    ) -> Result<Option<Vec<(Target, String)>>> {
        let mut resolved = Resolved::default();
        let mut came: HashMap<Target, (Target, String)> = HashMap::new();
        let mut queue = VecDeque::from([(from.clone(), 0u8)]);
        let mut visited: HashSet<Target> = HashSet::from([from.clone()]);
        while let Some((at, level)) = queue.pop_front() {
            if reaches(&at, to) {
                let mut chain = Vec::new();
                let mut step = at;
                while let Some((before, kind)) = came.get(&step) {
                    chain.push((step.clone(), kind.clone()));
                    step = before.clone();
                }
                chain.push((step, String::new()));
                chain.reverse();
                return Ok(Some(chain));
            }
            if level >= depth || at.path.is_none() || visited.len() >= ROUTE_NODES {
                continue;
            }
            for (next, kind) in self.graph_step(project, &at, false, &mut resolved).await? {
                if visited.insert(next.clone()) {
                    came.insert(next.clone(), (at.clone(), kind));
                    queue.push_back((next, level + 1));
                }
            }
        }
        Ok(None)
    }

    /// Files and nodes that hold `text`, files first.
    pub async fn graph_hits(&self, project: &str, text: &str, limit: i64) -> Result<Vec<GraphHit>> {
        let found = self.graph_find(project, text, limit).await?;
        Ok(found
            .into_iter()
            .map(|row| match row {
                Found::File(file) => GraphHit {
                    path: file.path,
                    node: None,
                    kind: String::new(),
                    summary: file.summary,
                },
                Found::Node(node) => GraphHit {
                    path: node.path,
                    node: Some(node.name),
                    kind: node.kind,
                    summary: node.summary,
                },
            })
            .collect())
    }

    /// An edge's target as it is stored: a path written by its end (`graph/mod.rs`, or
    /// before `#`) becomes the whole path of the one file that ends so, so the edge is
    /// found again from the file it leads to. A bare name stays as it is.
    pub async fn graph_stored_target(&self, project: &str, to: &str) -> Result<String> {
        if let Some((path, name)) = to.rsplit_once('#') {
            return Ok(match self.graph_path(project, path).await? {
                Some(path) if !name.is_empty() => format!("{path}#{name}"),
                _ => to.to_owned(),
            });
        }
        Ok(self
            .graph_path(project, to)
            .await?
            .unwrap_or_else(|| to.to_owned()))
    }

    /// Names of edges from `path` that resolve to nothing, at most `limit`: what a
    /// record tells its writer, since a wrong name is an edge that leads nowhere.
    pub async fn graph_loose_ends(
        &self,
        project: &str,
        path: &str,
        limit: usize,
    ) -> Result<Vec<String>> {
        let mut resolved = Resolved::default();
        let mut loose = Vec::new();
        for edge in self
            .graph_edges_from(project, path, None, MAX_FILE_EDGES)
            .await?
        {
            let target = self
                .graph_resolve(project, path, &edge.to, &mut resolved)
                .await?;
            if target.path.is_none() && !loose.contains(&edge.to) {
                loose.push(edge.to);
                if loose.len() >= limit {
                    break;
                }
            }
        }
        Ok(loose)
    }

    /// One level from `target`: who has an edge into it, or where its edges lead, each
    /// once, with the kind of the first edge found.
    async fn graph_step(
        &self,
        project: &str,
        target: &Target,
        callers: bool,
        resolved: &mut Resolved,
    ) -> Result<Vec<(Target, String)>> {
        let Some(path) = target.path.as_deref() else {
            return Ok(Vec::new());
        };
        let mut next: Vec<(Target, String)> = Vec::new();
        let mut push = |found: Target, kind: String| {
            if found != *target && !next.iter().any(|(known, _)| *known == found) {
                next.push((found, kind));
            }
        };
        if !callers {
            let edges = self
                .graph_edges_from(project, path, target.node.as_deref(), STEP_EDGES)
                .await?;
            for edge in edges {
                let found = self
                    .graph_resolve(project, path, &edge.to, resolved)
                    .await?;
                // A file's own edges lead out of it; those inside it are its nodes'.
                if target.node.is_none() && found.path.as_deref() == Some(path) {
                    continue;
                }
                push(found, edge.kind);
            }
            return Ok(next);
        }
        let edges = match target.node.as_deref() {
            Some(node) => {
                self.graph_edges_into_node(project, path, node, STEP_EDGES)
                    .await?
            }
            None => {
                self.graph_edges_into_file(project, path, STEP_EDGES)
                    .await?
            }
        };
        for edge in edges {
            let found = self
                .graph_resolve(project, &edge.path, &edge.to, resolved)
                .await?;
            let hit = match &target.node {
                Some(_) => found == *target,
                None => found.path.as_deref() == Some(path),
            };
            if hit {
                push(Target::of(&edge.path, edge.from.as_deref()), edge.kind);
            }
        }
        Ok(next)
    }

    /// Where the target `to` of an edge from the file `from` leads.
    async fn graph_resolve(
        &self,
        project: &str,
        from: &str,
        to: &str,
        resolved: &mut Resolved,
    ) -> Result<Target> {
        let key = (from.to_owned(), to.to_owned());
        if let Some(known) = resolved.0.get(&key) {
            return Ok(known.clone());
        }
        let target = self.graph_lookup(project, from, to).await?;
        resolved.0.insert(key, target.clone());
        Ok(target)
    }

    async fn graph_lookup(&self, project: &str, from: &str, to: &str) -> Result<Target> {
        if let Some((path, name)) = to.rsplit_once('#')
            && !name.is_empty()
            && let Some(path) = self.graph_path(project, path).await?
        {
            return Ok(Target {
                path: Some(path),
                node: Some(name.to_owned()),
            });
        }
        if let Some(path) = self.graph_path(project, to).await? {
            return Ok(Target {
                path: Some(path),
                node: None,
            });
        }
        let paths: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT f.path FROM graph_nodes n JOIN graph_files f ON f.id = n.file_id
             WHERE f.project = ?1 AND n.name = ?2 ORDER BY f.path != ?3, f.path LIMIT 2",
        )
        .bind(project)
        .bind(to)
        .bind(from)
        .fetch_all(&self.pool)
        .await
        .context("find the edge's target")?;
        let path = match paths.as_slice() {
            [own, ..] if own == from => Some(own.clone()),
            [only] => Some(only.clone()),
            _ => None,
        };
        Ok(Target {
            path,
            node: Some(to.to_owned()),
        })
    }

    /// The stored path `text` names: itself, or the one file whose path ends with it.
    async fn graph_path(&self, project: &str, text: &str) -> Result<Option<String>> {
        let text = text.trim_start_matches("./");
        if text.is_empty() {
            return Ok(None);
        }
        let exact: Option<String> =
            sqlx::query_scalar("SELECT path FROM graph_files WHERE project = ? AND path = ?")
                .bind(project)
                .bind(text)
                .fetch_optional(&self.pool)
                .await
                .context("find the edge's file")?;
        if exact.is_some() || !text.contains(['/', '.']) {
            return Ok(exact);
        }
        let ends: Vec<String> = sqlx::query_scalar(
            "SELECT path FROM graph_files WHERE project = ? AND path LIKE ? ESCAPE '\\' LIMIT 2",
        )
        .bind(project)
        .bind(format!("%/{}", like_escaped(text)))
        .fetch_all(&self.pool)
        .await
        .context("find the edge's file")?;
        Ok(match ends.as_slice() {
            [only] => Some(only.clone()),
            _ => None,
        })
    }
}

/// Whether a walk that stands at `at` has reached `to`: the node, or any node of the
/// file when `to` is a file.
fn reaches(at: &Target, to: &Target) -> bool {
    at.path == to.path && (to.node.is_none() || at.node == to.node)
}

fn mark(described: bool, stale: bool, nodes: i64, stale_nodes: i64) -> GraphMark {
    if !described && nodes == 0 {
        GraphMark::Missing
    } else if stale || stale_nodes > 0 {
        GraphMark::Stale
    } else {
        GraphMark::Described
    }
}

fn commit(stamp: Stamp) -> GraphCommit {
    GraphCommit {
        sha: stamp.sha,
        time_ms: stamp.time_ms,
        dirty: stamp.dirty,
    }
}

fn link(edge: &EdgeView, target: Target) -> GraphLink {
    GraphLink {
        kind: edge.kind.clone(),
        to: edge.to.clone(),
        path: target.path,
        node: target.node,
        stale: edge.stale,
    }
}
