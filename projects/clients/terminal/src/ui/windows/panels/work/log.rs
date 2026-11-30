//! /log: the thread's activity log, newest first, a page at a time; `m` reads the page
//! before the oldest shown. Entries of an earlier day carry their date.

use chrono::{Local, TimeZone};
use ratatui::text::{Line, Span};

use dusk_protocol::thread::{LogKind, plural};

use super::{Keep, View};
use crate::app::EventLog;
use crate::ui::text::format::printable;
use crate::ui::windows::theme::{
    ACCENT, DONE, DOT, FAILED, NEGATIVE, ON, POSITIVE, TEXT_MUTED, TEXT_SOFT, dim, fg,
};

pub fn view(log: &EventLog) -> View {
    let today = Local::now().date_naive();
    let mut lines = vec![Line::from(Span::styled(
        format!(
            " newest first {DOT} {}",
            plural(log.entries.len() as u64, "event")
        ),
        fg(TEXT_SOFT),
    ))];
    lines.push(Line::default());
    for entry in &log.entries {
        let (glyph, color) = match entry.kind {
            LogKind::Started => (ON, ACCENT),
            LogKind::Done => (DONE, POSITIVE),
            LogKind::Stopped => (DOT, TEXT_MUTED),
            LogKind::Failed => (FAILED, NEGATIVE),
        };
        let when = Local.timestamp_millis_opt(entry.at).single().map_or_else(
            || "--:--".to_owned(),
            |time| match time.date_naive() == today {
                true => time.format("%H:%M").to_string(),
                false => time.format("%b %d %H:%M").to_string(),
            },
        );
        lines.push(Line::from(vec![
            Span::styled(format!(" {when:>12}  "), dim()),
            Span::styled(format!("{glyph} "), fg(color)),
            Span::raw(printable(entry.text.as_str())),
        ]));
    }
    let end = match (log.reading, log.more, log.entries.is_empty()) {
        (true, _, _) => "reading\u{2026}",
        (false, true, _) => "m reads older entries",
        (false, false, true) => "nothing logged yet",
        (false, false, false) => "the start of the log",
    };
    lines.push(Line::default());
    lines.push(Line::styled(format!(" {end}"), dim()));
    let mut hints = vec!["up/down pgup/pgdn scroll"];
    if log.more {
        hints.push("m older");
    }
    hints.extend(["r read again  t tasks  p pulls  esc close"]);
    View {
        title: "activity log".into(),
        hints: hints.join("  "),
        lines,
        keep: Keep::Top(log.row),
        rows: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use dusk_protocol::thread::{Line, LogEntry, LogKind};

    use crate::app::{EventLog, Panel, WorkPanel, test_app, work::LOG_PAGE};
    use crate::ui::windows::panels::work::tests::{drawn, keep};

    /// A full page offers the older one; the text is drawn plain.
    #[test]
    fn a_full_page_offers_older_entries() {
        let mut app = test_app();
        let now = dusk_protocol::system::now_ms();
        let entries = (0..LOG_PAGE as i64)
            .map(|at| LogEntry {
                at: now - at * 60_000,
                kind: [LogKind::Started, LogKind::Done, LogKind::Failed][at as usize % 3],
                text: Line::new(&format!("Ember-0c finished #{at}")).expect("line"),
            })
            .collect();
        let mut log = EventLog::default();
        log.add(entries, true);
        app.panel = Some(Panel::Work(Box::new(WorkPanel::Log(log))));
        let lines = drawn(&mut app, 90, 16);
        keep("activity-log", &lines);
        let text = lines.join("\n");
        assert!(text.contains("Ember-0c finished #0"), "{text}");
        assert!(text.contains("m older"), "{text}");
    }
}
