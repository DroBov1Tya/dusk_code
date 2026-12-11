//! Keys of the open panels and windows.

use super::EFFORTS;
use crate::app::{
    Action, App, Panel,
    panels::{AtOnceEdit, Connection, ModelRow, PlansAsk, SecretEntry, step},
    schedule::ScheduleAction,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use dusk_protocol::{
    client::Command,
    config::bounds::MIN_TEAM_AT_ONCE,
    release::InstallStage,
    thread::{MAX_TEAM_AT_ONCE, PlanFile},
};

impl App {
    pub(super) fn panel_key(&mut self, key: KeyEvent) -> Action {
        if matches!(self.panel, Some(Panel::Settings(_))) {
            return self.settings_key(key);
        }
        if matches!(self.panel, Some(Panel::Workshop(_))) {
            return self.workshop_key(key);
        }
        if let Some(action) = self.providers_key(key) {
            return action;
        }
        if matches!(self.panel, Some(Panel::Threads(_))) {
            return self.threads_key(key);
        }
        if matches!(self.panel, Some(Panel::Sheet(_))) {
            return self.sheet_key(key);
        }
        if matches!(self.panel, Some(Panel::Work(_))) {
            return self.work_key(key);
        }
        if self.panel.as_ref().is_some_and(super::folders::owns) {
            return self.folders_key(key);
        }
        let busy = self.is_busy();
        let Some(panel) = &mut self.panel else {
            return Action::None;
        };
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        match panel {
            Panel::Connect(form) if form.preset.is_none() => match key.code {
                KeyCode::Esc => self.panel = None,
                KeyCode::Enter => match form.preset_at(form.choice) {
                    Some(preset) if preset.signs_in() => {
                        self.panel = None;
                        return Action::SignIn(preset.kind.id());
                    }
                    Some(preset) => form.pick(preset),
                    None => {}
                },
                // The Workshop, at the plugin saved providers wait for when there is one.
                KeyCode::Char('w') => {
                    let filter = form.missing_plugin().unwrap_or_default();
                    let view = crate::app::Workshop {
                        filter,
                        ..crate::app::Workshop::default()
                    };
                    self.panel = Some(Panel::Workshop(Box::new(view)));
                    return Action::LoadStore;
                }
                _ if up || down => step(&mut form.choice, form.presets.len(), down),
                _ => {}
            },
            Panel::Connect(form) => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                let Some(preset) = form.preset.clone() else {
                    return Action::None;
                };
                match key.code {
                    KeyCode::Esc => form.back(),
                    KeyCode::Char('o') if ctrl => {
                        if let Some(page) = preset.key_page() {
                            return Action::OpenLink(page.into());
                        }
                    }
                    KeyCode::Up | KeyCode::Down => {
                        step(
                            &mut form.selected,
                            Connection::FIELDS,
                            key.code == KeyCode::Down,
                        );
                    }
                    KeyCode::Tab | KeyCode::BackTab => {
                        let back = key.code == KeyCode::BackTab
                            || key.modifiers.contains(KeyModifiers::SHIFT);
                        let count = Connection::FIELDS;
                        form.selected = if back {
                            (form.selected + count - 1) % count
                        } else {
                            (form.selected + 1) % count
                        };
                    }
                    KeyCode::Enter if form.selected + 1 < Connection::FIELDS => form.selected += 1,
                    KeyCode::Enter => {
                        let base_url = form.fields[1].text.trim().to_owned();
                        let address = match preset.own_url() && base_url.is_empty() {
                            true => Ok(base_url),
                            false => dusk_protocol::client::connect::check_address(&base_url),
                        };
                        if let Err(why) = &address {
                            form.error = Some((*why).into());
                            form.selected = 1;
                        } else if dusk_protocol::config::is_reserved_name(&form.fields[0].text) {
                            form.error = Some(dusk_protocol::config::RESERVED_NAME_WARNING.into());
                            form.selected = 0;
                        } else if preset.needs_key() && form.fields[2].is_empty() {
                            form.error = Some("This provider needs an API key".into());
                            form.selected = 2;
                        } else {
                            let given = |index: usize| {
                                let text = form.fields[index].text.trim();
                                (!text.is_empty()).then(|| text.to_owned())
                            };
                            return Action::Connect {
                                kind: preset.kind(),
                                name: given(0),
                                base_url: address.unwrap_or_default(),
                                api_key: given(2),
                            };
                        }
                    }
                    code => {
                        let alt = key.modifiers.contains(KeyModifiers::ALT);
                        if let Some(field) = form.field() {
                            match code {
                                KeyCode::Char(c) if !ctrl && !alt => {
                                    field.insert(c.encode_utf8(&mut [0; 4]));
                                    form.error = None;
                                }
                                KeyCode::Backspace => field.backspace(),
                                KeyCode::Delete => field.delete(),
                                KeyCode::Left => field.left(),
                                KeyCode::Right => field.right(),
                                KeyCode::Home => field.home(),
                                KeyCode::End => field.end(),
                                _ => {}
                            }
                        }
                    }
                }
                return Action::None;
            }
            Panel::Update {
                info,
                note,
                progress,
                ..
            } => {
                // Once replacement starts there is no safe cancellation contract.
                if progress.is_some_and(|progress| progress.stage != InstallStage::Complete) {
                    return Action::None;
                }
                match key.code {
                    KeyCode::Enter if progress.is_none() => {
                        if let Some(info) = info.as_ref().filter(|info| info.to_install()) {
                            return Action::InstallUpdate(info.latest.clone());
                        }
                    }
                    // What the window says, an error above all, to paste elsewhere.
                    KeyCode::Char('y') => {
                        let mut text = info
                            .as_ref()
                            .map(|info| {
                                format!("running {}\nnewest {}\n", info.current, info.latest)
                            })
                            .unwrap_or_default();
                        text.extend(note.iter().map(|note| format!("{note}\n")));
                        if !text.is_empty() {
                            return Action::Copy(text.trim_end().to_owned());
                        }
                    }
                    KeyCode::Tab | KeyCode::Char('c') => {
                        if let Some(info) = info {
                            let channel = info.channel.other().name().to_owned();
                            return Action::Command(Command::Update {
                                channel: Some(channel),
                            });
                        }
                    }
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Undo { points, selected } => {
                match key.code {
                    _ if up || down => step(selected, points.len(), down),
                    KeyCode::Enter if busy => {
                        self.flash = Some("stop the agent first: Esc".into());
                    }
                    KeyCode::Enter => {
                        let sequence = points.get(*selected).map(|point| point.sequence);
                        self.panel = None;
                        if let Some(sequence) = sequence {
                            return Action::Send(format!("/undo {sequence}"));
                        }
                    }
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Sources {
                sources,
                selected,
                removing,
            } => {
                let source = sources.get(*selected);
                match key.code {
                    KeyCode::Char('d') if !*removing => {
                        *removing = true;
                        return Action::None;
                    }
                    KeyCode::Char('d') => {
                        if let Some(source) = source {
                            return Action::RemoveSource(source.source_id.clone());
                        }
                    }
                    _ if up || down => step(selected, sources.len(), down),
                    KeyCode::Enter => {
                        if let Some(source) = source {
                            return Action::ReadSource {
                                id: source.source_id.clone(),
                                offset: 0,
                            };
                        }
                    }
                    KeyCode::Char(' ') => {
                        if let Some(source) = source {
                            return Action::PinSource {
                                id: source.source_id.clone(),
                                pinned: !source.pinned,
                            };
                        }
                    }
                    KeyCode::Esc => {
                        self.panel = None;
                        return Action::None;
                    }
                    _ => {}
                }
                *removing = false;
                return Action::None;
            }
            Panel::Plans {
                plans,
                selected,
                asking,
            } => {
                // A key held down sends `d` twice: only `y` answers yes.
                if let Some(ask) = asking.take() {
                    if key.code != KeyCode::Char('y') {
                        return Action::None;
                    }
                    return match ask {
                        PlansAsk::Delete => plans.get(*selected).map_or(Action::None, |plan| {
                            Action::RemovePlan(plan.source_id.clone())
                        }),
                        PlansAsk::Old => Action::RemoveOldPlans,
                    };
                }
                match key.code {
                    KeyCode::Char('d') if !plans.is_empty() => *asking = Some(PlansAsk::Delete),
                    KeyCode::Char('o') if plans.iter().any(PlanFile::old) => {
                        *asking = Some(PlansAsk::Old);
                    }
                    KeyCode::Char('o') => {
                        self.flash = Some("no old plans: none is replaced or finished".into());
                    }
                    _ if up || down => step(selected, plans.len(), down),
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Jobs(view) => {
                match key.code {
                    _ if up || down => {
                        step(&mut view.selected, view.jobs.len(), down);
                        view.open = false;
                        view.stale = true;
                    }
                    KeyCode::Enter => {
                        view.open = !view.open;
                        view.stale = true;
                    }
                    KeyCode::Char('x') => {
                        let stoppable = view
                            .jobs
                            .get(view.selected)
                            .filter(|job| job.running && job.stoppable);
                        match stoppable {
                            Some(job) => return Action::StopJob(job.job_id.clone()),
                            None => self.flash = Some("this job cannot be stopped here".into()),
                        }
                    }
                    KeyCode::Char('r') => view.stale = true,
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Effort { selected } => {
                match key.code {
                    _ if up || down => step(selected, EFFORTS.len(), down),
                    KeyCode::Enter => {
                        let level = EFFORTS[*selected].to_owned();
                        self.panel = None;
                        return Action::Command(Command::Effort {
                            level: Some(level),
                            thread_id: None,
                        });
                    }
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Plugins {
                entry: Some(entry), ..
            } => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                let alt = key.modifiers.contains(KeyModifiers::ALT);
                match key.code {
                    KeyCode::Esc => {
                        if let Panel::Plugins { entry, .. } = panel {
                            *entry = None;
                        }
                    }
                    KeyCode::Enter if entry.key.is_empty() => {
                        let typed = entry.input.text.trim();
                        let Some((key, value)) = typed.split_once('=') else {
                            entry.error = Some("type key=value, or key= for its default".into());
                            return Action::None;
                        };
                        let value = value.trim();
                        return Action::SetPluginSetting {
                            plugin: entry.plugin.clone(),
                            key: key.trim().to_owned(),
                            value: (!value.is_empty()).then(|| value.to_owned()),
                        };
                    }
                    KeyCode::Enter => {
                        return Action::SetPluginSecret {
                            plugin: entry.plugin.clone(),
                            key: entry.key.clone(),
                            value: entry.input.text.clone(),
                        };
                    }
                    KeyCode::Char(c) if !ctrl && !alt => {
                        entry.input.insert(c.encode_utf8(&mut [0; 4]));
                        entry.error = None;
                    }
                    KeyCode::Backspace => entry.input.backspace(),
                    KeyCode::Delete => entry.input.delete(),
                    KeyCode::Left => entry.input.left(),
                    KeyCode::Right => entry.input.right(),
                    KeyCode::Home => entry.input.home(),
                    KeyCode::End => entry.input.end(),
                    _ => {}
                }
                return Action::None;
            }
            Panel::Plugins { selected, entry } => {
                let plugin = self
                    .plugins
                    .get(*selected)
                    .map(|plugin| plugin.name.clone());
                match key.code {
                    _ if up || down => step(selected, self.plugins.len(), down),
                    KeyCode::Char('s') => {
                        let secret = self.plugins.get(*selected).and_then(|plugin| {
                            let (key, _) = plugin.secrets.first()?;
                            Some(SecretEntry {
                                plugin: plugin.name.clone(),
                                key: key.clone(),
                                input: crate::app::Input::default(),
                                error: None,
                            })
                        });
                        match secret {
                            Some(secret) => *entry = Some(secret),
                            None => self.flash = Some("this plugin has no secret setting".into()),
                        }
                    }
                    KeyCode::Char('e') => {
                        let setting = self.plugins.get(*selected).and_then(|plugin| {
                            plugin
                                .fields
                                .iter()
                                .any(|(_, value)| value.is_some())
                                .then(|| SecretEntry {
                                    plugin: plugin.name.clone(),
                                    key: String::new(),
                                    input: crate::app::Input::default(),
                                    error: None,
                                })
                        });
                        match setting {
                            Some(setting) => *entry = Some(setting),
                            None => self.flash = Some("this plugin has no settings to edit".into()),
                        }
                    }
                    KeyCode::Char(' ') | KeyCode::Enter => {
                        return plugin.map_or(Action::None, Action::TogglePlugin);
                    }
                    KeyCode::Char('w') => {
                        let view = crate::app::Workshop {
                            from_plugins: true,
                            ..crate::app::Workshop::default()
                        };
                        self.panel = Some(Panel::Workshop(Box::new(view)));
                        return Action::LoadStore;
                    }
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Unsent { selected } => {
                match key.code {
                    _ if up || down => step(selected, self.local_unsent.len(), down),
                    KeyCode::Enter => {
                        return self
                            .local_unsent
                            .get(*selected)
                            .map_or(Action::None, |item| Action::Resend(item.id.clone()));
                    }
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Paste(_) => return self.editor_key(key),
            Panel::Agent(_) => return self.agent_window_key(key),
            // While filtering, letters are the filter's; Escape empties it, then stops it.
            Panel::Models(list) if list.filter.is_some() => {
                let filter = list.filter.get_or_insert_default();
                match key.code {
                    KeyCode::Char(typed) => filter.push(typed),
                    KeyCode::Backspace => {
                        filter.pop();
                    }
                    KeyCode::Esc if filter.is_empty() => list.filter = None,
                    KeyCode::Esc => filter.clear(),
                    KeyCode::Up | KeyCode::Down => {
                        let count = list.rows().len();
                        step(&mut list.selected, count, key.code == KeyCode::Down);
                        return Action::None;
                    }
                    KeyCode::Enter => {
                        if let Some(ModelRow::Model { name, .. }) =
                            list.rows().get(list.selected).cloned()
                        {
                            return Action::Command(Command::Model {
                                name: Some(name),
                                thread_id: None,
                            });
                        }
                        return Action::None;
                    }
                    _ => return Action::None,
                }
                // The first match is selected as the filter changes.
                list.selected = list
                    .rows()
                    .iter()
                    .position(|row| matches!(row, ModelRow::Model { .. }))
                    .unwrap_or(0);
                list.removing = None;
            }
            Panel::Models(list) => match key.code {
                KeyCode::Char('/') => {
                    list.filter = Some(String::new());
                    list.removing = None;
                }
                _ if up || down => {
                    let count = list.rows().len();
                    step(&mut list.selected, count, down);
                    list.removing = None;
                }
                KeyCode::Enter => match list.rows().get(list.selected).cloned() {
                    Some(ModelRow::Model { name, .. }) => {
                        return Action::Command(Command::Model {
                            name: Some(name),
                            thread_id: None,
                        });
                    }
                    Some(ModelRow::Provider(_)) => {
                        return Action::Command(Command::Model {
                            name: None,
                            thread_id: None,
                        });
                    }
                    None => {}
                },
                // Removing asks twice: the first press names the provider.
                KeyCode::Char('d') => {
                    let Some(provider) = list
                        .rows()
                        .get(list.selected)
                        .map(|row| row.provider().to_owned())
                    else {
                        return Action::None;
                    };
                    if list.removing.as_deref() == Some(provider.as_str()) {
                        list.removing = None;
                        return Action::Disconnect(provider);
                    }
                    list.removing = Some(provider);
                }
                KeyCode::Char('t') => {
                    let rows = list.rows();
                    let Some(provider) = rows.get(list.selected).map(ModelRow::provider) else {
                        return Action::None;
                    };
                    let on = list
                        .providers
                        .iter()
                        .flatten()
                        .any(|status| status.name == provider && status.enabled);
                    return Action::ProviderEnabled(provider.to_owned(), !on);
                }
                KeyCode::Char('c') => {
                    self.panel = Some(Panel::Connect(Connection::of(&self.status)))
                }
                KeyCode::Char('r') => {
                    return Action::Command(Command::Model {
                        name: None,
                        thread_id: None,
                    });
                }
                KeyCode::Esc => self.panel = None,
                _ => {}
            },
            Panel::Schedules {
                tasks,
                selected,
                removing,
            } => {
                let id = tasks.get(*selected).map(|task| task.id.clone());
                match key.code {
                    _ if up || down => {
                        step(selected, tasks.len(), down);
                        *removing = false;
                    }
                    KeyCode::Enter => {
                        return id
                            .map_or(Action::None, |id| Action::Schedule(ScheduleAction::Run(id)));
                    }
                    KeyCode::Char(' ') => {
                        let on = tasks.get(*selected).is_some_and(|task| !task.enabled);
                        return id.map_or(Action::None, |id| {
                            Action::Schedule(ScheduleAction::Toggle { id, on })
                        });
                    }
                    // Removing asks twice.
                    KeyCode::Char('d') if *removing => {
                        return id.map_or(Action::None, |id| {
                            Action::Schedule(ScheduleAction::Delete(id))
                        });
                    }
                    KeyCode::Char('d') => *removing = true,
                    KeyCode::Char('n') => return Action::Schedule(ScheduleAction::New),
                    KeyCode::Char('e') => {
                        return id.map_or(Action::None, |id| {
                            Action::Schedule(ScheduleAction::Edit(id))
                        });
                    }
                    KeyCode::Char('w') => return Action::Schedule(ScheduleAction::Away),
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
            }
            Panel::Help => {
                if !scroll(&mut self.help_row, key.code, up, down) {
                    self.panel = None;
                }
            }
            // The drawing keeps the row within the lines.
            Panel::Context { row, .. } => {
                if !scroll(row, key.code, up, down) {
                    self.panel = None;
                }
            }
            Panel::Source(reader) => {
                if scroll(&mut reader.row, key.code, up, down) {
                    return Action::None;
                }
                match key.code {
                    KeyCode::Char('m') if reader.reads_on() => {
                        if let Some(offset) = reader.next {
                            return Action::ReadSource {
                                id: reader.source.source_id.clone(),
                                offset,
                            };
                        }
                    }
                    KeyCode::Char('c') if !reader.text.is_empty() => {
                        return Action::Copy(reader.text.clone());
                    }
                    KeyCode::Esc => {
                        let (sources, selected) =
                            (std::mem::take(&mut reader.sources), reader.selected);
                        self.panel = Some(Panel::Sources {
                            sources,
                            selected,
                            removing: false,
                        });
                    }
                    _ => {}
                }
            }
            Panel::Overview(view) => {
                let team = self.team.as_ref().filter(|team| team.ended().is_none());
                if let Some(edit) = &mut view.at_once {
                    // The protocol's most bounds the stepper; the core holds it to the
                    // settings and says so under it.
                    let by = match key.code {
                        KeyCode::Esc => {
                            view.at_once = None;
                            return Action::None;
                        }
                        KeyCode::Enter => return Action::SetTeamAtOnce(edit.at_once),
                        KeyCode::Left | KeyCode::Down | KeyCode::Char('-') => -1,
                        KeyCode::Right | KeyCode::Up | KeyCode::Char('+' | '=') => 1,
                        _ => 0,
                    };
                    edit.at_once = edit
                        .at_once
                        .saturating_add_signed(by)
                        .clamp(MIN_TEAM_AT_ONCE, MAX_TEAM_AT_ONCE);
                    edit.error = None;
                    return Action::None;
                }
                // `s` asks "Stop team? y/n": only `y` stops, and any other key, `s` held
                // down included, answers no.
                let stopping = std::mem::take(&mut view.stopping);
                let retrying = std::mem::take(&mut view.retrying);
                let members = self.team.as_ref().map_or(0, |team| team.members.len());
                let failed = failed_ids(&self.tasks);
                match (key.code, team) {
                    (KeyCode::Tab, _) if members > 0 => {
                        view.member = Some(view.member.map_or(0, |at| (at + 1) % members));
                    }
                    (KeyCode::BackTab, _) if members > 0 => {
                        view.member = Some(
                            view.member
                                .map_or(members - 1, |at| (at + members - 1) % members),
                        );
                    }
                    (KeyCode::Enter, _) if view.member.is_some() => {
                        let chosen = self
                            .team
                            .as_ref()
                            .zip(view.member)
                            .and_then(|(team, at)| team.members.get(at));
                        if let Some(member) = chosen {
                            return Action::OpenAgent(member.thread_id.clone());
                        }
                    }
                    (KeyCode::Char('y'), Some(_)) if stopping => {
                        return Action::StopTeam { turn: false };
                    }
                    (KeyCode::Char('y'), _) if retrying && !failed.is_empty() => {
                        return Action::RetryTasks(failed);
                    }
                    // Any other key answers no, and does nothing else.
                    _ if stopping || retrying => {}
                    (KeyCode::Char('r'), _) if !failed.is_empty() => view.retrying = true,
                    (KeyCode::Char('s'), Some(_)) => view.stopping = true,
                    (KeyCode::Char('t'), _) => return self.open_work("/team"),
                    (KeyCode::Char('l'), _) => return self.open_work("/log"),
                    (KeyCode::Char('p'), _) => return self.open_work("/pulls"),
                    (KeyCode::Char('a'), Some(team)) => {
                        view.at_once = Some(AtOnceEdit {
                            at_once: team.at_once,
                            error: None,
                        });
                    }
                    _ if !scroll(&mut view.row, key.code, up, down) => self.panel = None,
                    _ => {}
                }
            }
            Panel::Settings(_) | Panel::Workshop(_) => {}
            Panel::Threads(_) | Panel::Sheet(_) | Panel::Work(_) => {}
            // `folders_key` takes these.
            Panel::Diff(_)
            | Panel::Projects(_)
            | Panel::Files(_)
            | Panel::ScheduleEdit(_)
            | Panel::Away(_)
            | Panel::Contents(_) => {}
        }
        Action::None
    }
}

/// Moves a text panel's top row; any key but the scrolling ones answers false, to close.
fn scroll(row: &mut usize, code: KeyCode, up: bool, down: bool) -> bool {
    *row = match code {
        _ if up => row.saturating_sub(1),
        _ if down => *row + 1,
        KeyCode::PageUp => row.saturating_sub(10),
        KeyCode::PageDown => *row + 10,
        _ => return false,
    };
    true
}

impl App {
    /// The plan's failed tasks of the lead's own work, which `r` in the Overview retries.
    pub fn failed_tasks(&self) -> Vec<String> {
        failed_ids(&self.tasks)
    }
}

fn failed_ids(tasks: &[dusk_protocol::thread::Task]) -> Vec<String> {
    use dusk_protocol::thread::{TaskDuty, TaskStatus};
    tasks
        .iter()
        .filter(|task| task.status == TaskStatus::Failed && task.duty == TaskDuty::Work)
        .map(|task| task.task_id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent};
    use dusk_protocol::thread::{
        ContextReport, Overview, TaskStatus, Team, TeamEnd, TeamMember, TeamStatus, TeamUsed,
    };

    use crate::app::{Action, App, OverviewView, Panel, tabs::tests::app};

    fn team(status: TeamStatus) -> Team {
        let member = |thread: &str| TeamMember {
            thread_id: thread.into(),
            name: thread.into(),
            role: None,
            model: None,
            task_id: format!("task-{thread}"),
            summary: String::new(),
            status: TaskStatus::Running,
        };
        Team {
            thread_id: "lead".into(),
            status,
            at_once: 3,
            used: TeamUsed::default(),
            members: vec![member("m1"), member("m2")],
            started_at: None,
            ended_at: None,
            winding_since: None,
            branch: None,
            goal: String::new(),
        }
    }

    fn overview(status: TeamStatus) -> App {
        let mut app = app();
        app.team = Some(team(status));
        let report = ContextReport {
            total: 0,
            limit: 0,
            sections: Vec::new(),
            sources: Vec::new(),
            compactions: 0,
            saved_tokens: 0,
        };
        app.panel = Some(Panel::Overview(Box::new(OverviewView::new(
            Overview::default(),
            report,
        ))));
        app
    }

    fn press(app: &mut App, code: KeyCode) -> Action {
        app.panel_key(KeyEvent::from(code))
    }

    /// Hidden models are left out but for the one in use; `/` filters, letters are its
    /// text, and Escape empties it before it stops filtering.
    #[test]
    fn the_model_list_filters_and_leaves_hidden_models_out() {
        use crate::app::{ModelList, panels::ModelRow};
        use dusk_protocol::model::{Model, ProviderStatus};

        let model = |id: &str| Model {
            id: id.into(),
            context_window: None,
            max_output: None,
        };
        let provider = ProviderStatus {
            name: "or".into(),
            kind: Default::default(),
            models: Ok(vec![model("qwen-max"), model("qwen-coder"), model("glm")]),
            balance: None,
            limits: None,
            enabled: true,
            failure: None,
            hidden: vec!["qwen-coder".into(), "glm".into()],
        };
        let mut app = app();
        let list = ModelList::checked(Some("or/glm".into()), vec![provider]);
        app.panel = Some(Panel::Models(list));
        let names = |app: &App| match &app.panel {
            Some(Panel::Models(list)) => list
                .rows()
                .into_iter()
                .filter_map(|row| match row {
                    ModelRow::Model { name, .. } => Some(name),
                    ModelRow::Provider(_) => None,
                })
                .collect::<Vec<_>>(),
            _ => panic!("the list closed"),
        };
        assert_eq!(names(&app), ["or/qwen-max", "or/glm"]);
        press(&mut app, KeyCode::Char('/'));
        for typed in "max".chars() {
            press(&mut app, KeyCode::Char(typed));
        }
        assert_eq!(names(&app), ["or/qwen-max"]);
        assert!(matches!(
            press(&mut app, KeyCode::Enter),
            Action::Command(dusk_protocol::client::Command::Model { name: Some(name), .. }) if name == "or/qwen-max"
        ));
        press(&mut app, KeyCode::Esc);
        assert_eq!(names(&app).len(), 2);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
        assert!(app.panel.is_none());
    }

    /// Esc in a chat whose team runs asks first, with who is at work: only `y` stops
    /// the chat and its team; any other key, a second Esc included, answers no. A chat
    /// without a running team stops on Esc as before.
    #[test]
    fn esc_stops_a_running_team_only_on_yes() {
        use crate::app::Activity;
        let chat = |status| {
            let mut app = app();
            app.thread_id = Some("lead".into());
            app.team = Some(team(status));
            app.activity = Activity::Thinking;
            app
        };
        let esc = |app: &mut App| app.key(KeyEvent::from(KeyCode::Esc));
        let mut app = chat(TeamStatus::Running);
        assert!(matches!(esc(&mut app), Action::None));
        assert_eq!(
            app.flash.as_deref(),
            Some("Stop the team? y/n: 2 members at work (m1, m2)")
        );
        assert!(matches!(esc(&mut app), Action::None), "Esc again is a no");
        assert!(app.stopping_team.is_none());
        assert!(matches!(esc(&mut app), Action::None), "and asks anew");
        assert!(matches!(
            app.key(KeyEvent::from(KeyCode::Char('y'))),
            Action::StopTeam { turn: true }
        ));
        // Asked in one chat, a `y` in another stops nothing.
        let mut app = chat(TeamStatus::Running);
        esc(&mut app);
        app.thread_id = Some("other".into());
        assert!(matches!(
            app.key(KeyEvent::from(KeyCode::Char('y'))),
            Action::None
        ));
        let mut ended = chat(TeamStatus::Ended(TeamEnd::Done));
        assert!(matches!(esc(&mut ended), Action::Cancel));
    }

    /// With the lead idle and its members at work, Esc asks about the team whatever the
    /// agents' cards say, and `y` stops the team without a turn of the chat to stop.
    #[test]
    fn esc_asks_about_a_team_at_work_while_the_lead_is_idle() {
        let mut app = app();
        app.thread_id = Some("lead".into());
        app.team = Some(team(TeamStatus::Running));
        assert!(!app.is_busy() && !app.agents_at_work());
        assert!(matches!(
            app.key(KeyEvent::from(KeyCode::Esc)),
            Action::None
        ));
        assert_eq!(
            app.flash.as_deref(),
            Some("Stop the team? y/n: 2 members at work (m1, m2)")
        );
        assert!(matches!(
            app.key(KeyEvent::from(KeyCode::Char('y'))),
            Action::StopTeam { turn: false }
        ));
        // Nothing at work in a running team, and nothing else: Esc stops nothing.
        let mut idle = team(TeamStatus::Running);
        for member in &mut idle.members {
            member.status = TaskStatus::Done;
        }
        app.team = Some(idle);
        assert!(!app.team_at_work());
    }

    /// `s` asks before a team stops: only `y` stops it, and any other key, a second
    /// `s` from a key held down included, answers no.
    #[test]
    fn a_team_stops_only_on_yes() {
        let asking = |app: &App| matches!(&app.panel, Some(Panel::Overview(view)) if view.stopping);
        let mut app = overview(TeamStatus::Running);
        assert!(matches!(press(&mut app, KeyCode::Char('s')), Action::None));
        assert!(asking(&app));
        // A second `s`, as a key held down sends, answers no.
        assert!(matches!(press(&mut app, KeyCode::Char('s')), Action::None));
        assert!(!asking(&app));
        press(&mut app, KeyCode::Char('s'));
        assert!(matches!(press(&mut app, KeyCode::Char('n')), Action::None));
        assert!(
            !asking(&app) && app.panel.is_some(),
            "an answer closes nothing"
        );
        press(&mut app, KeyCode::Char('s'));
        assert!(matches!(
            press(&mut app, KeyCode::Char('y')),
            Action::StopTeam { turn: false }
        ));
        // An ended team has nothing to stop: `s` closes the panel as any key does.
        let mut ended = overview(TeamStatus::Ended(TeamEnd::Steps));
        press(&mut ended, KeyCode::Char('s'));
        assert!(ended.panel.is_none());
    }

    /// `a` opens members at once on the team's own; left and right step it within the
    /// protocol's bounds, enter saves, esc leaves it.
    #[test]
    fn members_at_once_step_and_save() {
        let mut app = overview(TeamStatus::Running);
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Right);
        assert!(matches!(
            press(&mut app, KeyCode::Enter),
            Action::SetTeamAtOnce(4)
        ));
        for _ in 0..12 {
            press(&mut app, KeyCode::Left);
        }
        assert!(matches!(
            press(&mut app, KeyCode::Enter),
            Action::SetTeamAtOnce(1)
        ));
        press(&mut app, KeyCode::Esc);
        let Some(Panel::Overview(view)) = &app.panel else {
            panic!("the Overview closed");
        };
        assert!(view.at_once.is_none());
    }

    /// `r` asks before the failed tasks are retried, ended team or not: only `y` retries
    /// them, and with none failed `r` closes the panel as any key does.
    #[test]
    fn failed_tasks_retry_only_on_yes() {
        use dusk_protocol::thread::{Task, TaskDuty};
        let task = |id: &str, status: TaskStatus, duty: TaskDuty| Task {
            task_id: id.into(),
            status,
            duty,
            ..Task::default()
        };
        let mut app = overview(TeamStatus::Ended(TeamEnd::Steps));
        app.tasks = vec![
            task("t1", TaskStatus::Failed, TaskDuty::Work),
            task("t2", TaskStatus::Done, TaskDuty::Work),
            task("r1", TaskStatus::Failed, TaskDuty::Review),
        ];
        press(&mut app, KeyCode::Char('r'));
        assert!(matches!(press(&mut app, KeyCode::Char('n')), Action::None));
        assert!(app.panel.is_some(), "an answer closes nothing");
        press(&mut app, KeyCode::Char('r'));
        let Action::RetryTasks(ids) = press(&mut app, KeyCode::Char('y')) else {
            panic!("nothing retried");
        };
        assert_eq!(ids, ["t1"]);
        app.tasks.clear();
        press(&mut app, KeyCode::Char('r'));
        assert!(app.panel.is_none());
    }

    /// Tab chooses a member and enter opens its chat.
    #[test]
    fn a_member_opens_from_the_overview() {
        let mut app = overview(TeamStatus::Running);
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Tab);
        let Action::OpenAgent(thread) = press(&mut app, KeyCode::Enter) else {
            panic!("no member opened");
        };
        assert_eq!(thread, "m2");
    }

    /// `d` and `o` ask first; only `y` deletes, any other key, `d` again too, keeps.
    #[test]
    fn a_plan_is_deleted_only_on_yes() {
        use crate::app::PlansAsk;
        use dusk_protocol::thread::PlanFile;
        let plan = |id: &str, current: bool| PlanFile {
            source_id: id.into(),
            name: format!("{id}.md"),
            bytes: 1,
            written_at: 0,
            current,
            finished: false,
        };
        let mut app = app();
        app.panel = Some(Panel::Plans {
            plans: vec![plan("now", true), plan("before", false)],
            selected: 0,
            asking: None,
        });
        let asking = |app: &App| match &app.panel {
            Some(Panel::Plans { asking, .. }) => *asking,
            _ => None,
        };
        press(&mut app, KeyCode::Char('d'));
        assert_eq!(asking(&app), Some(PlansAsk::Delete));
        assert!(matches!(press(&mut app, KeyCode::Char('d')), Action::None));
        assert_eq!(asking(&app), None);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Char('d'));
        let Action::RemovePlan(id) = press(&mut app, KeyCode::Char('y')) else {
            panic!("no plan deleted");
        };
        assert_eq!(id, "before");
        press(&mut app, KeyCode::Char('o'));
        assert!(matches!(
            press(&mut app, KeyCode::Char('y')),
            Action::RemoveOldPlans
        ));
    }
}

#[cfg(test)]
mod team_tests {
    use dusk_protocol::thread::{
        TaskStatus, Team, TeamEnd, TeamMember, TeamStatus, TeamUsed, ThreadEvent,
    };

    use crate::app::tabs::tests::app;

    fn team(status: TeamStatus, members: &[(&str, &str, TaskStatus)]) -> Team {
        Team {
            thread_id: "lead".into(),
            status,
            at_once: 2,
            used: TeamUsed::default(),
            members: members
                .iter()
                .map(|(thread, task, status)| TeamMember {
                    thread_id: (*thread).into(),
                    name: (*thread).into(),
                    role: None,
                    model: None,
                    task_id: (*task).into(),
                    summary: String::new(),
                    status: *status,
                })
                .collect(),
            started_at: None,
            ended_at: None,
            winding_since: None,
            branch: None,
            goal: String::new(),
        }
    }

    /// The terminal's agent cards follow a team as the other clients' chats do: a chat
    /// opened while it runs lists its members, an ended team stops those the core no
    /// longer names, and an answer older than an event changes nothing.
    #[test]
    fn a_team_s_members_are_the_terminal_s_agents() {
        let mut app = app();
        let running = team(
            TeamStatus::Running,
            &[
                ("m1", "t1", TaskStatus::Running),
                ("m2", "t2", TaskStatus::Done),
            ],
        );
        app.team_heard(running.clone(), true);
        assert_eq!(app.subagents.len(), 2);
        assert!(
            app.subagents
                .iter()
                .any(|card| card.thread_id == "m1" && card.state.working())
        );

        let ended = team(
            TeamStatus::Ended(TeamEnd::Stopped),
            &[("m2", "t2", TaskStatus::Done)],
        );
        app.apply(ThreadEvent::Team(ended));
        assert_eq!(app.subagents.len(), 2);
        assert!(app.subagents.iter().all(|card| !card.state.working()));
        // The answer to a request that left before the end does not bring it back.
        app.team_heard(running, true);
        assert!(app.team.as_ref().is_some_and(|team| team.ended().is_some()));
    }

    /// `/agents clear` takes the finished members off and the roster does not bring them
    /// back; the working one and one whose request waits stay.
    #[test]
    fn cleared_members_stay_away_but_not_the_asked_or_working() {
        use dusk_protocol::tools::{ApprovalRequest, Request};
        let mut app = app();
        let roster = team(
            TeamStatus::Running,
            &[
                ("m1", "t1", TaskStatus::Running),
                ("m2", "t2", TaskStatus::Done),
                ("m3", "t3", TaskStatus::Done),
            ],
        );
        app.team_heard(roster.clone(), false);
        app.apply(ThreadEvent::Subagent {
            thread_id: "m3".into(),
            event: Box::new(ThreadEvent::Approval(ApprovalRequest {
                id: 4,
                request: Request::Command {
                    command: "make".into(),
                },
                session: None,
                steps: Vec::new(),
                diff: None,
            })),
        });
        assert_eq!(app.clear_agents().len(), 1);
        app.team_heard(roster, false);
        let listed: Vec<&str> = app.subagents.iter().map(|c| c.thread_id.as_str()).collect();
        assert_eq!(listed, ["m1", "m3"]);
    }
}
