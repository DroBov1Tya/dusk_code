//! The form that makes or changes a scheduled task, with the desktop's choices: the
//! project, the instructions, how it repeats and what that needs (a date, an interval, a
//! day or days, a time), and whether it is on. Also the report of the tasks that ran
//! while the user was away.

use chrono::{Days, Local, NaiveTime, TimeZone};
use dusk_protocol::project::{
    Clock, Repeat, RepeatKind, Schedule, ScheduleDraft, WEEKDAYS, interval_name,
};

use crate::app::Input;

/// The repeat choices, as the desktop names them.
pub const KINDS: [(RepeatKind, &str); 7] = [
    (RepeatKind::Once, "Once"),
    (RepeatKind::Interval, "Interval"),
    (RepeatKind::Daily, "Every day"),
    (RepeatKind::Weekdays, "Weekdays"),
    (RepeatKind::Weekends, "Weekends"),
    (RepeatKind::Weekly, "Every week"),
    (RepeatKind::Custom, "Custom"),
];

/// The project choice of a task that runs without one.
pub const NO_PROJECT: &str = "No project";

pub const INTERVALS: [u32; 9] = [15, 30, 60, 120, 180, 360, 720, 1440, 2880];

/// How many days ahead a single run may be placed, today first.
pub const DATES: u64 = 14;

/// The rows of the form, top to bottom; some show only for some repeats.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Project,
    Prompt,
    Repeat,
    /// The date, interval, day or days the repeat needs.
    Detail,
    Time,
    On,
}

pub struct ScheduleEditor {
    /// `None` makes a new task.
    pub id: Option<String>,
    /// "No project" first, then every saved project, as (id, name).
    pub projects: Vec<(Option<String>, String)>,
    pub project: usize,
    pub prompt: Input,
    pub kind: RepeatKind,
    pub interval: u32,
    /// For a weekly task, 0 for Monday.
    pub day: u8,
    /// For a custom task, bit 0 for Monday; `cursor` is the day the arrows are on.
    pub days: u8,
    pub cursor: u8,
    /// For a single run, days from today.
    pub date: u64,
    pub time: Input,
    pub enabled: bool,
    /// Kept as it was; the model is chosen in the desktop.
    pub model: Option<String>,
    pub focus: Field,
    pub error: Option<String>,
    pub hits: Vec<(u16, usize)>,
}

impl ScheduleEditor {
    /// A new task in `here`, or without a project.
    pub fn new(projects: Vec<(String, String)>, here: Option<&str>) -> Self {
        let projects: Vec<(Option<String>, String)> = std::iter::once((None, NO_PROJECT.into()))
            .chain(projects.into_iter().map(|(id, name)| (Some(id), name)))
            .collect();
        let project = here
            .and_then(|here| {
                projects
                    .iter()
                    .position(|(id, _)| id.as_deref() == Some(here))
            })
            .unwrap_or(0);
        Self {
            id: None,
            projects,
            project,
            prompt: Input::default(),
            kind: RepeatKind::Daily,
            interval: 60,
            day: 0,
            days: WEEKDAYS,
            cursor: 0,
            date: 0,
            time: Input::holding("09:00".into()),
            enabled: true,
            model: None,
            focus: Field::Prompt,
            error: None,
            hits: Vec::new(),
        }
    }

    /// The form filled with `task`; a single run in the past is placed today.
    pub fn editing(projects: Vec<(String, String)>, task: &Schedule) -> Self {
        let mut editor = Self::new(projects, task.project_id.as_deref());
        if !editor.projects.iter().any(|(id, _)| *id == task.project_id) {
            editor
                .projects
                .push((task.project_id.clone(), "a removed project".into()));
            editor.project = editor.projects.len() - 1;
        }
        editor.id = Some(task.id.clone());
        editor.prompt = Input::holding(task.prompt.clone());
        editor.enabled = task.enabled;
        editor.model = task.model.clone();
        let mut time = Clock { hour: 9, minute: 0 };
        match task.repeat {
            Repeat::Once { at } => {
                editor.kind = RepeatKind::Once;
                if let Some(moment) = Local.timestamp_millis_opt(at).single() {
                    let days = (moment.date_naive() - Local::now().date_naive()).num_days();
                    editor.date = u64::try_from(days).unwrap_or(0).min(DATES - 1);
                    time = clock_of(moment.time());
                }
            }
            Repeat::Interval { minutes } => {
                editor.kind = RepeatKind::Interval;
                editor.interval = minutes;
            }
            Repeat::Daily { at } => (editor.kind, time) = (RepeatKind::Daily, at),
            Repeat::Weekdays { at } => (editor.kind, time) = (RepeatKind::Weekdays, at),
            Repeat::Weekends { at } => (editor.kind, time) = (RepeatKind::Weekends, at),
            Repeat::Weekly { day, at } => {
                (editor.kind, editor.day, time) = (RepeatKind::Weekly, day.min(6), at)
            }
            Repeat::Custom { days, at } => {
                (editor.kind, editor.days, time) = (RepeatKind::Custom, days, at)
            }
        }
        editor.time = Input::holding(time.to_string());
        editor
    }

    /// The rows shown for the chosen repeat.
    pub fn fields(&self) -> Vec<Field> {
        let mut fields = vec![Field::Project, Field::Prompt, Field::Repeat];
        if matches!(
            self.kind,
            RepeatKind::Once | RepeatKind::Interval | RepeatKind::Weekly | RepeatKind::Custom
        ) {
            fields.push(Field::Detail);
        }
        if self.kind != RepeatKind::Interval {
            fields.push(Field::Time);
        }
        fields.push(Field::On);
        fields
    }

    pub fn step(&mut self, down: bool) {
        let fields = self.fields();
        let at = fields.iter().position(|f| *f == self.focus).unwrap_or(0);
        let next = if down {
            (at + 1).min(fields.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        self.focus = fields[next];
    }

    pub fn kind_name(&self) -> &'static str {
        KINDS
            .iter()
            .find(|(kind, _)| *kind == self.kind)
            .map_or("", |(_, name)| name)
    }

    /// Left or right on a row of choices: the one before or after, round.
    pub fn cycle(&mut self, forward: bool) {
        let turn = |at: usize, len: usize| match forward {
            true => (at + 1) % len,
            false => (at + len - 1) % len,
        };
        match self.focus {
            Field::Project => self.project = turn(self.project, self.projects.len()),
            Field::Repeat => {
                let at = KINDS.iter().position(|(kind, _)| *kind == self.kind);
                self.kind = KINDS[turn(at.unwrap_or(0), KINDS.len())].0;
            }
            Field::Detail => match self.kind {
                RepeatKind::Once => self.date = turn(self.date as usize, DATES as usize) as u64,
                RepeatKind::Interval => {
                    let at = INTERVALS.iter().position(|m| *m == self.interval);
                    self.interval = INTERVALS[turn(at.unwrap_or(0), INTERVALS.len())];
                }
                RepeatKind::Weekly => self.day = turn(usize::from(self.day), 7) as u8,
                RepeatKind::Custom => self.cursor = turn(usize::from(self.cursor), 7) as u8,
                _ => {}
            },
            Field::On => self.enabled = !self.enabled,
            _ => {}
        }
    }

    /// Space on a custom task's days: the day under the cursor on or off.
    pub fn toggle_day(&mut self) {
        self.days ^= 1 << self.cursor.min(6);
    }

    pub fn detail(&self) -> String {
        match self.kind {
            RepeatKind::Once => date_name(self.date),
            RepeatKind::Interval => format!("Every {}", interval_name(self.interval)),
            RepeatKind::Weekly => format!(
                "on {}",
                dusk_protocol::project::DAY_NAMES[usize::from(self.day.min(6))]
            ),
            _ => String::new(),
        }
    }

    /// What the core is sent, or why the form cannot be saved yet.
    pub fn draft(&self) -> Result<ScheduleDraft, String> {
        let project_id = self
            .projects
            .get(self.project)
            .and_then(|(id, _)| id.clone());
        let prompt = self.prompt.text.trim().to_owned();
        if prompt.is_empty() {
            return Err("write what the agent does each time".into());
        }
        if self.kind == RepeatKind::Custom && self.days == 0 {
            return Err("choose at least one day".into());
        }
        let once = |at: Clock| -> Result<i64, String> {
            let date = Local::now()
                .date_naive()
                .checked_add_days(Days::new(self.date))
                .ok_or("the date is out of range")?;
            let time = NaiveTime::from_hms_opt(u32::from(at.hour), u32::from(at.minute), 0)
                .ok_or("write the time as 09:30")?;
            let moment = Local
                .from_local_datetime(&date.and_time(time))
                .earliest()
                .ok_or("that time does not exist on this day")?;
            Ok(moment.timestamp_millis())
        };
        let repeat = self
            .kind
            .repeat(&self.time.text, self.interval, self.day, self.days, once)?;
        Ok(ScheduleDraft {
            id: self.id.clone(),
            project_id,
            prompt,
            repeat,
            enabled: self.enabled,
            model: self.model.clone(),
        })
    }
}

pub fn date_name(offset: u64) -> String {
    match offset {
        0 => "Today".to_owned(),
        1 => "Tomorrow".to_owned(),
        _ => Local::now()
            .date_naive()
            .checked_add_days(Days::new(offset))
            .map_or("Later".to_owned(), |date| {
                date.format("%a %-d %b").to_string()
            }),
    }
}

fn clock_of(time: NaiveTime) -> Clock {
    use chrono::Timelike;
    Clock {
        hour: u8::try_from(time.hour()).unwrap_or(0),
        minute: u8::try_from(time.minute()).unwrap_or(0),
    }
}

/// While you were away: the tasks that ran since the user last said "got it".
pub struct AwayView {
    /// Each task that ran, with its project's name.
    pub ran: Vec<(Schedule, String)>,
    pub selected: usize,
    pub hits: Vec<(u16, usize)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projects() -> Vec<(String, String)> {
        vec![("a".into(), "Alpha".into()), ("b".into(), "Beta".into())]
    }

    #[test]
    fn the_form_makes_the_repeat_it_shows_and_keeps_what_it_edits() {
        let mut editor = ScheduleEditor::new(projects(), Some("b"));
        assert_eq!(
            editor.draft(),
            Err("write what the agent does each time".into())
        );
        editor.prompt.insert("sum up the day");
        editor.time = Input::holding("18:30".into());
        let draft = editor.draft().unwrap();
        assert_eq!(draft.project_id.as_deref(), Some("b"));
        assert_eq!(
            ScheduleEditor::new(projects(), None).projects[0],
            (None, NO_PROJECT.to_owned()),
            "a task may run without a project"
        );
        assert_eq!(
            draft.repeat,
            Repeat::Daily {
                at: Clock {
                    hour: 18,
                    minute: 30
                }
            }
        );

        editor.focus = Field::Repeat;
        editor.cycle(false);
        editor.cycle(false);
        assert_eq!(editor.kind, RepeatKind::Once);
        editor.cycle(true);
        assert_eq!(editor.kind, RepeatKind::Interval);
        assert!(!editor.fields().contains(&Field::Time));
        editor.focus = Field::Detail;
        editor.cycle(true);
        assert_eq!(
            editor.draft().unwrap().repeat,
            Repeat::Interval { minutes: 120 }
        );

        let task = Schedule {
            id: "t".into(),
            project_id: Some("a".into()),
            prompt: "look".into(),
            repeat: Repeat::Custom {
                days: 0b101,
                at: Clock { hour: 7, minute: 5 },
            },
            enabled: false,
            model: Some("p/m".into()),
            next_run_at: None,
            last_run_at: None,
            last_thread_id: None,
        };
        let editor = ScheduleEditor::editing(projects(), &task);
        let draft = editor.draft().unwrap();
        assert_eq!(draft.id.as_deref(), Some("t"));
        assert_eq!(draft.repeat, task.repeat);
        assert_eq!(draft.model, task.model);
        assert!(!draft.enabled);
    }
}
