//! How long the agent worked on a turn: from the boundary that opened it to the one that
//! closed it, both stamped on the clock, so a chat read from history shows it too; and
//! when a message was sent or an answer received, as the user asked times written.

/// When a turn began and, once it is over, when it ended, in Unix milliseconds.
pub type Span = (i64, Option<i64>);

pub use dusk_protocol::thread::duration_words as duration;

use crate::ui::Type;
use dusk_protocol::config::{LocalTime, TimeFormat, full_date};
use gpui_kit::{
    component::{ActiveTheme, tooltip::Tooltip},
    prelude::FluentBuilder,
    *,
};

/// When an answer was received or a message sent, as `format` writes it on this machine's
/// clock, and the whole date for its tooltip when it says how long ago. Read as the row is
/// drawn, so a time shown as how long ago is fresh whenever the row is. Nothing for a
/// time the clock cannot name.
pub fn received(at: i64, format: TimeFormat) -> Option<(String, Option<String>)> {
    use chrono::{Local, TimeZone};
    let time = Local.timestamp_millis_opt(at).single()?;
    let now = Local::now();
    let (shown, today) = (local(time.naive_local()), local(now.naive_local()));
    let words = format.write(shown, today, now.timestamp_millis() - at);
    Some((
        words,
        (format == TimeFormat::Relative).then(|| full_date(shown)),
    ))
}

/// A time beside a message's tools, quiet, with the whole date under the pointer when it
/// says how long ago.
pub fn stamp(
    id: impl Into<ElementId>,
    (words, full): (String, Option<String>),
    cx: &App,
) -> Stateful<Div> {
    div()
        .id(id)
        .meta()
        .text_color(cx.theme().muted_foreground)
        .child(words)
        .when_some(full, |time, full| {
            let full = SharedString::from(full);
            time.tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
        })
}

fn local(time: chrono::NaiveDateTime) -> LocalTime {
    use chrono::{Datelike, Timelike};
    LocalTime {
        year: time.year(),
        month: time.month(),
        day: time.day(),
        hour: time.hour(),
        minute: time.minute(),
    }
}

#[cfg(test)]
mod tests {
    use dusk_protocol::config::TimeFormat;

    #[test]
    fn a_time_as_how_long_ago_has_the_whole_date_for_its_tooltip() {
        let at = chrono::Local::now().timestamp_millis() - 5 * 60_000 - 1_000;
        let (words, full) = super::received(at, TimeFormat::Relative).unwrap();
        assert_eq!(words, "5 minutes ago");
        assert!(full.is_some());
        let (_, full) = super::received(at, TimeFormat::Clock).unwrap();
        assert!(full.is_none());
    }
}
