//! The full view of the project's changes in the middle column, opened from the Changes
//! module of the right column: the files on the left with their added and removed lines
//! and the repository's branches under them, the chosen file's diff on the right with
//! line numbers and green, red and grey lines, as an editor shows it. The core reads and
//! caps the diff.

mod diff;
mod files;
mod git;

pub use git::{GitConfirm, confirm as git_confirm};

use crate::ui::Reported;
use diff::diff;
use files::{files, stat};

use dusk_protocol::project::{DiffLine, FileDiff};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName,
        button::{Button, ButtonVariants},
    },
    *,
};

use crate::{
    ui::{Type, widgets},
    workspace::{Center, Workspace},
};

const SIDE_WIDTH: f32 = 300.;

#[derive(Clone, PartialEq)]
enum Row {
    Hunk(String),
    Line(DiffLine),
}

pub struct Review {
    pub files: Vec<FileDiff>,
    pub selected: usize,
    pub loading: bool,
    rows: Vec<Row>,
    list: ListState,
    pub git: git::GitBox,
    /// The file to show once the changes are read, as the Changes module asked.
    wanted: Option<String>,
}

impl Review {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            git: git::GitBox::new(window, cx),
            files: Vec::new(),
            selected: 0,
            loading: false,
            rows: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(600.)),
            wanted: None,
        }
    }

    /// The next file, or the one before it for -1; the first and last stay put.
    pub fn step(&mut self, delta: isize) {
        let next = self.selected.saturating_add_signed(delta);
        if next < self.files.len() {
            self.select(next);
        }
    }

    /// The rows of the chosen file, and the list measured anew.
    fn select(&mut self, index: usize) {
        self.selected = index.min(self.files.len().saturating_sub(1));
        self.rows = self
            .files
            .get(self.selected)
            .map(|file| {
                file.hunks
                    .iter()
                    .flat_map(|hunk| {
                        std::iter::once(Row::Hunk(hunk.header.clone()))
                            .chain(hunk.lines.iter().cloned().map(Row::Line))
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.list.reset(self.rows.len());
    }
}

pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (border, muted, success, danger) = (
        theme.border,
        theme.muted_foreground,
        theme.success,
        theme.danger,
    );
    let (added, removed): (u64, u64) = ws
        .review
        .files
        .iter()
        .fold((0, 0), |(a, r), file| (a + file.added, r + file.removed));
    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .h(px(crate::ui::size::BAR))
        .flex_none()
        .border_b_1()
        .border_color(border)
        .child(
            Button::new("review-back")
                .ghost()
                .icon(IconName::ArrowLeft)
                .label("Chat")
                .on_press(
                    "review.back",
                    cx.listener(|ws, _, _, cx| {
                        ws.center = Center::Chat;
                        cx.notify();
                    }),
                ),
        )
        .child(
            div()
                .body()
                .font_weight(FontWeight::SEMIBOLD)
                .child("Changes"),
        )
        .child(stat(
            ws.review.files.len(),
            added,
            removed,
            muted,
            success,
            danger,
        ))
        .child(div().flex_1())
        .child(
            Button::new("review-refresh")
                .ghost()
                .icon(IconName::RefreshCw)
                .tooltip("Read the changes again")
                .on_press(
                    "review.refresh",
                    cx.listener(|ws, _, _, cx| ws.open_review(cx)),
                ),
        );
    let diff = if ws.review.files.is_empty() {
        let state = if ws.review.loading {
            widgets::muted("Reading the changes...", cx)
        } else {
            crate::ui::empty(
                Icon::default().path(crate::ui::icons::GIT_COMPARE),
                "Nothing to review: the work tree matches the last commit.",
                Some(
                    crate::ui::action("review-empty-again", "Check again").on_press(
                        "review.refresh",
                        cx.listener(|ws, _, _, cx| ws.open_review(cx)),
                    ),
                ),
                cx,
            )
        };
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .child(state)
            .into_any_element()
    } else {
        diff(ws, cx).into_any_element()
    };
    // The files, and the repository's branch, pull requests and branches under them.
    let side = div()
        .id("review-side")
        .w(px(SIDE_WIDTH))
        .flex_shrink_0()
        .h_full()
        .overflow_y_scroll()
        .border_r_1()
        .border_color(border)
        .py_2()
        .child(files(ws, cx))
        .child(crate::columns::inspector::git::render(ws, cx));
    let body = div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_row()
        .child(side)
        .child(diff);
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(header)
        .child(git::bar(ws, window, cx))
        .child(body)
}

impl Workspace {
    /// Opens the full view of the changes on one file.
    pub fn open_review_on(&mut self, path: String, cx: &mut Context<Self>) {
        match self.review.files.iter().position(|file| file.path == path) {
            Some(at) => self.review.select(at),
            None => self.review.wanted = Some(path),
        }
        self.open_review(cx);
    }

    /// Opens the full view of the chosen project's changes and reads them.
    pub fn open_review(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.project.clone() else {
            return;
        };
        self.center = Center::Review;
        self.load_git(cx);
        // A folder that is not a repository has no diff; its side lists the
        // repositories inside it.
        if self
            .git
            .as_ref()
            .is_some_and(|git| git.branch.is_none() && git.branches.is_empty())
        {
            self.review.files.clear();
            self.review.select(0);
            cx.notify();
            return;
        }
        self.review.loading = true;
        cx.notify();
        self.core.call(
            cx,
            move |client| async move { client.projects().diff(&id, None).await },
            |ws, result, cx| {
                ws.review.loading = false;
                match result {
                    Ok(files) => {
                        let keep = ws.review.wanted.take().or_else(|| {
                            ws.review
                                .files
                                .get(ws.review.selected)
                                .map(|file| file.path.clone())
                        });
                        ws.review.files = files;
                        let at = keep
                            .and_then(|path| ws.review.files.iter().position(|f| f.path == path))
                            .unwrap_or(0);
                        ws.review.select(at);
                        cx.notify();
                    }
                    Err(error) => ws.fail(error, cx),
                }
            },
        );
    }
}
