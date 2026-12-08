//! The projects, each folding over its chats. A project row is quiet until the pointer
//! is over it: only then, or while the keyboard is on one of them, do its buttons fade
//! in. Its chats sit indented below with their own, lighter hover, and fade in and out as
//! the project opens and folds.

use crate::ui::Reported;
use crate::ui::press::Press;
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use std::{cell::Cell, rc::Rc};

use super::threads;
use crate::{
    ui::{motion, widgets},
    workspace::Workspace,
};

/// A project just added, which the sidebar brings into sight once its row is drawn.
pub struct Reveal {
    pub id: String,
    /// Where the row was last drawn, in window coordinates.
    row: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Reveal {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            row: Rc::default(),
        }
    }

    /// An empty layer over the row that notes where it is drawn.
    fn marker(&self) -> impl IntoElement {
        let row = self.row.clone();
        canvas(move |bounds, _, _| row.set(Some(bounds)), |_, _, _, _| {})
            .absolute()
            .inset_0()
    }
}

/// A project row's buttons as they stand this frame: how much of them shows, which the
/// pointer over the row or the keyboard on one of them brings in, and the focus of each.
struct Tools {
    shown: f32,
    hovered: Entity<bool>,
    focus: (FocusHandle, FocusHandle),
}

impl Tools {
    fn of(id: &str, window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let key = |part: &str| SharedString::from(format!("project-tools-{part}-{id}"));
        let hovered = window.use_keyed_state(key("hovered"), cx, |_, _| false);
        let focus = (
            window
                .use_keyed_state(key("new"), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone(),
            window
                .use_keyed_state(key("edit"), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone(),
        );
        let live = *hovered.read(cx) || focus.0.is_focused(window) || focus.1.is_focused(window);
        let shown = motion::linger(
            key("shown"),
            live.then_some(()),
            (motion::HOVER_IN, motion::HOVER_OUT),
            window,
            cx,
        )
        .map_or(0., |shown| shown.t);
        Self {
            shown,
            hovered,
            focus,
        }
    }
}

/// How far to move a list so a row lies inside its viewport: zero when it already does,
/// else the least move that brings it in, upward or down.
fn nudge(row: Bounds<Pixels>, viewport: Bounds<Pixels>) -> Pixels {
    if row.top() < viewport.top() {
        viewport.top() - row.top()
    } else if row.bottom() > viewport.bottom() {
        (viewport.bottom() - row.bottom()).max(viewport.top() - row.top())
    } else {
        px(0.)
    }
}

pub fn render(ws: &Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, hover) = (theme.muted_foreground, theme.accent);
    let mut list = div().flex().flex_col();
    if ws.projects.is_empty() {
        list = list
            .child(widgets::muted(
                "A project is a folder the agents work in. Its chats gather under it.",
                cx,
            ))
            .child(
                div().px_3().pb_2().child(
                    crate::ui::action("sidebar-empty-project", "Add a project")
                        .small()
                        .on_press(
                            "sidebar.add_project",
                            cx.listener(|ws, _, window, cx| ws.open_form(None, window, cx)),
                        ),
                ),
            );
    }
    let grouped = threads::Grouped::new(ws, cx);
    for project in &ws.projects {
        let open = !ws.collapsed.contains(&project.id);
        let id = project.id.clone();
        let tools = Tools::of(&id, window, cx);
        let chevron = if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let header = div()
            .id(SharedString::from(format!("project-{}", project.id)))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .mx_2()
            .mt_2()
            .px_2()
            .h(px(32.))
            .rounded(px(crate::ui::radius::S))
            .cursor_pointer()
            .child(crate::ui::hover::wash(hover).rounded(px(crate::ui::radius::S)))
            .press(hover, cx)
            .child(widgets::icon(chevron, muted))
            .child(widgets::icon(IconName::Folder, muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(project.name.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .opacity(tools.shown)
                    .child(
                        Button::new(SharedString::from(format!("new-chat-{id}")))
                            .ghost()
                            .small()
                            .icon(IconName::Plus)
                            .tooltip("New chat in this project")
                            .track_focus(&tools.focus.0)
                            .on_press(
                                "sidebar.new_project_chat",
                                cx.listener({
                                    let id = id.clone();
                                    move |ws, _, window, cx| {
                                        cx.stop_propagation();
                                        ws.new_chat(Some(&id), window, cx);
                                    }
                                }),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("edit-project-{id}")))
                            .ghost()
                            .small()
                            .icon(Icon::default().path(crate::ui::icons::PENCIL))
                            .tooltip("Edit the project")
                            .track_focus(&tools.focus.1)
                            .on_press(
                                "sidebar.edit_project",
                                cx.listener({
                                    let project = project.clone();
                                    move |ws, _, window, cx| {
                                        cx.stop_propagation();
                                        ws.open_form(Some(project.clone()), window, cx);
                                    }
                                }),
                            ),
                    ),
            )
            .on_hover({
                let hovered = tools.hovered.clone();
                move |over: &bool, _, cx| {
                    hovered.update(cx, |hovered, cx| {
                        if *hovered != *over {
                            *hovered = *over;
                            cx.notify();
                        }
                    })
                }
            })
            .when_some(
                ws.reveal.as_ref().filter(|reveal| reveal.id == project.id),
                |header, reveal| header.relative().child(reveal.marker()),
            )
            .on_press(
                "sidebar.fold_project",
                cx.listener(move |ws, _, _, cx| ws.toggle_project(&id, cx)),
            );
        list = list.child(header);
        // Opened, the chats grow to their height as they fade in; folded, they shrink and
        // fade together inside the project, so the rows under it close up as they go and
        // nothing is left to jump at the end. The first frame stands still.
        let shown = motion::toward(
            SharedString::from(format!("project-fold-{}", project.id)),
            if open { 1f32 } else { 0. },
            motion::UNFOLD,
            window,
            cx,
        );
        if open || shown > 0. {
            // Their height as last laid out, read under the clip whatever its size.
            let natural = window
                .use_keyed_state(
                    SharedString::from(format!("project-chats-height-{}", project.id)),
                    cx,
                    |_, _| Rc::new(Cell::new(None::<Pixels>)),
                )
                .read(cx)
                .clone();
            let measured = natural.clone();
            let chats = threads::render(ws, grouped.of(project), cx)
                .flex_none()
                .relative()
                .child(
                    canvas(
                        move |bounds, _, _| measured.set(Some(bounds.size.height)),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                );
            let height = match (shown < 1., natural.get()) {
                (false, _) => None,
                (true, Some(natural)) => Some(natural * shown),
                // Not measured yet: it starts closed and grows from the next frame.
                (true, None) => Some(px(0.)),
            };
            let fold = div()
                .flex()
                .flex_col()
                .overflow_hidden()
                .opacity(shown)
                .when_some(height, |fold, height| fold.h(height))
                .child(chats);
            // Folding, a click on what is leaving reaches nothing.
            list = list.child(match open {
                true => fold,
                false => fold.relative().child(div().absolute().inset_0().occlude()),
            });
        }
    }
    // The chats of no saved project close the list, so every chat has one place.
    if !grouped.loose.is_empty() {
        let mut rows = div().flex().flex_col().gap_0p5();
        for thread in &grouped.loose {
            rows = rows.child(threads::chat_row(ws, thread, None, cx));
        }
        list = list.child(widgets::caption("No project", cx)).child(rows);
    }
    list
}

impl Workspace {
    /// Scrolls the sidebar just enough to show a project just added. This frame draws its
    /// row; the next places the list by where it fell, then draws again, since moving the
    /// offset alone leaves the window clean and would wait for some other redraw.
    pub fn reveal_project(&mut self, window: &mut Window) {
        if !self
            .reveal
            .as_ref()
            .is_some_and(|reveal| self.projects.iter().any(|project| project.id == reveal.id))
        {
            return;
        }
        let Some(reveal) = self.reveal.take() else {
            return;
        };
        let scroll = self.chats_scroll.clone();
        window.on_next_frame(move |window, _| {
            let Some(row) = reveal.row.get() else {
                return;
            };
            let shift = nudge(row, scroll.bounds());
            if shift != px(0.) {
                let offset = scroll.offset();
                scroll.set_offset(point(offset.x, offset.y + shift));
                window.refresh();
            }
        });
    }

    pub fn reload_projects(&mut self, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            |client| async move { client.projects().list().await },
            |ws, result, cx| match result {
                Ok(projects) => {
                    ws.projects = projects;
                    // A project to bring into sight that the list no longer has never will be.
                    if ws.reveal.as_ref().is_some_and(|reveal| {
                        !ws.projects.iter().any(|project| project.id == reveal.id)
                    }) {
                        ws.reveal = None;
                    }
                    ws.load_pull_summaries(cx);
                    cx.notify();
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    fn toggle_project(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.collapsed.remove(id) {
            self.collapsed.insert(id.to_owned());
        }
        self.keep_collapsed(cx);
    }

    /// Folds every project, or opens every one.
    pub fn fold_all_projects(&mut self, fold: bool, cx: &mut Context<Self>) {
        self.collapsed = match fold {
            true => self
                .projects
                .iter()
                .map(|project| project.id.clone())
                .collect(),
            false => Default::default(),
        };
        self.keep_collapsed(cx);
    }

    /// The fold survives a restart.
    fn keep_collapsed(&mut self, cx: &mut Context<Self>) {
        let mut kept: Vec<String> = self.collapsed.iter().cloned().collect();
        kept.sort();
        crate::ui::theme::change(cx, |prefs| prefs.collapsed_projects = kept);
        cx.notify();
    }

    /// The project the right column and new chats use; `None` is the workspace root.
    pub fn select_project(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        if self.project.as_deref() == id {
            return;
        }
        self.project = id.map(str::to_owned);
        self.files.clear();
        self.expanded.clear();
        self.git = None;
        self.repository = None;
        self.refresh_inspector(cx);
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: the window's prelude brings a `test` of its own.
    use super::nudge;
    use gpui_kit::{Bounds, Pixels, point, px, size};

    fn rows(top: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(0.), px(top)), size(px(100.), px(height)))
    }

    #[test]
    fn a_row_in_sight_stays_put() {
        assert_eq!(nudge(rows(140., 32.), rows(100., 400.)), px(0.));
    }

    #[test]
    fn a_row_below_rises_to_the_bottom_edge() {
        assert_eq!(nudge(rows(600., 32.), rows(100., 400.)), px(-132.));
    }

    #[test]
    fn a_row_above_comes_down_to_the_top_edge() {
        assert_eq!(nudge(rows(40., 32.), rows(100., 400.)), px(60.));
    }

    #[test]
    fn a_row_taller_than_the_list_shows_its_top() {
        assert_eq!(nudge(rows(600., 500.), rows(100., 400.)), px(-500.));
    }
}
