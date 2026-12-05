//! The project graph panel rendered to text at the smallest split it is reasoned for and
//! at a common window, with what each level must show. With `DUSK_SHOTS` set to a
//! folder, each capture is also written there, to look at.

use dusk_protocol::project::{
    GraphBranch, GraphCommit, GraphEntry, GraphFile, GraphLink, GraphMark, GraphNode,
    GraphOverview, GraphTree,
};
use ratatui::{Terminal, backend::TestBackend};

use crate::app::{App, FileFocus, GraphLevel, GraphView, Panel, UsersFocus, test_app};

const SIZES: [(u16, u16); 2] = [(40, 12), (100, 30)];

fn render(app: &mut App, (width, height): (u16, u16), name: &str) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    terminal
        .draw(|frame| crate::ui::windows::panels::draw(frame, frame.area(), app))
        .expect("draw");
    let buffer = terminal.backend().buffer();
    let text = (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n");
    if let Ok(dir) = std::env::var("DUSK_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}-{width}x{height}.txt"));
        std::fs::write(&path, &text).expect("write the capture");
    }
    text
}

fn link(path: Option<&str>, node: &str) -> GraphLink {
    GraphLink {
        kind: "calls".into(),
        to: node.into(),
        path: path.map(str::to_owned),
        node: Some(node.into()),
        stale: false,
    }
}

fn node(name: &str, line: u32, out: Vec<GraphLink>) -> GraphNode {
    GraphNode {
        name: name.into(),
        kind: "function".into(),
        line: Some(line),
        end_line: None,
        summary: format!("What {name} does."),
        tags: Vec::new(),
        stale: false,
        by_user: false,
        out,
        used_by: Vec::new(),
    }
}

/// Two leaves and one node that calls out to another file and to a name no file holds.
fn parse_file() -> GraphFile {
    GraphFile {
        path: "src/parse.rs".into(),
        lines: 120,
        summary: "Reads the config.".into(),
        mark: GraphMark::Stale,
        by_user: false,
        commit: Some(GraphCommit {
            sha: "1a2b3c4d5e6f".into(),
            time_ms: 0,
            dirty: false,
        }),
        recorded_at: None,
        nodes: vec![
            node("trim", 3, Vec::new()),
            node("split", 9, Vec::new()),
            node(
                "parse",
                20,
                vec![link(Some("src/load.rs"), "load"), link(None, "decode")],
            ),
        ],
        out: Vec::new(),
        used_by: Vec::new(),
    }
}

fn overview() -> GraphOverview {
    let entry = |path: &str, mark| GraphEntry {
        path: path.into(),
        lines: 100,
        mark,
        nodes: 3,
    };
    GraphOverview {
        commit: Some(GraphCommit {
            sha: "1a2b3c4d5e6f".into(),
            time_ms: 0,
            dirty: false,
        }),
        files: vec![
            entry("src/load.rs", GraphMark::Described),
            entry("src/parse.rs", GraphMark::Stale),
            entry("src/main.rs", GraphMark::Missing),
        ],
        described: 2,
        stale: 1,
    }
}

fn graph(level: GraphLevel, overview: GraphOverview) -> App {
    let mut app = test_app();
    let mut view = GraphView {
        project: Some(("a".into(), "shop".into())),
        overview: Some(overview),
        level,
        ..GraphView::default()
    };
    view.history.push(GraphLevel::Files);
    app.panel = Some(Panel::Graph(Box::new(view)));
    app
}

#[test]
fn a_file_shows_its_leaves_and_where_its_nodes_call_out() {
    let focus = FileFocus::new(parse_file(), None);
    let mut app = graph(GraphLevel::File(focus), overview());
    let shown = render(&mut app, (100, 30), "graph-file");
    assert!(shown.contains("built from 1a2b3c4d"), "{shown}");
    assert!(shown.contains("at 1a2b3c4d"), "{shown}");
    assert!(heading(&shown, "leaf"), "{shown}");
    assert!(heading(&shown, "calls out \u{2192}"), "{shown}");
    assert!(shown.contains("calls src/load.rs#load"), "{shown}");
    assert!(shown.contains("decode (not in the graph)"), "{shown}");

    // The small split shows one level; the chosen row scrolls into view.
    let mut app = graph(GraphLevel::File(focus_on(None)), overview());
    let shown = render(&mut app, (40, 12), "graph-file");
    assert!(heading(&shown, "leaf"), "{shown}");
    assert!(shown.contains("2/3 files \u{b7} 1 stale"), "{shown}");
    let mut app = graph(GraphLevel::File(focus_on(Some("parse"))), overview());
    let shown = render(&mut app, (40, 12), "graph-target");
    assert!(heading(&shown, "calls out \u{2192}"), "{shown}");
    assert!(shown.contains("calls src/load.rs#load"), "{shown}");
}

/// Whether a line holds `text` alone, inside the window's edges or not.
fn heading(shown: &str, text: &str) -> bool {
    shown
        .lines()
        .any(|line| line.trim_matches(|c| c == ' ' || c == '\u{2502}') == text)
}

/// The file with the row after `node` chosen: its first target.
fn focus_on(node: Option<&str>) -> FileFocus {
    let mut focus = FileFocus::new(parse_file(), node);
    if node.is_some() {
        focus.selected += 1;
    }
    focus
}

#[test]
fn the_file_list_shows_the_headline_and_a_mark_per_file() {
    for size in SIZES {
        let mut app = graph(GraphLevel::Files, overview());
        if let Some(Panel::Graph(view)) = &mut app.panel {
            view.history.clear();
        }
        let shown = render(&mut app, size, "graph-files");
        assert!(shown.contains("shop"), "{shown}");
        assert!(shown.contains("src/parse.rs"), "{shown}");
        match size.0 >= 100 {
            true => assert!(
                shown.contains("built from 1a2b3c4d \u{b7} 2/3 files \u{b7} 1 stale"),
                "{shown}"
            ),
            false => assert!(shown.contains("2/3 files \u{b7} 1 stale"), "{shown}"),
        }
    }
}

#[test]
fn an_empty_graph_says_how_to_start_it() {
    for size in SIZES {
        let mut app = graph(GraphLevel::Files, GraphOverview::default());
        let shown = render(&mut app, size, "graph-empty");
        assert!(shown.contains("No file is described yet"), "{shown}");
        if size.0 >= 100 {
            assert!(shown.contains("/graph starts it"), "{shown}");
        }
    }
}

#[test]
fn who_uses_a_node_is_drawn_as_an_indented_tree() {
    let branch = |depth, path: &str, node: &str, seen| GraphBranch {
        depth,
        path: Some(path.into()),
        node: Some(node.into()),
        kind: if depth == 0 {
            String::new()
        } else {
            "calls".into()
        },
        seen,
    };
    let tree = GraphTree {
        rows: vec![
            branch(0, "src/load.rs", "load", false),
            branch(1, "src/parse.rs", "parse", false),
            branch(2, "src/main.rs", "main", false),
            branch(2, "src/load.rs", "load", true),
        ],
        more: true,
    };
    for size in SIZES {
        let focus = UsersFocus {
            path: "src/load.rs".into(),
            node: Some("load".into()),
            tree: tree.clone(),
            selected: 0,
        };
        let mut app = graph(GraphLevel::Users(focus), overview());
        let shown = render(&mut app, size, "graph-users");
        assert!(shown.contains("who uses"), "{shown}");
        assert!(shown.contains("   calls src/parse.rs#parse"), "{shown}");
        if size.0 >= 100 {
            assert!(shown.contains("     calls src/main.rs#main"), "{shown}");
            assert!(shown.contains("repeated"), "{shown}");
            assert!(shown.contains("More levels exist"), "{shown}");
        }
    }
}
