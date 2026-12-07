//! How the graphical clients write when a message was sent or an answer received
//! (`appearance.time_format`): how long ago, or the date and time in a fixed form. Each
//! client reads its own local clock into a `LocalTime`; the words are the same everywhere.

use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeFormat {
    /// "5 minutes ago", "3 days ago"; the date once it is more than eight weeks old.
    #[default]
    #[serde(rename = "relative")]
    Relative,
    /// `14:32` today, `Dec 5, 14:32` another day.
    #[serde(rename = "24h")]
    Clock,
    /// `05.12.2026 14:32`.
    #[serde(rename = "dd.mm.yyyy")]
    DayMonthYear,
    /// `05.12.26 14:32`.
    #[serde(rename = "dd.mm.yy")]
    DayMonthShortYear,
    /// `2026-12-05 14:32`.
    #[serde(rename = "yyyy-mm-dd")]
    YearMonthDay,
    /// `12/05/2026 2:32 pm`.
    #[serde(rename = "mm/dd/yyyy")]
    MonthDayYear,
}

/// A moment on the local clock: the month and the day count from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const WEEK: i64 = 7 * DAY;

impl TimeFormat {
    pub const ALL: [Self; 6] = [
        Self::Relative,
        Self::Clock,
        Self::DayMonthYear,
        Self::DayMonthShortYear,
        Self::YearMonthDay,
        Self::MonthDayYear,
    ];

    /// The value `config.yml` holds.
    pub fn name(self) -> &'static str {
        match self {
            Self::Relative => "relative",
            Self::Clock => "24h",
            Self::DayMonthYear => "dd.mm.yyyy",
            Self::DayMonthShortYear => "dd.mm.yy",
            Self::YearMonthDay => "yyyy-mm-dd",
            Self::MonthDayYear => "mm/dd/yyyy",
        }
    }

    /// What a menu of the formats says for this one.
    pub fn label(self) -> &'static str {
        match self {
            Self::Relative => "5 minutes ago",
            Self::Clock => "14:32",
            Self::DayMonthYear => "dd.mm.yyyy HH:MM",
            Self::DayMonthShortYear => "dd.mm.yy HH:MM",
            Self::YearMonthDay => "yyyy-mm-dd HH:MM",
            Self::MonthDayYear => "mm/dd/yyyy h:mm am",
        }
    }

    /// `at` as this format writes it, `now` being the clock now and `ago` the
    /// milliseconds since `at`.
    pub fn write(self, at: LocalTime, now: LocalTime, ago: i64) -> String {
        let LocalTime {
            year,
            month,
            day,
            hour,
            minute,
        } = at;
        match self {
            Self::Relative => relative(at, ago),
            Self::Clock if (year, month, day) == (now.year, now.month, now.day) => {
                format!("{hour:02}:{minute:02}")
            }
            Self::Clock => format!("{} {day}, {hour:02}:{minute:02}", month_name(month)),
            Self::DayMonthYear => format!("{day:02}.{month:02}.{year} {hour:02}:{minute:02}"),
            Self::DayMonthShortYear => format!(
                "{day:02}.{month:02}.{:02} {hour:02}:{minute:02}",
                year.rem_euclid(100)
            ),
            Self::YearMonthDay => format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}"),
            Self::MonthDayYear => {
                let half = if hour < 12 { "am" } else { "pm" };
                let hour = match hour % 12 {
                    0 => 12,
                    hour => hour,
                };
                format!("{month:02}/{day:02}/{year} {hour}:{minute:02} {half}")
            }
        }
    }
}

/// The whole date and time, for the tooltip of a time written as how long ago.
pub fn full_date(at: LocalTime) -> String {
    format!(
        "{} {}, {}, {:02}:{:02}",
        month_name(at.month),
        at.day,
        at.year,
        at.hour,
        at.minute
    )
}

fn relative(at: LocalTime, ago: i64) -> String {
    let count = |n: i64, unit: &str| match n {
        1 => format!("1 {unit} ago"),
        n => format!("{n} {unit}s ago"),
    };
    if ago < MINUTE {
        "just now".to_owned()
    } else if ago < HOUR {
        count(ago / MINUTE, "minute")
    } else if ago < DAY {
        count(ago / HOUR, "hour")
    } else if ago < WEEK {
        count(ago / DAY, "day")
    } else if ago < 8 * WEEK {
        count(ago / WEEK, "week")
    } else {
        format!("{} {}, {}", month_name(at.month), at.day, at.year)
    }
}

fn month_name(month: u32) -> &'static str {
    MONTHS
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{DAY, HOUR, LocalTime, MINUTE, TimeFormat, WEEK, full_date};

    fn at(day: u32, hour: u32, minute: u32) -> LocalTime {
        LocalTime {
            year: 2026,
            month: 12,
            day,
            hour,
            minute,
        }
    }

    #[test]
    fn each_format_writes_the_time_its_own_way() {
        let (sent, now) = (at(5, 14, 32), at(6, 9, 0));
        let write = |format: TimeFormat| format.write(sent, now, 18 * HOUR);
        assert_eq!(write(TimeFormat::Relative), "18 hours ago");
        assert_eq!(write(TimeFormat::Clock), "Dec 5, 14:32");
        assert_eq!(TimeFormat::Clock.write(sent, sent, 0), "14:32");
        assert_eq!(write(TimeFormat::DayMonthYear), "05.12.2026 14:32");
        assert_eq!(write(TimeFormat::DayMonthShortYear), "05.12.26 14:32");
        assert_eq!(write(TimeFormat::YearMonthDay), "2026-12-05 14:32");
        assert_eq!(write(TimeFormat::MonthDayYear), "12/05/2026 2:32 pm");
        assert_eq!(
            TimeFormat::MonthDayYear.write(at(5, 0, 7), now, DAY),
            "12/05/2026 12:07 am"
        );
        assert_eq!(full_date(sent), "Dec 5, 2026, 14:32");
    }

    #[test]
    fn how_long_ago_counts_in_the_largest_whole_unit() {
        let sent = at(5, 14, 32);
        let ago = |ms| TimeFormat::Relative.write(sent, sent, ms);
        assert_eq!(ago(-5 * MINUTE), "just now");
        assert_eq!(ago(30_000), "just now");
        assert_eq!(ago(MINUTE), "1 minute ago");
        assert_eq!(ago(5 * MINUTE + 59_000), "5 minutes ago");
        assert_eq!(ago(3 * HOUR), "3 hours ago");
        assert_eq!(ago(2 * DAY), "2 days ago");
        assert_eq!(ago(3 * WEEK), "3 weeks ago");
        assert_eq!(ago(8 * WEEK), "Dec 5, 2026");
    }

    #[test]
    fn the_config_names_read_back() {
        for format in TimeFormat::ALL {
            let json = serde_json::to_string(&format).unwrap();
            assert_eq!(json, format!("\"{}\"", format.name()));
        }
    }
}
