//! A project's chats, and opening one: a chat opened in this window stays open, so its
//! work goes on while another one is shown.

use crate::ui::Reported;
use std::{borrow::Cow, collections::HashMap, path::PathBuf};

use dusk_protocol::{project::Project, thread::Thread};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use crate::ui::{looping::Loop, motion};
use crate::{
    pages::chat::transcript::Transcript,
    ui::{Type, widgets},
    workspace::{Center, Workspace},
};

/// The box the working ring and the resting dot stand in.
const MARK: f32 = 12.;

/// A project's chats, indented under it.
pub fn render(ws: &Workspace, threads: &[&Thread], cx: &mut Context<Workspace>) -> Div {
    let mut list = div().flex().flex_col().gap_0p5().pl_5().pt_1();
    if threads.is_empty() {
        return list.child(widgets::muted("No chats yet.", cx));
    }
    for thread in threads {
        list = list.child(chat_row(ws, thread, None, cx));
    }
    list
}

/// The listed chats sorted out in one pass: those under the folder of each saved project,
/// and the loose ones, started outside a project or in a folder that is not one any more.
pub struct Grouped<'a> {
    by_dir: HashMap<Cow<'a, str>, Vec<&'a Thread>>,
    pub loose: Vec<&'a Thread>,
}

impl<'a> Grouped<'a> {
    pub fn new(ws: &'a Workspace, cx: &App) -> Self {
        let mut by_dir: HashMap<Cow<'a, str>, Vec<&'a Thread>> = ws
            .projects
            .iter()
            .map(|project| (project.dir.to_string_lossy(), Vec::new()))
            .collect();
        let mut loose = Vec::new();
        for thread in super::listed(ws, cx) {
            match thread
                .project
                .as_deref()
                .and_then(|dir| by_dir.get_mut(dir))
            {
                Some(group) => group.push(thread),
                None => loose.push(thread),
            }
        }
        Self { by_dir, loose }
    }

    /// The chats in `project`'s folder, in the listed order.
    pub fn of(&self, project: &Project) -> &[&'a Thread] {
        self.by_dir
            .get(project.dir.to_string_lossy().as_ref())
            .map_or(&[], Vec::as_slice)
    }
}

fn project_of<'a>(ws: &'a Workspace, thread: &Thread) -> Option<&'a Project> {
    let dir = thread.project.as_deref()?;
    ws.projects
        .iter()
        .find(|project| project.dir.to_string_lossy() == dir)
}

/// Where a chat belongs, for a list that is not grouped: where it was started when that
/// is not this window, or else the name of its project.
pub fn place(ws: &Workspace, thread: &Thread) -> Option<String> {
    if thread.source != "gui" {
        return Some(thread.source.clone());
    }
    project_of(ws, thread).map(|project| project.name.clone())
}

/// What the search box keeps: its words trimmed and lowercased.
pub struct Search(String);

impl Search {
    pub fn keeps(&self, thread: &Thread) -> bool {
        self.0.is_empty()
            || thread
                .title
                .as_deref()
                .is_some_and(|title| title.to_lowercase().contains(&self.0))
    }
}

/// One chat in a list; `place` is said at the row's end, in a list that is not grouped.
pub fn chat_row(
    ws: &Workspace,
    thread: &Thread,
    place: Option<String>,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let theme = cx.theme();
    let (muted, accent) = (theme.muted_foreground, theme.primary);
    let id = thread.id.clone();
    let shown = ws.shown.as_deref() == Some(thread.id.as_str());
    let working = ws
        .chats
        .get(&thread.id)
        .is_some_and(|chat| chat.working || chat.agents_working);
    let title = ws
        .chats
        .get(&thread.id)
        .and_then(|chat| chat.title.clone())
        .or_else(|| thread.title.clone())
        .map_or_else(
            || "New chat".to_owned(),
            |title| crate::pages::chat::keys::mask(&title, cx).into_owned(),
        );
    let prefix = "chat";
    let fading = ws.fading.contains(&thread.id);
    // A chat whose agent works turns a small ring in the identity; the others rest on a
    // dot, lit in the accent, without motion, while something in it is unread. All stand in a box of one
    // size, so the titles keep one left edge.
    let mark = div()
        .size(px(MARK))
        .flex_none()
        .flex()
        .items_center()
        .justify_center();
    let dot = if working {
        mark.child(
            Icon::new(IconName::LoaderCircle)
                .size(px(MARK))
                .text_color(crate::ui::theme::identity(cx))
                .looping(std::time::Duration::from_millis(900), |icon, delta| {
                    icon.rotate(percentage(delta))
                }),
        )
    } else if thread.unread {
        mark.child(div().size_1p5().rounded_full().bg(accent))
    } else {
        mark.child(div().size_1p5().rounded_full().bg(muted.opacity(0.4)))
    };
    let group = SharedString::from(format!("{prefix}-row-{id}"));
    let row = widgets::row(SharedString::from(format!("{prefix}-{id}")), shown, cx)
        .group(group.clone())
        // Off the main chat's edge as far as a project's row, so a lit row and a long
        // title do not run into the page beside the sidebar.
        .mr_2()
        .child(dot)
        .when(thread.temporary, |row| {
            row.child(
                Icon::default()
                    .path(crate::ui::icons::TEMPORARY)
                    .size_3()
                    .text_color(muted),
            )
        })
        .child(
            widgets::chat_title(SharedString::from(format!("{prefix}-title-{id}")), title)
                .flex_1()
                .when(thread.unread, |title| title.font_weight(FontWeight::MEDIUM)),
        )
        .children(super::pulls::badge(thread, prefix, cx))
        // A temporary chat is never archived: it goes when the core stops.
        .when(!thread.temporary, |row| {
            row.child(archive_button(&group, &id, cx))
        })
        .when_some(place, |row, place| {
            row.child(
                div()
                    .flex_none()
                    .max_w(px(96.))
                    .truncate()
                    .meta()
                    .text_color(muted.opacity(0.8))
                    .child(place),
            )
        })
        .on_press("sidebar.open_chat", {
            let id = id.clone();
            cx.listener(move |ws, _, _, cx| ws.open_chat(&id, cx))
        })
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |ws, event: &MouseDownEvent, _, cx| {
                crate::ui::reported::report("sidebar.chat_menu", cx);
                ws.chat_menu = Some((id.clone(), event.position));
                cx.notify();
            }),
        );
    if !fading {
        return match ws.born.iter().find(|(born, _)| *born == thread.id) {
            Some((_, since)) => {
                let born = SharedString::from(format!("{prefix}-born-{}", thread.id));
                motion::arrive(born, row, *since).into_any_element()
            }
            None => row.into_any_element(),
        };
    }
    // It leaves where it stands, fading from the first frame: the delete is answered.
    row.with_animation(
        SharedString::from(format!("{prefix}-fade-{}", thread.id)),
        motion::once(crate::modal::FADE, motion::ease_away),
        |row, delta| row.opacity(1. - delta),
    )
    .into_any_element()
}

/// Archive, at the row's end while the pointer is over it.
fn archive_button(group: &SharedString, id: &str, cx: &mut Context<Workspace>) -> Div {
    let id = id.to_owned();
    div()
        .flex_none()
        .opacity(0.)
        .group_hover(group.clone(), |button| button.opacity(1.))
        .child(
            Button::new(SharedString::from(format!("archive-{id}")))
                .ghost()
                .xsmall()
                .icon(Icon::default().path(crate::ui::icons::ARCHIVE))
                .tooltip("Archive")
                .on_press(
                    "sidebar.archive_chat",
                    cx.listener(move |ws, _, _, cx| {
                        cx.stop_propagation();
                        ws.archive_chat(&id, cx);
                    }),
                ),
        )
}

impl Workspace {
    /// The search box's words, read once for a whole list.
    pub fn search_words(&self, cx: &App) -> Search {
        Search(self.search.read(cx).value().trim().to_lowercase())
    }

    /// A new chat in a project's folder, or in the workspace root without one. Only its
    /// window opens: the thread is made when the first message is sent.
    pub fn new_chat(
        &mut self,
        project_id: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_project(project_id, cx);
        self.drafts.new_chat();
        self.shown = None;
        self.team_page.picked = None;
        self.temporary_next = false;
        self.access_next = None;
        self.center = Center::Chat;
        self.context = None;
        self.jobs.clear();
        self.job_open = None;
        self.sources.clear();
        self.plan.text = None;
        self.plan.editing = false;
        self.touched.clear();
        self.refresh_inspector(cx);
        self.composer
            .update(cx, |composer, cx| composer.focus(window, cx));
        cx.notify();
    }

    /// The project a new chat that names none goes to: none while the chats are listed by
    /// last activity, else the one selected.
    pub fn project_for_new_chat(&self, cx: &App) -> Option<String> {
        match crate::ui::theme::prefs(cx).chats_by {
            super::Order::Recent => None,
            super::Order::Project => self.selected_project().map(|project| project.id.clone()),
        }
    }

    /// A new chat that is never written to disk; like any new chat it is made when the
    /// first message is sent. While the chats are listed by last activity it belongs to
    /// no project.
    pub fn new_temporary_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let project = self.project_for_new_chat(cx);
        self.new_chat(project.as_deref(), window, cx);
        self.temporary_next = true;
        cx.notify();
    }

    /// The temporary chat's button: a second press on a temporary chat not started yet
    /// makes it a chat that is kept; anywhere else it opens a new temporary one. A chat
    /// already begun stays what it is: the core holds a temporary chat in memory, apart
    /// from the kept ones.
    pub fn toggle_temporary_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.center == Center::Chat && self.shown.is_none() && self.temporary_next {
            self.temporary_next = false;
            self.composer
                .update(cx, |composer, cx| composer.focus(window, cx));
            cx.notify();
        } else {
            self.new_temporary_chat(window, cx);
        }
    }

    /// Whether the shown chat, or the one about to start, is a temporary one.
    pub fn temporary_shown(&self) -> bool {
        match &self.shown {
            Some(shown) => self
                .threads
                .iter()
                .any(|thread| thread.id == *shown && thread.temporary),
            None => self.temporary_next,
        }
    }

    pub fn open_chat(&mut self, thread_id: &str, cx: &mut Context<Self>) {
        let Some(thread) = self
            .threads
            .iter()
            .find(|thread| thread.id == thread_id)
            .cloned()
        else {
            // Not listed: an archived chat is shown to read, anything else is gone.
            if self.archive.hides(thread_id) {
                self.open_archived(thread_id, cx);
            }
            return;
        };
        let project = thread.project.as_deref().and_then(|dir| {
            self.projects
                .iter()
                .find(|p| p.dir.to_string_lossy() == dir)
                .map(|p| p.id.clone())
        });
        self.select_project(project.as_deref(), cx);
        if self.chats.contains_key(thread_id) {
            self.show(thread_id.to_owned(), cx);
            return;
        }
        // A chat from before folders were recorded opens in the workspace root.
        let cwd = thread
            .project
            .clone()
            .map_or_else(|| self.home.clone(), PathBuf::from);
        let id = thread_id.to_owned();
        let asked = id.clone();
        self.core.call(
            cx,
            move |client| async move { client.threads().messages(&asked).await },
            move |ws, result, cx| match result {
                Ok(history) => {
                    // The chat is in place before the thread is resumed, so every
                    // event from then on lands in it: the answer that opens the
                    // thread and the turn another client already runs.
                    ws.chats
                        .insert(id.clone(), Transcript::from_history(&history));
                    let open = id.clone();
                    ws.core.call(
                        cx,
                        move |client| async move {
                            let threads = client.threads();
                            let thread_id = threads.resume(&open, cwd).await?;
                            let tasks = threads.tasks(&thread_id).await?;
                            let access = threads.approvals(&thread_id).await?;
                            let pins = threads.pins(&thread_id).await?;
                            // The rows of skill changes are an extra: a core that cannot
                            // list them must not keep the chat from opening.
                            let skills =
                                threads.skill_changes(&thread_id).await.unwrap_or_default();
                            anyhow::Ok((thread_id, tasks, access, pins, skills))
                        },
                        move |ws, result, cx| match result {
                            Ok((thread_id, tasks, access, pins, skills)) => {
                                if let Some(chat) = ws.chats.get_mut(&thread_id) {
                                    chat.tasks = tasks;
                                    chat.access = access;
                                    chat.pins = pins;
                                    chat.skills_loaded(skills);
                                }
                                ws.load_file_changes(&thread_id, cx);
                                ws.show(thread_id, cx);
                            }
                            Err(error) => {
                                ws.chats.remove(&id);
                                ws.fail(error, cx);
                            }
                        },
                    );
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// A new chat that holds `thread_id`'s history up to and including `message_id`,
    /// shown once the core has made it.
    pub fn fork_at(&mut self, thread_id: &str, message_id: &str, cx: &mut Context<Self>) {
        if self.refuses_archived(cx) {
            return;
        }
        let cwd = self
            .threads
            .iter()
            .find(|thread| thread.id == thread_id)
            .and_then(|thread| thread.project.clone())
            .map_or_else(|| self.home.clone(), PathBuf::from);
        let (from, message_id) = (thread_id.to_owned(), message_id.to_owned());
        self.core.call(
            cx,
            move |client| async move {
                let threads = client.threads();
                let thread_id = threads.fork_at(&from, &message_id, cwd).await?;
                let history = threads.messages(&thread_id).await?;
                anyhow::Ok((thread_id, history))
            },
            |ws, result, cx| match result {
                Ok((thread_id, history)) => {
                    ws.chats
                        .insert(thread_id.clone(), Transcript::from_history(&history));
                    ws.reload_threads(cx);
                    ws.show(thread_id, cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    pub fn show(&mut self, thread_id: String, cx: &mut Context<Self>) {
        self.history.moved();
        self.shown = Some(thread_id);
        self.team_page.picked = None;
        self.ensure_suggested(cx);
        self.center = Center::Chat;
        self.context = None;
        self.jobs.clear();
        self.job_open = None;
        self.sources.clear();
        self.plan.text = None;
        self.plan.editing = false;
        self.refresh_inspector(cx);
        self.load_plan(cx);
        self.load_plan_counts(cx);
        self.touched.clear();
        self.load_touched(cx);
        cx.notify();
    }
}
