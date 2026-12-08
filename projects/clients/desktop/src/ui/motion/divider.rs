//! The drag edges between panels light and take the pointer only after it has rested on
//! them for `DIVIDER_HOVER_DELAY`, so sweeping across a window does not flash them or
//! start a resize by a stray press.
//!
//! `Intent` is the arm and disarm rule on its own, given the time. `watch` keeps one per
//! edge in the window's state and `Watch::bind` dresses the edge: the resize cursor only
//! while armed, the glow faded in over `DIVIDER_FADE`, and the press ignored until then.

use std::time::Instant;

use gpui_kit::*;

use crate::ui::motion::{self, DIVIDER_FADE, DIVIDER_HOVER_DELAY};

/// Where the pointer has been on an edge. An edge is armed once the pointer has stayed on
/// it for `DIVIDER_HOVER_DELAY`, and a drag keeps it armed wherever the pointer goes.
#[derive(Clone, Copy, Default)]
pub struct Intent {
    since: Option<Instant>,
}

impl Intent {
    /// The pointer came onto the edge. Already there, the time it has rested is kept.
    pub fn enter(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    /// The pointer left the edge: the wait starts from nothing next time.
    pub fn leave(&mut self) {
        self.since = None;
    }

    /// Whether the edge answers now: the pointer has rested on it long enough, or a drag
    /// that began on it is still held.
    pub fn armed(&self, now: Instant, dragging: bool) -> bool {
        dragging
            || self
                .since
                .is_some_and(|since| now.duration_since(since) >= DIVIDER_HOVER_DELAY)
    }

    /// The pointer is on the edge but not yet armed: frames are needed to see it arm.
    fn waiting(&self, now: Instant) -> bool {
        self.since.is_some() && !self.armed(now, false)
    }
}

/// One edge's state for this frame.
#[derive(Clone)]
pub struct Watch {
    state: Entity<Intent>,
    /// The edge is armed this frame.
    pub armed: bool,
    /// How lit the edge is, from 0 to 1: the fade toward `armed`.
    pub glow: f32,
}

/// Looks after the edge `id`. `dragging` is whether a drag that began on it is held.
pub fn watch(id: &'static str, dragging: bool, window: &mut Window, cx: &mut App) -> Watch {
    let state = window.use_keyed_state(
        ElementId::NamedChild(std::sync::Arc::new(id.into()), "intent".into()),
        cx,
        |_, _| Intent::default(),
    );
    let now = Instant::now();
    let intent = *state.read(cx);
    if intent.waiting(now) {
        window.request_animation_frame();
    }
    let armed = intent.armed(now, dragging);
    let glow = motion::toward(
        ElementId::NamedChild(std::sync::Arc::new(id.into()), "glow".into()),
        if armed { 1f32 } else { 0. },
        DIVIDER_FADE,
        window,
        cx,
    );
    Watch { state, armed, glow }
}

impl Watch {
    /// Whether the edge is armed as a press arrives (a drag is not held yet).
    pub fn pressable(&self, cx: &App) -> bool {
        self.state.read(cx).armed(Instant::now(), false)
    }

    /// The lit line along a horizontal edge, for the edge to hold as its child.
    pub fn row_line(&self, accent: Hsla) -> Div {
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(2.))
            .bg(accent.opacity(0.6 * self.glow))
    }

    /// Follows the pointer on `edge` and gives it the resize cursor while armed: across
    /// (`col`) or down (`row`) the window.
    pub fn bind(&self, edge: Stateful<Div>, col: bool) -> Stateful<Div> {
        let state = self.state.clone();
        let edge = edge.on_hover(move |hovered, _, cx| {
            state.update(cx, |intent, cx| {
                if *hovered {
                    intent.enter(Instant::now());
                } else {
                    intent.leave();
                }
                cx.notify();
            });
        });
        match (self.armed, col) {
            (true, true) => edge.cursor_col_resize(),
            (true, false) => edge.cursor_row_resize(),
            (false, _) => edge,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Intent;
    use std::time::{Duration, Instant};

    fn after(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    #[test]
    fn a_sweep_across_never_arms() {
        let t0 = Instant::now();
        let mut intent = Intent::default();
        intent.enter(t0);
        assert!(!intent.armed(after(t0, 399), false));
        intent.leave();
        assert!(!intent.armed(after(t0, 1000), false));
    }

    #[test]
    fn resting_for_the_delay_arms() {
        let t0 = Instant::now();
        let mut intent = Intent::default();
        intent.enter(t0);
        assert!(!intent.armed(after(t0, 100), false));
        assert!(intent.armed(after(t0, 400), false));
        // Moving about on the edge does not restart the wait.
        intent.enter(after(t0, 450));
        assert!(intent.armed(after(t0, 500), false));
    }

    #[test]
    fn a_press_before_it_is_armed_starts_nothing() {
        let t0 = Instant::now();
        let mut intent = Intent::default();
        intent.enter(t0);
        assert!(!intent.armed(after(t0, 200), false));
    }

    #[test]
    fn leaving_and_coming_back_waits_again() {
        let t0 = Instant::now();
        let mut intent = Intent::default();
        intent.enter(t0);
        intent.leave();
        intent.enter(after(t0, 380));
        assert!(!intent.armed(after(t0, 500), false));
        assert!(intent.armed(after(t0, 780), false));
    }

    #[test]
    fn a_drag_stays_armed_after_the_pointer_leaves_and_ends_disarmed() {
        let t0 = Instant::now();
        let mut intent = Intent::default();
        intent.enter(t0);
        let held = after(t0, 500);
        assert!(intent.armed(held, true));
        intent.leave();
        assert!(intent.armed(after(t0, 900), true));
        // The drag is over and the pointer is elsewhere.
        assert!(!intent.armed(after(t0, 901), false));
    }
}
