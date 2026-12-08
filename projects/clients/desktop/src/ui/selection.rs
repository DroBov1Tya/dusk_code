//! How a press and the window's text selection share the pointer. The window selects text
//! from a press anywhere in selectable text and follows the pointer until a button comes
//! up. A control drawn inside that text takes its press first (`OwnsPress`), so the press
//! starts no selection; and a button coming up always ends the gesture
//! (`EndsSelection`), however a control under it handles the release.

use gpui_kit::{
    base::{SelectableText, TextSelection, TextSelectionEvent, TextSelectionHandle},
    component::GlobalState,
    *,
};

/// Plain text, such as a step's command and output or a thought, selected as an answer's
/// text is: the text cursor over it, and the highlight following the pointer while the
/// button is down. The toolkit's plain run draws its highlight only when its view is
/// drawn again, and nothing tells the view while a drag goes on; an answer's text view
/// does, and so does this, through state kept beside the element.
pub struct PlainText {
    id: ElementId,
    text: SharedString,
    style: Option<TextStyleRefinement>,
}

/// Plain text under `id`, selectable as an answer's text is.
pub fn plain_text(id: impl Into<ElementId>, text: impl Into<SharedString>) -> PlainText {
    PlainText {
        id: id.into(),
        text: text.into(),
        style: None,
    }
}

impl PlainText {
    /// The style the text is laid out and drawn with.
    pub fn text_style(mut self, style: TextStyleRefinement) -> Self {
        self.style = Some(style);
        self
    }
}

/// The run's place in the window's selection, kept while the text is drawn. Its change
/// notifies the state, and that draws the view holding it again.
struct Followed {
    handle: TextSelectionHandle,
    _redraw: Subscription,
}

impl RenderOnce for PlainText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text = self.text.clone();
        let followed = window.use_keyed_state(self.id.clone(), cx, |_, cx| {
            let handle = TextSelectionHandle::new(text, cx);
            let state = cx.weak_entity();
            let redraw = handle.subscribe(
                move |event, cx| {
                    if let TextSelectionEvent::SelectionChanged(_) = event {
                        state.update(cx, |_, cx| cx.notify()).ok();
                    }
                },
                cx,
            );
            Followed {
                handle,
                _redraw: redraw,
            }
        });
        let body =
            SelectableText::with_handle(self.id, followed.read(cx).handle.clone(), self.text);
        div().cursor_text().child(match self.style {
            Some(style) => body.text_style(style),
            None => body,
        })
    }
}

impl IntoElement for PlainText {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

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

    /// A step's output, drawn through `plain_text`, or the toolkit's plain run as steps
    /// drew it before.
    struct Output {
        live: bool,
    }

    const OUTPUT: &str = "1\tfn main() {\n2\t    run();\n3\t}";

    impl Render for Output {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let body = match self.live {
                true => super::plain_text("output", OUTPUT).into_any_element(),
                false => gpui_kit::base::SelectableText::new("output", OUTPUT).into_any_element(),
            };
            div().size_full().child(div().w(px(300.)).child(body))
        }
    }

    /// Drags over the output's three lines, and counts how often its view was told to
    /// draw again while the button was down.
    fn drag_output(live: bool, cx: &mut gpui_pre::TestAppContext) -> (usize, String) {
        cx.update(gpui_kit::component::init);
        let mut output = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| Output { live });
            output = Some(view.clone());
            Root::new(view, window, cx)
        });
        let output = output.expect("the window was built");
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        let told = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = told.clone();
        cx.update(|_, cx| {
            cx.observe(&output, move |_, _| count.set(count.get() + 1))
                .detach()
        });
        let none = Modifiers::default();
        at(cx, |cx| {
            cx.simulate_mouse_down(point(px(1.), px(3.)), MouseButton::Left, none)
        });
        told.set(0);
        for x in [40., 120., 290.] {
            at(cx, |cx| {
                cx.simulate_mouse_move(point(px(x), px(200.)), Some(MouseButton::Left), none)
            });
        }
        let moves = told.get();
        at(cx, |cx| {
            cx.simulate_mouse_up(point(px(290.), px(200.)), MouseButton::Left, none)
        });
        (moves, selected(cx))
    }

    #[gpui_pre::test]
    fn plain_text_draws_its_selection_while_the_pointer_drags(cx: &mut gpui_pre::TestAppContext) {
        let (moves, text) = drag_output(true, cx);
        assert!(
            moves >= 3,
            "told on every move, not only on release: {moves}"
        );
        // Every line whole, its first character too.
        assert_eq!(text, OUTPUT);
    }

    #[gpui_pre::test]
    fn the_toolkit_plain_run_alone_is_not_drawn_while_dragging(cx: &mut gpui_pre::TestAppContext) {
        let (moves, _) = drag_output(false, cx);
        assert_eq!(moves, 0);
    }
}
