use super::*;

const P: &str = "/work/p";
const H1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const H2: &str = "2222222222222222222222222222222222222222222222222222222222222222";

async fn state() -> State {
    let state = State::in_memory().await.unwrap();
    state.create_project("p", "p", "", P).await.unwrap();
    state
}

fn file(path: &str, lines: u64, hash: &str) -> WalkedFile {
    WalkedFile {
        path: path.into(),
        lines,
        bytes: lines * 10,
        hash: hash.into(),
        modified_ms: 1,
    }
}

fn node(name: &str, kind: NodeKind) -> NewNode {
    NewNode {
        name: name.into(),
        kind,
        line: Some(1),
        end_line: Some(2),
        summary: format!("{name} does it"),
        tags: Vec::new(),
    }
}

fn edge(from: Option<&str>, to: &str, kind: EdgeKind) -> NewEdge {
    NewEdge {
        from: from.map(str::to_owned),
        to: to.into(),
        kind,
    }
}

const AGENT: Author<'static> = Author {
    thread: Some("t1"),
    by_user: false,
};
const USER: Author<'static> = Author {
    thread: Some("t1"),
    by_user: true,
};

#[tokio::test]
async fn a_walk_is_stored_and_facts_go_stale_when_the_file_changes() {
    let state = state().await;
    state
        .graph_update(P, &[file("src/a.rs", 10, H1), file("src/b.rs", 5, H1)], &[])
        .await
        .unwrap();
    let record = Record {
        commit: None,
        summary: Some("Parses input.".into()),
        nodes: vec![node("parse", NodeKind::Function)],
        edges: vec![edge(Some("parse"), "src/b.rs", EdgeKind::Imports)],
    };
    state
        .graph_record(P, "src/a.rs", H1, &record, AGENT)
        .await
        .unwrap();
    let map = state.graph_map(P, Some("src")).await.unwrap();
    assert_eq!(map.len(), 2);
    assert_eq!((map[0].lines, map[0].stale), (10, false));
    assert_eq!(map[0].summary, "Parses input.");

    // The file changed: its facts are kept and marked, never dropped by a walk.
    state
        .graph_update(P, &[file("src/a.rs", 12, H2)], &[])
        .await
        .unwrap();
    let map = state.graph_map(P, None).await.unwrap();
    assert!(map[0].stale);
    let nodes = state.graph_file_nodes(P, "src/a.rs", 10).await.unwrap();
    assert_eq!(nodes.len(), 1);
    assert!(nodes[0].stale);
    let edges = state
        .graph_edges_from(P, "src/a.rs", None, 10)
        .await
        .unwrap();
    assert!(edges[0].stale);

    // A file that is gone takes its facts along.
    state
        .graph_update(P, &[], &["src/a.rs".into()])
        .await
        .unwrap();
    assert!(state.graph_file(P, "src/a.rs").await.unwrap().is_none());
    let edges: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM graph_edges")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(edges, 0);
}

#[tokio::test]
async fn a_new_record_replaces_stale_agent_facts_and_keeps_the_users() {
    let state = state().await;
    state
        .graph_update(P, &[file("a.rs", 3, H1)], &[])
        .await
        .unwrap();
    let first = Record {
        commit: None,
        summary: None,
        nodes: vec![
            node("old", NodeKind::Function),
            node("kept", NodeKind::Type),
        ],
        edges: vec![],
    };
    state
        .graph_record(P, "a.rs", H1, &first, AGENT)
        .await
        .unwrap();
    // The user says `kept` does something else; that is fresh at H1.
    let fixed = state
        .graph_fix(
            P,
            "a.rs",
            H1,
            &FixTarget::Node {
                name: "kept".into(),
                kind: None,
            },
            Some("what the user said"),
            USER,
        )
        .await
        .unwrap();
    assert!(fixed);
    // An agent recording again at H1 does not overwrite the user's words.
    let again = Record {
        commit: None,
        nodes: vec![node("kept", NodeKind::Type)],
        ..Record::default()
    };
    let done = state
        .graph_record(P, "a.rs", H1, &again, AGENT)
        .await
        .unwrap();
    assert_eq!(done.kept, 1);
    let nodes = state.graph_file_nodes(P, "a.rs", 10).await.unwrap();
    let kept = nodes.iter().find(|node| node.name == "kept").unwrap();
    assert_eq!(kept.summary, "what the user said");
    assert!(kept.by_user);

    // The file changes; a record of it replaces the agent's stale node only.
    state
        .graph_update(P, &[file("a.rs", 4, H2)], &[])
        .await
        .unwrap();
    let after = Record {
        commit: None,
        nodes: vec![node("new", NodeKind::Function)],
        ..Record::default()
    };
    let done = state
        .graph_record(P, "a.rs", H2, &after, AGENT)
        .await
        .unwrap();
    assert_eq!(done.replaced, 1);
    let mut names: Vec<String> = state
        .graph_file_nodes(P, "a.rs", 10)
        .await
        .unwrap()
        .into_iter()
        .map(|node| node.name)
        .collect();
    names.sort();
    assert_eq!(names, ["kept", "new"]);
}

#[tokio::test]
async fn untrusted_records_are_refused_whole() {
    let state = state().await;
    state
        .graph_update(P, &[file("a.rs", 3, H1), file("big.bin", 0, "")], &[])
        .await
        .unwrap();
    let long = "x".repeat(401);
    let bad = [
        Record {
            summary: Some(long),
            ..Record::default()
        },
        Record {
            summary: Some("a\u{1b}[31m".into()),
            ..Record::default()
        },
        Record {
            nodes: vec![NewNode {
                name: " ".into(),
                ..node("x", NodeKind::Other)
            }],
            ..Record::default()
        },
        Record {
            nodes: vec![NewNode {
                name: "n".repeat(129),
                ..node("x", NodeKind::Other)
            }],
            ..Record::default()
        },
        Record {
            nodes: vec![NewNode {
                line: Some(9),
                end_line: Some(3),
                ..node("x", NodeKind::Other)
            }],
            ..Record::default()
        },
        Record {
            nodes: vec![NewNode {
                line: Some(0),
                ..node("x", NodeKind::Other)
            }],
            ..Record::default()
        },
        // An edge must start at a node of this file.
        Record {
            edges: vec![edge(Some("nowhere"), "b", EdgeKind::Calls)],
            ..Record::default()
        },
    ];
    for record in &bad {
        assert!(
            state
                .graph_record(P, "a.rs", H1, record, AGENT)
                .await
                .is_err(),
            "{record:?}"
        );
    }
    // Nothing of a refused record was written, a good one in the same call or not.
    let mixed = Record {
        commit: None,
        summary: Some("fine".into()),
        nodes: vec![node("ok", NodeKind::Function)],
        edges: vec![edge(Some("missing"), "b", EdgeKind::Calls)],
    };
    assert!(
        state
            .graph_record(P, "a.rs", H1, &mixed, AGENT)
            .await
            .is_err()
    );
    assert!(
        state
            .graph_file_nodes(P, "a.rs", 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        state.graph_file(P, "a.rs").await.unwrap().unwrap().summary,
        ""
    );
    // A hash that is not the stored one, a file not walked, a file not hashed.
    let record = Record {
        commit: None,
        summary: Some("s".into()),
        ..Record::default()
    };
    assert!(
        state
            .graph_record(P, "a.rs", H2, &record, AGENT)
            .await
            .is_err()
    );
    assert!(
        state
            .graph_record(P, "none.rs", H1, &record, AGENT)
            .await
            .is_err()
    );
    assert!(
        state
            .graph_record(P, "big.bin", "", &record, AGENT)
            .await
            .is_err()
    );
    // Another project's file is not this one's.
    assert!(
        state
            .graph_record("/work/q", "a.rs", H1, &record, AGENT)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_file_holds_a_bounded_number_of_facts() {
    let state = state().await;
    state
        .graph_update(P, &[file("a.rs", 3, H1)], &[])
        .await
        .unwrap();
    let too_many = Record {
        commit: None,
        nodes: (0..=facts::MAX_FILE_NODES)
            .map(|n| node(&format!("n{n}"), NodeKind::Function))
            .collect(),
        ..Record::default()
    };
    assert!(
        state
            .graph_record(P, "a.rs", H1, &too_many, AGENT)
            .await
            .is_err()
    );
    assert!(
        state
            .graph_file_nodes(P, "a.rs", 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn edges_resolve_by_name_path_and_path_name_and_impact_goes_two_hops() {
    let state = state().await;
    let files = ["core.rs", "api.rs", "web.rs", "tests.rs", "far.rs"].map(|p| file(p, 1, H1));
    state.graph_update(P, &files, &[]).await.unwrap();
    let core = Record {
        commit: None,
        nodes: vec![node("Engine", NodeKind::Type)],
        ..Record::default()
    };
    state
        .graph_record(P, "core.rs", H1, &core, AGENT)
        .await
        .unwrap();
    let api = Record {
        commit: None,
        nodes: vec![node("serve", NodeKind::Function)],
        edges: vec![edge(Some("serve"), "Engine", EdgeKind::Uses)],
        ..Record::default()
    };
    state
        .graph_record(P, "api.rs", H1, &api, AGENT)
        .await
        .unwrap();
    let tests = Record {
        commit: None,
        edges: vec![edge(None, "core.rs#Engine", EdgeKind::Covers)],
        ..Record::default()
    };
    state
        .graph_record(P, "tests.rs", H1, &tests, AGENT)
        .await
        .unwrap();
    let web = Record {
        commit: None,
        edges: vec![edge(None, "api.rs", EdgeKind::Imports)],
        ..Record::default()
    };
    state
        .graph_record(P, "web.rs", H1, &web, AGENT)
        .await
        .unwrap();
    let far = Record {
        commit: None,
        edges: vec![edge(None, "web.rs", EdgeKind::Imports)],
        ..Record::default()
    };
    state
        .graph_record(P, "far.rs", H1, &far, AGENT)
        .await
        .unwrap();

    let into = state.graph_edges_into_file(P, "core.rs", 10).await.unwrap();
    let from: Vec<&str> = into.iter().map(|edge| edge.path.as_str()).collect();
    assert_eq!(from, ["api.rs", "tests.rs"]);
    let into = state
        .graph_edges_into_node(P, "core.rs", "Engine", 10)
        .await
        .unwrap();
    assert_eq!(into.len(), 2);
    assert_eq!(into[0].from.as_deref(), Some("serve"));

    let impact = state
        .graph_impact(P, &["core.rs".into()], 10)
        .await
        .unwrap();
    let got: Vec<(&str, u8)> = impact
        .iter()
        .map(|file| (file.path.as_str(), file.hops))
        .collect();
    assert_eq!(got, [("api.rs", 1), ("tests.rs", 1), ("web.rs", 2)]);
    let capped = state.graph_impact(P, &["core.rs".into()], 1).await.unwrap();
    assert_eq!(capped.len(), 1);

    let found = state.graph_find(P, "engine", 10).await.unwrap();
    assert!(matches!(&found[..], [Found::Node(node)] if node.name == "Engine"));
    // `%` and `_` are text, not wildcards.
    assert!(state.graph_find(P, "%", 10).await.unwrap().is_empty());
}

#[tokio::test]
async fn fix_edits_or_deletes_one_fact() {
    let state = state().await;
    state
        .graph_update(P, &[file("a.rs", 3, H1)], &[])
        .await
        .unwrap();
    let record = Record {
        commit: None,
        summary: Some("wrong".into()),
        nodes: vec![node("f", NodeKind::Function), node("f", NodeKind::Test)],
        edges: vec![edge(None, "b.rs", EdgeKind::Imports)],
    };
    state
        .graph_record(P, "a.rs", H1, &record, AGENT)
        .await
        .unwrap();
    let summary = FixTarget::Summary;
    assert!(
        state
            .graph_fix(P, "a.rs", H1, &summary, Some("right"), USER)
            .await
            .unwrap()
    );
    let file = state.graph_file(P, "a.rs").await.unwrap().unwrap();
    assert_eq!((file.summary.as_str(), file.by_user), ("right", true));
    // Two nodes share the name: the kind picks one.
    let both = FixTarget::Node {
        name: "f".into(),
        kind: None,
    };
    assert!(
        state
            .graph_fix(P, "a.rs", H1, &both, None, USER)
            .await
            .is_err()
    );
    let test = FixTarget::Node {
        name: "f".into(),
        kind: Some(NodeKind::Test),
    };
    assert!(
        state
            .graph_fix(P, "a.rs", H1, &test, None, USER)
            .await
            .unwrap()
    );
    assert_eq!(
        state.graph_file_nodes(P, "a.rs", 10).await.unwrap().len(),
        1
    );
    let edge = FixTarget::Edge {
        from: None,
        to: "b.rs".into(),
        kind: EdgeKind::Imports,
    };
    assert!(
        state
            .graph_fix(P, "a.rs", H1, &edge, Some("x"), USER)
            .await
            .is_err()
    );
    assert!(
        state
            .graph_fix(P, "a.rs", H1, &edge, None, USER)
            .await
            .unwrap()
    );
    assert!(
        !state
            .graph_fix(P, "a.rs", H1, &edge, None, USER)
            .await
            .unwrap()
    );
    assert!(
        !state
            .graph_fix(P, "zz.rs", H1, &summary, None, USER)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn a_project_moved_to_another_folder_forgets_its_graph() {
    let state = state().await;
    state
        .graph_update(P, &[file("a.rs", 3, H1)], &[])
        .await
        .unwrap();
    assert!(
        state
            .update_project("p", "p", "", "/work/other")
            .await
            .unwrap()
    );
    assert!(
        state
            .graph_map("/work/other", None)
            .await
            .unwrap()
            .is_empty()
    );
    state
        .graph_update("/work/other", &[file("a.rs", 3, H1)], &[])
        .await
        .unwrap();
    state.remove_project("p").await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM graph_files")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

/// Three files: `a.rs` (parse is a leaf, load calls parse and b's open, main calls
/// load), `b.rs` (open calls a's load back: a cycle) and `c.rs` (run calls b's open).
async fn linked() -> State {
    let state = state().await;
    state
        .graph_update(
            P,
            &[
                file("src/a.rs", 10, H1),
                file("src/b.rs", 5, H1),
                file("src/c.rs", 5, H1),
            ],
            &[],
        )
        .await
        .unwrap();
    let a = Record {
        summary: Some("Loads input.".into()),
        nodes: vec![
            node("parse", NodeKind::Function),
            node("load", NodeKind::Function),
            node("main", NodeKind::Function),
        ],
        edges: vec![
            edge(Some("load"), "parse", EdgeKind::Calls),
            edge(Some("load"), "src/b.rs#open", EdgeKind::Calls),
            edge(Some("load"), "Config", EdgeKind::Reads),
            edge(Some("main"), "load", EdgeKind::Calls),
            edge(Some("parse"), "parse", EdgeKind::Calls),
        ],
        commit: None,
    };
    state
        .graph_record(P, "src/a.rs", H1, &a, AGENT)
        .await
        .unwrap();
    let b = Record {
        summary: Some("Opens files.".into()),
        nodes: vec![node("open", NodeKind::Function)],
        // By its bare name: `load` is in one other file only.
        edges: vec![edge(Some("open"), "load", EdgeKind::Calls)],
        commit: None,
    };
    state
        .graph_record(P, "src/b.rs", H1, &b, AGENT)
        .await
        .unwrap();
    let c = Record {
        summary: None,
        nodes: vec![node("run", NodeKind::Function)],
        edges: vec![edge(Some("run"), "src/b.rs#open", EdgeKind::Calls)],
        commit: None,
    };
    state
        .graph_record(P, "src/c.rs", H1, &c, AGENT)
        .await
        .unwrap();
    state
}

#[tokio::test]
async fn a_file_splits_into_leaves_and_nodes_that_call_out() {
    use dusk_protocol::project::Reach;
    let state = linked().await;
    let focus = state.graph_focus(P, "src/a.rs").await.unwrap().unwrap();
    let reach = |name: &str| {
        focus
            .nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap()
            .reach("src/a.rs")
    };
    // A node that only calls itself is still a leaf.
    assert_eq!(reach("parse"), Reach::Leaf);
    assert_eq!(reach("main"), Reach::Local);
    assert_eq!(reach("load"), Reach::Out);
    let load = focus.nodes.iter().find(|node| node.name == "load").unwrap();
    let targets: Vec<(Option<&str>, Option<&str>)> = load
        .out
        .iter()
        .map(|link| (link.path.as_deref(), link.node.as_deref()))
        .collect();
    assert!(targets.contains(&(Some("src/a.rs"), Some("parse"))));
    assert!(targets.contains(&(Some("src/b.rs"), Some("open"))));
    // A name no file holds stays unresolved, and still leads out.
    assert!(targets.contains(&(None, Some("Config"))));
    // Who uses `load`: its own file's `main`, and `open` of the other file.
    let users: Vec<(Option<&str>, Option<&str>)> = load
        .used_by
        .iter()
        .map(|link| (link.path.as_deref(), link.node.as_deref()))
        .collect();
    assert!(
        users.contains(&(Some("src/a.rs"), Some("main"))),
        "{users:?}"
    );
    assert!(
        users.contains(&(Some("src/b.rs"), Some("open"))),
        "{users:?}"
    );
    assert!(state.graph_focus(P, "src/none.rs").await.unwrap().is_none());
}

#[tokio::test]
async fn who_uses_a_node_is_followed_through_a_cycle_once() {
    let state = linked().await;
    let open = Target::of("src/b.rs", Some("open"));
    let tree = state.graph_tree(P, &open, true, 6).await.unwrap();
    let rows: Vec<String> = tree
        .rows
        .iter()
        .map(|row| {
            format!(
                "{} {}#{}{}",
                row.depth,
                row.path.as_deref().unwrap_or("?"),
                row.node.as_deref().unwrap_or(""),
                if row.seen { " seen" } else { "" }
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            "0 src/b.rs#open",
            "1 src/a.rs#load",
            "2 src/a.rs#main",
            // `open` calls `load` back: shown, and not opened again.
            "2 src/b.rs#open seen",
            "1 src/c.rs#run",
        ]
    );
    assert!(!tree.more);
    // One level only: the tree says deeper callers exist.
    let shallow = state.graph_tree(P, &open, true, 1).await.unwrap();
    assert_eq!(shallow.rows.len(), 3);
    assert!(shallow.more);
    // What a node uses, downward, and how one reaches another.
    let down = state
        .graph_tree(P, &Target::of("src/c.rs", Some("run")), false, 2)
        .await
        .unwrap();
    let names: Vec<&str> = down
        .rows
        .iter()
        .map(|row| row.node.as_deref().unwrap_or(""))
        .collect();
    assert_eq!(names, ["run", "open", "load"]);
    let route = state
        .graph_route(
            P,
            &Target::of("src/c.rs", Some("run")),
            &Target::of("src/a.rs", Some("parse")),
            6,
        )
        .await
        .unwrap()
        .unwrap();
    let steps: Vec<String> = route.iter().map(|(step, _)| step.label()).collect();
    assert_eq!(
        steps,
        [
            "src/c.rs#run",
            "src/b.rs#open",
            "src/a.rs#load",
            "src/a.rs#parse"
        ]
    );
    assert!(
        state
            .graph_route(
                P,
                &Target::of("src/a.rs", Some("parse")),
                &Target::of("src/c.rs", Some("run")),
                6
            )
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_record_keeps_its_commit_and_the_whole_counts_what_went_stale() {
    use dusk_protocol::project::GraphMark;
    let state = linked().await;
    let stamped = Record {
        summary: Some("Runs it.".into()),
        commit: Some(Stamp {
            sha: "0123456789abcdef0123456789abcdef01234567".into(),
            time_ms: 1_700_000_000_000,
            dirty: true,
        }),
        ..Record::default()
    };
    state
        .graph_record(P, "src/c.rs", H1, &stamped, AGENT)
        .await
        .unwrap();
    state
        .graph_update(P, &[file("docs.md", 3, H1)], &[])
        .await
        .unwrap();
    let overview = state.graph_overview(P).await.unwrap();
    assert_eq!(
        (overview.files.len(), overview.described, overview.stale),
        (4, 3, 0)
    );
    let commit = overview.commit.unwrap();
    assert_eq!((commit.short(), commit.dirty), ("01234567", true));
    let file_commit = state.graph_focus(P, "src/c.rs").await.unwrap().unwrap();
    assert_eq!(file_commit.commit.unwrap().time_ms, 1_700_000_000_000);
    assert!(file_commit.recorded_at.is_some());

    // The file changes: its record is stale, and the whole says so.
    state
        .graph_update(P, &[file("src/a.rs", 12, H2)], &[])
        .await
        .unwrap();
    let overview = state.graph_overview(P).await.unwrap();
    assert_eq!((overview.described, overview.stale), (3, 1));
    let marks: Vec<(&str, GraphMark)> = overview
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.mark))
        .collect();
    assert_eq!(
        marks,
        [
            ("docs.md", GraphMark::Missing),
            ("src/a.rs", GraphMark::Stale),
            ("src/b.rs", GraphMark::Described),
            ("src/c.rs", GraphMark::Described),
        ]
    );
    // A record without a commit (outside a repository) is then the newest: no commit.
    state
        .graph_record(
            P,
            "docs.md",
            H1,
            &Record {
                summary: Some("Notes.".into()),
                ..Record::default()
            },
            AGENT,
        )
        .await
        .unwrap();
    assert!(state.graph_overview(P).await.unwrap().commit.is_none());
}

#[tokio::test]
async fn an_edge_the_user_removed_is_not_recorded_back_while_the_file_is_unchanged() {
    let state = linked().await;
    let edge_to_open = FixTarget::Edge {
        from: Some("load".into()),
        to: "src/b.rs#open".into(),
        kind: EdgeKind::Calls,
    };
    assert!(
        state
            .graph_fix(P, "src/a.rs", H1, &edge_to_open, None, USER)
            .await
            .unwrap()
    );
    let targets = |focus: &dusk_protocol::project::GraphFile| -> Vec<String> {
        let load = focus.nodes.iter().find(|node| node.name == "load").unwrap();
        load.out.iter().map(|link| link.to.clone()).collect()
    };
    let focus = state.graph_focus(P, "src/a.rs").await.unwrap().unwrap();
    assert!(!targets(&focus).contains(&"src/b.rs#open".to_owned()));
    // Nobody uses `open` through it any more.
    let open = state.graph_focus(P, "src/b.rs").await.unwrap().unwrap();
    assert!(
        open.nodes[0]
            .used_by
            .iter()
            .all(|link| link.path.as_deref() != Some("src/a.rs"))
    );

    let again = Record {
        edges: vec![edge(Some("load"), "src/b.rs#open", EdgeKind::Calls)],
        ..Record::default()
    };
    let done = state
        .graph_record(P, "src/a.rs", H1, &again, AGENT)
        .await
        .unwrap();
    assert_eq!((done.edges, done.kept), (0, 1));
    let focus = state.graph_focus(P, "src/a.rs").await.unwrap().unwrap();
    assert!(!targets(&focus).contains(&"src/b.rs#open".to_owned()));

    // The file changed: what the user said was about the old version.
    state
        .graph_update(P, &[file("src/a.rs", 11, H2)], &[])
        .await
        .unwrap();
    let again = Record {
        nodes: vec![node("load", NodeKind::Function)],
        edges: vec![edge(Some("load"), "src/b.rs#open", EdgeKind::Calls)],
        ..Record::default()
    };
    let done = state
        .graph_record(P, "src/a.rs", H2, &again, AGENT)
        .await
        .unwrap();
    assert_eq!((done.edges, done.kept), (1, 0));
    let focus = state.graph_focus(P, "src/a.rs").await.unwrap().unwrap();
    assert!(targets(&focus).contains(&"src/b.rs#open".to_owned()));
}

#[test]
fn the_kinds_and_tags_are_the_protocols() {
    use dusk_protocol::project::graph::{EDGE_KINDS, NODE_KINDS, TAGS};
    let nodes: Vec<&str> = NodeKind::ALL.into_iter().map(NodeKind::as_str).collect();
    assert_eq!(nodes, NODE_KINDS);
    let edges: Vec<&str> = EdgeKind::ALL.into_iter().map(EdgeKind::as_str).collect();
    assert_eq!(edges, EDGE_KINDS);
    // Words models write for a kind.
    assert_eq!(NodeKind::parse("Struct"), Some(NodeKind::Type));
    assert_eq!(NodeKind::parse("interface"), Some(NodeKind::Trait));
    assert_eq!(NodeKind::parse("virus"), None);
    assert_eq!(EdgeKind::parse("import"), Some(EdgeKind::Imports));
    assert_eq!(
        facts::stored_tags(&["ui".into(), "entry".into(), "ui".into(), "nope".into()]),
        "entry,ui"
    );
    assert!(TAGS.contains(&"deserialize"));
}

/// A view of more than one file reads the edges a page at a time: each as stored, with
/// where it leads resolved, the direction kept (`path`/`from` is where it starts), an
/// unknown name left without a file, a removed edge left out, and whole files a page.
#[tokio::test]
async fn the_edges_are_read_resolved_in_pages_of_whole_files() {
    let state = state().await;
    state
        .graph_update(
            P,
            &[
                file("a.rs", 3, H1),
                file("b.rs", 3, H1),
                file("c.rs", 3, H1),
            ],
            &[],
        )
        .await
        .unwrap();
    let record = |nodes: Vec<NewNode>, edges: Vec<NewEdge>| Record {
        commit: None,
        summary: Some("x".into()),
        nodes,
        edges,
    };
    let a = record(
        vec![
            node("run", NodeKind::Function),
            node("help", NodeKind::Function),
        ],
        vec![
            edge(Some("run"), "help", EdgeKind::Calls),
            edge(Some("run"), "b.rs#load", EdgeKind::Calls),
            edge(Some("run"), "tokio::spawn", EdgeKind::Calls),
            edge(None, "b.rs", EdgeKind::Imports),
        ],
    );
    let b = record(
        vec![node("load", NodeKind::Function)],
        // Back the other way: the two directions stay two edges.
        vec![edge(Some("load"), "a.rs#run", EdgeKind::Calls)],
    );
    state.graph_record(P, "a.rs", H1, &a, AGENT).await.unwrap();
    state.graph_record(P, "b.rs", H1, &b, AGENT).await.unwrap();
    let whole = state.graph_edges_page(P, None, 100).await.unwrap();
    assert_eq!(whole.next, None);
    let shown: Vec<String> = whole
        .edges
        .iter()
        .map(|edge| {
            format!(
                "{}#{} {} {}#{}",
                edge.path,
                edge.from.as_deref().unwrap_or("-"),
                edge.kind,
                edge.to_path.as_deref().unwrap_or("?"),
                edge.to_node.as_deref().unwrap_or("-"),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            "a.rs#- imports b.rs#-",
            "a.rs#run calls b.rs#load",
            "a.rs#run calls a.rs#help",
            "a.rs#run calls ?#tokio::spawn",
            "b.rs#load calls a.rs#run",
        ]
    );
    // A page ends with a file, however small the limit.
    let first = state.graph_edges_page(P, None, 1).await.unwrap();
    assert_eq!(first.edges.len(), 4);
    assert_eq!(first.next.as_deref(), Some("a.rs"));
    let second = state.graph_edges_page(P, Some("a.rs"), 1).await.unwrap();
    assert_eq!((second.edges.len(), second.next), (1, None));
    // What the user removed is not an edge any more.
    let removed = FixTarget::Edge {
        from: Some("load".into()),
        to: "a.rs#run".into(),
        kind: EdgeKind::Calls,
    };
    assert!(
        state
            .graph_fix(P, "b.rs", H1, &removed, None, USER)
            .await
            .unwrap()
    );
    let left = state.graph_edges_page(P, None, 100).await.unwrap();
    assert_eq!(left.edges.len(), 4);
    // A node recorded with no summary is counted on its file.
    sqlx::query("UPDATE graph_nodes SET summary = '' WHERE name = 'help'")
        .execute(&state.pool)
        .await
        .unwrap();
    let overview = state.graph_overview(P).await.unwrap();
    let bare: Vec<u32> = overview.files.iter().map(|file| file.bare).collect();
    assert_eq!(bare, [1, 0, 0]);
}
