//! The motion language. Motion answers what a person did or shows what just arrived: it
//! is played once, eased, and nothing runs while the window is idle.
//!
//! - Under the pointer (`hover`): a row's fill and the chosen row's fill fade at an even
//!   pace, in over `HOVER_IN`, out over `HOVER_OUT`. In is the shorter, so a row is lit
//!   before the eye asks; out trails, so a pointer crossing a list leaves a soft wake
//!   instead of a flicker. A press answers on the frame it comes, stands at least
//!   `PRESS_HOLD` and lets go eased over `PRESS_RELEASE` (`press`).
//! - Entering (a menu, a note, a window): fades in and rises its last pixels on
//!   `ease_out_quint`, nearly there in the first third, then a long soft stop.
//! - Leaving (`linger`): back the way it came, a third shorter, on `ease_away`, which
//!   starts to fade on the first frame. What leaves takes no clicks, and what opens
//!   meanwhile turns it round from where it stands.
//! - Arriving in a list (`arrive`): fades in and rises 4 px, a batch all together. No
//!   stagger: rows and blocks come one at a time anyway. Removed (`REMOVE`): fades where
//!   it stands, then the list closes over it.
//! - Following a value (`toward`): a gauge runs to its new share; a column follows its
//!   requested width and can turn around before settling.
//! - A finished turn's way (`TURN_FOLD`): its height runs to its one line as what it held
//!   fades, the line coming in at the end; opened, the other way round.
//! - Places: a page fades in over the last (`enter`), a page of a row slides (`slide`),
//!   a moved row settles (`SETTLE`), a scroll to the newest message glides (`GLIDE`).
//!
//! Never moving: text being streamed, the caret, a focus ring, what the keyboard
//! selects, the layout around something that fades (offsets are relative), the theme.
//! Nothing scales (gpui cannot) and nothing bounces.
//!
//! Distance: 4 px for what is small (a menu, a note, a row), 6 for a fold, 8 for a window,
//! 24 for a page turned sideways. Opacity runs the whole way with the travel; only a shade
//! stops short of opaque. Two things move at once only as one answer to one act: a window
//! with its shade, a menu leaving as a window enters. What answers a click is there within
//! 200 ms and has settled within 300.
//!
//! Every transition is driven per display frame from a start time, so it reads the same at
//! 60 and 120 Hz, and asks for frames only until it settles. When the system asks for less
//! motion, and in the screenshot tool, everything stands at its end.

pub mod divider;
pub mod hover;
pub mod looping;
pub mod press;

use std::time::{Duration, Instant};

use gpui_kit::{
    base::motion::{self, Presence, Transition},
    *,
};

/// Colour coming up under the pointer.
pub const HOVER_IN: Duration = Duration::from_millis(60);
/// Colour going when the pointer has left, and the chosen row's fill moving to another.
pub const HOVER_OUT: Duration = Duration::from_millis(100);
/// A link in the text lights and goes out over this, each way: softer than a row, as it
/// is read more than aimed at.
pub const LINK_HOVER: Duration = Duration::from_millis(140);
/// How long the pointer rests on a drag edge before it lights and answers, so sweeping
/// across the window does not flash it or start a resize.
pub const DIVIDER_HOVER_DELAY: Duration = Duration::from_millis(400);
/// An armed drag edge lighting, and going out when the pointer has left.
pub const DIVIDER_FADE: Duration = Duration::from_millis(120);
/// A menu, a popup or a note appearing.
pub const OPEN: Duration = Duration::from_millis(160);
/// A menu, a popup or a note going.
pub const CLOSE: Duration = Duration::from_millis(110);
/// A window over the page appearing with its shade: larger, so a little longer.
pub const OPEN_WINDOW: Duration = Duration::from_millis(200);
/// A window over the page going.
pub const CLOSE_WINDOW: Duration = Duration::from_millis(140);
/// A fold opening.
pub const UNFOLD: Duration = Duration::from_millis(180);
/// A finished turn's way folding into its one line, or opening from it: a taller fold, so
/// longer, and still settled within 300 ms.
pub const TURN_FOLD: Duration = Duration::from_millis(300);
/// Something taken out of a list fading before the list closes over it.
pub const REMOVE: Duration = Duration::from_millis(160);
/// The longest a scroll to the newest message glides before it is simply there.
pub const GLIDE: Duration = Duration::from_millis(280);
/// How far what is small rises as it enters, and sinks as it leaves.
pub const RISE: f32 = 4.;
/// The same for a window over the page.
pub const RISE_WINDOW: f32 = 8.;

/// A value catching up with a new one: a gauge, a count.
pub const FOLLOW: Duration = Duration::from_millis(220);
/// A page taking the place of another.
pub const SWITCH: Duration = Duration::from_millis(180);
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

/// For what fades out where it stands: it starts to go on the first frame, so the act
/// that closed it is answered at once, and the stop is soft but short. Nothing here
/// eases in: a fade that gathers speed seems to wait before it answers.
pub fn ease_away(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(2)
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
    // Keep the stored value in sync while reduced motion is on, so enabling
    // animation again cannot replay a change that is already on screen.
    let length = if still(cx) { Duration::ZERO } else { length };
    let id: ElementId = id.into();
    motion::transition(
        id,
        target,
        motion::Transition::new(length).ease(ease_out),
        window,
        cx,
    )
}

/// What `linger` says to draw this frame.
pub struct Shown<T> {
    /// What is open, or what was while it goes.
    pub value: T,
    /// How much of it is there, from 0 to 1.
    pub t: f32,
    /// It was closed and is on its way out: draw it, but let nothing in it be pressed.
    pub leaving: bool,
}

/// Keeps what closed in sight while it leaves. `live` is what is open now; when it turns
/// to `None` the last value comes back for `leave` more, fading, and then nothing does.
/// It enters over `enter` (zero where the caller plays its own entrance). Opened again
/// while it leaves, it turns round from where it stands. gpui keeps no element after its
/// state is gone, so this keeps the state: call it every frame, open or not.
pub fn linger<T>(
    id: impl Into<ElementId>,
    live: Option<T>,
    (enter, leave): (Duration, Duration),
    window: &mut Window,
    cx: &mut App,
) -> Option<Shown<T>>
where
    T: Clone + PartialEq + 'static,
{
    let id: ElementId = id.into();
    let kept = window.use_keyed_state(
        ElementId::NamedChild(std::sync::Arc::new(id.clone()), "kept".into()),
        cx,
        |_, _| None::<T>,
    );
    // Written only when it changes: a write draws the view once more.
    if live.is_some() && *kept.read(cx) != live {
        kept.update(cx, |kept, _| *kept = live.clone());
    }
    let present = live.is_some();
    let value = live.or_else(|| kept.read(cx).clone())?;
    let (length, curve): (_, fn(f32) -> f32) = if present {
        (enter, ease_out_quint)
    } else {
        (leave, ease_away)
    };
    let length = if still(cx) { Duration::ZERO } else { length };
    let sample = Presence::new(id, present)
        .transition(Transition::new(length).ease(curve))
        .sample(window, cx);
    if !sample.should_render() {
        kept.update(cx, |kept, _| *kept = None);
        return None;
    }
    Some(Shown {
        value,
        t: sample.progress.clamp(0., 1.),
        leaving: !present,
    })
}

impl<T> Shown<T> {
    /// Dresses a popup as it stands this frame: faded, `rise` px short of its place, and
    /// while it leaves under a cover that takes the mouse, so a click cannot press what
    /// is already closed.
    pub fn dress<E>(&self, popup: E, rise: f32) -> E
    where
        E: Styled + ParentElement,
    {
        let popup = popup.opacity(self.t).mt(px((1. - self.t) * rise));
        if self.leaving {
            popup.child(div().absolute().inset_0().occlude())
        } else {
            popup
        }
    }
}

/// A new page is legible on its first frame. The offset changes its painted position
/// without resizing it or replacing its stateful children.
pub fn enter(page: Div, since: Option<Instant>, window: &Window, cx: &App) -> Div {
    match since.and_then(|at| progress(at, SWITCH, window, cx)) {
        Some(t) => page
            .relative()
            .top(px(6. * (1. - t)))
            .opacity(0.78 + 0.22 * t),
        None => page,
    }
}

/// A page turned sideways: it fades in and slides the last 24 px from the side it lies
/// on, `toward` 1 from the right, -1 from the left. As with `enter`, the old page is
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
    use super::{ease_away, ease_in_out, ease_out, ease_out_quint};

    #[test]
    fn curves_run_from_rest_to_rest_and_never_back() {
        for curve in [ease_out, ease_out_quint, ease_in_out, ease_away] {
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
    fn what_enters_and_what_leaves_both_lead() {
        for t in [0.1, 0.3, 0.5, 0.7, 0.9] {
            // The steeper the curve, the sooner the answer: a menu, a row, a fade out.
            assert!(ease_out_quint(t) > ease_out(t));
            assert!(ease_out(t) > ease_away(t));
            assert!(ease_away(t) > t);
        }
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-6);
        assert!(ease_in_out(0.25) < 0.25 && ease_in_out(0.75) > 0.75);
    }
}
