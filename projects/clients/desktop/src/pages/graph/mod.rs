//! The Project graph page: what agents recorded about the shown project's files, one
//! file at a time. The agent writes the graph when asked (`/graph`); the core stores
//! and resolves it; this page only draws it and walks it.
//! - `page`: the header with what the graph was built from, the file list with a mark a
//!   file and the search, and the middle's breadcrumb and switch;
//! - `comb`: the focused file as a honeycomb, a cell a node, with the files it reaches
//!   around it (the layout is the protocol's `graph::layout`);
//! - `calls`: the same focus as two trees, what a node calls and everything that uses it;
//! - `details`: the selected node or file, its edges, and the user's corrections.
//!
//! Never the whole project at once: a click on a reached file's cell makes that file the
//! focus, and Back and Forward walk the way that was taken.

mod calls;
mod comb;
mod details;
mod page;

use std::collections::BTreeSet;

use dusk_protocol::project::{GraphFile, GraphFix, GraphHit, GraphOverview, GraphTree};
use gpui_kit::{
    component::input::{InputEvent, InputState},
    *,
};

pub use page::{module_row, render};

use crate::workspace::{Center, Workspace};

/// Levels a tree shows at first; each ask for more adds one.
const TREE_DEPTH: u8 = 2;

/// A place the walk stood at: a file and the node selected in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub path: String,
    pub node: Option<String>,
}

/// What is under the pointer in the honeycomb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    /// A node of the focused file, by its place.
    Cell(usize),
    /// A cell of a reached file: the file's place, the cell's.
    Reached(usize, usize),
}

pub struct GraphPage {
    /// The project the answers below are of.
    pub project: Option<String>,
    pub overview: Option<GraphOverview>,
    pub loading: bool,
    /// The focused file.
    pub file: Option<GraphFile>,
    /// The node selected in it; none is the file itself.
    pub node: Option<String>,
    pub hover: Option<Hover>,
    /// The middle shows the trees instead of the honeycomb.
    pub trees: bool,
    pub calls: Option<GraphTree>,
    pub users: Option<GraphTree>,
    pub depth: u8,
    /// The places walked, and where in them the view stands.
    pub history: Vec<Place>,
    pub at: usize,
    /// Folders folded in the file list.
    pub closed: BTreeSet<String>,
    pub search: Entity<InputState>,
    /// Nodes the core found for the search text, and the text they answer.
    pub hits: (String, Vec<GraphHit>),
    /// The description being corrected, while `editing`.
    pub edit: Entity<InputState>,
    pub editing: bool,
    /// The page Back returns to.
    pub back: Option<Center>,
    /// The room the honeycomb had on the last frame, which the next one fits.
    pub room: std::rc::Rc<std::cell::Cell<(f32, f32)>>,
    /// Counts the focus's changes, so each plays its entrance once.
    pub moves: usize,
    /// The made-up graph of the screenshot tool, in place of the core's.
    #[cfg(feature = "screenshot")]
    pub fake: Option<Vec<GraphFile>>,
}

impl GraphPage {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a file or a node"));
        cx.subscribe_in(&search, window, |ws, _, _: &InputEvent, _, cx| {
            ws.graph_search(cx);
        })
        .detach();
        let edit = cx.new(|cx| InputState::new(window, cx).placeholder("What it does, in a line"));
        cx.subscribe_in(&edit, window, |ws, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                ws.graph_save_edit(cx);
            }
        })
        .detach();
        Self {
            project: None,
            overview: None,
            loading: false,
            file: None,
            node: None,
            hover: None,
            trees: false,
            calls: None,
            users: None,
            depth: TREE_DEPTH,
            history: Vec::new(),
            at: 0,
            closed: BTreeSet::new(),
            search,
            hits: (String::new(), Vec::new()),
            edit,
            editing: false,
            back: None,
            room: Default::default(),
            moves: 0,
            #[cfg(feature = "screenshot")]
            fake: None,
        }
    }

    /// The selected node of the focused file.
    pub fn picked(&self) -> Option<&dusk_protocol::project::GraphNode> {
        let name = self.node.as_deref()?;
        self.file
            .as_ref()?
            .nodes
            .iter()
            .find(|node| node.name == name)
    }
}

impl Workspace {
    /// Opens the graph of the selected project and reads it; another project's graph is
    /// forgotten first.
    pub fn open_graph(&mut self, cx: &mut Context<Self>) {
        if self.center != Center::Graph {
            self.graph.back = Some(self.center);
        }
        self.center = Center::Graph;
        if self.graph.project != self.project {
            let page = &mut self.graph;
            page.project = self.project.clone();
            page.overview = None;
            page.file = None;
            page.node = None;
            page.history.clear();
            page.at = 0;
            page.calls = None;
            page.users = None;
            page.hits = Default::default();
        }
        self.graph_reload(cx);
        cx.notify();
    }

    pub fn close_graph(&mut self, cx: &mut Context<Self>) {
        if self.center == Center::Graph {
            self.center = self.graph.back.take().unwrap_or(Center::Chat);
            cx.notify();
        }
    }

    /// Reads the whole again, and the focused file with it: an agent may have written
    /// since.
    pub fn graph_reload(&mut self, cx: &mut Context<Self>) {
        #[cfg(feature = "screenshot")]
        if self.graph.fake.is_some() {
            return;
        }
        let Some(id) = self.graph.project.clone() else {
            return;
        };
        self.graph.loading = true;
        let asked = id.clone();
        self.core.call(
            cx,
            move |client| async move { client.projects().graph(&asked).await },
            move |ws, result, cx| {
                if ws.graph.project.as_deref() != Some(id.as_str()) {
                    return;
                }
                ws.graph.loading = false;
                match result {
                    Ok(overview) => ws.graph.overview = Some(overview),
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
        if let Some(place) = self.graph.history.get(self.graph.at).cloned() {
            self.graph_show(place, cx);
        }
    }

    /// Makes `path` the focus with `node` selected, as a new step of the walk.
    pub fn graph_focus(&mut self, path: String, node: Option<String>, cx: &mut Context<Self>) {
        let place = Place { path, node };
        let page = &mut self.graph;
        if page.history.get(page.at) != Some(&place) {
            // A step taken after going back drops what was ahead.
            page.history
                .truncate(page.at + usize::from(!page.history.is_empty()));
            page.history.push(place.clone());
            page.at = page.history.len() - 1;
        }
        self.graph_show(place, cx);
    }

    /// Back or Forward along the walk.
    pub fn graph_step(&mut self, back: bool, cx: &mut Context<Self>) {
        let page = &mut self.graph;
        let at = match back {
            true if page.at > 0 => page.at - 1,
            false if page.at + 1 < page.history.len() => page.at + 1,
            _ => return,
        };
        page.at = at;
        let place = page.history[at].clone();
        self.graph_show(place, cx);
    }

    /// Selects a node of the focused file (none for the file); the walk's place keeps it.
    pub fn graph_pick(&mut self, node: Option<String>, cx: &mut Context<Self>) {
        let page = &mut self.graph;
        page.node = node.clone();
        page.editing = false;
        if let Some(place) = page.history.get_mut(page.at) {
            place.node = node;
        }
        self.graph_trees(cx);
        cx.notify();
    }

    /// Reads the file of `place` and shows it.
    fn graph_show(&mut self, place: Place, cx: &mut Context<Self>) {
        self.graph.editing = false;
        self.graph.hover = None;
        #[cfg(feature = "screenshot")]
        if let Some(files) = &self.graph.fake {
            let file = crate::dev::graph::file(files, &place.path);
            self.graph_shown(place, file, cx);
            return;
        }
        let Some(id) = self.graph.project.clone() else {
            return;
        };
        let path = place.path.clone();
        self.core.call(
            cx,
            move |client| async move { client.projects().graph_file(&id, &path).await },
            move |ws, result, cx| {
                // A step taken since is not this one's answer.
                if ws.graph.history.get(ws.graph.at) != Some(&place) {
                    return;
                }
                match result {
                    Ok(file) => ws.graph_shown(place, file, cx),
                    Err(error) => ws.fail(error, cx),
                }
            },
        );
    }

    fn graph_shown(&mut self, place: Place, file: Option<GraphFile>, cx: &mut Context<Self>) {
        let page = &mut self.graph;
        let moved = page.file.as_ref().map(|file| file.path.as_str()) != Some(&place.path);
        page.node = place.node.filter(|name| {
            file.as_ref()
                .is_some_and(|file| file.nodes.iter().any(|n| n.name == *name))
        });
        page.file = file;
        if moved {
            page.moves += 1;
            page.calls = None;
            page.users = None;
            page.depth = TREE_DEPTH;
        }
        self.graph_trees(cx);
        cx.notify();
    }

    /// Reads both trees of the selection, while the trees show.
    pub fn graph_trees(&mut self, cx: &mut Context<Self>) {
        if !self.graph.trees {
            return;
        }
        let Some(path) = self.graph.file.as_ref().map(|file| file.path.clone()) else {
            return;
        };
        let (node, depth) = (self.graph.node.clone(), self.graph.depth);
        #[cfg(feature = "screenshot")]
        if let Some(files) = &self.graph.fake {
            let tree =
                |callers| crate::dev::graph::tree(files, &path, node.as_deref(), callers, depth);
            (self.graph.calls, self.graph.users) = (Some(tree(false)), Some(tree(true)));
            return;
        }
        let Some(id) = self.graph.project.clone() else {
            return;
        };
        let place = Place {
            path: path.clone(),
            node: node.clone(),
        };
        self.core.call(
            cx,
            move |client| async move {
                let projects = client.projects();
                let node = node.as_deref();
                let calls = projects.graph_tree(&id, &path, node, false, depth).await?;
                let users = projects.graph_tree(&id, &path, node, true, depth).await?;
                Ok((calls, users))
            },
            move |ws, result, cx| {
                let page = &mut ws.graph;
                let shown = page.file.as_ref().map(|file| file.path.as_str());
                if shown != Some(place.path.as_str()) || page.node != place.node {
                    return;
                }
                match result {
                    Ok((calls, users)) => (page.calls, page.users) = (Some(calls), Some(users)),
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
    }

    /// Writes the user's correction to the record of `path`; the answer is that file,
    /// shown when it is the focus, and the focus is read again when it is another's.
    pub fn graph_fix(&mut self, path: String, fix: GraphFix, cx: &mut Context<Self>) {
        self.graph.editing = false;
        #[cfg(feature = "screenshot")]
        if self.graph.fake.is_some() {
            return;
        }
        let Some(id) = self.graph.project.clone() else {
            return;
        };
        let asked = path.clone();
        self.core.call(
            cx,
            move |client| async move { client.projects().graph_fix(&id, &asked, fix).await },
            move |ws, result, cx| match result {
                Ok(file) => {
                    let focused = ws.graph.file.as_ref().map(|file| file.path.clone());
                    if focused.as_deref() == Some(path.as_str()) {
                        ws.graph.file = Some(file);
                        ws.graph_trees(cx);
                    } else if let Some(place) = ws.graph.history.get(ws.graph.at).cloned() {
                        ws.graph_show(place, cx);
                    }
                    cx.notify();
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// Saves the description being corrected: the node's, or the file's.
    pub fn graph_save_edit(&mut self, cx: &mut Context<Self>) {
        if !self.graph.editing {
            return;
        }
        let text = self.graph.edit.read(cx).value().trim().to_owned();
        let Some(path) = self.graph.file.as_ref().map(|file| file.path.clone()) else {
            return;
        };
        let fix = match self.graph.node.clone() {
            Some(name) => GraphFix::Node { name, text },
            None => GraphFix::Summary { text },
        };
        self.graph_fix(path, fix, cx);
    }

    /// Asks the core for the nodes that hold the search text; paths are matched here.
    fn graph_search(&mut self, cx: &mut Context<Self>) {
        let text = self.graph.search.read(cx).value().trim().to_owned();
        cx.notify();
        if text.chars().count() < 2 {
            self.graph.hits = (text, Vec::new());
            return;
        }
        #[cfg(feature = "screenshot")]
        if self.graph.fake.is_some() {
            return;
        }
        let Some(id) = self.graph.project.clone() else {
            return;
        };
        let asked = text.clone();
        self.core.call(
            cx,
            move |client| async move { client.projects().graph_find(&id, &asked).await },
            move |ws, result, cx| {
                // An answer to an older text is dropped.
                if ws.graph.search.read(cx).value().trim() != text {
                    return;
                }
                if let Ok(hits) = result {
                    ws.graph.hits = (text, hits);
                    cx.notify();
                }
            },
        );
    }

    /// Has the agent describe the project: `/graph` with `argument`, sent to the shown
    /// chat when it is this project's, else to a new chat of the project.
    pub fn graph_describe(&mut self, argument: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.selected_project().cloned() else {
            return;
        };
        let dir = project.dir.to_string_lossy().into_owned();
        let here = self.shown.as_ref().is_some_and(|id| {
            self.threads
                .iter()
                .any(|thread| thread.id == *id && thread.project.as_deref() == Some(dir.as_str()))
        });
        if here {
            self.center = Center::Chat;
        } else {
            self.new_chat(Some(&project.id), window, cx);
        }
        let text = format!("/graph {argument}");
        self.write_composer(text.trim(), window, cx);
        self.send(window, cx);
    }

    /// Opens the focused file in the viewer, at the selected node's line.
    pub fn graph_open_source(&mut self, cx: &mut Context<Self>) {
        let (Some(dir), Some(file)) = (self.project_dir(), self.graph.file.as_ref()) else {
            return;
        };
        let line = self.graph.picked().and_then(|node| node.line);
        self.open_file(dir.join(&file.path), line, cx);
    }
}
