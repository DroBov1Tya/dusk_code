//! The sidebar: the chats, each of them once, under a New chat that belongs to no project.
//! They stand under their projects or all together by last activity; which, is the
//! reader's choice and is kept with the look of the window. The ways into the rest of the
//! app are on the rail beside it; the temporary chat and the archive are icons at its head.

mod projects;
pub mod pulls;
mod recent;
mod threads;

pub use projects::Reveal;

use crate::ui::Reported;
use gpui_kit::{
    component::{ActiveTheme, IconName, IconNamed, tooltip::Tooltip},
    *,
};

use crate::{
    ui::{Type, icons, press::Press, widgets, widgets::Focusable},
    workspace::{Center, Workspace},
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

pub fn render(ws: &Workspace, width: f32, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let panel = theme.sidebar;
    div()
        .w(px(width))
        .h_full()
        .flex()
        .flex_col()
        .pt_2()
        .bg(panel)
        .child(head(ws, cx))
        .child(
            div()
                .id("chats")
                .flex_1()
                .min_h_0()
                .track_scroll(&ws.chats_scroll)
                .overflow_y_scroll()
                .pb_4()
                .child(switch(ws, window, cx))
                .children(pinned(ws, cx))
                .child(match crate::ui::theme::prefs(cx).chats_by {
                    Order::Project => projects::render(ws, window, cx),
                    Order::Recent => recent::render(ws, cx),
                }),
        )
}

/// The sidebar's head: a chat of its own, outside every project, which works in the
/// workspace folder; beside it the chat that leaves nothing behind, and the archive.
fn head(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let temporary = ws.center == Center::Chat && ws.shown.is_none() && ws.temporary_next;
    let archive = ws.center == Center::Archive;
    let archived = match ws.archive.list.len() {
        0 => "Archive".to_owned(),
        count => format!("Archive ({count})"),
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_0p5()
        .pl_2()
        .pr_3()
        .child(
            widgets::row("sidebar-new-chat", false, cx)
                .flex_1()
                .min_w_0()
                .h(px(crate::ui::size::ROW))
                .child(widgets::icon(IconName::Plus, cx.theme().muted_foreground))
                .child(
                    div()
                        .body()
                        .font_weight(FontWeight::MEDIUM)
                        .child("New chat"),
                )
                .tooltip(|window, cx| Tooltip::new("A chat outside the projects").build(window, cx))
                .on_press(
                    "sidebar.new_chat",
                    cx.listener(|ws, _, window, cx| ws.new_chat(None, window, cx)),
                ),
        )
        .child(
            tool(
                "sidebar-temporary-chat",
                icons::TEMPORARY,
                if temporary {
                    "Back to a chat that is kept"
                } else {
                    "Temporary chat: kept in memory, gone when the app closes"
                },
                temporary,
                cx,
            )
            .on_press(
                "sidebar.temporary_chat",
                cx.listener(|ws, _, window, cx| ws.toggle_temporary_chat(window, cx)),
            ),
        )
        .child(
            tool("sidebar-archive", icons::ARCHIVE, archived, archive, cx).on_press(
                "sidebar.archive",
                cx.listener(|ws, _, _, cx| ws.open_archive(cx)),
            ),
        )
}

/// An icon of the sidebar that is pressed: a 28 px square that lights under the pointer,
/// lit with its icon filled while what it stands for is on. The rail's places are drawn
/// the same, larger.
fn tool(
    id: &'static str,
    icon: impl Into<SharedString>,
    tip: impl Into<SharedString>,
    active: bool,
    cx: &App,
) -> Stateful<Div> {
    let color = match active {
        true => cx.theme().foreground,
        false => cx.theme().muted_foreground,
    };
    let glyph = widgets::icon(icons::filled(icon, active), color);
    tool_drawn(id, glyph.into_any_element(), tip, active, cx)
}

/// As `tool`, with the glyph already drawn.
fn tool_drawn(
    id: &'static str,
    glyph: AnyElement,
    tip: impl Into<SharedString>,
    active: bool,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (hover, selected) = (theme.list_hover, theme.list_active);
    let tip = tip.into();
    div()
        .id(id)
        .size(px(crate::ui::size::CONTROL_COMPACT))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(crate::ui::radius::S))
        .cursor_pointer()
        .child(
            crate::ui::hover::wash(hover)
                .chosen(active.then_some(selected))
                .over_edge()
                .rounded(px(crate::ui::radius::S)),
        )
        .press(selected, cx)
        .focusable_row(cx)
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(glyph)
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
fn switch(ws: &Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let order = crate::ui::theme::prefs(cx).chats_by;
    // While chats stand under their projects, one click folds or opens them all.
    let fold_all = (order == Order::Project && !ws.projects.is_empty()).then(|| {
        let fold = ws
            .projects
            .iter()
            .any(|project| !ws.collapsed.contains(&project.id));
        tool_drawn(
            "fold-projects",
            fold_glyph(fold, window, cx),
            if fold {
                "Collapse all projects"
            } else {
                "Expand all projects"
            },
            false,
            cx,
        )
        .on_press(
            "sidebar.fold_projects",
            cx.listener(move |ws, _, _, cx| ws.fold_all_projects(fold, cx)),
        )
    });
    let word = |id: &'static str, label: &'static str, to: Order, cx: &mut Context<Workspace>| {
        crate::ui::controls::text_choice(id, label, order == to, cx)
            .small()
            .on_press(
                "sidebar.sort_chats",
                cx.listener(move |ws, _, _, cx| ws.list_chats_by(to, cx)),
            )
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
                .gap_0p5()
                .children(fold_all)
                .child(
                    tool(
                        "add-project",
                        IconName::Plus.path(),
                        "Add a project",
                        false,
                        cx,
                    )
                    .on_press(
                        "sidebar.add_project",
                        cx.listener(|ws, _, window, cx| ws.open_form(None, window, cx)),
                    ),
                ),
        )
}

/// Fold all's glyph: arrows meeting while a click folds, arrows parting while it opens.
/// A click turns one into the other, the old fading and sinking as the new rises in; the
/// first frame stands still.
fn fold_glyph(fold: bool, window: &mut Window, cx: &mut Context<Workspace>) -> AnyElement {
    let t = crate::ui::motion::toward(
        "fold-projects-glyph",
        if fold { 1f32 } else { 0. },
        crate::ui::motion::SWITCH,
        window,
        cx,
    );
    let color = cx.theme().muted_foreground;
    let layer = |icon: &'static str, shown: f32| {
        div()
            .absolute()
            .left_0()
            .top(px((1. - shown) * crate::ui::motion::RISE))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .opacity(shown)
            .child(widgets::icon(icons::filled(icon, false), color))
    };
    div()
        .relative()
        .size(px(crate::ui::size::ICON))
        .child(layer(icons::FOLD_ALL, t))
        .child(layer(icons::UNFOLD_ALL, 1. - t))
        .into_any_element()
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
