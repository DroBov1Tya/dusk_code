//! What the shown chat handed over: the files it and its agents created that are still
//! there, and the pictures it showed, newest first, each by name and folder. A click
//! opens one as a link to it would; a right click offers what the Artifacts page's tiles
//! do.

use std::path::PathBuf;

use crate::ui::Reported;
use gpui_kit::{
    component::{ActiveTheme, Icon, IconName},
    *,
};

use dusk_protocol::{project::OutputKind, thread::transcript::Item};

use crate::{
    modal::viewer::kind,
    pages::chat::messages::picture_path,
    ui::{Type, widgets},
    workspace::{Right, Workspace},
};

/// Rows shown before "View all".
const FIRST: usize = 8;

/// One file the chat handed over.
pub struct Output {
    pub path: PathBuf,
    pub name: String,
    /// Unix milliseconds: when it was written, or shown.
    pub at: i64,
    pub kind: OutputKind,
}

/// The shown chat's outputs, newest first: the files the core listed and the pictures
/// its `display_image` calls showed.
pub fn outputs(ws: &Workspace) -> Vec<Output> {
    let mut all: Vec<Output> = ws
        .chat_outputs
        .iter()
        .map(|file| Output {
            name: file
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: file.path.clone(),
            at: file.modified,
            kind: file.kind,
        })
        .collect();
    if let Some(chat) = ws.shown_chat() {
        for (index, item) in chat.items.iter().enumerate() {
            // A picture of a message or one the model took to see is no output.
            let Item::Image {
                card,
                call_id: Some(_),
                aside: false,
            } = item
            else {
                continue;
            };
            let Some(path) = picture_path(&ws.status.artifacts_dir, &card.id) else {
                continue;
            };
            all.push(Output {
                path,
                name: card.title.clone().unwrap_or_else(|| "Picture".to_owned()),
                at: chat.at(index).unwrap_or_default(),
                kind: OutputKind::Image,
            });
        }
    }
    all.sort_by_key(|output| std::cmp::Reverse(output.at));
    all
}

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let all = outputs(ws);
    if all.is_empty() {
        return div().child(widgets::muted(
            "Files the agent creates and pictures it shows appear here.",
            cx,
        ));
    }
    let muted = cx.theme().muted_foreground;
    let unfolded = ws.unfolded_modules.contains(&Right::Outputs);
    let total = all.len();
    let mut list = div().flex().flex_col();
    for (index, output) in all
        .iter()
        .take(if unfolded { total } else { FIRST })
        .enumerate()
    {
        list = list.child(row(index, output, ws, cx));
    }
    if total > FIRST {
        list = list.child(
            widgets::row("outputs-all", false, cx)
                .text_color(muted)
                .child(widgets::icon(
                    if unfolded {
                        IconName::ChevronUp
                    } else {
                        IconName::Ellipsis
                    },
                    muted,
                ))
                .child(div().small().child(if unfolded {
                    "Show fewer".to_owned()
                } else {
                    format!("View all {total}")
                }))
                .on_press(
                    "inspector.all_outputs",
                    cx.listener(|ws, _, _, cx| {
                        if !ws.unfolded_modules.remove(&Right::Outputs) {
                            ws.unfolded_modules.insert(Right::Outputs);
                        }
                        cx.notify();
                    }),
                ),
        );
    }
    list
}

/// A file's row: its kind, its name, and the folder it is in, shortened at home.
fn row(
    index: usize,
    output: &Output,
    ws: &Workspace,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let muted = cx.theme().muted_foreground;
    let icon: Icon = match output.kind {
        OutputKind::Image => IconName::Frame.into(),
        OutputKind::Text => IconName::FileText.into(),
        OutputKind::Document | OutputKind::Other => IconName::File.into(),
    };
    let (open, menu) = (output.path.clone(), output.path.clone());
    // A picture the chat showed is kept in the app's own folder, which says nothing.
    let picture = output.kind == OutputKind::Image && kind(&output.path) != OutputKind::Image;
    let folder = match output.path.parent() {
        _ if picture => "Shown in the chat".to_owned(),
        Some(folder) => match folder.strip_prefix(&ws.home) {
            Ok(inside) => format!("~/{}", inside.display()),
            Err(_) => folder.display().to_string(),
        },
        None => String::new(),
    };
    widgets::row(("output", index), false, cx)
        .h_auto()
        .py_1()
        .child(widgets::icon(icon, muted))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().small().truncate().child(output.name.clone()))
                .child(div().meta().text_color(muted).truncate().child(folder)),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |ws, event: &MouseDownEvent, _, cx| {
                crate::ui::reported::report("inspector.output_menu", cx);
                ws.artifact_menu = Some((menu.clone(), event.position));
                cx.notify();
            }),
        )
        .on_press(
            "inspector.open_output",
            cx.listener(move |ws, _, window, cx| {
                // A picture the chat showed is kept without an extension: no app or
                // editor knows it by its name, so it opens large over the window.
                if picture {
                    ws.open_picture(open.clone().into(), window, cx);
                } else {
                    ws.open_link(&open.display().to_string(), true, cx);
                }
            }),
        )
}

impl Workspace {
    /// Reads the shown chat's outputs again.
    pub fn load_chat_outputs(&mut self, cx: &mut Context<Self>) {
        let Some(thread_id) = self.shown.clone() else {
            return;
        };
        let asked = thread_id.clone();
        self.core.call(
            cx,
            move |client| async move { client.work().chat_outputs(&thread_id).await },
            move |ws, result, cx| match result {
                Ok(files) if ws.shown.as_deref() == Some(asked.as_str()) => {
                    ws.chat_outputs = files;
                    cx.notify();
                }
                Ok(_) => {}
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
