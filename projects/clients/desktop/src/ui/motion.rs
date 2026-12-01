//! Motion that answers what a person did or what just arrived: short, eased, played once
//! and never while idle. Everything here is driven per display frame from a start time,
//! so it reads the same at 60 and 120 Hz, and asks for frames only while it moves.
//!
//! Entering eases out (fast at first, soft at the stop); leaving eases in (it gathers
//! speed and is gone). A oneshot plays when an element with its ID first appears; a new
//! ID plays it again. When the system asks for less motion, and in the screenshot tool,
//! everything stands at its end.

use std::time::{Duration, Instant};

use gpui_kit::{base::motion, *};

/// A value catching up with a new one: a gauge, a count.
pub const FOLLOW: Duration = Duration::from_millis(220);
/// A page taking the place of another.
pub const SWITCH: Duration = Duration::from_millis(150);
/// A message or a block arriving in the chat.
pub const ARRIVE: Duration = Duration::from_millis(200);
/// A moved row settling into its new place.
pub const SETTLE: Duration = Duration::from_millis(220);
/// One of a row of pages turned sideways.
pub const SLIDE: Duration = Duration::from_millis(180);

/// Fast at first, gentle at the end: the eye sees the answer at once and the stop is soft.
pub fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

/// As `ease_out`, steeper: a menu or a fold that must be there the moment it is asked for.
pub fn ease_out_quint(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(5)
}

/// Slow at first, then away: for what leaves, so its last frames do not linger.
pub fn ease_in(t: f32) -> f32 {
    t.clamp(0., 1.).powi(3)
}

/// Soft at both ends: for a move between two resting places.
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    if t < 0.5 {
        4. * t * t * t
    } else {
        1. - (-2. * t + 2.).powi(3) / 2.
    }
}

/// Whether motion stands at its end: the system asks for less of it, or the screenshot
/// tool needs the same picture every time.
pub fn still(cx: &App) -> bool {
    cfg!(feature = "screenshot") || cx.reduce_motion()
}

/// A oneshot of `length` on `curve`. In the screenshot tool the curve is at its end from
/// the first frame, so a picture never catches it half way.
pub fn once(length: Duration, curve: fn(f32) -> f32) -> Animation {
    let animation = Animation::new(length);
    if cfg!(feature = "screenshot") {
        animation.with_easing(|_| 1.)
    } else {
        animation.with_easing(curve)
    }
}

/// `target` reached over `length` from wherever the value under `id` stood when it
/// changed, eased out; frames are asked for only while it moves. The first value seen
/// under an `id` is taken at once, so a new chat's gauge does not climb from nothing.
pub fn toward<T>(
    id: impl Into<ElementId>,
    target: T,
    length: Duration,
    window: &mut Window,
    cx: &mut App,
) -> T
where
    T: motion::Interpolate + PartialEq + 'static,
{
    if still(cx) {
        return target;
    }
    let id: ElementId = id.into();
    motion::transition(
        id,
        target,
        motion::Transition::new(length).ease(ease_out),
        window,
        cx,
    )
}

/// A page that fades in over the one it replaced. gpui keeps no element after it is
/// gone, so the old page cannot fade out under it; at 150 ms that reads as a cross-fade.
pub fn switch<E>(id: impl Into<ElementId>, page: E) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    page.with_animation(id, once(SWITCH, ease_out), |page, t| page.opacity(t))
}

/// A page turned sideways: it fades in and slides the last 24 px from the side it lies
/// on, `toward` 1 from the right, -1 from the left. As with `switch`, the old page is
/// already gone, so a short slide reads as the row moving.
pub fn slide<E>(id: impl Into<ElementId>, page: E, toward: isize) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    let from = 24. * toward.signum() as f32;
    page.with_animation(id, once(SLIDE, ease_out), move |page, t| {
        page.opacity(t).relative().left(px((1. - t) * from))
    })
}

/// Something new in a list, first drawn at `since`: it fades in and rises the last 4 px.
/// A relative offset, so the rows around it do not move while it plays. A list drops a
/// row scrolled out of sight and builds it again later; by then `since` is old and the
/// row stands still, so scrolling never replays it.
pub fn arrive<E>(id: impl Into<ElementId>, row: E, since: Instant) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    let fresh = since.elapsed() < ARRIVE;
    row.with_animation(id, once(ARRIVE, ease_out), move |row, t| {
        let t = if fresh { t } else { 1. };
        row.opacity(t).relative().top(px((1. - t) * 4.))
    })
}

/// How far a motion that began at `since` has come, eased, while it runs: the next frame
/// is asked for. `None` once it is done or when motion stands still, so a still element
/// costs nothing. For an element that must keep its place in the tree, where a wrapper
/// with a new ID would lose its state.
pub fn progress(since: Instant, length: Duration, window: &Window, cx: &App) -> Option<f32> {
    let t = since.elapsed().as_secs_f32() / length.as_secs_f32();
    if still(cx) || t >= 1. {
        return None;
    }
    window.request_animation_frame();
    Some(ease_out(t))
}

#[cfg(test)]
mod tests {
    use super::{ease_in, ease_in_out, ease_out, ease_out_quint};

    #[test]
    fn curves_run_from_rest_to_rest_and_never_back() {
        for curve in [ease_out, ease_out_quint, ease_in, ease_in_out] {
            assert_eq!(curve(0.), 0.);
            assert!((curve(1.) - 1.).abs() < 1e-6);
            // Out of range is held at the ends, as a late frame asks past 1.
            assert_eq!(curve(-0.5), 0.);
            assert!((curve(1.5) - 1.).abs() < 1e-6);
            let mut last = 0.;
            for step in 1..=100 {
                let now = curve(step as f32 / 100.);
                assert!(now >= last, "a curve never goes back");
                last = now;
            }
        }
    }

    #[test]
    fn entering_leads_and_leaving_lags() {
        for t in [0.1, 0.3, 0.5, 0.7, 0.9] {
            assert!(ease_out(t) > t);
            assert!(ease_in(t) < t);
        }
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-6);
        assert!(ease_in_out(0.25) < 0.25 && ease_in_out(0.75) > 0.75);
    }
}
