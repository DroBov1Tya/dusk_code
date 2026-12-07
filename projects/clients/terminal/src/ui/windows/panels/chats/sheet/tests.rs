//! The panels the sheet draws, rendered to text the way the frame draws them, with what
//! each must show. With `DUSK_SHOTS` set to a folder, each capture is also written there,
//! one text file a panel, to look at.

use dusk_protocol::{
    plugin::{Contents, FileRef},
    project::{
        Change, ChangeKind, FileDiff, FileEntry, GitInfo, OutputFile, OutputKind, OutputPreview,
        Project, Repeat, Schedule,
    },
};
use ratatui::{Terminal, backend::TestBackend};

use crate::app::{
    App, AwayView, ContentsView, DiffView, FilesTab, FilesView, GitBar, GitProject, Panel,
    ProjectForm, ProjectRow, ProjectsView, ScheduleEditor, Viewer, test_app,
};

fn render(app: &mut App, name: &str) -> String {
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("test terminal");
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
        let path = std::path::Path::new(&dir).join(format!("{name}.txt"));
        std::fs::write(&path, &text).expect("write the capture");
    }
    text
}

fn project(id: &str, name: &str, dir: &str) -> Project {
    Project {
        id: id.into(),
        name: name.into(),
        description: String::new(),
        dir: dir.into(),
        created_at: 0,
    }
}

#[test]
fn projects_list_form_and_question() {
    let mut app = test_app();
    let mut view = ProjectsView {
        projects: vec![
            ProjectRow {
                project: project("a", "shop", "/work/shop"),
                chats: 12,
            },
            ProjectRow {
                project: project("b", "notes", "/work/notes"),
                chats: 1,
            },
        ],
        here: Some("a".into()),
        ..ProjectsView::default()
    };
    app.panel = Some(Panel::Projects(Box::new(std::mem::take(&mut view))));
    let list = render(&mut app, "projects");
    assert!(list.contains("shop") && list.contains("12 chats"), "{list}");

    let Some(Panel::Projects(view)) = &mut app.panel else {
        unreachable!()
    };
    let mut form = ProjectForm::new();
    form.folder.insert("/work/site");
    form.vars.push("API_TOKEN".into());
    form.pending
        .push(("API_TOKEN".into(), "hidden-value".into()));
    form.var_value.insert("typed");
    view.form = Some(form);
    let form = render(&mut app, "projects-form");
    assert!(
        form.contains("API_TOKEN") && form.contains("*****"),
        "{form}"
    );
    assert!(
        !form.contains("hidden-value") && !form.contains("typed"),
        "{form}"
    );

    let Some(Panel::Projects(view)) = &mut app.panel else {
        unreachable!()
    };
    view.form = None;
    view.removing = Some((
        "a".into(),
        dusk_protocol::project::ProjectRemoval {
            chats: 12,
            kept: Vec::new(),
        },
    ));
    let question = render(&mut app, "projects-delete");
    assert!(
        question.contains("Delete the project and its 12 chats?"),
        "{question}"
    );
    assert!(
        question.contains("shop") && question.contains("/work/shop"),
        "{question}"
    );
}

#[test]
fn diff_with_git_actions() {
    let mut app = test_app();
    let file = |path: &str| FileDiff {
        path: path.into(),
        kind: ChangeKind::Modified,
        added: 3,
        removed: 1,
        binary: false,
        hunks: Vec::new(),
    };
    app.panel = Some(Panel::Diff(DiffView {
        files: vec![file("src/main.rs"), file("README.md")],
        selected: 0,
        open: false,
        scroll: 0,
        git: GitBar {
            project: Some(GitProject {
                id: "a".into(),
                dir: "/work/shop".into(),
            }),
            info: Some(GitInfo {
                branch: Some("main".into()),
                ahead_behind: Some((1, 0)),
                changes: vec![Change {
                    path: "src/main.rs".into(),
                    kind: ChangeKind::Modified,
                    staged: true,
                }],
                ..GitInfo::default()
            }),
            asking: Some(crate::app::GitAsk::Push),
            ..GitBar::default()
        },
    }));
    let text = render(&mut app, "diff-git");
    assert!(text.contains("main") && text.contains("1 staged"), "{text}");
    assert!(text.contains("Push main to its upstream"), "{text}");
}

#[test]
fn files_outputs_and_viewer() {
    let mut app = test_app();
    let view = FilesView {
        root: Some("/work/shop".into()),
        project_id: Some("a".into()),
        entries: vec![
            FileEntry {
                path: "src".into(),
                is_dir: true,
                change: Some(ChangeKind::Modified),
            },
            FileEntry {
                path: "README.md".into(),
                is_dir: false,
                change: None,
            },
        ],
        outputs: vec![OutputFile {
            path: "/out/report.md".into(),
            kind: OutputKind::Text,
            preview: OutputPreview::Original,
            bytes: 2048,
            modified: 0,
        }],
        ..FilesView::default()
    };
    app.panel = Some(Panel::Files(Box::new(view)));
    let text = render(&mut app, "files");
    assert!(
        text.contains("src/") && text.contains("README.md"),
        "{text}"
    );

    let Some(Panel::Files(view)) = &mut app.panel else {
        unreachable!()
    };
    view.tab = FilesTab::Outputs;
    view.deleting = true;
    let text = render(&mut app, "files-outputs");
    assert!(
        text.contains("report.md") && text.contains("press y"),
        "{text}"
    );

    let Some(Panel::Files(view)) = &mut app.panel else {
        unreachable!()
    };
    view.viewer = Some(Viewer::new(
        "main.rs".into(),
        Some("fn main() {\n    println!(\"hi\");\n}".into()),
    ));
    let text = render(&mut app, "files-viewer");
    assert!(text.contains("   1 fn main() {"), "{text}");
}

#[test]
fn schedule_form_and_away_report() {
    let mut app = test_app();
    let mut editor = ScheduleEditor::new(vec![("a".into(), "shop".into())], Some("a"));
    editor.prompt.insert("sum up the open issues");
    editor.kind = dusk_protocol::project::RepeatKind::Custom;
    app.panel = Some(Panel::ScheduleEdit(Box::new(editor)));
    let text = render(&mut app, "schedule-form");
    assert!(
        text.contains("Custom") && text.contains("Mon") && text.contains("09:00"),
        "{text}"
    );

    let task = Schedule {
        id: "t".into(),
        project_id: Some("a".into()),
        prompt: "check the build".into(),
        repeat: Repeat::Interval { minutes: 60 },
        enabled: true,
        model: None,
        next_run_at: None,
        last_run_at: Some(1_700_000_000_000),
        last_thread_id: Some("c".into()),
    };
    app.panel = Some(Panel::Away(Box::new(AwayView {
        ran: vec![(task, "shop".into())],
        selected: 0,
        hits: Vec::new(),
    })));
    let text = render(&mut app, "schedule-away");
    assert!(text.contains("While you were away: 1 task ran"), "{text}");
}

#[test]
fn listing_contents() {
    let mut app = test_app();
    let mut view = ContentsView::new(Box::default(), "official".into(), "notes".into());
    view.contents = Some(Contents {
        files: vec![FileRef {
            path: "plugin.yml".into(),
            size: 512,
            ..FileRef::default()
        }],
        package_sha256: "ab".repeat(32),
        installed: false,
    });
    app.panel = Some(Panel::Contents(Box::new(view)));
    let text = render(&mut app, "workshop-contents");
    assert!(
        text.contains("plugin.yml") && text.contains("sha256 abab"),
        "{text}"
    );
}
