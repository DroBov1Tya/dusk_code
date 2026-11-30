//! /files and a store listing's contents: the tabs, the rows of each, and the viewer. A
//! file is data: control characters are blanked so it cannot steer the terminal; markdown
//! is drawn as the transcript draws it, other text numbered in the code colour.

use ratatui::text::{Line, Span};

use dusk_protocol::project::{ChangeKind, OutputKind};

use super::{frame::selectable, folder_sheet::Sheet};
use crate::app::{ContentsView, FilesTab, FilesView, Viewer, compact_number};
use crate::ui::text::format::printable;
use crate::ui::windows::{
    markdown,
    theme::{ACCENT, CODE, DOT, DUSK, NEGATIVE, POSITIVE, TEXT, bold, dim, fg, thought},
    wrap,
};

/// The most text a viewer holds, as the source reader; the rest is left to the file's
/// own app, so a large file does not slow each draw.
pub const MAX_SHOWN: usize = 1024 * 1024;

pub fn sheet(view: &FilesView, width: usize) -> Sheet {
    if let Some(viewer) = &view.viewer {
        let mut sheet = Sheet::new(
            "file",
            "up/down pgup/pgdn scroll  any other key back to the list",
        );
        sheet.lines = lines(viewer, width);
        sheet.top = Some(viewer.row);
        return sheet;
    }
    let hints = match (view.tab, view.deleting) {
        (_, true) => "y deletes the file  any other key keeps it",
        (FilesTab::Project, false) => "enter open  backspace up  tab changes, outputs  esc close",
        (FilesTab::Changed, false) => "enter open  tab outputs, files  esc close",
        (FilesTab::Outputs, false) => {
            "enter read  o open in its app  d delete  tab files, changes  esc close"
        }
    };
    let mut sheet = Sheet::new("files", hints);
    let mut tabs = vec![Span::raw(" ")];
    for (at, tab) in FilesTab::ALL.into_iter().enumerate() {
        if at > 0 {
            tabs.push(Span::styled(format!(" {DOT} "), dim()));
        }
        let style = if tab == view.tab { bold(ACCENT) } else { dim() };
        tabs.push(Span::styled(tab.label(), style));
    }
    sheet.lines.push(Line::from(tabs));
    if view.tab == FilesTab::Project
        && let Some(root) = &view.root
    {
        let shown = match view.folder.as_str() {
            "" => root.display().to_string(),
            folder => format!("{}/{folder}", root.display()),
        };
        sheet.words(&shown, dim(), width);
    }
    sheet.note(&view.note, width);
    sheet.blank();
    let room = width.saturating_sub(24);
    match view.tab {
        FilesTab::Project => {
            if !view.folder.is_empty() {
                let line = selectable(
                    vec![Span::styled("   ..", fg(DUSK))],
                    Span::styled("up ".to_owned(), dim()),
                    view.selected == 0,
                );
                sheet.row(line, 0, view.selected == 0);
            }
            let skip = usize::from(!view.folder.is_empty());
            for (at, entry) in view.entries.iter().enumerate() {
                let row = at + skip;
                let name = entry.path.rsplit('/').next().unwrap_or(&entry.path);
                let (name, style) = match entry.is_dir {
                    true => (format!("{name}/"), fg(DUSK)),
                    false => (name.to_owned(), fg(TEXT)),
                };
                let line = selectable(
                    vec![
                        change_mark(entry.change),
                        Span::styled(wrap::clip(&printable(&name), room), style),
                    ],
                    Span::raw(" "),
                    row == view.selected,
                );
                sheet.row(line, row, row == view.selected);
            }
            if view.entries.is_empty() && view.root.is_some() {
                sheet.words("An empty folder.", thought(), width);
            }
        }
        FilesTab::Changed => {
            if view.changed.is_empty() {
                sheet.words(
                    "No commands of this chat changed a file yet.",
                    thought(),
                    width,
                );
            }
            for (row, change) in view.changed.iter().enumerate() {
                let line = selectable(
                    vec![
                        change_mark(Some(change.kind)),
                        Span::raw(wrap::clip(&printable(&change.path), room)),
                    ],
                    Span::raw(" "),
                    row == view.selected,
                );
                sheet.row(line, row, row == view.selected);
            }
        }
        FilesTab::Outputs => {
            if view.outputs.is_empty() {
                sheet.words(
                    "The agents have not written an output yet.",
                    thought(),
                    width,
                );
            }
            for (row, output) in view.outputs.iter().enumerate() {
                let name = output
                    .path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let kind = match output.kind {
                    OutputKind::Text => "text",
                    OutputKind::Image => "image",
                    OutputKind::Document => "document",
                    OutputKind::Other => "file",
                };
                let right = match view.deleting && row == view.selected {
                    true => Span::styled("press y to delete it ".to_owned(), fg(NEGATIVE)),
                    false => Span::styled(
                        format!(
                            "{} {DOT} {kind} {DOT} {} ",
                            compact_number(output.bytes),
                            moment(output.modified)
                        ),
                        dim(),
                    ),
                };
                let line = selectable(
                    vec![Span::raw(format!(
                        "   {}",
                        wrap::clip(&printable(&name), room)
                    ))],
                    right,
                    row == view.selected,
                );
                sheet.row(line, row, row == view.selected);
            }
        }
    }
    sheet
}

pub fn contents(view: &ContentsView, width: usize) -> Sheet {
    if let Some(viewer) = &view.viewer {
        let mut sheet = Sheet::new(
            "listing file",
            "up/down pgup/pgdn scroll  any other key back to the files",
        );
        sheet.lines = lines(viewer, width);
        sheet.top = Some(viewer.row);
        return sheet;
    }
    let mut sheet = Sheet::new("listing files", "enter read  esc back to the workshop");
    sheet.lines.push(Line::from(vec![
        Span::styled(format!(" {}", printable(&view.name)), bold(TEXT)),
        Span::styled(format!("  from {}", printable(&view.source)), dim()),
    ]));
    if let Some(contents) = &view.contents {
        let what = match contents.installed {
            true => "the copy installed here, edits included".to_owned(),
            false => {
                let short: String = contents.package_sha256.chars().take(12).collect();
                format!("the package as the list names it, sha256 {short}")
            }
        };
        sheet.words(&what, dim(), width);
    }
    if let Some(error) = &view.error {
        sheet.words(error, fg(NEGATIVE), width);
    }
    sheet.blank();
    match &view.contents {
        None if view.error.is_none() => sheet.words("Reading the files\u{2026}", thought(), width),
        None => {}
        Some(contents) => {
            for (row, file) in contents.files.iter().enumerate() {
                let line = selectable(
                    vec![Span::raw(format!(
                        "   {}",
                        wrap::clip(&printable(&file.path), width.saturating_sub(16))
                    ))],
                    Span::styled(format!("{} ", compact_number(file.size)), dim()),
                    row == view.selected,
                );
                sheet.row(line, row, row == view.selected);
            }
        }
    }
    sheet
}

/// A file to read: its name, then its text.
pub fn lines(viewer: &Viewer, width: usize) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::from(Span::styled(
            format!(" {}", wrap::clip(&printable(&viewer.title), width)),
            bold(TEXT),
        )),
        Line::raw(""),
    ];
    let Some(text) = &viewer.text else {
        lines.push(Line::styled(
            " Not text, so it is not shown here; open it in its own app.",
            dim(),
        ));
        return lines;
    };
    let (text, cut) = cap(text);
    if viewer.markdown() {
        let text = text.lines().map(printable).collect::<Vec<_>>().join("\n");
        lines.extend(markdown::render(&text, width.saturating_sub(1)));
    } else {
        let room = width.saturating_sub(7);
        for (number, line) in text.lines().enumerate() {
            for (part, piece) in wrap::chars(&printable(line), room).into_iter().enumerate() {
                let gutter = match part {
                    0 => format!(" {:>4} ", number + 1),
                    _ => "      ".to_owned(),
                };
                lines.push(Line::from(vec![
                    Span::styled(gutter, dim()),
                    Span::styled(piece, fg(CODE)),
                ]));
            }
        }
    }
    if cut || viewer.truncated {
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            " The file is longer; the rest is not shown here.",
            dim(),
        ));
    }
    lines
}

/// At most `MAX_SHOWN` bytes of the text, cut at a character.
fn cap(text: &str) -> (&str, bool) {
    if text.len() <= MAX_SHOWN {
        return (text, false);
    }
    let mut end = MAX_SHOWN;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[..end], true)
}

fn change_mark(change: Option<ChangeKind>) -> Span<'static> {
    let (letter, color) = match change {
        None => return Span::raw("   "),
        Some(ChangeKind::Added | ChangeKind::Untracked) => ('A', POSITIVE),
        Some(ChangeKind::Deleted) => ('D', NEGATIVE),
        Some(ChangeKind::Conflicted) => ('!', NEGATIVE),
        Some(ChangeKind::Renamed) => ('R', ACCENT),
        Some(ChangeKind::Modified) => ('M', ACCENT),
    };
    Span::styled(format!(" {letter} "), fg(color))
}

fn moment(ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map_or("?".into(), |at| at.format("%-d %b %H:%M").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file is data: an escape sequence in it must not reach the terminal.
    #[test]
    fn control_characters_in_a_viewed_file_are_blanked() {
        let viewer = Viewer::new(
            "log\u{1b}[2J.txt".into(),
            Some("ok\u{1b}]0;title\u{7}\nnext".into()),
        );
        let drawn: String = lines(&viewer, 60)
            .iter()
            .flat_map(|line| line.spans.iter().map(|span| span.content.to_string()))
            .collect();
        assert!(!drawn.chars().any(char::is_control), "{drawn:?}");
        assert!(drawn.contains("   2 next"), "{drawn:?}");
    }
}
