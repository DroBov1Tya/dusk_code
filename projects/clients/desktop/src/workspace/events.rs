//! What the core sends: events and status, folded into the view as they come.

use dusk_protocol::client::{Event, Status};
use gpui_kit::*;
use tokio::sync::{mpsc, watch};

use super::{Workspace, seen};

impl Workspace {
    pub fn pump_events(
        &mut self,
        mut events: mpsc::UnboundedReceiver<Event>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.recv().await {
                let alive = this.update(cx, |this, cx| {
                    this.on_event(event, cx);
                    cx.notify();
                });
                if alive.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    pub fn pump_status(&mut self, mut status: watch::Receiver<Status>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while status.changed().await.is_ok() {
                let next = status.borrow_and_update().clone();
                let alive = this.update(cx, |this, cx| {
                    // A sign-in that just ended brought a provider: show it.
                    let signed = this
                        .status
                        .plugin_kinds
                        .iter()
                        .map(|kind| &kind.sign_in)
                        .ne(next.plugin_kinds.iter().map(|kind| &kind.sign_in));
                    // The diffs under the steps were switched: the rows change height, and
                    // switched on they are read for the open chats.
                    let diffs =
                        (next.edit_diffs != this.status.edit_diffs).then_some(next.edit_diffs);
                    if let Some(id) = crate::ui::theme::follow(&next.theme, cx) {
                        this.wear_theme(id, cx);
                    }
                    // A plan asked back in Main mode hides again on the next switch to it.
                    if next.mode != this.status.mode {
                        this.plan.reopened = false;
                    }
                    this.status = next;
                    this.prune_plugin_parts(cx);
                    if diffs.is_some() {
                        this.measure_again = true;
                        this.agent_list.measure_again = true;
                    }
                    if diffs == Some(true) {
                        let open: Vec<String> = this.chats.keys().cloned().collect();
                        for thread in open {
                            this.load_file_changes(&thread, cx);
                        }
                    }
                    if signed {
                        this.load_settings(cx);
                    }
                    this.fetch_update(cx);
                    cx.notify();
                });
                if alive.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Thread { thread_id, event } => {
                if let dusk_protocol::thread::ThreadEvent::OutputRate { tokens_per_sec, .. } =
                    &*event
                {
                    self.rates.insert(thread_id.clone(), *tokens_per_sec);
                }
                if let dusk_protocol::thread::ThreadEvent::Unread(unread) = &*event {
                    seen::heard(self, &thread_id, *unread);
                }
                if let dusk_protocol::thread::ThreadEvent::Pulls(pulls) = &*event {
                    self.pulls_heard(&thread_id, pulls);
                }
                if matches!(
                    *event,
                    dusk_protocol::thread::ThreadEvent::Pulls(_)
                        | dusk_protocol::thread::ThreadEvent::Branch(_)
                ) && self.shown.as_deref() == Some(thread_id.as_str())
                {
                    self.load_chat_changes(cx);
                }
                if let dusk_protocol::thread::ThreadEvent::Branch(branch) = &*event {
                    if let Some(thread) = self.threads.iter_mut().find(|t| t.id == thread_id) {
                        thread.branch = branch.clone();
                    }
                    // A worktree came or went: the repository's list changed.
                    self.load_git(cx);
                }
                let titled = matches!(
                    *event,
                    dusk_protocol::thread::ThreadEvent::TitleChanged { .. }
                );
                self.held_heard(&thread_id, &event);
                self.suggestions
                    .entry(thread_id.clone())
                    .or_default()
                    .hear(&event);
                #[cfg(target_os = "macos")]
                self.dock_badge.hear(&event);
                self.notify_event(&thread_id, &event, cx);
                self.watch_plan(&thread_id, &event, cx);
                self.overview_heard(&thread_id, &event, cx);
                self.plan_heard(&thread_id, &event, cx);
                if matches!(*event, dusk_protocol::thread::ThreadEvent::Tokens { .. }) {
                    self.context_counted(&thread_id, cx);
                }
                if matches!(
                    *event,
                    dusk_protocol::thread::ThreadEvent::ToolFinished { .. }
                ) && self.shown.as_deref() == Some(thread_id.as_str())
                {
                    self.load_touched(cx);
                    // A step may have made a file or changed a branch.
                    self.load_chat_outputs(cx);
                    self.load_chat_changes(cx);
                }
                // A job starts inside a tool and ends as a message of its own; the Jobs
                // module is hidden while it has none, so nothing else would ask for them.
                if matches!(
                    *event,
                    dusk_protocol::thread::ThreadEvent::ToolFinished { .. }
                        | dusk_protocol::thread::ThreadEvent::FromJob(_)
                ) && self.shown.as_deref() == Some(thread_id.as_str())
                {
                    self.load_jobs(cx);
                    self.load_sources(cx);
                }
                let tool_done = matches!(
                    *event,
                    dusk_protocol::thread::ThreadEvent::ToolFinished { .. }
                );
                let mut finished = false;
                let mut changed_files = false;
                if let Some(chat) = self.chats.get_mut(&thread_id) {
                    let was_working = chat.working;
                    chat.apply(*event);
                    finished = was_working && !chat.working;
                    changed_files = chat.changes_stale;
                }
                crate::pages::chat::away::heard(self, &thread_id);
                // A step that may have changed a file ended: its diff goes under it.
                if changed_files {
                    self.load_file_changes(&thread_id, cx);
                }
                // A card of the Workshop shows what is installed now, read once it comes.
                if tool_done && self.shown.as_deref() == Some(thread_id.as_str()) {
                    self.ensure_suggested(cx);
                }
                if finished {
                    self.rates.remove(&thread_id);
                    self.send_next_pending(&thread_id, cx);
                    // A source that went with the turn now reads as sent.
                    if self.shown.as_deref() == Some(thread_id.as_str()) {
                        self.dawn(cx);
                        self.load_sources(cx);
                    }
                }
                if titled {
                    self.reload_threads(cx);
                }
            }
            Event::Terminal { id, data } => self.terminal_output(&id, &data, cx),
            Event::TerminalClosed { id, code } => self.terminal_closed(&id, code, cx),
            Event::TerminalOpened { id, .. } => self.terminal_opened(id, cx),
            Event::PluginView { plugin, part, root } => self.plugin_view(plugin, part, root, cx),
            Event::PluginFrame {
                plugin,
                part,
                widget,
                jpeg,
            } => self.plugin_frame(plugin, part, widget, jpeg, cx),
            Event::PluginNotice { plugin, text } => self.plugin_notice(&plugin, &text, cx),
            // The app shows the stop when the core's side of the connection ends.
            Event::CoreStopping { .. } => {}
            Event::ArchiveChanged { .. } => self.archive_changed(cx),
            // The Project Graph plugin shows a describe run; the window has no place for it.
            Event::GraphRun(_) => {}
            Event::GitChanged { project_id } => self.git_changed(&project_id, cx),
            Event::RepositoryStatus { project_id, status } => {
                self.repository_changed(&project_id, *status, cx)
            }
            Event::Ended { thread_id } => {
                if let Some(chat) = self.chats.get_mut(&thread_id) {
                    chat.working = false;
                    chat.live = Default::default();
                }
            }
        }
    }

    pub fn reload_threads(&mut self, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            |client| async move { client.threads().list().await },
            |this, result, cx| match result {
                Ok(threads) => this.list_threads(threads, cx),
                Err(error) => this.fail(error, cx),
            },
        );
    }

    /// Takes the chats as the core lists them now, newest first.
    pub fn list_threads(
        &mut self,
        mut threads: Vec<dusk_protocol::thread::Thread>,
        cx: &mut Context<Self>,
    ) {
        threads.retain(|thread| thread.parent_thread_id.is_none());
        threads.sort_by_key(|thread| std::cmp::Reverse(thread.active_at));
        // A chat the list did not have comes in with a short fade; the
        // first list of a start is simply there. One still coming in keeps
        // its place here, so a second reading does not cut it short.
        let now = std::time::Instant::now();
        self.born
            .retain(|(_, since)| since.elapsed() < crate::ui::motion::ARRIVE);
        if !self.threads.is_empty() {
            let known = |id: &str| self.threads.iter().any(|old| old.id == id);
            let born: Vec<_> = threads
                .iter()
                .filter(|thread| !known(&thread.id))
                .map(|thread| (thread.id.clone(), now))
                .collect();
            self.born.extend(born);
        }
        self.threads = threads;
        cx.notify();
    }
}
