//! Ctrl+L: the chats, with a preview of the chosen one; `/` searches titles and what was
//! said, pinned chats lead, `a` or Tab shows every project's chats, `x` twice archives one,
//! `A` shows the archive.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
};

use dusk_protocol::thread::MessageRole;

use super::super::frame::{fit, selectable};
use crate::app::{
    App, ListRow, ThreadList, keys_hidden, paste,
    thread_list::{Drawn, SEARCH_CHARS},
};
use crate::ui::layout::{self, Class, Place, Shape};
use crate::ui::windows::{
    markdown,
    theme::{
        ACCENT, DOT, DUSK, ELLIPSIS, GUTTER, HAIRLINE, NEGATIVE, SUN_GLYPH, TEXT, TEXT_MUTED,
        USER_BAR, bold, dim, fg, thought,
    },
    wrap,
};
use dusk_protocol::thread::{age_words, ago_words, labelled};

/// What marks a chat with something unread.
const UNREAD: char = '\u{2022}';
/// What marks a chat pinned to the top of the list.
const PIN: char = '\u{25B4}';
/// What marks a chat's own pull requests, before their count.
pub const PULL_MARK: char = '\u{2442}';
/// Messages shown at the end of a preview, after the one the thread began with.
pub const PREVIEW_LAST: usize = 4;
pub const PREVIEW_USER_LINES: usize = 3;
pub const PREVIEW_ANSWER_LINES: usize = 6;
/// Below this the preview leaves the whole window to the list.
pub const PREVIEW_MIN_WIDTH: u16 = 70;

/// The list's keys, by need: what opens and finds a chat first, the way out last.
const KEYS: &str = "enter open  t tab  / search  r rename  d delete  p pin  x x archive  A archived  a all projects  y UID  n new  esc close";
/// What the archive key asks before it archives.
const ARCHIVING: &str =
    "x again archives the chat and stops what runs in it  any other key keeps it";

/// Threads take most of the screen: the list on the left and the selected thread at a
/// glance on the right, how it began and how it stands, never its whole history.
pub fn draw_threads(frame: &mut Frame, screen: Rect, shape: Shape, app: &App, list: &ThreadList) {
    let view = &list.view;
    let hide = app.status.hide_keys;
    if let Some(archive) = &view.archive {
        return super::archive::draw(frame, screen, shape, archive);
    }
    let title = match view.all {
        true => "recent chats \u{00B7} every project",
        false => "chats \u{00B7} this folder",
    };
    let hints = if view.deleting {
        "y delete for good  any other key keeps it"
    } else if view.archiving {
        ARCHIVING
    } else if view.renaming.is_some() {
        "enter save the title  esc cancel"
    } else if view.typing {
        "type to search  up/down choose  enter done  esc clear"
    } else {
        KEYS
    };
    let placed = Place::new(screen, shape, 150).full(frame, layout::title(title), hints);
    let inner = placed.inner;
    // The search, the rename or the delete question on the first line, then the UID.
    let mut top: Vec<Line> = Vec::new();
    if let Some(title) = &view.renaming {
        top.push(Line::from(vec![
            Span::styled(" rename: ", fg(ACCENT)),
            Span::styled(format!("{title}\u{258F}"), bold(TEXT)),
        ]));
    } else if view.deleting {
        let name = list
            .chosen_thread()
            .and_then(|thread| thread.title.as_deref())
            .map_or_else(|| "this chat".into(), |title| keys_hidden(hide, title));
        let asked = format!(
            "Delete \"{name}\"? Its messages, its agents' threads and its folder in the \
             workspace are erased. This cannot be undone."
        );
        top.extend(
            wrap::words(
                vec![Span::styled(asked, fg(NEGATIVE))],
                inner.width.saturating_sub(2) as usize,
                0,
            )
            .into_iter()
            .map(|spans| Line::from([vec![Span::raw(" ")], spans].concat())),
        );
    } else if let Some(query) = &view.query {
        let cursor = if view.typing { "\u{258F}" } else { "" };
        top.push(Line::from(vec![
            Span::styled(" / ", fg(ACCENT)),
            Span::styled(format!("{query}{cursor}"), bold(TEXT)),
        ]));
    }
    // The input card's status line, where a flash shows, is under this panel.
    if let Some(flash) = &app.flash {
        top.extend(
            wrap::words(
                vec![Span::styled(flash.clone(), fg(ACCENT))],
                inner.width.saturating_sub(2) as usize,
                0,
            )
            .into_iter()
            .map(|spans| Line::from([vec![Span::raw(" ")], spans].concat())),
        );
    }
    // A short screen keeps its rows for the chats; `y` still copies the UID.
    let uid_fits = shape.rows >= Class::Regular;
    if let Some(thread_id) = list.chosen().filter(|_| uid_fits) {
        top.extend(
            wrap::chars(
                &format!("UID (y copy): {thread_id}"),
                inner.width.max(1) as usize,
            )
            .into_iter()
            .map(|line| Line::from(Span::styled(line, dim()))),
        );
    }
    let top_height = (top.len() as u16).min(inner.height);
    frame.render_widget(
        Paragraph::new(fit(top, inner.width as usize)),
        Rect {
            height: top_height,
            ..inner
        },
    );
    let inner = Rect {
        y: inner.y + top_height,
        height: inner.height.saturating_sub(top_height),
        ..inner
    };
    // The preview stands beside the list while both have their least width; else the
    // list has the panel, and Enter opens the chat itself.
    let list_width = inner.width * 2 / 5;
    let with_preview = inner.width >= PREVIEW_MIN_WIDTH
        && layout::two_columns(inner.width, list_width, PREVIEW_MIN_WIDTH * 3 / 5 - 3);
    let list_width = if with_preview {
        list_width
    } else {
        inner.width
    };
    let left = Rect {
        width: list_width,
        ..inner
    };
    let (rows, row_of_line) = threads(list, app.thread_id.as_deref(), hide);
    let selected_line = row_of_line
        .iter()
        .position(|row| *row == Some(list.selected))
        .unwrap_or(0);
    let skip = (selected_line + 1).saturating_sub(left.height as usize);
    *view.drawn.borrow_mut() = Drawn {
        area: left,
        skip,
        rows: row_of_line,
    };
    frame.render_widget(
        Paragraph::new(fit(rows, left.width as usize)).scroll((skip as u16, 0)),
        left,
    );
    if !with_preview {
        return;
    }
    let divider = Rect {
        x: inner.x + list_width,
        width: 1,
        ..inner
    };
    let bar = vec![Line::from(Span::styled(GUTTER, fg(HAIRLINE))); divider.height as usize];
    frame.render_widget(Paragraph::new(bar), divider);
    let right = Rect {
        x: divider.x + 2,
        width: inner.width.saturating_sub(list_width + 3),
        ..inner
    };
    let lines = preview(list, right.width as usize, right.height as usize, hide);
    frame.render_widget(Paragraph::new(lines), right);
}

/// `hide` hides the keys in titles and messages, as the setting says.
pub fn preview(list: &ThreadList, width: usize, height: usize, hide: bool) -> Vec<Line<'static>> {
    if let Some(ListRow::Found(index)) = list.chosen_row()
        && let Some(found) = list.view.found.1.get(index)
    {
        let title = found.title.as_deref().unwrap_or("New chat");
        let title = keys_hidden(hide, title);
        let mut lines = vec![
            Line::from(Span::styled(wrap::clip(&title, width), bold(TEXT))),
            Line::from(Span::styled("said in this chat:", dim())),
            Line::default(),
        ];
        lines.extend(
            wrap::words(
                vec![Span::raw(keys_hidden(hide, &found.snippet).into_owned())],
                width,
                0,
            )
            .into_iter()
            .map(Line::from),
        );
        lines.push(Line::default());
        lines.push(Line::from(Span::styled("enter opens the chat", dim())));
        return lines;
    }
    let Some(thread) = list.chosen_thread() else {
        return Vec::new();
    };
    let now = dusk_protocol::system::now_ms();
    let title = thread.title.as_deref().unwrap_or("no messages");
    let title = keys_hidden(hide, title);
    let mut head = vec![Line::from(Span::styled(
        wrap::clip(&title, width),
        bold(TEXT),
    ))];
    let loaded = list
        .preview
        .as_ref()
        .filter(|preview| preview.thread_id == thread.id);
    let Some(preview) = loaded else {
        head.push(Line::from(Span::styled("loading", thought())));
        return head;
    };
    let meta = format!(
        "started {} {DOT} active {} {DOT} {} messages {DOT} {} tool calls",
        ago_words(now - thread.created_at),
        ago_words(now - thread.active_at),
        preview.messages.len(),
        preview.tool_calls,
    );
    head.push(Line::from(Span::styled(wrap::clip(&meta, width), dim())));
    head.push(Line::default());
    let Some((first, rest)) = preview.messages.split_first() else {
        head.push(Line::from(Span::styled("no messages yet", thought())));
        return head;
    };
    head.extend(message_lines(first, width, hide));
    let last = &rest[rest.len().saturating_sub(PREVIEW_LAST)..];
    let between = rest.len() - last.len();
    let mut tail = Vec::new();
    if between > 0 {
        tail.push(Line::default());
        let skipped = format!("   {DOT} {between} more {DOT}");
        tail.push(Line::from(Span::styled(skipped, dim())));
    }
    for message in last {
        tail.push(Line::default());
        tail.extend(message_lines(message, width, hide));
    }
    // The newest messages matter most, so a short window drops the older ones first.
    let room = height.saturating_sub(head.len());
    let tail = tail.split_off(tail.len().saturating_sub(room));
    head.extend(tail);
    head
}

/// A user message with its bar, or an answer as markdown, cut to a few lines.
pub fn message_lines(
    (role, text): &(MessageRole, String),
    width: usize,
    hide: bool,
) -> Vec<Line<'static>> {
    let text = keys_hidden(hide, text);
    let (mut lines, limit) = match role {
        MessageRole::User => {
            let lines = labelled(&text, paste::label)
                .lines()
                .flat_map(|line| wrap::words(vec![Span::raw(line.to_owned())], width - 3, 0))
                .map(|spans| {
                    let bar = Span::styled(format!(" {USER_BAR} "), fg(TEXT_MUTED));
                    Line::from([vec![bar], spans].concat())
                })
                .collect::<Vec<_>>();
            (lines, PREVIEW_USER_LINES)
        }
        _ => {
            let lines = markdown::render(text.trim(), width - 3)
                .into_iter()
                .map(|line| {
                    let mut spans = vec![Span::raw("   ")];
                    spans.extend(line.spans);
                    Line::from(spans)
                })
                .collect::<Vec<_>>();
            (lines, PREVIEW_ANSWER_LINES)
        }
    };
    if lines.len() > limit {
        lines.truncate(limit);
        lines.push(Line::from(Span::styled(format!("   {ELLIPSIS}"), dim())));
    }
    lines
}

/// The rows as lines, and the row each line stands for: the chats, pinned ones first,
/// then under a heading the messages found in what was said.
pub fn threads(
    list: &ThreadList,
    current: Option<&str>,
    hide: bool,
) -> (Vec<Line<'static>>, Vec<Option<usize>>) {
    let view = &list.view;
    let rows = list.rows();
    let mut lines = Vec::new();
    let mut row_of_line = Vec::new();
    let found_from = rows
        .iter()
        .position(|row| matches!(row, ListRow::Found(_)))
        .unwrap_or(rows.len());
    if found_from == 0 {
        let empty = match (view.query.is_some(), view.all) {
            (true, _) => " no chat title matches",
            (false, true) => " no chats yet",
            (false, false) => " no chats in this folder yet; a shows every project's",
        };
        lines.push(Line::from(Span::styled(empty, thought())));
        row_of_line.push(None);
    }
    let now = dusk_protocol::system::now_ms();
    for (place, row) in rows.iter().enumerate() {
        let selected = place == list.selected;
        let line = match *row {
            ListRow::Chat(index) => {
                let thread = &list.threads[index];
                let mark = if current == Some(thread.id.as_str()) {
                    Span::styled(format!(" {SUN_GLYPH} "), fg(ACCENT))
                } else if thread.unread {
                    Span::styled(format!(" {UNREAD} "), fg(ACCENT))
                } else if view.is_pinned(&thread.id) {
                    Span::styled(format!(" {PIN} "), fg(TEXT_MUTED))
                } else {
                    Span::raw("   ")
                };
                let title = match &thread.title {
                    Some(title) => Span::raw(keys_hidden(hide, title).into_owned()),
                    None => Span::styled("no messages", thought()),
                };
                let mut age = age_words(now - thread.active_at);
                if !thread.pulls.is_empty() {
                    age = format!("{PULL_MARK}{} {DOT} {age}", thread.pulls.len());
                }
                // Every project's list says where each chat belongs.
                if view.all
                    && let Some(folder) = thread.project.as_deref().and_then(folder_name)
                {
                    age = format!("{folder} {DOT} {age}");
                }
                selectable(vec![mark, title], Span::styled(age, dim()), selected)
            }
            ListRow::Found(index) => {
                if place == found_from {
                    lines.push(Line::default());
                    row_of_line.push(None);
                    lines.push(Line::from(Span::styled(" in messages", bold(DUSK))));
                    row_of_line.push(None);
                }
                let found = &view.found.1[index];
                let title = found.title.as_deref().unwrap_or("New chat");
                let title = keys_hidden(hide, title).into_owned();
                selectable(
                    vec![
                        Span::raw("   "),
                        Span::raw(keys_hidden(hide, &found.snippet).replace('\n', " ")),
                    ],
                    Span::styled(title, dim()),
                    selected,
                )
            }
        };
        lines.push(line);
        row_of_line.push(Some(place));
    }
    // What was said is searched from three characters on.
    if let Some(query) = view
        .query
        .as_deref()
        .map(str::trim)
        .filter(|query| !query.is_empty())
        && !view.searched()
    {
        let said = match query.chars().count() < SEARCH_CHARS {
            true => " type three characters to search what was said",
            false => " searching what was said\u{2026}",
        };
        lines.push(Line::default());
        row_of_line.push(None);
        lines.push(Line::from(Span::styled(said, thought())));
        row_of_line.push(None);
    } else if view.searched() && view.found.1.is_empty() {
        lines.push(Line::default());
        row_of_line.push(None);
        lines.push(Line::from(Span::styled(" nothing said matches", thought())));
        row_of_line.push(None);
    }
    (lines, row_of_line)
}

/// The last part of a folder's path, as the list names a project.
fn folder_name(path: &str) -> Option<String> {
    std::path::Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}
