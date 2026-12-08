//! How a press and the window's text selection share the pointer. The window selects text
//! from a press anywhere in selectable text and follows the pointer until a button comes
//! up. A control drawn inside that text takes its press first (`OwnsPress`), so the press
//! starts no selection; and a button coming up always ends the gesture
//! (`EndsSelection`), however a control under it handles the release.

use gpui_kit::{base::TextSelection, component::GlobalState, *};

/// A control that is not a kit button (those already do this) owns its press: pressing it
/// starts no text selection, even over the text it sits in.
pub trait OwnsPress: InteractiveElement + Sized {
    fn owns_press(self) -> Self {
        self.on_mouse_down(MouseButton::Left, |_, _, cx| {
            GlobalState::suppress_text_selection(cx)
        })
    }
}

impl<E: InteractiveElement + Sized> OwnsPress for E {}

/// The window's own end of a selection comes late in a button's release, after every
/// control under the pointer has had it, and a control that stops the release (a click
/// does, to keep the controls around it from firing) leaves the selection following the
/// pointer with no button down. This ends it first, on the way down.
pub trait EndsSelection: InteractiveElement + Sized {
    fn ends_selection(self) -> Self {
        self.capture_any_mouse_up(|event, window, cx| {
            if event.button == MouseButton::Left {
                TextSelection::end(window, cx);
            }
        })
    }
}

impl<E: InteractiveElement + Sized> EndsSelection for E {}

#[cfg(all(test, feature = "screenshot"))]
mod tests {
    use gpui_kit::{
        AppContext, Context, Entity, InteractiveElement, IntoElement, Modifiers, MouseButton,
        ParentElement, Render, Styled, VisualTestContext, Window,
        base::TextSelection,
        component::{
            Root,
            text::{TextView, TextViewState},
        },
        div, point, px,
    };

    use super::{EndsSelection, OwnsPress};

    struct Page {
        text: Entity<TextViewState>,
        ends: bool,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let page = div()
                .size_full()
                .child(
                    div()
                        .h(px(40.))
                        .child(TextView::new(&self.text).selectable(true)),
                )
                // A control that owns its press and, like a click handler that stops the
                // event, lets nothing under it see the release.
                .child(
                    div()
                        .id("control")
                        .h(px(20.))
                        .owns_press()
                        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
                );
            if self.ends {
                page.ends_selection()
            } else {
                page
            }
        }
    }

    fn page(ends: bool, cx: &mut gpui_pre::TestAppContext) -> &mut VisualTestContext {
        cx.update(gpui_kit::component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let page = cx.new(|cx| Page {
                text: cx.new(|cx| TextViewState::markdown("Hello world, said the key", cx)),
                ends,
            });
            Root::new(page, window, cx)
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx
    }

    fn at(cx: &mut VisualTestContext, event: impl FnOnce(&mut VisualTestContext)) {
        event(cx);
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
    }

    fn selected(cx: &mut VisualTestContext) -> String {
        cx.update(TextSelection::selected_text)
    }

    #[gpui_pre::test]
    fn a_press_on_a_control_in_the_text_starts_no_selection(cx: &mut gpui_pre::TestAppContext) {
        let cx = page(true, cx);
        let none = Modifiers::default();
        at(cx, |cx| {
            cx.simulate_mouse_down(point(px(5.), px(50.)), MouseButton::Left, none)
        });
        at(cx, |cx| {
            cx.simulate_mouse_move(point(px(5.), px(15.)), Some(MouseButton::Left), none)
        });
        at(cx, |cx| {
            cx.simulate_mouse_move(point(px(200.), px(15.)), Some(MouseButton::Left), none)
        });
        assert_eq!(selected(cx), "");
    }

    #[gpui_pre::test]
    fn a_release_always_ends_the_selection(cx: &mut gpui_pre::TestAppContext) {
        let none = Modifiers::default();
        let mut after_move = Vec::new();
        for ends in [true, false] {
            let cx = page(ends, &mut *cx);
            at(cx, |cx| {
                cx.simulate_mouse_down(point(px(1.), px(15.)), MouseButton::Left, none)
            });
            at(cx, |cx| {
                cx.simulate_mouse_move(point(px(40.), px(15.)), Some(MouseButton::Left), none)
            });
            // The button comes up over the control, which keeps the release to itself.
            at(cx, |cx| {
                cx.simulate_mouse_up(point(px(40.), px(50.)), MouseButton::Left, none)
            });
            let held = selected(cx);
            assert!(!held.is_empty());
            // The pointer goes on with no button down.
            at(cx, |cx| {
                cx.simulate_mouse_move(point(px(400.), px(15.)), None, none)
            });
            after_move.push(held == selected(cx));
        }
        assert_eq!(
            after_move,
            [true, false],
            "ended with the release, and followed the pointer without it"
        );
    }
}
