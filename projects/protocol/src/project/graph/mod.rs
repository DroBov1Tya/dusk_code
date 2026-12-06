//! The project graph as a client shows it: what agents wrote about a project's files
//! (a summary per file, its nodes, the edges from them), with every edge resolved to the
//! file and node it leads to. The core stores and resolves; a client draws one file at a
//! time (`GraphFile`) and walks from it. Every text here is model or user text: a client
//! draws it as plain text.
//!
//! `ask` reads the argument of `/graph`; `run` is a describe run as a client is told of
//! it. The core draws nothing: the view is a plugin's (the Workshop's `project-graph`),
//! which reads the graph with the requests every client may make.

mod ask;
mod run;

use serde::{Deserialize, Serialize};

pub use ask::GraphAsk;
pub use run::{GraphProgress, GraphRun, GraphRunState};

/// The kinds a node may have, as the core stores them.
pub const NODE_KINDS: [&str; 13] = [
    "function", "method", "type", "trait", "impl", "enum", "constant", "module", "test", "service",
    "config", "doc", "other",
];

/// The kinds an edge may have.
pub const EDGE_KINDS: [&str; 9] = [
    "calls",
    "implements",
    "extends",
    "uses",
    "reads",
    "writes",
    "imports",
    "covers",
    "configures",
];

/// What a node may be tagged with: the few roles that help to find one's way.
pub const TAGS: [&str; 9] = [
    "entry",
    "serialize",
    "deserialize",
    "io",
    "network",
    "storage",
    "ui",
    "test",
    "config",
];

/// How deep `ProjectRequest::GraphTree` may go.
pub const MAX_TREE_DEPTH: u8 = 6;

/// The commit a record was written against.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphCommit {
    /// The full hash; a client shows its first characters.
    pub sha: String,
    /// When it was committed, Unix milliseconds.
    pub time_ms: i64,
    /// The file had changes that were not committed when the record was written.
    pub dirty: bool,
}

impl GraphCommit {
    /// The hash as it is shown: its first eight characters.
    pub fn short(&self) -> &str {
        self.sha.get(..8).unwrap_or(&self.sha)
    }
}

/// Whether a file has a record, and whether it still describes the file.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphMark {
    Described,
    /// Described, and the file changed since.
    Stale,
    Missing,
}

/// A file of the graph in the list.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEntry {
    /// Relative to the project, `/` between parts.
    pub path: String,
    pub lines: u64,
    pub mark: GraphMark,
    /// Nodes recorded in it.
    pub nodes: u32,
    /// Of them, nodes with no summary: recorded before every node had to have one.
    #[serde(default)]
    pub bare: u32,
}

/// The graph as a whole: what it was built from and how much of the project it covers.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphOverview {
    /// The commit of the newest record; none before anything was recorded, or outside a
    /// repository.
    pub commit: Option<GraphCommit>,
    /// Files the graph may describe, sorted by path.
    pub files: Vec<GraphEntry>,
    /// Of them, files with a record, stale ones counted too.
    pub described: u32,
    pub stale: u32,
}

impl GraphOverview {
    /// The line every client shows over the graph.
    pub fn headline(&self) -> String {
        let total = self.files.len();
        let from = match &self.commit {
            Some(commit) => format!(
                "built from {}{}",
                commit.short(),
                if commit.dirty { "+" } else { "" }
            ),
            None if self.described == 0 => "not built yet".into(),
            None => "built outside a repository".into(),
        };
        format!(
            "{from} · {}/{total} files · {} stale",
            self.described, self.stale
        )
    }
}

/// One end of an edge as the core resolved it. For an edge out it is where the edge
/// leads; for an edge in, where it starts.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphLink {
    pub kind: String,
    /// The target as it was recorded: a node's name, `path#name` or a path.
    pub to: String,
    /// The file at the other end; none when the name is in no recorded file.
    pub path: Option<String>,
    /// The node at the other end; none for the file itself.
    pub node: Option<String>,
    /// Written against an older version of its file.
    pub stale: bool,
}

/// How far a node reaches: what the honeycomb tells apart at a glance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reach {
    /// Calls nothing outside itself.
    Leaf,
    /// Calls only nodes of its own file.
    Local,
    /// Has an edge into another file, or to a name the graph does not know.
    Out,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphNode {
    pub name: String,
    /// One of `NODE_KINDS`.
    pub kind: String,
    pub line: Option<u32>,
    pub end_line: Option<u32>,
    pub summary: String,
    /// Of `TAGS`.
    pub tags: Vec<String>,
    pub stale: bool,
    /// The user corrected it.
    pub by_user: bool,
    /// Edges from this node.
    pub out: Vec<GraphLink>,
    /// Edges into it, from this file or another.
    pub used_by: Vec<GraphLink>,
}

impl GraphNode {
    /// How far the node reaches from the file `own`.
    pub fn reach(&self, own: &str) -> Reach {
        let mut reach = Reach::Leaf;
        for link in &self.out {
            match (&link.path, &link.node) {
                (Some(path), Some(node)) if path == own && *node == self.name => {}
                (Some(path), _) if path == own => reach = reach.max(Reach::Local),
                _ => return Reach::Out,
            }
        }
        reach
    }
}

/// One file with everything recorded about it: the focus of a client's view.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphFile {
    pub path: String,
    pub lines: u64,
    pub summary: String,
    pub mark: GraphMark,
    /// The user corrected the summary.
    pub by_user: bool,
    /// The commit its record was written against.
    pub commit: Option<GraphCommit>,
    /// When the record was written, Unix milliseconds.
    pub recorded_at: Option<i64>,
    /// In line order.
    pub nodes: Vec<GraphNode>,
    /// Edges from the file itself, not from one of its nodes.
    pub out: Vec<GraphLink>,
    /// Edges of other files into the file itself.
    pub used_by: Vec<GraphLink>,
}

/// An edge as it is stored, with where it leads resolved: a row of
/// `ProjectRequest::GraphEdges`, for a view of more than one file.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdge {
    /// The file the edge starts in.
    pub path: String,
    /// The node it starts at; none for the file itself.
    pub from: Option<String>,
    pub kind: String,
    /// The target as it was recorded: a node's name, `path#name` or a path.
    pub to: String,
    /// The file it leads to; none when the name is in no recorded file.
    pub to_path: Option<String>,
    /// The node it leads to; none for a file itself.
    pub to_node: Option<String>,
    /// Written against an older version of its file.
    pub stale: bool,
}

/// A page of the graph's edges, in the order of the files they start in.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdges {
    pub edges: Vec<GraphEdge>,
    /// The last file whose edges are all here: `after` of the next page. None when
    /// this page is the last.
    pub next: Option<String>,
}

/// Edges one page of `ProjectRequest::GraphEdges` holds at most.
pub const MAX_EDGES_PAGE: u32 = 5000;

/// A row of a tree of callers or callees, in the order it is drawn: a row's children
/// follow it, one level deeper.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphBranch {
    /// 0 for the node asked about.
    pub depth: u8,
    /// None when the edge leads to a name in no recorded file; `node` is that name.
    pub path: Option<String>,
    /// None for a file itself.
    pub node: Option<String>,
    /// The kind of the edge that led here; empty for the root.
    pub kind: String,
    /// Shown higher up already: its own branches are not repeated (a cycle ends here).
    pub seen: bool,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphTree {
    pub rows: Vec<GraphBranch>,
    /// The tree was cut: deeper levels or more rows exist.
    pub more: bool,
}

/// A file or a node a search found.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphHit {
    pub path: String,
    /// None for the file.
    pub node: Option<String>,
    /// The node's kind; empty for a file.
    pub kind: String,
    pub summary: String,
}

/// What the user corrects in the graph. A correction is kept as the user's: an agent's
/// later record does not write over it while the file is unchanged.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphFix {
    /// The file's summary.
    Summary { text: String },
    /// The summary of the node `name`.
    Node { name: String, text: String },
    /// Removes the edge from `from` (the file itself for none) to `to`, as recorded.
    RemoveEdge {
        from: Option<String>,
        to: String,
        kind: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(path: Option<&str>, node: Option<&str>) -> GraphLink {
        GraphLink {
            kind: "calls".into(),
            to: node.unwrap_or("x").into(),
            path: path.map(str::to_owned),
            node: node.map(str::to_owned),
            stale: false,
        }
    }

    fn node(out: Vec<GraphLink>) -> GraphNode {
        GraphNode {
            name: "run".into(),
            kind: "function".into(),
            line: None,
            end_line: None,
            summary: String::new(),
            tags: Vec::new(),
            stale: false,
            by_user: false,
            out,
            used_by: Vec::new(),
        }
    }

    #[test]
    fn a_node_is_a_leaf_until_an_edge_leaves_it() {
        assert_eq!(node(Vec::new()).reach("a.rs"), Reach::Leaf);
        // Recursion leaves nothing.
        assert_eq!(
            node(vec![link(Some("a.rs"), Some("run"))]).reach("a.rs"),
            Reach::Leaf
        );
        assert_eq!(
            node(vec![link(Some("a.rs"), Some("parse"))]).reach("a.rs"),
            Reach::Local
        );
        assert_eq!(
            node(vec![
                link(Some("a.rs"), Some("parse")),
                link(Some("b.rs"), Some("load"))
            ])
            .reach("a.rs"),
            Reach::Out
        );
        // A name no file holds yet still leads out of the node.
        assert_eq!(
            node(vec![link(None, Some("load"))]).reach("a.rs"),
            Reach::Out
        );
    }

    #[test]
    fn the_headline_names_the_commit_and_the_counts() {
        let mut overview = GraphOverview::default();
        assert_eq!(overview.headline(), "not built yet · 0/0 files · 0 stale");
        overview.commit = Some(GraphCommit {
            sha: "0123456789abcdef".into(),
            time_ms: 0,
            dirty: true,
        });
        overview.described = 2;
        overview.stale = 1;
        assert_eq!(
            overview.headline(),
            "built from 01234567+ · 2/0 files · 1 stale"
        );
    }
}
