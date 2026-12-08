//! The archive: the projects and chats put away, newest first, with a search, Restore
//! and Delete for good on each and on a selection. `actions` holds what a click does,
//! from a chat's menu, its row's hover button or this page; nothing here decides what
//! is archived, the core does.

mod actions;

use crate::ui::Reported;
use crate::ui::press::Pulsed;
use std::collections::BTreeSet;

use dusk_protocol::project::{Archive, ArchivedChat, ArchivedProject};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName,
        button::{Button, ButtonVariants},
        checkbox::Checkbox,
        input::{Input, InputEvent, InputState},
    },
    prelude::FluentBuilder,
    *,
};

use crate::{
    pages::{schedules::moment, settings::list},
    ui::{
        self, Type,
        controls::{Fit, Height},
        icons, widgets,
    },
    workspace::Workspace,
};

/// One entry of the archive, to select or act on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Entry {
    Project(String),
    Chat(String),
}

/// What the window keeps of the archive.
pub struct Archived {
    pub list: Archive,
    pub search: Entity<InputState>,
    pub picked: BTreeSet<Entry>,
    /// What was just archived, offered back for a few seconds, and since when.
    pub undo: Option<(std::time::Instant, Entry, String)>,
    /// The chats on the page whose thread the core closed for the archive: read only
    /// until they are back, then opened again (`follow_archive`).
    pub closed: std::collections::HashSet<String>,
}

impl Archived {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search the archive"));
        cx.subscribe_in(&search, window, |_, _, _: &InputEvent, _, cx| cx.notify())
            .detach();
        Self {
            list: Archive::default(),
            search,
            picked: BTreeSet::new(),
            undo: None,
            closed: Default::default(),
        }
    }

    /// Whether the chat is in the archive, on its own or with its project: it is shown
    /// to read, with Restore in place of the message box.
    pub fn hides(&self, thread_id: &str) -> bool {
        self.list.hides(thread_id)
    }

    fn words(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }
}

fn keeps(words: &str, texts: &[Option<&str>]) -> bool {
    words.is_empty()
        || texts
            .iter()
            .flatten()
            .any(|text| text.to_lowercase().contains(words))
}

pub fn render(ws: &mut Workspace, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let words = ws.archive.words(cx);
    let projects: Vec<ArchivedProject> = (ws.archive.list.projects.iter())
        .filter(|project| keeps(&words, &[Some(project.project.name.as_str())]))
        .cloned()
        .collect();
    let chats: Vec<ArchivedChat> = (ws.archive.list.chats.iter())
        .filter(|chat| {
            keeps(
                &words,
                &[chat.title.as_deref(), chat.project_name.as_deref()],
            )
        })
        .cloned()
        .collect();
    let mut body = div().flex().flex_col().gap_4();
    if ws.archive.list.is_empty() {
        body = body.child(ui::empty(
            Icon::default().path(icons::ARCHIVE),
            "Nothing is archived. Archive a chat from its menu to put it away without \
             deleting it; it comes back with Restore.",
            None,
            cx,
        ));
    } else if projects.is_empty() && chats.is_empty() {
        body = body.child(widgets::muted("Nothing in the archive matches.", cx));
    }
    if !projects.is_empty() {
        let rows: Vec<Div> = (projects.iter())
            .map(|project| project_row(ws, project, cx))
            .collect();
        body = body.child(section("Projects", list(rows, cx), cx));
    }
    if !chats.is_empty() {
        let mut groups = div().flex().flex_col().gap_3();
        for (name, group) in by_project(&chats) {
            let rows: Vec<Div> = group.iter().map(|chat| chat_row(ws, chat, cx)).collect();
            groups = groups.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .small()
                            .text_color(cx.theme().muted_foreground)
                            .child(name),
                    )
                    .child(list(rows, cx)),
            );
        }
        body = body.child(section("Chats", groups, cx));
    }
    div()
        .id("archive-page")
        .size_full()
        .overflow_y_scroll()
        .child(
            ui::page_column()
                .child(ui::page_title(
                    "Archive",
                    "Projects and chats you put away. Nothing here runs; Restore puts one \
                     back where it was.",
                    cx,
                ))
                .child(toolbar(ws, cx))
                .child(body),
        )
}

/// The search, and what to do with the selection while there is one.
fn toolbar(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let picked = ws.archive.picked.len();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex_1()
                .child(Input::new(&ws.archive.search).fit(Height::Form)),
        )
        .when(picked > 0, |bar| {
            bar.child(
                div()
                    .small()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{picked} selected")),
            )
            .child(
                Button::new("archive-restore-picked")
                    .fit(Height::Form)
                    .label("Restore selected")
                    .on_press(
                        "archive.restore_selected",
                        cx.listener(|ws, _, _, cx| {
                            let picked = std::mem::take(&mut ws.archive.picked);
                            ws.restore(picked.into_iter().collect(), cx);
                        }),
                    ),
            )
            .child(
                Button::new("archive-delete-picked")
                    .fit(Height::Form)
                    .danger()
                    .label("Delete selected")
                    .on_press(
                        "archive.delete_selected",
                        cx.listener(|ws, _, _, cx| {
                            let picked = ws.archive.picked.iter().cloned().collect();
                            ws.ask_delete_archived(picked, cx);
                        }),
                    ),
            )
        })
}

fn section(title: &str, content: Div, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(widgets::caption(title.to_owned(), cx).px_0().pt_0())
        .child(content)
}

/// The chats under the name of their project, in the order they were archived; those of
/// no project last.
fn by_project(chats: &[ArchivedChat]) -> Vec<(String, Vec<&ArchivedChat>)> {
    let mut groups: Vec<(Option<&str>, Vec<&ArchivedChat>)> = Vec::new();
    for chat in chats {
        let name = chat.project_name.as_deref();
        match groups.iter_mut().find(|(group, _)| *group == name) {
            Some((_, group)) => group.push(chat),
            None => groups.push((name, vec![chat])),
        }
    }
    groups.sort_by_key(|(name, _)| name.is_none());
    groups
        .into_iter()
        .map(|(name, group)| (name.unwrap_or("No project").to_owned(), group))
        .collect()
}

fn project_row(ws: &Workspace, archived: &ArchivedProject, cx: &mut Context<Workspace>) -> Div {
    let project = &archived.project;
    let entry = Entry::Project(project.id.clone());
    let mut about = vec![widgets::count(archived.chats.len(), "chat")];
    if archived.schedules > 0 {
        about.push(format!(
            "{} paused",
            widgets::count(archived.schedules as usize, "scheduled task")
        ));
    }
    about.push(format!("archived {}", moment(archived.archived_at)));
    row(
        ws,
        entry,
        Icon::new(IconName::Folder),
        project.name.clone(),
        about.join(" \u{00B7} "),
        None,
        cx,
    )
}

fn chat_row(ws: &Workspace, chat: &ArchivedChat, cx: &mut Context<Workspace>) -> Div {
    let about = format!(
        "{} \u{00B7} archived {}",
        widgets::count(chat.messages as usize, "message"),
        moment(chat.archived_at)
    );
    let title = chat.title.as_deref().map_or_else(
        || "New chat".to_owned(),
        |title| crate::pages::chat::keys::mask(title, cx).into_owned(),
    );
    row(
        ws,
        Entry::Chat(chat.id.clone()),
        Icon::new(IconName::Inbox),
        title,
        about,
        Some(chat.id.clone()),
        cx,
    )
}

/// One entry: its box to select it, what it is, and Restore and Delete. A chat's text
/// opens it to read.
fn row(
    ws: &Workspace,
    entry: Entry,
    icon: Icon,
    title: String,
    about: String,
    opens: Option<String>,
    cx: &mut Context<Workspace>,
) -> Div {
    let muted = cx.theme().muted_foreground;
    let key = match &entry {
        Entry::Project(id) => format!("project-{id}"),
        Entry::Chat(id) => format!("chat-{id}"),
    };
    let id = |what: &str| SharedString::from(format!("archive-{what}-{key}"));
    let picked = ws.archive.picked.contains(&entry);
    let (pick, restore, delete) = (entry.clone(), entry.clone(), entry);
    let text = div()
        .id(id("open"))
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(div().body().truncate().child(title))
        .child(div().small().text_color(muted).truncate().child(about))
        .when_some(opens, |text, thread_id| {
            text.cursor_pointer().on_press(
                "archive.open",
                cx.listener(move |ws, _, _, cx| {
                    ws.open_chat(&thread_id, cx);
                }),
            )
        });
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .min_h(px(56.))
        .px_4()
        .py_2p5()
        .child(
            Checkbox::new(id("pick"))
                .checked(picked)
                .pulsed("archive.select")
                .on_click(cx.listener(move |ws, checked: &bool, _, cx| {
                    crate::ui::reported::report("archive.select", cx);
                    match checked {
                        true => ws.archive.picked.insert(pick.clone()),
                        false => ws.archive.picked.remove(&pick),
                    };
                    cx.notify();
                })),
        )
        .child(icon.size(px(ui::size::ICON)).text_color(muted))
        .child(text)
        .child(
            Button::new(id("restore"))
                .ghost()
                .fit(Height::Inline)
                .icon(Icon::default().path(icons::RESTORE))
                .label("Restore")
                .on_press(
                    "archive.restore",
                    cx.listener(move |ws, _, _, cx| ws.restore(vec![restore.clone()], cx)),
                ),
        )
        .child(
            Button::new(id("delete"))
                .ghost()
                .fit_square(Height::Inline)
                .icon(IconName::Delete)
                .tooltip("Delete permanently")
                .on_press(
                    "archive.delete",
                    cx.listener(move |ws, _, _, cx| {
                        ws.ask_delete_archived(vec![delete.clone()], cx)
                    }),
                ),
        )
}

/// The yes deleting several entries asks for.
pub fn delete_dialog(
    entries: &[Entry],
    removals: &[(String, dusk_protocol::project::ProjectRemoval)],
    cx: &mut Context<Workspace>,
) -> Div {
    let (question, about) = actions::question(entries, removals);
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child(question)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .small()
                .text_color(cx.theme().muted_foreground)
                .children(about.into_iter().map(|line| div().child(line))),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("archive-delete-keep")
                        .ghost()
                        .fit(Height::Form)
                        .label("Keep them")
                        .on_press(
                            "archive.delete_keep",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("archive-delete-confirm")
                        .danger()
                        .fit(Height::Form)
                        .label("Delete for good")
                        .on_press(
                            "archive.delete_confirm",
                            cx.listener(|ws, _, _, cx| ws.delete_archived(cx)),
                        ),
                ),
        )
}

/// Asked before archiving what has something running: what stops, and that a restore
/// does not start it again.
pub fn archive_dialog(
    name: &str,
    effect: &dusk_protocol::project::ArchiveEffect,
    cx: &mut Context<Workspace>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child(format!("Archive {name}?"))
        .child(
            div()
                .small()
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "This stops {}. Restoring it later does not start them again; a message \
                     you queued is kept unsent.",
                    effect.words()
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("archive-keep")
                        .ghost()
                        .fit(Height::Form)
                        .label("Keep it running")
                        .on_press(
                            "archive.stop_keep",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("archive-confirm")
                        .primary()
                        .fit(Height::Form)
                        .label("Stop and archive")
                        .on_press(
                            "archive.stop_confirm",
                            cx.listener(|ws, _, _, cx| ws.archive_confirmed(cx)),
                        ),
                ),
        )
}

/// In place of the message box while the shown chat is archived: it is read, not
/// written to, until it is restored.
pub fn restore_bar(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Div> {
    let shown = ws.shown.clone()?;
    if !ws.archive.hides(&shown) {
        return None;
    }
    let theme = cx.theme();
    let project = ws
        .archive
        .list
        .projects
        .iter()
        .find(|project| project.chats.contains(&shown))
        .map(|project| project.project.clone());
    let (line, entry) = match &project {
        Some(project) => (
            format!("This chat's project, {}, is archived.", project.name),
            Entry::Project(project.id.clone()),
        ),
        None => (
            "This chat is archived.".to_owned(),
            Entry::Chat(shown.clone()),
        ),
    };
    Some(
        div().px_6().child(
            div()
                .id("archive-restore-bar")
                .mx_auto()
                .max_w(px(760.))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .px_4()
                .py_3()
                .rounded(px(crate::ui::radius::L))
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted)
                .child(
                    Icon::default()
                        .path(icons::ARCHIVE)
                        .size(px(ui::size::ICON))
                        .text_color(theme.muted_foreground),
                )
                .child(
                    div()
                        .flex_1()
                        .small()
                        .child(format!("{line} Restore it to write here again.")),
                )
                .child(
                    Button::new("archive-restore-shown")
                        .primary()
                        .fit(Height::Inline)
                        .label(match entry {
                            Entry::Project(_) => "Restore project",
                            Entry::Chat(_) => "Restore",
                        })
                        .on_press(
                            "archive.restore",
                            cx.listener(move |ws, _, _, cx| ws.restore(vec![entry.clone()], cx)),
                        ),
                ),
        ),
    )
}

/// The note that offers the archived chat or project back, for a few seconds.
pub fn undo(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Div> {
    let (_, entry, text) = ws.archive.undo.clone()?;
    let theme = cx.theme();
    Some(
        div()
            .absolute()
            .bottom(px(24.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("archive-undo")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .pl_3()
                    .pr_1()
                    .py_1()
                    .rounded(px(crate::ui::radius::M))
                    .elevation(ui::elevation::Level::Floating, cx)
                    .text_color(theme.popover_foreground)
                    .meta()
                    .child(text)
                    .child(
                        Button::new("archive-undo-button")
                            .ghost()
                            .fit(Height::Compact)
                            .label("Undo")
                            .on_press(
                                "archive.undo",
                                cx.listener(move |ws, _, _, cx| {
                                    ws.archive.undo = None;
                                    ws.restore(vec![entry.clone()], cx);
                                }),
                            ),
                    ),
            ),
    )
}

use ui::elevation::Elevation;
