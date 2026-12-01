//! The archive in the chats list: projects, then chats with their project, newest first;
//! the delete question names what goes.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};

use super::frame::{fit, selectable, window};
use crate::app::archive::ArchiveView;
use crate::ui::windows::{
    theme::{DUSK, HAIRLINE, NEGATIVE, TEXT, bold, dim, fg, thought},
    wrap,
};
use dusk_protocol::thread::{ago_words, plural};

pub fn draw(frame: &mut Frame, screen: Rect, view: &ArchiveView) {
    let area = window(screen, 120);
    let hints = match view.deleting {
        true => " y delete for good  any other key keeps it ",
        false => " u or enter restore  d delete for good  esc back to the chats ",
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(HAIRLINE))
        .title(Line::from(Span::styled(" archive ", bold(DUSK))))
        .title_bottom(Line::from(Span::styled(hints, dim())).right_aligned());
    let inner = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    let width = inner.width as usize;
    let mut lines: Vec<Line<'static>> = Vec::new();
    if view.deleting
        && let Some(entry) = view.chosen()
    {
        let asked = format!(
            "Delete {} for good? Its messages and files in the workspace are erased; \
             branches with work and project folders stay. This cannot be undone.",
            view.name(&entry)
        );
        lines.extend(
            wrap::words(
                vec![Span::styled(asked, fg(NEGATIVE))],
                width.saturating_sub(2),
                0,
            )
            .into_iter()
            .map(|spans| Line::from([vec![Span::raw(" ")], spans].concat())),
        );
        lines.push(Line::default());
    }
    if view.list.is_empty() {
        lines.push(Line::from(Span::styled(
            " Nothing is archived. x twice on a chat's row puts it here; nothing in the \
             archive runs.",
            thought(),
        )));
    }
    let now = dusk_protocol::system::now_ms();
    let ago = |at: i64| ago_words(now.saturating_sub(at));
    let mut row = 0;
    let mut chosen_line = 0;
    if !view.list.projects.is_empty() {
        lines.push(Line::from(Span::styled(" projects", bold(DUSK))));
    }
    for project in &view.list.projects {
        let mut about = plural(project.chats.len(), "chat");
        if project.schedules > 0 {
            about.push_str(&format!(
                ", {} paused",
                plural(project.schedules, "scheduled task")
            ));
        }
        if row == view.selected {
            chosen_line = lines.len();
        }
        lines.push(selectable(
            vec![
                Span::raw("  "),
                Span::styled(wrap::clip(&project.project.name, width / 2), bold(TEXT)),
                Span::styled(format!("  {about}"), dim()),
            ],
            Span::styled(format!("{} ", ago(project.archived_at)), dim()),
            row == view.selected,
        ));
        row += 1;
    }
    if !view.list.chats.is_empty() {
        lines.push(Line::from(Span::styled(" chats", bold(DUSK))));
    }
    for chat in &view.list.chats {
        let title = chat.title.as_deref().unwrap_or("New chat");
        // Named as the chats list names it: the project, else the folder it began in.
        let folder = chat.dir.as_deref().and_then(|dir| {
            std::path::Path::new(dir)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });
        let place = chat
            .project_name
            .clone()
            .or(folder)
            .unwrap_or_else(|| "no project".to_owned());
        if row == view.selected {
            chosen_line = lines.len();
        }
        lines.push(selectable(
            vec![
                Span::raw("  "),
                Span::styled(wrap::clip(title, width / 2), bold(TEXT)),
                Span::styled(
                    format!("  {place}, {}", plural(chat.messages, "message")),
                    dim(),
                ),
            ],
            Span::styled(format!("{} ", ago(chat.archived_at)), dim()),
            row == view.selected,
        ));
        row += 1;
    }
    let skip = (chosen_line + 1).saturating_sub(inner.height as usize);
    frame.render_widget(
        Paragraph::new(fit(lines, width)).scroll((skip as u16, 0)),
        inner,
    );
}
