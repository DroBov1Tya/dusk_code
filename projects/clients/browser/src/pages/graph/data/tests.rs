use super::*;
use dusk_protocol::project::{GraphNode, Reach};

fn link(path: Option<&str>, node: Option<&str>, to: &str) -> GraphLink {
    GraphLink {
        kind: "calls".into(),
        to: to.into(),
        path: path.map(str::to_owned),
        node: node.map(str::to_owned),
        stale: false,
    }
}

fn node(name: &str, kind: &str, out: Vec<GraphLink>) -> GraphNode {
    GraphNode {
        name: name.into(),
        kind: kind.into(),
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

fn file(nodes: Vec<GraphNode>, out: Vec<GraphLink>) -> GraphFile {
    GraphFile {
        path: "src/a.rs".into(),
        lines: 10,
        summary: String::new(),
        mark: GraphMark::Described,
        by_user: false,
        commit: None,
        recorded_at: None,
        nodes,
        out,
        used_by: Vec::new(),
    }
}

#[test]
fn edges_are_grouped_by_the_file_they_reach() {
    let file = file(
        vec![
            node("leaf", "constant", Vec::new()),
            node(
                "local",
                "function",
                vec![link(Some("src/a.rs"), Some("leaf"), "leaf")],
            ),
            node(
                "out",
                "method",
                vec![
                    link(Some("src/b.rs"), Some("load"), "b#load"),
                    link(Some("src/b.rs"), Some("save"), "b#save"),
                    link(Some("src/c.rs"), Some("run"), "c#run"),
                ],
            ),
            node(
                "twice",
                "function",
                vec![link(Some("src/b.rs"), Some("load"), "load")],
            ),
        ],
        // The file itself reaches c.rs as a whole.
        vec![link(Some("src/c.rs"), None, "src/c.rs")],
    );
    let focus = focus(&file);
    assert_eq!(focus.reached.len(), 2);
    assert_eq!(focus.reached[0].path.as_deref(), Some("src/b.rs"));
    assert_eq!(focus.reached[0].edges, 3);
    // A node reached twice is one cell.
    assert_eq!(
        focus.reached[0].nodes,
        vec![Some("load".to_owned()), Some("save".to_owned())]
    );
    assert_eq!(focus.reached[1].nodes, vec![Some("run".to_owned()), None]);
    assert_eq!(focus.reached[1].label(), "src/c.rs");
    let reach: Vec<Reach> = focus.cells.iter().map(|cell| cell.reach).collect();
    assert_eq!(reach, [Reach::Leaf, Reach::Local, Reach::Out, Reach::Out]);
    assert_eq!(focus.cells[0].group, group("constant"));
    assert_eq!(focus.cells[1].toward, None);
    // Two edges to b.rs against one to c.rs.
    assert_eq!(focus.cells[2].toward, Some(0));
    assert_eq!(focus.cells[3].toward, Some(0));
    assert_eq!(
        focus.edges,
        vec![
            Edge {
                from: 2,
                satellite: 0,
                to: 0
            },
            Edge {
                from: 2,
                satellite: 0,
                to: 1
            },
            Edge {
                from: 2,
                satellite: 1,
                to: 0
            },
            Edge {
                from: 3,
                satellite: 0,
                to: 0
            },
        ]
    );
}

#[test]
fn names_in_no_file_form_one_satellite_with_a_cell_each() {
    let file = file(
        vec![node(
            "run",
            "function",
            vec![
                link(None, None, "serde_json::to_string"),
                link(None, None, "tokio::spawn"),
                link(None, Some("helper"), "helper"),
            ],
        )],
        Vec::new(),
    );
    let focus = focus(&file);
    assert_eq!(focus.reached.len(), 1);
    assert_eq!(focus.reached[0].path, None);
    assert_eq!(focus.reached[0].label(), NOT_IN_GRAPH);
    assert_eq!(focus.reached[0].nodes.len(), 3);
    assert_eq!(focus.cells[0].reach, Reach::Out);
    assert_eq!(focus.cells[0].toward, Some(0));
}

#[test]
fn the_busiest_satellites_are_kept_and_the_rest_folded() {
    let extra = 3;
    let mut out = Vec::new();
    for index in 0..MAX_SATELLITES + extra {
        // The file at `index` takes `index + 1` edges, so the first ones are the quietest.
        for call in 0..=index {
            out.push(link(
                Some(&format!("src/f{index}.rs")),
                Some(&format!("n{call}")),
                "x",
            ));
        }
    }
    let file = file(vec![node("wide", "function", out)], Vec::new());
    let focus = focus(&file);
    assert_eq!(focus.reached.len(), MAX_SATELLITES);
    assert_eq!(focus.folded.len(), extra);
    let last = MAX_SATELLITES + extra - 1;
    assert_eq!(focus.reached[0].path, Some(format!("src/f{last}.rs")));
    assert_eq!(focus.folded[extra - 1].path.as_deref(), Some("src/f0.rs"));
    // Faces the busiest; no edge leads to a folded file.
    assert_eq!(focus.cells[0].toward, Some(0));
    assert!(
        focus
            .edges
            .iter()
            .all(|edge| edge.satellite < MAX_SATELLITES)
    );
}

#[test]
fn a_node_whose_edges_reach_only_folded_files_faces_none() {
    let mut nodes = Vec::new();
    for index in 0..MAX_SATELLITES {
        let calls = (0..2)
            .map(|call| {
                link(
                    Some(&format!("src/f{index}.rs")),
                    Some(&format!("n{call}")),
                    "x",
                )
            })
            .collect();
        nodes.push(node(&format!("busy{index}"), "function", calls));
    }
    nodes.push(node(
        "quiet",
        "function",
        vec![link(Some("src/rare.rs"), Some("r"), "r")],
    ));
    let focus = focus(&file(nodes, Vec::new()));
    let quiet = focus.cells.last().copied();
    assert_eq!(quiet.map(|cell| cell.reach), Some(Reach::Out));
    assert_eq!(quiet.and_then(|cell| cell.toward), None);
    assert_eq!(focus.folded[0].path.as_deref(), Some("src/rare.rs"));
}

fn entry(path: &str, mark: GraphMark) -> GraphEntry {
    GraphEntry {
        path: path.into(),
        lines: 1,
        mark,
        nodes: 2,
    }
}

#[test]
fn the_file_list_names_each_folder_once_before_its_files() {
    let entries = [
        entry("src/b.rs", GraphMark::Stale),
        entry("README.md", GraphMark::Missing),
        entry("src/net/http.rs", GraphMark::Described),
        entry("src/a.rs", GraphMark::Described),
        entry("src/net/tcp.rs", GraphMark::Missing),
    ];
    let rows = file_tree(&entries);
    let drawn: Vec<(usize, &str, bool)> = rows
        .iter()
        .map(|row| (row.depth, row.path.as_str(), row.is_folder()))
        .collect();
    assert_eq!(
        drawn,
        [
            (0, "README.md", false),
            (0, "src", true),
            (1, "src/a.rs", false),
            (1, "src/b.rs", false),
            (1, "src/net", true),
            (2, "src/net/http.rs", false),
            (2, "src/net/tcp.rs", false),
        ]
    );
    assert_eq!(rows[3].mark, Some(GraphMark::Stale));
    assert_eq!(rows[4].name, "net");

    let closed = BTreeSet::from(["src/net".to_owned()]);
    let shown: Vec<&str> = visible(&rows, &closed)
        .iter()
        .map(|r| r.path.as_str())
        .collect();
    assert_eq!(
        shown,
        ["README.md", "src", "src/a.rs", "src/b.rs", "src/net"]
    );
    let closed = BTreeSet::from(["src".to_owned()]);
    let shown: Vec<&str> = visible(&rows, &closed)
        .iter()
        .map(|r| r.path.as_str())
        .collect();
    assert_eq!(shown, ["README.md", "src"]);
}

#[test]
fn a_long_name_is_cut_on_a_character() {
    assert_eq!(short("parse", 8), "parse");
    assert_eq!(short("décoder_les_trames", 6), "décode…");
    assert_eq!(glyph("trait"), "tr");
    assert_eq!(group("nonsense"), group("other"));
}

#[test]
fn a_satellite_is_named_by_its_file_and_folder() {
    let reached = |path: &str| Reached {
        path: Some(path.into()),
        nodes: Vec::new(),
        edges: 1,
    };
    assert_eq!(reached("src/store/mod.rs").label(), "store/mod.rs");
    assert_eq!(reached("lib.rs").label(), "lib.rs");
}
