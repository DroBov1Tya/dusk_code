//! What a right click on a chat offers: rename, pin to the top, copy its link, a task on
//! a timetable, archive, delete. Delete asks
//! first, since the core erases the chat and its folder for good.

use crate::ui::Reported;
use crate::ui::Type;
use crate::ui::elevation::{Elevation, Level};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName,
        button::{Button, ButtonVariants},
        input::{Input, InputState},
    },
    prelude::FluentBuilder,
    *,
};

use super::Modal;

/// How long a deleted chat takes to fade from the list.
pub const FADE: std::time::Duration = crate::ui::motion::REMOVE;
use crate::{
    ui::{
        controls::{Fit, Height},
        theme, widgets,
    },
    workspace::Workspace,
};

/// The small menu at the pointer, over everything.
/// Tall enough for the six rows and the padding.
const MENU_HEIGHT: f32 = 208.;
/// The most plugin buttons the menu lists itself.
const PLUGIN_ROWS: usize = 4;

pub fn render(
    ws: &Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<Stateful<Div>> {
    // Closed, it stays a moment to fade; see `linger`.
    let shown = crate::ui::motion::linger(
        "chat-menu-shown",
        ws.chat_menu.clone(),
        (crate::ui::motion::OPEN, crate::ui::motion::CLOSE),
        window,
        cx,
    )?;
    let (thread_id, at) = shown.value.clone();
    // The plan Main mode hid comes back from here; it is the shown chat's plan only.
    let plan = {
        use crate::columns::inspector::plan;
        let written = ws.plan.chat.as_deref() == Some(thread_id.as_str()) && plan::has_content(ws);
        ws.shown.as_deref() == Some(thread_id.as_str())
            && plan::hidden_by_mode(ws)
            && (written || crate::pages::chat::dock::plan_has_tasks(ws))
    };
    // Near the bottom the menu opens upward, so it stays whole on screen.
    let room = window.viewport_size().height - at.y;
    // The buttons plugins add to this menu, the first few; the Plugins menu has the rest.
    let pressed = crate::plugins::buttons::ranked(ws, dusk_protocol::plugin::ButtonPlace::ChatMenu);
    let more = pressed.len() > PLUGIN_ROWS;
    let pressed: Vec<_> = pressed.into_iter().take(PLUGIN_ROWS).cloned().collect();
    let plugin_rows = pressed.len() + usize::from(more);
    let height = MENU_HEIGHT
        + if plan { crate::ui::ROW } else { 0. }
        + if plugin_rows > 0 {
            plugin_rows as f32 * crate::ui::ROW + 9.
        } else {
            0.
        };
    let top = if room < px(height + 8.) {
        at.y - px(height)
    } else {
        at.y
    };
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let pinned = theme::prefs(cx).pinned.contains(&thread_id);
    let (rename, pin, delete) = (thread_id.clone(), thread_id.clone(), thread_id.clone());
    let archive = thread_id.clone();
    // A temporary chat is never archived: it goes when the core stops.
    let temporary = (ws.threads.iter()).any(|thread| thread.id == thread_id && thread.temporary);
    let link = dusk_protocol::thread::thread_link(&thread_id);
    Some(
        shown.dress(
            div()
                .id("chat-menu")
                .absolute()
                .left(at.x)
                .top(top)
                // Clicks on the menu never reach the chat under it.
                .occlude()
                .w(px(200.))
                .p_1()
                .flex()
                .flex_col()
                .rounded(px(crate::ui::radius::M))
                .elevation(Level::Floating, cx)
                .child(
                    widgets::menu_item("menu-rename", cx)
                        .child(widgets::icon(IconName::Replace, muted))
                        .child("Rename")
                        .on_press(
                            "chat.rename",
                            cx.listener(move |ws, _, window, cx| {
                                ws.ask_rename(&rename, window, cx)
                            }),
                        ),
                )
                .child(
                    widgets::menu_item("menu-pin", cx)
                        .child(widgets::icon(IconName::Star, muted))
                        .child(if pinned { "Unpin" } else { "Pin to the top" })
                        .on_press(
                            "chat.pin",
                            cx.listener(move |ws, _, _, cx| ws.toggle_pin(&pin, cx)),
                        ),
                )
                .child(
                    widgets::menu_item("menu-link", cx)
                        .child(widgets::icon(IconName::Copy, muted))
                        .child("Copy link")
                        .on_press(
                            "chat.copy_link",
                            cx.listener(move |ws, _, _, cx| {
                                ws.chat_menu = None;
                                cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    widgets::menu_item("menu-schedule", cx)
                        .child(widgets::icon(IconName::Calendar, muted))
                        .child("Schedule a task...")
                        .on_press(
                            "chat.schedule",
                            cx.listener(|ws, _, window, cx| {
                                ws.chat_menu = None;
                                ws.open_schedules(cx);
                                ws.open_schedule_editor(None, window, cx);
                            }),
                        ),
                )
                .when(plan, |menu| {
                    menu.child(
                        widgets::menu_item("menu-plan", cx)
                            .child(widgets::icon(IconName::Map, muted))
                            .child("Show the plan")
                            .on_press(
                                "chat.show_plan",
                                cx.listener(|ws, _, _, cx| {
                                    ws.chat_menu = None;
                                    ws.reopen_plan(cx);
                                }),
                            ),
                    )
                })
                .when(!temporary, |menu| {
                    menu.child(
                        widgets::menu_item("menu-archive", cx)
                            .child(widgets::icon(
                                Icon::default().path(crate::ui::icons::ARCHIVE),
                                muted,
                            ))
                            .child("Archive")
                            .on_press(
                                "chat.archive",
                                cx.listener(move |ws, _, _, cx| ws.archive_chat(&archive, cx)),
                            ),
                    )
                })
                .when(plugin_rows > 0, |menu| {
                    let mut menu = menu.child(div().h(px(1.)).mx_2().my_1().bg(theme.border));
                    for button in &pressed {
                        let id = crate::plugins::buttons::id(button);
                        let about = thread_id.clone();
                        let name = format!("menu-plugin:{}", crate::plugins::buttons::pin(button));
                        menu = menu.child(
                            widgets::menu_item(ElementId::Name(name.into()), cx)
                                .child(crate::plugins::buttons::icon(
                                    button,
                                    crate::ui::size::ICON,
                                    muted,
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .child(button.title.clone()),
                                )
                                .on_press(
                                    "chat.plugin_button",
                                    cx.listener(move |ws, _, window, cx| {
                                        ws.chat_menu = None;
                                        let about = Some(about.clone());
                                        ws.press_plugin_button(id.clone(), about, window, cx);
                                    }),
                                ),
                        );
                    }
                    menu.when(more, |menu| {
                        menu.child(
                            widgets::menu_item("menu-plugins-more", cx)
                                .child(widgets::icon(IconName::Ellipsis, muted))
                                .child("More plugin buttons")
                                .on_press(
                                    "chat.more_plugin_buttons",
                                    cx.listener(|ws, _, _, cx| {
                                        ws.chat_menu = None;
                                        ws.toggle_plugins_menu(cx);
                                    }),
                                ),
                        )
                    })
                })
                // What cannot be undone stands apart.
                .child(div().h(px(1.)).mx_2().my_1().bg(theme.border))
                .child(
                    widgets::menu_item("menu-delete", cx)
                        .text_color(theme.danger)
                        .child(widgets::icon(IconName::Delete, theme.danger))
                        .child("Delete")
                        .on_press(
                            "chat.delete",
                            cx.listener(move |ws, _, _, cx| ws.ask_delete(&delete, cx)),
                        ),
                )
                .on_mouse_down_out(cx.listener(|ws, _, _, cx| {
                    ws.chat_menu = None;
                    cx.notify();
                })),
            crate::ui::motion::RISE,
        ),
    )
}

pub fn rename(title: &Entity<InputState>, cx: &mut Context<Workspace>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child(Input::new(title).fit(Height::Form))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("rename-cancel")
                        .fit(Height::Form)
                        .ghost()
                        .label("Cancel")
                        .on_press(
                            "chat.rename_cancel",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("rename-save")
                        .fit(Height::Form)
                        .primary()
                        .label("Rename")
                        .on_press(
                            "chat.rename_save",
                            cx.listener(|ws, _, _, cx| ws.rename_chat(cx)),
                        ),
                ),
        )
}

pub fn delete(title: &str, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child(format!("Delete \"{title}\"?"))
        .child(
            div()
                .small()
                .text_color(muted)
                .child("Its messages, its agents' threads and its folder in the workspace are erased. This cannot be undone."),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("delete-cancel").fit(Height::Form)
                        .ghost()
                        .label("Keep it")
                        .on_press("chat.delete_keep", cx.listener(|ws, _, _, cx| ws.close_modal(cx))),
                )
                .child(
                    Button::new("delete-confirm").fit(Height::Form)
                        .danger()
                        .label("Delete for good")
                        .on_press("chat.delete_confirm", cx.listener(|ws, _, _, cx| ws.delete_chat(cx))),
                ),
        )
}

pub fn delete_file(path: &std::path::Path, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child(format!(
            "Delete {}?",
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        ))
        .child(
            div()
                .small()
                .text_color(muted)
                .child("The file is removed from the disk. This cannot be undone."),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("file-keep")
                        .fit(Height::Form)
                        .ghost()
                        .label("Keep it")
                        .on_press(
                            "artifacts.delete_keep",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("file-delete")
                        .fit(Height::Form)
                        .danger()
                        .label("Delete")
                        .on_press(
                            "artifacts.delete_confirm",
                            cx.listener(|ws, _, _, cx| ws.delete_file(cx)),
                        ),
                ),
        )
}

pub fn delete_files(count: usize, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child(format!(
            "Delete all {} shown?",
            crate::ui::widgets::count(count, "file")
        ))
        .child(
            div()
                .small()
                .text_color(muted)
                .child("They are removed from the disk. This cannot be undone."),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("files-keep")
                        .fit(Height::Form)
                        .ghost()
                        .label("Keep them")
                        .on_press(
                            "artifacts.delete_all_keep",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("files-delete")
                        .fit(Height::Form)
                        .danger()
                        .label(format!("Delete {count}"))
                        .on_press(
                            "artifacts.delete_all_confirm",
                            cx.listener(|ws, _, _, cx| ws.delete_files(cx)),
                        ),
                ),
        )
}

impl Workspace {
    /// One by one through the core, which checks each path; the first failure stops it.
    fn delete_files(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::DeleteFiles { paths }) = self.modal.take() else {
            return;
        };
        self.core.call(
            cx,
            move |client| async move {
                let projects = client.projects();
                for path in paths {
                    projects.delete_output(path).await?;
                }
                anyhow::Ok(())
            },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
                ws.load_outputs(cx);
            },
        );
        cx.notify();
    }

    fn delete_file(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::DeleteFile { path }) = &self.modal else {
            return;
        };
        let path = path.clone();
        self.core.call(
            cx,
            move |client| async move { client.projects().delete_output(path).await },
            |ws, result, cx| match result {
                Ok(()) => {
                    ws.drop_modal();
                    ws.load_outputs(cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn title_of(&self, thread_id: &str) -> String {
        self.threads
            .iter()
            .find(|thread| thread.id == thread_id)
            .and_then(|thread| thread.title.clone())
            .unwrap_or_else(|| "New chat".to_owned())
    }

    fn ask_rename(&mut self, thread_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.chat_menu = None;
        let current = self.title_of(thread_id);
        let title = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value(current, window, cx);
            state
        });
        self.modal = Some(Modal::Rename {
            thread_id: thread_id.to_owned(),
            title,
        });
        cx.notify();
    }

    fn rename_chat(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Rename { thread_id, title }) = &self.modal else {
            return;
        };
        let (thread_id, title) = (thread_id.clone(), title.read(cx).value().trim().to_owned());
        if title.is_empty() {
            return;
        }
        let shown = title.clone();
        let id = thread_id.clone();
        self.core.call(
            cx,
            move |client| async move { client.threads().rename(&thread_id, &title).await },
            move |ws, result, cx| match result {
                Ok(()) => {
                    if let Some(chat) = ws.chats.get_mut(&id) {
                        chat.title = Some(shown);
                    }
                    ws.drop_modal();
                    ws.reload_threads(cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn toggle_pin(&mut self, thread_id: &str, cx: &mut Context<Self>) {
        self.chat_menu = None;
        let thread_id = thread_id.to_owned();
        theme::change(cx, |prefs| {
            if let Some(at) = prefs.pinned.iter().position(|id| *id == thread_id) {
                prefs.pinned.remove(at);
            } else {
                prefs.pinned.insert(0, thread_id);
            }
        });
        cx.notify();
    }

    fn ask_delete(&mut self, thread_id: &str, cx: &mut Context<Self>) {
        self.chat_menu = None;
        self.modal = Some(Modal::Delete {
            thread_id: thread_id.to_owned(),
            title: self.title_of(thread_id),
        });
        cx.notify();
    }

    /// What the window keeps of a chat the core deleted.
    pub(crate) fn forget_chat(&mut self, id: &str, cx: &mut Context<Self>) {
        self.chats.remove(id);
        self.drafts.forget(id);
        if self.shown.as_deref() == Some(id) {
            let project = self.project_for_new_chat(cx);
            self.select_project(project.as_deref(), cx);
            self.drafts.new_chat();
            self.shown = None;
            self.access_next = None;
        }
        theme::change(cx, |prefs| prefs.pinned.retain(|pinned| pinned != id));
    }

    fn delete_chat(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Delete { thread_id, .. }) = &self.modal else {
            return;
        };
        let thread_id = thread_id.clone();
        let id = thread_id.clone();
        // The chat goes from the window at once; the core stops what runs in it and
        // erases it meanwhile. A failed delete brings the row back with the list.
        self.forget_chat(&id, cx);
        self.drop_modal();
        // The row fades out first and then leaves the list; the core's answer reads the
        // list again.
        self.fading.insert(id.clone());
        let faded = id.clone();
        cx.spawn(async move |ws, cx| {
            cx.background_executor().timer(FADE).await;
            let _ = ws.update(cx, |ws, cx| {
                ws.fading.remove(&faded);
                ws.threads.retain(|thread| thread.id != faded);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
        self.core.call(
            cx,
            move |client| async move { client.threads().delete(&thread_id).await },
            move |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
                ws.reload_threads(cx);
            },
        );
    }
}
