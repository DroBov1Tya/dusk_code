//! The inner edges of the sidebar and the side panel. Held and dragged, the column grows
//! or narrows, as a sidebar does in VS Code; the width is kept with the look of the window.

use gpui_kit::{component::ActiveTheme, *};

use crate::{columns::rail, ui::motion::divider, workspace::Workspace};

/// The narrowest each column gets: its rows still read.
const SIDEBAR_MIN: f32 = 220.;
const PANEL_MIN: f32 = 260.;
/// The widest share of the window one column takes.
const MAX_SHARE: f32 = 0.4;
/// The chat keeps at least this much beside the columns while one is dragged wider.
const CHAT_MIN: f32 = 480.;
/// The width of the handle over the edge.
const HANDLE: f32 = 6.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The sidebar, held by its right edge.
    Left,
    /// The side panel, held by its left edge.
    Right,
}

/// An edge held: the pointer's x and the column's width when it went down, and the
/// width it follows now.
pub struct Drag {
    side: Side,
    from: Pixels,
    start: f32,
    width: f32,
}

fn min(side: Side) -> f32 {
    match side {
        Side::Left => SIDEBAR_MIN,
        Side::Right => PANEL_MIN,
    }
}

/// A width kept within the column's bounds for this window, which may have shrunk since
/// it was set.
fn clamp(side: Side, width: f32, window: &Window) -> f32 {
    let most = window.viewport_size().width.as_f32() * MAX_SHARE;
    width.min(most).max(min(side))
}

/// The handle over a column's inner edge: the pointer turns to the resize arrows on it,
/// and a press starts the drag the whole window then follows.
pub fn handle(
    ws: &Workspace,
    side: Side,
    width: f32,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let accent = cx.theme().primary;
    let id = match side {
        Side::Left => "sidebar-edge",
        Side::Right => "side-panel-edge",
    };
    let dragging = ws.edge_drag.as_ref().is_some_and(|drag| drag.side == side);
    let watch = divider::watch(id, dragging, window, cx);
    // The line sits on the column's border, lit once the pointer has rested on the edge.
    let line = div()
        .w(px(2.))
        .h_full()
        .bg(accent.opacity(0.6 * watch.glow));
    let handle = div()
        .id(id)
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(HANDLE))
        .flex()
        .occlude();
    let handle = watch.bind(handle, true).on_mouse_down(MouseButton::Left, {
        let watch = watch.clone();
        cx.listener(move |ws, event: &MouseDownEvent, _, cx| {
            if !watch.pressable(cx) {
                return;
            }
            ws.edge_drag = Some(Drag {
                side,
                from: event.position.x,
                start: width,
                width,
            });
            cx.notify();
        })
    });
    match side {
        Side::Left => handle.right_0().justify_end().child(line),
        Side::Right => handle.left_0().justify_start().child(line),
    }
}

impl Workspace {
    /// A column's width as drawn: the one being dragged, else the one kept.
    pub fn column_width(&self, side: Side, window: &Window, cx: &App) -> f32 {
        if let Some(drag) = self.edge_drag.as_ref().filter(|drag| drag.side == side) {
            return drag.width;
        }
        let prefs = crate::ui::theme::prefs(cx);
        let kept = match side {
            Side::Left => prefs.sidebar_width,
            Side::Right => prefs.side_panel_width,
        };
        clamp(side, kept, window)
    }

    pub fn edge_dragging(&self) -> bool {
        self.edge_drag.is_some()
    }

    /// The pointer moved while an edge is held: the column follows it, short of taking
    /// the chat's room.
    pub fn drag_edge(&mut self, event: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        let Some(side) = self.edge_drag.as_ref().map(|drag| drag.side) else {
            return;
        };
        // Released outside the window, the button is up without a word: stop here.
        if event.pressed_button != Some(MouseButton::Left) {
            self.drop_edge(cx);
            return;
        }
        let other = match side {
            Side::Left if self.side_panel_shown() => {
                self.column_width(Side::Right, window, cx) + crate::plugins::right_width(self)
            }
            Side::Left => crate::plugins::right_width(self),
            Side::Right if !(self.left_hidden || self.quiet) => {
                self.column_width(Side::Left, window, cx)
            }
            Side::Right => 0.,
        };
        let room = window.viewport_size().width.as_f32() - rail::width(self) - other - CHAT_MIN;
        let Some(drag) = self.edge_drag.as_mut() else {
            return;
        };
        let moved = (event.position.x - drag.from).as_f32();
        let wanted = match side {
            Side::Left => drag.start + moved,
            Side::Right => drag.start - moved,
        };
        drag.width = clamp(side, wanted.min(room), window);
        cx.notify();
    }

    /// The edge let go: the width it reached is kept.
    pub fn drop_edge(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.edge_drag.take() else {
            return;
        };
        crate::ui::theme::change(cx, |prefs| match drag.side {
            Side::Left => prefs.sidebar_width = drag.width,
            Side::Right => prefs.side_panel_width = drag.width,
        });
        cx.notify();
    }
}
