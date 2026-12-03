//! `/graph show`: what the agents wrote about the project's files. The list of files
//! with their marks and a search, one file with its nodes split by how far they reach,
//! and who uses a node; Enter walks along an edge, Esc walks back the same way.

use dusk_protocol::project::{GraphFile, GraphHit, GraphLink, GraphOverview, GraphTree, Reach};

/// How many levels of callers `u` asks for: enough to see a change's reach, few enough
/// to read in a panel.
pub const USERS_DEPTH: u8 = 4;

/// What the graph panel asks of the core.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphAction {
    /// Find this folder's project and read its graph.
    Open,
    /// One file, with this node chosen, into the level that waits for it.
    File { path: String, node: Option<String> },
    /// Who uses a node, or the file itself, into the level that waits for it.
    Users { path: String, node: Option<String> },
    /// Nodes whose names hold the text, for the search of the file list.
    Find(String),
}

/// One step of the walk through the graph.
pub enum GraphLevel {
    Files,
    /// The core is asked for what comes next; it says what.
    Loading(String),
    File(FileFocus),
    Users(UsersFocus),
}

pub struct FileFocus {
    pub file: GraphFile,
    /// Among `rows()`.
    pub selected: usize,
}

/// A row of a focused file, in the order drawn: the file, its leaves, then each node
/// that calls out followed by its targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileRow {
    File,
    Leaf(usize),
    Caller(usize),
    /// A node's edge out, as (node, edge).
    Target(usize, usize),
}

impl FileFocus {
    pub fn new(file: GraphFile, node: Option<&str>) -> Self {
        let mut focus = Self { file, selected: 0 };
        if let Some(name) = node {
            focus.selected = focus
                .rows()
                .iter()
                .position(|row| {
                    focus
                        .node_of(*row)
                        .is_some_and(|at| focus.file.nodes[at].name == name)
                        && !matches!(row, FileRow::Target(..))
                })
                .unwrap_or(0);
        }
        focus
    }

    pub fn leaves(&self) -> impl Iterator<Item = usize> + '_ {
        let path = &self.file.path;
        (0..self.file.nodes.len()).filter(move |at| self.file.nodes[*at].reach(path) == Reach::Leaf)
    }

    pub fn callers(&self) -> impl Iterator<Item = usize> + '_ {
        let path = &self.file.path;
        (0..self.file.nodes.len()).filter(move |at| self.file.nodes[*at].reach(path) != Reach::Leaf)
    }

    pub fn rows(&self) -> Vec<FileRow> {
        let mut rows = vec![FileRow::File];
        rows.extend(self.leaves().map(FileRow::Leaf));
        for at in self.callers() {
            rows.push(FileRow::Caller(at));
            rows.extend((0..self.file.nodes[at].out.len()).map(|edge| FileRow::Target(at, edge)));
        }
        rows
    }

    fn node_of(&self, row: FileRow) -> Option<usize> {
        match row {
            FileRow::File => None,
            FileRow::Leaf(at) | FileRow::Caller(at) | FileRow::Target(at, _) => Some(at),
        }
    }

    pub fn link(&self, row: FileRow) -> Option<&GraphLink> {
        match row {
            FileRow::Target(at, edge) => self.file.nodes.get(at)?.out.get(edge),
            _ => None,
        }
    }

    /// What Enter does on the chosen row: walk to a target that is in the graph.
    pub fn enter(&self) -> Option<GraphAction> {
        let link = self.link(*self.rows().get(self.selected)?)?;
        Some(GraphAction::File {
            path: link.path.clone()?,
            node: link.node.clone(),
        })
    }

    /// What `u` does on the chosen row: who uses its node, or the file on its own row.
    pub fn users(&self) -> Option<GraphAction> {
        let node = match *self.rows().get(self.selected)? {
            FileRow::File => None,
            FileRow::Leaf(at) | FileRow::Caller(at) => Some(self.file.nodes.get(at)?.name.clone()),
            FileRow::Target(..) => return None,
        };
        Some(GraphAction::Users {
            path: self.file.path.clone(),
            node,
        })
    }
}

pub struct UsersFocus {
    pub path: String,
    pub node: Option<String>,
    pub tree: GraphTree,
    /// Among `tree.rows`.
    pub selected: usize,
}

impl UsersFocus {
    /// Enter on a row: its file, with its node chosen.
    pub fn enter(&self) -> Option<GraphAction> {
        let row = self.tree.rows.get(self.selected)?;
        Some(GraphAction::File {
            path: row.path.clone()?,
            node: row.node.clone(),
        })
    }

    /// `u` on a row: who uses it in turn.
    pub fn users(&self) -> Option<GraphAction> {
        let row = self.tree.rows.get(self.selected)?;
        Some(GraphAction::Users {
            path: row.path.clone()?,
            node: row.node.clone(),
        })
    }
}

/// A row of the file list: a file of the overview, or a node the search found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphRow {
    File(usize),
    Node(usize),
}

pub struct GraphView {
    /// The saved project's id and name; none until found, or when the folder is none.
    pub project: Option<(String, String)>,
    /// None while the core reads it.
    pub overview: Option<GraphOverview>,
    /// Among `list()`.
    pub selected: usize,
    /// What `/` typed to search files and nodes; `None` when not searching.
    pub filter: Option<String>,
    /// The nodes the core found for `filter`.
    pub found: Vec<GraphHit>,
    pub level: GraphLevel,
    /// The levels walked through, the first one at the bottom.
    pub history: Vec<GraphLevel>,
    pub note: Option<Result<String, String>>,
    /// The rows the last frame drew with the item each shows, for clicks.
    pub hits: Vec<(u16, usize)>,
}

impl Default for GraphView {
    fn default() -> Self {
        Self {
            project: None,
            overview: None,
            selected: 0,
            filter: None,
            found: Vec::new(),
            level: GraphLevel::Files,
            history: Vec::new(),
            note: None,
            hits: Vec::new(),
        }
    }
}

impl GraphView {
    pub fn project_id(&self) -> Option<&str> {
        self.project.as_ref().map(|(id, _)| id.as_str())
    }

    /// The files whose path holds the search text, then the nodes the core found.
    pub fn list(&self) -> Vec<GraphRow> {
        let wanted = self
            .filter
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let files = self
            .overview
            .iter()
            .flat_map(|overview| overview.files.iter());
        let mut rows: Vec<GraphRow> = files
            .enumerate()
            .filter(|(_, entry)| entry.path.to_lowercase().contains(&wanted))
            .map(|(at, _)| GraphRow::File(at))
            .collect();
        if !wanted.is_empty() {
            let nodes = self.found.iter().enumerate();
            rows.extend(
                nodes
                    .filter(|(_, hit)| hit.node.is_some())
                    .map(|(at, _)| GraphRow::Node(at)),
            );
        }
        rows
    }

    /// Enter on the file list: the file, or the node's file with the node chosen.
    pub fn open(&self) -> Option<GraphAction> {
        match *self.list().get(self.selected)? {
            GraphRow::File(at) => Some(GraphAction::File {
                path: self.overview.as_ref()?.files.get(at)?.path.clone(),
                node: None,
            }),
            GraphRow::Node(at) => {
                let hit = self.found.get(at)?;
                Some(GraphAction::File {
                    path: hit.path.clone(),
                    node: hit.node.clone(),
                })
            }
        }
    }

    /// Steps on to a level the core is asked for, keeping the one left to walk back to.
    pub fn walk(&mut self, action: &GraphAction) {
        let what = match action {
            GraphAction::File { path, .. } => path.clone(),
            GraphAction::Users { path, node } => match node {
                Some(node) => format!("who uses {path}#{node}"),
                None => format!("who uses {path}"),
            },
            GraphAction::Open | GraphAction::Find(_) => return,
        };
        self.note = None;
        let left = std::mem::replace(&mut self.level, GraphLevel::Loading(what));
        self.history.push(left);
    }

    /// Puts what the core answered in place of the level that waits for it.
    pub fn arrive(&mut self, level: GraphLevel) {
        if matches!(self.level, GraphLevel::Loading(_)) {
            self.level = level;
        }
    }

    /// One level back; false on the file list, where going back closes the panel.
    pub fn back(&mut self) -> bool {
        match self.history.pop() {
            Some(level) => {
                self.level = level;
                self.note = None;
                true
            }
            None => false,
        }
    }
}
