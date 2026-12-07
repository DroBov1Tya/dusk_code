//! The chats panels drawn on the test backend: each says what it must, and with
//! `DUSK_CAPTURES` set the screens are written there as text to look at.

use ratatui::{Terminal, backend::TestBackend};

use dusk_protocol::{
    catalog::{DiffKind, DiffLine, SkillChange, SkillDiff, SkillSaveAction},
    config::ApprovalPolicy,
    thread::{Found, Thread},
};

use crate::app::{
    App, Panel, ThreadList,
    sheet::{Page, Sheet, Welcome},
    test_app,
};

const WIDTH: u16 = 110;
const HEIGHT: u16 = 30;

fn screen(app: &mut App, name: &str) -> String {
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT)).expect("terminal");
    terminal
        .draw(|frame| crate::ui::windows::panels::draw(frame, frame.area(), app))
        .expect("draw");
    let buffer = terminal.backend().buffer();
    let text: String = (0..HEIGHT)
        .map(|y| {
            let line: String = (0..WIDTH).map(|x| buffer[(x, y)].symbol()).collect();
            format!("{}\n", line.trim_end())
        })
        .collect();
    if let Some(dir) = std::env::var_os("DUSK_CAPTURES") {
        let path = std::path::Path::new(&dir).join(format!("{name}.txt"));
        std::fs::write(path, &text).expect("capture");
    }
    text
}

fn thread(id: &str, title: &str, project: &str) -> Thread {
    Thread {
        id: id.into(),
        source: "tui".into(),
        created_at: 0,
        title: Some(title.into()),
        active_at: dusk_protocol::system::now_ms() - 3_600_000,
        parent_thread_id: None,
        agent: None,
        name: None,
        project: Some(project.into()),
        temporary: false,
        owner: None,
        unread: false,
        pulls: Vec::new(),
        branch: None,
    }
}

#[test]
fn the_chats_list_shows_pins_search_and_every_project() {
    let mut app = test_app();
    let threads = vec![
        thread("t-1", "Fix the parser", "/work/dusk"),
        thread("t-2", "Release notes", "/work/site"),
        thread("t-3", "Parser tests", "/work/dusk"),
    ];
    let mut list = ThreadList::new(threads, None, vec!["t-3".into()]);
    list.view.all = true;
    list.view.query = Some("parser".into());
    list.view.found = (
        "parser".into(),
        vec![Found {
            thread_id: "t-2".into(),
            title: Some("Release notes".into()),
            sequence: 4,
            snippet: "the parser change goes in the notes".into(),
        }],
    );
    app.panel = Some(Panel::Threads(list));
    let text = screen(&mut app, "chats-list");
    assert!(text.contains("every project"));
    assert!(text.contains("/ parser"));
    assert!(text.contains("in messages"));
    assert!(text.contains("dusk"));
}

#[test]
fn the_skill_diff_shows_its_lines_and_undo() {
    let mut app = test_app();
    let change = SkillChange {
        id: 7,
        skill: "deploy".into(),
        call_id: "c".into(),
        action: SkillSaveAction::Updated,
        reason: "check the tag first".into(),
        changed_at_ms: 0,
        undone: false,
        can_undo: true,
    };
    let line = |kind, text: &str| DiffLine {
        kind,
        text: text.into(),
    };
    let diff = SkillDiff {
        change: change.clone(),
        lines: vec![
            line(DiffKind::Same, "# Deploy"),
            line(DiffKind::Removed, "Push the tag."),
            line(DiffKind::Added, "Check the tag, then push it."),
        ],
        cut: false,
    };
    app.panel = Some(Panel::Sheet(Box::new(Sheet::SkillDiff {
        change,
        diff: Some(diff),
        error: None,
        row: 0,
    })));
    let text = screen(&mut app, "skill-diff");
    assert!(text.contains("+ Check the tag"));
    assert!(text.contains("u undo"));
}

#[test]
fn the_run_choice_lists_the_shell_blocks() {
    let mut app = test_app();
    app.panel = Some(Panel::Sheet(Box::new(Sheet::RunPick {
        blocks: vec!["cargo build".into(), "cargo test\ncargo fmt".into()],
        selected: 1,
        hits: Vec::new(),
    })));
    let text = screen(&mut app, "run-pick");
    assert!(text.contains("$ cargo fmt"));
    let Some(Panel::Sheet(sheet)) = &app.panel else {
        panic!("the sheet is open");
    };
    let Sheet::RunPick { hits, .. } = sheet.as_ref() else {
        panic!("the run choice is open");
    };
    assert_eq!(hits.iter().filter(|(_, block)| *block == 1).count(), 2);
}

#[test]
fn whats_new_names_the_version() {
    let mut app = test_app();
    app.panel = Some(Panel::Sheet(Box::new(Sheet::WhatsNew {
        from: Some("0.1.0".into()),
        row: 0,
    })));
    let text = screen(&mut app, "whats-new");
    assert!(text.contains(&format!("duskcode {}", dusk_core::app::VERSION)));
    assert!(text.contains("Updated from 0.1.0"));
}

#[test]
fn the_welcome_recommends_full_access_and_describes_every_mode() {
    let mut app = test_app();
    for page in Page::ALL {
        let welcome = Welcome::new(page, false, ApprovalPolicy::Ask, None);
        app.panel = Some(Panel::Sheet(Box::new(Sheet::Welcome(welcome))));
        let text = screen(&mut app, &format!("welcome-{page:?}").to_lowercase());
        if page == Page::Access {
            assert!(text.contains("Recommended if you don't want to be asked"));
            for policy in ApprovalPolicy::ALL {
                assert!(text.contains(policy.title()), "{policy:?}");
            }
            assert!(text.contains("Needs the Sandbox plugin"));
        }
    }
}
