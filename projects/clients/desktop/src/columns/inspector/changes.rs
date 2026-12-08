//! What the shown chat changed: the files of its own folder with the lines added and
//! removed in each, the other branches its agents work on, and the pull requests they
//! opened or linked. A file opens the full view of the changes on it; the last row opens
//! the full view as a whole, where the repository's branch, commit and push are.

use crate::ui::Reported;
use gpui_kit::{component::ActiveTheme, *};

use dusk_protocol::project::{ChatBranch, ChatChanges, DiffStat, FileDiff};

use crate::{
    columns::{
        inspector::{
            git::{change_color, change_letter},
            pulls::grouped,
        },
        sidebar::pulls,
    },
    ui::{Type, icons, widgets},
    workspace::Workspace,
};

/// "3 files · +177 −50" over every branch; "2 pull requests" beside it when there are some.
pub fn summary(changes: &ChatChanges) -> Option<String> {
    let stat = total(changes);
    let lines = (stat.added + stat.removed > 0).then(|| {
        format!(
            "{} \u{00B7} +{} \u{2212}{}",
            widgets::count(stat.files as usize, "file"),
            grouped(stat.added),
            grouped(stat.removed)
        )
    });
    let pulls =
        (!changes.pulls.is_empty()).then(|| widgets::count(changes.pulls.len(), "pull request"));
    let parts: Vec<String> = lines.into_iter().chain(pulls).collect();
    (!parts.is_empty()).then(|| parts.join(" \u{00B7} "))
}

fn total(changes: &ChatChanges) -> DiffStat {
    changes
        .branches
        .iter()
        .fold(DiffStat::default(), |sum, branch| DiffStat {
            files: sum.files + branch.stat.files,
            added: sum.added + branch.stat.added,
            removed: sum.removed + branch.stat.removed,
        })
}

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let project = ws.project_dir();
    // The chat's own folder is listed file by file; the other branches as rows.
    let others: Vec<&ChatBranch> = ws
        .chat_changes
        .iter()
        .flat_map(|changes| &changes.branches)
        .filter(|branch| project.as_ref() != Some(&branch.dir))
        .collect();
    let pulls = ws
        .chat_changes
        .as_ref()
        .map_or(&[][..], |changes| &changes.pulls[..]);
    let mut column = div().flex().flex_col();
    if ws.chat_files.is_empty() && others.is_empty() && pulls.is_empty() {
        column = column.child(widgets::muted(
            "The branches this chat works on and its pull requests show here.",
            cx,
        ));
    }
    for (index, file) in ws.chat_files.iter().enumerate() {
        column = column.child(file_row(index, file, cx));
    }
    for (index, branch) in others.into_iter().enumerate() {
        column = column.child(branch_row(index, branch, cx));
    }
    if !pulls.is_empty() {
        let mut list = div().flex().flex_col().px_1().pt_1();
        for (index, kept) in pulls.iter().enumerate() {
            list = list.child(match &kept.pull {
                Some(pull) => pulls::row(index, &kept.repository, pull, cx),
                None => pulls::unread_row(index, kept, cx),
            });
        }
        column = column.child(list);
    }
    // The full view stays in reach with nothing changed: the branches and the commit
    // box are there too.
    if ws.has_repository() {
        let muted = cx.theme().muted_foreground;
        column = column.child(
            widgets::row("changes-all", false, cx)
                .text_color(muted)
                .child(widgets::icon(
                    gpui_kit::component::Icon::default().path(icons::MAXIMIZE),
                    muted,
                ))
                .child(div().small().child("View all changes"))
                .on_press(
                    "inspector.open_changes",
                    cx.listener(|ws, _, _, cx| ws.open_review(cx)),
                ),
        );
    }
    column
}

/// A file of the chat's folder: its name, its folder, and its added and removed lines.
/// A click opens the full view on it.
fn file_row(index: usize, file: &FileDiff, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let theme = cx.theme();
    let (muted, added, removed) = (theme.muted_foreground, theme.success, theme.danger);
    let (folder, name) = match file.path.rsplit_once('/') {
        Some((folder, name)) => (folder.to_owned(), name.to_owned()),
        None => (String::new(), file.path.clone()),
    };
    let path = file.path.clone();
    widgets::row(("chat-file", index), false, cx)
        .child(
            div()
                .w(px(12.))
                .flex_none()
                .meta()
                .text_color(change_color(file.kind, cx))
                .child(change_letter(file.kind)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_row()
                .items_baseline()
                .gap_1()
                .child(div().flex_none().small().child(name))
                .child(
                    div()
                        .min_w_0()
                        .meta()
                        .text_color(muted)
                        .truncate()
                        .child(folder),
                ),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .flex_row()
                .gap_1()
                .meta()
                .children((file.added > 0).then(|| {
                    div()
                        .text_color(added)
                        .child(format!("+{}", grouped(file.added)))
                }))
                .children((file.removed > 0).then(|| {
                    div()
                        .text_color(removed)
                        .child(format!("\u{2212}{}", grouped(file.removed)))
                })),
        )
        .on_press(
            "inspector.open_change",
            cx.listener(move |ws, _, _, cx| ws.open_review_on(path.clone(), cx)),
        )
}

/// A branch an agent works on in a worktree: its name, the folder it is checked out in,
/// its lines and files.
fn branch_row(index: usize, branch: &ChatBranch, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let theme = cx.theme();
    let (muted, added, removed) = (theme.muted_foreground, theme.success, theme.danger);
    let name = branch
        .branch
        .clone()
        .unwrap_or_else(|| "detached".to_owned());
    let place = match &branch.base {
        Some(base) => format!("from {base}"),
        None => "the chat's folder".to_owned(),
    };
    let folder = branch
        .dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stat = branch.stat;
    widgets::row(("chat-branch", index), false, cx)
        .cursor_default()
        .h_auto()
        .py_1()
        .child(widgets::icon(
            gpui_kit::component::Icon::default().path(icons::GIT_BRANCH),
            muted,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().small().truncate().child(name))
                .child(
                    div()
                        .meta()
                        .text_color(muted)
                        .truncate()
                        .child(format!("{folder} \u{00B7} {place}")),
                ),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .items_end()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .small()
                        .child(
                            div()
                                .text_color(added)
                                .child(format!("+{}", grouped(stat.added))),
                        )
                        .child(
                            div()
                                .text_color(removed)
                                .child(format!("\u{2212}{}", grouped(stat.removed))),
                        ),
                )
                .child(
                    div()
                        .meta()
                        .text_color(muted)
                        .child(widgets::count(stat.files, "file")),
                ),
        )
}

impl Workspace {
    /// Reads what the shown chat changed again: its branches and pull requests, and the
    /// files of its own folder.
    pub fn load_chat_changes(&mut self, cx: &mut Context<Self>) {
        let Some(thread_id) = self.shown.clone() else {
            return;
        };
        let (asked, files_of, files_asked) =
            (thread_id.clone(), thread_id.clone(), thread_id.clone());
        self.core.call(
            cx,
            move |client| async move { client.work().diff(&files_of, None).await },
            move |ws, result, cx| {
                if ws.shown.as_deref() != Some(files_asked.as_str()) {
                    return;
                }
                // A folder outside any repository has no changes to list.
                ws.chat_files = result.unwrap_or_default();
                cx.notify();
            },
        );
        self.core.call(
            cx,
            move |client| async move { client.work().chat_changes(&thread_id).await },
            move |ws, result, cx| match result {
                Ok(changes) if ws.shown.as_deref() == Some(asked.as_str()) => {
                    ws.chat_changes = Some(changes);
                    cx.notify();
                }
                Ok(_) => {}
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
