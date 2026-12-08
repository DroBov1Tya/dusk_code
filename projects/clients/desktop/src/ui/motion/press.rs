//! How a control answers a press: its fill dips and its top edge sinks by one pixel, on
//! the frame the button goes down (`press`, `dent`); and every pressable control lets go
//! of that dent softly, after standing long enough to be seen however quick the click
//! (`Pulsed`, given by `on_press`).
//!
//! gpui cannot scale an element (only an svg takes a transform), so the answer is the dent,
//! not a shrink. The dent is a pair of inner shadows, so it follows any control's corners
//! and fill, the kit's buttons too. It costs nothing while idle: frames are asked for only
//! while a press lets go.

use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

use gpui_kit::{component::ActiveTheme, *};

/// The edge a pressed surface shows inside its top: the shadow of the rim it sank under,
/// in the theme's ink.
pub fn dent(cx: &App) -> Vec<BoxShadow> {
    let theme = cx.theme();
    let ink = if theme.mode.is_dark() {
        Hsla {
            l: 0.,
            ..theme.background
        }
    } else {
        theme.foreground
    };
    let dark = theme.mode.is_dark();
    let inside = |strength: f32, y: f32, blur: f32, spread: f32| BoxShadow {
        color: ink.opacity(strength),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: true,
    };
    vec![
        // A veil over the whole surface: an inner shadow spread past its middle, so the
        // dip is the same whatever the fill under it.
        inside(if dark { 0.22 } else { 0.05 }, 0., 0., VEIL),
        inside(if dark { 0.5 } else { 0.16 }, 1., 1., 0.),
    ]
}

/// A spread no surface here is half as wide as.
const VEIL: f32 = 4000.;

pub trait Press: StatefulInteractiveElement + Sized {
    /// While pressed the element takes `fill` and the dent. An element takes one pressed
    /// style, so this stands in the place of `active`.
    fn press(self, fill: impl Into<Fill>, cx: &App) -> Self {
        let (fill, dent) = (fill.into(), dent(cx));
        self.active(move |style| style.bg(fill).shadow(dent))
    }
}

impl<E: StatefulInteractiveElement + Sized> Press for E {}

/// However quick the click, a press stands this long before it lets go, so the eye sees
/// it answered.
pub const PRESS_HOLD: Duration = Duration::from_millis(90);
/// A press letting go: the dent fades back out over this, eased out.
pub const PRESS_RELEASE: Duration = Duration::from_millis(140);
/// A press whose release was never seen (the control went away under the pointer) lets
/// go after this.
const HELD_AT_MOST: Duration = Duration::from_secs(2);

/// What a press is told by: the control's id and the element's own.
type Key = (&'static str, ElementId);

#[derive(Clone)]
struct Pulse {
    down: Instant,
    up: Option<Instant>,
    dent: Vec<BoxShadow>,
}

impl Pulse {
    /// How deep the dent stands at `now`, from 1 to nothing; `None` once it is gone.
    fn level(&self, now: Instant) -> Option<f32> {
        let up = self.up.unwrap_or(self.down + HELD_AT_MOST);
        let from = up.max(self.down + PRESS_HOLD);
        if now < from {
            return Some(1.);
        }
        let t = now.duration_since(from).as_secs_f32() / PRESS_RELEASE.as_secs_f32();
        (t < 1.).then(|| 1. - super::ease_out(t))
    }

    /// Whether it lets go at `now`, so each frame draws it anew.
    fn releasing(&self, now: Instant) -> bool {
        let up = self.up.unwrap_or(self.down + HELD_AT_MOST);
        now >= up.max(self.down + PRESS_HOLD)
    }
}

thread_local! {
    /// The presses still in sight.
    static PULSES: RefCell<Vec<(Key, Pulse)>> = RefCell::default();
    /// Where and when the innermost control under a press took it: the controls around
    /// it see the same press after it and leave it be.
    static TAKEN: Cell<Option<(Point<Pixels>, Instant)>> = const { Cell::new(None) };
}

fn pulse(key: &Key) -> Option<Pulse> {
    PULSES.with(|pulses| {
        pulses
            .borrow()
            .iter()
            .find(|(at, _)| at == key)
            .map(|(_, pulse)| pulse.clone())
    })
}

fn pressed(key: Key, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    if super::still(cx) {
        return;
    }
    let now = Instant::now();
    if TAKEN
        .get()
        .is_some_and(|(point, when)| point == at && now - when < PRESS_HOLD)
    {
        return;
    }
    TAKEN.set(Some((at, now)));
    let new = Pulse {
        down: now,
        up: None,
        dent: dent(cx),
    };
    PULSES.with(|pulses| {
        let mut pulses = pulses.borrow_mut();
        let now = Instant::now();
        pulses.retain(|(at, pulse)| *at != key && pulse.level(now).is_some());
        pulses.push((key.clone(), new));
    });
    window.refresh();
    // The window draws only when asked: while the press lets go, each frame is asked for.
    window
        .spawn(cx, async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let Some(pulse) = pulse(&key).filter(|pulse| pulse.down == now) else {
                    break;
                };
                let at = Instant::now();
                let gone = pulse.level(at).is_none();
                if (pulse.releasing(at) || gone) && cx.update(|window, _| window.refresh()).is_err()
                {
                    break;
                }
                if gone {
                    PULSES.with(|pulses| pulses.borrow_mut().retain(|(at, _)| *at != key));
                    break;
                }
            }
        })
        .detach();
}

fn released(key: &Key, window: &mut Window) {
    let now = Instant::now();
    let changed = PULSES.with(|pulses| {
        let mut pulses = pulses.borrow_mut();
        let pulse = pulses.iter_mut().find(|(at, _)| at == key);
        match pulse {
            Some((_, pulse)) if pulse.up.is_none() => {
                pulse.up = Some(now);
                true
            }
            _ => false,
        }
    });
    if changed {
        window.refresh();
    }
}

/// Every pressable control answers a press the same way: the dent `press` draws comes on
/// the frame the button goes down, stands at least `PRESS_HOLD`, and lets go over
/// `PRESS_RELEASE` once the button is up, so even the quickest click is seen. Nested
/// controls dent only the innermost. When motion stands still the press is the control's
/// own pressed look alone.
pub trait Pulsed: InteractiveElement + Styled + Sized {
    fn pulsed(self, control: &'static str) -> Self {
        self.pulsed_when(control, false)
    }

    /// `pulsed` for one of the kit's buttons: only when the button took the press, which
    /// it marks by keeping focus where it was (the kit's handler runs before this one). A
    /// disabled or loading button takes none, so it shows none.
    fn pulsed_button(self, control: &'static str) -> Self {
        self.pulsed_when(control, true)
    }

    fn pulsed_when(mut self, control: &'static str, taken_only: bool) -> Self {
        let Some(id) = self.interactivity().element_id.clone() else {
            return self;
        };
        let key: Key = (control, id);
        if let Some(pulse) = pulse(&key)
            && let Some(level) = pulse.level(Instant::now())
        {
            let mut shadows = self.style().box_shadow.clone().unwrap_or_default();
            shadows.extend(pulse.dent.iter().map(|shadow| BoxShadow {
                color: shadow.color.opacity(shadow.color.a * level),
                ..shadow.clone()
            }));
            self = self.shadow(shadows);
        }
        let (down, up, out) = (key.clone(), key.clone(), key);
        self.on_mouse_down(MouseButton::Left, move |event, window, cx| {
            if !taken_only || window.default_prevented() {
                pressed(down.clone(), event.position, window, cx)
            }
        })
        .on_mouse_up(MouseButton::Left, move |_, window, _| released(&up, window))
        .on_mouse_up_out(MouseButton::Left, move |_, window, _| {
            released(&out, window)
        })
    }
}

impl<E: InteractiveElement + Styled + Sized> Pulsed for E {}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{PRESS_HOLD, PRESS_RELEASE, Pulse};

    fn pulse(down: Instant, up: Option<Duration>) -> Pulse {
        Pulse {
            down,
            up: up.map(|after| down + after),
            dent: Vec::new(),
        }
    }

    #[test]
    fn a_quick_click_still_shows_then_lets_go_softly() {
        let down = Instant::now();
        let click = pulse(down, Some(Duration::from_millis(10)));
        // Up after 10 ms, it stands its hold all the same.
        assert_eq!(click.level(down + PRESS_HOLD / 2), Some(1.));
        let half = click.level(down + PRESS_HOLD + PRESS_RELEASE / 2).unwrap();
        assert!(
            half > 0. && half < 0.5,
            "eased out: most of it gone by half way"
        );
        assert_eq!(click.level(down + PRESS_HOLD + PRESS_RELEASE), None);
    }

    #[test]
    fn a_held_press_stands_until_it_is_let_go() {
        let down = Instant::now();
        let held = pulse(down, None);
        assert_eq!(held.level(down + Duration::from_millis(900)), Some(1.));
        assert!(!held.releasing(down + Duration::from_millis(900)));
        let let_go = pulse(down, Some(Duration::from_millis(900)));
        assert!(let_go.releasing(down + Duration::from_millis(900)));
        assert_eq!(
            let_go.level(down + Duration::from_millis(900) + PRESS_RELEASE),
            None
        );
    }
}
