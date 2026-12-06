//! Rows above the reader drawn once out of sight, in idle frames, before they scroll in.
//!
//! The first draw of a row is its dear one: its words are parsed, its code highlighted and
//! its lines shaped, and the text view keeps all three for the frames after. In a long
//! chat opened at its end every row above was never drawn, so scrolling up paid that on
//! the frame a row came into sight, and a long answer with code took a frame or several.
//! Drawn here a few at a time, under a budget per frame, the rows come in already made.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use gpui_kit::*;

use super::Row;
use crate::workspace::Workspace;

/// How long one frame may spend on rows not in sight. A frame of a 120 Hz screen lasts
/// 8.3 ms, and a scroll's own frame takes about 2 ms of it.
const BUDGET: Duration = Duration::from_millis(3);

/// How far above the reader rows are drawn ahead, in heights of the list.
const AHEAD: f32 = 4.;

/// The rows of the shown chat already drawn here, by their height, at the width they were
/// drawn for.
#[derive(Default)]
pub struct Warm {
    chat: Option<String>,
    width: Pixels,
    drawn: HashMap<Row, Pixels>,
}

impl Warm {
    /// Rows drawn for another chat or width are made again: their lines wrap otherwise.
    fn keep(&mut self, chat: &str, width: Pixels) {
        if self.chat.as_deref() != Some(chat) || self.width != width {
            self.chat = Some(chat.to_owned());
            self.width = width;
            self.drawn.clear();
        }
    }
}

/// An element over the list that draws nothing: in its prepaint it lays out the rows
/// above the list's top that were never drawn, and asks for another frame while any are
/// left within reach.
pub fn element(cx: &mut Context<Workspace>) -> impl IntoElement {
    let workspace = cx.entity();
    canvas(
        move |bounds, window, cx| warm(&workspace, bounds, window, cx),
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

fn warm(workspace: &Entity<Workspace>, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let started = Instant::now();
    let width = bounds.size.width;
    let reach = bounds.size.height * AHEAD;
    let space = size(AvailableSpace::Definite(width), AvailableSpace::MinContent);
    // Out of the window and under an empty mask, so nothing drawn here takes the pointer.
    let away = point(px(-100_000.), px(-100_000.));
    let mask = ContentMask {
        bounds: Bounds::new(away, size(px(0.), px(0.))),
    };
    let top = workspace.update(cx, |ws, _| {
        let shown = ws.shown.clone()?;
        ws.warm.keep(&shown, width);
        Some(ws.list.logical_scroll_top().item_ix.min(ws.rows.len()))
    });
    let mut above = px(0.);
    for ix in (0..top.unwrap_or(0)).rev() {
        if above >= reach {
            return;
        }
        let (row, drawn) = workspace.update(cx, |ws, _| {
            let row = ws.rows[ix];
            (row, ws.warm.drawn.get(&row).copied())
        });
        if let Some(height) = drawn {
            above += height;
            continue;
        }
        if started.elapsed() >= BUDGET {
            window.request_animation_frame();
            return;
        }
        let mut element = workspace.update(cx, |ws, cx| ws.transcript_row(ix, cx));
        let height = window.with_content_mask(Some(mask), |window| {
            let height = element.layout_as_root(space, window, cx).height;
            window.with_absolute_element_offset(away, |window| element.prepaint(window, cx));
            height
        });
        above += height;
        workspace.update(cx, |ws, _| ws.warm.drawn.insert(row, height));
    }
}
