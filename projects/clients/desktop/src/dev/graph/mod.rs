//! `fake=graph` (and `fake=graph-empty`): a made-up project graph of a small server on
//! the Project graph page, answered from memory as the core would: a file with its
//! edges in filled from the other records, and the trees walked level by level.
//! `graph=focus:PATH[#NODE]` walks to a file, `graph=tree` and `graph=comb` switch the
//! middle.

mod records;

use dusk_protocol::project::{
    GraphBranch, GraphEntry, GraphFile, GraphLink, GraphMark, GraphOverview, GraphTree, Project,
};
use gpui_kit::*;

use crate::workspace::{Center, Workspace};

const PROJECT: &str = "fake-graph";

pub fn fake(ws: &mut Workspace, empty: bool, cx: &mut Context<Workspace>) {
    let mut files = records::build();
    if empty {
        for file in &mut files {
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
    let described = files
        .iter()
        .filter(|file| file.mark != GraphMark::Missing)
        .count() as u32;
    let stale = files
        .iter()
        .filter(|file| file.mark == GraphMark::Stale)
        .count() as u32;
    if !ws.projects.iter().any(|project| project.id == PROJECT) {
        ws.projects.push(Project {
            id: PROJECT.into(),
            name: "lantern".into(),
            description: "A small key-value server.".into(),
            dir: "/Users/me/code/lantern".into(),
            created_at: 0,
        });
    }
    ws.project = Some(PROJECT.into());
    let page = &mut ws.graph;
    page.project = Some(PROJECT.into());
    page.overview = Some(GraphOverview {
        commit: (described > 0).then(|| {
            let mut commit = records::commit();
            commit.time_ms = 1_796_000_000_000;
            commit
        }),
        files: files
            .iter()
            .map(|file| GraphEntry {
                path: file.path.clone(),
                lines: file.lines,
                mark: file.mark,
                nodes: file.nodes.len() as u32,
            })
            .collect(),
        described,
        stale,
    });
    page.file = None;
    page.node = None;
    page.history.clear();
    page.at = 0;
    page.fake = Some(files);
    page.back = Some(Center::Chat);
    ws.center = Center::Graph;
    cx.notify();
}

/// `path` with its edges in filled from every other record, as the core resolves them.
pub fn file(files: &[GraphFile], path: &str) -> Option<GraphFile> {
    let mut file = files.iter().find(|file| file.path == path)?.clone();
    for other in files {
        let starts = std::iter::once((None, &other.out)).chain(
            other
                .nodes
                .iter()
                .map(|node| (Some(node.name.clone()), &node.out)),
        );
        for (from, out) in starts {
            for edge in out.iter().filter(|edge| edge.path.as_deref() == Some(path)) {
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
                    .and_then(|name| file.nodes.iter_mut().find(|node| node.name == *name))
                {
                    Some(node) => node.used_by.push(back),
                    None if other.path != path => file.used_by.push(back),
                    None => {}
                }
            }
        }
    }
    Some(file)
}

/// The edges out (or in, for `callers`) walked level by level, each node opened once.
pub fn tree(
    files: &[GraphFile],
    path: &str,
    node: Option<&str>,
    callers: bool,
    depth: u8,
) -> GraphTree {
    let mut tree = GraphTree {
        rows: vec![GraphBranch {
            depth: 0,
            path: Some(path.to_owned()),
            node: node.map(str::to_owned),
            kind: String::new(),
            seen: false,
        }],
        more: false,
    };
    let mut seen = vec![(Some(path.to_owned()), node.map(str::to_owned))];
    walk(files, path, node, callers, 1, depth, &mut tree, &mut seen);
    tree
}

#[allow(clippy::too_many_arguments)]
fn walk(
    files: &[GraphFile],
    path: &str,
    node: Option<&str>,
    callers: bool,
    level: u8,
    depth: u8,
    tree: &mut GraphTree,
    seen: &mut Vec<(Option<String>, Option<String>)>,
) {
    let Some(file) = file(files, path) else {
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
        tree.more = true;
        return;
    }
    for link in links {
        let key = (
            link.path.clone(),
            link.node.clone().or(Some(link.to.clone())),
        );
        let repeated = seen.contains(&key);
        tree.rows.push(GraphBranch {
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
                files,
                next,
                link.node.as_deref(),
                callers,
                level + 1,
                depth,
                tree,
                seen,
            );
        }
    }
}
