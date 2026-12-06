//! The whole client drawn at every size an embedded terminal may have, from a full
//! window down to one cell: nothing panics, nothing is written or clickable outside the
//! screen, and a question to the user stays readable and answerable in a small split.
//! With `DUSK_SHOTS` set to a folder, the main screen and three panels are written there
//! as text at three sizes, to look at.

use std::panic::{AssertUnwindSafe, catch_unwind};

use dusk_protocol::{
    model::{Model, ModelEvent, ProviderStatus},
    thread::{
        AgentState, ContextReport, JobInfo, Overview, PlanFile, Source, Thread, ThreadEvent,
        UndoPoint,
    },
    tools::Question,
};
use ratatui::{Terminal, backend::TestBackend, layout::Rect};

use crate::app::{
    Activity, AgentWindow, App, Connection, DiffView, EventLog, FilesView, GitBar, JobsView,
    ModelList, OverviewView, Panel, PasteEditor, Preset, ProjectRow, ProjectsView, PullList,
    ScheduleEditor, TaskList, ThreadList, Transcript, ViewTarget, Viewer, WorkPanel,
    approval_batch,
    settings::tests::view as settings_view,
    sheet::{Page, Sheet, Welcome},
    test_app,
};

/// The sizes every screen is reasoned through, as (columns, rows).
pub const MATRIX: [(u16, u16); 10] = [
    (20, 6),
    (30, 10),
    (40, 12),
    (50, 15),
    (60, 20),
    (80, 24),
    (120, 40),
    (200, 60),
    (160, 8),
    (28, 50),
];

/// The matrix, and every small size around the floor where the arithmetic is tightest.
fn sizes() -> Vec<(u16, u16)> {
    let mut sizes = MATRIX.to_vec();
    for width in 1..=44 {
        for height in 1..=14 {
            sizes.push((width, height));
        }
    }
    sizes.extend([(1, 60), (200, 1), (2, 2), (16, 4), (15, 3), (300, 3)]);
    sizes
}

/// The app drawn on a screen this large, as rows of text.
fn drawn(app: &mut App, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    terminal
        .draw(|frame| super::draw(frame, app))
        .expect("draw");
    let buffer = terminal.backend().buffer();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// Draws at every size; answers the sizes that panicked, each with what it said.
fn panics(make: impl Fn() -> App) -> Vec<String> {
    let mut failed = Vec::new();
    for (width, height) in sizes() {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut app = make();
            drawn(&mut app, width, height);
            // A second frame draws over the first one's hits and scroll.
            drawn(&mut app, width, height);
            outside(&app, width, height)
        }));
        match result {
            Ok(None) => {}
            Ok(Some(what)) => failed.push(format!("{width}x{height}: {what}")),
            Err(panic) => {
                let said = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|said| (*said).to_owned()))
                    .unwrap_or_default();
                let at = WHERE.lock().map(|at| at.clone()).unwrap_or_default();
                failed.push(format!("{width}x{height}: panic at {at}: {said}"));
            }
        }
    }
    failed
}

/// Where the last caught panic was raised, as the hook saw it.
static WHERE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

thread_local! {
    /// Set on the thread that draws the matrix, while it gathers its own panics.
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A clickable place of the last frame that is not on the screen, named.
fn outside(app: &App, width: u16, height: u16) -> Option<String> {
    let screen = Rect::new(0, 0, width, height);
    let row = |name: &str, row: u16, left: u16, right: u16| {
        (row >= height || right > width || left > right)
            .then(|| format!("{name} hit at row {row}, columns {left}..{right}"))
    };
    let rect = |name: &str, area: Option<Rect>| {
        area.filter(|area| area.intersection(screen) != *area)
            .map(|area| format!("{name} area {area:?}"))
    };
    let mut found = Vec::new();
    found.extend(
        app.tab_hits
            .iter()
            .filter_map(|hit| row("tab", hit.row, hit.left, hit.right)),
    );
    found.extend(
        app.approval_hits
            .iter()
            .filter_map(|hit| row("approval", hit.row, hit.left, hit.right)),
    );
    found.extend(
        app.transcript_hits
            .iter()
            .filter_map(|hit| row("transcript", hit.row, hit.left, hit.right)),
    );
    found.extend(
        app.button_hits
            .iter()
            .filter_map(|hit| row("button", hit.row, hit.left, hit.right)),
    );
    found.extend(
        app.queue_hits
            .iter()
            .filter_map(|hit| row("queue", hit.row, hit.left, hit.right)),
    );
    found.extend(
        app.goal_hits
            .iter()
            .filter_map(|hit| row("goal", hit.row, hit.left, hit.right)),
    );
    if let Some(poll) = &app.poll {
        found.extend(
            poll.hits
                .iter()
                .filter_map(|hit| row("poll", hit.row, hit.left, hit.right)),
        );
    }
    found.extend(
        app.input_rows
            .iter()
            .filter_map(|hit| row("input row", hit.row, 0, hit.right)),
    );
    found.extend(rect("input", app.input_area));
    found.extend(rect("transcript", app.transcript_area));
    found.extend(rect("sidebar", app.sidebar_area));
    found.extend(rect("pulls mark", app.pulls_mark));
    found.into_iter().next()
}

fn thread(id: &str, title: &str) -> Thread {
    Thread {
        id: id.into(),
        source: "tui".into(),
        created_at: 0,
        title: Some(title.into()),
        active_at: dusk_protocol::system::now_ms() - 3_600_000,
        parent_thread_id: None,
        agent: None,
        name: None,
        project: Some("shop".into()),
        temporary: false,
        owner: None,
        unread: false,
        pulls: Vec::new(),
        branch: None,
    }
}

/// A chat with a question, an answer with a list, code and a table, and a notice.
fn chat() -> App {
    let mut app = test_app();
    app.title = Some("Fix the flaky checkout test".into());
    app.provider_available = true;
    app.mode = "MAIN".into();
    app.folder = "shop".into();
    app.transcript
        .add_user("Why does the checkout test fail on CI but pass here?");
    app.apply(ThreadEvent::Model(ModelEvent::Text(
        "The test reads the clock twice.\n\n- `cart.rs` rounds to seconds\n- CI is slower\n\n\
         ```rust\nlet now = Clock::now();\nassert_eq!(order.at, now);\n```\n\n\
         | file | change |\n| --- | --- |\n| cart.rs | freeze the clock |\n"
            .into(),
    )));
    app.activity = Activity::Idle;
    app.transcript
        .notice("the tests pass now", crate::app::Tone::Success);
    app
}

fn tabbed() -> App {
    let mut app = chat();
    for title in ["Release notes", "Billing export", "Night build", "Scratch"] {
        app.new_tab();
        app.title = Some(title.into());
    }
    app
}

fn asked() -> App {
    let mut app = chat();
    app.activity = Activity::Tool("shell".into());
    app.approvals
        .push(approval_batch(2, "cargo test --workspace"));
    app
}

fn questioned() -> App {
    let mut app = chat();
    app.ask_question(Question {
        question: "Which database should the migration target first?".into(),
        options: ["staging", "production", "both", "neither", "ask ops"]
            .map(String::from)
            .to_vec(),
        multiple: false,
    });
    app
}

fn with(panel: Panel) -> App {
    let mut app = chat();
    app.panel = Some(panel);
    app
}

fn providers() -> Vec<ProviderStatus> {
    vec![ProviderStatus {
        name: "openai".into(),
        kind: Default::default(),
        models: Ok(vec![
            Model {
                id: "gpt-large".into(),
                context_window: Some(400_000),
                max_output: Some(32_000),
            },
            Model {
                id: "gpt-small".into(),
                context_window: None,
                max_output: None,
            },
        ]),
        balance: None,
        limits: None,
        enabled: true,
        failure: None,
        hidden: Vec::new(),
    }]
}

/// A chat that asked `count` agents: the first on a tool, the second thinking, the rest
/// done.
fn with_agents(count: usize) -> App {
    let mut app = chat();
    app.activity = Activity::Thinking;
    let names = ["scout", "tests", "docs", "lint", "bench", "notes"];
    for (at, name) in names.iter().take(count).enumerate() {
        app.start_subagent(
            format!("agent-{name}"),
            "general".into(),
            format!("look into the {name}"),
            (None, None),
            None,
            None,
        );
        let agent = app.subagents.last_mut().expect("the agent");
        agent.started_at = at as i64;
        match at {
            0 => agent.state = AgentState::Tool("run_command".into()),
            1 => {}
            _ => {
                agent.state = AgentState::Done;
                agent.finished_at = Some(100 + at as i64);
            }
        }
    }
    app
}

/// The same with the view of its first agent open, as a click on its row opens it.
fn agent_view(count: usize) -> App {
    let mut app = with_agents(count);
    let mut transcript = Transcript::default();
    transcript.add_user("look into the scout");
    transcript.notice(
        "The slow part is the join on orders.",
        crate::app::Tone::Info,
    );
    app.panel = Some(Panel::Agent(AgentWindow::new(
        "agent-scout".into(),
        None,
        transcript,
    )));
    app
}
/// A chat whose agent ran a command that changed files: `changes` are what the core's
/// ledger holds for that step, newest first as the core lists them.
fn edited(changes: Vec<dusk_protocol::project::FileChange>, failed: bool) -> App {
    use dusk_protocol::{model::ToolCall, tools::ToolResult};
    let mut app = test_app();
    app.title = Some("Fix the flaky checkout test".into());
    app.provider_available = true;
    app.mode = "MAIN".into();
    app.transcript
        .add_user("Freeze the clock in the cart tests.");
    app.apply(ThreadEvent::ToolStarted(ToolCall {
        id: "call".into(),
        name: "run_command".into(),
        arguments: serde_json::json!({
            "command": "apply the patch",
            "description": "freeze the clock",
        }),
    }));
    app.apply(ThreadEvent::ToolFinished {
        call_id: "call".into(),
        result: ToolResult {
            is_error: failed,
            content: if failed {
                "error: the patch does not apply"
            } else {
                "ok"
            }
            .into(),
            exit_code: Some(i32::from(failed)),
            artifacts: Vec::new(),
        },
    });
    app.apply(ThreadEvent::Model(ModelEvent::Text(
        "The clock is frozen now.".into(),
    )));
    app.activity = Activity::Idle;
    app.transcript.set_changes(changes);
    app
}

/// The file changes the captures and tests draw, by name.
fn change_sets() -> Vec<(&'static str, Vec<dusk_protocol::project::FileChange>)> {
    use crate::ui::text::diff::tests::{MODIFIED, change, long};
    use dusk_protocol::project::EditKind;
    let removed = "@@ -1,3 +0,0 @@\n-pub fn now() -> Instant {\n-    Instant::now()\n-}\n";
    let added = "@@ -3,0 +4,2 @@\n+\n+pub mod clock;\n";
    vec![
        (
            "modify",
            vec![change("src/cart.rs", EditKind::Modified, Some(MODIFIED))],
        ),
        (
            "add",
            vec![change("src/lib.rs", EditKind::Modified, Some(added))],
        ),
        (
            "remove",
            vec![change("src/time.rs", EditKind::Modified, Some(removed))],
        ),
        (
            "new file",
            vec![change(
                "docs/clock-notes.md",
                EditKind::Created,
                Some(&long(40)),
            )],
        ),
        (
            "delete",
            vec![change("src/time.rs", EditKind::Deleted, Some(removed))],
        ),
        // The ledger knows no rename: it is the old file deleted and the new one made.
        (
            "rename",
            vec![
                change("src/clock.rs", EditKind::Created, Some(&long(3))),
                change("src/time.rs", EditKind::Deleted, Some(removed)),
            ],
        ),
        (
            "binary",
            vec![change("assets/logo.png", EditKind::Modified, None)],
        ),
    ]
}

/// Every screen the client has, by name.
/// What makes a screen's app anew, for each size it is drawn at.
type Make = Box<dyn Fn() -> App>;

fn screens() -> Vec<(&'static str, Make)> {
    let panel = |make: fn() -> Panel| -> Make { Box::new(move || with(make())) };
    vec![
        ("new thread", Box::new(test_app)),
        ("chat", Box::new(chat)),
        (
            "shell line",
            Box::new(|| {
                let mut app = chat();
                app.input.set("!cargo test --workspace".into());
                app
            }),
        ),
        ("five tabs", Box::new(tabbed)),
        ("approval", Box::new(asked)),
        ("question", Box::new(questioned)),
        (
            "reply row",
            Box::new(|| {
                let mut app = chat();
                app.ask_question(Question {
                    question: "Go on?".into(),
                    options: vec!["Yes".into(), "No".into()],
                    multiple: false,
                });
                app
            }),
        ),
        (
            "busy with a queue",
            Box::new(|| {
                let mut app = chat();
                app.activity = Activity::Thinking;
                app.queued = vec!["then run the linter".into(), "and push".into()];
                app.input
                    .insert("a draft that is long enough to wrap in a narrow split");
                app
            }),
        ),
        (
            "commands",
            Box::new(|| {
                let mut app = chat();
                app.input.insert("/");
                app
            }),
        ),
        (
            "rail overlay",
            Box::new(|| {
                let mut app = chat();
                app.sidebar_overlay_open = true;
                app
            }),
        ),
        ("one agent", Box::new(|| with_agents(1))),
        ("three agents", Box::new(|| with_agents(3))),
        ("six agents", Box::new(|| with_agents(6))),
        ("agent view of one", Box::new(|| agent_view(1))),
        ("agent view of three", Box::new(|| agent_view(3))),
        ("agent view of six", Box::new(|| agent_view(6))),
        (
            "agent view with a draft",
            Box::new(|| {
                let mut app = agent_view(3);
                app.agent_draft("agent-scout")
                    .insert("check the index on orders too, and say which query it was");
                app
            }),
        ),
        ("diff failed", Box::new(|| edited(Vec::new(), true))),
        ("help", panel(|| Panel::Help)),
        ("effort", panel(|| Panel::Effort { selected: 1 })),
        (
            "chats",
            panel(|| {
                Panel::Threads(ThreadList::new(
                    vec![
                        thread("a", "Fix the flaky checkout test"),
                        thread("b", "Release notes for 2.4"),
                        thread("c", "Billing export"),
                    ],
                    Some("a"),
                    vec!["b".into()],
                ))
            }),
        ),
        (
            "settings",
            panel(|| Panel::Settings(Box::new(settings_view()))),
        ),
        (
            "settings page",
            panel(|| {
                let mut view = settings_view();
                view.category = Some(crate::app::SettingCategory::Chat);
                Panel::Settings(Box::new(view))
            }),
        ),
        (
            "welcome",
            panel(|| {
                Panel::Sheet(Box::new(Sheet::Welcome(Welcome::new(
                    Page::Access,
                    true,
                    dusk_protocol::config::ApprovalPolicy::Ask,
                    None,
                ))))
            }),
        ),
        (
            "what's new",
            panel(|| Panel::Sheet(Box::new(Sheet::WhatsNew { from: None, row: 0 }))),
        ),
        (
            "run pick",
            panel(|| {
                Panel::Sheet(Box::new(Sheet::RunPick {
                    blocks: vec!["cargo test".into(), "cargo fmt --all\ncargo clippy".into()],
                    selected: 1,
                    hits: Vec::new(),
                }))
            }),
        ),
        (
            "tasks",
            panel(|| Panel::Work(Box::new(WorkPanel::Tasks(TaskList::default())))),
        ),
        (
            "activity log",
            panel(|| Panel::Work(Box::new(WorkPanel::Log(EventLog::default())))),
        ),
        (
            "pull requests",
            panel(|| Panel::Work(Box::new(WorkPanel::Pulls(PullList::default())))),
        ),
        (
            "projects",
            panel(|| {
                Panel::Projects(Box::new(ProjectsView {
                    projects: vec![ProjectRow {
                        project: dusk_protocol::project::Project {
                            id: "a".into(),
                            name: "shop".into(),
                            description: String::new(),
                            dir: "/work/shop".into(),
                            created_at: 0,
                        },
                        chats: 12,
                    }],
                    here: Some("a".into()),
                    ..ProjectsView::default()
                }))
            }),
        ),
        (
            "diff",
            panel(|| {
                Panel::Diff(DiffView {
                    files: vec![dusk_protocol::project::FileDiff {
                        path: "src/cart/checkout/rounding.rs".into(),
                        kind: dusk_protocol::project::ChangeKind::Modified,
                        added: 3,
                        removed: 1,
                        binary: false,
                        hunks: Vec::new(),
                    }],
                    selected: 0,
                    open: false,
                    scroll: 0,
                    git: GitBar::default(),
                })
            }),
        ),
        (
            "project graph",
            panel(|| {
                use dusk_protocol::project::{GraphEntry, GraphMark, GraphOverview};
                let entry = |path: &str, mark| GraphEntry {
                    path: path.into(),
                    lines: 100,
                    mark,
                    nodes: 2,
                };
                Panel::Graph(Box::new(crate::app::GraphView {
                    project: Some(("a".into(), "a project with a long name".into())),
                    overview: Some(GraphOverview {
                        commit: None,
                        files: vec![
                            entry(
                                "src/a/rather/deep/folder/of/the/project/main.rs",
                                GraphMark::Described,
                            ),
                            entry("README.md", GraphMark::Missing),
                        ],
                        described: 1,
                        stale: 0,
                    }),
                    ..Default::default()
                }))
            }),
        ),
        (
            "files",
            panel(|| {
                Panel::Files(Box::new(FilesView {
                    root: Some("/work/shop".into()),
                    project_id: Some("a".into()),
                    entries: vec![
                        dusk_protocol::project::FileEntry {
                            path: "src".into(),
                            is_dir: true,
                            change: None,
                        },
                        dusk_protocol::project::FileEntry {
                            path: "README.md".into(),
                            is_dir: false,
                            change: None,
                        },
                    ],
                    ..FilesView::default()
                }))
            }),
        ),
        (
            "file viewer",
            panel(|| {
                Panel::Files(Box::new(FilesView {
                    viewer: Some(Viewer::new(
                        "main.rs".into(),
                        Some(
                            "fn main() {\n    println!(\"a long line of code to cut\");\n}".into(),
                        ),
                    )),
                    ..FilesView::default()
                }))
            }),
        ),
        (
            "schedule form",
            panel(|| {
                Panel::ScheduleEdit(Box::new(ScheduleEditor::new(
                    vec![("a".into(), "shop".into())],
                    Some("a"),
                )))
            }),
        ),
        (
            "schedules",
            panel(|| Panel::Schedules {
                tasks: Vec::new(),
                selected: 0,
                removing: false,
            }),
        ),
        (
            "models",
            panel(|| {
                Panel::Models(ModelList::checked(
                    Some("openai/gpt-large".into()),
                    providers(),
                ))
            }),
        ),
        ("connect", panel(|| Panel::Connect(Connection::default()))),
        (
            "connect form",
            panel(|| {
                let mut form = Connection::default();
                form.pick(Preset::OpenAi);
                Panel::Connect(form)
            }),
        ),
        (
            "plugins",
            panel(|| Panel::Plugins {
                selected: 0,
                entry: None,
            }),
        ),
        ("workshop", panel(|| Panel::Workshop(Box::default()))),
        (
            "update",
            panel(|| Panel::Update {
                info: None,
                note: Some("checking".into()),
                progress: None,
                button: None,
            }),
        ),
        (
            "paste editor",
            panel(|| Panel::Paste(PasteEditor::new(0, "one\ntwo\nthree".into()))),
        ),
        (
            "agent window",
            panel(|| {
                let mut transcript = Transcript::default();
                transcript.add_user("look for the slow query");
                transcript.add_summary("It is the join on orders.");
                Panel::Agent(AgentWindow::new("sub".into(), None, transcript))
            }),
        ),
        (
            "context",
            panel(|| Panel::Context {
                report: ContextReport {
                    total: 42_000,
                    limit: 200_000,
                    sections: Vec::new(),
                    sources: Vec::new(),
                    compactions: 1,
                    saved_tokens: 0,
                },
                row: 0,
            }),
        ),
        (
            "overview",
            panel(|| {
                Panel::Overview(Box::new(OverviewView::new(
                    Overview::default(),
                    ContextReport {
                        total: 42_000,
                        limit: 200_000,
                        sections: Vec::new(),
                        sources: Vec::new(),
                        compactions: 0,
                        saved_tokens: 0,
                    },
                )))
            }),
        ),
        (
            "jobs",
            panel(|| {
                Panel::Jobs(JobsView {
                    jobs: vec![JobInfo {
                        job_id: "j".into(),
                        name: "dev server".into(),
                        command: "npm run dev -- --port 4000".into(),
                        status: "running".into(),
                        running: true,
                        stoppable: true,
                        started_at: 0,
                        finished_at: None,
                    }],
                    selected: 0,
                    open: true,
                    output: "listening on 4000\n".into(),
                    stale: false,
                })
            }),
        ),
        (
            "sources",
            panel(|| Panel::Sources {
                sources: vec![Source {
                    source_id: "s".into(),
                    name: "requirements-for-the-checkout.md".into(),
                    file: "requirements.md".into(),
                    bytes: 12_000,
                    pinned: true,
                    delivered: false,
                    plan: false,
                }],
                selected: 0,
                removing: false,
            }),
        ),
        (
            "plans",
            panel(|| Panel::Plans {
                plans: vec![PlanFile {
                    source_id: "p".into(),
                    name: "checkout plan".into(),
                    bytes: 900,
                    written_at: 0,
                    current: true,
                    finished: false,
                }],
                selected: 0,
                asking: None,
            }),
        ),
        (
            "undo",
            panel(|| Panel::Undo {
                points: vec![UndoPoint {
                    sequence: 1,
                    text: "Why does the checkout test fail on CI but pass here?".into(),
                }],
                selected: 0,
            }),
        ),
        ("unsent", panel(|| Panel::Unsent { selected: 0 })),
    ]
}

#[test]
fn every_screen_draws_at_every_size_without_a_panic_or_a_hit_off_screen() {
    let mut all = screens();
    for (name, changes) in change_sets() {
        let _ = name;
        all.push(("a diff", Box::new(move || edited(changes.clone(), false))));
    }
    let mut failed = Vec::new();
    // The default hook would print each panic caught on this thread; they are gathered
    // here instead. Other tests' panics still go to the hook that was there.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !QUIET.with(std::cell::Cell::get) {
            return hook(info);
        }
        if let (Some(place), Ok(mut at)) = (info.location(), WHERE.lock()) {
            *at = format!("{}:{}", place.file(), place.line());
        }
    }));
    QUIET.with(|quiet| quiet.set(true));
    for (name, make) in all {
        for failure in panics(make) {
            failed.push(format!("{name} at {failure}"));
        }
    }
    QUIET.with(|quiet| quiet.set(false));
    assert!(
        failed.is_empty(),
        "{} failures:\n{}",
        failed.len(),
        failed.join("\n")
    );
}

/// The screen as one text, rows joined.
fn text(app: &mut App, width: u16, height: u16) -> String {
    drawn(app, width, height).join("\n")
}

/// An approval is the one thing that cannot wait for a larger window: in every size
/// above the floor what is asked is read whole, a step of a batch shows, a choice is
/// under the cursor and answerable, and the mouse reaches it.
#[test]
fn an_approval_is_read_and_answered_in_the_smallest_split() {
    for (width, height) in [
        (16, 4),
        (20, 6),
        (30, 10),
        (40, 12),
        (50, 15),
        (160, 8),
        (28, 50),
    ] {
        let mut app = asked();
        let screen = text(&mut app, width, height);
        let plain: String = screen.split_whitespace().collect::<Vec<_>>().join(" ");
        if height >= 6 {
            for word in ["the agent wants to", "run 2", "computer", "actions"] {
                let word: String = word.split_whitespace().collect::<Vec<_>>().join(" ");
                assert!(
                    plain.contains(&word),
                    "{width}x{height} lacks {word:?}:\n{screen}"
                );
            }
        }
        assert!(plain.contains("allow once"), "{width}x{height}:\n{screen}");
        assert!(
            plain.contains("1."),
            "{width}x{height} shows no step:\n{screen}"
        );
        assert!(
            !app.approval_hits.is_empty(),
            "{width}x{height}: nothing to click"
        );
        // Down reaches the other choice and the screen says so.
        app.handle(crossterm::event::Event::Key(
            crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Down,
                crossterm::event::KeyModifiers::NONE,
            ),
        ));
        let screen = text(&mut app, width, height);
        assert!(screen.contains("deny"), "{width}x{height}:\n{screen}");
        if height >= 10 {
            assert!(
                screen.contains("enter") && screen.contains("esc"),
                "{width}x{height} names no keys:\n{screen}"
            );
        }
    }
}

/// A write outside the project asks with the change it would make: the file, its
/// counts and the changed lines are read above the choices, in a small split too.
#[test]
fn an_approval_of_a_write_shows_the_proposed_diff() {
    use dusk_protocol::tools::{ApprovalRequest, Request};
    let request = ApprovalRequest {
        id: 7,
        request: Request::Path {
            path: "/srv/site/nginx.conf".into(),
            write: true,
        },
        session: Some("/srv/site".into()),
        steps: Vec::new(),
        diff: Some("@@ -1,3 +1,3 @@\n server {\n-    listen 80;\n+    listen 8080;\n }\n".into()),
    };
    for (width, height) in [(30, 12), (50, 15), (120, 30)] {
        let mut app = chat();
        app.ask_approval(request.clone(), None);
        let screen = text(&mut app, width, height);
        for said in [
            "nginx.conf",
            "- ",
            "listen 80;",
            "+ ",
            "listen 8080;",
            "allow once",
        ] {
            assert!(
                screen.contains(said),
                "{width}x{height} lacks {said:?}:\n{screen}"
            );
        }
        assert!(!app.approval_hits.is_empty(), "{width}x{height}");
    }
    // Rows too few for the diff: its first row and the answer still show, and the
    // rest is a page away.
    let mut app = chat();
    app.ask_approval(request, None);
    let screen = text(&mut app, 40, 6);
    assert!(
        screen.contains("nginx.conf") && screen.contains("allow once"),
        "{screen}"
    );
}

/// A chat whose team ended and asks the user to merge its branch.
fn delivering() -> App {
    use dusk_protocol::thread::{
        DeliveryState, Team, TeamBranch, TeamDelivery, TeamEnd, TeamStatus, TeamUsed,
    };
    let mut app = chat();
    app.team = Some(Team {
        thread_id: "lead".into(),
        status: TeamStatus::Ended(TeamEnd::Done),
        at_once: 2,
        used: TeamUsed::default(),
        members: Vec::new(),
        started_at: None,
        ended_at: None,
        winding_since: None,
        branch: Some(TeamBranch {
            name: "team/b93c2fb9".into(),
            into: "main".into(),
            queue: Vec::new(),
            delivery: Some(TeamDelivery {
                state: DeliveryState::PendingApproval,
                commits: 5,
                files: 2,
                tasks: vec!["a".into(), "b".into()],
                note: String::new(),
            }),
        }),
        goal: String::new(),
    });
    app
}

/// The ended team's question stands in the chat, over the message box, and not only in
/// the team's tasks: read and answered with `y` or `n` in a window and in a small split,
/// and a message being typed keeps its letters.
#[test]
fn the_teams_merge_question_is_asked_and_answered_in_the_chat() {
    use crate::app::{Action, WorkAction};
    let mut app = delivering();
    let wide = text(&mut app, 80, 24);
    for said in [
        "Merge team branch into main?",
        "5 commits",
        "2 files",
        "y\u{21B5} merge",
        "n\u{21B5} keep",
    ] {
        assert!(wide.contains(said), "80x24 lacks {said:?}:\n{wide}");
    }
    let small = text(&mut app, 30, 10);
    assert!(
        small.contains("Merge team branch into main?"),
        "30x10:\n{small}"
    );
    assert!(
        small.contains("y\u{21B5} merge") && small.contains("n\u{21B5} keep"),
        "30x10:\n{small}"
    );
    // The box is still there to write in.
    assert!(
        small.contains('\u{203A}'),
        "30x10 has no message box:\n{small}"
    );
    for (width, height) in sizes() {
        let mut app = delivering();
        let screen = text(&mut app, width, height);
        if width >= 16 && height >= 6 {
            assert!(screen.contains("Merge"), "{width}x{height}:\n{screen}");
        }
    }

    use crossterm::event::KeyCode;
    // A letter alone answers nothing: it is typed, and Enter sends the answer.
    let mut yes = delivering();
    assert!(!matches!(
        yes.handle(press(KeyCode::Char('y'))),
        Action::Work(_)
    ));
    assert_eq!(yes.input.text, "y");
    assert!(matches!(
        yes.handle(press(KeyCode::Enter)),
        Action::Work(WorkAction::Deliver(true))
    ));
    assert!(yes.input.text.is_empty());
    let mut no = delivering();
    no.handle(press(KeyCode::Char('n')));
    no.handle(press(KeyCode::Char('o')));
    assert!(matches!(
        no.handle(press(KeyCode::Enter)),
        Action::Work(WorkAction::Deliver(false))
    ));
    // A message that starts with either letter is a message.
    let mut typing = delivering();
    for letter in ['y', 'e', 's', 't', 'e', 'r'] {
        assert!(!matches!(
            typing.handle(press(KeyCode::Char(letter))),
            Action::Work(_)
        ));
    }
    assert_eq!(typing.input.text, "yester");
    assert!(!matches!(
        typing.handle(press(KeyCode::Enter)),
        Action::Work(WorkAction::Deliver(_))
    ));
    // With no question asked the letters are typed as ever.
    let mut plain = chat();
    plain.handle(press(KeyCode::Char('y')));
    assert_eq!(plain.input.text, "y");
}

/// A question keeps its text and the option under the cursor at every size.
#[test]
fn a_question_is_read_and_answered_in_the_smallest_split() {
    for (width, height) in [(16, 4), (20, 6), (30, 10), (50, 15), (160, 8)] {
        let mut app = questioned();
        let screen = text(&mut app, width, height);
        assert!(screen.contains("Which"), "{width}x{height}:\n{screen}");
        assert!(screen.contains("staging"), "{width}x{height}:\n{screen}");
        let hits = app.poll.as_ref().map_or(0, |poll| poll.hits.len());
        assert!(hits > 0, "{width}x{height}: nothing to click");
    }
}

/// A `!` line shows it runs in the shell from its first character: the `$` prompt and
/// where it runs, on the card's edge at a full window and on the rule in a small split.
#[test]
fn a_shell_line_shows_its_prompt_and_folder() {
    for (width, height) in [(80, 24), (30, 10)] {
        let mut app = chat();
        app.input.set("!ls".into());
        let screen = text(&mut app, width, height);
        assert!(screen.contains(" $ !ls"), "{width}x{height}:\n{screen}");
        assert!(
            screen.contains("shell \u{2014} runs in"),
            "{width}x{height}:\n{screen}"
        );
        app.input.set("ls".into());
        let screen = text(&mut app, width, height);
        assert!(
            !screen.contains("shell \u{2014}"),
            "{width}x{height}:\n{screen}"
        );
    }
    let mut app = chat();
    app.input.set("!ls".into());
    assert!(text(&mut app, 80, 24).contains("runs in shop; the agent does not see it"));
}

/// Under the floor one line says how the chat stands, and nothing answers the mouse.
#[test]
fn a_screen_under_the_floor_says_how_the_chat_stands() {
    let mut app = asked();
    assert!(text(&mut app, 40, 3).contains("? asks you Fix the flaky"));
    assert!(app.approval_hits.is_empty() && app.tab_hits.is_empty());
    assert!(text(&mut app, 12, 20).contains("asks you"));
    let mut idle = chat();
    assert!(text(&mut idle, 60, 1).contains("idle Fix the flaky checkout test"));
    let mut busy = chat();
    busy.activity = Activity::Thinking;
    assert!(text(&mut busy, 60, 2).contains("working"));
}

/// A panel draws inside the screen it is given and nowhere else: around it every cell
/// keeps the mark it had.
#[test]
fn no_panel_writes_outside_its_screen() {
    const MARK: &str = "#";
    for (name, make) in screens() {
        for (width, height) in [
            (1, 1),
            (9, 3),
            (20, 6),
            (30, 10),
            (50, 15),
            (80, 24),
            (120, 40),
        ] {
            let mut app = make();
            if app.panel.is_none() {
                continue;
            }
            let outer = Rect::new(0, 0, width + 6, height + 4);
            let inner = Rect::new(3, 2, width, height);
            let mut terminal =
                Terminal::new(TestBackend::new(outer.width, outer.height)).expect("terminal");
            terminal
                .draw(|frame| {
                    let buffer = frame.buffer_mut();
                    for y in 0..outer.height {
                        for x in 0..outer.width {
                            buffer[(x, y)].set_symbol(MARK);
                        }
                    }
                    super::layout::forget_keys();
                    super::windows::panels::draw(frame, inner, &mut app);
                    let shape = super::layout::Shape::of(inner, false);
                    super::layout::all_keys(frame, inner, shape);
                })
                .expect("draw");
            let buffer = terminal.backend().buffer();
            for y in 0..outer.height {
                for x in 0..outer.width {
                    let inside = (inner.x..inner.right()).contains(&x)
                        && (inner.y..inner.bottom()).contains(&y);
                    assert!(
                        inside || buffer[(x, y)].symbol() == MARK,
                        "{name} at {width}x{height} wrote at {x},{y}"
                    );
                }
            }
        }
    }
}

/// A key with no modifier, as an event.
fn press(code: crossterm::event::KeyCode) -> crossterm::event::Event {
    crossterm::event::Event::Key(crossterm::event::KeyEvent::new(
        code,
        crossterm::event::KeyModifiers::NONE,
    ))
}

/// The name an agent of the fixtures is shown by.
fn name(short: &str) -> String {
    crate::ui::loader::agent_name(&format!("agent-{short}"))
}

/// Without a rail the agents are a strip over the box: a row each up to three, `+N
/// more` past that, one line that sums them up where a class is tiny, and nothing when
/// there are none. A click on a row asks for that agent's view.
#[test]
fn the_agents_strip_shows_rows_then_more_then_a_summary() {
    for (width, height) in [(30, 10), (40, 12), (50, 15)] {
        let screen = text(&mut with_agents(1), width, height);
        assert!(
            screen.contains(&name("scout")),
            "{width}x{height}:\n{screen}"
        );
        assert!(!screen.contains("more"), "{width}x{height}:\n{screen}");

        let mut three = with_agents(3);
        let screen = text(&mut three, width, height);
        if width >= 38 {
            for agent in ["scout", "tests", "docs"] {
                let agent = name(agent);
                assert!(
                    screen.contains(&agent),
                    "{width}x{height} lacks {agent}:\n{screen}"
                );
            }
            assert!(screen.contains("done"), "{width}x{height}:\n{screen}");
            assert_eq!(three.view_hits.len(), 3, "{width}x{height}");
        } else {
            assert!(screen.contains("3 agents"), "{width}x{height}:\n{screen}");
            assert!(screen.contains("2 at work"), "{width}x{height}:\n{screen}");
            assert_eq!(three.view_hits.len(), 1);
        }

        let mut six = with_agents(6);
        let screen = text(&mut six, width, height);
        if width >= 38 {
            assert!(
                screen.contains(&name("scout")) && screen.contains(&name("tests")),
                "{screen}"
            );
            assert!(screen.contains("+4 more"), "{width}x{height}:\n{screen}");
            assert!(
                !screen.contains(&name("bench")),
                "{width}x{height}:\n{screen}"
            );
            // The row of an agent opens its view.
            let hit = &six.view_hits[0];
            let (x, y) = (hit.area.x + 2, hit.area.y);
            assert!(matches!(
                six.view_click(x, y),
                Some(crate::app::Action::OpenAgent(id)) if id == "agent-scout"
            ));
        } else {
            assert!(screen.contains("6 agents"), "{width}x{height}:\n{screen}");
        }
    }
    // No agents, no strip; and where the rail shows them, none either.
    let mut none = with_agents(0);
    drawn(&mut none, 40, 12);
    assert!(none.view_hits.is_empty());
    let mut wide = with_agents(3);
    drawn(&mut wide, 120, 40);
    assert!(wide.view_hits.is_empty());
}

/// An agent approval that waits is said on its row and in the summary, and is still
/// answered over the box of the chat.
#[test]
fn an_agent_that_asks_is_marked_in_the_strip() {
    let mut app = with_agents(3);
    let mut asked = approval_batch(1, "rm -rf build");
    asked.thread_id = Some("agent-tests".into());
    asked.agent = Some("tests".into());
    app.approvals.push(asked);
    let narrow = text(&mut app, 28, 50);
    assert!(narrow.contains("1 asks"), "{narrow}");
    let screen = text(&mut app, 50, 30);
    assert!(screen.contains("asks for your approval"), "{screen}");
    assert!(screen.contains("allow once"), "{screen}");
}

/// On a small screen an agent's view takes the chat's place: the line of views with
/// `main` first, the agent's chat, the strip to hop on and the box to write to it. A
/// large screen keeps the window over the chat. The same state draws both, so a resize
/// across the breakpoint keeps the draft.
#[test]
fn an_agents_view_replaces_the_chat_when_small_and_is_a_window_when_large() {
    for (width, height) in [(30, 10), (40, 12), (50, 15)] {
        for count in [1, 3, 6] {
            let mut app = agent_view(count);
            let rows = drawn(&mut app, width, height);
            let screen = rows.join("\n");
            assert!(rows[0].starts_with(" main"), "{width}x{height}:\n{screen}");
            assert!(
                rows[0].contains(&name("scout")),
                "{width}x{height}:\n{screen}"
            );
            assert!(screen.contains("join on"), "{width}x{height}:\n{screen}");
            assert!(
                screen.contains(&format!("to {}", name("scout"))),
                "{width}x{height}:\n{screen}"
            );
            // The chat's own header and box are not under it.
            assert!(
                !screen.contains("Fix the flaky"),
                "{width}x{height}:\n{screen}"
            );
            // `main` is the first place to click, and it returns to the chat.
            let main = app
                .view_hits
                .iter()
                .find(|hit| hit.target == ViewTarget::Main);
            let main = main.expect("main can be clicked");
            assert_eq!((main.area.x, main.area.y), (0, 0));
            app.view_click(1, 0);
            assert!(app.panel.is_none());
        }
    }
    let mut app = agent_view(3);
    for c in "which query?".chars() {
        app.handle(press(crossterm::event::KeyCode::Char(c)));
    }
    let small = text(&mut app, 40, 12);
    assert!(
        small.contains("which query?") && small.contains(" main"),
        "{small}"
    );
    // Large: the window, with the same draft in its box and the chat around it.
    let large = text(&mut app, 120, 40);
    assert!(large.contains("which query?"), "{large}");
    assert!(large.contains(&format!("to {}", name("scout"))), "{large}");
    assert!(large.contains("Fix the flaky"), "{large}");
    // And back.
    assert!(text(&mut app, 40, 12).contains("which query?"));
    assert_eq!(app.agent_draft("agent-scout").text, "which query?");
}

/// Tab goes from an agent's view to the next and from the last to `main`.
#[test]
fn tab_hops_between_the_views() {
    let mut app = agent_view(3);
    let next = app.handle(press(crossterm::event::KeyCode::Tab));
    assert!(matches!(next, crate::app::Action::OpenAgent(id) if id == "agent-tests"));
    // From the last agent in the order, the chat.
    if let Some(Panel::Agent(window)) = &mut app.panel {
        window.thread_id = "agent-docs".into();
    }
    app.handle(press(crossterm::event::KeyCode::Tab));
    assert!(app.panel.is_none());
}

/// What a step changed stands under it as a diff at every size: the file and its counts,
/// the marks without any colour, and a fold line that counts what is not shown. A step
/// that failed changed nothing and shows no diff as applied.
#[test]
fn a_steps_changes_are_drawn_as_a_diff_at_every_size() {
    for (name, changes) in change_sets() {
        for (width, height) in [(30, 10), (50, 15), (100, 30)] {
            let mut app = edited(changes.clone(), false);
            // Scrolled to where the step is, on a screen too short to hold it all.
            let screen = text(&mut app, width, height.max(60));
            let word = match name {
                "new file" => "new file",
                "delete" => "deleted",
                "rename" => "new file",
                _ => "edit",
            };
            assert!(
                screen.contains(word),
                "{name} at {width}x{height}:\n{screen}"
            );
            match name {
                "modify" => {
                    assert!(
                        screen.contains("+4") && screen.contains("\u{2212}2"),
                        "{screen}"
                    );
                    assert!(screen.contains("+ ") && screen.contains("- "), "{screen}");
                }
                "add" => assert!(screen.contains("+ pub mod clock;"), "{screen}"),
                "remove" => assert!(screen.contains("- pub fn now()"), "{screen}"),
                "new file" => {
                    // As many lines as the thread's width folds to, and the rest counted.
                    let shown = screen.matches("+ line ").count();
                    assert!([6, 14, 30].contains(&shown), "{name} at {width}:\n{screen}");
                    let fold = format!("+{} more lines", 40 - shown);
                    assert!(
                        screen.contains(&fold),
                        "{name} at {width}: {fold}\n{screen}"
                    );
                }
                "delete" => assert!(screen.contains("\u{2212}3"), "{screen}"),
                "rename" => assert!(
                    screen.contains("deleted") && screen.contains("ock.rs"),
                    "{screen}"
                ),
                _ => assert!(screen.contains("no diff kept"), "{screen}"),
            }
            // The real size draws too, and holds the end of the thread.
            assert!(
                text(&mut app, width, height).contains("frozen"),
                "{name} {width}x{height}"
            );
        }
    }
    let mut failed = edited(Vec::new(), true);
    let screen = text(&mut failed, 100, 30);
    assert!(screen.contains('\u{2717}'), "{screen}");
    assert!(
        !screen.contains("edit ") && !screen.contains("+ "),
        "{screen}"
    );
}

/// The diff captures: `DUSK_SHOTS=dir cargo test -p dusk_terminal ui::tests`.
#[test]
fn diff_shots() {
    let Some(dir) = std::env::var_os("DUSK_SHOTS") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("shots folder");
    for (name, changes) in change_sets() {
        for (width, height) in [(30, 10), (50, 15), (100, 30), (140, 40)] {
            for open in [false, true] {
                let mut app = edited(changes.clone(), false);
                if open {
                    // The step unfolded, as Enter on it does.
                    for index in 0..app.transcript.entries.len() {
                        if app.transcript.is_foldable(index) {
                            app.transcript.toggle(index);
                        }
                    }
                }
                // Tall enough to see the whole block, and the real size beside it.
                let state = if open { "-open" } else { "" };
                let file = format!(
                    "diff-{}{state}-{width}x{height}.txt",
                    name.replace(' ', "-")
                );
                let whole = drawn(&mut app, width, 48).join("\n");
                let real = drawn(&mut app, width, height).join("\n");
                let rule = "-".repeat(width as usize);
                let shot = format!(
                    "as scrolled through:\n{rule}\n{whole}\n{rule}\n\nat {width}x{height}:\n{rule}\n{real}\n{rule}\n"
                );
                std::fs::write(dir.join(file), shot).expect("shot");
            }
        }
    }
}

/// The buttons of the entry under the mouse never lie over its text: a row whose text
/// runs to the right edge keeps it, and the buttons take the blank row above.
#[test]
fn the_hover_buttons_do_not_cover_what_is_written() {
    let mut app = test_app();
    app.provider_available = true;
    app.transcript.add_user("go");
    let long = "The cache is stale after a deploy because the key holds no version at all.";
    app.apply(ThreadEvent::Model(ModelEvent::Text(long.repeat(3))));
    app.activity = Activity::Idle;
    drawn(&mut app, 60, 20);
    app.hover = Some(app.transcript.entries.len() - 1);
    let rows = drawn(&mut app, 60, 20);
    let button = app.button_hits.first().expect("the buttons are drawn");
    let row = &rows[button.row as usize];
    assert!(row.contains("copy"), "{rows:#?}");
    // Nothing of the answer is on the row the buttons took.
    assert!(!row.contains("cache") && !row.contains("deploy"), "{row}");
    let answer = rows.join("\n");
    assert!(
        answer.contains("The cache is stale after a deploy because"),
        "{answer}"
    );
}

/// `F1` over a panel whose keys line is cut lists every key of it.
#[test]
fn the_keys_cut_from_a_panel_are_listed_on_f1() {
    let mut app = with(Panel::Threads(ThreadList::new(
        vec![thread("a", "Fix the flaky checkout test")],
        Some("a"),
        Vec::new(),
    )));
    let screen = text(&mut app, 40, 12);
    assert!(
        screen.contains("F1 more") && !screen.contains("rename"),
        "{screen}"
    );
    app.handle(crossterm::event::Event::Key(
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::F(1),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    let screen = text(&mut app, 40, 12);
    assert!(
        screen.contains("keys") && screen.contains("r rename"),
        "{screen}"
    );
    // Any key goes back to the panel, which is still open.
    app.handle(crossterm::event::Event::Key(
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('q'),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert!(matches!(app.panel, Some(Panel::Threads(_))));
    assert!(text(&mut app, 40, 12).contains("F1 more"));
}

/// A resize changes what is drawn and nothing the user did: the draft and the open panel
/// are the same after a trip through every size, and the scroll after one through the
/// sizes that leave something to scroll.
#[test]
fn a_resize_keeps_the_draft_the_scroll_and_the_panel() {
    let mut app = chat();
    app.input.insert("half a thought");
    drawn(&mut app, 30, 10);
    app.panel = Some(Panel::Effort { selected: 3 });
    for (width, height) in MATRIX.into_iter().chain([(8, 2), (30, 10)]) {
        drawn(&mut app, width, height);
    }
    assert_eq!(app.input.text, "half a thought");
    assert!(matches!(app.panel, Some(Panel::Effort { selected: 3 })));
    app.panel = None;
    drawn(&mut app, 30, 10);
    app.scroll_by(2, true);
    let scroll = app.scroll;
    for (width, height) in [(30, 8), (8, 2), (32, 9), (30, 3), (30, 10)] {
        drawn(&mut app, width, height);
    }
    let rows = drawn(&mut app, 30, 10);
    assert!(scroll > 0);
    assert_eq!(app.scroll, scroll, "{rows:?}");
    assert!(rows.join("\n").contains("half a thought"));
}

/// The captures to look at: `DUSK_SHOTS=dir cargo test -p dusk_terminal ui::tests`.
#[test]
fn shots() {
    let Some(dir) = std::env::var_os("DUSK_SHOTS") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("shots folder");
    let wanted = [
        "chat",
        "five tabs",
        "approval",
        "question",
        "chats",
        "settings",
        "diff",
        "help",
        "welcome",
        "models",
        "rail overlay",
        "commands",
        "busy with a queue",
        "one agent",
        "three agents",
        "six agents",
        "agent view of one",
        "agent view of three",
        "agent view of six",
        "agent view with a draft",
    ];
    for (name, make) in screens() {
        if !wanted.contains(&name) {
            continue;
        }
        let sizes = [
            (20, 6),
            (30, 10),
            (40, 12),
            (50, 15),
            (80, 24),
            (160, 8),
            (28, 50),
        ];
        for (width, height) in sizes {
            let mut app = make();
            drawn(&mut app, width, height);
            let rows = drawn(&mut app, width, height);
            let frame = format!("+{}+", "-".repeat(width as usize));
            let body: String = rows
                .iter()
                .map(|row| {
                    let pad = (width as usize)
                        .saturating_sub(unicode_width::UnicodeWidthStr::width(row.as_str()));
                    format!("|{row}{}|\n", " ".repeat(pad))
                })
                .collect();
            let file = format!("{}-{width}x{height}.txt", name.replace(' ', "-"));
            std::fs::write(dir.join(file), format!("{frame}\n{body}{frame}\n")).expect("shot");
        }
    }
}

/// Inside an editor the title is written again only when the chat's state changes, not on
/// every turn of the spinner.
#[test]
fn a_still_title_does_not_change_while_the_agent_works() {
    let mut app = chat();
    app.activity = Activity::Thinking;
    let first = super::tab_title(&app, false);
    let turning = super::tab_title(&app, true);
    for _ in 0..4 {
        app.tick();
    }
    assert_eq!(super::tab_title(&app, false), first);
    assert_ne!(super::tab_title(&app, true), turning);
    app.activity = Activity::Idle;
    assert_ne!(super::tab_title(&app, false), first);
}
