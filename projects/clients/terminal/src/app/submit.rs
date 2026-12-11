//! Sending what is typed: commands, messages, the queue and recall.

use dusk_protocol::{
    client::{Command, parse},
    config::ModelTier,
};

use super::{
    Action, Activity, App, ChatAction, Connection, Panel, TabMove, Tone, schedule::ScheduleAction,
    shell,
};

impl App {
    /// Takes the typed text for sending; commands show as notices, messages as the user's.
    pub fn submit(&mut self, now: bool) -> Action {
        if self.input.is_empty() {
            return Action::None;
        }
        if let Some(command) = shell::command(&self.input.text) {
            // A lone `!` runs nothing; the box keeps it.
            if command.is_empty() {
                return Action::None;
            }
            let command = command.to_owned();
            let line = self.input.take();
            self.recall = None;
            self.recall_draft = None;
            self.sent.push(line);
            return self.run_shell(command);
        }
        let text = shell::unescape(self.input.take());
        self.recall = None;
        self.recall_draft = None;
        let trimmed = text.trim();
        match trimmed {
            "/connect" => {
                self.panel = Some(Panel::Connect(Connection::of(&self.status)));
                return Action::None;
            }
            "/resend" => {
                self.panel = Some(Panel::Unsent { selected: 0 });
                return Action::None;
            }
            "/help" | "/keys" => {
                self.open_help();
                return Action::None;
            }
            "/sidebar" => {
                self.toggle_rail();
                return Action::None;
            }
            "/agent" => {
                return match self.subagents.last() {
                    Some(card) => Action::OpenAgent(card.thread_id.clone()),
                    None => {
                        self.flash = Some("no subagent works in this chat".into());
                        Action::None
                    }
                };
            }
            "/background" => {
                return match self.transcript.running_command() {
                    Some(call_id) => Action::Background(call_id),
                    None => {
                        self.flash = Some("no command runs in the foreground".into());
                        Action::None
                    }
                };
            }
            "/plan" => return Action::OpenPlan,
            "/plans" => return Action::OpenPlans,
            "/overview" => return Action::Overview,
            "/team" | "/log" | "/pulls" => return self.open_work(trimmed),
            "/schedules" => return Action::Schedule(ScheduleAction::Open),
            "/files" => return Action::Files(super::FilesAction::Open),
            "/projects" => return Action::Project(super::ProjectAction::Open),
            "/archive" => {
                let open = super::panels::archive::ArchiveAction::Open;
                return Action::Chats(super::ChatAction::Archive(open));
            }
            "/link" => {
                return match &self.thread_id {
                    Some(id) => Action::Copy(dusk_protocol::thread::thread_link(id)),
                    None => {
                        self.flash = Some("No chat yet: send a message first".into());
                        Action::None
                    }
                };
            }
            "/diff" => return Action::Git(super::GitAction::Open),
            "/me" => return Action::OpenMe,
            "/pins" => return Action::Pin(super::PinAsk::List),
            "/pin" => return Action::Pin(super::PinAsk::Last),
            "/plugins store" | "/workshop" => {
                self.panel = Some(Panel::Workshop(Box::default()));
                return Action::LoadStore;
            }
            "/buttons" | "/button" => {
                self.list_plugin_buttons();
                return Action::None;
            }
            "/plugins" => {
                self.panel = Some(Panel::Plugins {
                    selected: 0,
                    entry: None,
                });
                return Action::None;
            }
            _ => {}
        }
        // A name after it, as a Workshop card in the chat says: the Workshop opens narrowed
        // to it, where Enter asks before anything is installed.
        if let Some(name) = trimmed
            .strip_prefix("/plugins store ")
            .or_else(|| trimmed.strip_prefix("/workshop "))
        {
            let filter = name.trim().to_owned();
            let view = super::Workshop {
                filter,
                ..super::Workshop::default()
            };
            self.panel = Some(Panel::Workshop(Box::new(view)));
            return Action::LoadStore;
        }
        if let Some(name) = trimmed.strip_prefix("/button ") {
            return self.press_plugin_button(name.trim());
        }
        if trimmed == "/tab" || trimmed.starts_with("/tab ") {
            return match TabMove::parse(&trimmed["/tab".len()..]) {
                Some(step) => self.tab_action(step),
                None => {
                    self.flash =
                        Some("Use /tab, /tab 2, /tab next, /tab prev or /tab close".into());
                    Action::None
                }
            };
        }
        if let Some(number) = trimmed.strip_prefix("/reply ") {
            let digit = number.trim().chars().next().unwrap_or(' ');
            return match self.reply_key(digit).filter(|_| number.trim().len() == 1) {
                Some(action) => action,
                None => {
                    self.flash = Some("Use /reply 1, with the number of an offered reply".into());
                    Action::None
                }
            };
        }
        if let Some(name) = trimmed.strip_prefix("/snippet ") {
            return Action::OpenSnippet(name.trim().trim_start_matches('@').to_owned());
        }
        if let Some(spec) = trimmed.strip_prefix("/schedule ") {
            return match super::schedule::parse(spec, chrono::Local::now()) {
                Ok((repeat, prompt)) => Action::Schedule(ScheduleAction::Add { repeat, prompt }),
                Err(error) => {
                    self.flash = Some(error);
                    Action::None
                }
            };
        }
        if let Some(number) = trimmed.strip_prefix("/unpin ") {
            return match number.trim().parse::<usize>() {
                Ok(number) if number > 0 => Action::Pin(super::PinAsk::Unpin(number)),
                _ => {
                    self.flash = Some("Use /unpin N, N as /pins numbers them".into());
                    Action::None
                }
            };
        }
        if trimmed == "/theme" || trimmed.starts_with("/theme ") {
            let name = trimmed["/theme".len()..].trim();
            if name.is_empty() {
                // The settings open at the theme row and its list.
                self.settings_query = Some("theme".to_owned());
                return Action::Command(dusk_protocol::client::Command::Settings);
            }
            let plain = |text: &str| text.to_lowercase().replace([' ', '-'], "");
            return match dusk_protocol::theme::THEMES
                .iter()
                .find(|theme| plain(theme.id) == plain(name) || plain(theme.name) == plain(name))
            {
                Some(theme) => Action::SetTheme(theme.id.to_owned()),
                None => {
                    self.flash = Some(format!("No theme {name}; /theme lists them"));
                    Action::None
                }
            };
        }
        if let Some(query) = trimmed.strip_prefix("/settings ") {
            // Opened at the first hit once the settings arrive.
            self.settings_query = Some(query.trim().to_owned());
            return Action::Command(dusk_protocol::client::Command::Settings);
        }
        if trimmed == "/config" || trimmed.starts_with("/config ") {
            return match trimmed["/config".len()..].split_once('=') {
                Some((key, value)) if !key.trim().is_empty() => Action::SetConfig {
                    key: key.trim().to_owned(),
                    value: value.trim().to_owned(),
                },
                _ => {
                    self.flash =
                        Some("Use /config key=value, such as limits.max_attempts=3".into());
                    Action::None
                }
            };
        }
        if let Some(name) = trimmed.strip_prefix("/disconnect ") {
            return Action::Disconnect(name.trim().to_owned());
        }
        if trimmed == "/tier" || trimmed.starts_with("/tier ") {
            return match parse_tier(&trimmed["/tier".len()..]) {
                Some(ask) => Action::Tier(ask),
                None => {
                    self.flash = Some(
                        "Use /tier, /tier strong|default|weak provider/model, or unset".into(),
                    );
                    Action::None
                }
            };
        }
        if trimmed == "/agents clear" {
            let gone = self.clear_agents();
            self.flash = Some(match gone.len() {
                0 => "No finished subagents to clear".into(),
                count => format!(
                    "Cleared {}",
                    dusk_protocol::thread::plural(count as u64, "finished subagent")
                ),
            });
            // Kept by the core, so they stay away after a restart.
            return match gone.is_empty() {
                true => Action::None,
                false => Action::ClearAgents(gone),
            };
        }
        if trimmed == "/access" || trimmed.starts_with("/access ") {
            let name = trimmed["/access".len()..].trim();
            return Action::Access((!name.is_empty()).then(|| name.to_lowercase()));
        }
        // Connection secrets belong only in the masked form, never in recall/history.
        if trimmed.split_whitespace().next() == Some("/connect") {
            self.panel = Some(Panel::Connect(Connection::of(&self.status)));
            self.flash = Some("Enter connection details in the form".into());
            return Action::None;
        }
        // The core says what a command is; ones that do not run in the thread come
        // back from it as something to show.
        let command = parse(&text);
        if let Some(Ok(command)) = &command
            && !command.runs_in_thread()
        {
            return Action::Command(command.clone());
        }
        // A message written instead of answering the question declines it.
        let text = match self.poll.take() {
            // The questions behind it go unasked: the message is what the user wants now.
            Some(_) if command.is_none() => self.questions.decline(&text).unwrap_or(text),
            poll => {
                self.poll = poll;
                text
            }
        };
        if let Some(Ok(Command::Fork { .. })) = &command {
            self.activity = Activity::Forking;
        }
        if command.is_none() {
            // What the user says makes the suggestion stale.
            self.suggestion.clear();
        }
        if command.is_some() {
            self.scroll = 0;
            self.transcript.notice(text.trim().to_owned(), Tone::Info);
        } else if self.is_busy() && !now && !self.compacting_before_turn() {
            self.queued.push(text);
            return Action::None;
        } else {
            self.show_sent(&text);
        }
        if now {
            Action::SendNow(text)
        } else {
            Action::Send(text)
        }
    }

    /// Runs a `!` line in the chat's folder as an answer's shell block runs: no queue and
    /// no approval, as the user typed it. Without a chat, one opens first.
    /// The buttons plugins add, which a window draws in its places: here a list, each
    /// with the name `/button` presses it by.
    fn list_plugin_buttons(&mut self) {
        let mut lines = Vec::new();
        for button in self.status.plugin_buttons.iter() {
            if button.shown_in(dusk_protocol::plugin::Client::Tui) {
                let (plugin, id, tip) = (&button.plugin, &button.id, button.tip());
                lines.push(format!("/button {plugin}/{id}  {tip}"));
            }
        }
        let text = match lines.is_empty() {
            true => "No plugin that is on adds a button".to_owned(),
            false => lines.join("\n"),
        };
        self.transcript.notice(text, Tone::Info);
    }

    fn press_plugin_button(&mut self, name: &str) -> Action {
        let listed = |(plugin, id): &(&str, &str)| {
            let buttons = self.status.plugin_buttons.iter();
            buttons
                .into_iter()
                .any(|b| b.plugin == *plugin && b.id == *id)
        };
        match name.split_once('/').filter(listed) {
            Some((plugin, button)) => Action::PressButton {
                plugin: plugin.to_owned(),
                button: button.to_owned(),
            },
            None => {
                self.flash = Some(format!("No button {name}; /buttons lists them"));
                Action::None
            }
        }
    }

    fn run_shell(&mut self, command: String) -> Action {
        self.scroll = 0;
        let run = self.transcript.start_run(command.clone());
        Action::Chats(ChatAction::Run { run, command })
    }

    /// Steps through what was sent before, newest first.
    pub fn recall(&mut self, older: bool) {
        let next = match (self.recall, older) {
            (None, true) => self.sent.len().checked_sub(1),
            (None, false) => None,
            (Some(at), true) => Some(at.saturating_sub(1)),
            (Some(at), false) => (at + 1 < self.sent.len()).then_some(at + 1),
        };
        if self.recall.is_none() && next.is_some() {
            self.recall_draft = Some(std::mem::take(&mut self.input));
        }
        self.recall = next;
        match next {
            Some(at) => self.input.set(self.sent[at].clone()),
            None => {
                if let Some(draft) = self.recall_draft.take() {
                    self.input = draft;
                }
            }
        }
    }

    /// The context is compacted before a turn: the core takes in what is sent now as
    /// soon as the summary is written, so it goes at once and shows as sent.
    fn compacting_before_turn(&self) -> bool {
        self.activity == Activity::Compacting && !self.turn_running
    }

    pub fn after_compaction(&mut self) {
        self.activity = if self.turn_running {
            Activity::Thinking
        } else {
            Activity::Idle
        };
    }
}

/// `/tier`'s arguments: none shows the tiers; a tier and `provider/model` sets it, a
/// tier and `unset` puts it back on the chat's model. `None` is a misspelling.
fn parse_tier(arguments: &str) -> Option<Option<(ModelTier, Option<String>)>> {
    let mut words = arguments.split_whitespace();
    let Some(tier) = words.next() else {
        return Some(None);
    };
    let tier = ModelTier::parse(&tier.to_lowercase())?;
    let model = match (words.next()?, words.next()) {
        ("unset", None) => None,
        (model, None) => Some(model.to_owned()),
        _ => return None,
    };
    Some(Some((tier, model)))
}

#[cfg(test)]
mod tests {
    use crate::app::{Action, Activity, ChatAction, Panel, test_app};
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    use dusk_protocol::config::ModelTier;

    /// A `!` line runs as the user's command, never as a message: not queued while the
    /// agent works, kept for Up, and stopped by Esc and by Ctrl+C over the empty box.
    #[test]
    fn a_shell_line_runs_past_the_agent_and_the_queue() {
        let mut app = test_app();
        app.activity = Activity::Thinking;
        app.input.set("! cargo test ".into());
        let Action::Chats(ChatAction::Run { run, command }) = app.submit(false) else {
            panic!("a run");
        };
        assert_eq!(command, "cargo test");
        assert!(app.queued.is_empty());
        assert!(app.input.text.is_empty());
        assert_eq!(app.sent.last().map(String::as_str), Some("! cargo test "));
        assert_eq!(app.transcript.running("cargo test"), Some(run));

        let key = |code, modifiers| Event::Key(KeyEvent::new(code, modifiers));
        assert!(matches!(
            app.handle(key(KeyCode::Esc, KeyModifiers::NONE)),
            Action::Chats(ChatAction::StopRun(stopped)) if stopped == run
        ));
        assert!(matches!(
            app.handle(key(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            Action::Chats(ChatAction::StopRun(stopped)) if stopped == run
        ));
        app.transcript
            .finish_run(run, Err("stopped by the user".into()));
        assert!(matches!(
            app.handle(key(KeyCode::Esc, KeyModifiers::NONE)),
            Action::Cancel
        ));
    }

    /// A lone `!` does nothing; `\!` and a text of more lines are messages.
    #[test]
    fn a_lone_mark_waits_and_the_escape_or_more_lines_send_a_message() {
        let mut app = test_app();
        app.input.set("!".into());
        assert!(matches!(app.submit(false), Action::None));
        assert_eq!(app.input.text, "!");

        app.input.set("\\!important: read this".into());
        assert!(matches!(app.submit(false), Action::Send(text) if text == "!important: read this"));

        app.input.set("!ls\nrm -rf target".into());
        assert!(matches!(app.submit(false), Action::Send(text) if text == "!ls\nrm -rf target"));
        assert_eq!(app.transcript.running("ls"), None);
    }

    #[test]
    fn tier_sets_shows_or_unsets_a_subagent_model() {
        let mut app = test_app();
        app.input.set("/tier".into());
        assert!(matches!(app.submit(false), Action::Tier(None)));
        app.input.set("/tier Strong big/deep".into());
        assert!(matches!(
            app.submit(false),
            Action::Tier(Some((ModelTier::Strong, Some(model)))) if model == "big/deep"
        ));
        app.input.set("/tier weak unset".into());
        assert!(matches!(
            app.submit(false),
            Action::Tier(Some((ModelTier::Weak, None)))
        ));
        for wrong in ["/tier fast big/x", "/tier weak", "/tier weak a/b c"] {
            app.input.set(wrong.into());
            assert!(matches!(app.submit(false), Action::None), "{wrong}");
        }
    }

    /// What a Workshop card in the chat tells the user to type opens the Workshop
    /// narrowed to the name; installing still waits for Enter and its box.
    #[test]
    fn a_plugin_button_is_listed_and_pressed_by_its_name() {
        let mut app = test_app();
        let button = dusk_protocol::plugin::Button {
            plugin: "ship".into(),
            id: "deploy".into(),
            title: "Deploy".into(),
            tooltip: Some("Deploy this project".into()),
            icon: None,
            place: dusk_protocol::plugin::ButtonPlace::Composer,
            clients: Vec::new(),
        };
        app.status.plugin_buttons = std::sync::Arc::new(vec![button]);
        app.input.set("/button ship/deploy".into());
        assert!(matches!(
            app.submit(false),
            Action::PressButton { plugin, button } if plugin == "ship" && button == "deploy"
        ));
        app.input.set("/button ship/none".into());
        assert!(matches!(app.submit(false), Action::None));
        assert!(app.flash.take().unwrap().contains("No button ship/none"));
    }

    #[test]
    fn plugins_store_with_a_name_opens_the_workshop_narrowed_to_it() {
        let mut app = test_app();
        app.input.set("/plugins store  motion-kit ".into());
        assert!(matches!(app.submit(false), Action::LoadStore));
        let Some(Panel::Workshop(view)) = &app.panel else {
            panic!("the Workshop is open");
        };
        assert_eq!(view.filter, "motion-kit");
        assert!(view.confirm.is_none());

        app.input.set("/plugins store".into());
        assert!(matches!(app.submit(false), Action::LoadStore));
        assert!(matches!(&app.panel, Some(Panel::Workshop(view)) if view.filter.is_empty()));

        app.input.set("/workshop github".into());
        assert!(matches!(app.submit(false), Action::LoadStore));
        assert!(matches!(&app.panel, Some(Panel::Workshop(view)) if view.filter == "github"));
        app.input.set("/workshop".into());
        assert!(matches!(app.submit(false), Action::LoadStore));
        assert!(matches!(&app.panel, Some(Panel::Workshop(view)) if view.filter.is_empty()));
    }
}
