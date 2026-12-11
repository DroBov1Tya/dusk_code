//! Keys. Typing goes to the message; Tab walks the foldable entries; panels take every
//! key while open. The keys of the message box are in `input`, of the panels in `panels`,
//! and of each area's own panels in `chats`, `folders`, `providers`, `work` and `workshop`.

mod chats;
mod folders;
mod input;
mod panels;
mod providers;
mod work;
mod workshop;

use super::{Action, App, Focus, Panel, TabMove, mouse::inside, panels::Connection};
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use dusk_protocol::client::Command;
use std::time::Duration;

/// What /effort offers, as the core names them.
pub const EFFORTS: [&str; 8] = [
    "default", "off", "low", "medium", "high", "xhigh", "max", "ultra",
];

/// How long a first Ctrl+C waits for the second.
const QUIT_WINDOW: Duration = Duration::from_secs(5);

impl App {
    pub fn handle(&mut self, event: Event) -> Action {
        if let Event::Mouse(mouse) = event
            && let Some(action) = self.tab_mouse(mouse)
        {
            return action;
        }
        match event {
            Event::FocusGained => {
                self.focused = Some(true);
                Action::None
            }
            Event::FocusLost => {
                self.focused = Some(false);
                Action::None
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => self.key(key),
            Event::Paste(text) if matches!(self.panel, Some(Panel::Connect(_))) => {
                if let Some(Panel::Connect(form)) = &mut self.panel {
                    let single_line: String = text.chars().filter(|c| !c.is_control()).collect();
                    if let Some(field) = form.field() {
                        field.insert(&single_line);
                    }
                    form.error = None;
                }
                Action::None
            }
            Event::Paste(text)
                if matches!(self.panel, Some(Panel::Plugins { entry: Some(_), .. })) =>
            {
                if let Some(Panel::Plugins {
                    entry: Some(entry), ..
                }) = &mut self.panel
                {
                    let single_line: String = text.chars().filter(|c| !c.is_control()).collect();
                    entry.input.insert(&single_line);
                    entry.error = None;
                }
                Action::None
            }
            Event::Paste(text) if matches!(self.panel, Some(Panel::Paste(_))) => {
                self.editor_paste(&text.replace("\r\n", "\n").replace('\r', "\n"));
                Action::None
            }
            Event::Mouse(mouse) if matches!(self.panel, Some(Panel::Threads(_))) => {
                self.threads_mouse(mouse)
            }
            Event::Mouse(mouse) if matches!(self.panel, Some(Panel::Sheet(_))) => {
                self.sheet_mouse(mouse)
            }
            Event::Mouse(mouse) if self.panel.as_ref().is_some_and(folders::owns) => {
                self.folders_mouse(mouse)
            }
            Event::Paste(text) if self.panel.as_ref().is_some_and(folders::owns) => {
                self.folders_paste(&text);
                Action::None
            }
            Event::Mouse(mouse) if matches!(self.panel, Some(Panel::Agent(_))) => {
                self.agent_window_mouse(mouse)
            }
            Event::Mouse(mouse) if matches!(self.panel, Some(Panel::Work(_))) => {
                self.work_mouse(mouse)
            }
            Event::Mouse(mouse) if matches!(self.panel, Some(Panel::Workshop(_))) => {
                self.workshop_mouse(mouse)
            }
            Event::Mouse(mouse) if matches!(self.panel, Some(Panel::Settings(_))) => {
                self.settings_mouse(mouse)
            }
            Event::Paste(text) if matches!(self.panel, Some(Panel::Settings(_))) => {
                self.settings_paste(&text.replace("\r\n", "\n").replace('\r', "\n"));
                Action::None
            }
            Event::Mouse(mouse) if matches!(self.panel, Some(Panel::Paste(_))) => {
                self.editor_mouse(mouse)
            }
            Event::Mouse(mouse) if matches!(self.panel, Some(Panel::Update { .. })) => {
                let pressed = mouse.kind == MouseEventKind::Down(MouseButton::Left);
                match &self.panel {
                    Some(Panel::Update {
                        info: Some(info),
                        progress: None,
                        button: Some((row, left, right)),
                        ..
                    }) if pressed
                        && mouse.row == *row
                        && (*left..*right).contains(&mouse.column) =>
                    {
                        Action::InstallUpdate(info.latest.clone())
                    }
                    _ => Action::None,
                }
            }
            Event::Mouse(mouse) if matches!(self.panel, Some(Panel::Connect(_))) => {
                if mouse.kind == MouseEventKind::Down(MouseButton::Left)
                    && let Some(Panel::Connect(form)) = &mut self.panel
                    && let Some(index) = form.field_areas.iter().position(|area| {
                        area.is_some_and(|area| inside(area, mouse.column, mouse.row))
                    })
                {
                    match (&form.preset, form.preset_at(index)) {
                        // It has no form: the click chooses it, Enter signs in.
                        (None, Some(preset)) if preset.signs_in() => form.choice = index,
                        (None, Some(preset)) => form.pick(preset),
                        (None, None) => {}
                        (Some(_), _) => form.selected = index.min(Connection::FIELDS - 1),
                    }
                }
                Action::None
            }
            Event::Paste(text) if self.panel.is_none() => {
                self.focus = Focus::Input;
                self.input
                    .paste(&text.replace("\r\n", "\n").replace('\r', "\n"));
                Action::None
            }
            Event::Paste(text) if matches!(self.panel, Some(Panel::Models(_))) => {
                self.models_paste(&text)
            }
            Event::Mouse(mouse) if matches!(self.panel, Some(Panel::Models(_))) => {
                self.models_mouse(mouse)
            }
            Event::Mouse(mouse) if self.panel.is_none() => self.mouse(mouse),
            _ => Action::None,
        }
    }

    pub(super) fn key(&mut self, key: KeyEvent) -> Action {
        self.flash = None;
        let key = escape_alias(key);
        // The list of a panel's keys goes with the next key, which does nothing else.
        if std::mem::take(&mut self.keys_open) {
            return Action::None;
        }
        // A working chat's tab closes on `y`; any other key answers no and does nothing
        // else.
        if let Some(place) = self.closing.take() {
            return match key.code {
                KeyCode::Char('y') => Action::Tab(TabMove::CloseAt(place)),
                _ => Action::None,
            };
        }
        // An Esc over a running team stops it only on `y`, in the chat that was asked;
        // any other key answers no and does nothing else.
        if let Some(chat) = self.stopping_team.take() {
            return match key.code {
                KeyCode::Char('y') if self.thread_id.as_deref() == Some(chat.as_str()) => {
                    self.unqueue_into_box();
                    // The team is stopped as such: stopping the chat's turn alone leaves
                    // a queue that lands, or members between their rounds, at work.
                    Action::StopTeam {
                        turn: self.is_busy(),
                    }
                }
                _ => Action::None,
            };
        }
        if self.panel.is_none() && key.code == KeyCode::Esc && self.selection.take().is_some() {
            return Action::None;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let typing = self.panel.is_none() && self.focus == Focus::Input;
        if typing && key.code == KeyCode::Esc && self.input.anchor.take().is_some() {
            return Action::None;
        }
        // With text selected in the box, Ctrl+C copies it instead of clearing the box.
        if typing
            && ctrl
            && key.code == KeyCode::Char('c')
            && let Some(text) = self.input.selected()
        {
            return Action::Copy(text);
        }
        if ctrl && key.code == KeyCode::Char('c') {
            let selected = match &self.panel {
                Some(Panel::Agent(window)) => window.selected_text(),
                None => self.selection.and_then(|selection| {
                    (selection.anchor != selection.cursor)
                        .then(|| self.selected_text(selection))
                        .filter(|text| !text.trim().is_empty())
                }),
                _ => None,
            };
            if let Some(text) = selected {
                self.quit_armed = None;
                return Action::Copy(text);
            }
            return self.interrupt_key();
        }
        // Ctrl+Q quits at once while nothing works; with a chat at work it asks first,
        // as Ctrl+C does.
        if ctrl && key.code == KeyCode::Char('q') {
            let armed = self
                .quit_armed
                .take()
                .is_some_and(|armed| armed.elapsed() <= QUIT_WINDOW);
            if armed || !(self.working() || self.tabs_working()) {
                return Action::Quit;
            }
            self.arm_quit("Ctrl+Q");
            return Action::None;
        }
        self.quit_armed = None;
        // A reply row takes Alt+1 to Alt+4 before tabs do, while it is shown.
        if self.panel.is_none()
            && alt
            && let KeyCode::Char(digit @ '1'..='4') = key.code
            && let Some(action) = self.reply_key(digit)
        {
            return action;
        }
        // Tabs switch over a panel too: the panel stays with its tab.
        if let Some(step) = tab_key(key, self.panel.is_none()) {
            return self.tab_action(step);
        }
        if self.panel.is_some() {
            // A keys line cut to a small screen ends in `F1 more`: all of them, listed.
            let more = key.code == KeyCode::F(1) || (alt && key.code == KeyCode::Char('h'));
            if more {
                self.keys_open = true;
                return Action::None;
            }
            return self.panel_key(key);
        }
        match key.code {
            KeyCode::Char('l') if ctrl => return Action::Command(Command::Resume { cwd: None }),
            KeyCode::Char('n') if ctrl => return Action::Command(Command::New),
            KeyCode::Char('o') if ctrl => return Action::Command(Command::Settings),
            KeyCode::Char('r') if ctrl => {
                self.transcript.toggle_reasoning();
                return Action::None;
            }
            KeyCode::Char('b') if ctrl => {
                match self.transcript.running_command() {
                    Some(call_id) => return Action::Background(call_id),
                    None => self.flash = Some("no command runs in the foreground".into()),
                }
                return Action::None;
            }
            KeyCode::F(3) => {
                if let Some(card) = self.subagents.last() {
                    return Action::OpenAgent(card.thread_id.clone());
                }
                return Action::None;
            }
            KeyCode::F(1) => {
                self.open_help();
                return Action::None;
            }
            KeyCode::F(2) => {
                self.toggle_rail();
                return Action::None;
            }
            KeyCode::F(4) => {
                self.panel = Some(Panel::Workshop(Box::default()));
                return Action::LoadStore;
            }
            KeyCode::PageUp if key.modifiers.contains(KeyModifiers::SHIFT) => {
                let page = self
                    .agent_area
                    .map_or(1, |area| area.height.saturating_sub(2) as usize)
                    .max(1);
                self.agent_scroll = self.agent_scroll.saturating_sub(page);
                return Action::None;
            }
            KeyCode::PageDown if key.modifiers.contains(KeyModifiers::SHIFT) => {
                let page = self
                    .agent_area
                    .map_or(1, |area| area.height.saturating_sub(2) as usize)
                    .max(1);
                self.agent_scroll = self
                    .agent_scroll
                    .saturating_add(page)
                    .min(self.agent_max_scroll);
                return Action::None;
            }
            KeyCode::PageUp if key.modifiers.contains(KeyModifiers::ALT) => {
                let page = self
                    .mcp_area
                    .map_or(1, |area| area.height.saturating_sub(2) as usize)
                    .max(1);
                self.mcp_scroll = self.mcp_scroll.saturating_sub(page);
                return Action::None;
            }
            KeyCode::PageDown if key.modifiers.contains(KeyModifiers::ALT) => {
                let page = self
                    .mcp_area
                    .map_or(1, |area| area.height.saturating_sub(2) as usize)
                    .max(1);
                self.mcp_scroll = self
                    .mcp_scroll
                    .saturating_add(page)
                    .min(self.mcp_max_scroll);
                return Action::None;
            }
            KeyCode::PageUp => {
                if self.scroll_by(self.viewport.saturating_sub(2).max(1), true) {
                    self.focus = Focus::Input;
                }
                return Action::None;
            }
            KeyCode::PageDown => {
                if self.scroll_by(self.viewport.saturating_sub(2).max(1), false) {
                    self.focus = Focus::Input;
                }
                return Action::None;
            }
            _ => {}
        }
        if !self.approvals.is_empty() {
            return self.approval_key(key);
        }
        if self.poll.as_ref().is_some_and(|poll| poll.active) {
            return self.poll_key(key);
        }
        if let Some(action) = self.delivery_key(key) {
            return action;
        }
        match self.focus {
            Focus::Input => self.input_key(key),
            Focus::Browse(selected) => self.browse_key(key, selected),
        }
    }

    /// F1 and `/help`: every key and command.
    pub fn open_help(&mut self) {
        self.help_row = 0;
        self.panel = Some(Panel::Help);
    }

    /// F2 and `/sidebar`: the rail beside the thread, or over it where it has no columns.
    pub fn toggle_rail(&mut self) {
        if self.compact_layout {
            self.sidebar_overlay_open = !self.sidebar_overlay_open;
        } else {
            self.sidebar_visible = !self.sidebar_visible;
        }
    }

    pub fn scroll_by(&mut self, lines: usize, up: bool) -> bool {
        let before = self.scroll;
        self.scroll = if up {
            self.scroll.saturating_add(lines).min(self.max_scroll)
        } else {
            self.scroll.saturating_sub(lines)
        };
        self.scroll != before
    }
}

/// Ctrl+G and Ctrl+[ stand for Esc: an editor that embeds the terminal often keeps Esc
/// for itself, to leave its terminal mode or to give the focus back to the code.
fn escape_alias(key: KeyEvent) -> KeyEvent {
    let ctrl = key.modifiers == KeyModifiers::CONTROL;
    match key.code {
        KeyCode::Char('g' | '[') if ctrl => KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        _ => key,
    }
}

/// The tab keys. Ctrl ones work everywhere; the Alt letters and arrows only over the
/// thread, as panels and the box use them.
fn tab_key(key: KeyEvent, bare: bool) -> Option<TabMove> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    match key.code {
        KeyCode::Char('t') if ctrl => Some(TabMove::New),
        KeyCode::Char('w') if ctrl => Some(TabMove::Close),
        KeyCode::PageUp if ctrl => Some(TabMove::Previous),
        KeyCode::PageDown if ctrl => Some(TabMove::Next),
        KeyCode::Char(digit @ '1'..='9') if alt => Some(TabMove::Go(digit as usize - '1' as usize)),
        KeyCode::Char('t') if alt && bare => Some(TabMove::New),
        KeyCode::Char('w') if alt && bare => Some(TabMove::Close),
        KeyCode::Right if alt && bare => Some(TabMove::Next),
        KeyCode::Left if alt && bare => Some(TabMove::Previous),
        _ => None,
    }
}
