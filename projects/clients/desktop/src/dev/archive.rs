//! `fake=archive`: an archive of two projects and five chats under three projects and
//! none, one of them selected, and the Undo offered for one just archived.

use dusk_protocol::project::{Archive, ArchivedChat, ArchivedProject, Project};
use gpui_kit::*;

use crate::{pages::archive::Entry, workspace::Workspace};

pub fn fake(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    let now = chrono::Utc::now().timestamp_millis();
    let hour = 3_600_000;
    let project = |id: &str, name: &str, ago: i64, chats: usize, schedules: u32| ArchivedProject {
        project: Project {
            id: id.to_owned(),
            name: name.to_owned(),
            description: String::new(),
            dir: format!("/Users/me/code/{id}").into(),
            created_at: 0,
        },
        archived_at: now - ago * hour,
        chats: (0..chats).map(|n| format!("{id}-{n}")).collect(),
        schedules,
    };
    let chat =
        |id: &str, title: &str, project: Option<&str>, ago: i64, messages: u32| ArchivedChat {
            id: id.to_owned(),
            title: Some(title.to_owned()),
            dir: None,
            project_id: project.map(str::to_owned),
            project_name: project.map(str::to_owned),
            archived_at: now - ago * hour,
            messages,
        };
    ws.archive.list = Archive {
        projects: vec![
            project("old-site", "old-site", 5, 12, 2),
            project("prototype", "prototype", 70, 3, 0),
        ],
        chats: vec![
            chat("a1", "Fix the flaky login test", Some("webapp"), 1, 24),
            chat("a2", "Try a faster JSON parser", Some("webapp"), 30, 8),
            chat("a3", "Draft the release notes", Some("docs"), 48, 15),
            chat("a4", "Why is the build slow on CI", None, 96, 41),
            chat("a5", "Rename the config keys", Some("webapp"), 200, 6),
        ],
    };
    ws.archive.picked.insert(Entry::Chat("a2".to_owned()));
    ws.archive.undo = Some((
        std::time::Instant::now(),
        Entry::Chat("a1".to_owned()),
        "Archived \"Fix the flaky login test\"".to_owned(),
    ));
    cx.notify();
}
