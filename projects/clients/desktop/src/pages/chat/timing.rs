//! How long the agent worked on a turn: from the boundary that opened it to the one that
//! closed it, both stamped on the clock, so a chat read from history shows it too.

/// When a turn began and, once it is over, when it ended, in Unix milliseconds.
pub type Span = (i64, Option<i64>);

pub use dusk_protocol::thread::duration_words as duration;

/// When an answer was received or a message sent, on this machine's clock: the time of day, with the date
/// when that was another day. Nothing for a time the clock cannot name.
pub fn received(at: i64) -> Option<String> {
    use chrono::{Local, TimeZone};
    let time = Local.timestamp_millis_opt(at).single()?;
    Some(clock(time.naive_local(), Local::now().naive_local()))
}

fn clock(time: chrono::NaiveDateTime, now: chrono::NaiveDateTime) -> String {
    let format = if time.date() == now.date() {
        "%H:%M"
    } else {
        "%b %-d, %H:%M"
    };
    time.format(format).to_string()
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn the_date_shows_only_on_another_day() {
        let at = |day, hour, minute| {
            chrono::NaiveDate::from_ymd_opt(2026, 12, day)
                .and_then(|date| date.and_hms_opt(hour, minute, 0))
                .unwrap()
        };
        assert_eq!(clock(at(6, 14, 32), at(6, 23, 59)), "14:32");
        assert_eq!(clock(at(5, 14, 32), at(6, 0, 1)), "Dec 5, 14:32");
    }
}
