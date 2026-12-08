//! What the shown chat changed: each branch it and its agents work on with the lines added
//! and removed there and how many files, and the pull requests they opened or linked. The
//! chat's own folder opens the review of its changes; a pull request opens its page.

use crate::ui::Reported;
use gpui_kit::{component::ActiveTheme, prelude::FluentBuilder, *};

use dusk_protocol::project::{ChatBranch, ChatChanges, DiffStat};

use crate::{
    columns::{inspector::pulls::grouped, sidebar::pulls},
    ui::{Type, icons, widgets},
    workspace::Workspace,
};

/// "+177 −50" over every branch; "2 pull requests" beside it when there are some.
pub fn summary(changes: &ChatChanges) -> Option<String> {
    let stat = total(changes);
    let lines = (stat.added + stat.removed > 0)
        .then(|| format!("+{} \u{2212}{}", grouped(stat.added), grouped(stat.removed)));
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
    let Some(changes) = ws
        .chat_changes
        .as_ref()
        .filter(|changes| !changes.branches.is_empty() || !changes.pulls.is_empty())
    else {
        return div().child(widgets::muted(
            "The branches this chat works on and its pull requests show here.",
            cx,
        ));
    };
    let project = ws.project_dir();
    let mut column = div().flex().flex_col();
    for (index, branch) in changes.branches.iter().enumerate() {
        let own = project.as_ref() == Some(&branch.dir);
        column = column.child(branch_row(index, branch, own, cx));
    }
    if !changes.pulls.is_empty() {
        let mut list = div().flex().flex_col().px_1().pt_1();
        for (index, kept) in changes.pulls.iter().enumerate() {
            list = list.child(match &kept.pull {
                Some(pull) => pulls::row(index, &kept.repository, pull, cx),
                None => pulls::unread_row(index, kept, cx),
            });
        }
        column = column.child(list);
    }
    column
}

/// A branch: its name, the folder it is checked out in, its lines and files. The chat's
/// own folder opens the review of its changes.
fn branch_row(
    index: usize,
    branch: &ChatBranch,
    own: bool,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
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
        .when(!own, |row| row.cursor_default())
        .when(own, |row| {
            row.on_press(
                "inspector.open_branch",
                cx.listener(|ws, _, _, cx| ws.open_review(cx)),
            )
        })
}

impl Workspace {
    /// Reads what the shown chat changed again.
    pub fn load_chat_changes(&mut self, cx: &mut Context<Self>) {
        let Some(thread_id) = self.shown.clone() else {
            return;
        };
        let asked = thread_id.clone();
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
