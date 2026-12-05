//! The project graph as text: the header, then the level walked to, one at a time: the
//! file list with a mark per file, one file with its leaves and the nodes that call
//! out, or who uses a node. Every name and summary is model text: drawn as plain text,
//! control characters blanked.

use ratatui::text::{Line, Span};

use dusk_protocol::project::{GraphLink, GraphMark};

use super::{super::frame::selectable, Sheet};
use crate::app::{FileFocus, FileRow, GraphLevel, GraphRow, GraphView, UsersFocus};
use crate::ui::text::format::printable;
use crate::ui::windows::{
    theme::{
        ACCENT, DONE, DOT, ELLIPSIS, OFF, ON, POSITIVE, TEXT, TEXT_MUTED, WARNING, bold, dim, fg,
        thought,
    },
    wrap,
};

#[cfg(test)]
mod tests;

pub fn sheet(view: &GraphView, width: usize) -> Sheet {
    let mut sheet = Sheet::new("project graph", hints(view));
    header(&mut sheet, view, width);
    sheet.note(&view.note, width);
    match &view.level {
        GraphLevel::Files => files(&mut sheet, view, width),
        GraphLevel::Loading(what) => {
            sheet.blank();
            sheet.words(&format!("Reading {what}{ELLIPSIS}"), thought(), width);
        }
        GraphLevel::File(focus) => file(&mut sheet, focus, width),
        GraphLevel::Users(focus) => users(&mut sheet, focus, width),
    }
    sheet
}

fn hints(view: &GraphView) -> &'static str {
    match &view.level {
        GraphLevel::Files if view.filter.is_some() => "type to search  enter open  esc stop",
        GraphLevel::Files => "enter open  / search  esc close",
        GraphLevel::Loading(_) => "esc back",
        GraphLevel::File(_) => "enter follow  u who uses it  esc back",
        GraphLevel::Users(_) => "enter open  u who uses it  esc back",
    }
}

/// The project's name and how much the graph covers; cut to a short count when narrow.
fn header(sheet: &mut Sheet, view: &GraphView, width: usize) {
    let name = view
        .project
        .as_ref()
        .map_or_else(String::new, |(_, name)| printable(name));
    let Some(overview) = &view.overview else {
        if !name.is_empty() {
            sheet
                .lines
                .push(Line::styled(format!(" {name}"), bold(TEXT)));
        }
        return;
    };
    let full = overview.headline();
    let headline = match name.chars().count() + full.chars().count() + 4 <= width {
        true => full,
        false => format!(
            "{}/{} files {DOT} {} stale",
            overview.described,
            overview.files.len(),
            overview.stale
        ),
    };
    let room = width.saturating_sub(1);
    let name = wrap::clip(
        &name,
        room.saturating_sub(headline.chars().count() + 2).max(8),
    );
    let rest = room.saturating_sub(name.chars().count() + 2);
    sheet.lines.push(Line::from(vec![
        Span::styled(format!(" {name}"), bold(TEXT)),
        Span::styled(format!("  {}", wrap::clip(&headline, rest)), dim()),
    ]));
}

fn files(sheet: &mut Sheet, view: &GraphView, width: usize) {
    if let Some(filter) = &view.filter {
        sheet.lines.push(Line::from(vec![
            Span::styled(" / ", fg(ACCENT)),
            Span::raw(wrap::clip(&printable(filter), width.saturating_sub(4))),
            Span::styled("\u{258F}", fg(ACCENT)),
        ]));
    }
    let Some(overview) = &view.overview else {
        sheet.words(&format!("Reading the graph{ELLIPSIS}"), thought(), width);
        return;
    };
    if overview.described == 0 {
        sheet.blank();
        sheet.words(
            "No file is described yet. The agent writes the graph when asked: /graph starts it, /graph <path> describes one file.",
            thought(),
            width,
        );
    }
    let rows = view.list();
    if rows.is_empty() && view.filter.is_some() {
        sheet.words("Nothing matches.", thought(), width);
    }
    if !rows.is_empty() {
        sheet.blank();
    }
    let wide = width >= 60;
    for (row, item) in rows.into_iter().enumerate() {
        let chosen = row == view.selected;
        let line = match item {
            GraphRow::File(at) => {
                let Some(entry) = overview.files.get(at) else {
                    continue;
                };
                let right = match wide {
                    true => format!("{} nodes {DOT} {} lines ", entry.nodes, entry.lines),
                    false => String::new(),
                };
                let room = width.saturating_sub(5 + right.chars().count());
                selectable(
                    vec![
                        mark(entry.mark),
                        Span::raw(wrap::clip(&printable(&entry.path), room)),
                    ],
                    Span::styled(right, dim()),
                    chosen,
                )
            }
            GraphRow::Node(at) => {
                let Some(hit) = view.found.get(at) else {
                    continue;
                };
                let name = format!("{}#{}", hit.path, hit.node.as_deref().unwrap_or_default());
                let right = match wide {
                    true => format!("{} ", hit.kind),
                    false => String::new(),
                };
                let room = width.saturating_sub(5 + right.chars().count());
                selectable(
                    vec![
                        Span::styled(" # ", fg(ACCENT)),
                        Span::raw(wrap::clip(&printable(&name), room)),
                    ],
                    Span::styled(printable(&right), dim()),
                    chosen,
                )
            }
        };
        sheet.row(line, row, chosen);
    }
    if wide && overview.described > 0 && view.filter.is_none() {
        sheet.blank();
        sheet.lines.push(Line::from(vec![
            Span::raw(" "),
            mark(GraphMark::Described),
            Span::styled("described  ", dim()),
            mark(GraphMark::Stale),
            Span::styled("stale  ", dim()),
            mark(GraphMark::Missing),
            Span::styled("not described", dim()),
        ]));
    }
}

/// Described, stale (the file changed since), or not described yet.
fn mark(mark: GraphMark) -> Span<'static> {
    let (glyph, style) = match mark {
        GraphMark::Described => (DONE, fg(POSITIVE)),
        GraphMark::Stale => (ON, fg(WARNING)),
        GraphMark::Missing => (OFF, fg(TEXT_MUTED)),
    };
    Span::styled(format!(" {glyph} "), style)
}

fn file(sheet: &mut Sheet, focus: &FileFocus, width: usize) {
    let file = &focus.file;
    let rows = focus.rows();
    let chosen = |row: FileRow| rows.get(focus.selected) == Some(&row);
    let room = width.saturating_sub(4);
    sheet.blank();
    let line = selectable(
        vec![
            mark(file.mark),
            Span::styled(wrap::clip(&printable(&file.path), room), bold(TEXT)),
        ],
        Span::styled(format!("{} lines ", file.lines), dim()),
        chosen(FileRow::File),
    );
    sheet.row(line, 0, chosen(FileRow::File));
    match file.mark {
        GraphMark::Stale => {
            let at = file
                .commit
                .as_ref()
                .map_or(String::new(), |commit| format!(" at {}", commit.short()));
            sheet.words(
                &format!("Stale: written{at}; the file changed since."),
                fg(WARNING),
                width,
            );
        }
        GraphMark::Missing => sheet.words(
            &format!("Not described yet; /graph {} describes it.", file.path),
            thought(),
            width,
        ),
        GraphMark::Described => {}
    }
    if !file.summary.trim().is_empty() {
        sheet.words(&file.summary, fg(TEXT), width);
    }
    let mut at = 1;
    let leaves: Vec<usize> = focus.leaves().collect();
    if !leaves.is_empty() {
        heading(sheet, "leaf");
    }
    for node in leaves {
        let row = FileRow::Leaf(node);
        node_line(sheet, focus, node, at, chosen(row), width);
        at += 1;
    }
    let callers: Vec<usize> = focus.callers().collect();
    if !callers.is_empty() {
        heading(sheet, "calls out \u{2192}");
    }
    for node in callers {
        node_line(sheet, focus, node, at, chosen(FileRow::Caller(node)), width);
        at += 1;
        for (edge, link) in file.nodes[node].out.iter().enumerate() {
            let row = FileRow::Target(node, edge);
            let target = target(link, &file.path);
            let text = format!("{} {target}", link.kind);
            let style = match link.path {
                Some(_) => fg(TEXT),
                None => dim(),
            };
            let line = selectable(
                vec![
                    Span::styled("     \u{2192} ", dim()),
                    Span::styled(
                        wrap::clip(&printable(&text), width.saturating_sub(9)),
                        style,
                    ),
                ],
                Span::styled(
                    if link.stale { "stale " } else { "" }.to_owned(),
                    fg(WARNING),
                ),
                chosen(row),
            );
            sheet.row(line, at, chosen(row));
            at += 1;
        }
    }
    if file.nodes.is_empty() && file.mark != GraphMark::Missing {
        sheet.blank();
        sheet.words("No nodes recorded in this file.", thought(), width);
    }
}

/// Where an edge leads: `path#node`, the bare name in the same file, or a name the graph
/// does not hold.
fn target(link: &GraphLink, own: &str) -> String {
    match (&link.path, &link.node) {
        (Some(path), Some(node)) if path == own => node.clone(),
        (Some(path), Some(node)) => format!("{path}#{node}"),
        (Some(path), None) => path.clone(),
        (None, node) => format!("{} (not in the graph)", node.as_deref().unwrap_or(&link.to)),
    }
}

/// A node's row; the chosen one shows its summary under it.
fn node_line(
    sheet: &mut Sheet,
    focus: &FileFocus,
    node: usize,
    item: usize,
    chosen: bool,
    width: usize,
) {
    let Some(node) = focus.file.nodes.get(node) else {
        return;
    };
    let right = match (width >= 50, node.line) {
        (true, Some(line)) => format!("{} {DOT} L{line} ", node.kind),
        (true, None) => format!("{} ", node.kind),
        (false, _) => String::new(),
    };
    let room = width.saturating_sub(4 + right.chars().count());
    let style = if node.stale { fg(WARNING) } else { fg(TEXT) };
    let line = selectable(
        vec![
            Span::raw("   "),
            Span::styled(wrap::clip(&printable(&node.name), room), style),
        ],
        Span::styled(printable(&right), dim()),
        chosen,
    );
    sheet.row(line, item, chosen);
    if chosen && !node.summary.trim().is_empty() {
        sheet.words(&node.summary, dim(), width);
    }
}

fn heading(sheet: &mut Sheet, text: &str) {
    sheet.blank();
    sheet
        .lines
        .push(Line::styled(format!(" {text}"), bold(ACCENT)));
}

fn users(sheet: &mut Sheet, focus: &UsersFocus, width: usize) {
    let asked = match &focus.node {
        Some(node) => format!("{}#{node}", focus.path),
        None => focus.path.clone(),
    };
    sheet.blank();
    sheet.lines.push(Line::from(vec![
        Span::styled(" who uses ", bold(ACCENT)),
        Span::styled(
            wrap::clip(&printable(&asked), width.saturating_sub(11)),
            bold(TEXT),
        ),
    ]));
    if focus.tree.rows.len() <= 1 {
        sheet.words("Nothing in the graph uses it.", thought(), width);
    }
    for (at, row) in focus.tree.rows.iter().enumerate() {
        let chosen = at == focus.selected;
        let name = match (&row.path, &row.node) {
            (Some(path), Some(node)) => format!("{path}#{node}"),
            (Some(path), None) => path.clone(),
            (None, node) => format!("{} (not in the graph)", node.as_deref().unwrap_or("?")),
        };
        let text = match row.kind.is_empty() {
            true => name,
            false => format!("{} {name}", row.kind),
        };
        let indent = " ".repeat(1 + 2 * usize::from(row.depth));
        let right = if row.seen { "repeated " } else { "" };
        let room = width.saturating_sub(indent.len() + 2 + right.len());
        let style = match row.path {
            Some(_) if row.depth == 0 => bold(TEXT),
            Some(_) => fg(TEXT),
            None => dim(),
        };
        let line = selectable(
            vec![
                Span::raw(indent),
                Span::styled(wrap::clip(&printable(&text), room), style),
            ],
            Span::styled(right.to_owned(), dim()),
            chosen,
        );
        sheet.row(line, at, chosen);
    }
    if focus.tree.more {
        sheet.words(
            "More levels exist; u on a row goes deeper.",
            thought(),
            width,
        );
    }
}
