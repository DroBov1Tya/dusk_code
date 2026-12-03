//! The made-up project: a small key-value server, its files and what they call.

use dusk_protocol::project::{GraphCommit, GraphFile, GraphLink, GraphMark, GraphNode};

/// Edges out: `(path, node, kind)`; a path of `""` is a name in no recorded file.
type Out = &'static [(&'static str, &'static str, &'static str)];

/// Nodes: name, kind, line, summary, tags, edges out.
type Nodes = &'static [(
    &'static str,
    &'static str,
    u32,
    &'static str,
    &'static [&'static str],
    Out,
)];

/// path, lines, mark, summary, nodes, the file's own edges out.
const GRAPH: &[(&str, u64, GraphMark, &str, Nodes, Out)] = &[
    ("Cargo.toml", 40, GraphMark::Missing, "", &[], &[]),
    ("README.md", 120, GraphMark::Missing, "", &[], &[]),
    (
        "src/main.rs",
        30,
        GraphMark::Described,
        "Starts the server from the command line.",
        &[(
            "main",
            "function",
            8,
            "Reads the config and runs the server until a signal.",
            &["entry"],
            &[
                ("src/config.rs", "load", "calls"),
                ("src/server/mod.rs", "start", "calls"),
                ("src/server/mod.rs", "Server", "uses"),
            ],
        )],
        &[],
    ),
    (
        "src/config.rs",
        90,
        GraphMark::Described,
        "The config file and its defaults.",
        &[
            (
                "Config",
                "type",
                6,
                "Every setting, with its default.",
                &["config"],
                &[],
            ),
            (
                "load",
                "function",
                30,
                "Reads the config file, or the defaults when there is none.",
                &["io", "deserialize"],
                &[
                    ("src/config.rs", "Config", "uses"),
                    ("", "toml::from_str", "calls"),
                ],
            ),
        ],
        &[],
    ),
    (
        "src/server/mod.rs",
        420,
        GraphMark::Described,
        "The server: binds the port, hands each request to the routes and keeps its counters.",
        &[
            (
                "Server",
                "type",
                12,
                "The running server: its listener, store and counters.",
                &[],
                &[],
            ),
            (
                "ServerError",
                "enum",
                30,
                "What can stop the server.",
                &[],
                &[],
            ),
            (
                "DEFAULT_PORT",
                "constant",
                44,
                "The port used when the config names none.",
                &["config"],
                &[],
            ),
            (
                "Health",
                "type",
                48,
                "What the health check answers.",
                &["serialize"],
                &[],
            ),
            (
                "new",
                "method",
                60,
                "A server over a config, not started yet.",
                &[],
                &[
                    ("src/server/mod.rs", "DEFAULT_PORT", "reads"),
                    ("src/server/mod.rs", "Server", "uses"),
                ],
            ),
            (
                "start",
                "method",
                80,
                "Opens the store, binds the port and serves until stopped.",
                &["entry", "network"],
                &[
                    ("src/server/routes.rs", "router", "calls"),
                    ("src/store/mod.rs", "open", "calls"),
                    ("src/server/mod.rs", "bind", "calls"),
                ],
            ),
            (
                "bind",
                "function",
                130,
                "Binds the listening socket.",
                &["network"],
                &[("src/net/http.rs", "listen", "calls")],
            ),
            (
                "handle",
                "method",
                160,
                "Checks a request's token and hands it to its route.",
                &["network"],
                &[
                    ("src/server/routes.rs", "dispatch", "calls"),
                    ("src/server/auth.rs", "check", "calls"),
                    ("src/server/mod.rs", "log_request", "calls"),
                ],
            ),
            (
                "log_request",
                "function",
                210,
                "Writes one line per request.",
                &["io"],
                &[("", "tracing::info", "calls")],
            ),
            (
                "status",
                "method",
                240,
                "The health check: counters and the store's size.",
                &[],
                &[
                    ("src/store/mod.rs", "stats", "calls"),
                    ("src/server/mod.rs", "Health", "uses"),
                ],
            ),
            (
                "shutdown",
                "method",
                280,
                "Stops taking requests and waits for those in flight.",
                &[],
                &[("src/server/mod.rs", "Server", "uses")],
            ),
            (
                "counters",
                "method",
                310,
                "Requests served and refused since the start.",
                &[],
                &[],
            ),
            (
                "tests",
                "test",
                340,
                "Starts a server on a free port and asks it for its health.",
                &["test"],
                &[
                    ("src/server/mod.rs", "new", "covers"),
                    ("src/server/mod.rs", "status", "covers"),
                ],
            ),
        ],
        &[("src/config.rs", "", "imports")],
    ),
    (
        "src/server/routes.rs",
        200,
        GraphMark::Described,
        "Which handler answers which path.",
        &[
            (
                "router",
                "function",
                10,
                "Builds the table of routes.",
                &[],
                &[],
            ),
            (
                "dispatch",
                "function",
                40,
                "Finds the route of a request and runs it.",
                &[],
                &[
                    ("src/store/mod.rs", "get", "calls"),
                    ("src/store/mod.rs", "put", "calls"),
                ],
            ),
        ],
        &[],
    ),
    (
        "src/server/auth.rs",
        80,
        GraphMark::Stale,
        "Bearer tokens and their check.",
        &[(
            "check",
            "function",
            12,
            "Compares the request's token with the configured one in constant time.",
            &["network"],
            &[],
        )],
        &[],
    ),
    (
        "src/store/mod.rs",
        260,
        GraphMark::Described,
        "The key-value store: a cache over files on disk.",
        &[
            (
                "open",
                "function",
                20,
                "Opens the store's folder, creating it.",
                &["storage", "io"],
                &[("src/store/disk.rs", "read_index", "calls")],
            ),
            (
                "get",
                "method",
                60,
                "A value, from the cache or the disk.",
                &["storage"],
                &[
                    ("src/store/cache.rs", "lookup", "calls"),
                    ("src/store/disk.rs", "read", "calls"),
                ],
            ),
            (
                "put",
                "method",
                100,
                "Writes a value through the cache to the disk.",
                &["storage"],
                &[
                    ("src/store/cache.rs", "insert", "calls"),
                    ("src/store/disk.rs", "write", "calls"),
                ],
            ),
            (
                "stats",
                "method",
                150,
                "How many keys and bytes the store holds.",
                &[],
                &[],
            ),
        ],
        &[],
    ),
    (
        "src/store/cache.rs",
        140,
        GraphMark::Described,
        "An LRU cache with expiry.",
        &[
            ("lookup", "method", 20, "A live entry, or none.", &[], &[]),
            (
                "insert",
                "method",
                50,
                "Adds an entry, dropping the oldest when full.",
                &[],
                &[],
            ),
        ],
        &[],
    ),
    (
        "src/store/disk.rs",
        180,
        GraphMark::Described,
        "Values as files, one per key.",
        &[
            (
                "read_index",
                "function",
                15,
                "Lists the keys on disk.",
                &["io"],
                &[],
            ),
            ("read", "function", 50, "Reads one value.", &["io"], &[]),
            (
                "write",
                "function",
                80,
                "Writes one value atomically.",
                &["io"],
                &[],
            ),
        ],
        &[],
    ),
    (
        "src/net/http.rs",
        150,
        GraphMark::Described,
        "The HTTP/1.1 listener.",
        &[(
            "listen",
            "function",
            20,
            "Accepts connections and parses requests.",
            &["network"],
            &[("", "tokio::net::TcpListener::bind", "calls")],
        )],
        &[],
    ),
    ("tests/server.rs", 90, GraphMark::Missing, "", &[], &[]),
];

fn link(own: &str, (path, node, kind): (&str, &str, &str)) -> GraphLink {
    let path = if path.is_empty() {
        None
    } else {
        Some(path.to_owned())
    };
    let to = match (&path, node.is_empty()) {
        (Some(p), _) if p == own => node.to_owned(),
        (Some(p), true) => p.clone(),
        (Some(p), false) => format!("{p}#{node}"),
        (None, _) => node.to_owned(),
    };
    GraphLink {
        kind: kind.into(),
        to,
        node: (!node.is_empty() && path.is_some()).then(|| node.to_owned()),
        path,
        stale: false,
    }
}

pub(super) fn commit() -> GraphCommit {
    GraphCommit {
        sha: "3f9c2a71d04be8e5".into(),
        time_ms: 0,
        dirty: false,
    }
}

pub(super) fn build() -> Vec<GraphFile> {
    GRAPH
        .iter()
        .map(|(path, lines, mark, summary, nodes, out)| GraphFile {
            path: (*path).into(),
            lines: *lines,
            summary: (*summary).into(),
            mark: *mark,
            by_user: false,
            commit: (*mark != GraphMark::Missing).then(commit),
            recorded_at: None,
            nodes: nodes
                .iter()
                .map(|(name, kind, line, summary, tags, out)| GraphNode {
                    name: (*name).into(),
                    kind: (*kind).into(),
                    line: Some(*line),
                    end_line: None,
                    summary: (*summary).into(),
                    tags: tags.iter().map(|t| (*t).to_owned()).collect(),
                    stale: *mark == GraphMark::Stale,
                    by_user: false,
                    out: out.iter().map(|edge| link(path, *edge)).collect(),
                    used_by: Vec::new(),
                })
                .collect(),
            out: out.iter().map(|edge| link(path, *edge)).collect(),
            used_by: Vec::new(),
        })
        .collect()
}
