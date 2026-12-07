//! The fill a row takes under the pointer and the fill of the chosen row, faded instead
//! of switched: in over `HOVER_IN`, out over `HOVER_OUT`.
//!
//! gpui decides a `hover` style while it paints, so a style cannot be eased from outside.
//! The fill is therefore an element of its own: the first child of the row, laid over the
//! whole of it and under everything else in it. It keeps how lit it is between frames,
//! asks for frames only while that changes, and draws nothing while the row is pressed,
//! so the row's own pressed look (`press`) shows at once.

use std::{
    cell::Cell,
    panic::Location,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::*;

use crate::ui::{
    looping,
    motion::{self, HOVER_IN, HOVER_OUT},
};

/// A fill for a row: `hover` while the pointer is on the row. Give it the row's corners
/// (`rounded_lg`) and add it before the row's other children.
pub fn wash(hover: Hsla) -> Wash {
    Wash {
        hover,
        chosen: None,
        pace: (HOVER_IN, HOVER_OUT),
        style: StyleRefinement::default(),
    }
    .absolute()
    .inset_0()
}

pub struct Wash {
    hover: Hsla,
    chosen: Option<Hsla>,
    /// The whole way in and the whole way out.
    pace: (Duration, Duration),
    style: StyleRefinement,
}

impl Wash {
    /// The fill the row keeps while it is the chosen one, under the pointer's. It fades
    /// in when the row is chosen and out when another is.
    pub fn chosen(mut self, fill: Option<Hsla>) -> Self {
        self.chosen = fill;
        self
    }

    /// Fades in and out over `whole` each way, for a fill on something read rather than
    /// a row aimed at, such as a link in the text, which lights more softly.
    pub fn paced(mut self, whole: Duration) -> Self {
        self.pace = (whole, whole);
        self
    }

    /// Covers the row's 1 px edge too, as the row's own background would: for a row that
    /// keeps a clear border for its focus ring.
    pub fn over_edge(self) -> Self {
        let out = px(-1.);
        self.top(out).bottom(out).left(out).right(out)
    }
}

impl Styled for Wash {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A level on its way from one value to another at an even pace.
#[derive(Clone, Copy)]
struct Fade {
    from: f32,
    to: f32,
    since: Instant,
}

impl Fade {
    fn resting(at: f32, now: Instant) -> Self {
        Self {
            from: at,
            to: at,
            since: now,
        }
    }

    /// Turns toward `to` from wherever it stands and says where that is now. `snap` puts
    /// it there at once.
    fn aim(&mut self, to: f32, snap: bool, now: Instant, pace: (Duration, Duration)) -> f32 {
        let at = paced(self.from, self.to, now.duration_since(self.since), pace);
        if snap {
            *self = Self::resting(to, now);
            return to;
        }
        if to != self.to {
            *self = Self {
                from: at,
                to,
                since: now,
            };
        }
        at
    }

    fn moving(&self, now: Instant, pace: (Duration, Duration)) -> bool {
        paced(self.from, self.to, now.duration_since(self.since), pace) != self.to
    }
}

/// Where a level that left `from` for `to` stands after `elapsed`: the whole way up takes
/// `HOVER_IN`, the whole way down `HOVER_OUT`, and a part of the way takes its part of
/// the time, so a turn half way is not slower than a full one.
#[cfg(test)]
fn level(from: f32, to: f32, elapsed: Duration) -> f32 {
    paced(from, to, elapsed, (HOVER_IN, HOVER_OUT))
}

/// `level` with the whole way in and out given.
fn paced(from: f32, to: f32, elapsed: Duration, (up, down): (Duration, Duration)) -> f32 {
    let whole = if to > from { up } else { down };
    let travel = elapsed.as_secs_f32() / whole.as_secs_f32();
    if travel >= (to - from).abs() {
        to
    } else {
        from + travel * (to - from).signum()
    }
}

struct State {
    hover: Fade,
    chosen: Fade,
    /// The chosen fill last given, kept to fade out with once the row is chosen no more.
    tint: Hsla,
    /// A mouse button went down on the row and is not up yet.
    pressed: Rc<Cell<bool>>,
}

/// Whether the pointer lights the row: as gpui's own `hover` decides it.
fn lit(hitbox: &Hitbox, window: &Window, cx: &App) -> bool {
    !cx.has_active_drag() && !window.last_input_was_touch() && hitbox.is_hovered(window)
}

impl IntoElement for Wash {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Wash {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        // One to a row, under the row's own ID.
        Some("wash".into())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.refine(&self.style);
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        _: &mut App,
    ) -> Self::PrepaintState {
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(id) = id else {
            return;
        };
        let hovered = lit(hitbox, window, cx);
        let (chosen, pace) = (self.chosen, self.pace);
        let now = Instant::now();
        let still = motion::still(cx);
        let on = |on: bool| if on { 1. } else { 0. };
        let (hover, tint, pressed, moving) =
            window.with_element_state(id, |state: Option<State>, _| {
                // Drawn for the first time it stands as it is: a menu opening under the
                // pointer has its row lit at once.
                let mut state = state.unwrap_or_else(|| State {
                    hover: Fade::resting(on(hovered), now),
                    chosen: Fade::resting(on(chosen.is_some()), now),
                    tint: chosen.unwrap_or_default(),
                    pressed: Rc::default(),
                });
                let held = state.pressed.get();
                let hover = state
                    .hover
                    .aim(on(hovered && !held), held || still, now, pace);
                let tint = state.chosen.aim(on(chosen.is_some()), still, now, pace);
                state.tint = chosen.unwrap_or(state.tint);
                let moving = state.hover.moving(now, pace) || state.chosen.moving(now, pace);
                let shown = (
                    self.hover.opacity(hover),
                    state.tint.opacity(tint),
                    state.pressed.clone(),
                    moving,
                );
                (shown, state)
            });

        if !pressed.get() {
            let mut style = Style::default();
            style.refine(&self.style);
            let corners = style
                .corner_radii
                .to_pixels(window.rem_size())
                .clamp_radii_for_quad_size(bounds.size);
            for color in [tint, hover] {
                if !color.is_transparent() {
                    window.paint_quad(fill(bounds, color).corner_radii(corners));
                }
            }
        }
        if moving {
            looping::ask_frame(window, cx);
        }

        let view = window.current_view();
        window.on_mouse_event({
            let hitbox = hitbox.clone();
            move |_: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && lit(&hitbox, window, cx) != hovered {
                    cx.notify(view);
                }
            }
        });
        // The same moments at which gpui gives and takes an element's pressed style.
        window.on_mouse_event({
            let (hitbox, pressed) = (hitbox.clone(), pressed.clone());
            move |_: &MouseDownEvent, phase, window, _| {
                if phase == DispatchPhase::Bubble
                    && !window.default_prevented()
                    && hitbox.is_hovered(window)
                {
                    pressed.set(true);
                    window.refresh();
                }
            }
        });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _| {
            if phase == DispatchPhase::Capture && pressed.replace(false) {
                window.refresh();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{HOVER_IN, HOVER_OUT, level};

    #[test]
    fn a_fill_comes_and_goes_at_an_even_pace_and_stops_at_its_end() {
        assert_eq!(level(0., 1., Duration::ZERO), 0.);
        assert!((level(0., 1., HOVER_IN / 2) - 0.5).abs() < 1e-3);
        assert_eq!(level(0., 1., HOVER_IN), 1.);
        assert_eq!(level(0., 1., HOVER_IN * 10), 1.);
        assert!((level(1., 0., HOVER_OUT / 4) - 0.75).abs() < 1e-3);
        assert_eq!(level(1., 0., HOVER_OUT), 0.);
        // At rest it stays where it is, however long.
        assert_eq!(level(1., 1., Duration::from_secs(60)), 1.);
    }

    #[test]
    fn a_turn_half_way_takes_half_the_time() {
        // Half lit and going out: gone after half of the way out, not after all of it.
        assert!(level(0.5, 0., HOVER_OUT / 2) < 1e-3);
        assert!((level(0.5, 0., HOVER_OUT / 4) - 0.25).abs() < 1e-3);
        assert!(level(0.5, 1., HOVER_IN / 2) > 1. - 1e-3);
    }
}
