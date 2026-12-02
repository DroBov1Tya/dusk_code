//! `?fake=graph` (and `?fake=graph-empty`): a made-up project graph of a small server, to
//! look at the graph page without a core. Its focused file holds leaves, nodes that call
//! inside it and nodes that reach other files and names in no file. The page's requests
//! are answered from here, corrections included, in memory.

mod records;

use crate::state::{AppState, View};
use dusk_protocol::project::{
    GraphBranch, GraphEntry, GraphFile, GraphFix, GraphHit, GraphLink, GraphMark, GraphOverview,
    GraphTree, Project,
};
use leptos::prelude::*;
use records::{build, commit};
use std::cell::RefCell;

pub const PROJECT: &str = "fake-graph";

thread_local! {
    static FILES: RefCell<Option<Vec<GraphFile>>> = const { RefCell::new(None) };
}

/// Whether the page was opened with `?fake=graph`.
fn active() -> bool {
    FILES.with(|files| files.borrow().is_some())
}

fn with<T>(read: impl FnOnce(&mut Vec<GraphFile>) -> T) -> Option<T> {
    FILES.with(|files| files.borrow_mut().as_mut().map(read))
}

/// `path` with its edges in filled from every other record, as the core resolves them.
fn resolved(files: &[GraphFile], path: &str) -> Option<GraphFile> {
    let mut file = files.iter().find(|f| f.path == path)?.clone();
    for other in files {
        let starts = std::iter::once((None, &other.out))
            .chain(other.nodes.iter().map(|n| (Some(n.name.clone()), &n.out)));
        for (from, out) in starts {
            for edge in out.iter().filter(|e| e.path.as_deref() == Some(path)) {
                let back = GraphLink {
                    kind: edge.kind.clone(),
                    to: edge.to.clone(),
                    path: Some(other.path.clone()),
                    node: from.clone(),
                    stale: edge.stale,
                };
                match edge
                    .node
                    .as_ref()
                    .and_then(|n| file.nodes.iter_mut().find(|m| m.name == *n))
                {
                    Some(node) => node.used_by.push(back),
                    None => file.used_by.push(back),
                }
            }
        }
    }
    Some(file)
}

/// `empty` makes it a project nothing was described in yet.
pub fn fill(app: AppState, empty: bool) {
    let mut graph = build();
    if empty {
        for file in &mut graph {
            *file = GraphFile {
                mark: GraphMark::Missing,
                summary: String::new(),
                commit: None,
                nodes: Vec::new(),
                out: Vec::new(),
                ..file.clone()
            };
        }
    }
    FILES.with(|files| *files.borrow_mut() = Some(graph));
    app.projects.set(vec![Project {
        id: PROJECT.into(),
        name: "lantern".into(),
        description: "A small key-value server.".into(),
        dir: "/fake/lantern".into(),
        created_at: 0,
    }]);
    app.project.set(Some(PROJECT.into()));
    app.view.set(View::Graph(PROJECT.into()));
}

pub fn overview() -> Option<GraphOverview> {
    with(|files| {
        let described = files
            .iter()
            .filter(|f| f.mark != GraphMark::Missing)
            .count() as u32;
        let stale = files.iter().filter(|f| f.mark == GraphMark::Stale).count() as u32;
        GraphOverview {
            commit: (described > 0).then(commit),
            files: files
                .iter()
                .map(|f| GraphEntry {
                    path: f.path.clone(),
                    lines: f.lines,
                    mark: f.mark,
                    nodes: f.nodes.len() as u32,
                })
                .collect(),
            described,
            stale,
        }
    })
}

pub fn file(path: &str) -> Option<Option<GraphFile>> {
    with(|files| resolved(files, path))
}

pub fn find(text: &str) -> Option<Vec<GraphHit>> {
    let text = text.to_lowercase();
    with(|files| {
        let mut hits = Vec::new();
        for file in files.iter() {
            for node in &file.nodes {
                if node.name.to_lowercase().contains(&text) {
                    hits.push(GraphHit {
                        path: file.path.clone(),
                        node: Some(node.name.clone()),
                        kind: node.kind.clone(),
                        summary: node.summary.clone(),
                    });
                }
            }
        }
        hits
    })
}

/// Walks the edges out (or in, for `callers`) level by level, as the core does.
pub fn tree(path: &str, node: Option<&str>, callers: bool, depth: u8) -> Option<GraphTree> {
    if !active() {
        return None;
    }
    let mut rows = vec![GraphBranch {
        depth: 0,
        path: Some(path.to_owned()),
        node: node.map(str::to_owned),
        kind: String::new(),
        seen: false,
    }];
    let mut seen = vec![(Some(path.to_owned()), node.map(str::to_owned))];
    let mut more = false;
    walk(
        path, node, callers, 1, depth, &mut rows, &mut seen, &mut more,
    );
    Some(GraphTree { rows, more })
}

#[allow(clippy::too_many_arguments)]
fn walk(
    path: &str,
    node: Option<&str>,
    callers: bool,
    level: u8,
    depth: u8,
    rows: &mut Vec<GraphBranch>,
    seen: &mut Vec<(Option<String>, Option<String>)>,
    more: &mut bool,
) {
    let Some(Some(file)) = file(path) else {
        return;
    };
    let links = match file.nodes.iter().find(|n| Some(n.name.as_str()) == node) {
        Some(found) if callers => found.used_by.clone(),
        Some(found) => found.out.clone(),
        None if callers => file.used_by.clone(),
        None => file.out.clone(),
    };
    if links.is_empty() {
        return;
    }
    if level > depth {
        *more = true;
        return;
    }
    for link in links {
        let key = (
            link.path.clone(),
            link.node.clone().or(Some(link.to.clone())),
        );
        let repeated = seen.contains(&key);
        rows.push(GraphBranch {
            depth: level,
            path: link.path.clone(),
            node: key.1.clone(),
            kind: link.kind.clone(),
            seen: repeated,
        });
        if repeated {
            continue;
        }
        seen.push(key);
        if let Some(next) = &link.path {
            walk(
                next,
                link.node.as_deref(),
                callers,
                level + 1,
                depth,
                rows,
                seen,
                more,
            );
        }
    }
}

pub fn fix(path: &str, fix: &GraphFix) -> Option<Option<GraphFile>> {
    with(|files| {
        if let Some(file) = files.iter_mut().find(|f| f.path == path) {
            match fix {
                GraphFix::Summary { text } => {
                    file.summary = text.clone();
                    file.by_user = true;
                }
                GraphFix::Node { name, text } => {
                    if let Some(node) = file.nodes.iter_mut().find(|n| n.name == *name) {
                        node.summary = text.clone();
                        node.by_user = true;
                    }
                }
                GraphFix::RemoveEdge { from, to, kind } => {
                    let out = match from {
                        Some(name) => file
                            .nodes
                            .iter_mut()
                            .find(|n| n.name == *name)
                            .map(|n| &mut n.out),
                        None => Some(&mut file.out),
                    };
                    if let Some(out) = out {
                        out.retain(|link| !(link.to == *to && link.kind == *kind));
                    }
                }
            }
        }
        resolved(files, path)
    })
}
