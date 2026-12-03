//! Keys and clicks of the team's panels: the plan's tasks and their cards, the activity
//! log and the pull requests. A confirm or a retry asks `y` first; any other key keeps
//! the task as it is.

use crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};

use crate::app::{
    Action, App, Focus, Panel,
    panels::{
        EventLog, PullList, TaskAsk, TaskList, WorkAction, WorkPanel, step,
        work::{delivery_asked, listed, page, retryable, team_runs, waits_for_user, work_tasks},
    },
};

/// Lines PgUp and PgDn move a card or the log.
const PAGE: usize = 10;

impl App {
    /// The ended team's question over the message box: `y` or `yes` and Enter merges its
    /// branch into the user's, `n` or `no` and Enter keeps it. The letters are typed like
    /// any others and only Enter answers, so a message that starts with either letter is
    /// never taken for the answer to a merge.
    pub fn delivery_key(&mut self, key: KeyEvent) -> Option<Action> {
        let asked = delivery_asked(self.team.as_ref()) && matches!(self.focus, Focus::Input);
        if !asked || key.code != KeyCode::Enter || !key.modifiers.is_empty() {
            return None;
        }
        let approve = match self.input.text.trim().to_ascii_lowercase().as_str() {
            "y" | "yes" => true,
            "n" | "no" => false,
            _ => return None,
        };
        self.input.take();
        Some(Action::Work(WorkAction::Deliver(approve)))
    }

    /// `/team`, `/log` or `/pulls`, and their keys in /overview: opens the panel, and
    /// says why when there is nothing to show.
    pub fn open_work(&mut self, command: &str) -> Action {
        match command {
            "/team" if work_tasks(&self.tasks).is_empty() => {
                self.flash = Some("No plan yet; the team's tasks show here once it has one".into());
                Action::None
            }
            "/team" => {
                self.panel = Some(Panel::Work(Box::new(WorkPanel::Tasks(TaskList::default()))));
                Action::None
            }
            _ if self.thread_id.is_none() => {
                self.flash = Some("Send a message first; this belongs to a chat".into());
                Action::None
            }
            "/log" => {
                let log = EventLog {
                    reading: true,
                    ..EventLog::default()
                };
                self.panel = Some(Panel::Work(Box::new(WorkPanel::Log(log))));
                Action::Work(WorkAction::Log { before: None })
            }
            _ if self.pulls.is_empty() => {
                self.flash = Some("No pull requests in this chat yet".into());
                Action::None
            }
            _ => {
                let list = PullList {
                    reading: true,
                    ..PullList::default()
                };
                self.panel = Some(Panel::Work(Box::new(WorkPanel::Pulls(list))));
                Action::Work(WorkAction::Pulls)
            }
        }
    }

    pub(super) fn work_key(&mut self, key: KeyEvent) -> Action {
        let Some(Panel::Work(panel)) = &mut self.panel else {
            return Action::None;
        };
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        match &mut **panel {
            WorkPanel::Tasks(list) => {
                let tasks = work_tasks(&self.tasks);
                // The plan may have shrunk under events; the chosen row is the last.
                list.selected = list.selected.min(tasks.len().saturating_sub(1));
                let chosen = tasks.get(list.selected).map(|(_, task)| *task);
                // A question takes the next key: `y` does it, anything else answers no.
                if let Some(asked) = list.asking.take() {
                    return match (key.code, asked) {
                        (KeyCode::Char('y'), TaskAsk::Confirm(id)) => {
                            Action::Work(WorkAction::Confirm(id))
                        }
                        (KeyCode::Char('y'), TaskAsk::Retry(id)) => Action::RetryTasks(vec![id]),
                        (KeyCode::Char('y'), TaskAsk::Deliver) => {
                            Action::Work(WorkAction::Deliver(true))
                        }
                        (KeyCode::Char('n'), TaskAsk::Deliver) => {
                            Action::Work(WorkAction::Deliver(false))
                        }
                        (KeyCode::Char('y'), TaskAsk::StopTeam) => Action::StopTeam { turn: false },
                        _ => Action::None,
                    };
                }
                match key.code {
                    KeyCode::Esc if list.card => list.card = false,
                    KeyCode::Esc | KeyCode::Char('q') => self.panel = None,
                    KeyCode::Enter => {
                        list.card = !list.card;
                        list.row = 0;
                    }
                    KeyCode::Char('c') if chosen.is_some_and(waits_for_user) => {
                        list.asking = chosen.map(|task| TaskAsk::Confirm(task.task_id.clone()));
                    }
                    KeyCode::Char('r') if chosen.is_some_and(retryable) => {
                        list.asking = chosen.map(|task| TaskAsk::Retry(task.task_id.clone()));
                    }
                    KeyCode::Char('m') if delivery_asked(self.team.as_ref()) => {
                        list.asking = Some(TaskAsk::Deliver);
                    }
                    KeyCode::Char('s') if team_runs(self.team.as_ref()) => {
                        list.asking = Some(TaskAsk::StopTeam);
                    }
                    KeyCode::Char('o') => {
                        if let Some(owner) = chosen.and_then(|task| task.owner.as_ref()) {
                            return Action::OpenAgent(owner.thread_id.clone());
                        }
                    }
                    KeyCode::Char('l') => return self.open_work("/log"),
                    KeyCode::Char('p') => return self.open_work("/pulls"),
                    _ if list.card => scroll(&mut list.row, key.code),
                    _ if up || down => step(&mut list.selected, tasks.len(), down),
                    _ => {}
                }
            }
            WorkPanel::Log(log) => match key.code {
                KeyCode::Esc | KeyCode::Char('q') => self.panel = None,
                KeyCode::Char('m') if log.more && !log.reading => {
                    log.reading = true;
                    return Action::Work(WorkAction::Log {
                        before: log.before(),
                    });
                }
                KeyCode::Char('r') if !log.reading => {
                    log.reading = true;
                    return Action::Work(WorkAction::Log { before: None });
                }
                KeyCode::Char('t') => return self.open_work("/team"),
                KeyCode::Char('p') => return self.open_work("/pulls"),
                code => scroll(&mut log.row, code),
            },
            WorkPanel::Pulls(list) => {
                let pulls = listed(&self.pulls);
                list.selected = list.selected.min(pulls.len().saturating_sub(1));
                let chosen = pulls.get(list.selected).copied();
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => self.panel = None,
                    KeyCode::Enter => {
                        if let Some(url) = chosen.and_then(|kept| page(list.status(kept), kept)) {
                            return Action::OpenLink(url);
                        }
                        self.flash = Some("This pull request has no page to open".into());
                    }
                    KeyCode::Char('c') => {
                        let checks = chosen
                            .and_then(|kept| list.status(kept))
                            .map(|pull| pull.checks_url.clone())
                            .filter(|url| url.starts_with("https://"));
                        if let Some(url) = checks {
                            return Action::OpenLink(url);
                        }
                        self.flash = Some("No page of its checks to open".into());
                    }
                    KeyCode::Char('r') if !list.reading => {
                        list.reading = true;
                        return Action::Work(WorkAction::Pulls);
                    }
                    KeyCode::Char('t') => return self.open_work("/team"),
                    KeyCode::Char('l') => return self.open_work("/log"),
                    _ if up || down => step(&mut list.selected, pulls.len(), down),
                    _ => {}
                }
            }
        }
        Action::None
    }

    /// The wheel scrolls or chooses; a click chooses a row, and on the chosen one does
    /// what enter does.
    pub(super) fn work_mouse(&mut self, mouse: MouseEvent) -> Action {
        let Some(Panel::Work(panel)) = &mut self.panel else {
            return Action::None;
        };
        let wheel = match mouse.kind {
            MouseEventKind::ScrollUp => Some(KeyCode::Up),
            MouseEventKind::ScrollDown => Some(KeyCode::Down),
            _ => None,
        };
        if let Some(code) = wheel {
            return self.work_key(KeyEvent::from(code));
        }
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
            return Action::None;
        }
        let row = mouse.row;
        let enter = match &mut **panel {
            WorkPanel::Tasks(list) if !list.card => choose(&list.hits, &mut list.selected, row),
            WorkPanel::Pulls(list) => choose(&list.hits, &mut list.selected, row),
            _ => false,
        };
        match enter {
            true => self.work_key(KeyEvent::from(KeyCode::Enter)),
            false => Action::None,
        }
    }
}

/// Chooses the row clicked; true when it was the chosen one already.
fn choose(hits: &[(u16, usize)], selected: &mut usize, row: u16) -> bool {
    match hits.iter().find(|(at, _)| *at == row) {
        Some(&(_, index)) if index == *selected => true,
        Some(&(_, index)) => {
            *selected = index;
            false
        }
        None => false,
    }
}

/// Moves the line kept in view; the frame holds it to the text.
fn scroll(row: &mut usize, code: KeyCode) {
    match code {
        KeyCode::Down | KeyCode::Char('j') => *row += 1,
        KeyCode::Up | KeyCode::Char('k') => *row = row.saturating_sub(1),
        KeyCode::PageDown => *row += PAGE,
        KeyCode::PageUp => *row = row.saturating_sub(PAGE),
        KeyCode::Home => *row = 0,
        KeyCode::End => *row = usize::MAX / 2,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent};
    use dusk_protocol::thread::{GoalCheck, Task, TaskStatus};

    use crate::app::{Action, Panel, TaskList, WorkAction, WorkPanel, test_app};

    fn task(id: &str, status: TaskStatus) -> Task {
        Task {
            task_id: id.into(),
            description: format!("do {id}"),
            status,
            ..Task::default()
        }
    }

    fn press(app: &mut crate::app::App, code: KeyCode) -> Action {
        app.work_key(KeyEvent::from(code))
    }

    /// Ctrl+X clears only the finished agent whose window is open, and closes it; one at
    /// work stays.
    #[test]
    fn ctrl_x_clears_one_finished_agent() {
        use crate::app::{AgentWindow, Transcript};
        let mut app = test_app();
        for id in ["a", "b", "c"] {
            app.start_subagent(
                id.into(),
                "coder".into(),
                "work".into(),
                (None, None),
                None,
                None,
            );
        }
        app.subagents[0].finished_at = Some(1);
        app.subagents[2].finished_at = Some(1);
        let open = |app: &mut crate::app::App, id: &str| {
            let window = AgentWindow::new(id.into(), None, Transcript::default());
            app.panel = Some(Panel::Agent(window));
            // Ctrl+X: a plain x is typed into the box that writes to the agent.
            app.agent_window_key(KeyEvent::new(
                KeyCode::Char('x'),
                crossterm::event::KeyModifiers::CONTROL,
            ))
        };
        assert!(matches!(open(&mut app, "b"), Action::None));
        let Action::ClearAgents(gone) = open(&mut app, "a") else {
            panic!("Ctrl+X clears a finished agent");
        };
        assert_eq!(gone, ["a"]);
        assert!(app.panel.is_none());
        let left: Vec<_> = app
            .subagents
            .iter()
            .map(|view| view.thread_id.as_str())
            .collect();
        assert_eq!(left, ["b", "c"]);
    }

    /// In `/team`, `s` asks before the running team stops and `y` stops it; any other
    /// key answers no. An ended team has no `s`.
    #[test]
    fn s_and_y_in_the_team_tasks_stop_the_team() {
        use dusk_protocol::thread::{Team, TeamEnd, TeamStatus, TeamUsed};
        let mut app = test_app();
        app.tasks = vec![task("a", TaskStatus::Running)];
        let team = |status| Team {
            thread_id: "lead".into(),
            status,
            at_once: 1,
            used: TeamUsed::default(),
            members: Vec::new(),
            started_at: None,
            ended_at: None,
            winding_since: None,
            branch: None,
            goal: String::new(),
        };
        app.team = Some(team(TeamStatus::Running));
        app.panel = Some(Panel::Work(Box::new(WorkPanel::Tasks(TaskList::default()))));
        assert!(matches!(press(&mut app, KeyCode::Char('s')), Action::None));
        assert!(matches!(press(&mut app, KeyCode::Char('x')), Action::None));
        press(&mut app, KeyCode::Char('s'));
        assert!(matches!(
            press(&mut app, KeyCode::Char('y')),
            Action::StopTeam { turn: false }
        ));
        app.team = Some(team(TeamStatus::Ended(TeamEnd::Done)));
        press(&mut app, KeyCode::Char('s'));
        assert!(matches!(press(&mut app, KeyCode::Char('y')), Action::None));
    }

    /// The ended team's question about its branch: `m` asks it, `y` merges, `n` keeps,
    /// and with nothing asked `m` does nothing.
    #[test]
    fn the_team_branch_is_merged_or_kept_only_after_m_and_an_answer() {
        use dusk_protocol::thread::{DeliveryState, TeamBranch, TeamDelivery};
        let mut app = test_app();
        app.tasks = vec![task("a", TaskStatus::Done)];
        app.panel = Some(Panel::Work(Box::new(WorkPanel::Tasks(TaskList::default()))));
        assert!(matches!(press(&mut app, KeyCode::Char('m')), Action::None));
        assert!(matches!(press(&mut app, KeyCode::Char('y')), Action::None));
        let mut team = dusk_protocol::thread::Team {
            thread_id: "lead".into(),
            status: dusk_protocol::thread::TeamStatus::Ended(dusk_protocol::thread::TeamEnd::Done),
            at_once: 1,
            used: dusk_protocol::thread::TeamUsed::default(),
            members: Vec::new(),
            started_at: None,
            ended_at: None,
            winding_since: None,
            branch: None,
            goal: String::new(),
        };
        team.branch = Some(TeamBranch {
            name: "team/abcd1234".into(),
            into: "main".into(),
            queue: Vec::new(),
            delivery: Some(TeamDelivery {
                state: DeliveryState::PendingApproval,
                commits: 2,
                files: 1,
                tasks: vec!["a".into()],
                note: String::new(),
            }),
        });
        app.team = Some(team);
        press(&mut app, KeyCode::Char('m'));
        assert!(matches!(press(&mut app, KeyCode::Char('x')), Action::None));
        press(&mut app, KeyCode::Char('m'));
        assert!(matches!(
            press(&mut app, KeyCode::Char('n')),
            Action::Work(WorkAction::Deliver(false))
        ));
        press(&mut app, KeyCode::Char('m'));
        assert!(matches!(
            press(&mut app, KeyCode::Char('y')),
            Action::Work(WorkAction::Deliver(true))
        ));
    }

    /// Confirm and retry act on the chosen task only, and only after `y`; any other key
    /// answers no.
    #[test]
    fn confirm_and_retry_ask_first_and_take_one_task() {
        let mut app = test_app();
        let mut waiting = task("a", TaskStatus::Review);
        waiting.gate = Some(GoalCheck::UserConfirmation);
        app.tasks = vec![
            waiting,
            task("b", TaskStatus::Failed),
            task("c", TaskStatus::Failed),
        ];
        app.panel = Some(Panel::Work(Box::new(WorkPanel::Tasks(TaskList::default()))));
        // The failed task cannot be confirmed, the waiting one not retried.
        assert!(matches!(press(&mut app, KeyCode::Char('r')), Action::None));
        assert!(matches!(press(&mut app, KeyCode::Char('y')), Action::None));
        press(&mut app, KeyCode::Char('c'));
        assert!(matches!(press(&mut app, KeyCode::Char('n')), Action::None));
        press(&mut app, KeyCode::Char('c'));
        let Action::Work(WorkAction::Confirm(id)) = press(&mut app, KeyCode::Char('y')) else {
            panic!("y confirms");
        };
        assert_eq!(id, "a");
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Char('c'));
        assert!(matches!(press(&mut app, KeyCode::Char('y')), Action::None));
        press(&mut app, KeyCode::Char('r'));
        let Action::RetryTasks(ids) = press(&mut app, KeyCode::Char('y')) else {
            panic!("y retries");
        };
        assert_eq!(ids, ["b"]);
        // The plan shrank under the chosen row: the last row is the one keys act on.
        press(&mut app, KeyCode::Down);
        app.tasks.truncate(2);
        press(&mut app, KeyCode::Char('r'));
        let Action::RetryTasks(ids) = press(&mut app, KeyCode::Char('y')) else {
            panic!("the last row is chosen");
        };
        assert_eq!(ids, ["b"]);
    }
}
