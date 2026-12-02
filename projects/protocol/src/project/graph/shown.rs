//! The graph page's picture and file list as plain data, the same in every client that
//! draws them: which files a focused file reaches and how its nodes face them (what
//! `layout` then places), and the folders of the list.

use std::collections::BTreeSet;

use super::{
    GraphEntry, GraphFile, GraphLink, GraphMark, NODE_KINDS,
    layout::{Cell, MAX_SATELLITES, Satellite},
};

/// What the satellite of links to names in no recorded file is called.
pub const NOT_IN_GRAPH: &str = "not in the graph";

/// A file the focused one reaches, as drawn around it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reached {
    /// None for the names in no recorded file.
    pub path: Option<String>,
    /// The nodes touched there, in the order first reached; none for the file as a whole.
    pub nodes: Vec<Option<String>>,
    /// Edges that lead to it.
    pub edges: usize,
}

impl Reached {
    /// The name under the cluster: the file's name with its folder, since names such as
    /// `mod.rs` repeat across a project.
    pub fn label(&self) -> &str {
        let Some(path) = &self.path else {
            return NOT_IN_GRAPH;
        };
        match path.rmatch_indices('/').nth(1) {
            Some((at, _)) => &path[at + 1..],
            None => path,
        }
    }

    pub fn satellite(&self) -> Satellite {
        Satellite {
            cells: self.nodes.len(),
            edges: self.edges,
        }
    }
}

/// A line from a cell of the focused file to a cell of a satellite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edge {
    /// The node of the focused file it starts at.
    pub from: usize,
    pub satellite: usize,
    /// The cell of the satellite it ends at.
    pub to: usize,
}

/// One file as the honeycomb draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Focus {
    /// One per node of the file, in its order.
    pub cells: Vec<Cell>,
    /// The files drawn around it, at most `MAX_SATELLITES`, busiest first.
    pub reached: Vec<Reached>,
    /// The files reached that did not fit in the picture, busiest first.
    pub folded: Vec<Reached>,
    pub edges: Vec<Edge>,
}

/// Where a link leads among the files around the focus: none for a link inside the file.
fn key(own: &str, link: &GraphLink) -> Option<Option<String>> {
    match &link.path {
        Some(path) if path == own => None,
        path => Some(path.clone()),
    }
}

/// The cell a link ends at: its node, or for a name in no recorded file the name itself,
/// so each unknown name has a cell of its own.
fn target(link: &GraphLink) -> Option<String> {
    match (&link.path, &link.node) {
        (_, Some(node)) => Some(node.clone()),
        (None, None) => Some(link.to.clone()),
        (Some(_), None) => None,
    }
}

/// The group a kind's cells stand in: its place in `NODE_KINDS`, "other" for one unknown.
pub fn group(kind: &str) -> u8 {
    let other = NODE_KINDS.len() - 1;
    NODE_KINDS
        .iter()
        .position(|known| *known == kind)
        .unwrap_or(other) as u8
}

/// The few letters a cell shows for its kind.
pub fn glyph(kind: &str) -> &'static str {
    match kind {
        "function" => "fn",
        "method" => "m",
        "type" => "T",
        "trait" => "tr",
        "impl" => "im",
        "enum" => "E",
        "constant" => "C",
        "module" => "mod",
        "test" => "t",
        "service" => "sv",
        "config" => "cfg",
        "doc" => "doc",
        _ => "·",
    }
}

/// The first `max` characters of `text`, with an ellipsis when it was longer.
pub fn short(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

/// Groups the edges out of the file and its nodes by the file they reach, keeps the
/// busiest `MAX_SATELLITES` and faces each node toward the one most of its edges reach.
pub fn focus(file: &GraphFile) -> Focus {
    let own = file.path.as_str();
    let mut all: Vec<Reached> = Vec::new();
    let links = file
        .nodes
        .iter()
        .flat_map(|node| &node.out)
        .chain(&file.out);
    for link in links {
        let Some(path) = key(own, link) else {
            continue;
        };
        let index = match all.iter().position(|reached| reached.path == path) {
            Some(index) => index,
            None => {
                all.push(Reached {
                    path,
                    nodes: Vec::new(),
                    edges: 0,
                });
                all.len() - 1
            }
        };
        let reached = &mut all[index];
        reached.edges += 1;
        let node = target(link);
        if !reached.nodes.contains(&node) {
            reached.nodes.push(node);
        }
    }
    // Busiest first; the first reached breaks a tie, so the picture does not shuffle.
    all.sort_by_key(|reached| std::cmp::Reverse(reached.edges));
    let folded = all.split_off(all.len().min(MAX_SATELLITES));
    let reached = all;
    let locate = |link: &GraphLink| -> Option<(usize, usize)> {
        let path = key(own, link)?;
        let satellite = reached.iter().position(|reached| reached.path == path)?;
        let node = target(link);
        let cell = reached[satellite].nodes.iter().position(|n| *n == node)?;
        Some((satellite, cell))
    };
    let mut edges = BTreeSet::new();
    let cells = file
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| {
            let mut counts = vec![0usize; reached.len()];
            for link in &node.out {
                if let Some((satellite, cell)) = locate(link) {
                    counts[satellite] += 1;
                    edges.insert(Edge {
                        from: index,
                        satellite,
                        to: cell,
                    });
                }
            }
            // The most edges wins; the busier satellite (the lower index) breaks a tie.
            let toward = (counts.iter().enumerate())
                .filter(|(_, count)| **count > 0)
                .max_by_key(|(satellite, count)| (**count, std::cmp::Reverse(*satellite)))
                .map(|(satellite, _)| satellite);
            Cell {
                reach: node.reach(own),
                group: group(&node.kind),
                toward,
            }
        })
        .collect();
    Focus {
        cells,
        reached,
        folded,
        edges: edges.into_iter().collect(),
    }
}

/// A row of the file list: a folder or a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub depth: usize,
    /// The last part of the path.
    pub name: String,
    /// The whole path: a file's, or the folder's without a trailing `/`.
    pub path: String,
    /// None for a folder.
    pub mark: Option<GraphMark>,
    pub nodes: u32,
}

impl Row {
    pub fn is_folder(&self) -> bool {
        self.mark.is_none()
    }
}

/// The files as a tree: each folder once, before what it holds, files by their path.
pub fn file_tree(entries: &[GraphEntry]) -> Vec<Row> {
    let mut sorted: Vec<&GraphEntry> = entries.iter().collect();
    sorted.sort_by(|a, b| a.path.split('/').cmp(b.path.split('/')));
    let mut rows = Vec::new();
    let mut open: Vec<&str> = Vec::new();
    for entry in sorted {
        let parts: Vec<&str> = entry.path.split('/').filter(|p| !p.is_empty()).collect();
        let Some((name, folders)) = parts.split_last() else {
            continue;
        };
        let same = open
            .iter()
            .zip(folders)
            .take_while(|(a, b)| *a == *b)
            .count();
        open.truncate(same);
        for (depth, folder) in folders.iter().enumerate().skip(same) {
            open.push(folder);
            rows.push(Row {
                depth,
                name: (*folder).to_owned(),
                path: folders[..=depth].join("/"),
                mark: None,
                nodes: 0,
            });
        }
        rows.push(Row {
            depth: folders.len(),
            name: (*name).to_owned(),
            path: entry.path.clone(),
            mark: Some(entry.mark),
            nodes: entry.nodes,
        });
    }
    rows
}

/// The rows to draw when the folders in `closed` are folded.
pub fn visible<'a>(rows: &'a [Row], closed: &BTreeSet<String>) -> Vec<&'a Row> {
    let mut shown = Vec::new();
    // The depth of a folded folder whose rows are being skipped.
    let mut skipping: Option<usize> = None;
    for row in rows {
        if let Some(depth) = skipping {
            if row.depth > depth {
                continue;
            }
            skipping = None;
        }
        if row.is_folder() && closed.contains(&row.path) {
            skipping = Some(row.depth);
        }
        shown.push(row);
    }
    shown
}

#[cfg(test)]
#[path = "shown_tests.rs"]
mod tests;
