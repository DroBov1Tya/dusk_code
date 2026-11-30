//! /diff: the changes of this chat's folder. A list of files with added and removed
//! lines, staged ones marked; Enter opens one as numbered green, red and grey lines. Above
//! them the branch and what git said, and the line or question of a git action.

use ratatui::text::{Line, Span};

use dusk_protocol::project::{ChangeKind, DiffKind};

use super::{frame::selectable, folder_sheet::Sheet};
use crate::app::{DiffView, GitAsk, GitBar, GitLine};
use crate::ui::text::format::printable;
use crate::ui::windows::{
    theme::{ACCENT, DOT, NEGATIVE, ON, POSITIVE, TEXT_MUTED, bold, dim, fg},
    wrap,
};

/// What the panel shows: the git lines, then the branches, the open file or the files.
pub fn sheet(view: &DiffView, width: usize) -> Sheet {
    let git = &view.git;
    let mut sheet = Sheet::new("changes", hints(view));
    header(&mut sheet, git, width);
    if let Some(row) = git.branches {
        let current = git.info.as_ref().and_then(|info| info.branch.as_deref());
        let branches = git.info.as_ref().map_or(&[][..], |info| &info.branches);
        for (index, branch) in branches.iter().enumerate() {
            let mark = if Some(branch.as_str()) == current {
                "current "
            } else {
                ""
            };
            let line = selectable(
                vec![Span::raw(format!(
                    " {}",
                    wrap::clip(branch, width.saturating_sub(12))
                ))],
                Span::styled(mark.to_owned(), dim()),
                index == row,
            );
            sheet.row(line, index, index == row);
        }
        return sheet;
    }
    if view.open {
        sheet.lines.extend(file(view, width));
        sheet.top = Some(view.scroll);
        return sheet;
    }
    for (index, line) in list(view, width).into_iter().enumerate() {
        sheet.row(line, index, index == view.selected);
    }
    sheet
}

fn hints(view: &DiffView) -> String {
    let git = &view.git;
    match (&git.asking, &git.line) {
        (Some(_), _) => return "y yes  any other key no".into(),
        (None, Some(GitLine::Commit(_))) => return "enter commit  esc cancel".into(),
        (None, Some(GitLine::Branch(_))) => {
            return "enter make the branch and switch to it  esc cancel".into();
        }
        (None, None) => {}
    }
    if git.branches.is_some() {
        return "enter switch to it  any other key back".into();
    }
    let actions = match git.project {
        Some(_) => {
            "  s stage/unstage  a all  c commit  x discard  f fetch  l pull  p push  b branch  w switch"
        }
        None => "",
    };
    match view.open {
        true => format!("up/down pgup/pgdn scroll{actions}  esc back to the files"),
        false => format!("enter open{actions}  r reload  esc close"),
    }
}

/// The branch with its upstream count, what git said, and the line or question asked.
fn header(sheet: &mut Sheet, git: &GitBar, width: usize) {
    match (&git.project, &git.info) {
        (Some(_), Some(info)) => {
            let branch = info.branch.clone().unwrap_or_else(|| "detached".into());
            let mut spans = vec![Span::styled(format!(" \u{2387} {branch}"), bold(ACCENT))];
            if let Some((ahead, behind)) = info.ahead_behind {
                spans.push(Span::styled(
                    format!("  \u{2191}{ahead} \u{2193}{behind}"),
                    dim(),
                ));
            }
            spans.push(Span::styled(
                format!("  {DOT} {} staged", git.staged_count()),
                dim(),
            ));
            sheet.lines.push(Line::from(spans));
        }
        (Some(_), None) => {}
        (None, _) => {
            if let Some(why) = &git.why {
                sheet.words(&format!("Git: {why}"), dim(), width);
            }
        }
    }
    sheet.note(&git.note, width);
    match &git.asking {
        Some(GitAsk::Push) => sheet.words(&git.push_question(), bold(ACCENT), width),
        Some(GitAsk::Discard(path)) => sheet.words(
            &format!(
                "Discard the changes of {path}? Its uncommitted changes are lost; a new file \
                 is deleted. This cannot be undone."
            ),
            bold(NEGATIVE),
            width,
        ),
        None => {}
    }
    if let Some(line) = &git.line {
        let (label, input) = match line {
            GitLine::Commit(input) => (format!("Commit {}", git.staged_count()), input),
            GitLine::Branch(input) => ("New branch".to_owned(), input),
        };
        sheet
            .lines
            .push(super::folder_sheet::field(&label, input, true, false, width));
    }
    sheet.blank();
}

pub fn list(view: &DiffView, width: usize) -> Vec<Line<'static>> {
    view.files
        .iter()
        .enumerate()
        .map(|(index, file)| {
            let counts = format!("+{} \u{2212}{} ", file.added, file.removed);
            let staged = match view.git.staged(&file.path) {
                true => Span::styled(format!("{ON} "), fg(POSITIVE)),
                false => Span::raw("  "),
            };
            selectable(
                vec![
                    Span::styled(
                        format!(" {} ", letter(file.kind)),
                        fg(kind_color(file.kind)),
                    ),
                    staged,
                    Span::raw(wrap::clip(&file.path, width.saturating_sub(20))),
                ],
                Span::styled(counts, dim()),
                index == view.selected,
            )
        })
        .collect()
}

/// One file: its name, then every hunk with the line numbers of both sides.
pub fn file(view: &DiffView, width: usize) -> Vec<Line<'static>> {
    let Some(file) = view.files.get(view.selected) else {
        return Vec::new();
    };
    let mut lines = vec![Line::from(vec![
        Span::styled(format!(" {} ", file.path), bold(ACCENT)),
        Span::styled(format!("+{}", file.added), fg(POSITIVE)),
        Span::raw(" "),
        Span::styled(format!("\u{2212}{}", file.removed), fg(NEGATIVE)),
    ])];
    if file.hunks.is_empty() {
        let note = if file.binary {
            "binary, or too large to show"
        } else {
            "no lines to show"
        };
        lines.push(Line::from(Span::styled(format!(" {note}"), dim())));
    }
    let room = width.saturating_sub(14);
    for hunk in &file.hunks {
        lines.push(Line::from(Span::styled(
            format!(" {}", wrap::clip(&hunk.header, width.saturating_sub(2))),
            fg(TEXT_MUTED),
        )));
        for line in &hunk.lines {
            let (sign, color) = match line.kind {
                DiffKind::Added => ('+', Some(POSITIVE)),
                DiffKind::Removed => ('\u{2212}', Some(NEGATIVE)),
                DiffKind::Context => (' ', None),
            };
            let number = |n: Option<u32>| n.map_or("    ".to_owned(), |n| format!("{n:>4}"));
            let text = wrap::clip(&printable(&line.text), room);
            let body = match color {
                Some(color) => Span::styled(format!("{sign} {text}"), fg(color)),
                None => Span::styled(format!("{sign} {text}"), fg(TEXT_MUTED)),
            };
            lines.push(Line::from(vec![
                Span::styled(
                    format!(" {} {} ", number(line.old), number(line.new)),
                    dim(),
                ),
                body,
            ]));
        }
    }
    lines
}

fn letter(kind: ChangeKind) -> char {
    match kind {
        ChangeKind::Added => 'A',
        ChangeKind::Modified => 'M',
        ChangeKind::Deleted => 'D',
        ChangeKind::Renamed => 'R',
        ChangeKind::Untracked => 'U',
        ChangeKind::Conflicted => '!',
    }
}

fn kind_color(kind: ChangeKind) -> ratatui::style::Color {
    match kind {
        ChangeKind::Added | ChangeKind::Untracked => POSITIVE,
        ChangeKind::Deleted | ChangeKind::Conflicted => NEGATIVE,
        _ => ACCENT,
    }
}
