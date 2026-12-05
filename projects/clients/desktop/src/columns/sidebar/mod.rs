//! The sidebar: the chats, each of them once, under a New chat that belongs to no project.
//! They stand under their projects or all together by last activity; which, is the
//! reader's choice and is kept with the look of the window. The ways into the rest of the
//! app are on the rail beside it; the archive is at its foot.

mod archive;
mod projects;
mod pulls;
mod recent;
mod threads;

pub use projects::Reveal;

use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};

use crate::{
    ui::{Type, widgets},
    workspace::Workspace,
};

pub const WIDTH: f32 = 272.;

/// How the chats are listed.
#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    /// Under their projects; the chats of no project after them.
    #[default]
    Project,
    /// One list, the chat touched last first.
    Recent,
}

pub fn render(ws: &Workspace, width: f32, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let panel = theme.sidebar;
    div()
        .w(px(width))
        .h_full()
        .flex()
        .flex_col()
        .pt_2()
        .bg(panel)
        // A chat of its own, outside every project: it works in the workspace folder.
        .child(
            div().px_2().child(
                widgets::row("sidebar-new-chat", false, cx)
                    .h(px(crate::ui::size::ROW))
                    .child(widgets::icon(IconName::Plus, cx.theme().muted_foreground))
                    .child(
                        div()
                            .body()
                            .font_weight(FontWeight::MEDIUM)
                            .child("New chat"),
                    )
                    .tooltip(|window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new("A chat outside the projects")
                            .build(window, cx)
                    })
                    .on_click(cx.listener(|ws, _, window, cx| ws.new_chat(None, window, cx)))
                    .child(div().flex_1())
                    // Beside it, the chat that leaves nothing behind.
                    .child(
                        Button::new("sidebar-temporary-chat")
                            .ghost()
                            .xsmall()
                            .icon(Icon::default().path(crate::ui::icons::TEMPORARY))
                            .tooltip("Temporary chat: kept in memory, gone when the app closes")
                            .on_click(cx.listener(|ws, _, window, cx| {
                                cx.stop_propagation();
                                ws.new_temporary_chat(window, cx);
                            })),
                    ),
            ),
        )
        .child(
            div()
                .id("chats")
                .flex_1()
                .min_h_0()
                .track_scroll(&ws.chats_scroll)
                .overflow_y_scroll()
                .pb_4()
                .child(switch(ws, cx))
                .children(pinned(ws, cx))
                .child(match crate::ui::theme::prefs(cx).chats_by {
                    Order::Project => projects::render(ws, cx),
                    Order::Recent => recent::render(ws, cx),
                }),
        )
        .child(archive::entry(ws, cx))
}

impl Workspace {
    /// Lists the chats in `order`, from the top: an offset kept from a long list of
    /// recent chats would leave the projects scrolled out of sight.
    pub fn list_chats_by(&mut self, order: Order, cx: &mut Context<Self>) {
        crate::ui::theme::change(cx, |prefs| prefs.chats_by = order);
        self.chats_scroll.set_offset(Point::default());
        cx.notify();
    }
}

/// The words that choose the order, and beside them the way to add a project.
fn switch(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let order = crate::ui::theme::prefs(cx).chats_by;
    // While chats stand under their projects, one click folds or opens them all.
    let fold_all = (order == Order::Project && !ws.projects.is_empty()).then(|| {
        let fold = ws
            .projects
            .iter()
            .any(|project| !ws.collapsed.contains(&project.id));
        Button::new("fold-projects")
            .ghost()
            .small()
            .icon(IconName::ChevronsUpDown)
            .tooltip(if fold {
                "Collapse all projects"
            } else {
                "Expand all projects"
            })
            .on_click(cx.listener(move |ws, _, _, cx| ws.fold_all_projects(fold, cx)))
    });
    let word = |id: &'static str, label: &'static str, to: Order, cx: &mut Context<Workspace>| {
        crate::ui::controls::text_choice(id, label, order == to, cx)
            .small()
            .on_click(cx.listener(move |ws, _, _, cx| ws.list_chats_by(to, cx)))
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .pl_3()
        .pr_3()
        .pt_4()
        .pb_1()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(word("chats-by-project", "By project", Order::Project, cx))
                .child(crate::ui::controls::pipe(cx).small())
                .child(word("chats-by-recent", "Recent", Order::Recent, cx)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .children(fold_all)
                .child(
                    Button::new("add-project")
                        .ghost()
                        .small()
                        .icon(IconName::Plus)
                        .tooltip("Add a project")
                        .on_click(cx.listener(|ws, _, window, cx| ws.open_form(None, window, cx))),
                ),
        )
}

/// The chats pinned to the top, in the order they were pinned. A pinned chat stands here
/// and nowhere below.
fn pinned(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Div> {
    let search = ws.search_words(cx);
    let pinned: Vec<_> = crate::ui::theme::prefs(cx)
        .pinned
        .iter()
        .filter_map(|id| ws.threads.iter().find(|thread| thread.id == *id))
        .filter(|thread| search.keeps(thread))
        .cloned()
        .collect();
    if pinned.is_empty() {
        return None;
    }
    let mut list = div()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(widgets::caption("Pinned", cx));
    for thread in &pinned {
        list = list.child(threads::chat_row(
            ws,
            thread,
            threads::place(ws, thread),
            cx,
        ));
    }
    Some(list)
}

/// The chats a list below the pinned ones shows: those the search keeps, less the pinned.
fn listed<'a>(
    ws: &'a Workspace,
    cx: &App,
) -> impl Iterator<Item = &'a dusk_protocol::thread::Thread> {
    let pinned = &crate::ui::theme::prefs(cx).pinned;
    let search = ws.search_words(cx);
    ws.threads
        .iter()
        .filter(move |thread| !pinned.contains(&thread.id) && search.keeps(thread))
}
