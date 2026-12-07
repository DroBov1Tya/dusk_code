//! The effort slider: a thick track with a mark for each level and a round thumb.
//!
//! The thumb follows the pointer while it is dragged and is drawn toward a mark as it
//! nears one (`magnet`); released, it settles on the nearest mark on the theme's control
//! spring, and the fill runs with it. A click on the track sends it to the mark there on
//! the same spring, and the arrow keys step it. Its place is one spring value
//! (`base::spring`, as the side columns' widths), so it stands still when the system asks
//! for less motion, and nothing but the thumb, the fill and the marks' colours changes
//! between two frames: the menu around it is laid out the same.

use dusk_protocol::model::Effort;
use gpui_kit::{base::spring, component::ActiveTheme, prelude::FluentBuilder, *};

use crate::{ui::motion, workspace::Workspace};

/// The track's height, and the thumb's size at rest and while held.
const TRACK: f32 = 28.;
const THUMB: f32 = 32.;
const HELD: f32 = 36.;
/// The room the slider takes: the held thumb's, so holding it moves nothing around it.
pub const HEIGHT: f32 = HELD;
/// The first and the last mark stand this far inside the track's ends.
const INSET: f32 = TRACK / 2.;
const MARK: f32 = 5.;
/// The share of the way between two marks, on each side of one, where it draws the thumb.
const REACH: f32 = 0.36;
/// The pointer moved this far with the button down: a drag, not a click.
const SLOP: f32 = 3.;

/// The slider held: where its thumb stands along the track, from 0 to 1.
pub struct Drag {
    at: f32,
    /// The pointer's x when the button went down.
    from: Pixels,
    /// It moved since: the thumb follows it at once instead of travelling.
    moved: bool,
}

/// Where the mark `index` of `count` stands along the track, from 0 to 1.
pub fn stop(index: usize, count: usize) -> f32 {
    if count < 2 {
        return 0.;
    }
    index.min(count - 1) as f32 / (count - 1) as f32
}

/// The mark nearest to `at`.
pub fn nearest(at: f32, count: usize) -> usize {
    if count < 2 {
        return 0;
    }
    (at.clamp(0., 1.) * (count - 1) as f32).round() as usize
}

/// Where the thumb stands with the pointer at `at`: within reach of a mark it is drawn
/// toward it, the more the nearer, so it slows over a mark and lets go again further
/// out. It never jumps and never turns back: the pull only bends the way.
pub fn magnet(at: f32, count: usize) -> f32 {
    let at = at.clamp(0., 1.);
    if count < 2 {
        return 0.;
    }
    let mark = stop(nearest(at, count), count);
    let reach = REACH / (count - 1) as f32;
    let off = at - mark;
    if off.abs() >= reach {
        return at;
    }
    mark + off.signum() * reach * (off.abs() / reach).powi(2)
}

/// The slider over `levels`, the thumb on `chosen` (none: no level is set, so it shows no
/// thumb until one is picked), `width` wide.
pub fn render(
    ws: &Workspace,
    levels: &[Effort],
    chosen: Option<usize>,
    width: f32,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (bar, ring) = (theme.slider_bar, theme.ring);
    // The thumb is the lightest thing on the track in either mode: the ink of a dark
    // theme, the paper of a light one.
    let knob = if theme.mode.is_dark() {
        theme.foreground
    } else {
        theme.background
    };
    let (rail, quiet, on_bar) = (
        theme.foreground.opacity(0.1),
        theme.muted_foreground,
        theme.primary_foreground,
    );
    let count = levels.len();
    let run = width - 2. * INSET;
    let place = |at: f32| INSET + at * run;
    let drag = ws.effort_drag.as_ref();
    let held = drag.is_some();
    let at = drag
        .map(|drag| drag.at)
        .or(chosen.map(|index| stop(index, count)));
    // One value moves the thumb and the fill. A held thumb that moved follows the
    // pointer at once; else it travels, to a click's mark or to rest.
    let travel = !drag.is_some_and(|drag| drag.moved);
    let policy = theme
        .motion_tokens()
        .spring_control
        .with_epsilon(0.1)
        .with_travel(travel);
    let x = spring("effort-thumb", px(at.map_or(0., place)), policy, window, cx).as_f32();
    let there = motion::toward(
        "effort-thumb-there",
        if at.is_some() { 1. } else { 0. },
        motion::HOVER_OUT,
        window,
        cx,
    );
    let size = motion::toward(
        "effort-thumb-size",
        if held { HELD } else { THUMB },
        motion::HOVER_OUT,
        window,
        cx,
    );
    let middle = HEIGHT / 2.;
    let marks = (0..count).map(|index| {
        let mark = place(stop(index, count));
        div()
            .absolute()
            .left(px(mark - MARK / 2.))
            .top(px(middle - MARK / 2.))
            .size(px(MARK))
            .rounded_full()
            .bg(if mark < x {
                on_bar.opacity(0.55)
            } else {
                quiet.opacity(0.6)
            })
    });
    let halo = |strength: f32, spread: f32| BoxShadow {
        color: bar.opacity(strength),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(spread),
        inset: false,
    };
    let lift = BoxShadow {
        color: gpui_kit::black().opacity(0.28),
        offset: point(px(0.), px(1.)),
        blur_radius: px(4.),
        spread_radius: px(0.),
        inset: false,
    };
    let thumb = div()
        .absolute()
        .left(px(x - size / 2.))
        .top(px(middle - size / 2.))
        .size(px(size))
        .rounded_full()
        .bg(knob)
        .opacity(there)
        .shadow(if held {
            vec![lift.clone(), halo(0.3, 4.)]
        } else {
            vec![lift.clone()]
        })
        .when(!held, |thumb| {
            thumb.group_hover("effort-slider", move |thumb| {
                thumb.shadow(vec![lift, halo(0.22, 3.)])
            })
        });
    let keys = {
        let levels = levels.to_vec();
        cx.listener(move |ws, event: &KeyDownEvent, _, cx| {
            if event.keystroke.modifiers.modified() {
                return;
            }
            let last = levels.len() as isize;
            let by = match event.keystroke.key.as_str() {
                "left" | "down" => -1,
                "right" | "up" => 1,
                "home" => -last,
                "end" => last,
                _ => return,
            };
            cx.stop_propagation();
            ws.step_effort(&levels, by, cx);
        })
    };
    div()
        .id("effort-slider")
        .group("effort-slider")
        .relative()
        .w(px(width))
        .h(px(HEIGHT))
        .flex_none()
        .rounded_full()
        // The ring of the keyboard's place: a border always there and clear until then.
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .focus_visible(move |slider| slider.border_color(ring))
        .role(Role::Slider)
        .aria_label("Effort")
        .track_focus(&ws.effort_focus)
        .tab_stop(true)
        .tab_index(0)
        .key_context("Row")
        .on_key_down(keys)
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(middle - TRACK / 2.))
                .h(px(TRACK))
                .rounded_full()
                .bg(rail),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(middle - TRACK / 2.))
                .h(px(TRACK))
                .w(px(x.max(0.)))
                .rounded_l_full()
                .bg(bar)
                .opacity(there),
        )
        .children(marks)
        .child(thumb)
        .child(pointer(levels.len(), run, cx))
}

/// The slider's ear for the pointer, laid over all of it: a press takes hold, the window
/// then follows the pointer wherever it goes, and the release lets go.
fn pointer(count: usize, run: f32, cx: &mut Context<Workspace>) -> impl IntoElement + use<> {
    let workspace = cx.weak_entity();
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
            let along = move |position: Point<Pixels>| {
                (((position.x - bounds.left()).as_f32() - INSET) / run.max(1.)).clamp(0., 1.)
            };
            window.on_mouse_event({
                let workspace = workspace.clone();
                move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble
                        || event.button != MouseButton::Left
                        || !hitbox.is_hovered(window)
                    {
                        return;
                    }
                    let _ = workspace.update(cx, |ws, cx| {
                        // A click goes straight to the mark there; the thumb follows the
                        // pointer only once it moves.
                        ws.effort_drag = Some(Drag {
                            at: stop(nearest(along(event.position), count), count),
                            from: event.position.x,
                            moved: false,
                        });
                        window.focus(&ws.effort_focus, cx);
                        cx.notify();
                    });
                }
            });
            window.on_mouse_event({
                let workspace = workspace.clone();
                move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let _ = workspace.update(cx, |ws, cx| {
                        let Some(drag) = ws.effort_drag.as_mut() else {
                            return;
                        };
                        // Released outside the window, the button is up without a word.
                        if event.pressed_button != Some(MouseButton::Left) {
                            ws.drop_effort(cx);
                            return;
                        }
                        drag.moved |= (event.position.x - drag.from).abs() > px(SLOP);
                        if drag.moved {
                            drag.at = magnet(along(event.position), count);
                            cx.notify();
                        }
                    });
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let _ = workspace.update(cx, |ws, cx| ws.drop_effort(cx));
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

impl Workspace {
    /// The level under the held thumb, the one a release now would pick.
    pub(super) fn held_effort(&self, levels: &[Effort]) -> Option<Effort> {
        let drag = self.effort_drag.as_ref()?;
        levels.get(nearest(drag.at, levels.len())).copied()
    }

    /// The thumb was let go: the nearest mark is the level.
    fn drop_effort(&mut self, cx: &mut Context<Self>) {
        let levels = self.effort_levels();
        if let Some(level) = self.held_effort(levels) {
            self.pick_effort(Some(level), cx);
        }
        self.effort_drag = None;
        cx.notify();
    }

    /// An arrow key: `by` marks up or down from the level shown, kept within the ends.
    fn step_effort(&mut self, levels: &[Effort], by: isize, cx: &mut Context<Self>) {
        if levels.is_empty() {
            return;
        }
        let last = levels.len() as isize - 1;
        // With no level set the thumb is off the track, below the first mark.
        let from = super::efforts::mark(self.shown_effort(), levels).map_or(-1, |at| at as isize);
        self.pick_effort(Some(levels[(from + by).clamp(0, last) as usize]), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{REACH, magnet, nearest, stop};

    #[test]
    fn marks_are_spread_evenly_from_end_to_end() {
        assert_eq!(stop(0, 5), 0.);
        assert_eq!(stop(2, 5), 0.5);
        assert_eq!(stop(4, 5), 1.);
        // Past the last mark is the last mark; one mark alone stands at the start.
        assert_eq!(stop(9, 5), 1.);
        assert_eq!(stop(0, 1), 0.);
        assert_eq!(nearest(0.12, 5), 0);
        assert_eq!(nearest(0.13, 5), 1);
        assert_eq!(nearest(1.4, 5), 4);
        assert_eq!(nearest(0.7, 1), 0);
    }

    #[test]
    fn the_thumb_is_drawn_to_a_mark_and_never_turns_back() {
        let count = 5;
        // On a mark it stands on it; out of reach it is where the pointer is.
        for index in 0..count {
            let mark = stop(index, count);
            assert!((magnet(mark, count) - mark).abs() < 1e-6);
        }
        assert_eq!(magnet(0.125, count), 0.125);
        // Within reach it is nearer the mark than the pointer is, on either side.
        let reach = REACH / (count - 1) as f32;
        for off in [reach * 0.25, reach * 0.5, reach * 0.9] {
            assert!((magnet(0.5 + off, count) - 0.5) < off);
            assert!((0.5 - magnet(0.5 - off, count)) < off);
            assert!(magnet(0.5 + off, count) > 0.5 && magnet(0.5 - off, count) < 0.5);
        }
        // The pull bends the way and never breaks it.
        let mut last = 0.;
        for step in 0..=1000 {
            let now = magnet(step as f32 / 1000., count);
            assert!(now >= last, "the thumb never goes back");
            assert!(now - last < 0.01, "and never jumps");
            last = now;
        }
        assert_eq!(magnet(-1., count), 0.);
        assert_eq!(magnet(2., count), 1.);
    }
}
